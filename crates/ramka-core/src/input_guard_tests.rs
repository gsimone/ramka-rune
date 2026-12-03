//! Tests for `input_guard`. Port of `L/vt-input-guard.test.ts` (every case, same vectors) plus the spec
//! statements OPN-040, OPN-041 and EMU-018.
//!
//! The TS tests dispatch DOM events; here the same sequences are scripted on the guard's own API:
//! - `dispatchTouchMove()` ⇒ [`InputGuard::on_touch_move`] (true = `preventDefault`),
//! - `dispatchTouchMove(false)` (non-cancelable) ⇒ the caller's `cancelable` check (the guard does not
//!   read it; see the module doc),
//! - `touchstart`/`touchend`/`touchcancel` ⇒ [`InputGuard::on_touch_start`] / [`InputGuard::on_touch_settled`],
//! - `dispatchWheel(target)` ⇒ [`InputGuard::on_wheel`] with `targets_root = target === documentElement`,
//! - `vi.advanceTimersByTime(dt)` ⇒ [`Sim::tick`] (advance the lightbox clock, then `on_timers`),
//! - `document.documentElement.style.overscrollBehaviorX` ⇒ SKP-016, not modelled (the attachment tests
//!   assert the equivalent ref-counted attach/detach).

use super::*;

struct Sim {
    guard: InputGuard,
    now: Ms,
}

impl Sim {
    fn new() -> Self {
        Sim {
            guard: InputGuard::new(),
            now: 0.0,
        }
    }
    /// `vi.advanceTimersByTime(dt)`: move the clock, then fire whatever became due.
    fn tick(&mut self, dt: Ms) {
        self.now += dt;
        self.guard.on_timers(self.now);
    }
    /// `dispatchWheel(target)` at the current clock; true = `defaultPrevented` (swallowed).
    fn wheel(&mut self, targets_root: bool) -> bool {
        self.guard.on_wheel(self.now, targets_root) == WheelVerdict::Swallow
    }
    /// `dispatchWheel(target)` with an explicit `event.timeStamp`.
    fn wheel_at(&mut self, t: Ms, targets_root: bool) -> bool {
        self.guard.on_wheel(t, targets_root) == WheelVerdict::Swallow
    }
}

#[test]
fn wheel_constants_match_the_ts() {
    // L/vt-input-guard.ts:70,72
    assert_eq!(WHEEL_QUIET_MS, 1000.0);
    assert_eq!(WHEEL_STREAM_GAP_MS, 50.0);
}

#[test]
fn does_nothing_before_acquisition() {
    let mut sim = Sim::new();
    assert!(!sim.guard.on_touch_move());
    // No listener exists while detached, so a wheel is delivered normally and arms no timer.
    assert!(!sim.wheel(true));
    assert_eq!(sim.guard.next_deadline(), None);
    assert!(!sim.guard.is_attached());
}

#[test]
fn prevents_cancelable_touchmove_while_held_stops_after_release() {
    let mut sim = Sim::new();
    let release = sim.guard.acquire(GuardMorph::Open, sim.now);
    assert!(sim.guard.on_touch_move());
    sim.guard.release(release);
    assert!(!sim.guard.on_touch_move());
}

#[test]
fn non_cancelable_touchmove_is_the_callers_gate() {
    // The TS handler preventDefaults only `event.cancelable` moves. The guard reports "swallow while
    // attached" and the binding applies the `cancelable` check (see the module doc) — so a non-cancelable
    // move is left alone while the guard still holds the stream.
    let mut sim = Sim::new();
    let release = sim.guard.acquire(GuardMorph::Open, sim.now);
    let attached = sim.guard.on_touch_move();
    let cancelable = false;
    assert!(!(attached && cancelable));
    assert!(attached);
    sim.guard.release(release);
}

#[test]
fn is_ref_counted_across_overlapping_morphs() {
    let mut sim = Sim::new();
    let release_a = sim.guard.acquire(GuardMorph::Open, sim.now);
    let release_b = sim.guard.acquire(GuardMorph::Open, sim.now);
    assert_eq!(sim.guard.hold_count, 2);
    sim.guard.release(release_a);
    assert!(sim.guard.on_touch_move());
    sim.guard.release(release_b);
    assert!(!sim.guard.on_touch_move());
}

#[test]
fn release_is_idempotent() {
    let mut sim = Sim::new();
    let release_a = sim.guard.acquire(GuardMorph::Open, sim.now);
    let release_b = sim.guard.acquire(GuardMorph::Open, sim.now);
    sim.guard.release(release_a);
    sim.guard.release(release_a);
    // A double release must not steal B's hold.
    assert!(sim.guard.on_touch_move());
    sim.guard.release(release_b);
    assert!(!sim.guard.on_touch_move());
}

#[test]
fn defers_teardown_while_a_finger_is_still_down_detaches_on_final_touchend() {
    let mut sim = Sim::new();
    let release = sim.guard.acquire(GuardMorph::Open, sim.now);
    sim.guard.on_touch_start();
    sim.guard.release(release);
    // Gesture still in flight — its moves must stay swallowed.
    assert!(sim.guard.on_touch_move());
    // One finger lifts but another remains — keep guarding.
    sim.guard.on_touch_settled(1);
    assert!(sim.guard.on_touch_move());
    // Last finger lifts — guard detaches.
    sim.guard.on_touch_settled(0);
    assert!(!sim.guard.on_touch_move());
}

#[test]
fn touchcancel_also_completes_a_deferred_teardown() {
    let mut sim = Sim::new();
    let release = sim.guard.acquire(GuardMorph::Open, sim.now);
    sim.guard.on_touch_start();
    sim.guard.release(release);
    sim.guard.on_touch_settled(0);
    assert!(!sim.guard.on_touch_move());
}

#[test]
fn a_touch_ending_while_still_held_does_not_tear_the_guard_down() {
    let mut sim = Sim::new();
    let release = sim.guard.acquire(GuardMorph::Open, sim.now);
    sim.guard.on_touch_start();
    sim.guard.on_touch_settled(0);
    assert!(sim.guard.on_touch_move());
    sim.guard.release(release);
    assert!(!sim.guard.on_touch_move());
}

#[test]
fn a_release_from_before_a_test_reset_cannot_leave_the_guard_attached() {
    let mut sim = Sim::new();
    let stale = sim.guard.acquire(GuardMorph::Open, sim.now);
    sim.guard.reset();
    assert!(!sim.guard.is_attached());
    assert_eq!(sim.guard.hold_count, 0);
    let release = sim.guard.acquire(GuardMorph::Open, sim.now);
    sim.guard.release(stale);
    sim.guard.release(release);
    assert!(!sim.guard.on_touch_move());
}

// ---------------------------------------------------------------------------
// Wheel (OPN-041). A swipe begun during a morph keeps its root target to its
// end; a swipe begun after it targets the content under the pointer.
// ---------------------------------------------------------------------------

#[test]
fn prevents_wheel_while_held_stops_after_release() {
    let mut sim = Sim::new();
    assert!(!sim.wheel(true));
    let release = sim.guard.acquire(GuardMorph::Open, sim.now);
    assert!(sim.wheel(true));
    sim.guard.release(release);
    sim.tick(1100.0);
    assert!(!sim.wheel(true));
}

#[test]
fn keeps_swallowing_a_wheel_stream_that_outlives_the_morph_detaches_once_it_goes_quiet() {
    let mut sim = Sim::new();
    let release = sim.guard.acquire(GuardMorph::Open, sim.now);
    assert!(sim.wheel(true));
    sim.guard.release(release);
    // The same swipe keeps flowing after the morph ends — still swallowed, so it can neither swipe back
    // nor start scrolling the slides.
    for _ in 0..10 {
        sim.tick(16.0);
        assert!(sim.wheel(true));
    }
    // Fingers resting mid-swipe pause the stream without ending the gesture.
    sim.tick(500.0);
    assert!(sim.wheel(true));
    sim.tick(1100.0);
    assert!(!sim.wheel(true));
}

#[test]
fn lets_a_new_swipe_through_at_once_when_it_follows_the_swallowed_tail_without_a_gap() {
    let mut sim = Sim::new();
    let release = sim.guard.acquire(GuardMorph::Open, sim.now);
    sim.wheel(true);
    sim.guard.release(release);
    sim.tick(16.0);
    assert!(sim.wheel(true));
    // The next swipe hit-tests the live DOM before any quiet gap.
    sim.tick(16.0);
    assert!(!sim.wheel(false));
    assert!(!sim.wheel(false));
    // SKP-016: the overscroll-behavior-x veto outlasting the pass-through until the stream ends is the
    // host page's; here the guard stays attached (and still passing through) until the quiet timer fires.
    assert!(sim.guard.is_attached());
    sim.tick(1100.0);
    assert!(!sim.guard.is_attached());
}

#[test]
fn after_a_close_swallows_a_continuous_stream_aimed_at_the_page_until_it_pauses() {
    let mut sim = Sim::new();
    let release = sim.guard.acquire(GuardMorph::Close, sim.now);
    sim.wheel(false);
    sim.guard.release(release);
    // The dismissing flick's momentum, retargeted at the page once the lightbox unmounted.
    for _ in 0..10 {
        sim.tick(16.0);
        assert!(sim.wheel(false));
    }
    // Fingers land again: a new gesture scrolls the page at once.
    sim.tick(80.0);
    assert!(!sim.wheel(false));
    sim.tick(16.0);
    assert!(!sim.wheel(false));
}

#[test]
fn after_a_close_a_gap_ends_the_swallowed_stream_even_before_the_guard_detaches() {
    let mut sim = Sim::new();
    let release = sim.guard.acquire(GuardMorph::Close, sim.now);
    sim.wheel(true);
    sim.guard.release(release);
    sim.tick(200.0);
    assert!(!sim.wheel(false));
}

#[test]
fn after_a_close_a_wheel_started_during_it_scrolls_the_page_at_once() {
    let mut sim = Sim::new();
    let release = sim.guard.acquire(GuardMorph::Close, sim.now);
    sim.tick(200.0);
    // A mouse wheel spun during the close: aimed at <html> while held…
    assert!(sim.wheel(true));
    sim.guard.release(release);
    // …and at the page once it's over.
    sim.tick(16.0);
    assert!(!sim.wheel(false));
}

#[test]
fn after_a_close_keeps_swallowing_a_stream_still_aimed_at_html_past_a_gap() {
    let mut sim = Sim::new();
    let release = sim.guard.acquire(GuardMorph::Close, sim.now);
    sim.wheel(true);
    sim.guard.release(release);
    sim.tick(200.0);
    assert!(sim.wheel(true));
}

#[test]
fn an_open_during_a_close_tail_keeps_the_open_rule_for_its_own_swipe() {
    let mut sim = Sim::new();
    let release_close = sim.guard.acquire(GuardMorph::Close, sim.now);
    sim.wheel(false);
    sim.guard.release(release_close);
    sim.tick(16.0);
    sim.wheel(false);
    let release_open = sim.guard.acquire(GuardMorph::Open, sim.now);
    sim.tick(16.0);
    sim.wheel(true);
    sim.guard.release(release_open);
    // A swipe begun during the open, resuming after its fingers rested.
    sim.tick(200.0);
    assert!(sim.wheel(true));
}

#[test]
fn after_an_open_a_gap_does_not_let_the_rest_of_a_swipe_aimed_at_html_through() {
    let mut sim = Sim::new();
    let release = sim.guard.acquire(GuardMorph::Open, sim.now);
    sim.wheel(true);
    sim.guard.release(release);
    sim.tick(200.0);
    assert!(sim.wheel(true));
}

#[test]
fn keeps_swallowing_wheel_aimed_at_live_content_while_held() {
    let mut sim = Sim::new();
    let release = sim.guard.acquire(GuardMorph::Open, sim.now);
    assert!(sim.wheel(false));
    sim.guard.release(release);
}

#[test]
fn a_morph_starting_during_pass_through_swallows_wheel_again() {
    let mut sim = Sim::new();
    let release_open = sim.guard.acquire(GuardMorph::Open, sim.now);
    sim.wheel(true);
    sim.guard.release(release_open);
    assert!(!sim.wheel(false));
    let release_close = sim.guard.acquire(GuardMorph::Close, sim.now);
    assert!(sim.wheel(true));
    sim.guard.release(release_close);
}

#[test]
fn stops_swallowed_wheel_events_from_reaching_the_lightbox_handlers() {
    let mut sim = Sim::new();
    let release = sim.guard.acquire(GuardMorph::Open, sim.now);
    // preventDefault + stopPropagation: the lightbox's own wheel handlers never see it.
    assert_eq!(sim.guard.on_wheel(sim.now, false), WheelVerdict::Swallow);
    sim.guard.release(release);
}

#[test]
fn stays_attached_through_two_holds_until_both_release() {
    // L/vt-input-guard.test.ts `sets overscroll-behavior-x: none on the root while attached…` — the root
    // style itself is SKP-016; the observable is one attachment covering both holds.
    let mut sim = Sim::new();
    let release_a = sim.guard.acquire(GuardMorph::Open, sim.now);
    let release_b = sim.guard.acquire(GuardMorph::Open, sim.now);
    assert!(sim.guard.is_attached());
    sim.guard.release(release_a);
    assert!(sim.guard.is_attached());
    sim.guard.release(release_b);
    assert!(!sim.guard.is_attached());
}

#[test]
fn a_quiet_wheel_stream_while_still_held_does_not_tear_the_guard_down() {
    let mut sim = Sim::new();
    let release = sim.guard.acquire(GuardMorph::Open, sim.now);
    sim.wheel(true);
    sim.tick(1100.0);
    assert!(sim.wheel(true));
    assert!(sim.guard.on_touch_move());
    sim.guard.release(release);
    sim.tick(1100.0);
    assert!(!sim.wheel(true));
}

// ---------------------------------------------------------------------------
// Boundaries of WHEEL_QUIET_MS / WHEEL_STREAM_GAP_MS (OPN-041 numbers).
// ---------------------------------------------------------------------------

#[test]
fn close_tail_arms_only_for_a_wheel_inside_the_50_ms_window() {
    // A wheel 49.9 ms after the close hold starts arms the tail…
    let mut a = Sim::new();
    let release = a.guard.acquire(GuardMorph::Close, a.now);
    assert!(a.wheel_at(49.9, false));
    a.guard.release(release);
    assert!(a.wheel_at(49.9 + 16.0, false));

    // …a wheel at exactly 50 ms does not (`< 50`).
    let mut b = Sim::new();
    let release = b.guard.acquire(GuardMorph::Close, b.now);
    assert!(b.wheel_at(50.0, true));
    b.guard.release(release);
    assert!(!b.wheel_at(66.0, false));
}

#[test]
fn close_tail_ends_at_exactly_the_50_ms_gap() {
    let mut sim = Sim::new();
    let release = sim.guard.acquire(GuardMorph::Close, sim.now);
    assert!(sim.wheel_at(0.0, false)); // arms the close tail
    sim.guard.release(release);
    // `gap >= WHEEL_STREAM_GAP_MS` passes at exactly 50 ms.
    assert!(!sim.wheel_at(50.0, false));
}

#[test]
fn next_deadline_is_the_wheel_quiet_timer() {
    let mut sim = Sim::new();
    let release = sim.guard.acquire(GuardMorph::Open, sim.now);
    assert_eq!(sim.guard.next_deadline(), None);
    // Every wheel event re-arms `setTimeout(onWheelQuiet, 1000)` at its own timestamp.
    sim.guard.on_wheel(40.0, false);
    assert_eq!(sim.guard.next_deadline(), Some(1040.0));
    sim.guard.on_wheel(100.0, false);
    assert_eq!(sim.guard.next_deadline(), Some(1100.0));
    sim.guard.on_timers(1099.9);
    assert_eq!(sim.guard.next_deadline(), Some(1100.0));
    assert!(sim.guard.is_attached());
    // The quiet timer fires once and only detaches when no hold and no touch remain.
    sim.guard.on_timers(1100.0);
    assert_eq!(sim.guard.next_deadline(), None);
    assert!(sim.guard.is_attached());
    sim.guard.release(release);
    assert!(!sim.guard.is_attached());
}

#[test]
fn every_wheel_event_refreshes_the_quiet_window() {
    // A stream with an event every 900 ms (below WHEEL_QUIET_MS) never detaches.
    let mut sim = Sim::new();
    let release = sim.guard.acquire(GuardMorph::Open, sim.now);
    sim.wheel(true);
    sim.guard.release(release);
    for i in 0..5 {
        sim.tick(900.0);
        assert!(sim.guard.is_attached(), "detached before event {}", i + 1);
        assert!(sim.wheel(true));
    }
    // One 1000 ms of silence ends it.
    sim.tick(1000.0);
    assert!(!sim.guard.is_attached());
}

#[test]
fn pass_through_lets_even_a_root_targeted_wheel_through() {
    // Ramka quirk (IG:132): once pass-through is on, the guard returns before it looks at the target,
    // so even a wheel still aimed at <html> is delivered from then on.
    let mut sim = Sim::new();
    let release = sim.guard.acquire(GuardMorph::Open, sim.now);
    assert!(sim.wheel(true));
    sim.guard.release(release);
    sim.tick(16.0);
    assert!(!sim.wheel(false)); // enters pass-through
    assert!(!sim.wheel(false));
    assert!(!sim.wheel(true));
}
