//! Tests for `reveal_wait`: CLS-021 and the A10 settle bounds (earliest 3 frames, latest 8; a missing rect
//! does not reset the stable count). ramka ships no unit test for `L/reveal-wait.ts`, so these are the spec
//! vectors (PLAN §1.1 rule 9) with frame counts, not milliseconds (EMU-013).

use super::*;

fn fc(frame: u64) -> FrameClock {
    FrameClock {
        frame,
        now: frame as f64 * (1000.0 / 60.0),
    }
}

fn rect(left: f64, top: f64, width: f64, height: f64) -> Rect {
    Rect::new(left, top, width, height)
}

const R: [f64; 4] = [10.0, 20.0, 100.0, 50.0];

fn r() -> Rect {
    rect(R[0], R[1], R[2], R[3])
}

#[test]
fn cls021_settles_on_the_third_frame_when_the_rect_holds() {
    let mut wait = RevealWait::new(0);
    assert!(wait.wants_frame());
    assert_eq!(wait.on_frame(fc(1), Some(r())), RevealStatus::Pending);
    assert_eq!(wait.frames, 1);
    assert_eq!(wait.stable_frames, 0);
    assert_eq!(wait.last_rect, Some(r()));
    assert_eq!(wait.on_frame(fc(2), Some(r())), RevealStatus::Pending);
    assert_eq!(wait.frames, 2);
    assert_eq!(wait.stable_frames, 1);
    // stable = 2 -> onSettled on the 3rd tick (A10: minimum settle = 3 frames).
    assert_eq!(wait.on_frame(fc(3), Some(r())), RevealStatus::Settled);
    assert_eq!(wait.frames, 3);
    assert_eq!(wait.stable_frames, 2);
    assert!(!wait.wants_frame());
}

#[test]
fn cls021_settles_on_the_eighth_frame_when_the_trigger_never_mounts() {
    let mut wait = RevealWait::new(0);
    for frame in 1..REVEAL_TRIGGER_MAX_FRAMES as u64 {
        assert_eq!(wait.on_frame(fc(frame), None), RevealStatus::Pending);
        assert_eq!(wait.frames, frame as u32);
        assert_eq!(wait.stable_frames, 0);
        assert_eq!(wait.last_rect, None);
        assert!(wait.wants_frame());
    }
    // frames = 8 -> the budget is exhausted (A10: maximum settle = 8 frames).
    assert_eq!(
        wait.on_frame(fc(REVEAL_TRIGGER_MAX_FRAMES as u64), None),
        RevealStatus::Settled
    );
    assert_eq!(wait.frames, 8);
    assert!(!wait.wants_frame());
}

#[test]
fn cls021_a_missing_rect_does_not_reset_the_stable_count() {
    let mut wait = RevealWait::new(0);
    assert_eq!(wait.on_frame(fc(1), Some(r())), RevealStatus::Pending);
    // No rect: `stable` and `lastRect` are left alone (RW:23-46, A10).
    assert_eq!(wait.on_frame(fc(2), None), RevealStatus::Pending);
    assert_eq!(wait.stable_frames, 0);
    assert_eq!(wait.last_rect, Some(r()));
    // The same rect again compares equal to the remembered one -> stable = 1.
    assert_eq!(wait.on_frame(fc(3), Some(r())), RevealStatus::Pending);
    assert_eq!(wait.stable_frames, 1);
    assert_eq!(wait.on_frame(fc(4), Some(r())), RevealStatus::Settled);
    assert_eq!(wait.frames, 4);
}

#[test]
fn cls021_a_moved_rect_resets_the_stable_count() {
    let mut wait = RevealWait::new(0);
    let moved = rect(10.0, 21.0, 100.0, 50.0);
    assert_eq!(wait.on_frame(fc(1), Some(r())), RevealStatus::Pending);
    assert_eq!(wait.on_frame(fc(2), Some(moved)), RevealStatus::Pending);
    assert_eq!(wait.stable_frames, 0);
    assert_eq!(wait.on_frame(fc(3), Some(moved)), RevealStatus::Pending);
    assert_eq!(wait.stable_frames, 1);
    assert_eq!(wait.on_frame(fc(4), Some(moved)), RevealStatus::Settled);
}

#[test]
fn cls021_compares_all_four_rect_fields_exactly() {
    // `rect.top === lastRect.top && left === ... && width === ... && height === ...`
    let variants = [
        rect(10.0, 20.0, 100.0, 50.000_001),
        rect(10.0, 20.0, 100.000_001, 50.0),
        rect(10.0, 20.000_001, 100.0, 50.0),
        rect(10.000_001, 20.0, 100.0, 50.0),
    ];
    for variant in variants {
        let mut wait = RevealWait::new(0);
        assert_eq!(wait.on_frame(fc(1), Some(r())), RevealStatus::Pending);
        assert_eq!(wait.on_frame(fc(2), Some(variant)), RevealStatus::Pending);
        assert_eq!(wait.stable_frames, 0);
    }
}

#[test]
fn cls021_the_first_tick_runs_in_the_next_frame() {
    let mut wait = RevealWait::new(5);
    // Issued in frame 5: the frame-5 build pass does not tick.
    assert_eq!(wait.on_frame(fc(5), Some(r())), RevealStatus::Pending);
    assert_eq!(wait.frames, 0);
    assert!(wait.wants_frame());
    // A skipped frame does not skip the tick: the request is still pending.
    assert_eq!(wait.on_frame(fc(7), Some(r())), RevealStatus::Pending);
    assert_eq!(wait.frames, 1);
}

#[test]
fn cls021_abort_stops_silently() {
    let mut wait = RevealWait::new(0);
    wait.abort();
    assert_eq!(wait.on_frame(fc(1), Some(r())), RevealStatus::Pending);
    // `if (signal.aborted) return;` — no frame counted, no settle, no further request.
    assert_eq!(wait.frames, 0);
    assert!(wait.aborted);
    assert!(!wait.wants_frame());
}

#[test]
fn cls021_settles_exactly_once() {
    let mut wait = RevealWait::new(0);
    assert_eq!(wait.on_frame(fc(1), Some(r())), RevealStatus::Pending);
    assert_eq!(wait.on_frame(fc(2), Some(r())), RevealStatus::Pending);
    assert_eq!(wait.on_frame(fc(3), Some(r())), RevealStatus::Settled);
    for frame in 4..10 {
        assert_eq!(wait.on_frame(fc(frame), Some(r())), RevealStatus::Pending);
    }
    assert_eq!(wait.frames, 3);
    assert!(!wait.wants_frame());
}

#[test]
fn a10_settle_bounds_are_three_to_eight_frames() {
    // With a stable rect: exactly 3.
    let mut wait = RevealWait::new(0);
    let mut ticks = 0;
    for frame in 1..=REVEAL_TRIGGER_MAX_FRAMES as u64 {
        ticks += 1;
        if wait.on_frame(fc(frame), Some(r())) == RevealStatus::Settled {
            break;
        }
    }
    assert_eq!(ticks, 3);
    // Without a rect: exactly the 8-frame budget.
    let mut wait = RevealWait::new(0);
    let mut ticks = 0;
    for frame in 1..=REVEAL_TRIGGER_MAX_FRAMES as u64 {
        ticks += 1;
        if wait.on_frame(fc(frame), None) == RevealStatus::Settled {
            break;
        }
    }
    assert_eq!(ticks, REVEAL_TRIGGER_MAX_FRAMES);
    assert!((3..=8).contains(&ticks));
}
