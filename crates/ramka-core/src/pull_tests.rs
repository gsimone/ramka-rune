//! Tests for `pull`. Ports ramka's own `describe('pull-to-dismiss')` block (L/lightbox.test.tsx:6913-7990)
//! case by case as machine-level scenarios, plus the spec vectors GES-800…860, STY-016/STY-031 and the
//! AT-E26/AT-E27 intermediates (damped y, progress, scale, 270 ms snap-back).
//!
//! Mapping of the DOM the TS tests observe:
//! - `data-pulling` / `data-pull-snapping` / `data-pull-dismissing` on Content ⇒ [PullView] flags,
//! - `--lightbox-pull-progress` / `--lightbox-pull-snap-duration` / `--lightbox-pull-snap-easing` ⇒
//!   [PullView::progress] / [PullView::snap_vars],
//! - `item.style.transform` ⇒ [PullView::transform],
//! - `Element.prototype.animate` / `flushMicrotasks` ⇒ frame ticks ([Sim::frame_at]); a 0 ms animation
//!   finishes in its creation task (UI-715),
//! - `vi.advanceTimersByTime(dt)` ⇒ [Sim::frame_at] (fire due timers, then advance the animation),
//! - `setPointerCapture` ⇒ [PullEffect::CapturePointer], `onClose()` ⇒ [PullEffect::RequestClose],
//!   the Slides `overflow-x` lock ⇒ [PullEffect::SetCarouselScroll].

use super::*;
use crate::input::{HitTarget, PointerPhase, ScrollPhase, TouchPhase, WheelInput};
use crate::pull_math::spring_easing_linear;
use crate::types::PointerKind;

fn close(a: f64, b: f64) -> bool {
    if b == 0.0 {
        a.abs() <= 1e-9
    } else {
        ((a - b) / b).abs() <= 1e-9
    }
}

fn assert_close(a: f64, b: f64) {
    assert!(close(a, b), "expected {b}, got {a}");
}

fn hit() -> HitTarget {
    HitTarget::default()
}

struct Sim {
    pull: Pull,
    ctx: PullCtx,
    now: Ms,
    frame: u64,
}

impl Sim {
    fn new() -> Self {
        Sim {
            pull: Pull::new(),
            ctx: PullCtx {
                enabled: true,
                zoom: 1.0,
                drag_target: Some(0),
                ..PullCtx::default()
            },
            now: 0.0,
            frame: 0,
        }
    }

    fn pointer_at(
        &mut self,
        phase: PointerPhase,
        id: u32,
        x: f64,
        y: f64,
        t: Ms,
        target: HitTarget,
    ) {
        self.now = t;
        let ev = PointerInput {
            phase,
            id,
            kind: PointerKind::Touch,
            is_primary: id == 1,
            button: 0,
            x,
            y,
            t,
            target,
        };
        match phase {
            PointerPhase::Down => self.pull.pointer_down(&ev, &self.ctx),
            PointerPhase::Move => self.pull.pointer_move(&ev, &self.ctx),
            PointerPhase::Up => self.pull.pointer_up(&ev, &self.ctx),
            PointerPhase::Cancel => self.pull.pointer_cancel(&ev, &self.ctx),
        }
    }

    fn down_at(&mut self, x: f64, y: f64, t: Ms) {
        self.pointer_at(PointerPhase::Down, 1, x, y, t, hit());
    }
    fn down(&mut self, x: f64, y: f64) {
        self.down_at(x, y, self.now);
    }
    fn mv_at(&mut self, x: f64, y: f64, t: Ms) {
        self.pointer_at(PointerPhase::Move, 1, x, y, t, hit());
    }
    fn mv(&mut self, x: f64, y: f64) {
        self.mv_at(x, y, self.now);
    }
    fn up_at(&mut self, x: f64, y: f64, t: Ms) {
        self.pointer_at(PointerPhase::Up, 1, x, y, t, hit());
    }
    fn touch_move(&mut self, touches: u32) -> bool {
        self.pull.touch_move(&TouchInput {
            phase: TouchPhase::Move,
            touches,
            cancelable: true,
            x: 200.0,
            y: 300.0,
            t: self.now,
            target: hit(),
        })
    }

    fn wheel_at(&mut self, dx: f64, dy: f64, t: Ms) {
        self.now = t;
        let ev = WheelInput {
            delta_x: dx,
            delta_y: dy,
            delta_mode: 0,
            ctrl: false,
            meta: false,
            phase: ScrollPhase::Unknown,
            precise: true,
            x: 200.0,
            y: 300.0,
            t,
            target: hit(),
        };
        self.pull.wheel(&ev, &self.ctx);
    }
    fn frame_at(&mut self, now: Ms) {
        self.now = now;
        self.frame += 1;
        let fc = FrameClock {
            frame: self.frame,
            now,
        };
        self.pull.on_frame(fc, &self.ctx);
    }
    fn effects(&mut self) -> Vec<PullEffect> {
        self.pull.take_effects()
    }
}

// ---------------------------------------------------------------------------------------------
// Constants (L/use-pull-to-dismiss.ts:24-41, :597-610)
// ---------------------------------------------------------------------------------------------

#[test]
fn constants_match_the_ts() {
    assert_eq!(DIRECTION_LOCK_DISTANCE, 6.0);
    assert_eq!(DISMISS_DISTANCE, 100.0);
    assert_eq!(DISMISS_VELOCITY, 400.0);
    assert_eq!(SNAP_DURATION, 270.0);
    assert_eq!(SNAP_DAMPING, 1.0);
    assert_eq!(SNAP_SETTLE, 7.5);
    assert_eq!(MAX_SNAP_VELOCITY, 2.5);
    assert_eq!(MIN_SCALE, 0.85);
    assert_eq!(VELOCITY_SAMPLES, 5);
    assert_eq!(WHEEL_IDLE_END, 90.0);
    assert_eq!(WHEEL_STREAM_GAP, 50.0);
    assert_eq!(MIN_WHEEL_EVENTS, 3);
    assert_eq!(WHEEL_CROSS_AXIS_RATIO, 2.0);
    assert_eq!(WHEEL_CROSS_AXIS_FLOOR, 4.0);
}

// ---------------------------------------------------------------------------------------------
// Touch guards (GES-801)
// ---------------------------------------------------------------------------------------------

#[test]
fn ges_801_mouse_and_pen_never_pull() {
    let mut sim = Sim::new();
    for kind in [PointerKind::Mouse, PointerKind::Pen] {
        let ev = PointerInput {
            phase: PointerPhase::Down,
            id: 1,
            kind,
            is_primary: true,
            button: 0,
            x: 200.0,
            y: 200.0,
            t: 0.0,
            target: hit(),
        };
        sim.pull.pointer_down(&ev, &sim.ctx);
        sim.mv(200.0, 300.0);
        assert!(!sim.pull.view().pulling);
        assert_eq!(sim.pull.view().transform, None);
        // A fresh sim for the second loop so no pointer is tracked.
        sim = Sim::new();
    }
}

#[test]
fn ges_801_guards_refuse_in_order() {
    // disabled (pullToClose false / not open).
    let mut sim = Sim::new();
    sim.ctx.enabled = false;
    sim.down(200.0, 200.0);
    sim.mv(200.0, 300.0);
    assert!(!sim.pull.view().pulling);

    // carousel locked.
    let mut sim = Sim::new();
    sim.ctx.locked = true;
    sim.down(200.0, 200.0);
    sim.mv(200.0, 300.0);
    assert!(!sim.pull.view().pulling);

    // Stage mounted and the touch is outside it.
    let mut sim = Sim::new();
    sim.ctx.has_stage = true;
    sim.pointer_at(PointerPhase::Down, 1, 200.0, 200.0, 0.0, hit());
    sim.pointer_at(PointerPhase::Move, 1, 200.0, 300.0, 10.0, hit());
    assert!(!sim.pull.view().pulling);

    // Interactive / no-pull target.
    let mut sim = Sim::new();
    let no_pull = HitTarget {
        no_pull: true,
        ..HitTarget::default()
    };
    sim.pointer_at(PointerPhase::Down, 1, 200.0, 200.0, 0.0, no_pull);
    sim.pointer_at(PointerPhase::Move, 1, 200.0, 300.0, 10.0, no_pull);
    assert!(!sim.pull.view().pulling);

    // No drag target.
    let mut sim = Sim::new();
    sim.ctx.drag_target = None;
    sim.down(200.0, 200.0);
    sim.mv(200.0, 300.0);
    assert!(!sim.pull.view().pulling);

    // Zoomed in.
    let mut sim = Sim::new();
    sim.ctx.zoom = 2.0;
    sim.down(200.0, 200.0);
    sim.mv(200.0, 300.0);
    assert!(!sim.pull.view().pulling);

    // data-zooming.
    let mut sim = Sim::new();
    sim.ctx.zooming = true;
    sim.down(200.0, 200.0);
    sim.mv(200.0, 300.0);
    assert!(!sim.pull.view().pulling);
}

#[test]
fn ges_801_a_new_down_replaces_the_velocity_window() {
    // GES-801: `history = [{y, t}]` — replace, not append.
    let mut sim = Sim::new();
    sim.pull
        .velocity_history
        .push(PullSample { y: 10.0, t: 1.0 });
    sim.pull
        .velocity_history
        .push(PullSample { y: 20.0, t: 2.0 });
    sim.down_at(200.0, 200.0, 100.0);
    assert_eq!(
        sim.pull.velocity_history,
        vec![PullSample { y: 200.0, t: 100.0 }]
    );
}

#[test]
fn ges_801_a_second_down_while_a_pull_pointer_is_active_is_ignored() {
    let mut sim = Sim::new();
    sim.down_at(200.0, 200.0, 0.0);
    sim.down_at(10.0, 10.0, 5.0);
    // The tracked start is the first down: the lock move re-anchors, the next move applies.
    sim.mv_at(200.0, 300.0, 10.0);
    sim.mv_at(200.0, 400.0, 20.0);
    assert!(sim.pull.view().pulling);
    assert_close(sim.pull.view().transform.unwrap().y, 67.84821498);
}

// ---------------------------------------------------------------------------------------------
// Touch pull (GES-802…807)
// ---------------------------------------------------------------------------------------------

#[test]
fn ges_804_vertical_drag_sets_data_pulling_on_the_lock_frame() {
    let mut sim = Sim::new();
    sim.down_at(200.0, 200.0, 0.0);
    sim.mv_at(200.0, 225.0, 16.0);

    let v = sim.pull.view();
    assert!(v.pulling);
    assert!(!v.snapping);
    assert_eq!(v.target, Some(0));
    // The lock frame itself renders translate(0, 0) scale(1) (re-anchored origin).
    assert_eq!(
        v.transform,
        Some(PullTransformView {
            x: 0.0,
            y: 0.0,
            scale: 1.0
        })
    );
    assert_eq!(v.progress, Some(0.0));
    assert_eq!(sim.effects(), vec![PullEffect::CapturePointer(1)]);
}

#[test]
fn ges_803_direction_lock_waits_for_six_px() {
    let mut sim = Sim::new();
    sim.down_at(200.0, 200.0, 0.0);
    sim.mv_at(204.0, 204.0, 10.0); // hypot 5.66 < 6
    assert!(!sim.pull.view().pulling);
    assert_eq!(sim.pull.direction, Axis::None);

    sim.mv_at(204.25, 204.25, 20.0); // hypot 6.01 ⇒ vertical (tie favours dismiss)
    assert!(sim.pull.view().pulling);
    assert_eq!(sim.pull.direction, Axis::Vertical);
    // Re-anchored here, so the activation travel is discarded.
    assert_eq!(sim.pull.view().transform.unwrap().y, 0.0);
}

#[test]
fn ges_803_horizontal_lock_cleans_up_and_never_pulls() {
    let mut sim = Sim::new();
    sim.down_at(200.0, 200.0, 0.0);
    sim.mv_at(225.0, 200.0, 10.0);
    assert!(!sim.pull.view().pulling);
    assert_eq!(sim.pull.view().transform, None);
    assert_eq!(sim.pull.view().progress, None);
    assert_eq!(sim.pull.pointer_id, None);

    // A later vertical move is ignored (the gesture belongs to the carousel).
    sim.mv_at(225.0, 300.0, 20.0);
    assert!(!sim.pull.view().pulling);
}

#[test]
fn ges_807_progress_is_the_raw_distance_and_scale_shrinks_to_the_threshold() {
    // AT-E27 intermediates from L/pull-math.ts:46-68 at dy = 60.
    let mut sim = Sim::new();
    sim.down_at(200.0, 100.0, 0.0);
    sim.mv_at(200.0, 106.0, 10.0); // lock + re-anchor
    sim.mv_at(200.0, 166.0, 20.0); // 60 px past the anchor

    let v = sim.pull.view();
    let t = v.transform.unwrap();
    assert_close(t.y, 47.21632083);
    assert_close(t.x, 0.0);
    assert_close(t.scale, 0.91);
    assert_eq!(v.progress, Some(0.6));
}

#[test]
fn ges_807_horizontal_give_is_leashed_to_fifty_px() {
    let mut sim = Sim::new();
    sim.down_at(0.0, 0.0, 0.0);
    sim.mv_at(0.0, 6.0, 10.0);
    sim.mv_at(1_000_000.0, 106.0, 20.0);
    let t = sim.pull.view().transform.unwrap();
    assert!(t.x > 49.999 && t.x <= 50.0, "{}", t.x);
    assert_close(t.scale, 0.85);
}

#[test]
fn ges_805_a_tap_never_snaps_back() {
    let mut sim = Sim::new();
    sim.down_at(200.0, 200.0, 0.0);
    sim.up_at(200.0, 200.0, 20.0);
    let v = sim.pull.view();
    assert!(!v.pulling);
    assert!(!v.snapping);
    assert!(!v.dismissing);
    assert_eq!(v.progress, None);
    assert!(sim.effects().is_empty());
    assert!(!sim.pull.wants_frame());
}

#[test]
fn ges_805_release_past_the_distance_dismisses() {
    let mut sim = Sim::new();
    sim.down_at(200.0, 100.0, 0.0);
    sim.mv_at(200.0, 106.0, 10.0);
    sim.mv_at(200.0, 206.0, 20.0); // exactly 100 px past the anchor
    sim.up_at(200.0, 206.0, 40.0);

    let v = sim.pull.view();
    assert!(v.dismissing);
    assert!(!v.pulling);
    // GES-808: the item keeps its pulled transform and the progress value.
    assert!(v.transform.is_some());
    assert_eq!(v.progress, Some(1.0));
    assert_eq!(v.target, None);
    assert_eq!(
        sim.effects(),
        vec![PullEffect::CapturePointer(1), PullEffect::RequestClose]
    );
}

#[test]
fn ges_805_fast_flick_closes_below_the_distance_threshold() {
    // L/lightbox.test.tsx "closes on fast flick even below distance threshold".
    let mut sim = Sim::new();
    sim.down_at(200.0, 200.0, 0.0);
    sim.mv_at(200.0, 230.0, 10.0);
    sim.mv_at(200.0, 280.0, 40.0);
    sim.up_at(200.0, 280.0, 40.0);
    assert!(sim.pull.view().dismissing);
    assert_eq!(
        sim.effects(),
        vec![PullEffect::CapturePointer(1), PullEffect::RequestClose]
    );
}

#[test]
fn ges_805_a_flick_against_the_drag_direction_snaps_back() {
    let mut sim = Sim::new();
    // Down, then a quick upward travel that re-anchors, then a short downward drag: the window's
    // first sample (y = 300) is below its last (y = 150), so velocity is negative while deltaY = +50.
    sim.down_at(200.0, 300.0, 0.0);
    sim.mv_at(200.0, 100.0, 10.0);
    sim.mv_at(200.0, 150.0, 20.0);
    sim.up_at(200.0, 150.0, 20.0);
    let v = sim.pull.view();
    assert!(!v.dismissing);
    assert!(v.snapping);
    // The only effect is the pointer capture from the first pulling frame.
    assert_eq!(sim.effects(), vec![PullEffect::CapturePointer(1)]);
}

#[test]
fn ges_805_velocity_uses_at_most_five_samples() {
    let mut sim = Sim::new();
    sim.down_at(200.0, 100.0, 0.0);
    for i in 0..6 {
        sim.mv_at(200.0, 106.0 + (i as f64) * 10.0, 10.0 + (i as f64) * 10.0);
    }
    assert_eq!(sim.pull.velocity_history.len(), VELOCITY_SAMPLES);
    // The pointerdown sample has been shifted out.
    assert_eq!(sim.pull.velocity_history[0].y, 116.0);
    assert_eq!(sim.pull.velocity_history[4].y, 156.0);
}

#[test]
fn ges_806_touch_move_is_cancelled_only_after_the_vertical_lock_with_one_touch() {
    let mut sim = Sim::new();
    // Not tracked.
    assert!(!sim.touch_move(1));

    sim.down_at(200.0, 100.0, 0.0);
    // Tracked but not locked yet.
    assert!(!sim.touch_move(1));

    sim.mv_at(200.0, 106.0, 10.0);
    assert!(sim.touch_move(1));
    // A second finger is not part of the pull.
    assert!(!sim.touch_move(2));

    // A horizontal gesture never suppresses.
    let mut sim = Sim::new();
    sim.down_at(200.0, 100.0, 0.0);
    sim.mv_at(300.0, 100.0, 10.0);
    assert!(!sim.touch_move(1));
}

#[test]
fn ges_802_zooming_mid_drag_aborts_and_snaps_back() {
    // L/lightbox.test.tsx "aborts pull gesture if data-zooming appears mid-drag".
    let mut sim = Sim::new();
    sim.down_at(200.0, 200.0, 0.0);
    sim.mv_at(200.0, 250.0, 10.0);
    sim.mv_at(200.0, 260.0, 20.0);
    assert!(sim.pull.view().pulling);

    sim.ctx.zooming = true;
    sim.mv_at(200.0, 270.0, 30.0);
    let v = sim.pull.view();
    assert!(!v.pulling);
    assert!(v.snapping);
    assert!(sim.pull.wants_frame());
    assert_eq!(sim.pull.pointer_id, None);

    // The already-captured pose is cleared when the frame reaches 270 ms.
    sim.frame_at(30.0 + SNAP_DURATION);
    let v = sim.pull.view();
    assert!(!v.snapping);
    assert_eq!(v.transform, None);
    assert_eq!(v.progress, None);
    assert_eq!(v.snap_vars, None);
}

#[test]
fn ges_802_zoom_at_release_time_blocks_the_pull_activation() {
    let mut sim = Sim::new();
    sim.down_at(200.0, 200.0, 0.0);
    sim.ctx.zoom = 1.5;
    sim.mv_at(200.0, 300.0, 10.0);
    assert!(!sim.pull.view().pulling);
}

#[test]
fn stale_pointer_events_are_ignored() {
    let mut sim = Sim::new();
    sim.down_at(200.0, 200.0, 0.0);
    let ev = PointerInput {
        phase: PointerPhase::Move,
        id: 2,
        kind: PointerKind::Touch,
        is_primary: false,
        button: -1,
        x: 200.0,
        y: 400.0,
        t: 10.0,
        target: hit(),
    };
    sim.pull.pointer_move(&ev, &sim.ctx);
    assert!(!sim.pull.view().pulling);
    sim.pull.pointer_up(&ev, &sim.ctx);
    // Still tracking pointer 1.
    assert_eq!(sim.pull.pointer_id, Some(1));
}

// ---------------------------------------------------------------------------------------------
// Dismiss handoff and reset (GES-808, GES-810)
// ---------------------------------------------------------------------------------------------

#[test]
fn ges_810_open_edge_clears_every_dismiss_leftover() {
    // L/lightbox.test.tsx "reopening during an in-flight close resets the pull-dismiss state".
    let mut sim = Sim::new();
    sim.down_at(200.0, 100.0, 0.0);
    sim.mv_at(200.0, 106.0, 10.0);
    sim.mv_at(200.0, 406.0, 20.0);
    sim.up_at(200.0, 406.0, 40.0);
    assert!(sim.pull.view().dismissing);
    assert!(sim.pull.view().transform.is_some());
    assert!(sim.pull.view().progress.is_some());

    sim.pull.on_open_edge();
    let v = sim.pull.view();
    assert!(!v.dismissing);
    assert!(!v.pulling);
    assert!(!v.snapping);
    assert_eq!(v.progress, None);
    assert_eq!(v.snap_vars, None);
    assert_eq!(v.transform, None);

    // Idempotent.
    sim.pull.on_open_edge();
    assert!(!sim.pull.view().dismissing);
}

#[test]
fn ges_810_open_edge_releases_the_carousel_lock() {
    let mut sim = Sim::new();
    sim.wheel_at(0.0, -20.0, 0.0);
    assert_eq!(sim.effects(), vec![PullEffect::SetCarouselScroll(false)]);
    sim.pull.on_open_edge();
    assert_eq!(sim.effects(), vec![PullEffect::SetCarouselScroll(true)]);
}

// ---------------------------------------------------------------------------------------------
// Snap-back (GES-809, B.10)
// ---------------------------------------------------------------------------------------------

/// Drag to dy = 50 with a stationary tail of five samples, so the computed release velocity is 0.
fn pull_to_fifty(sim: &mut Sim) {
    sim.down_at(200.0, 100.0, 0.0);
    sim.mv_at(200.0, 106.0, 10.0); // lock + re-anchor
    for i in 0..5 {
        sim.mv_at(200.0, 156.0, 20.0 + (i as f64) * 10.0);
    }
    // After five stationary moves the window is five identical y = 156 samples.
    sim.up_at(200.0, 156.0, 60.0);
}

#[test]
fn ges_809_snap_back_samples_the_spring_on_the_frame_clock() {
    let mut sim = Sim::new();
    pull_to_fifty(&mut sim);

    let released = sim.pull.view();
    assert!(released.snapping);
    assert!(!released.pulling);
    let (duration, easing) = released.snap_vars.clone().unwrap();
    assert_eq!(duration, SNAP_DURATION);
    let expected = Easing::Stops(spring_easing_linear(0.0, SNAP_DAMPING, SNAP_SETTLE, 40).0);
    assert_eq!(easing, expected);

    let y0 = released.transform.unwrap().y;
    assert_close(y0, 40.89112438);
    assert_eq!(released.progress, Some(0.0));

    // p = 0 at the release frame.
    sim.frame_at(60.0);
    assert_close(sim.pull.view().transform.unwrap().y, y0);

    // p = 90/270 = 1/3 and 180/270 = 2/3, the B.10 vn = 0 stop table's exact entries.
    sim.frame_at(150.0);
    let v = sim.pull.view();
    let e1 = 1.0 - v.transform.unwrap().y / y0;
    assert!((e1 - 0.7127).abs() < 1e-6, "{e1}");
    assert_close(v.transform.unwrap().scale, 0.925 + 0.075 * e1);

    sim.frame_at(240.0);
    let e2 = 1.0 - sim.pull.view().transform.unwrap().y / y0;
    assert!((e2 - 0.9596).abs() < 1e-6, "{e2}");

    // The animation ends at 270 ms: every var/attribute is removed.
    sim.frame_at(330.0);
    let done = sim.pull.view();
    assert!(!done.snapping);
    assert_eq!(done.transform, None);
    assert_eq!(done.progress, None);
    assert_eq!(done.snap_vars, None);
    assert_eq!(done.target, None);
    assert!(!sim.pull.wants_frame());
}

#[test]
fn ges_809_normalised_release_velocity_is_clamped_to_plus_minus_two_point_five() {
    let mut sim = Sim::new();
    sim.down_at(200.0, 300.0, 0.0);
    sim.mv_at(200.0, 100.0, 10.0);
    sim.mv_at(200.0, 150.0, 20.0);
    sim.up_at(200.0, 150.0, 20.0);
    let (_, easing) = sim.pull.view().snap_vars.unwrap();
    let expected = Easing::Stops(spring_easing_linear(-2.5, SNAP_DAMPING, SNAP_SETTLE, 40).0);
    assert_eq!(easing, expected);
}

#[test]
fn ges_809_reduced_motion_snaps_straight_to_rest() {
    let mut sim = Sim::new();
    sim.ctx.reduced_motion = true;
    pull_to_fifty(&mut sim);
    let v = sim.pull.view();
    assert!(!v.snapping);
    assert_eq!(v.progress, None);
    assert_eq!(v.snap_vars, None);
    assert_eq!(v.transform, None);
    assert!(!sim.pull.wants_frame());
}

#[test]
fn ges_809_a_new_gesture_cancels_a_running_snap_back() {
    let mut sim = Sim::new();
    pull_to_fifty(&mut sim);
    sim.frame_at(120.0);
    assert!(sim.pull.view().snapping);

    // GES-860: a new touch cancels the running snap-back and starts from rest.
    sim.down_at(200.0, 200.0, 130.0);
    let v = sim.pull.view();
    assert!(!v.snapping);
    assert_eq!(v.transform, None);
    assert_eq!(v.progress, None);
    assert!(!sim.pull.wants_frame());
    assert_eq!(v.target, Some(0));

    sim.mv_at(200.0, 250.0, 140.0);
    assert!(sim.pull.view().pulling);
}

// ---------------------------------------------------------------------------------------------
// Wheel / trackpad pull (GES-850…853)
// ---------------------------------------------------------------------------------------------

#[test]
fn ges_850_three_vertical_events_accumulate_and_pull() {
    // L/lightbox.test.tsx "wheel pull still works without Stage (Content is the stage)".
    let mut sim = Sim::new();
    for i in 0..3 {
        sim.wheel_at(0.0, -20.0, (i as f64) * 10.0);
    }
    let v = sim.pull.view();
    assert!(v.pulling);
    assert_eq!(v.progress, Some(0.6));
    assert_close(v.transform.unwrap().y, 47.21632083);
    // The first event latches the gesture and disables user scrolling (GES-129).
    assert_eq!(sim.effects(), vec![PullEffect::SetCarouselScroll(false)]);
}

#[test]
fn ges_850_a_single_notch_below_three_events_cannot_dismiss() {
    let mut sim = Sim::new();
    sim.wheel_at(0.0, -200.0, 0.0);
    let v = sim.pull.view();
    assert!(v.pulling);
    assert!(!v.dismissing);
    assert_eq!(sim.effects(), vec![PullEffect::SetCarouselScroll(false)]);

    // The shared idle timer fires 90 ms after the last counted event.
    assert_eq!(sim.pull.next_deadline(), Some(WHEEL_IDLE_END));
    sim.frame_at(WHEEL_IDLE_END);
    let v = sim.pull.view();
    assert!(!v.pulling);
    assert!(v.snapping);
    assert!(sim.effects().is_empty());
    // A tail latch is armed for 50 ms and clears the carousel lock when it expires.
    assert_eq!(
        sim.pull.next_deadline(),
        Some(WHEEL_IDLE_END + WHEEL_STREAM_GAP)
    );
    sim.frame_at(WHEEL_IDLE_END + WHEEL_STREAM_GAP);
    assert_eq!(sim.effects(), vec![PullEffect::SetCarouselScroll(true)]);
}

#[test]
fn ges_850_three_events_past_the_threshold_dismiss() {
    let mut sim = Sim::new();
    for i in 0..3 {
        sim.wheel_at(0.0, -40.0, (i as f64) * 10.0);
    }
    let v = sim.pull.view();
    assert!(v.dismissing);
    assert!(!v.pulling);
    assert_eq!(v.target, None);
    // The last threshold event commits the dismiss inside the stream.
    assert_eq!(
        sim.effects(),
        vec![
            PullEffect::SetCarouselScroll(false),
            PullEffect::RequestClose
        ]
    );

    // The unlock is scheduled 90 ms after the dismiss.
    assert_eq!(sim.pull.next_deadline(), Some(20.0 + WHEEL_IDLE_END));
    sim.frame_at(20.0 + WHEEL_IDLE_END);
    assert_eq!(sim.effects(), vec![PullEffect::SetCarouselScroll(true)]);
}

#[test]
fn ges_850_non_pixel_wheel_modes_are_ignored() {
    let mut sim = Sim::new();
    for i in 0..3 {
        sim.now = i as f64;
        let ev = WheelInput {
            delta_x: 0.0,
            delta_y: -40.0,
            delta_mode: 1, // lines (Firefox)
            ctrl: false,
            meta: false,
            phase: ScrollPhase::Unknown,
            precise: true,
            x: 0.0,
            y: 0.0,
            t: i as f64,
            target: hit(),
        };
        sim.pull.wheel(&ev, &sim.ctx);
    }
    assert!(!sim.pull.view().pulling);
    assert_eq!(sim.pull.next_deadline(), None);
}

#[test]
fn ges_850_wheel_pull_defers_to_zoom_ctrl_and_touch() {
    // Zoomed in.
    let mut sim = Sim::new();
    sim.ctx.zoom = 2.0;
    sim.wheel_at(0.0, -40.0, 0.0);
    assert!(!sim.pull.view().pulling);

    // data-zooming.
    let mut sim = Sim::new();
    sim.ctx.zooming = true;
    sim.wheel_at(0.0, -40.0, 0.0);
    assert!(!sim.pull.view().pulling);

    // Pinch intent.
    let mut sim = Sim::new();
    let ev = WheelInput {
        delta_x: 0.0,
        delta_y: -40.0,
        delta_mode: 0,
        ctrl: true,
        meta: false,
        phase: ScrollPhase::Unknown,
        precise: true,
        x: 0.0,
        y: 0.0,
        t: 0.0,
        target: hit(),
    };
    sim.pull.wheel(&ev, &sim.ctx);
    assert!(!sim.pull.view().pulling);
    assert_eq!(sim.pull.next_deadline(), None);

    // Active touch pull.
    let mut sim = Sim::new();
    sim.down_at(200.0, 100.0, 0.0);
    sim.wheel_at(0.0, -40.0, 10.0);
    assert!(!sim.pull.view().pulling);
}

#[test]
fn ges_850_wheel_pull_ignores_targets_outside_stage() {
    // L/lightbox.test.tsx "wheel pull ignores events whose target is outside Stage".
    let mut sim = Sim::new();
    sim.ctx.has_stage = true;
    let in_stage = HitTarget {
        has_stage: true,
        in_stage: true,
        ..HitTarget::default()
    };
    for i in 0..3 {
        let t = (i as f64) * 10.0;
        let outside = WheelInput {
            delta_x: 0.0,
            delta_y: -20.0,
            delta_mode: 0,
            ctrl: false,
            meta: false,
            phase: ScrollPhase::Unknown,
            precise: true,
            x: 0.0,
            y: 0.0,
            t,
            target: hit(),
        };
        sim.pull.wheel(&outside, &sim.ctx);
    }
    assert!(!sim.pull.view().pulling);

    for i in 0..3 {
        let t = (i as f64) * 10.0 + 100.0;
        let inside = WheelInput {
            delta_x: 0.0,
            delta_y: -20.0,
            delta_mode: 0,
            ctrl: false,
            meta: false,
            phase: ScrollPhase::Unknown,
            precise: true,
            x: 0.0,
            y: 0.0,
            t,
            target: in_stage,
        };
        sim.pull.wheel(&inside, &sim.ctx);
    }
    assert!(sim.pull.view().pulling);
}

#[test]
fn ges_850_horizontal_and_zero_axis_events_never_pull() {
    let mut sim = Sim::new();
    sim.wheel_at(-40.0, 0.0, 0.0);
    assert!(!sim.pull.view().pulling);
    // A horizontal latch: the stream is swallowed until idle, and never locks the carousel.
    sim.wheel_at(0.0, -40.0, 10.0);
    assert!(!sim.pull.view().pulling);
    assert!(sim.effects().is_empty());

    let mut sim = Sim::new();
    sim.wheel_at(0.0, 0.0, 0.0);
    assert_eq!(sim.pull.next_deadline(), None);
}

#[test]
fn ges_850_horizontal_latch_swallows_the_stream_until_idle() {
    let mut sim = Sim::new();
    sim.wheel_at(-40.0, 0.0, 0.0);
    // A vertical turn mid-stream is still the horizontal gesture.
    sim.wheel_at(0.0, -60.0, 30.0);
    assert!(!sim.pull.view().pulling);
    assert_eq!(sim.pull.wheel_dir, Axis::Horizontal);

    // After 90 ms without a counted event the latch resets and a new vertical gesture pulls.
    sim.frame_at(30.0 + WHEEL_IDLE_END);
    for i in 0..3 {
        sim.wheel_at(0.0, -20.0, 200.0 + (i as f64) * 10.0);
    }
    assert!(sim.pull.view().pulling);
}

#[test]
fn ges_852_tail_swallows_the_momentum_stream_until_a_fifty_ms_gap() {
    let mut sim = Sim::new();
    for i in 0..3 {
        sim.wheel_at(0.0, -20.0, (i as f64) * 10.0);
    }
    // Resolve as a snap-back.
    sim.frame_at(WHEEL_IDLE_END + 20.0);
    assert!(sim.pull.view().snapping);
    assert!(sim.pull.wheel_tail);

    // The tail is ignored (and re-arms the 50 ms tail window), a fresh pull cannot start.
    sim.wheel_at(0.0, -180.0, WHEEL_IDLE_END + 30.0);
    assert!(!sim.pull.view().pulling);
    assert_eq!(sim.pull.next_deadline(), Some(WHEEL_IDLE_END + 80.0));

    // Once the stream stops for 50 ms the latch clears.
    sim.frame_at(WHEEL_IDLE_END + 80.0);
    assert!(!sim.pull.wheel_tail);
    sim.wheel_at(0.0, -20.0, WHEEL_IDLE_END + 200.0);
    assert!(sim.pull.view().pulling);
}

#[test]
fn ges_850_horizontal_flick_mid_pull_does_not_extend_the_pull() {
    // L/lightbox.test.tsx "horizontal flick mid-pull releases the pull instead of holding it aside".
    let mut sim = Sim::new();
    for i in 0..3 {
        sim.wheel_at(0.0, -20.0, (i as f64) * 10.0);
    }
    sim.wheel_at(-30.0, -20.0, 30.0);
    assert!(sim.pull.view().pulling);
    let pulled = sim.pull.view().transform.unwrap();
    assert!(pulled.x > 0.0);
    assert!(pulled.x <= 50.0);

    // Foreign horizontal events: transform unchanged, not counted, no idle refresh.
    sim.wheel_at(-300.0, 0.0, 60.0);
    sim.wheel_at(-300.0, 0.0, 90.0);
    assert_eq!(sim.pull.view().transform, Some(pulled));
    assert!(sim.pull.view().pulling);

    // 90 ms after the last *vertical* input (t = 30) the pull resolves.
    sim.frame_at(120.0);
    let v = sim.pull.view();
    assert!(!v.pulling);
    assert!(v.snapping);

    // The rest of the momentum tail cannot restart a pull.
    sim.wheel_at(-180.0, 0.0, 130.0);
    assert!(!sim.pull.view().pulling);
    assert!(sim.pull.wheel_tail);

    // After a real idle gap a fresh pull works.
    sim.frame_at(400.0);
    for i in 0..3 {
        sim.wheel_at(0.0, -20.0, 500.0 + (i as f64) * 10.0);
    }
    assert!(sim.pull.view().pulling);
}

#[test]
fn ges_850_a_carousel_lock_latches_the_wheel_sequence_horizontal() {
    // L/lightbox.test.tsx wheel path + GES-850 steps 7-8.
    let mut sim = Sim::new();
    sim.ctx.locked = true;
    sim.wheel_at(0.0, -40.0, 0.0);
    assert!(!sim.pull.view().pulling);
    assert!(sim.pull.wheel_locked_by_scroll);
    assert!(sim.effects().is_empty());

    // scrollend, but the gallery's stream is still flowing (< 50 ms gap).
    sim.ctx.locked = false;
    sim.wheel_at(0.0, -40.0, 30.0);
    assert!(!sim.pull.view().pulling);
    assert!(sim.pull.wheel_locked_by_scroll);

    // A new gesture (>= 50 ms gap) is free to pull.
    sim.wheel_at(0.0, -40.0, 100.0);
    assert!(sim.pull.view().pulling);
    assert!(!sim.pull.wheel_locked_by_scroll);
}

#[test]
fn ges_852_wheel_pull_stays_inert_after_a_dismiss_until_the_open_edge() {
    let mut sim = Sim::new();
    for i in 0..3 {
        sim.wheel_at(0.0, -40.0, (i as f64) * 10.0);
    }
    assert!(sim.pull.view().dismissing);
    let committed = sim.effects();
    assert_eq!(
        committed,
        vec![
            PullEffect::SetCarouselScroll(false),
            PullEffect::RequestClose
        ]
    );

    // Residual momentum and even a brand-new stream are ignored.
    sim.wheel_at(0.0, -300.0, 100.0);
    let v = sim.pull.view();
    assert!(!v.pulling);
    assert!(v.dismissing);
    assert!(sim.effects().is_empty());
    // The 90 ms post-dismiss unlock releases the carousel lock even though the stream continues.
    sim.wheel_at(0.0, -300.0, 1000.0);
    assert_eq!(sim.effects(), vec![PullEffect::SetCarouselScroll(true)]);

    // GES-810 clears the latch; a fresh wheel can pull again.
    sim.pull.on_open_edge();
    for i in 0..3 {
        sim.wheel_at(0.0, -20.0, 2000.0 + (i as f64) * 10.0);
    }
    assert!(sim.pull.view().pulling);
}

#[test]
fn ges_850_wheel_pull_never_suppresses_native_touch() {
    // The wheel listener is passive: the wheel path must never queue a preventDefault.
    let mut sim = Sim::new();
    for i in 0..3 {
        sim.wheel_at(0.0, -40.0, (i as f64) * 10.0);
    }
    assert!(!sim.effects().contains(&PullEffect::SuppressTouchMove));
}

#[test]
fn ges_850_the_wheel_stream_is_one_shared_timer_slot() {
    let mut sim = Sim::new();
    sim.wheel_at(0.0, -20.0, 0.0);
    assert_eq!(sim.pull.next_deadline(), Some(WHEEL_IDLE_END));
    sim.wheel_at(0.0, -20.0, 40.0);
    // Restarted, not extended in parallel.
    assert_eq!(sim.pull.next_deadline(), Some(40.0 + WHEEL_IDLE_END));
    sim.wheel_at(0.0, -20.0, 80.0);
    assert_eq!(sim.pull.next_deadline(), Some(80.0 + WHEEL_IDLE_END));
}

#[test]
fn ges_851_the_wheel_path_snaps_back_with_zero_release_velocity() {
    // GES-851: the wheel path never has velocity or follow-through, so `vn = 0` even though the
    // damped release amplitude is well over the 1 px gate.
    let mut sim = Sim::new();
    for i in 0..3 {
        sim.wheel_at(0.0, -20.0, (i as f64) * 10.0);
    }
    assert!(sim.pull.view().transform.unwrap().y > 1.0);
    sim.frame_at(20.0 + WHEEL_IDLE_END);

    let v = sim.pull.view();
    assert!(v.snapping);
    let (duration, easing) = v.snap_vars.clone().unwrap();
    assert_eq!(duration, SNAP_DURATION);
    assert_eq!(
        easing,
        Easing::Stops(spring_easing_linear(0.0, SNAP_DAMPING, SNAP_SETTLE, 40).0)
    );
}

// ---------------------------------------------------------------------------------------------
// AT-E26 / AT-E27 intermediates (SPEC-ui-acceptance)
// ---------------------------------------------------------------------------------------------

#[test]
fn at_e26_long_pull_of_320px_matches_the_damped_transform() {
    // AT-E26: damped y = 120·(1 − e^(−320/120)) = 111.66 px, progress 1, scale 0.85.
    let mut sim = Sim::new();
    sim.down_at(200.0, 100.0, 0.0);
    sim.mv_at(200.0, 106.0, 16.0); // lock + re-anchor (activation travel discarded)
    sim.mv_at(200.0, 426.0, 300.0); // 320 px past the anchor
    let v = sim.pull.view();
    let t = v.transform.unwrap();
    assert!((t.y - 111.6619859).abs() < 1e-6, "{}", t.y);
    assert_eq!(v.progress, Some(1.0));
    assert_close(t.scale, 0.85);

    sim.up_at(200.0, 426.0, 320.0);
    assert!(sim.pull.view().dismissing);
}

#[test]
fn at_e27_short_pull_of_60px_snaps_back_within_the_spring_duration() {
    // AT-E27: y = 47.22 px, progress 0.6, scale 0.91; release velocity from the last five
    // samples < 400 px/s, so it must not dismiss and must settle within the 270 ms spring.
    let mut sim = Sim::new();
    sim.down_at(200.0, 100.0, 0.0);
    sim.mv_at(200.0, 106.0, 16.0);
    sim.mv_at(200.0, 166.0, 300.0);
    let v = sim.pull.view();
    let t = v.transform.unwrap();
    assert_close(t.y, 47.21632083);
    assert_eq!(v.progress, Some(0.6));
    assert_close(t.scale, 0.91);

    sim.up_at(200.0, 166.0, 300.0);
    let v = sim.pull.view();
    assert!(!v.dismissing);
    assert!(v.snapping);

    // Ideal ≈ 270 ms: still snapping one frame before, finished at 270 ms.
    sim.frame_at(300.0 + SNAP_DURATION - 1.0);
    assert!(sim.pull.view().snapping);
    sim.frame_at(300.0 + SNAP_DURATION);
    let v = sim.pull.view();
    assert!(!v.snapping);
    assert_eq!(v.progress, None);
    assert_eq!(v.transform, None);
}

/// ICR C-PULL-1: the listener effect's cleanup cancels a snap-back and clears every published var.
#[test]
fn ges_810_effect_cleanup_cancels_the_snap_back_and_clears_the_transform() {
    let mut sim = Sim::new();
    sim.down_at(200.0, 300.0, 0.0);
    sim.mv_at(200.0, 100.0, 10.0);
    sim.mv_at(200.0, 150.0, 20.0);
    sim.up_at(200.0, 150.0, 20.0);
    assert!(sim.pull.view().snapping);
    assert!(sim.pull.wants_frame());
    sim.effects();
    sim.pull.reset();
    let v = sim.pull.view();
    assert!(!v.snapping);
    assert!(!v.pulling);
    assert_eq!(v.progress, None);
    assert_eq!(v.snap_vars, None);
    assert_eq!(v.transform, None);
    assert_eq!(v.target, None);
    assert!(!sim.pull.wants_frame());
    assert_eq!(sim.pull.next_deadline(), None);
}

/// ICR C-PULL-1: refs survive an effect re-run, so a pull disabled mid-drag keeps its pointer id (quirk).
#[test]
fn ges_801_effect_cleanup_mid_drag_keeps_the_pointer_ref() {
    let mut sim = Sim::new();
    sim.down_at(200.0, 200.0, 0.0);
    sim.mv_at(200.0, 225.0, 16.0);
    assert!(sim.pull.view().pulling);
    sim.pull.reset();
    assert_eq!(sim.effects(), vec![PullEffect::CapturePointer(1)]);
    assert!(!sim.pull.view().pulling);
    assert_eq!(sim.pull.view().transform, None);
    assert_eq!(sim.pull.pointer_id, Some(1));
}
