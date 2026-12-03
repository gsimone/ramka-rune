//! Tests for `css`: CSS Transitions Level 1 semantics + the spec's vectors (PLAN §1.1 rule 9).
//!
//! There is no ramka unit-test file for this module (the browser provides the behaviour); the numeric
//! expectations here come from the spec appendices: AT-H07 (open/close fades: ROOT_FADE/360 → 0.826 at
//! 90 ms, 0.972 at 180 ms; EASE/200 → 0.802 at 100 ms, tolerance 1e-3 per UI-702), UI-700 (reversal),
//! UI-621 (visibility step), TRG-020…022 (trigger hide rule) and CSS L1 §3–4 with `linear` for exact
//! arithmetic.
use super::*;
use crate::easing::{EASE, LinearStops, ROOT_FADE};

fn spec(duration_ms: f64, easing: Easing, delay_ms: f64) -> TransitionSpec {
    TransitionSpec {
        duration_ms,
        easing,
        delay_ms,
        starting_style: None,
    }
}

fn linear(duration_ms: f64, delay_ms: f64) -> TransitionSpec {
    spec(duration_ms, Easing::Linear, delay_ms)
}

fn assert_close(actual: f64, expected: f64, eps: f64) {
    assert!(
        (actual - expected).abs() <= eps,
        "expected {expected}, got {actual} (|diff| = {})",
        (actual - expected).abs()
    );
}

const ROOT_FADE_360: f64 = 360.0;

fn root_fade_360() -> TransitionSpec {
    spec(ROOT_FADE_360, Easing::Bezier(ROOT_FADE), 0.0)
}

// ---------------------------------------------------------------------------------------------
// AT-H07 — open/close fades (UI-607/608, UI-621 chrome, UI-700)
// ---------------------------------------------------------------------------------------------

#[test]
fn at_h07_backdrop_and_content_fade_root_fade_360() {
    let s = root_fade_360();
    let mut t = Transition::new(0.0);
    t.set_target(1.0, Some(&s), 0.0);

    // The transition starts at the style change: first sampled frame = start value.
    assert_eq!(t.value(0.0), 0.0);
    assert!(t.is_running(0.0));
    assert_eq!(t.end_time(), Some(360.0));

    // AT-H07: at 90 ms ≈ 0.826, at 180 ms ≈ 0.972 (UI-702: browser parity within 1e-3).
    assert_close(t.value(90.0), 0.826, 1e-3);
    assert_close(t.value(180.0), 0.972, 1e-3);
    // Our evaluator's exact values (ramka's bisection, L/vt-timing.ts:18-36).
    assert_close(t.value(90.0), 0.8256224307061865, 1e-12);
    assert_close(t.value(180.0), 0.9717792539106347, 1e-12);

    // At the end time the value is the target and the transition completes (≙ transitionend).
    assert_eq!(t.value(360.0), 1.0);
    assert!(!t.is_running(360.0));
    assert!(t.on_frame(360.0));
    assert!(!t.on_frame(360.0), "transitionend fires once");
    assert_eq!(t.value(720.0), 1.0);
}

#[test]
fn at_h07_chrome_fade_ease_200() {
    let s = spec(200.0, Easing::Bezier(EASE), 0.0);
    let mut t = Transition::new(0.0);
    t.set_target(1.0, Some(&s), 0.0);
    // UI-621 chrome: opacity 200 ms ease, starting from 0 on the first frame.
    assert_eq!(t.value(0.0), 0.0);
    assert_close(t.value(100.0), 0.802, 1e-3);
    assert_close(t.value(100.0), 0.8024024240431935, 1e-12);
    assert_eq!(t.value(200.0), 1.0);
    assert!(t.on_frame(200.0));
}

#[test]
fn at_h07_close_reverse_to_zero() {
    let s = root_fade_360();
    let mut t = Transition::mount(
        1.0,
        &TransitionSpec {
            starting_style: Some(0.0),
            ..s.clone()
        },
        0.0,
    );
    // Open finished.
    assert!(t.on_frame(360.0));
    assert_eq!(t.value(360.0), 1.0);

    // AT-H07 close: reverse to 0 over 360 ms with the same curve.
    t.set_target(0.0, Some(&s), 400.0);
    assert_eq!(t.value(400.0), 1.0);
    assert_close(t.value(490.0), 0.174, 1e-3);
    assert_close(t.value(580.0), 0.028, 1e-3);
    assert_eq!(t.end_time(), Some(760.0));
    assert_eq!(t.value(760.0), 0.0);
    assert!(t.on_frame(760.0));
}

// ---------------------------------------------------------------------------------------------
// UI-701 / EMU-005 — `@starting-style` first frame
// ---------------------------------------------------------------------------------------------

#[test]
fn ui_701_mount_starts_from_starting_style() {
    let s = TransitionSpec {
        duration_ms: 360.0,
        easing: Easing::Bezier(ROOT_FADE),
        delay_ms: 0.0,
        starting_style: Some(0.0),
    };
    let t = Transition::mount(1.0, &s, 0.0);
    // First displayed frame is the starting value, then the resting value is targeted.
    assert_eq!(t.value(0.0), 0.0);
    assert_close(t.value(90.0), 0.826, 1e-3);
    assert_close(t.value(180.0), 0.972, 1e-3);
    assert_eq!(t.end_time(), Some(360.0));
    assert_eq!(t.target(), 1.0);
}

#[test]
fn ui_701_mount_without_starting_style_rests_at_target() {
    let t = Transition::mount(1.0, &root_fade_360(), 0.0);
    assert_eq!(t.value(0.0), 1.0);
    assert!(!t.is_running(0.0));
    assert_eq!(t.end_time(), None);
}

#[test]
fn ui_701_mount_with_equal_starting_style_does_not_transition() {
    let s = TransitionSpec {
        starting_style: Some(1.0),
        ..root_fade_360()
    };
    let t = Transition::mount(1.0, &s, 0.0);
    assert_eq!(t.value(0.0), 1.0);
    assert!(!t.is_running(0.0));
}

#[test]
fn ui_701_mount_with_zero_combined_duration_jumps() {
    let s = TransitionSpec {
        starting_style: Some(0.0),
        ..linear(0.0, 0.0)
    };
    let t = Transition::mount(1.0, &s, 0.0);
    // Combined duration 0 ⇒ no transition started: the element rests at its target right away.
    assert_eq!(t.value(0.0), 1.0);
    assert!(!t.is_running(0.0));
}

#[test]
fn ui_701_mount_with_delay_holds_the_starting_value() {
    let s = TransitionSpec {
        starting_style: Some(0.0),
        ..linear(200.0, 100.0)
    };
    let t = Transition::mount(1.0, &s, 0.0);
    assert_eq!(t.value(50.0), 0.0);
    assert_eq!(
        t.value(100.0),
        0.0,
        "at the start time the value is the start value"
    );
    assert_close(t.value(150.0), 0.25, 1e-12);
    assert_eq!(t.value(300.0), 1.0);
    assert_eq!(t.end_time(), Some(300.0));
}

// ---------------------------------------------------------------------------------------------
// UI-700 — starting from the current value, transition-delay, no restart when unchanged
// ---------------------------------------------------------------------------------------------

#[test]
fn ui_700_transition_starts_from_the_current_value() {
    let s = linear(1000.0, 0.0);
    let mut t = Transition::new(0.0);
    t.set_target(1.0, Some(&s), 0.0);
    assert_close(t.value(400.0), 0.4, 1e-12);

    // A new target mid-flight starts from the current value and uses the full declared duration.
    t.set_target(2.0, Some(&s), 400.0);
    assert_close(t.value(400.0), 0.4, 1e-12);
    assert_eq!(t.end_time(), Some(1400.0));
    assert_close(t.value(900.0), 1.2, 1e-12);
    assert_eq!(t.value(1400.0), 2.0);
}

#[test]
fn ui_700_same_target_does_not_restart_the_running_transition() {
    let s = linear(1000.0, 0.0);
    let mut t = Transition::new(0.0);
    t.set_target(1.0, Some(&s), 0.0);
    t.set_target(1.0, Some(&s), 400.0);
    // The running transition's end value equals the after-change value ⇒ left alone.
    assert_eq!(t.end_time(), Some(1000.0));
    assert_close(t.value(600.0), 0.6, 1e-12);
    assert_eq!(t.value(1000.0), 1.0);
}

#[test]
fn ui_700_no_transition_when_the_value_does_not_change() {
    let s = linear(1000.0, 0.0);
    let mut t = Transition::new(0.25);
    t.set_target(0.25, Some(&s), 0.0);
    assert!(!t.is_running(0.0));
    assert_eq!(t.value(0.0), 0.25);
    assert_eq!(t.end_time(), None);
}

#[test]
fn ui_700_current_value_equal_to_target_cancels_and_freezes() {
    let s = linear(1000.0, 0.0);
    let mut t = Transition::new(0.0);
    t.set_target(1.0, Some(&s), 0.0);
    assert_close(t.value(500.0), 0.5, 1e-12);
    // After-change value equals the current value ⇒ cancel the running transition, start nothing.
    t.set_target(0.5, Some(&s), 500.0);
    assert!(!t.is_running(500.0));
    assert_eq!(t.value(500.0), 0.5);
    assert_eq!(t.value(1000.0), 0.5);
    assert!(!t.on_frame(1000.0));
}

#[test]
fn ui_700_delay_holds_the_start_value() {
    let s = linear(200.0, 100.0);
    let mut t = Transition::new(0.0);
    t.set_target(1.0, Some(&s), 0.0);
    assert_eq!(t.value(0.0), 0.0);
    assert_eq!(t.value(99.0), 0.0);
    assert_eq!(t.value(100.0), 0.0);
    assert_close(t.value(150.0), 0.25, 1e-12);
    assert_close(t.value(299.0), 0.995, 1e-12);
    assert_eq!(t.value(300.0), 1.0);
    assert!(t.is_running(299.0));
    assert!(!t.is_running(300.0));
    assert!(t.on_frame(300.0));
}

#[test]
fn ui_700_zero_duration_with_delay_jumps_at_the_end_of_the_delay() {
    // `transition: opacity 0s linear 100ms`: the delay holds the start value, then the transition
    // completes exactly at the start time (=== end time), so 100 ms is already the end value. Verified
    // against Chromium (a CSSTransition sampled at currentTime 99 → start, 100 → end).
    let s = linear(0.0, 100.0);
    let mut t = Transition::new(1.0);
    t.set_target(0.0, Some(&s), 0.0);
    assert_eq!(t.value(0.0), 1.0);
    assert_eq!(t.value(99.0), 1.0);
    assert!(t.is_running(99.0));
    assert_eq!(t.end_time(), Some(100.0));
    assert_eq!(t.value(100.0), 0.0);
    assert!(!t.is_running(100.0));
    assert!(t.on_frame(100.0));
}

#[test]
fn ui_700_zero_duration_reversal_uses_the_completed_timing_output() {
    // A zero-duration transition has already completed at its start time, so a new style change at
    // exactly that instant reverses from the end value with factor |1| = 1 (not 0): the full declared
    // duration, starting at the current (end) value.
    let jump = linear(0.0, 100.0);
    let back = linear(200.0, 0.0);
    let mut t = Transition::new(1.0);
    t.set_target(0.0, Some(&jump), 0.0);
    assert_eq!(t.value(100.0), 0.0);

    t.set_target(1.0, Some(&back), 100.0);
    assert_eq!(t.end_time(), Some(300.0));
    assert_eq!(t.value(100.0), 0.0);
    assert_close(t.value(200.0), 0.5, 1e-12);
    assert_eq!(t.value(300.0), 1.0);
}

#[test]
fn ui_700_delay_applies_the_timing_function_at_progress_zero() {
    // During the delay the animation is in its before phase (progress 0). For `linear`/`cubic-bezier`
    // that output is 0, so the delay holds the start value; a `linear()` whose first stop is not 0
    // yields that stop instead. Chromium: `opacity 200ms linear(0.5, 1) 100ms` from 1 → 0 reads 0.5
    // during the delay and at exactly the start time.
    let s = spec(200.0, Easing::Stops(LinearStops(vec![0.5, 1.0])), 100.0);
    let mut t = Transition::new(0.0);
    t.set_target(1.0, Some(&s), 0.0);
    assert_close(t.value(0.0), 0.5, 1e-12);
    assert_close(t.value(99.0), 0.5, 1e-12);
    assert_close(t.value(100.0), 0.5, 1e-12);
    // After the start time: 0.5 + 0.005 · 0.5 = 0.5025 at p = 0.005.
    assert_close(t.value(101.0), 0.5025, 1e-12);
}

#[test]
fn ui_700_reversal_during_the_delay_uses_the_progress_zero_timing_output() {
    // Chromium-verified: `opacity 200ms linear(0.5, 1) 500ms` from 1 → 0, reversed to 1 at 200 ms
    // (still in the delay). The current value is 0.5, the factor is |linear(0)| = 0.5, the new
    // duration is 100 ms and its delay is 500 ms, so the new delay reports lerp(0.5, 1, 0.5) = 0.75.
    let s = spec(200.0, Easing::Stops(LinearStops(vec![0.5, 1.0])), 500.0);
    let mut t = Transition::new(1.0);
    t.set_target(0.0, Some(&s), 0.0);
    assert_close(t.value(200.0), 0.5, 1e-12);

    t.set_target(1.0, Some(&s), 200.0);
    assert_eq!(t.end_time(), Some(800.0));
    assert_close(t.value(200.0), 0.75, 1e-12);
    assert_close(t.value(700.0), 0.75, 1e-12);
    assert_close(t.value(750.0), 0.875, 1e-12);
    assert_eq!(t.value(800.0), 1.0);
}

#[test]
fn ui_700_negative_delay_starts_mid_curve() {
    let s = linear(400.0, -100.0);
    let mut t = Transition::new(0.0);
    t.set_target(1.0, Some(&s), 0.0);
    // start_time = -100, so t = 0 is already 100 ms into the 400 ms duration.
    assert_close(t.value(0.0), 0.25, 1e-12);
    assert_eq!(t.end_time(), Some(300.0));
    assert_eq!(t.value(300.0), 1.0);
}

#[test]
fn ui_700_combined_duration_zero_or_less_jumps() {
    let mut t = Transition::new(0.0);
    t.set_target(1.0, Some(&linear(0.0, 0.0)), 0.0);
    assert_eq!(t.value(0.0), 1.0);
    assert!(!t.is_running(0.0));

    let mut t = Transition::new(0.0);
    // max(200, 0) + (-200) = 0 ⇒ no transition.
    t.set_target(1.0, Some(&linear(200.0, -200.0)), 0.0);
    assert_eq!(t.value(0.0), 1.0);
    assert!(!t.is_running(0.0));
}

#[test]
fn ui_700_no_spec_cancels_and_jumps() {
    let s = linear(1000.0, 0.0);
    let mut t = Transition::new(0.0);
    t.set_target(1.0, Some(&s), 0.0);
    // `transition: none` while pulling (UI-607/608): the value follows instantly.
    t.set_target(0.25, None, 300.0);
    assert_eq!(t.value(300.0), 0.25);
    assert!(!t.is_running(300.0));
    assert_eq!(t.end_time(), None);
}

#[test]
fn snap_jumps_and_cancels() {
    let s = linear(1000.0, 0.0);
    let mut t = Transition::new(0.0);
    t.set_target(1.0, Some(&s), 0.0);
    assert_close(t.value(500.0), 0.5, 1e-12);
    t.snap(0.75);
    assert_eq!(t.value(500.0), 0.75);
    assert_eq!(t.target(), 0.75);
    assert!(!t.is_running(500.0));
}

#[test]
fn value_after_the_end_time_is_the_target_even_before_on_frame() {
    // CSS L1 §5: the transition is complete at/after its end time, so the computed value is the target
    // (a linear curve sampled late must not extrapolate past it).
    let s = linear(200.0, 0.0);
    let mut t = Transition::new(0.0);
    t.set_target(1.0, Some(&s), 0.0);
    assert_eq!(t.value(200.0), 1.0);
    assert_eq!(t.value(250.0), 1.0);
    assert_eq!(t.value(10_000.0), 1.0);
    assert!(t.on_frame(250.0));
    assert_eq!(t.value(10_000.0), 1.0);
}

#[test]
fn new_transition_is_at_rest() {
    let mut t = Transition::new(0.5);
    assert_eq!(t.value(0.0), 0.5);
    assert_eq!(t.target(), 0.5);
    assert!(!t.is_running(0.0));
    assert_eq!(t.end_time(), None);
    assert!(!t.on_frame(0.0));
}

// ---------------------------------------------------------------------------------------------
// UI-700 / CSS L1 §3 — reversing shortening
// ---------------------------------------------------------------------------------------------

#[test]
fn ui_700_reversal_shortens_the_duration_proportionally() {
    let s = linear(1000.0, 0.0);
    let mut t = Transition::new(0.0);
    t.set_target(1.0, Some(&s), 0.0);
    assert_close(t.value(250.0), 0.25, 1e-12);

    // Reversing to the reversing-adjusted start value (0): duration × factor = 1000 × 0.25.
    t.set_target(0.0, Some(&s), 250.0);
    assert_close(t.value(250.0), 0.25, 1e-12);
    assert_eq!(t.end_time(), Some(500.0));
    assert!(t.is_running(499.0));
    assert_close(t.value(375.0), 0.125, 1e-12);
    assert_eq!(t.value(500.0), 0.0);
    assert!(t.on_frame(500.0));
}

#[test]
fn ui_700_reversal_with_easing_restarts_the_curve() {
    let s = spec(400.0, Easing::Bezier(EASE), 0.0);
    let mut t = Transition::new(0.0);
    t.set_target(1.0, Some(&s), 0.0);
    let before = t.value(100.0);
    assert_close(before, 0.40851136830335044, 1e-12);

    t.set_target(0.0, Some(&s), 100.0);
    // Continuity: the reversal starts exactly at the interrupted value.
    assert_eq!(t.value(100.0), before);
    // CSS L1 §3: factor = |timingOutput(old) × oldFactor + (1 − oldFactor)| = timingOutput.
    let factor = before;
    let end = t.end_time().unwrap();
    assert_close(end, 100.0 + 400.0 * factor, 1e-12);
    assert_close(t.value(end), 0.0, 1e-12);
    // The easing restarts from 0 rather than resuming mid-curve (UI-700).
    assert_close(
        t.value(100.0 + 0.4 * (end - 100.0)),
        before * (1.0 - EASE.eval(0.4)),
        1e-12,
    );
    assert!(t.value(end - 1.0) < before);
}

#[test]
fn ui_700_repeated_reversals_preserve_the_value_velocity() {
    let s = linear(1000.0, 0.0);
    let mut t = Transition::new(0.0);
    t.set_target(1.0, Some(&s), 0.0);
    t.set_target(0.0, Some(&s), 250.0);
    assert_close(t.value(375.0), 0.125, 1e-12);

    // Reverse again: factor = 0.5 × 0.25 + (1 − 0.25) = 0.875 ⇒ 875 ms for the remaining 0.875.
    t.set_target(1.0, Some(&s), 375.0);
    assert_close(t.value(375.0), 0.125, 1e-12);
    assert_eq!(t.end_time(), Some(1250.0));
    assert_close(t.value(812.5), 0.5625, 1e-12);
    assert_eq!(t.value(1250.0), 1.0);
}

#[test]
fn ui_700_reversal_uses_the_after_change_duration_and_spec() {
    let slow = linear(1000.0, 0.0);
    let fast = linear(400.0, 50.0);
    let mut t = Transition::new(0.0);
    t.set_target(1.0, Some(&slow), 0.0);
    t.set_target(0.0, Some(&fast), 500.0);
    // Factor 0.5 from the old transition; the new delay (50) is applied, the new duration is 400 × 0.5.
    assert_eq!(t.end_time(), Some(500.0 + 50.0 + 200.0));
    assert_close(t.value(500.0 + 50.0 + 100.0), 0.25, 1e-12);
}

#[test]
fn ui_700_reversal_with_negative_delay_shrinks_the_delay() {
    let s = linear(1000.0, 0.0);
    let mut t = Transition::new(0.0);
    t.set_target(1.0, Some(&s), 0.0);
    // Interrupt at 500 → current 0.5, factor 0.5; matching delay −100 → start at 500 − 50 = 450.
    let rev = linear(1000.0, -100.0);
    t.set_target(0.0, Some(&rev), 500.0);
    assert_eq!(t.end_time(), Some(950.0));
    assert_close(t.value(500.0), 0.45, 1e-12);
    assert_close(t.value(475.0), 0.475, 1e-12);
}

// ---------------------------------------------------------------------------------------------
// TRG-020…022 / EMU-005 — trigger hide rule (after-change style wins)
// ---------------------------------------------------------------------------------------------

#[test]
fn trg_020_trigger_fades_out_over_200ms() {
    // TRG-020: opacity 1 → 0 over 200 ms with cubic-bezier(0.16, 1, 0.3, 1).
    let hide = spec(200.0, Easing::Bezier(ROOT_FADE), 0.0);
    let mut t = Transition::new(1.0);
    t.set_target(0.0, Some(&hide), 0.0);
    assert_eq!(t.value(0.0), 1.0);
    assert_close(t.value(100.0), 0.028, 1e-3);
    assert_eq!(t.end_time(), Some(200.0));
    assert_eq!(t.value(200.0), 0.0);
}

#[test]
fn trg_021_022_instant_when_morphing_or_when_flag_clears() {
    // TRG-021: while a morph runs the trigger is instantly transparent (no transition).
    let mut t = Transition::new(1.0);
    t.snap(0.0);
    assert_eq!(t.value(0.0), 0.0);
    assert!(!t.is_running(0.0));

    // TRG-022: when the flag turns off the hide rule no longer matches, so the after-change style (the
    // normal opacity) applies with no transition: instant snap-back (EMU-005).
    let hide = spec(200.0, Easing::Bezier(ROOT_FADE), 0.0);
    let mut t = Transition::new(1.0);
    t.set_target(0.0, Some(&hide), 0.0);
    assert_close(t.value(100.0), 0.028, 1e-3);
    t.set_target(1.0, None, 100.0);
    assert_eq!(t.value(100.0), 1.0);
    assert!(!t.is_running(100.0));
}

// ---------------------------------------------------------------------------------------------
// UI-621 — visibility step
// ---------------------------------------------------------------------------------------------

#[test]
fn ui_621_visibility_hide_is_delayed_show_is_immediate() {
    let hide = linear(0.0, 200.0); // `visibility 0s linear 200ms`
    let show = linear(0.0, 0.0); // `visibility 0s linear 0s`

    let mut v = VisibilityTransition::new(true);
    assert!(v.visible(0.0));
    v.set_visible(false, Some(&hide), 0.0);
    // Hiding stays visible until delay + duration elapses, then flips (interactive/tabbable until then).
    assert!(v.visible(0.0));
    assert!(v.visible(199.999));
    assert!(!v.visible(200.0));

    // Showing is immediate even while the paired 200 ms opacity transition runs.
    v.set_visible(true, Some(&show), 300.0);
    assert!(v.visible(300.0));
    assert!(v.visible(1000.0));
}

#[test]
fn ui_621_visibility_hide_at_is_not_rearmed() {
    let hide = linear(0.0, 200.0);
    let mut v = VisibilityTransition::new(true);
    v.set_visible(false, Some(&hide), 0.0);
    // A second style change to `hidden` while the transition runs does not restart it (CSS L1 §3: the
    // running transition's end value equals the after-change value).
    v.set_visible(false, Some(&hide), 100.0);
    assert!(!v.visible(200.0));
}

#[test]
fn ui_621_visibility_duration_then_hide() {
    let hide = linear(200.0, 50.0);
    let mut v = VisibilityTransition::new(true);
    v.set_visible(false, Some(&hide), 0.0);
    assert!(v.visible(249.0));
    assert!(!v.visible(250.0));
}

#[test]
fn ui_621_visibility_none_spec_and_cancel() {
    let hide = linear(0.0, 200.0);
    let mut v = VisibilityTransition::new(true);
    v.set_visible(false, Some(&hide), 0.0);
    // `transition: none` on dismiss: the element hides instantly.
    v.set_visible(false, None, 50.0);
    assert!(!v.visible(50.0));

    // Showing again before the hide lands cancels the pending hide.
    let mut v = VisibilityTransition::new(true);
    v.set_visible(false, Some(&hide), 0.0);
    assert!(v.visible(100.0));
    v.set_visible(true, None, 100.0);
    assert!(v.visible(1000.0));

    // Resting hidden.
    let v = VisibilityTransition::new(false);
    assert!(!v.visible(0.0));
}

// ---------------------------------------------------------------------------------------------
// TransitionSet
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Prop {
    Opacity,
    Blur,
}

#[test]
fn set_entry_creates_and_reuses() {
    let mut set: TransitionSet<Prop> = TransitionSet::new();
    assert_eq!(set.value(Prop::Opacity, 0.0), None);
    assert!(!set.any_running(0.0));

    {
        let entry = set.entry(Prop::Opacity, 1.0);
        assert_eq!(entry.value(0.0), 1.0);
        entry.set_target(0.0, Some(&linear(1000.0, 0.0)), 0.0);
    }
    assert_eq!(set.entries.len(), 1);
    assert!(set.any_running(500.0));
    assert_eq!(set.value(Prop::Opacity, 500.0), Some(0.5));
    assert_eq!(set.value(Prop::Blur, 500.0), None);

    // Re-entering keeps the existing transition (initial ignored).
    {
        let entry = set.entry(Prop::Opacity, 42.0);
        assert_eq!(entry.target(), 0.0);
    }
    assert_eq!(set.entries.len(), 1);

    assert!(set.entry(Prop::Opacity, 0.0).on_frame(1000.0));
    assert!(!set.any_running(1000.0));
    assert_eq!(set.value(Prop::Opacity, 1000.0), Some(0.0));
}

#[test]
fn set_tracks_independent_keys() {
    let s = linear(1000.0, 0.0);
    let mut set: TransitionSet<Prop> = TransitionSet::new();
    set.entry(Prop::Opacity, 1.0).set_target(0.0, Some(&s), 0.0);
    set.entry(Prop::Blur, 0.0).set_target(1.0, Some(&s), 0.0);
    assert_eq!(set.value(Prop::Opacity, 250.0), Some(0.75));
    assert_eq!(set.value(Prop::Blur, 250.0), Some(0.25));
    assert!(set.any_running(250.0));
    assert!(!set.any_running(1000.0));
}

// ---------------------------------------------------------------------------------------------
// SkinTransitions
// ---------------------------------------------------------------------------------------------

#[test]
fn skin_transitions_default_and_equality() {
    let a = SkinTransitions::default();
    let b = SkinTransitions::default();
    assert_eq!(a, b);
    assert_eq!((a.backdrop_target)(0.4), 1.0);
    assert_eq!(a.content, None);

    let with_content = SkinTransitions {
        content: Some(root_fade_360()),
        ..SkinTransitions::default()
    };
    assert_ne!(a, with_content);
    assert_eq!(with_content.clone(), with_content);
    // A `None` spec means "no transition declared" and compares differently from a declared one.
    assert_ne!(
        with_content,
        SkinTransitions {
            content: None,
            ..with_content.clone()
        }
    );
}
