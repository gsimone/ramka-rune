//! Port of `L/zoom-session.ts` against [`crate::pose::PoseController`]: pan/zoom commands, pinch-pan, pan
//! physics (rAF-stepped at `dt` seconds), zoom snap spring, momentum, keyboard pan coast, haptic events.
//!
//! Spec: GES-500…512, B.12, GES-760 (haptics). Owner: **C-SESSION**. Coordinates: focal/centroid are px from
//! the zoom host centre (GES-005); offsets pre-zoom content px. `ZoomSessionDeps` replaces `getDeps()` and is
//! passed on every call (fresh each time). Fields private; type stays `Clone + Debug`.
//!
//! Emulation notes:
//! - `getDeps()` is a fresh `&ZoomSessionDeps` argument; its `layout` replaces `measureStageLayout()` and
//!   `measurePanGeometry(z)` is derived from it exactly like `lightbox-zoom-runtime.tsx:218-252` (which is
//!   why a missing layout makes both `null`); `clampOffsets` is `clampOffsetToViewport` over that layout.
//! - `deps.setDraggingUi` becomes [`SessionEvent::Dragging`] plus [`ZoomSession::dragging`] (the `isDragging()`
//!   deps read). `triggerHaptic('snap')` becomes [`SessionEvent::Haptic`] (GES-760).
//! - `requestAnimationFrame(tick)` is a [`FrameRequest`]; `ts` is the frame clock's `now` (ms).
//! - `controller.getDefaultDiscreteDuration()` is the GES-401 constant 300 ms until ICR C-POSE-1 lands.
//! - `spec.onFinish` has no closure in the frozen pose API (ICR C-POSE-2): a call whose phase is not
//!   `Discrete`/`Settling` right after it finished synchronously, so the waiter flush runs inline.
//!   The one case ramka does not flush for ("no element") is not distinguishable from the no-op; the zoom
//!   engine attaches the controller before any gesture (ICR C-POSE-2's workaround).
//! - `syncPoseRefs` is a no-op in the TS and is therefore absent here.

use crate::gesture_math::{
    bake_discrete_zoom_path, bake_settle_path, clamp_offset_to_viewport, elastic_clamp,
    focal_offset, is_perceptible_zoom_snapback, pan_offset_range, pinch_pan_offset,
    project_focal_zoom, rubber_band_clamp, rubber_band_pan_dimension, step_pan_physics_axis,
    zoom_snap_seed_velocity, AxisRange, BakeDiscreteZoomInput, BakeSettleInput, MinMax,
    PanPhysicsAxisInput, PanPhysicsSpring, ELASTIC_FACTOR, KEYBOARD_PAN_FRICTION,
    PAN_PHYSICS_FRICTION, PAN_PHYSICS_SPRING_MOUSE, PAN_PHYSICS_SPRING_TOUCH,
    PAN_PHYSICS_STOP_SPEED, RUBBER_BAND_CONSTANT, RUBBER_BAND_DIMENSION_FACTOR,
    RUBBER_BAND_DIMENSION_FACTOR_MOUSE, ZOOM_SNAP_SPRING, ZOOM_SNAP_STOP_DISTANCE,
    ZOOM_SNAP_STOP_SPEED,
};
use crate::js::{clamp, hypot, js_max, js_min, js_sign, round_to};
use crate::pose::{DiscreteSpec, PoseController, PoseFinish, PosePhase, SettleSpec};
use crate::timers::FrameRequest;
use crate::types::{FrameClock, Ms, Point, Pose, Rect};

/// Spring used for pan physics (`PanPhysicsSpring`).
pub type PanSpring = PanPhysicsSpring;

/// Cached layout the session's geometry math reads (client px).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StageLayout {
    /// Zoom host / stage rect.
    pub stage: Rect,
    /// Visible viewport rect used for pan bounds (GES-302).
    pub viewport: Rect,
    /// Untransformed content (media) size.
    pub content_width: f64,
    pub content_height: f64,
}

/// `ZoomSessionDeps` (the `getDeps()` snapshot).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ZoomSessionDeps {
    pub min_zoom: f64,
    pub max_zoom: f64,
    pub reduced_motion: bool,
    /// `None` when not measured / detached.
    pub layout: Option<StageLayout>,
}

/// Pinch origin captured at engage.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PinchOrigin {
    pub zoom: f64,
    pub offset_x: f64,
    pub offset_y: f64,
    pub centroid: Point,
}

/// Work deferred until a zoom animation settles (`whenZoomAnimationSettled(cb)` as data).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Deferred {
    DoubleTap { target: f64, focal: Option<Point> },
    ArmPinch,
}

/// Session outputs (callbacks as data).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SessionEvent {
    /// `triggerHaptic()` (zoom snap-back past bounds, GES-760).
    Haptic,
    /// `setDragging(v)` change.
    Dragging(bool),
    /// A `Deferred` job whose animation settled: run it now via `ZoomGestures::run_deferred`.
    RunDeferred(Deferred),
}

/// `controller.getDefaultDiscreteDuration()` (L/pose-controller.ts:156-158, GES-401). ICR C-POSE-1.
const DEFAULT_DISCRETE_DURATION: Ms = 300.0;

/// Stable pinch origin for one axis after a letterbox lock (`PinchAxisOrigin`, zoom-session.ts:69-73).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct PinchAxisOrigin {
    offset: f64,
    focal: f64,
    zoom: f64,
}

/// `measurePanGeometry(z)` over the cached layout (zoom-session.ts:36-42 / lightbox-zoom-runtime.tsx:218).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct PanGeometry {
    layout: StageLayout,
    x: AxisRange,
    y: AxisRange,
}

/// The test hook mirroring ramka's fake `Element.animate`: the specs handed to the controller and the
/// waiter flush count. `#[cfg(test)]` only — never part of the real state machine.
#[cfg(test)]
#[derive(Clone, Debug, Default)]
struct TestRecord {
    /// `(from, to, v_zoom, spec)` of the last `startDiscreteZoom`.
    discrete: Option<(Pose, Pose, f64, DiscreteSpec)>,
    /// The last `SettleSpec` handed to the controller.
    settle: Option<SettleSpec>,
    /// Number of `flushDiscreteWaiters` runs.
    flushes: usize,
}

#[derive(Clone, Debug)]
pub struct ZoomSession {
    /// `deps.controller`: the pose owner (private, GES-400).
    controller: PoseController,
    /// `rawOffsetX/Y`: unresisted drag accumulator for the whole elastic drag.
    raw_offset_x: f64,
    raw_offset_y: f64,
    is_elastic_drag: bool,
    /// `zoomSnapRaf`: the 2→1 zoom snap's rAF slot (GES-510).
    zoom_snap_rf: FrameRequest,
    zoom_snap_last_ts: Ms,
    zoom_snap_vel: f64,
    /// `discreteWaiters`: a single slot, last one wins (GES-501).
    waiter: Option<Deferred>,
    pinch_rebase_x: Option<PinchAxisOrigin>,
    pinch_rebase_y: Option<PinchAxisOrigin>,
    /// `lastFocal`: the last cursor/centroid, kept glued by zoom snap-backs (GES-507/509).
    last_focal: Option<Point>,
    /// `isDragging()` (the `setDraggingUi` flag).
    dragging: bool,
    /// Synchronous outputs since the last `take_events`/`on_frame`.
    events: Vec<SessionEvent>,
    /// Last `FrameClock.frame` this session saw: the `current_frame` a command's rAF request carries.
    frame: u64,
    #[cfg(test)]
    test: TestRecord,
}

impl ZoomSession {
    /// Owns its `PoseController`. L/zoom-session.ts:88-110 (createZoomSession).
    ///
    /// The controller is attached immediately: ramka's runtime attaches the transform wrapper in a layout
    /// effect on mount (lightbox-zoom-runtime.tsx:262-286), so the only detached window is between the
    /// session's construction and that effect, during which no input can reach the session. Attaching here
    /// keeps `settle`/`discrete` (and therefore every zoom command) live; `controller_mut().set_attached(false)`
    /// still models "the wrapper is not in the tree" for callers that need it.
    pub fn new(min_zoom: f64, reduced_motion: bool) -> Self {
        let mut controller = PoseController::new(min_zoom, reduced_motion);
        controller.set_attached(true);
        ZoomSession {
            controller,
            raw_offset_x: 0.0,
            raw_offset_y: 0.0,
            is_elastic_drag: false,
            zoom_snap_rf: FrameRequest::new(),
            zoom_snap_last_ts: 0.0,
            zoom_snap_vel: 0.0,
            waiter: None,
            pinch_rebase_x: None,
            pinch_rebase_y: None,
            last_focal: None,
            dragging: false,
            events: Vec::new(),
            frame: 0,
            #[cfg(test)]
            test: TestRecord::default(),
        }
    }

    pub fn controller(&self) -> &PoseController {
        &self.controller
    }

    pub fn controller_mut(&mut self) -> &mut PoseController {
        &mut self.controller
    }

    /// L/zoom-session.ts:167-183. GES-500.
    pub fn set_dragging(&mut self, v: bool, _d: &ZoomSessionDeps) {
        if v {
            self.reset_pinch_rebase();
            self.controller.begin_tracking();
            self.dragging = true;
            self.events.push(SessionEvent::Dragging(true));
            return;
        }
        self.dragging = false;
        self.events.push(SessionEvent::Dragging(false));
        if self.ctrl_settling() || self.ctrl_discrete() {
            return;
        }
        if self.controller.phase() == PosePhase::Tracking {
            self.controller.end_tracking(false);
        }
    }

    /// L/zoom-session.ts:159-165. GES-501.
    pub fn catch_settle(&mut self) {
        if !self.ctrl_discrete() && self.ctrl_settling() {
            self.controller.catch();
        }
    }

    /// L/zoom-session.ts:139-148. GES-501: clears pending waiters, then cancels.
    pub fn cancel_zoom_animation(&mut self) {
        self.waiter = None;
        if self.controller.phase() == PosePhase::Idle
            || self.controller.phase() == PosePhase::Tracking
        {
            return;
        }
        let live = self.controller.cancel();
        if live.is_some() {
            self.is_elastic_drag = false;
        }
    }

    /// `Some(job)` = nothing running, run it now; `None` = queued, returned later as `RunDeferred`.
    /// L/zoom-session.ts:150-157. GES-501.
    pub fn when_zoom_animation_settled(&mut self, job: Deferred) -> Option<Deferred> {
        if !self.ctrl_discrete() {
            return Some(job);
        }
        self.waiter = Some(job);
        None
    }

    /// L/zoom-session.ts:185-240. GES-502.
    pub fn change_offsets(
        &mut self,
        dx: f64,
        dy: f64,
        overscroll: bool,
        overflow_axes_only: bool,
        d: &ZoomSessionDeps,
    ) {
        if self.ctrl_settling() {
            self.controller.catch();
        } else if self.ctrl_discrete() {
            return;
        }

        let live = self.controller.get_pose();
        let z = live.zoom;
        let Some(geo) = self.pan_geometry(d, z) else {
            return;
        };
        let (x, y) = (geo.x, geo.y);

        if overscroll {
            let allow_x = !overflow_axes_only || x.overflows;
            let allow_y = !overflow_axes_only || y.overflows;
            if !allow_x && !allow_y {
                return;
            }

            if !self.is_elastic_drag {
                self.is_elastic_drag = true;
                self.raw_offset_x = live.offset_x;
                self.raw_offset_y = live.offset_y;
            }
            if allow_x {
                self.raw_offset_x -= dx;
            }
            if allow_y {
                self.raw_offset_y -= dy;
            }
            let dim_factor = if overflow_axes_only {
                RUBBER_BAND_DIMENSION_FACTOR
            } else {
                RUBBER_BAND_DIMENSION_FACTOR_MOUSE
            };
            let dim_x = rubber_band_pan_dimension(geo.layout.viewport.width, z, dim_factor);
            let dim_y = rubber_band_pan_dimension(geo.layout.viewport.height, z, dim_factor);
            let next_x = if allow_x {
                rubber_band_clamp(self.raw_offset_x, x.min, x.max, dim_x, RUBBER_BAND_CONSTANT)
            } else {
                live.offset_x
            };
            let next_y = if allow_y {
                rubber_band_clamp(self.raw_offset_y, y.min, y.max, dim_y, RUBBER_BAND_CONSTANT)
            } else {
                live.offset_y
            };
            self.write_hot_pose(Pose::new(z, next_x, next_y));
        } else {
            self.is_elastic_drag = false;
            if !x.overflows && !y.overflows {
                return;
            }
            let next_x = if x.overflows {
                live.offset_x - dx
            } else {
                live.offset_x
            };
            let next_y = if y.overflows {
                live.offset_y - dy
            } else {
                live.offset_y
            };
            let clamped = self.clamp_offsets(d, next_x, next_y, z);
            self.write_hot_pose(Pose::new(
                z,
                if x.overflows {
                    clamped.0
                } else {
                    live.offset_x
                },
                if y.overflows {
                    clamped.1
                } else {
                    live.offset_y
                },
            ));
        }
    }

    /// L/zoom-session.ts:250-286. GES-504: retarget from the live pose, carrying zoom velocity.
    fn start_discrete_zoom(&mut self, to: Pose, d: &ZoomSessionDeps) {
        // Carry momentum out of any in-flight animation, landing at the live pose.
        let mut v_zoom = 0.0;
        if self.ctrl_discrete() || self.ctrl_settling() {
            let vz = self.controller.get_live_zoom_velocity();
            let live = self.controller.cancel();
            if live.is_some() {
                // TS: `if (vz != null) vZoom = vz` — only when an animation was actually caught.
                v_zoom = vz.unwrap_or(v_zoom);
            }
        }

        let from = self.controller.get_pose();
        let baked = if d.reduced_motion {
            None
        } else {
            bake_discrete_zoom_path(BakeDiscreteZoomInput {
                from,
                to,
                v_zoom: Some(v_zoom),
                duration_ms: DEFAULT_DISCRETE_DURATION,
            })
        };
        let spec = DiscreteSpec {
            to,
            // Null bake (pure-offset move / degenerate delta) falls back to the controller's
            // 2-keyframe eased tween.
            path: baked.as_ref().map(|b| b.path.clone()),
            path_offsets: baked.as_ref().map(|b| b.offsets.clone()),
            duration_ms: baked.as_ref().map(|b| b.duration_ms),
        };
        #[cfg(test)]
        {
            self.test.discrete = Some((from, to, v_zoom, spec.clone()));
        }
        self.controller.discrete(spec);
        // `onFinish` ran synchronously in the no-op / reduced-motion / 0 ms paths (ICR C-POSE-2).
        if self.controller.phase() != PosePhase::Discrete {
            self.flush_discrete_waiters();
        }
    }

    /// L/zoom-session.ts:288-340. GES-503.
    pub fn change_zoom(
        &mut self,
        target: f64,
        rapid: bool,
        focal: Option<Point>,
        overscroll: bool,
        d: &ZoomSessionDeps,
    ) {
        self.stop_zoom_snap();
        self.is_elastic_drag = false;
        let next_zoom = round_to(
            if overscroll {
                elastic_clamp(target, d.min_zoom, d.max_zoom, ELASTIC_FACTOR)
            } else {
                clamp(target, d.min_zoom, d.max_zoom)
            },
            5,
        );

        let current = self.controller.get_pose();
        let to = match focal {
            Some(focal) => {
                self.last_focal = Some(focal);
                match self.pan_geometry(d, next_zoom) {
                    Some(geo) => {
                        let projected = project_focal_zoom(
                            current.zoom,
                            current.offset_x,
                            current.offset_y,
                            next_zoom,
                            focal.x,
                            focal.y,
                            MinMax {
                                min: geo.x.min,
                                max: geo.x.max,
                            },
                            MinMax {
                                min: geo.y.min,
                                max: geo.y.max,
                            },
                        );
                        Pose::new(projected.zoom, projected.offset_x, projected.offset_y)
                    }
                    None => {
                        let offsets =
                            self.clamp_offsets(d, current.offset_x, current.offset_y, next_zoom);
                        Pose::new(next_zoom, offsets.0, offsets.1)
                    }
                }
            }
            None => {
                let offsets = self.clamp_offsets(d, current.offset_x, current.offset_y, next_zoom);
                Pose::new(next_zoom, offsets.0, offsets.1)
            }
        };

        if rapid {
            if self.ctrl_settling() || self.ctrl_discrete() {
                self.controller.cancel();
            }
            self.write_hot_pose(to);
            return;
        }

        self.start_discrete_zoom(to, d);
    }

    /// L/zoom-session.ts:342-425. GES-506.
    pub fn apply_pinch_pan(
        &mut self,
        target: f64,
        origin: PinchOrigin,
        centroid: Point,
        overflow_axes_only: bool,
        d: &ZoomSessionDeps,
    ) {
        self.stop_zoom_snap();
        self.is_elastic_drag = false;

        if self.ctrl_settling() {
            self.controller.catch();
        } else if self.ctrl_discrete() {
            return;
        }

        self.last_focal = Some(centroid);

        let next_zoom = round_to(
            elastic_clamp(target, d.min_zoom, d.max_zoom, ELASTIC_FACTOR),
            5,
        );
        let Some(geo) = self.pan_geometry(d, next_zoom) else {
            let raw_x = pinch_pan_offset(
                origin.offset_x,
                origin.centroid.x,
                origin.zoom,
                centroid.x,
                next_zoom,
            );
            let raw_y = pinch_pan_offset(
                origin.offset_y,
                origin.centroid.y,
                origin.zoom,
                centroid.y,
                next_zoom,
            );
            let offsets = self.clamp_offsets(d, raw_x, raw_y, next_zoom);
            self.write_hot_pose(Pose::new(next_zoom, offsets.0, offsets.1));
            return;
        };

        let allow_x = !overflow_axes_only || geo.x.overflows;
        let allow_y = !overflow_axes_only || geo.y.overflows;
        let dim_factor = if overflow_axes_only {
            RUBBER_BAND_DIMENSION_FACTOR
        } else {
            RUBBER_BAND_DIMENSION_FACTOR_MOUSE
        };
        let dim_x = rubber_band_pan_dimension(geo.layout.viewport.width, next_zoom, dim_factor);
        let dim_y = rubber_band_pan_dimension(geo.layout.viewport.height, next_zoom, dim_factor);
        let origin_x = PinchAxisOrigin {
            offset: origin.offset_x,
            focal: origin.centroid.x,
            zoom: origin.zoom,
        };
        let origin_y = PinchAxisOrigin {
            offset: origin.offset_y,
            focal: origin.centroid.y,
            zoom: origin.zoom,
        };
        let x = resolve_pinch_axis(
            allow_x,
            geo.x,
            dim_x,
            &mut self.pinch_rebase_x,
            origin_x,
            centroid.x,
            next_zoom,
        );
        let y = resolve_pinch_axis(
            allow_y,
            geo.y,
            dim_y,
            &mut self.pinch_rebase_y,
            origin_y,
            centroid.y,
            next_zoom,
        );
        self.write_hot_pose(Pose::new(next_zoom, x, y));
    }

    /// L/zoom-session.ts:454-562. GES-507. Velocities offset-space px/s; friction s⁻¹.
    pub fn start_pan_physics(
        &mut self,
        vx: f64,
        vy: f64,
        spring: PanSpring,
        friction: f64,
        d: &ZoomSessionDeps,
    ) -> bool {
        let Some(layout) = d.layout else {
            return false;
        };
        let StageLayout {
            stage,
            viewport,
            content_width,
            content_height,
        } = layout;
        let cx = stage.left + stage.width / 2.0;
        let cy = stage.top + stage.height / 2.0;
        let min_zoom = d.min_zoom;
        let geometry_at = |z: f64| -> Option<(AxisRange, AxisRange)> {
            Some((
                pan_offset_range(
                    content_width,
                    z,
                    viewport.left,
                    viewport.right(),
                    cx,
                    min_zoom,
                ),
                pan_offset_range(
                    content_height,
                    z,
                    viewport.top,
                    viewport.bottom(),
                    cy,
                    min_zoom,
                ),
            ))
        };
        let rest_offsets_at = |z: f64, ox: f64, oy: f64| -> Point {
            let rest = clamp_offset_to_viewport(
                ox,
                oy,
                content_width,
                content_height,
                z,
                viewport.into(),
                stage.into(),
                min_zoom,
            );
            Point::new(rest.x, rest.y)
        };

        let snapping_live = self.zoom_snap_rf.pending();
        {
            let from0 = self.controller.get_pose();
            let (g0x, g0y) = match geometry_at(from0.zoom) {
                Some(g) => g,
                None => return false,
            };
            let zoom_at_rest = from0.zoom >= d.min_zoom && from0.zoom <= d.max_zoom;
            let out_x = from0.offset_x < g0x.min || from0.offset_x > g0x.max;
            let out_y = from0.offset_y < g0y.min || from0.offset_y > g0y.max;
            let speed = hypot(
                if g0x.overflows || out_x { vx } else { 0.0 },
                if g0y.overflows || out_y { vy } else { 0.0 },
            );
            if !snapping_live && zoom_at_rest && !out_x && !out_y && speed < PAN_PHYSICS_STOP_SPEED
            {
                return false;
            }
        }

        let mut vz: Option<f64> = None;
        if snapping_live {
            vz = Some(self.zoom_snap_vel);
            self.stop_zoom_snap();
        }
        if self.ctrl_settling() || self.ctrl_discrete() {
            self.controller.cancel();
        }
        self.is_elastic_drag = false;

        let from_pose = self.controller.get_pose();
        let z = from_pose.zoom;
        let bound = clamp(z, d.min_zoom, d.max_zoom);
        // Haptic only for a *fresh, perceptible* zoom rubber-band release (GES-507/760). `vz` set means an
        // in-flight rAF snap is being upgraded — its start already fired.
        let fresh_zoom_return =
            vz.is_none() && is_perceptible_zoom_snapback(z, d.min_zoom, d.max_zoom);

        if d.reduced_motion {
            let mut ox = from_pose.offset_x;
            let mut oy = from_pose.offset_y;
            if let (Some(focal), Some((gx, gy))) = (self.last_focal, geometry_at(bound)) {
                if gx.overflows {
                    ox = focal_offset(ox, focal.x, z, bound);
                }
                if gy.overflows {
                    oy = focal_offset(oy, focal.y, z, bound);
                }
            }
            let rest = rest_offsets_at(bound, ox, oy);
            self.controller
                .replace_pose(Pose::new(bound, rest.x, rest.y), None);
            return true;
        }

        let baked = bake_settle_path(&BakeSettleInput {
            zoom: z,
            min_zoom: d.min_zoom,
            max_zoom: d.max_zoom,
            vz,
            offset_x: from_pose.offset_x,
            offset_y: from_pose.offset_y,
            vx,
            vy,
            pan_spring: spring,
            pan_friction: Some(friction),
            geometry_at: &geometry_at,
            rest_offsets_at: &rest_offsets_at,
            focal_x: self.last_focal.map(|p| p.x),
            focal_y: self.last_focal.map(|p| p.y),
        });
        let Some(baked) = baked else {
            return false;
        };

        if fresh_zoom_return {
            self.events.push(SessionEvent::Haptic);
        }

        let to = Pose::new(baked.zoom, baked.offset_x, baked.offset_y);
        let spec = SettleSpec {
            path: baked.path,
            path_offsets: baked.offsets,
            to,
            duration_ms: baked.duration_ms,
            zoom_changes: Some(vz.is_some() || (z - bound).abs() > 1e-6),
        };
        #[cfg(test)]
        {
            self.test.settle = Some(spec.clone());
        }
        self.controller.settle(spec)
    }

    /// L/zoom-session.ts:564-565. GES-508.
    pub fn snap_offsets_to_bounds(&mut self, d: &ZoomSessionDeps) -> bool {
        self.start_pan_physics(0.0, 0.0, PAN_PHYSICS_SPRING_MOUSE, PAN_PHYSICS_FRICTION, d)
    }

    /// L/zoom-session.ts:566-574. GES-508.
    pub fn snap_to_bounds(&mut self, d: &ZoomSessionDeps) {
        if self.zoom_snap_rf.pending() && self.dragging {
            return;
        }
        let current_zoom = self.controller.get_pose().zoom;
        if !self.zoom_snap_rf.pending() && current_zoom >= d.min_zoom && current_zoom <= d.max_zoom
        {
            return;
        }
        self.start_pan_physics(0.0, 0.0, PAN_PHYSICS_SPRING_MOUSE, PAN_PHYSICS_FRICTION, d);
    }

    /// L/zoom-session.ts:576-577. GES-508.
    pub fn momentum_pan(&mut self, vx: f64, vy: f64, touch: bool, d: &ZoomSessionDeps) -> bool {
        self.start_pan_physics(
            vx,
            vy,
            if touch {
                PAN_PHYSICS_SPRING_TOUCH
            } else {
                PAN_PHYSICS_SPRING_MOUSE
            },
            PAN_PHYSICS_FRICTION,
            d,
        )
    }

    /// L/zoom-session.ts:592-605. GES-509 (keyboard pan): subtracts from offsets.
    pub fn pan_by(&mut self, dx: f64, dy: f64, d: &ZoomSessionDeps) {
        // Parity with changeOffsets: a discrete zoom in flight owns the pose.
        if self.ctrl_discrete() {
            return;
        }
        if d.reduced_motion {
            self.change_offsets(dx, dy, false, false, d);
            return;
        }
        // changeOffsets subtracts deltas (ArrowRight passes +d and offsets decrease); physics velocities
        // add to offsets — hence the sign flip.
        let impulse = |d_: f64| {
            if d_ == 0.0 {
                0.0
            } else {
                -(d_ * KEYBOARD_PAN_FRICTION + js_sign(d_) * PAN_PHYSICS_STOP_SPEED)
            }
        };
        self.start_pan_physics(
            impulse(dx),
            impulse(dy),
            PAN_PHYSICS_SPRING_MOUSE,
            KEYBOARD_PAN_FRICTION,
            d,
        );
    }

    /// L/zoom-session.ts:427-436. GES-505.
    pub fn zoom_in(&mut self, step: f64, d: &ZoomSessionDeps) {
        let z = self.controller.get_pose().zoom;
        let target = z * step;
        self.change_zoom(
            if z < 1.0 && target > 1.0 { 1.0 } else { target },
            false,
            None,
            false,
            d,
        );
    }

    /// L/zoom-session.ts:438-446. GES-505.
    pub fn zoom_out(&mut self, step: f64, d: &ZoomSessionDeps) {
        let z = self.controller.get_pose().zoom;
        let target = z / step;
        self.change_zoom(
            if z > 1.0 && target < 1.0 { 1.0 } else { target },
            false,
            None,
            false,
            d,
        );
    }

    /// Imperative `zoomTo` (GES-505, lightbox-zoom-runtime.tsx:348): never elastic.
    pub fn zoom_to(&mut self, target: f64, rapid: bool, focal: Option<Point>, d: &ZoomSessionDeps) {
        self.change_zoom(target, rapid, focal, false, d);
    }

    /// L/zoom-session.ts:448-452. GES-505.
    pub fn reset(&mut self, rapid: bool, d: &ZoomSessionDeps) {
        self.stop_zoom_snap();
        self.is_elastic_drag = false;
        let to = Pose::new(d.min_zoom, 0.0, 0.0);
        if rapid {
            self.controller.replace_pose(to, None);
            return;
        }
        self.start_discrete_zoom(to, d);
    }

    /// L/zoom-session.ts:614-703. GES-510 (2 → 1 finger lift).
    pub fn start_zoom_snap(&mut self, d: &ZoomSessionDeps) -> bool {
        let from = self.controller.get_pose().zoom;
        let target = clamp(from, d.min_zoom, d.max_zoom);
        if (target - from).abs() < 1e-6 {
            return false;
        }

        // No concurrent pan author — prefer compositor WAAPI (same bake as release).
        if !self.dragging {
            return self.start_pan_physics(
                0.0,
                0.0,
                PAN_PHYSICS_SPRING_MOUSE,
                PAN_PHYSICS_FRICTION,
                d,
            );
        }

        self.stop_zoom_snap();
        self.cancel_zoom_animation();
        // 2→1 pinch breakup: haptic only when the over-zoom is a perceptible rubber-band.
        if is_perceptible_zoom_snapback(from, d.min_zoom, d.max_zoom) {
            self.events.push(SessionEvent::Haptic);
        }

        if d.reduced_motion {
            let live = self.controller.get_pose();
            let offsets = self.clamp_offsets(d, live.offset_x, live.offset_y, target);
            self.is_elastic_drag = false;
            self.write_hot_pose(Pose::new(target, offsets.0, offsets.1));
            return true;
        }

        self.zoom_snap_vel = zoom_snap_seed_velocity(from, target);
        self.zoom_snap_last_ts = 0.0;
        self.zoom_snap_rf.request(self.frame);
        true
    }

    /// `cancelAnimationFrame(zoomSnapRaf)` + reset (`stopZoomSnap`, zoom-session.ts:126-134).
    pub fn stop_zoom_snap(&mut self) {
        self.zoom_snap_rf.cancel();
        self.zoom_snap_last_ts = 0.0;
        self.zoom_snap_vel = 0.0;
    }

    /// L/zoom-session.ts:730-734. GES-511.
    pub fn commit_pose(&mut self) {
        self.controller.commit_snapshot();
    }

    pub fn is_settling(&self) -> bool {
        self.ctrl_settling()
    }

    pub fn is_discrete(&self) -> bool {
        self.ctrl_discrete()
    }

    pub fn get_zoom(&self) -> f64 {
        self.controller.get_zoom()
    }

    pub fn get_pose(&self) -> Pose {
        self.controller.get_pose()
    }

    pub fn dragging(&self) -> bool {
        self.dragging
    }

    /// rAF work (pan physics / zoom snap steps), then the controller's finish detection.
    /// PLAN §3.2 step (c): the zoom-snap callback runs before the pose player's finish detection.
    pub fn on_frame(&mut self, fc: FrameClock, d: &ZoomSessionDeps) -> Vec<SessionEvent> {
        self.frame = fc.frame;
        let mut out = std::mem::take(&mut self.events);
        // WAAPI `currentTime` base for everything sampled in this frame (GES-409).
        self.controller.set_frame_time(fc.now);
        if self.zoom_snap_rf.take(fc) {
            self.zoom_snap_tick(fc, d);
        }
        if let Some(PoseFinish::Discrete) = self.controller.on_frame(fc) {
            // `onFinish` → flushDiscreteWaiters (zoom-session.ts:280-283). A settle finish only ran
            // `syncPoseRefs` (a no-op here).
            self.flush_discrete_waiters();
        }
        out.extend(std::mem::take(&mut self.events));
        out
    }

    /// Events produced synchronously by commands since the last call.
    pub fn take_events(&mut self) -> Vec<SessionEvent> {
        std::mem::take(&mut self.events)
    }

    pub fn wants_frame(&self) -> bool {
        self.zoom_snap_rf.pending() || self.ctrl_settling() || self.ctrl_discrete()
    }

    // ----- private helpers -----

    /// `controller.isSettling()` (L/pose-controller.ts:203-205): `phase() == 'settling'`.
    fn ctrl_settling(&self) -> bool {
        self.controller.phase() == PosePhase::Settling
    }

    /// `controller.isDiscreteAnimating()` (L/pose-controller.ts:199-201): `phase() == 'discrete'`.
    fn ctrl_discrete(&self) -> bool {
        self.controller.phase() == PosePhase::Discrete
    }

    /// `writeHotPose`: a direct hot write, no forced commit (L/pose-controller.ts:279-301).
    fn write_hot_pose(&mut self, p: Pose) {
        self.controller.set_pose(p, false);
    }

    /// `resetPinchRebase` (zoom-session.ts:112-115).
    fn reset_pinch_rebase(&mut self) {
        self.pinch_rebase_x = None;
        self.pinch_rebase_y = None;
    }

    /// `measurePanGeometry(z)` (lightbox-zoom-runtime.tsx:218-235); `None` when no layout.
    fn pan_geometry(&self, d: &ZoomSessionDeps, z: f64) -> Option<PanGeometry> {
        let layout = d.layout?;
        let cx = layout.stage.left + layout.stage.width / 2.0;
        let cy = layout.stage.top + layout.stage.height / 2.0;
        Some(PanGeometry {
            layout,
            x: pan_offset_range(
                layout.content_width,
                z,
                layout.viewport.left,
                layout.viewport.right(),
                cx,
                d.min_zoom,
            ),
            y: pan_offset_range(
                layout.content_height,
                z,
                layout.viewport.top,
                layout.viewport.bottom(),
                cy,
                d.min_zoom,
            ),
        })
    }

    /// `clampOffsets` (lightbox-zoom-runtime.tsx:237-252): `{0,0}` when there is no geometry.
    fn clamp_offsets(&self, d: &ZoomSessionDeps, x: f64, y: f64, z: f64) -> (f64, f64) {
        let Some(layout) = d.layout else {
            return (0.0, 0.0);
        };
        let clamped = clamp_offset_to_viewport(
            x,
            y,
            layout.content_width,
            layout.content_height,
            z,
            layout.viewport.into(),
            layout.stage.into(),
            d.min_zoom,
        );
        (clamped.x, clamped.y)
    }

    /// `flushDiscreteWaiters` (zoom-session.ts:136-141).
    fn flush_discrete_waiters(&mut self) {
        #[cfg(test)]
        {
            self.test.flushes += 1;
        }
        if let Some(job) = self.waiter.take() {
            self.events.push(SessionEvent::RunDeferred(job));
        }
    }

    /// One `tick(ts)` of the concurrent zoom rubber-band (zoom-session.ts:641-700).
    fn zoom_snap_tick(&mut self, fc: FrameClock, d: &ZoomSessionDeps) {
        let prev = self.zoom_snap_last_ts;
        self.zoom_snap_last_ts = fc.now;
        let mut dt = if prev > 0.0 {
            (fc.now - prev) / 1000.0
        } else {
            1.0 / 60.0
        };
        if dt > 0.048 {
            dt = 1.0 / 60.0;
        }

        let live = self.controller.get_pose();
        let z = live.zoom;
        let bound = clamp(z, d.min_zoom, d.max_zoom);
        let step = step_pan_physics_axis(
            PanPhysicsAxisInput {
                position: z,
                velocity: self.zoom_snap_vel,
                min: bound,
                max: bound,
                can_coast: false,
            },
            dt,
            PAN_PHYSICS_FRICTION,
            ZOOM_SNAP_SPRING.stiffness,
            ZOOM_SNAP_SPRING.damping,
            ZOOM_SNAP_STOP_SPEED,
            ZOOM_SNAP_STOP_DISTANCE,
        );
        self.zoom_snap_vel = step.velocity;
        // Never teleport onto `bound` — exact rest is the release bake / land.
        let next_z = step.position;

        let mut next_x = live.offset_x;
        let mut next_y = live.offset_y;
        if !self.dragging {
            let rest = self.clamp_offsets(d, live.offset_x, live.offset_y, bound);
            if rest.0 != live.offset_x || rest.1 != live.offset_y {
                let denom = z - bound;
                let f = if denom != 0.0 {
                    js_min(1.0, js_max(0.0, (z - next_z) / denom))
                } else {
                    1.0
                };
                next_x = live.offset_x + (rest.0 - live.offset_x) * f;
                next_y = live.offset_y + (rest.1 - live.offset_y) * f;
            }
        }

        self.write_hot_pose(Pose::new(next_z, next_x, next_y));

        if step.settled {
            self.zoom_snap_rf.cancel();
            self.zoom_snap_last_ts = 0.0;
            self.zoom_snap_vel = 0.0;
            // Finger may have lifted mid-snap — finish via WAAPI (absorbs micro-gap).
            if !self.dragging {
                self.snap_offsets_to_bounds(d);
            } else if (next_z - bound).abs() > 1e-6 {
                // Still dragging: micro-land zoom only (gap is ≤ stop distance).
                self.write_hot_pose(Pose::new(bound, next_x, next_y));
            }
            return;
        }
        self.zoom_snap_rf.request(fc.frame);
    }
}

/// `resolvePinchAxis` (zoom-session.ts:342-374): letterboxed axes lock to cover-home and record that pose
/// so the first overflowing frame continues from home instead of the raw pinch origin.
fn resolve_pinch_axis(
    allow: bool,
    range: AxisRange,
    dim: f64,
    rebase: &mut Option<PinchAxisOrigin>,
    origin: PinchAxisOrigin,
    centroid: f64,
    next_zoom: f64,
) -> f64 {
    if !allow {
        // Letterboxed: lock to cover-home and remember this pose so unlock continues from here.
        let displayed = range.min + 0.0;
        *rebase = Some(PinchAxisOrigin {
            offset: displayed,
            focal: centroid,
            zoom: next_zoom,
        });
        return displayed;
    }
    let base = rebase.unwrap_or(origin);
    rubber_band_clamp(
        pinch_pan_offset(base.offset, base.focal, base.zoom, centroid, next_zoom),
        range.min,
        range.max,
        dim,
        RUBBER_BAND_CONSTANT,
    )
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
