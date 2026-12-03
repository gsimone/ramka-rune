//! Port of `L/zoom-session.ts` against [`crate::pose::PoseController`]: pan/zoom commands, pinch-pan, pan
//! physics (rAF-stepped at `dt` seconds), zoom snap spring, momentum, keyboard pan coast, haptic events.
//!
//! Spec: GES-500…512, B.12, GES-760 (haptics). Owner: **C-SESSION**. Coordinates: focal/centroid are px from
//! the zoom host centre (GES-005); offsets pre-zoom content px. `ZoomSessionDeps` replaces `getDeps()` and is
//! passed on every call (fresh each time). Fields private; type stays `Clone + Debug`.

use crate::gesture_math::PanPhysicsSpring;
use crate::pose::PoseController;
use crate::types::{FrameClock, Point, Pose, Rect};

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

#[derive(Clone, Debug)]
pub struct ZoomSession {
    _owned_by_c_session: (),
}

impl ZoomSession {
    /// Owns its `PoseController`.
    pub fn new(min_zoom: f64, reduced_motion: bool) -> Self {
        let _ = (min_zoom, reduced_motion);
        todo!("C-SESSION")
    }
    pub fn controller(&self) -> &PoseController {
        todo!("C-SESSION")
    }
    pub fn controller_mut(&mut self) -> &mut PoseController {
        todo!("C-SESSION")
    }
    pub fn set_dragging(&mut self, v: bool, d: &ZoomSessionDeps) {
        let _ = (v, d);
        todo!("C-SESSION")
    }
    pub fn catch_settle(&mut self) {
        todo!("C-SESSION")
    }
    pub fn cancel_zoom_animation(&mut self) {
        todo!("C-SESSION")
    }
    /// `Some(job)` = nothing running, run it now; `None` = queued, returned later as `RunDeferred`.
    pub fn when_zoom_animation_settled(&mut self, job: Deferred) -> Option<Deferred> {
        let _ = job;
        todo!("C-SESSION")
    }
    pub fn change_offsets(
        &mut self,
        dx: f64,
        dy: f64,
        overscroll: bool,
        overflow_axes_only: bool,
        d: &ZoomSessionDeps,
    ) {
        let _ = (dx, dy, overscroll, overflow_axes_only, d);
        todo!("C-SESSION")
    }
    pub fn change_zoom(
        &mut self,
        target: f64,
        rapid: bool,
        focal: Option<Point>,
        overscroll: bool,
        d: &ZoomSessionDeps,
    ) {
        let _ = (target, rapid, focal, overscroll, d);
        todo!("C-SESSION")
    }
    pub fn apply_pinch_pan(
        &mut self,
        target: f64,
        origin: PinchOrigin,
        centroid: Point,
        overflow_axes_only: bool,
        d: &ZoomSessionDeps,
    ) {
        let _ = (target, origin, centroid, overflow_axes_only, d);
        todo!("C-SESSION")
    }
    /// Velocities offset-space px/s; friction s⁻¹.
    pub fn start_pan_physics(
        &mut self,
        vx: f64,
        vy: f64,
        spring: PanSpring,
        friction: f64,
        d: &ZoomSessionDeps,
    ) -> bool {
        let _ = (vx, vy, spring, friction, d);
        todo!("C-SESSION")
    }
    pub fn snap_to_bounds(&mut self, d: &ZoomSessionDeps) {
        let _ = d;
        todo!("C-SESSION")
    }
    pub fn snap_offsets_to_bounds(&mut self, d: &ZoomSessionDeps) -> bool {
        let _ = d;
        todo!("C-SESSION")
    }
    pub fn momentum_pan(&mut self, vx: f64, vy: f64, touch: bool, d: &ZoomSessionDeps) -> bool {
        let _ = (vx, vy, touch, d);
        todo!("C-SESSION")
    }
    /// Keyboard pan (UI-105/106): subtracts from offsets.
    pub fn pan_by(&mut self, dx: f64, dy: f64, d: &ZoomSessionDeps) {
        let _ = (dx, dy, d);
        todo!("C-SESSION")
    }
    pub fn zoom_in(&mut self, step: f64, d: &ZoomSessionDeps) {
        let _ = (step, d);
        todo!("C-SESSION")
    }
    pub fn zoom_out(&mut self, step: f64, d: &ZoomSessionDeps) {
        let _ = (step, d);
        todo!("C-SESSION")
    }
    pub fn zoom_to(&mut self, target: f64, rapid: bool, focal: Option<Point>, d: &ZoomSessionDeps) {
        let _ = (target, rapid, focal, d);
        todo!("C-SESSION")
    }
    pub fn reset(&mut self, rapid: bool, d: &ZoomSessionDeps) {
        let _ = (rapid, d);
        todo!("C-SESSION")
    }
    pub fn start_zoom_snap(&mut self, d: &ZoomSessionDeps) -> bool {
        let _ = d;
        todo!("C-SESSION")
    }
    pub fn stop_zoom_snap(&mut self) {
        todo!("C-SESSION")
    }
    pub fn commit_pose(&mut self) {
        todo!("C-SESSION")
    }
    pub fn is_settling(&self) -> bool {
        todo!("C-SESSION")
    }
    pub fn is_discrete(&self) -> bool {
        todo!("C-SESSION")
    }
    pub fn get_zoom(&self) -> f64 {
        todo!("C-SESSION")
    }
    pub fn get_pose(&self) -> Pose {
        todo!("C-SESSION")
    }
    pub fn dragging(&self) -> bool {
        todo!("C-SESSION")
    }
    /// rAF work (pan physics / zoom snap steps), then the controller's finish detection.
    pub fn on_frame(&mut self, fc: FrameClock, d: &ZoomSessionDeps) -> Vec<SessionEvent> {
        let _ = (fc, d);
        todo!("C-SESSION")
    }
    /// Events produced synchronously by commands since the last call.
    pub fn take_events(&mut self) -> Vec<SessionEvent> {
        todo!("C-SESSION")
    }
    pub fn wants_frame(&self) -> bool {
        todo!("C-SESSION")
    }
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
