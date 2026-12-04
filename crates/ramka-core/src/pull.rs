//! Port of `L/use-pull-to-dismiss.ts` (+ `L/lightbox-pull-runtime.tsx`): touch path (guards, 6 px lock +
//! re-anchor, 5-sample velocity, dismiss rule, 270 ms snap-back with spring `linear()` easing) and wheel path
//! (90/50 ms shared timer slot, ≥3 events, cross-axis filter, horizontal latch, tail), reset on open edge.
//!
//! Spec: GES-800…860, STY-016, STY-031, AT-E26/E27. Owner: **C-PULL**. Time: event `t` / lightbox ms.
//! Fields private (owned by C-PULL); type stays `Clone + Debug`.
//!
//! Porting notes (all DOM mutation becomes data, per PLAN §3.3/§4.5):
//! - `contentRef` attributes are [PullView] (`data-pulling` / `data-pull-snapping` /
//!   `data-pull-dismissing`, STY-016); Backdrop mirrors them (STY-018) and the three CSS vars become
//!   [PullView::progress] / [PullView::snap_vars] (STY-031).
//! - `target.style.transform` becomes [PullView::transform]; the WAAPI snap-back animation is sampled on
//!   the frame clock (GES-809: x(t) = x0·(1 − e(t)), y(t) = y0·(1 − e(t)), s(t) = s0 + (1 − s0)·e(t)),
//!   started at the event/timer time that called `snapBack`. `supportsLinearEasing` is always true
//!   (SKP: the `cubic-bezier(0.33, 1, 0.68, 1)` fallback is not ported — the port always has `linear()`).
//! - `el.setPointerCapture(id)` / `onClose()` / the Slides `overflow-x` lock become [PullEffect]s
//!   (`SetCarouselScroll(false)` = user scrolling disabled, `true` = restored).
//! - Timers are the lightbox clock ([Timer]), one shared `wheelIdleRef` slot exactly like the TS
//!   (idle-end 90 ms / tail 50 ms / unlock 90 ms; each restart cancels the previous). Per PLAN §3.2 they
//!   are fired with `due <= now` before an input at `t` and at the start of a frame.
//! - No wall clock: `prefers-reduced-motion` is [PullCtx::reduced_motion] (sampled by the caller).
//! - `PULL_IGNORED_TARGET_SELECTOR` (L/use-pull-to-dismiss.ts:49-72) is the arbiter's `HitTarget::no_pull`
//!   flag (GES-801); `stageRef.contains(target)` is `HitTarget::in_stage`.

use crate::easing::Easing;
use crate::input::{PointerInput, TouchInput, WheelInput};
use crate::js::clamp;
use crate::pull_math::{
    PullSample, compute_pull_transform, compute_pull_velocity, resolve_drag_axis,
    should_dismiss_pull, spring_easing_linear, wheel_axis,
};
use crate::timers::Timer;
use crate::types::{Axis, FrameClock, Ms, PointerKind};
use crate::view::PullTransformView;

// L/use-pull-to-dismiss.ts:24
pub const DIRECTION_LOCK_DISTANCE: f64 = 6.0;
// L/use-pull-to-dismiss.ts:25
pub const DISMISS_DISTANCE: f64 = 100.0;
// L/use-pull-to-dismiss.ts:26
pub const DISMISS_VELOCITY: f64 = 400.0;
// L/use-pull-to-dismiss.ts:27
pub const SNAP_DURATION: f64 = 270.0;
// L/use-pull-to-dismiss.ts:31
pub const SNAP_DAMPING: f64 = 1.0;
// L/use-pull-to-dismiss.ts:32
pub const SNAP_SETTLE: f64 = 7.5;
// L/use-pull-to-dismiss.ts:39
pub const MAX_SNAP_VELOCITY: f64 = 2.5;
// L/use-pull-to-dismiss.ts:40
pub const MIN_SCALE: f64 = 0.85;
// L/use-pull-to-dismiss.ts:41
pub const VELOCITY_SAMPLES: usize = 5;
// L/use-pull-to-dismiss.ts:597
pub const WHEEL_IDLE_END: f64 = 90.0;
// L/use-pull-to-dismiss.ts:601
pub const WHEEL_STREAM_GAP: f64 = 50.0;
// L/use-pull-to-dismiss.ts:605
pub const MIN_WHEEL_EVENTS: u32 = 3;
// L/use-pull-to-dismiss.ts:609
pub const WHEEL_CROSS_AXIS_RATIO: f64 = 2.0;
// L/use-pull-to-dismiss.ts:610
pub const WHEEL_CROSS_AXIS_FLOOR: f64 = 4.0;

/// Facts pull reads from other machines (GES-801 guards).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PullCtx {
    /// Content `pullToClose` and mounted/open.
    pub enabled: bool,
    /// Active slide committed zoom.
    pub zoom: f64,
    /// `data-zooming` (pinch in progress).
    pub zooming: bool,
    /// Slides navigation lock.
    pub locked: bool,
    pub has_stage: bool,
    /// Index of the active item (drag target).
    pub drag_target: Option<usize>,
    pub reduced_motion: bool,
}

/// Cross-machine writes requested by pull.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PullEffect {
    /// `requestClose` (dismiss committed; focus hint off).
    RequestClose,
    /// Enable/disable carousel user scroll (`touch-action` swap).
    SetCarouselScroll(bool),
    /// `setPointerCapture(id)`.
    CapturePointer(u32),
    /// `preventDefault` the current touchmove.
    SuppressTouchMove,
}

/// Pull observables (data attributes + CSS vars).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PullView {
    pub pulling: bool,
    pub snapping: bool,
    pub dismissing: bool,
    pub progress: Option<f64>,
    /// `(--lightbox-pull-snap-duration ms, --lightbox-pull-snap-easing)`.
    pub snap_vars: Option<(f64, Easing)>,
    pub target: Option<usize>,
    pub transform: Option<PullTransformView>,
}

/// Which callback owns the shared `wheelIdleRef` timer slot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum WheelTimerKind {
    /// `scheduleWheelIdle` → `finishWheel(false)` (90 ms).
    #[default]
    Idle,
    /// `armWheelTail` → drop the tail latch + unlock the Slides lock (50 ms).
    Tail,
    /// `scheduleSlidesUnlock` after a committed wheel dismiss (90 ms).
    Unlock,
}

/// One WAAPI snap-back animation, sampled on the frame clock instead of the compositor.
#[derive(Clone, Debug)]
struct SnapAnimation {
    /// Creation time (event `t` / timer callback time) = `animation.startTime`.
    start: Ms,
    duration: Ms,
    /// The pose the animation starts from (the pull's last applied transform).
    from: PullTransformView,
    easing: Easing,
}

#[derive(Clone, Debug)]
pub struct Pull {
    // --- touch gesture state (L/use-pull-to-dismiss.ts:196-226) ---
    pointer_id: Option<u32>,
    start_x: f64,
    start_y: f64,
    direction: Axis,
    velocity_history: Vec<PullSample>,
    is_pulling: bool,
    animation: Option<SnapAnimation>,
    drag_target: Option<usize>,
    dismissed_target: Option<usize>,
    last_applied_y: f64,
    // --- published state (Content + mirrored Backdrop) ---
    transform: Option<PullTransformView>,
    pulling_attr: bool,
    snapping_attr: bool,
    dismissing_attr: bool,
    progress: Option<f64>,
    snap_vars: Option<(f64, Easing)>,
    // --- wheel gesture state (L/use-pull-to-dismiss.ts:218-246) ---
    wheel_dir: Axis,
    wheel_pull_x: f64,
    wheel_pull_y: f64,
    wheel_count: u32,
    wheel_dismissed: bool,
    wheel_tail: bool,
    wheel_locked_by_scroll: bool,
    last_wheel_time: Ms,
    carousel_locked: bool,
    wheel_timer: Timer,
    wheel_timer_kind: WheelTimerKind,
    effects: Vec<PullEffect>,
}

impl Default for Pull {
    fn default() -> Self {
        Self::new()
    }
}

impl Pull {
    pub fn new() -> Self {
        Pull {
            pointer_id: None,
            start_x: 0.0,
            start_y: 0.0,
            direction: Axis::None,
            velocity_history: Vec::new(),
            is_pulling: false,
            animation: None,
            drag_target: None,
            dismissed_target: None,
            last_applied_y: 0.0,
            transform: None,
            pulling_attr: false,
            snapping_attr: false,
            dismissing_attr: false,
            progress: None,
            snap_vars: None,
            wheel_dir: Axis::None,
            wheel_pull_x: 0.0,
            wheel_pull_y: 0.0,
            wheel_count: 0,
            wheel_dismissed: false,
            wheel_tail: false,
            wheel_locked_by_scroll: false,
            last_wheel_time: 0.0,
            carousel_locked: false,
            wheel_timer: Timer::new(),
            wheel_timer_kind: WheelTimerKind::Idle,
            effects: Vec::new(),
        }
    }

    // -------------------------------------------------------------------------------------------
    // State helpers (the hook's `useCallback` bodies)
    // -------------------------------------------------------------------------------------------

    /// L/use-pull-to-dismiss.ts:230-237 `lockSlidesScroll` (user scroll off; `overflow-x: hidden`).
    fn lock_slides(&mut self) {
        if self.carousel_locked {
            return;
        }
        self.carousel_locked = true;
        self.effects.push(PullEffect::SetCarouselScroll(false));
    }

    /// L/use-pull-to-dismiss.ts:239-245 `unlockSlidesScroll` (restore the previous `overflow-x`).
    fn unlock_slides(&mut self) {
        if !self.carousel_locked {
            return;
        }
        self.carousel_locked = false;
        self.effects.push(PullEffect::SetCarouselScroll(true));
    }

    /// L/use-pull-to-dismiss.ts:247-254 `cleanup` — `dragTargetRef` is deliberately kept (snap-back needs it).
    fn cleanup(&mut self) {
        self.pointer_id = None;
        self.direction = Axis::None;
        self.velocity_history.clear();
        self.is_pulling = false;
    }

    /// L/use-pull-to-dismiss.ts:256-274 `applyTransform`.
    fn apply_transform(&mut self, raw_delta_x: f64, raw_delta_y: f64) {
        if self.drag_target.is_none() {
            return;
        }
        let t = compute_pull_transform(raw_delta_x, raw_delta_y, DISMISS_DISTANCE, MIN_SCALE);
        self.transform = Some(PullTransformView {
            x: t.x,
            y: t.y,
            scale: t.scale,
        });
        self.last_applied_y = t.y;
        // `contentRef` and `backdropRef` both get the var (STY-031).
        self.progress = Some(t.progress);
    }

    /// L/use-pull-to-dismiss.ts:276-292 `clearTransform`.
    fn clear_transform(&mut self) {
        if self.drag_target.is_some() {
            self.drag_target = None;
        }
        self.last_applied_y = 0.0;
        self.transform = None;
        self.pulling_attr = false;
        self.snapping_attr = false;
        self.progress = None;
        self.snap_vars = None;
    }

    /// L/use-pull-to-dismiss.ts:403-421 `resetDismissState` (idempotent).
    fn reset_dismiss_state(&mut self) {
        self.wheel_dismissed = false;
        self.wheel_tail = false;
        self.unlock_slides();
        // The dismissed element's inline transform is cleared; the index is all the port holds.
        if self.dismissed_target.is_some() {
            self.dismissed_target = None;
            self.transform = None;
        }
        self.pulling_attr = false;
        self.snapping_attr = false;
        self.dismissing_attr = false;
        self.progress = None;
        self.snap_vars = None;
    }

    /// L/use-pull-to-dismiss.ts:294-394 `snapBack(velocity)`, started at `t`.
    fn snap_back(&mut self, t: Ms, velocity: f64, c: &PullCtx) {
        let release_y = self.last_applied_y;
        // L/use-pull-to-dismiss.ts:303-307 — reduced motion queried now.
        let duration = if c.reduced_motion { 0.0 } else { SNAP_DURATION };

        // L/use-pull-to-dismiss.ts:315-320
        let normalized_velocity = if duration > 0.0 && release_y.abs() > 1.0 {
            clamp(
                (velocity * (duration / 1000.0)) / release_y,
                -MAX_SNAP_VELOCITY,
                MAX_SNAP_VELOCITY,
            )
        } else {
            0.0
        };

        // L/use-pull-to-dismiss.ts:326-330 — always the spring easing (no fallback, SKP).
        let (stops, _css) =
            spring_easing_linear(normalized_velocity, SNAP_DAMPING, SNAP_SETTLE, 40);
        let snap_easing = Easing::Stops(stops);

        // L/use-pull-to-dismiss.ts:336-344
        self.snap_vars = Some((duration, snap_easing.clone()));
        self.pulling_attr = false;
        self.snapping_attr = true;
        self.progress = Some(0.0);

        if self.drag_target.is_none() {
            // L/use-pull-to-dismiss.ts:346-352 — the vars are left published (ramka quirk).
            self.drag_target = None;
            self.snapping_attr = false;
            return;
        }

        let from = self.transform.unwrap_or_default();
        // `target.style.transform = ''` — the animation layer owns the value from here on.
        self.transform = Some(from);

        if duration <= 0.0 {
            // A 0 ms WAAPI animation is already past its end and its `finished` promise settles in a
            // microtask, i.e. before the next paint: straight to rest (UI-715).
            self.animation = None;
            self.drag_target = None;
            self.snapping_attr = false;
            self.progress = None;
            self.snap_vars = None;
            self.transform = None;
            return;
        }

        // L/use-pull-to-dismiss.ts:357-377
        self.animation = Some(SnapAnimation {
            start: t,
            duration,
            from,
            easing: snap_easing,
        });
    }

    /// The TS `computeVelocity` (`computePullVelocity(velocityHistoryRef.current)`).
    fn compute_velocity(&self) -> f64 {
        compute_pull_velocity(&self.velocity_history)
    }

    /// Advance the WAAPI snap-back to `now`; finish clears every var/attribute (L/use-pull-to-dismiss.ts:377-393).
    fn advance_animation(&mut self, now: Ms) {
        let Some(anim) = self.animation.clone() else {
            return;
        };
        let elapsed = now - anim.start;
        let p = if elapsed <= 0.0 {
            0.0
        } else {
            elapsed / anim.duration
        };
        if p >= 1.0 {
            self.animation = None;
            self.drag_target = None;
            self.snapping_attr = false;
            self.progress = None;
            self.snap_vars = None;
            self.transform = None;
            return;
        }
        // GES-809: component-wise interpolation of `translate(x, y) scale(s)` → identity.
        let e = anim.easing.eval(p);
        self.transform = Some(PullTransformView {
            x: anim.from.x * (1.0 - e),
            y: anim.from.y * (1.0 - e),
            scale: anim.from.scale + (1.0 - anim.from.scale) * e,
        });
    }

    // -------------------------------------------------------------------------------------------
    // Wheel timers (all share `wheelIdleRef`)
    // -------------------------------------------------------------------------------------------

    /// L/use-pull-to-dismiss.ts:612-622 `resetWheel`.
    fn reset_wheel(&mut self) {
        self.wheel_dir = Axis::None;
        self.wheel_pull_x = 0.0;
        self.wheel_pull_y = 0.0;
        self.wheel_count = 0;
        self.wheel_locked_by_scroll = false;
        self.wheel_timer.clear();
    }

    /// L/use-pull-to-dismiss.ts:659-662 `scheduleWheelIdle`.
    fn schedule_wheel_idle(&mut self, now: Ms) {
        self.wheel_timer.start(now, WHEEL_IDLE_END);
        self.wheel_timer_kind = WheelTimerKind::Idle;
    }

    /// L/use-pull-to-dismiss.ts:670-681 `armWheelTail`.
    fn arm_wheel_tail(&mut self, now: Ms) {
        self.wheel_tail = true;
        self.wheel_timer.start(now, WHEEL_STREAM_GAP);
        self.wheel_timer_kind = WheelTimerKind::Tail;
    }

    /// L/use-pull-to-dismiss.ts:683-690 `scheduleSlidesUnlock`.
    fn schedule_slides_unlock(&mut self, now: Ms) {
        if !self.carousel_locked {
            return;
        }
        self.wheel_timer.start(now, WHEEL_IDLE_END);
        self.wheel_timer_kind = WheelTimerKind::Unlock;
    }

    /// Fire the shared timer slot if due (`due <= now`). The callback runs at the processing time,
    /// exactly like a `setTimeout` callback at the frame boundary / input timestamp.
    fn fire_timers(&mut self, now: Ms, c: &PullCtx) {
        if !self.wheel_timer.is_armed() {
            return;
        }
        if !self.wheel_timer.fire(now) {
            return;
        }
        match self.wheel_timer_kind {
            WheelTimerKind::Idle => self.finish_wheel(false, now, c),
            WheelTimerKind::Tail => {
                self.wheel_tail = false;
                self.unlock_slides();
            }
            WheelTimerKind::Unlock => self.unlock_slides(),
        }
    }

    /// L/use-pull-to-dismiss.ts:624-657 `finishWheel(dismissNow)`.
    fn finish_wheel(&mut self, dismiss_now: bool, now: Ms, c: &PullCtx) {
        let was_vertical = self.wheel_dir == Axis::Vertical;
        let pulled_y = self.wheel_pull_y;
        let count = self.wheel_count;
        self.reset_wheel();
        if !was_vertical {
            return;
        }
        // L/use-pull-to-dismiss.ts:631
        let should_dismiss =
            (dismiss_now || pulled_y.abs() >= DISMISS_DISTANCE) && count >= MIN_WHEEL_EVENTS;
        if should_dismiss {
            // L/use-pull-to-dismiss.ts:633-653 — latch the momentum tail and hand off to close.
            self.wheel_dismissed = true;
            self.dismissing_attr = true;
            self.pulling_attr = false;
            self.dismissed_target = self.drag_target;
            self.drag_target = None;
            self.effects.push(PullEffect::RequestClose);
            self.schedule_slides_unlock(now);
        } else {
            // L/use-pull-to-dismiss.ts:654-656 — swallow the tail, then snap back (velocity 0).
            self.arm_wheel_tail(now);
            self.snap_back(now, 0.0, c);
        }
    }

    // -------------------------------------------------------------------------------------------
    // Input
    // -------------------------------------------------------------------------------------------

    /// L/use-pull-to-dismiss.ts:447-488 `handlePointerDown`.
    pub fn pointer_down(&mut self, ev: &PointerInput, c: &PullCtx) {
        self.fire_timers(ev.t, c);
        // The TS listener only exists while the effect is mounted (`disabled` gates it).
        if !c.enabled {
            return;
        }
        // Touch-only gesture — ignore mouse and pen.
        if ev.kind != PointerKind::Touch {
            return;
        }
        if self.pointer_id.is_some() {
            return;
        }
        // A Lightbox.Slides swipe/fling is in flight — don't start a pull.
        if c.locked {
            return;
        }
        // When Stage is mounted, only touches inside it can start a pull.
        if c.has_stage && !ev.target.in_stage {
            return;
        }
        // Stage-wide hit target, but never steal presses on real controls.
        if ev.target.no_pull {
            return;
        }
        // Drag the shared Stage morph target when set, else the active item.
        let Some(drag_target) = c.drag_target else {
            return;
        };
        // Don't activate if zoomed or if zoom gestures are in progress.
        if c.zoom > 1.0 {
            return;
        }
        if c.zooming {
            return;
        }
        // Cancel any in-progress snap-back (`animationRef.cancel()` → no cleanup, so we clear).
        if self.animation.is_some() {
            self.animation = None;
            self.clear_transform();
        }
        self.drag_target = Some(drag_target);
        self.pointer_id = Some(ev.id);
        self.start_y = ev.y;
        self.start_x = ev.x;
        self.direction = Axis::None;
        // `velocityHistoryRef.current = [{ y: event.clientY, t: event.timeStamp }]` — replace.
        self.velocity_history.clear();
        self.velocity_history.push(PullSample { y: ev.y, t: ev.t });
    }

    /// L/use-pull-to-dismiss.ts:490-543 `handlePointerMove`.
    pub fn pointer_move(&mut self, ev: &PointerInput, c: &PullCtx) {
        self.fire_timers(ev.t, c);
        if !c.enabled {
            return;
        }
        if self.pointer_id != Some(ev.id) {
            return;
        }
        // Abort if zoom changed or a zoom gesture started mid-pull.
        if c.zoom > 1.0 || c.zooming {
            if self.is_pulling {
                self.is_pulling = false;
                self.snap_back(ev.t, 0.0, c);
            }
            self.cleanup();
            return;
        }

        let mut delta_x = ev.x - self.start_x;
        let mut delta_y = ev.y - self.start_y;

        // Direction lock: determine gesture direction after a small movement.
        if self.direction == Axis::None {
            let axis = resolve_drag_axis(delta_x, delta_y, DIRECTION_LOCK_DISTANCE);
            if axis == Axis::None {
                return;
            }
            self.direction = axis;
            if axis == Axis::Horizontal {
                // The touch belongs to the carousel.
                self.cleanup();
                return;
            }
            // Re-anchor the origin so the image starts from 0 (no snap).
            self.start_x = ev.x;
            self.start_y = ev.y;
            delta_x = 0.0;
            delta_y = 0.0;
        }

        if self.direction != Axis::Vertical {
            return;
        }

        // We're pulling — track velocity and apply visual feedback.
        if !self.is_pulling {
            self.is_pulling = true;
            self.pulling_attr = true;
            self.effects.push(PullEffect::CapturePointer(ev.id));
        }

        // Track velocity samples (≤ 5).
        self.velocity_history.push(PullSample { y: ev.y, t: ev.t });
        if self.velocity_history.len() > VELOCITY_SAMPLES {
            self.velocity_history.remove(0);
        }

        self.apply_transform(delta_x, delta_y);
    }

    /// L/use-pull-to-dismiss.ts:545-570 `handlePointerUp`.
    pub fn pointer_up(&mut self, ev: &PointerInput, c: &PullCtx) {
        self.fire_timers(ev.t, c);
        if !c.enabled {
            return;
        }
        if self.pointer_id != Some(ev.id) {
            return;
        }
        let was_pulling = self.is_pulling;
        let delta_y = ev.y - self.start_y;
        let velocity = self.compute_velocity();
        self.cleanup();
        if !was_pulling {
            return;
        }
        if should_dismiss_pull(delta_y, velocity, DISMISS_DISTANCE, DISMISS_VELOCITY) {
            // Hand off from "pulling" to "dismissing" (GES-808): chrome stays hidden through the close.
            self.dismissing_attr = true;
            self.pulling_attr = false;
            self.dismissed_target = self.drag_target;
            self.drag_target = None;
            self.effects.push(PullEffect::RequestClose);
        } else {
            self.snap_back(ev.t, velocity, c);
        }
    }

    /// L/use-pull-to-dismiss.ts:572-579 `handlePointerCancel`.
    pub fn pointer_cancel(&mut self, ev: &PointerInput, c: &PullCtx) {
        self.fire_timers(ev.t, c);
        if !c.enabled {
            return;
        }
        if self.pointer_id != Some(ev.id) {
            return;
        }
        let was_pulling = self.is_pulling;
        self.cleanup();
        if was_pulling {
            self.snap_back(ev.t, 0.0, c);
        }
    }

    /// GES-806: true ⇒ preventDefault the touchmove (L/use-pull-to-dismiss.ts:584-590).
    pub fn touch_move(&mut self, ev: &TouchInput) -> bool {
        if self.pointer_id.is_none() {
            return false;
        }
        if self.direction != Axis::Vertical {
            return false;
        }
        ev.touches == 1
    }

    /// L/use-pull-to-dismiss.ts:692-810 `handleWheel` (passive: never prevents default).
    pub fn wheel(&mut self, ev: &WheelInput, c: &PullCtx) {
        self.wheel_at(ev, c, ev.t);
    }

    /// [`Self::wheel`] with the handler's run time: ramka's `setTimeout`s start when the (rAF-aligned) wheel
    /// handler runs, not at `event.timeStamp` (L/use-pull-to-dismiss.ts:661, 673); the stream gap keeps the
    /// event time (L:693).
    pub fn wheel_at(&mut self, ev: &WheelInput, c: &PullCtx, dispatch: Ms) {
        self.fire_timers(dispatch, c);
        if !c.enabled {
            return;
        }
        // L/use-pull-to-dismiss.ts:693-694
        let wheel_gap = ev.t - self.last_wheel_time;
        self.last_wheel_time = ev.t;
        // Already committed to dismissing — ignore the momentum tail.
        if self.wheel_dismissed {
            self.schedule_slides_unlock(dispatch);
            return;
        }
        // Precision devices report pixel-mode deltas; classic mouse wheels report lines/pages.
        if ev.delta_mode != 0 {
            return;
        }
        // Defer to zoom (owns the wheel when zoomed) and to an active touch pull.
        if c.zoom > 1.0 || c.zooming {
            return;
        }
        if self.pointer_id.is_some() {
            return;
        }
        if ev.ctrl {
            return; // pinch-zoom intent
        }
        // When a Stage is mounted, only wheels inside it can start/continue a pull.
        if c.has_stage && !ev.target.in_stage {
            return;
        }
        // A just-resolved pull's momentum tail: ignore it until the stream stops.
        if self.wheel_tail {
            self.arm_wheel_tail(dispatch);
            return;
        }
        // Gallery scroll owns this wheel sequence until `scrollend`.
        if c.locked && self.wheel_dir != Axis::Vertical {
            self.wheel_dir = Axis::Horizontal;
            self.wheel_locked_by_scroll = true;
            self.schedule_wheel_idle(dispatch);
            return;
        }
        // `scrollend` fired, but the gallery's stream may not have: only a new gesture may pull.
        if self.wheel_locked_by_scroll {
            if wheel_gap < WHEEL_STREAM_GAP {
                self.schedule_wheel_idle(dispatch);
                return;
            }
            self.wheel_locked_by_scroll = false;
            self.wheel_dir = Axis::None;
        }

        if self.wheel_dir == Axis::None {
            let axis = wheel_axis(ev.delta_x, ev.delta_y);
            if axis == Axis::None {
                return;
            }
            // Horizontal swipes belong to the scroll gallery — let them scroll natively.
            if axis == Axis::Horizontal {
                self.wheel_dir = Axis::Horizontal;
                self.schedule_wheel_idle(dispatch);
                return;
            }
            let Some(drag_target) = c.drag_target else {
                self.wheel_dir = Axis::Horizontal; // nothing to pull — bail gesture
                self.schedule_wheel_idle(dispatch);
                return;
            };
            // Cancel any in-flight snap-back and take over the drag target.
            if self.animation.is_some() {
                self.animation = None;
                self.clear_transform();
            }
            self.drag_target = Some(drag_target);
            self.wheel_dir = Axis::Vertical;
            // Stays locked until the gesture's momentum tail stops.
            self.lock_slides();
            self.wheel_pull_x = 0.0;
            self.wheel_pull_y = 0.0;
            self.wheel_count = 0;
            self.pulling_attr = true;
        }

        if self.wheel_dir != Axis::Vertical {
            self.schedule_wheel_idle(dispatch);
            return;
        }

        // Cross-axis filter: foreign events are dropped *without* refreshing the idle timer.
        if ev.delta_x.abs() > WHEEL_CROSS_AXIS_RATIO * ev.delta_y.abs()
            && ev.delta_x.abs() >= WHEEL_CROSS_AXIS_FLOOR
        {
            return;
        }

        self.schedule_wheel_idle(dispatch);

        // Content follows the fingers (natural scroll: fingers down/right → negative deltas).
        self.wheel_pull_x += -ev.delta_x;
        self.wheel_pull_y += -ev.delta_y;
        self.wheel_count += 1;
        self.apply_transform(self.wheel_pull_x, self.wheel_pull_y);

        if self.wheel_pull_y.abs() >= DISMISS_DISTANCE && self.wheel_count >= MIN_WHEEL_EVENTS {
            self.finish_wheel(true, ev.t, c);
        }
    }

    /// GES-810: reset on the open edge (and on mount, which `new()` already covers). Also the first thing the
    /// listener effect does when it (re-)arms (`resetDismissState()`, L/use-pull-to-dismiss.ts:443-445).
    pub fn on_open_edge(&mut self) {
        self.reset_dismiss_state();
    }

    /// The listener effect's cleanup (L/use-pull-to-dismiss.ts:828-846, ICR C-PULL-1): runs when
    /// `disabled`/`pullToClose` turns pull off or the effect's deps change. Resets the wheel slot, unlocks
    /// the carousel, cancels the snap-back (its finish handler never runs) and clears the transform.
    ///
    /// Refs survive an effect re-run, so the pointer/direction/velocity state is **not** dropped (ramka quirk:
    /// a pull disabled mid-drag keeps `pointerIdRef` and refuses new pulls until Content remounts). A Content
    /// unmount discards the hook entirely: replace the machine with [`Pull::new`] instead.
    pub fn reset(&mut self) {
        self.reset_wheel();
        self.unlock_slides();
        self.animation = None;
        self.clear_transform();
    }

    /// Timers (wheel 90/50 ms slot) then snap-back progress.
    pub fn on_frame(&mut self, fc: FrameClock, c: &PullCtx) {
        self.fire_timers(fc.now, c);
        self.advance_animation(fc.now);
    }

    pub fn view(&self) -> PullView {
        PullView {
            pulling: self.pulling_attr,
            snapping: self.snapping_attr,
            dismissing: self.dismissing_attr,
            progress: self.progress,
            snap_vars: self.snap_vars.clone(),
            target: self.drag_target,
            transform: self.transform,
        }
    }

    pub fn take_effects(&mut self) -> Vec<PullEffect> {
        std::mem::take(&mut self.effects)
    }

    pub fn next_deadline(&self) -> Option<Ms> {
        self.wheel_timer.due()
    }

    pub fn wants_frame(&self) -> bool {
        self.animation.is_some()
    }
}

#[cfg(test)]
#[path = "pull_tests.rs"]
mod tests;
