//! Port of `L/use-zoom-gestures.ts`: pointer down/move/up order lists, tap/double-tap, pinch
//! origin/engage, wheel and trackpad-pinch session (120 ms), Safari gesture path, physical Control tracking,
//! `data-zooming` 350 ms, abort.
//!
//! Spec: GES-600, 601, 610, 611, 612, 620, 621, 630, 631, 632, 633, 634, 640, 641; AT-E10/E13, GES-V8.
//! Owner: **C-ZGEST** (integrator review mandatory). Focal coords per GES-005 from `GestureCtx.host_rect`.
//! Fields private; type stays `Clone + Debug`.
//!
//! Porting notes (DOM → data, per PLAN §3.3/§4.5):
//! - `event.stopPropagation()` / `event.preventDefault()` become [`Propagation`]. GES-632: a
//!   `preventDefault` only cancels the native action when the wheel listener is non-passive, so
//!   [`Propagation::prevent_default`] carries the *effective* verdict
//!   (`has_gesture_events ? zoom > 1 || scrollToZoom : true`, the TS `needsNonPassiveWheel`).
//! - `contentElementRef.current.setAttribute('data-zooming', '')` / `removeAttribute` is
//!   [`ZoomGestures::zooming`]; the binding writes the attribute from it. `setZooming(false)` only
//!   *schedules* the removal — the attribute stays on until the 350 ms timer fires (kept exactly).
//! - `contentElementRef.current.hasAttribute('data-pulling')` is [`GestureCtx::pulling`]; the up/abort
//!   tap rule that also reads `data-pull-dismissing` is [`GestureCtx::pull_active`].
//! - `wrapperRef.current.contains(event.target)` is `HitTarget::zoom_wrapper.is_some()`.
//! - `isScrollingRef.current` (a `Lightbox.Slides` swipe/fling in flight) is [`GestureCtx::locked`].
//! - `actionsRef.current.*` are [`ZoomSession`] calls; `whenZoomAnimationSettled(cb)` stores a
//!   [`Deferred`] job, run through [`ZoomGestures::run_deferred`] when the session emits
//!   `SessionEvent::RunDeferred` (or inline when it reports the animation already settled).
//! - `translateCoordinates(event)` (GES-005) uses `GestureCtx.host_rect`.
//! - Timers ([`Timer`]) follow PLAN §3.2: they fire with `due <= t` before an input at `t` and at the
//!   start of a frame. `abort` / `run_deferred` take no timestamp in the frozen interface, so the last
//!   processed event/frame time is kept in `now` and used where ramka's `setTimeout` would start from
//!   the call site.
//! - The Safari magnify path is attached only when the platform route is live
//!   (`'GestureEvent' in window && maxTouchPoints === 0`, GES-633); the adapter delivers
//!   [`MagnifyInput`] only then, so [`GestureCtx::has_gesture_events`] is the gate. Its effect-local
//!   `initialZoom` / `deferredForAnimation` live in the struct and are re-initialised by
//!   [`ZoomGestures::detach`] (the TS `useEffect` closure dies with the listeners).
//! - `disabled` (listeners not attached) is the caller's gate: it simply does not forward events.

use super::session::{Deferred, PinchOrigin, ZoomSession, ZoomSessionDeps};
use crate::gesture_math::{
    ELASTIC_FACTOR, MomentumSample, PINCH_ALIGNMENT_MIN_TRAVEL, ResolvePinchZoomInput,
    compute_momentum_velocity, double_tap_target_zoom, invert_elastic_clamp,
    is_trackpad_pinch_wheel, pinch_finger_alignment, pinch_motion_components, resolve_pinch_zoom,
    scale_zoom,
};
use crate::input::{MagnifyInput, MagnifyPhase, PointerInput, WheelInput};
use crate::js::{distance, hypot, js_max, js_max_all};
use crate::timers::{Timer, earliest_all};
use crate::types::{FrameClock, Ms, Point, PointerKind, Rect};

/// Quiet gap after the last ctrl+wheel / pinch-as-wheel sample treated as lift (L/use-zoom-gestures.ts:25).
pub const WHEEL_PINCH_END_MS: f64 = 120.0;
/// Tap slop: a finger that travels further was a drag, not a tap (L/use-zoom-gestures.ts:164).
pub const TAP_MOVE_THRESHOLD: f64 = 10.0;
/// Max distance between the first tap's `pointerup` and the second down (L/use-zoom-gestures.ts:165).
pub const DOUBLE_TAP_DISTANCE: f64 = 50.0;
/// Velocity sample window, ms (L/use-zoom-gestures.ts:193).
pub const VELOCITY_WINDOW: f64 = 100.0;
/// Screen-space px/s below which a release is not a flick (L/use-zoom-gestures.ts:195).
pub const MOMENTUM_THRESHOLD: f64 = 50.0;
/// Age above which a tracked pointer must be a ghost whose `pointerup` was swallowed (:369).
pub const STALE_POINTER_MS: f64 = 500.0;
/// Delay before `data-zooming` is removed — covers the 300 ms discrete zoom (:276, GES-600).
pub const ZOOMING_CLEAR_MS: f64 = 350.0;

/// Facts the recogniser reads per event.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GestureCtx {
    /// Slides navigation lock.
    pub locked: bool,
    /// Pull gesture owns the pointer.
    pub pulling: bool,
    pub pull_active: bool,
    /// Zoom host rect (client px).
    pub host_rect: Rect,
    pub zoom_step: f64,
    /// ms.
    pub double_click_delay: f64,
    pub scroll_to_zoom: bool,
    pub wheel_sensitivity: f64,
    /// Platform delivers Safari GestureEvents (WebKit profile).
    pub has_gesture_events: bool,
    /// Frames a touch double tap's zoom waits after the frame its touchend reaches (0: at once, the reference's
    /// timing; the binding emulates ramka.dev's 2, see `ZoomGestures::delayed_double_tap`).
    pub touch_double_tap_delay_frames: u64,
    pub deps: ZoomSessionDeps,
}

/// What the handler did with the DOM event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Propagation {
    pub stop: bool,
    pub prevent_default: bool,
}

/// `pinchState.current` (L/use-zoom-gestures.ts:174-191): the two-finger origin snapshot.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct PinchState {
    initial_distance: f64,
    initial_zoom: f64,
    origin_cx: f64,
    origin_cy: f64,
    origin_offset_x: f64,
    origin_offset_y: f64,
    a_id: u32,
    ax: f64,
    ay: f64,
    b_id: u32,
    bx: f64,
    by: f64,
    /// Pinch recogniser has begun — scale may change. Pan runs either way.
    zoom_engaged: bool,
}

/// `wheelPinchRef.current` (:933-937): the unconstrained trackpad-pinch scale accumulator.
#[derive(Clone, Copy, Debug, PartialEq)]
struct WheelPinchSession {
    unconstrained_zoom: f64,
}

/// One pending `data-zooming` removal (`setTimeout` id + deadline). `setZooming(false)` overwrites
/// `zoomingTimerRef` without clearing the previous timeout (:270-279), so several can be in flight.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ZoomingClear {
    id: u64,
    due: Ms,
}

#[derive(Clone, Debug)]
pub struct ZoomGestures {
    // --- pointer gesture state (L/use-zoom-gestures.ts:149-195) ---
    /// `activePointers`: the latest event per pointer id, in arrival order.
    pointers: Vec<PointerInput>,
    last_pointer_down: Ms,
    had_pinch: bool,
    rebase_pan_after_pinch: bool,
    last_was_tap: bool,
    last_tap_pos: Option<Point>,
    tap_candidate: bool,
    tap_start_pos: Option<Point>,
    pending_double_tap: bool,
    double_tap_focal: Option<Point>,
    /// A touch double tap's zoom waiting for ramka.dev's main thread: `(job, core frame of the touchend)`.
    /// Its touchend is handled after the frame's rAF and the React render it causes makes the next frame long
    /// (probes `GES-V8-double-tap-pixel`: touchend handled 15–18 ms late, the next frame 22 ms long), so the
    /// zoom animation starts two frames after the frame the touchend reaches (p = 0 there) when the host
    /// emulates it (`GestureCtx::touch_double_tap_delay_frames`).
    delayed_double_tap: Option<(Deferred, u64)>,
    /// The last core frame number seen (`on_frame`).
    frame_no: u64,
    pinch_state: Option<PinchState>,
    /// `data-zooming` present on Content (GES-600).
    zooming: bool,
    /// Pending clear timeouts, oldest first (:270-279). Overwritten ones keep running in ramka.
    zooming_clears: Vec<ZoomingClear>,
    /// `zoomingTimerRef.current`: the id the last `setZooming(false)` stored — the only cancellable one.
    zooming_clear_ref: Option<u64>,
    next_zooming_clear_id: u64,
    velocity_tracker: Vec<MomentumSample>,
    // --- wheel / trackpad state (:913-945) ---
    gesture_active: bool,
    physical_ctrl: bool,
    wheel_pinch: Option<WheelPinchSession>,
    wheel_pinch_timer: Timer,
    // --- Safari GestureEvent path (effect-local, :1055-1063) ---
    initial_zoom: f64,
    deferred_for_animation: bool,
    /// Last processed input/frame time, ms — the clock a handler-less entry point starts its timers on.
    now: Ms,
}

impl Default for ZoomGestures {
    fn default() -> Self {
        Self::new()
    }
}

impl ZoomGestures {
    /// L/use-zoom-gestures.ts:149-195 (every `useRef` initial value).
    pub fn new() -> Self {
        ZoomGestures {
            pointers: Vec::new(),
            last_pointer_down: 0.0,
            had_pinch: false,
            rebase_pan_after_pinch: false,
            last_was_tap: false,
            last_tap_pos: None,
            tap_candidate: false,
            tap_start_pos: None,
            pending_double_tap: false,
            double_tap_focal: None,
            delayed_double_tap: None,
            frame_no: 0,
            pinch_state: None,
            zooming: false,
            zooming_clears: Vec::new(),
            zooming_clear_ref: None,
            next_zooming_clear_id: 0,
            velocity_tracker: Vec::new(),
            gesture_active: false,
            physical_ctrl: false,
            wheel_pinch: None,
            wheel_pinch_timer: Timer::new(),
            initial_zoom: 1.0,
            deferred_for_animation: false,
            now: 0.0,
        }
    }

    // ---------------------------------------------------------------------------------------------
    // Hook callbacks (the `useCallback` bodies)
    // ---------------------------------------------------------------------------------------------

    /// `clearPointer(id)` (L/use-zoom-gestures.ts:243-247).
    fn clear_pointer(&mut self, id: u32) {
        if let Some(idx) = self.pointers.iter().position(|p| p.id == id) {
            self.pointers.remove(idx);
        }
    }

    /// `replacePointer(event)` (:249-255).
    fn replace_pointer(&mut self, ev: &PointerInput) {
        self.clear_pointer(ev.id);
        self.pointers.push(*ev);
    }

    /// The ghost cleanup repeated in `handlePointerDown` (:392-396 and :404-408).
    fn drop_pointers(&mut self) {
        self.pointers.clear();
        self.pinch_state = None;
        self.had_pinch = false;
        self.rebase_pan_after_pinch = false;
    }

    /// `setZooming(active)` (L/use-zoom-gestures.ts:260-280, GES-600).
    fn set_zooming(&mut self, active: bool) {
        if active {
            // `if (zoomingTimerRef.current) { clearTimeout(...); zoomingTimerRef.current = null; }`
            // Only the ref's timeout is cancelled; an overwritten one was already lost by ramka.
            if let Some(id) = self.zooming_clear_ref.take() {
                self.zooming_clears.retain(|t| t.id != id);
            }
            self.zooming = true;
            return;
        }
        // Delay removal to cover the discrete zoom animation (default 300 ms). ramka does NOT
        // `clearTimeout` here: a second `setZooming(false)` overwrites the ref only, so the first
        // timeout still fires at its own deadline (:270-279).
        self.next_zooming_clear_id += 1;
        let id = self.next_zooming_clear_id;
        self.zooming_clear_ref = Some(id);
        self.zooming_clears.push(ZoomingClear {
            id,
            due: self.now + ZOOMING_CLEAR_MS,
        });
    }

    /// `clearWheelPinchTimer` (:947-952).
    fn clear_wheel_pinch_timer(&mut self) {
        self.wheel_pinch_timer.clear();
    }

    /// `dropWheelPinchSession` (:954-957).
    fn drop_wheel_pinch_session(&mut self) {
        self.clear_wheel_pinch_timer();
        self.wheel_pinch = None;
    }

    /// Fire every module timer whose deadline is `<= now`, earliest first (PLAN §3.2).
    fn fire_timers(&mut self, now: Ms, s: &mut ZoomSession, c: &GestureCtx) {
        loop {
            let zoom_due = earliest_all(self.zooming_clears.iter().map(|t| Some(t.due)));
            let next = match (zoom_due, self.wheel_pinch_timer.due()) {
                (Some(a), Some(b)) => {
                    if b < a {
                        (false, b)
                    } else {
                        (true, a)
                    }
                }
                (Some(a), None) => (true, a),
                (None, Some(b)) => (false, b),
                (None, None) => return,
            };
            if next.1 > now {
                return;
            }
            if next.0 {
                // `zoomingTimerRef` callback: `removeAttribute('data-zooming')` and unconditionally
                // null the ref (:273-276) — even a stale timeout forgets the newer one.
                let idx = self
                    .zooming_clears
                    .iter()
                    .position(|t| t.due == next.1)
                    .expect("zoom_due came from zooming_clears");
                self.zooming_clears.remove(idx);
                self.zooming = false;
                self.zooming_clear_ref = None;
            } else if self.wheel_pinch_timer.fire(now) {
                // `wheelPinchSnapTimerRef` callback (:888-896).
                self.wheel_pinch = None;
                if !s.is_discrete() {
                    s.snap_to_bounds(&c.deps);
                }
            }
        }
    }

    // ---------------------------------------------------------------------------------------------
    // Pointer events — pinch, drag, double-click/tap
    // ---------------------------------------------------------------------------------------------

    /// `handlePointerDown` (L/use-zoom-gestures.ts:319-473). GES-610.
    pub fn pointer_down(
        &mut self,
        ev: &PointerInput,
        s: &mut ZoomSession,
        c: &GestureCtx,
    ) -> Propagation {
        self.now = ev.t;
        self.fire_timers(ev.t, s, c);
        let mut p = Propagation::default();

        // 1. A Lightbox.Slides swipe/fling is in flight — abort, the scroll stays authoritative.
        if c.locked {
            self.abort(s, c);
            return p;
        }

        let zoom = s.get_zoom();

        // 2. Secondary mouse button, or a press outside the transformed zoom wrapper.
        if (ev.kind == PointerKind::Mouse && ev.button != 0) || ev.target.zoom_wrapper.is_none() {
            return p;
        }

        // 3. Pull-to-dismiss is in progress or snapping back (it captured the pointer).
        if c.pulling {
            self.abort(s, c);
            return p;
        }

        // 4. A primary touch on an otherwise empty screen: anything still tracked is a ghost (pull
        //    captured its pointer, so its pointerup never reached us).
        if ev.kind == PointerKind::Touch && ev.is_primary && !self.pointers.is_empty() {
            self.drop_pointers();
        }

        // 5. Stale pointer cleanup: tracked entries older than 500 ms are captured ghosts.
        if !self.pointers.is_empty() {
            let times: Vec<f64> = self.pointers.iter().map(|q| q.t).collect();
            let newest = js_max_all(&times);
            if ev.t - newest > STALE_POINTER_MS {
                self.drop_pointers();
            }
        }

        // 6. At 1x, a finger that already moved is a slide-scroll (or pull), not the start of a pinch.
        if !self.pointers.is_empty() && zoom <= 1.0 && !self.tap_candidate {
            return p;
        }

        // 7. Zoomed: a finger landing catches a coasting/settling image at the live pose.
        if zoom > 1.0 {
            p.stop = true;
            s.catch_settle();
            s.set_dragging(true, &c.deps);
            self.set_zooming(true);
        }

        // 8. Arm a double-tap; the commit waits for the second pointerup (GES-621).
        let now = ev.t;
        let tap_dist = match self.last_tap_pos {
            Some(prev) => hypot(ev.x - prev.x, ev.y - prev.y),
            None => 0.0,
        };
        self.pending_double_tap = self.pointers.is_empty()
            && self.last_was_tap
            && now - self.last_pointer_down < c.double_click_delay
            && tap_dist < DOUBLE_TAP_DISTANCE;
        self.double_tap_focal = if self.pending_double_tap {
            Some(translate_coordinates(c, ev.x, ev.y))
        } else {
            None
        };

        // 9. Tap tracking for this contact.
        self.last_pointer_down = now;
        if self.pointers.is_empty() {
            self.tap_candidate = true;
            self.tap_start_pos = Some(Point::new(ev.x, ev.y));
        } else {
            // Multiple fingers — not a tap.
            self.tap_candidate = false;
            self.tap_start_pos = None;
        }

        // 10.
        self.replace_pointer(ev);

        // 11. Second finger: arm the pinch.
        if self.pointers.len() == 2 {
            // Scroll may have locked between the two downs (racy first scroll event).
            if c.locked {
                self.abort(s, c);
                return p;
            }
            // A pinch invalidates both tap tracking and double-tap timing.
            self.last_pointer_down = 0.0;
            self.tap_candidate = false;
            self.tap_start_pos = None;
            self.pending_double_tap = false;
            self.double_tap_focal = None;
            // A discrete zoom owns the transform — never arm against it mid-flight; queue the arm.
            if s.is_discrete() {
                if let Some(job) = s.when_zoom_animation_settled(Deferred::ArmPinch) {
                    self.run_deferred(job, s, c);
                }
                return p;
            }
            // Live pinch takes over any in-flight rAF zoom snap-back.
            s.cancel_zoom_animation();
            s.stop_zoom_snap();
            s.set_dragging(true, &c.deps);
            self.set_zooming(true);
            self.pinch_state = Some(capture_pinch_origin(&self.pointers, s, c));
            self.had_pinch = true;
            self.rebase_pan_after_pinch = false;
            self.velocity_tracker.clear();
        }
        p
    }

    /// `handlePointerMove` (L/use-zoom-gestures.ts:486-640). GES-612.
    pub fn pointer_move(
        &mut self,
        ev: &PointerInput,
        s: &mut ZoomSession,
        c: &GestureCtx,
    ) -> Propagation {
        self.now = ev.t;
        self.fire_timers(ev.t, s, c);
        let mut p = Propagation::default();

        // 1. Scroll / pull won — never continue a pinch/pan that started before.
        if c.locked {
            self.abort(s, c);
            return p;
        }
        if c.pulling {
            self.abort(s, c);
            return p;
        }

        let zoom = s.get_zoom();
        let existing = self.pointers.iter().find(|q| q.id == ev.id).copied();

        // 3. Invalidate the tap candidate once the finger travels past the slop.
        if self.tap_candidate
            && let Some(start) = self.tap_start_pos
        {
            let dx = ev.x - start.x;
            let dy = ev.y - start.y;
            if hypot(dx, dy) > TAP_MOVE_THRESHOLD {
                self.tap_candidate = false;
                self.tap_start_pos = None;
                // At 1x a moved finger is slide-scroll, not zoom. Drop tracking so a second
                // finger can't pair into a pinch mid-swipe. Never during/after a pinch.
                if zoom <= 1.0
                    && self.pointers.len() <= 1
                    && !self.had_pinch
                    && self.pinch_state.is_none()
                {
                    self.pointers.clear();
                    return p;
                }
            }
        }

        // 4. Two-finger pinch + pan (pan follows the centroid immediately, zoom waits for a pinch).
        if self.pointers.len() == 2 && self.pinch_state.is_some() {
            p.stop = true;
            self.replace_pointer(ev);

            let mut origin = self.pinch_state.expect("checked above");
            let current_dist = distance(
                self.pointers[0].x,
                self.pointers[0].y,
                self.pointers[1].x,
                self.pointers[1].y,
            );
            let c0 = translate_coordinates(c, self.pointers[0].x, self.pointers[0].y);
            let c1 = translate_coordinates(c, self.pointers[1].x, self.pointers[1].y);
            let a = self
                .pointers
                .iter()
                .find(|q| q.id == origin.a_id)
                .copied()
                .unwrap_or(self.pointers[0]);
            let b = self
                .pointers
                .iter()
                .find(|q| q.id == origin.b_id)
                .copied()
                .unwrap_or(self.pointers[1]);
            // minTravel omitted in the TS: PINCH_ALIGNMENT_MIN_TRAVEL (L/gesture-math.ts:426).
            let alignment = pinch_finger_alignment(
                origin.ax,
                origin.ay,
                a.x,
                a.y,
                origin.bx,
                origin.by,
                b.x,
                b.y,
                PINCH_ALIGNMENT_MIN_TRAVEL,
            );
            let motion = pinch_motion_components(
                origin.ax, origin.ay, a.x, a.y, origin.bx, origin.by, b.x, b.y,
            );
            let resolved = resolve_pinch_zoom(ResolvePinchZoomInput {
                initial_zoom: origin.initial_zoom,
                initial_distance: origin.initial_distance,
                current_distance: current_dist,
                engaged: origin.zoom_engaged,
                alignment,
                pan_travel: motion.pan,
            });
            if resolved.engaged && !origin.zoom_engaged {
                origin.zoom_engaged = true;
                origin.initial_distance = resolved.baseline_distance;
                self.pinch_state = Some(origin);
            }
            s.apply_pinch_pan(
                resolved.zoom,
                PinchOrigin {
                    zoom: origin.initial_zoom,
                    offset_x: origin.origin_offset_x,
                    offset_y: origin.origin_offset_y,
                    centroid: Point::new(origin.origin_cx, origin.origin_cy),
                },
                Point::new((c0.x + c1.x) / 2.0, (c0.y + c1.y) / 2.0),
                ev.kind == PointerKind::Touch,
                &c.deps,
            );

            // Centroid velocity — a spread without translation stays ~0.
            let now = ev.t;
            self.velocity_tracker.push(MomentumSample {
                x: (self.pointers[0].x + self.pointers[1].x) / 2.0,
                y: (self.pointers[0].y + self.pointers[1].y) / 2.0,
                t: now,
            });
            while let Some(first) = self.velocity_tracker.first().copied() {
                if now - first.t > VELOCITY_WINDOW {
                    self.velocity_tracker.remove(0);
                } else {
                    break;
                }
            }
            return p;
        }

        // 5. Single-pointer drag for panning — elastic past bounds (touch + mouse).
        if zoom > 1.0
            && let Some(existing) = existing
        {
            p.stop = true;
            if self.pointers.len() == 1 {
                // A discrete zoom owns the transform — absorb samples, don't pan against it.
                if s.is_discrete() {
                    self.replace_pointer(ev);
                    return p;
                }
                if self.rebase_pan_after_pinch {
                    // Pinch just broke to one finger — glue the pan origin to this sample.
                    self.rebase_pan_after_pinch = false;
                    self.had_pinch = false;
                    self.velocity_tracker.clear();
                    self.replace_pointer(ev);
                    return p;
                }

                let is_touch = ev.kind == PointerKind::Touch;
                s.change_offsets(
                    (existing.x - ev.x) / zoom,
                    (existing.y - ev.y) / zoom,
                    true,
                    is_touch,
                    &c.deps,
                );
                // Track positions for the momentum calculation on release.
                let now = ev.t;
                self.velocity_tracker.push(MomentumSample {
                    x: ev.x,
                    y: ev.y,
                    t: now,
                });
                while let Some(first) = self.velocity_tracker.first().copied() {
                    if now - first.t > VELOCITY_WINDOW {
                        self.velocity_tracker.remove(0);
                    } else {
                        break;
                    }
                }
            }
            self.replace_pointer(ev);
        }
        p
    }

    /// `handlePointerUp` (L/use-zoom-gestures.ts:642-763), also `pointercancel`. GES-620.
    pub fn pointer_up(&mut self, ev: &PointerInput, s: &mut ZoomSession, c: &GestureCtx) {
        self.now = ev.t;
        self.fire_timers(ev.t, s, c);

        // Already finalized (e.g. document capture ran before the element bubble).
        if !self.pointers.iter().any(|q| q.id == ev.id) {
            return;
        }

        // Pinch pair breaking: 2→1 starts the zoom rubber-band, 2→0 bakes a full settle.
        let leaving_pinch = self.pointers.len() >= 2 && self.pointers.iter().any(|q| q.id == ev.id);
        if leaving_pinch {
            self.pinch_state = None;
            // Keep centroid samples: a quick 2→0 lift can coast from them.
        }
        self.clear_pointer(ev.id);
        if leaving_pinch && self.pointers.len() == 1 {
            s.start_zoom_snap(&c.deps);
            // Remaining finger can pan immediately after one rebase sample.
            self.rebase_pan_after_pinch = true;
        }

        if self.pointers.is_empty() {
            self.rebase_pan_after_pinch = false;
            // Pull captured the pointer on Content — this up may arrive while data-pulling is set.
            let pull_active = c.pulling || c.pull_active;
            let was_tap = self.tap_candidate && !pull_active;
            let was_pinch = self.had_pinch;

            // Commit a deferred double-tap only if this second touch ended as a stationary tap.
            if self.pending_double_tap && was_tap && !was_pinch {
                self.pending_double_tap = false;
                let focal = self.double_tap_focal;
                self.double_tap_focal = None;
                self.last_was_tap = false;
                self.last_tap_pos = None;
                self.last_pointer_down = 0.0;
                self.tap_candidate = false;
                self.tap_start_pos = None;
                s.set_dragging(false, &c.deps);

                let zoom = s.get_zoom();
                let target_zoom =
                    double_tap_target_zoom(zoom, c.deps.min_zoom, c.deps.max_zoom, c.zoom_step);
                let job = Deferred::DoubleTap {
                    target: target_zoom,
                    focal,
                };
                if ev.kind == PointerKind::Touch && c.touch_double_tap_delay_frames > 0 {
                    self.delayed_double_tap = Some((job, self.frame_no));
                } else if let Some(job) = s.when_zoom_animation_settled(job) {
                    self.run_deferred(job, s, c);
                }
                return;
            }
            self.pending_double_tap = false;
            self.double_tap_focal = None;

            // Finalize tap detection: was this a clean single-finger tap?
            self.last_was_tap = was_tap;
            self.last_tap_pos = if was_tap {
                Some(Point::new(ev.x, ev.y))
            } else {
                None
            };
            self.tap_candidate = false;
            self.tap_start_pos = None;

            // Final release: bake+settle FIRST, then clear dragging UI.
            self.had_pinch = false;
            let release_zoom = s.get_zoom();
            let zoom_out_of_bounds =
                release_zoom < c.deps.min_zoom || release_zoom > c.deps.max_zoom;
            let mut coasting = false;
            if release_zoom > 1.0 || zoom_out_of_bounds {
                let touch = ev.kind == PointerKind::Touch;
                let last = self.velocity_tracker.last().copied();
                let fresh = match last {
                    Some(last) => ev.t - last.t <= VELOCITY_WINDOW,
                    None => false,
                };
                let vel = if fresh {
                    compute_momentum_velocity(
                        &self.velocity_tracker,
                        release_zoom,
                        MOMENTUM_THRESHOLD,
                    )
                } else {
                    None
                };
                coasting = s.momentum_pan(
                    vel.map(|v| v.vx).unwrap_or(0.0),
                    vel.map(|v| v.vy).unwrap_or(0.0),
                    touch,
                    &c.deps,
                );
            }
            // Safety net for the no-motion cases momentumPan rejected — no-op when at rest.
            if !coasting && (was_pinch || zoom_out_of_bounds) {
                s.snap_to_bounds(&c.deps);
                coasting = s.is_settling();
            }
            // UI-only: data-dragging / cursor.
            s.set_dragging(false, &c.deps);
            if !coasting && !s.is_settling() {
                // At-rest release — sync the store now that no animation will start.
                s.commit_pose();
            }
            self.velocity_tracker.clear();
            self.set_zooming(false);
        }
    }

    // ---------------------------------------------------------------------------------------------
    // Wheel / trackpad
    // ---------------------------------------------------------------------------------------------

    /// `handleWheel` (L/use-zoom-gestures.ts:806-894). GES-631.
    pub fn wheel(&mut self, ev: &WheelInput, s: &mut ZoomSession, c: &GestureCtx) -> Propagation {
        self.wheel_at(ev, s, c, ev.t)
    }

    /// [`Self::wheel`] whose handler runs at `dispatch` (≥ `ev.t`): the 120 ms pinch-end `setTimeout` starts
    /// when the handler runs, not at the event's timestamp (ramka's wheel listener is non-passive, so Chrome
    /// dispatches it rAF-aligned on the main thread).
    pub fn wheel_at(
        &mut self,
        ev: &WheelInput,
        s: &mut ZoomSession,
        c: &GestureCtx,
        dispatch: Ms,
    ) -> Propagation {
        self.now = ev.t;
        self.fire_timers(ev.t, s, c);
        let mut p = Propagation::default();

        // Defer to an in-flight Lightbox.Slides scroll.
        if c.locked {
            return p;
        }

        let zoom = s.get_zoom();

        // A discrete zoom owns the transform — swallow all wheel input until it settles.
        if s.is_discrete() {
            // Don't let a pending pinch-as-wheel snap tear the discrete animation.
            self.drop_wheel_pinch_session();
            p.prevent_default = needs_non_passive_wheel(c, zoom);
            p.stop = true;
            return p;
        }

        // Skip ctrlKey+wheel during an active Safari trackpad pinch gesture.
        let should_zoom = (ev.ctrl && !self.gesture_active) || c.scroll_to_zoom;

        if should_zoom && ev.delta_y.abs() > ev.delta_x.abs() {
            p.prevent_default = needs_non_passive_wheel(c, zoom);
            p.stop = true;
            let focal = translate_coordinates(c, ev.x, ev.y);
            // Synthesized ctrlKey (no Control keydown) = trackpad pinch.
            if is_trackpad_pinch_wheel(ev.ctrl, self.physical_ctrl) {
                if self.wheel_pinch.is_none() {
                    // Snap-back poses are already elastic-compressed: seed from the inverse.
                    s.catch_settle();
                    let seed = invert_elastic_clamp(
                        s.get_zoom(),
                        c.deps.min_zoom,
                        c.deps.max_zoom,
                        ELASTIC_FACTOR,
                    );
                    self.wheel_pinch = Some(WheelPinchSession {
                        unconstrained_zoom: seed,
                    });
                }
                let next = {
                    let session = self.wheel_pinch.as_mut().expect("seeded above");
                    session.unconstrained_zoom =
                        scale_zoom(session.unconstrained_zoom, -ev.delta_y, c.wheel_sensitivity);
                    session.unconstrained_zoom
                };
                s.change_zoom(next, true, Some(focal), true, &c.deps);
                self.clear_wheel_pinch_timer();
                self.wheel_pinch_timer.start(dispatch, WHEEL_PINCH_END_MS);
            } else {
                self.drop_wheel_pinch_session();
                s.change_zoom(
                    scale_zoom(zoom, -ev.delta_y, c.wheel_sensitivity),
                    true,
                    Some(focal),
                    false,
                    &c.deps,
                );
            }
            return p;
        }

        if zoom > 1.0 {
            p.prevent_default = needs_non_passive_wheel(c, zoom);
            p.stop = true;
            if !c.scroll_to_zoom {
                // Screen-space 1:1 pan, like mouse drag: offsets live under the zoom scale.
                s.change_offsets(ev.delta_x / zoom, ev.delta_y / zoom, false, false, &c.deps);
            }
        }
        p
    }

    /// Safari `gesturestart` / `gesturechange` / `gestureend` (L/use-zoom-gestures.ts:1024-1078).
    /// GES-633.
    pub fn magnify(
        &mut self,
        ev: &MagnifyInput,
        s: &mut ZoomSession,
        c: &GestureCtx,
    ) -> Propagation {
        self.now = ev.t;
        self.fire_timers(ev.t, s, c);
        let mut p = Propagation::default();
        // `useGestureEventZoom`: no listener at all off the WebKit trackpad route.
        if !c.has_gesture_events {
            return p;
        }

        match ev.phase {
            MagnifyPhase::Begin => {
                // Always swallow the native page-zoom gesture over the lightbox.
                p.prevent_default = true;
                // A Lightbox.Slides swipe/fling is in flight — leave `gestureActive` false.
                if c.locked {
                    return p;
                }
                self.gesture_active = true;
                self.deferred_for_animation = s.is_discrete();
                if self.deferred_for_animation {
                    self.initial_zoom = s.get_zoom();
                } else {
                    s.catch_settle();
                    self.initial_zoom = invert_elastic_clamp(
                        s.get_zoom(),
                        c.deps.min_zoom,
                        c.deps.max_zoom,
                        ELASTIC_FACTOR,
                    );
                }
            }
            MagnifyPhase::Change => {
                p.prevent_default = true;
                // Gesture never started (suppressed mid-scroll) — don't zoom.
                if !self.gesture_active || c.locked {
                    self.gesture_active = false;
                    return p;
                }
                let Some(scale) = ev.scale else {
                    return p;
                };
                if self.deferred_for_animation {
                    // Animation still owns the transform — ignore this sample.
                    if s.is_discrete() {
                        return p;
                    }
                    // Settled mid-gesture: rebase so `initialZoom * scale` equals the settled zoom.
                    self.deferred_for_animation = false;
                    self.initial_zoom = invert_elastic_clamp(
                        s.get_zoom(),
                        c.deps.min_zoom,
                        c.deps.max_zoom,
                        ELASTIC_FACTOR,
                    ) / js_max(scale, 1e-6);
                }
                let target = self.initial_zoom * scale;
                let focal = translate_coordinates(c, ev.x, ev.y);
                s.change_zoom(target, true, Some(focal), true, &c.deps);
            }
            MagnifyPhase::End => {
                p.prevent_default = true;
                if !self.gesture_active {
                    return p;
                }
                self.gesture_active = false;
                // Never activated (animation outlived the pinch) — nothing to snap.
                if self.deferred_for_animation {
                    self.deferred_for_animation = false;
                    return p;
                }
                s.snap_to_bounds(&c.deps);
            }
        }
        p
    }

    /// Physical Control key down/up (L/use-zoom-gestures.ts:898-906). GES-630.
    pub fn physical_ctrl(&mut self, down: bool) {
        self.physical_ctrl = down;
    }

    /// `window.addEventListener('blur', onReset)` (L/use-zoom-gestures.ts:907-909). GES-630.
    pub fn window_blur(&mut self) {
        self.physical_ctrl = false;
    }

    /// `abortZoomInteraction` (L/use-zoom-gestures.ts:283-317). GES-601.
    pub fn abort(&mut self, s: &mut ZoomSession, c: &GestureCtx) {
        // Elastic overshoot can outlive the pinch flags — snap now; the final pointerup may never come.
        let current_zoom = s.get_zoom();
        let zoom_out_of_bounds = current_zoom < c.deps.min_zoom || current_zoom > c.deps.max_zoom;
        let needs_snap = self.pinch_state.is_some() || self.had_pinch || zoom_out_of_bounds;
        let had_zoom_gesture = needs_snap || !self.pointers.is_empty();
        self.pointers.clear();
        self.pinch_state = None;
        self.had_pinch = false;
        self.rebase_pan_after_pinch = false;
        self.tap_candidate = false;
        self.tap_start_pos = None;
        self.pending_double_tap = false;
        self.double_tap_focal = None;
        // Pull/scroll stole the gesture — never let it count as tap 1 of a double-tap.
        self.last_was_tap = false;
        self.last_tap_pos = None;
        self.last_pointer_down = 0.0;
        self.velocity_tracker.clear();
        // Clear dragging BEFORE snapping — this gesture is dead, the snap must upgrade to a settle.
        if had_zoom_gesture {
            s.set_dragging(false, &c.deps);
            self.set_zooming(false);
        }
        if needs_snap {
            s.snap_to_bounds(&c.deps);
        }
    }

    /// A [`Deferred`] job whose zoom animation settled (`whenZoomAnimationSettled(cb)` payloads).
    pub fn run_deferred(&mut self, job: Deferred, s: &mut ZoomSession, c: &GestureCtx) {
        match job {
            // L/use-zoom-gestures.ts:440-452 — queued pinch arm, anchored at the fingers' fresh positions.
            Deferred::ArmPinch => {
                if self.pointers.len() != 2 || self.pinch_state.is_some() || c.locked {
                    return;
                }
                s.stop_zoom_snap();
                s.set_dragging(true, &c.deps);
                self.set_zooming(true);
                self.pinch_state = Some(capture_pinch_origin(&self.pointers, s, c));
                self.had_pinch = true;
                self.rebase_pan_after_pinch = false;
                self.velocity_tracker.clear();
            }
            // L/use-zoom-gestures.ts:697-709 — `runDoubleTap`.
            Deferred::DoubleTap { target, focal } => {
                // Flag the zoom in flight, then schedule its delayed removal.
                self.set_zooming(true);
                match focal {
                    Some(focal) => s.change_zoom(target, false, Some(focal), false, &c.deps),
                    None => s.change_zoom(target, false, None, false, &c.deps),
                }
                self.set_zooming(false);
            }
        }
    }

    /// Timers (350 ms `zooming` clear, 120 ms wheel-pinch end) at the frame time. GES-600, GES-631.
    pub fn on_frame(&mut self, fc: FrameClock, s: &mut ZoomSession, c: &GestureCtx) {
        self.now = fc.now;
        self.frame_no = fc.frame;
        if self
            .delayed_double_tap
            .is_some_and(|(_, f)| fc.frame >= f + c.touch_double_tap_delay_frames)
            && let Some((job, _)) = self.delayed_double_tap.take()
            && let Some(job) = s.when_zoom_animation_settled(job)
        {
            self.run_deferred(job, s, c);
        }
        self.fire_timers(fc.now, s, c);
    }

    /// `data-zooming` is present on Content. GES-600.
    pub fn zooming(&self) -> bool {
        self.zooming
    }

    /// Earliest armed timer (all are `setTimeout`s on the lightbox clock).
    pub fn next_deadline(&self) -> Option<Ms> {
        earliest_all(
            self.zooming_clears
                .iter()
                .map(|t| Some(t.due))
                .chain([self.wheel_pinch_timer.due()]),
        )
    }

    /// Listener cleanup (L/use-zoom-gestures.ts:1080-1103): drop tracking and `data-zooming`.
    pub fn detach(&mut self, s: &mut ZoomSession) {
        let _ = s;
        self.pointers.clear();
        self.last_pointer_down = 0.0;
        self.had_pinch = false;
        self.pinch_state = None;
        self.rebase_pan_after_pinch = false;
        // `if (zoomingTimerRef.current) { clearTimeout(...); zoomingTimerRef.current = null; }` — only
        // the ref's timeout; overwritten ones keep running (:1109-1112).
        if let Some(id) = self.zooming_clear_ref.take() {
            self.zooming_clears.retain(|t| t.id != id);
        }
        self.wheel_pinch_timer.clear();
        self.wheel_pinch = None;
        // Physical-Control effect cleanup (:912-917): `physicalCtrlRef.current = false`.
        self.physical_ctrl = false;
        // `contentEl?.removeAttribute('data-zooming')`.
        self.zooming = false;
        // The Safari gesture effect's closure state dies with the listener set.
        self.initial_zoom = 1.0;
        self.deferred_for_animation = false;
    }
}

// -------------------------------------------------------------------------------------------------
// Free helpers
// -------------------------------------------------------------------------------------------------

/// `translateCoordinates(event)` (L/use-zoom-gestures.ts:203-214, GES-005).
fn translate_coordinates(c: &GestureCtx, x: f64, y: f64) -> Point {
    let rect: Rect = c.host_rect;
    Point::new(
        x - rect.left - rect.width / 2.0,
        y - rect.top - rect.height / 2.0,
    )
}

/// `capturePinchOrigin(pts)` (L/use-zoom-gestures.ts:217-240). GES-611.
fn capture_pinch_origin(pts: &[PointerInput], s: &ZoomSession, c: &GestureCtx) -> PinchState {
    let d = distance(pts[0].x, pts[0].y, pts[1].x, pts[1].y);
    let c0 = translate_coordinates(c, pts[0].x, pts[0].y);
    let c1 = translate_coordinates(c, pts[1].x, pts[1].y);
    let offsets = s.get_pose();
    PinchState {
        initial_distance: js_max(d, 1.0),
        initial_zoom: s.get_zoom(),
        origin_cx: (c0.x + c1.x) / 2.0,
        origin_cy: (c0.y + c1.y) / 2.0,
        origin_offset_x: offsets.offset_x,
        origin_offset_y: offsets.offset_y,
        a_id: pts[0].id,
        ax: pts[0].x,
        ay: pts[0].y,
        b_id: pts[1].id,
        bx: pts[1].x,
        by: pts[1].y,
        zoom_engaged: false,
    }
}

/// `needsNonPassiveWheel` (L/use-zoom-gestures.ts:962-964, GES-632): the port treats a `preventDefault`
/// on a passive listener as ineffective.
fn needs_non_passive_wheel(c: &GestureCtx, zoom: f64) -> bool {
    if c.has_gesture_events {
        zoom > 1.0 || c.scroll_to_zoom
    } else {
        true
    }
}

#[cfg(test)]
#[path = "gestures_tests.rs"]
mod tests;
