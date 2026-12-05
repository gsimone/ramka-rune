//! AT-G01…. Owner: **T-GEST**. Setup → Input → Expected per SPEC-ui §12 (tolerances §12.1) and the
//! requirements of SPEC-gestures: double-tap (GES-621), trackpad-pinch overshoot/snap (GES-V8,
//! GES-631, GES-306 elastic clamp), wheel pull (GES-850…853), 2→1 finger lift (GES-510), the keyboard
//! pan numbers of AT-K10/K11 through the real key path (GES-509) and pull-vs-swipe arbitration
//! (GES-203, GES-803).

use ramka_acceptance::{Device, FRAME_MS, H};
use ramka_demo::{FixtureKind, MiniSpec};

/// §12.1 position tolerance (px).
const POS: f64 = 0.5;
/// §12.1 zoom tolerance for a settled pose (`zoomSettled`, H-04).
const SCALE: f64 = 0.005;
/// §12.1 opacity tolerance.
const OPACITY: f64 = 0.01;

fn assert_close(actual: f64, expected: f64, tol: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= tol,
        "{what}: got {actual}, expected {expected} ± {tol}"
    );
}

/// `getPose().zoom` is the committed target during a discrete animation; the visual pose is what the
/// wrapper shows. Tests assert one or the other explicitly.
fn committed_zoom(h: &H) -> f64 {
    h.zoom_view()
        .expect("a Zoom part is mounted")
        .committed
        .zoom
}

/// Visual `translate(y)` of the active item's pull transform (`None` = no transform applied yet).
fn pull_y(h: &H) -> Option<f64> {
    h.pull().map(|p| p.y)
}

/// Damped pull y for a raw drag distance `raw_y` (GES-807, `D = 100`, max travel 120).
fn damped_pull_y(raw_y: f64) -> f64 {
    120.0 * (1.0 - (-raw_y / 120.0).exp())
}

/// GES-304's home offset for an axis whose content fits the viewport at `zoom`: the range collapses to the
/// offset that centres the content, lerped from 0 at `min_zoom` to `δ = (viewportCentre − stageCentre)/zoomFit`
/// at the cover zoom. Returns `None` when the axis overflows at `zoom`.
fn letterbox_home(
    content: f64,
    zoom: f64,
    viewport_start: f64,
    viewport_end: f64,
    stage_centre: f64,
    min_zoom: f64,
) -> Option<f64> {
    let viewport_size = viewport_end - viewport_start;
    if content * zoom > viewport_size + 0.5 {
        return None;
    }
    let zoom_fit = viewport_size / content;
    if zoom_fit <= min_zoom + 1e-6 || zoom <= min_zoom + 1e-6 {
        return Some(0.0);
    }
    let t = ((zoom - min_zoom) / (zoom_fit - min_zoom)).clamp(0.0, 1.0);
    Some(t * (((viewport_start + viewport_end) / 2.0 - stage_centre) / zoom_fit))
}

/// Drive one frame at a time until `read` stops changing (5 quiet frames, bounded at 2 s), returning the
/// time of the last moving frame relative to the call — a one-frame-accurate motion duration.
fn motion_duration(h: &mut H, read: impl Fn(&H) -> f64) -> (f64, f64) {
    let mut last = read(h);
    let mut still = 0;
    let mut elapsed = 0.0;
    let mut last_change = 0.0;
    while elapsed < 2000.0 {
        h.frame();
        elapsed += FRAME_MS;
        let now = read(h);
        if (now - last).abs() < 1e-4 {
            still += 1;
            if still >= 5 {
                break;
            }
        } else {
            still = 0;
            last_change = elapsed;
        }
        last = now;
    }
    (last, last_change)
}

// ---------------------------------------------------------------------------------------------------
// GES-621 / GES-V8 — double-tap zooms to the step about the tapped point, the second pair restores 1×.
// ---------------------------------------------------------------------------------------------------

#[test]
fn at_g01_double_tap_toggles_zoom_about_the_tapped_point() {
    // Setup: F-HOME / Pixel 7 (H-02), item 2 (1600 × 900): at 2× the media is 824 px wide in a 412 px
    // viewport, so its pan range is ±103 and the focal shift is observable.
    let mut h = H::new(FixtureKind::Home, Device::Pixel7);
    h.open_at(2);
    assert_eq!(h.active_index(), 2);
    assert_close(h.scale(), 1.0, 1e-9, "rest zoom");

    let media = h.rect(&ramka::keys::media(2));
    let centre = [media[0] + media[2] / 2.0, media[1] + media[3] / 2.0];
    let tap = [media[0] + 0.25 * media[2], centre[1]];
    // `translateCoordinates` (GES-005): the focal is measured from the zoom host's centre.
    let focal_x = f64::from(tap[0] - centre[0]);
    assert_close(focal_x, -103.0, POS, "focal 25 % left of the media centre");

    // Input: one tap. Expected: no zoom — a double-tap is armed on the second down, never the first.
    h.tap_at(tap[0], tap[1]);
    assert_close(h.scale(), 1.0, 1e-9, "a single tap does not zoom");
    assert!(!h.zoomed(), "content.zoomed after one tap");

    // Input: the second tap's DOWN. Expected: still 1× (GES-621 commits on the second pointerUP).
    h.touch(1, rune::TouchPhase::Started, tap[0], tap[1]);
    h.frame();
    assert_close(h.scale(), 1.0, 1e-9, "the second pointerdown does not zoom");
    // Input: the second tap's UP. Expected: the target `min(2, maxZoom 6) = 2` is committed by the
    // handler of that pointerup. ramka.dev handles the touchend after the frame's rAF and its React render
    // makes the next frame long, so the commit shows two frames later (the binding's
    // `set_touch_double_tap_delay_frames(2)`, DEVIATIONS GES-V8-double-tap-pixel): wait for it the way an
    // auto-retrying `expect` would, bounded at 100 ms.
    h.touch(1, rune::TouchPhase::Ended, tap[0], tap[1]);
    h.frame();
    assert_close(
        h.scale(),
        1.0,
        1e-9,
        "not yet zoomed in the pointerup's frame",
    );
    assert!(
        h.wait_ms(100.0, |h| committed_zoom(h) == 2.0),
        "the double tap committed within 100 ms"
    );
    assert_close(
        committed_zoom(&h),
        2.0,
        1e-9,
        "commit at the second pointerup",
    );

    let pose = h.zoom_settled();
    assert_close(pose.zoom, 2.0, SCALE, "double-tap target");
    // The tapped point stays fixed on the overflowing x axis: screen x = zoom·offset = −focal_x
    // (projectFocalZoom, GES-503).
    let [_, screen_x, screen_y] = h.zoom_screen();
    assert_close(
        screen_x,
        -focal_x,
        POS,
        "screen x of the tapped content point",
    );
    // The y axis fits at 2× (463.5 px in 839), so GES-304 clamps it to the letterbox home offset instead
    // of the focal (the focal slips on a clamped axis, GES-503).
    let content = h.rect(ramka::keys::content());
    let home_y = letterbox_home(
        f64::from(media[3]),
        pose.zoom,
        f64::from(content[1]),
        f64::from(content[1] + content[3]),
        f64::from(centre[1]),
        1.0,
    )
    .expect("y fits at 2×");
    assert_close(
        pose.offset_y,
        home_y,
        0.05,
        "letterboxed y is the GES-304 home offset",
    );
    assert_close(
        screen_y,
        pose.zoom * home_y,
        POS,
        "screen y of the letterboxed media",
    );
    assert!(h.zoomed(), "content.zoomed at 2×");
    assert!(h.zoomed_attr(), "data-zoom at 2×");
    assert!(!h.zoom_out_disabled(), "Zoom out enabled at 2×");
    assert_eq!(h.active_index(), 2, "double-tap never navigates");

    // Input: a second double-tap. Expected: back to 1× centred (the toggle is single-level).
    h.tap_at(tap[0], tap[1]);
    h.tap_at(tap[0], tap[1]);
    let pose = h.zoom_settled();
    assert_close(pose.zoom, 1.0, SCALE, "second double-tap restores minZoom");
    assert_close(pose.offset_x, 0.0, POS, "offsetX back home");
    assert_close(pose.offset_y, 0.0, POS, "offsetY back home");
    assert!(!h.zoomed(), "content.zoomed cleared");

    // Input: two taps 60 px apart (< 300 ms). Expected: no zoom (GES-621's 50 px distance gate).
    let far = [tap[0] + 60.0, tap[1]];
    h.tap_at(tap[0], tap[1]);
    h.tap_at(far[0], far[1]);
    h.settle();
    assert_close(
        h.scale(),
        1.0,
        1e-9,
        "60 px between the taps does not arm a double-tap",
    );

    // Input: two taps > 300 ms apart. Expected: no zoom (GES-621's doubleClickDelay gate).
    h.tap_at(tap[0], tap[1]);
    h.run_ms(400.0);
    h.tap_at(tap[0], tap[1]);
    h.settle();
    assert_close(
        h.scale(),
        1.0,
        1e-9,
        "400 ms between the downs does not arm a double-tap",
    );
}

// ---------------------------------------------------------------------------------------------------
// GES-V8 / GES-631 / GES-306 — a trackpad pinch past maxZoom overshoots by 20 % of the excess and
// snaps back to maxZoom when the wheel-pinch session ends (120 ms).
// ---------------------------------------------------------------------------------------------------

/// A Chromium trackpad pinch (ctrl+wheel MagnifyEvents), one frame per step, returning the visual zoom
/// sampled after each step.
fn trackpad_pinch(h: &mut H, at: [f32; 2], scale: f64, steps: u32) -> Vec<f64> {
    let steps = steps.max(1);
    let step = scale.powf(1.0 / f64::from(steps)) - 1.0;
    let mut zooms = Vec::with_capacity(steps as usize);
    for i in 0..steps {
        let phase = if i == 0 {
            rune::GesturePhase::Began
        } else {
            rune::GesturePhase::Moved
        };
        h.rt.magnify_event(
            rune::MagnifyEvent::new(step as f32)
                .at(at[0], at[1])
                .phase(phase),
        );
        h.frame();
        zooms.push(h.scale());
    }
    h.rt.magnify_event(
        rune::MagnifyEvent::new(0.0)
            .at(at[0], at[1])
            .phase(rune::GesturePhase::Ended),
    );
    h.frame();
    zooms
}

#[test]
fn at_g02_trackpad_pinch_overshoots_max_zoom_and_snaps_back() {
    // Setup: F-HOME desktop, item 2 at 6× (the homepage maxZoom), reached with the zoom keys and settled.
    let mut h = H::new(FixtureKind::Home, Device::Desktop1280);
    h.open_at(2);
    for _ in 0..3 {
        h.key_str("+");
    }
    let pose = h.zoom_settled();
    assert_close(pose.zoom, 6.0, SCALE, "maxZoom reached by `+` ×3");
    assert!(h.zoom_in_disabled(), "Zoom in disabled at maxZoom");
    let at = h.centre_of(&ramka::keys::media(2));

    // Input: one trackpad pinch of 1.5× (30 magnify steps) on a settled 6× zoom.
    let zooms = trackpad_pinch(&mut h, at, 1.5, 30);
    let peak = zooms.iter().copied().fold(f64::MIN, f64::max);
    // GES-306/GES-631: `zoom = 6 + (u − 6)·0.2` where `u` is the unconstrained wheel-pinch zoom. The
    // event series multiplies `u` by `∏ min(1 + |deltaY|/100, 2)`, and deltaY = −100·ln(1 + δ):
    // u = 6·(1 + ln(1.5^(1/30)))^30 = 8.9765 ⇒ peak = 6 + 2.9765·0.2 = 6.5953.
    let delta = 1.5f64.powf(1.0 / 30.0) - 1.0;
    let unconstrained = 6.0 * (1.0 + delta.ln_1p()).powi(30);
    let expected_peak = 6.0 + (unconstrained - 6.0) * 0.2;
    assert!(
        peak > 6.0,
        "the pinch must overshoot maxZoom (GES-V8), peak {peak}"
    );
    assert_close(peak, expected_peak, 0.02, "20 % elastic overshoot");
    // The elastic clamp caps any amount of excess at 20 % of maxZoom (6 → 7.2).
    assert!(
        peak <= 7.2 + 1e-6,
        "overshoot must stay within the 20 % elastic bound, peak {peak}"
    );
    assert!(h.zoomed(), "content.zoomed during the overshoot");

    // Expected: the session ends 120 ms after the last wheel, then the zoom snaps back to maxZoom.
    assert!(
        h.wait_ms(400.0, |h| h.scale() < peak - 0.01),
        "the zoom must start returning within the 120 ms session end + snap"
    );
    let pose = h.zoom_settled();
    assert_close(pose.zoom, 6.0, SCALE, "snap-back lands exactly on maxZoom");
    assert_close(pose.offset_x, 0.0, POS, "offsetX at maxZoom");
    assert!(h.zoomed(), "still zoomed at 6×");
    assert!(h.zoomed_attr(), "data-zoom at 6×");
    assert!(h.zoom_in_disabled(), "Zoom in disabled again at maxZoom");
}

// ---------------------------------------------------------------------------------------------------
// GES-850/851/853 — vertical wheel notches drive the pull: three notches (≥ 100 px) dismiss.
// ---------------------------------------------------------------------------------------------------

#[test]
fn at_g03_wheel_pull_dismisses_after_three_notches() {
    // Setup: F-HOME desktop, item 0 at rest zoom.
    let mut h = H::new(FixtureKind::Home, Device::Desktop1280);
    h.open_at(0);
    assert_close(h.scale(), 1.0, 1e-9, "rest zoom");
    let at = h.centre_of(&ramka::keys::media(0));

    // Input: two vertical mouse-wheel notches of DOM deltaY = −40 (GES-853: pixel deltas pull).
    h.wheel(at, 0.0, -40.0, false);
    h.wheel(at, 0.0, -40.0, false);
    let (pulling, snapping, dismissing) = h.pull_phase();
    assert!(pulling, "content.pulling after vertical notches");
    assert!(!snapping && !dismissing, "still pulling, no release yet");
    // GES-807/850: pullY = 80 px raw → y = 120·(1 − e^(−80/120)) = 58.39, progress 0.8, scale 0.88.
    assert_close(
        pull_y(&h).expect("pull transform"),
        damped_pull_y(80.0),
        POS,
        "damped pull y",
    );
    assert_close(
        h.pull_progress().expect("progress"),
        0.8,
        OPACITY,
        "pull progress",
    );
    let pull = h.pull().expect("pull transform");
    assert_close(pull.scale, 0.88, OPACITY, "pull scale");
    assert_close(pull.x, 0.0, POS, "pull x");
    assert_eq!(h.active_index(), 0, "wheel pull never navigates");
    assert_close(
        h.slides_inline(),
        0.0,
        1e-9,
        "the vertical wheel never scrolls the carousel (GES-129/156)",
    );

    // Input: the third notch → 120 px accumulated, count 3 (GES-850 step 13).
    h.wheel(at, 0.0, -40.0, false);
    assert!(
        h.pull_phase().2,
        "the third notch (|pullY| ≥ 100, count ≥ 3) commits the dismissal"
    );

    // Expected: the content closes through the normal close motion and the page scroll unlocks.
    h.settle_close();
    assert!(!h.present(), "Content removed after the pull dismissal");
    assert!(!h.open(), "content.open false");
    assert!(
        !h.scroll_locked(),
        "page scroll released after the close completes"
    );
}

// ---------------------------------------------------------------------------------------------------
// GES-851/852 — a short wheel pull snaps back (no velocity, 270 ms); a horizontal wheel latches the
// whole stream horizontal for 90 ms, so a vertical notch inside it is swallowed.
// ---------------------------------------------------------------------------------------------------

#[test]
fn at_g04_wheel_pull_short_snaps_back_and_horizontal_latches() {
    // Setup: F-HOME desktop, item 0 at rest zoom.
    let mut h = H::new(FixtureKind::Home, Device::Desktop1280);
    h.open_at(0);
    let at = h.centre_of(&ramka::keys::media(0));

    // GES-850 step 4 / GES-860: zoom > 1 blocks the wheel pull entirely (the wheel pans instead).
    h.key_str("+");
    assert_close(h.zoom_settled().zoom, 2.0, SCALE, "zoom-in setup");
    h.wheel(at, 0.0, -120.0, false);
    assert!(
        !h.pull_phase().0 && !h.pull_phase().2,
        "a vertical wheel at 2× must not pull"
    );
    assert_eq!(h.active_index(), 0, "the zoomed wheel never navigates");
    h.key_str("0");
    assert_close(
        h.zoom_settled().zoom,
        1.0,
        SCALE,
        "reset to 1× before the pull",
    );

    // Input: one vertical notch (40 px raw < 100 px, count 1 < 3).
    h.wheel(at, 0.0, -40.0, false);
    assert!(h.pull_phase().0, "one vertical notch starts the pull");
    assert_close(
        pull_y(&h).expect("pull transform"),
        damped_pull_y(40.0),
        POS,
        "damped pull y",
    );
    assert_close(
        h.pull_progress().expect("progress"),
        0.4,
        OPACITY,
        "pull progress 40/100",
    );

    // GES-850 step 11: a cross-axis event (|dx| > 2|dy| and |dx| ≥ 4) is ignored — no accumulation,
    // no idle restart, the pull keeps its pose.
    h.wheel(at, 20.0, -5.0, false);
    assert!(
        h.pull_phase().0,
        "the cross-axis event does not end the pull"
    );
    assert_close(
        pull_y(&h).expect("pull transform"),
        damped_pull_y(40.0),
        POS,
        "the cross-axis event adds nothing",
    );

    // Expected: 90 ms of wheel idle ends the stream → snapBack(0) (GES-851), content stays open.
    h.run_ms(100.0);
    let (pulling, snapping, dismissing) = h.pull_phase();
    assert!(!pulling, "data-pulling removed at the wheel idle end");
    assert!(snapping, "data-pull-snapping during the 270 ms snap-back");
    assert!(!dismissing, "a short pull never dismisses");
    assert!(h.open(), "content.open stays true");

    // Expected: the 270 ms snap-back returns the item to rest and clears the phase.
    h.run_ms(300.0);
    assert_eq!(
        h.pull_phase(),
        (false, false, false),
        "snap-back finished within 270 ms + one frame"
    );
    assert!(h.open(), "still open after the snap-back");
    assert_eq!(h.active_index(), 0, "no navigation");
    let y = pull_y(&h).unwrap_or(0.0);
    assert_close(y, 0.0, POS, "pull transform returned to 0");

    // Input: a horizontal wheel, then a vertical notch within 50 ms.
    h.wheel(at, 10.0, 0.0, false);
    assert!(
        !h.pull_phase().0,
        "a horizontal wheel latches horizontal, no pull"
    );
    h.wheel(at, 0.0, -40.0, false);
    assert!(
        !h.pull_phase().0,
        "the latched stream swallows a vertical notch (GES-852)"
    );
    let y = pull_y(&h).unwrap_or(0.0);
    assert_close(y, 0.0, POS, "no pull transform while latched");

    // Expected: after the 90 ms idle the latch clears and a fresh vertical notch pulls again.
    h.settle();
    h.wheel(at, 0.0, -40.0, false);
    assert!(
        h.pull_phase().0,
        "a fresh vertical wheel starts a pull once the latch has expired"
    );
}

// ---------------------------------------------------------------------------------------------------
// GES-510 — lifting one finger of a two-finger pinch (2 → 1) springs an overshoot back to the bound
// live, and the remaining finger pans from the new pose (no jump, no pinch-spread flick).
// ---------------------------------------------------------------------------------------------------

#[test]
#[ignore = "BLOCKED: Rune's two-finger recogniser ends the pinch session when either finger lifts and \
            reports no drags for the remaining finger (SPIKES S2), so the Rune→core adapter can only \
            lift both synthetic pinch pointers at once (crates/ramka/src/input.rs:374 `pinch_end`). A \
            real 2→1 lift needs a per-finger drag/touch stream from Rune (or a raw-finger input tap)."]
fn at_g05_two_finger_to_one_lift_springs_the_overshoot_back() {
    // Setup: F-HOME / Pixel 7, item 2 at 6×.
    let mut h = H::new(FixtureKind::Home, Device::Pixel7);
    h.open_at(2);
    for _ in 0..3 {
        h.key_str("+");
    }
    assert_close(
        h.zoom_settled().zoom,
        6.0,
        SCALE,
        "maxZoom reached by `+` ×3",
    );

    let at = h.centre_of(&ramka::keys::media(2));
    let span0 = 100.0f32;
    // Two fingers land and spread to 1.4× (past maxZoom → elastic overshoot).
    let span1 = span0 * 1.4;
    h.touch(1, rune::TouchPhase::Started, at[0] - span0 / 2.0, at[1]);
    h.touch(2, rune::TouchPhase::Started, at[0] + span0 / 2.0, at[1]);
    h.frame();
    for i in 1..=16 {
        let span = span0 + (span1 - span0) * i as f32 / 16.0;
        h.touch(1, rune::TouchPhase::Moved, at[0] - span / 2.0, at[1]);
        h.touch(2, rune::TouchPhase::Moved, at[0] + span / 2.0, at[1]);
        h.frame_ms(8.0);
    }
    let peak = h.scale();
    assert!(peak > 6.0, "the pinch must overshoot maxZoom, peak {peak}");

    // Input: finger 2 lifts, finger 1 stays down. Expected (GES-510): startZoomSnap runs while
    // `dragging` is still true → the zoom springs from the overshoot back to 6 with the finger down.
    h.touch(2, rune::TouchPhase::Ended, at[0] + span1 / 2.0, at[1]);
    h.frame();
    assert!(
        h.zoomed_attr() && h.scale() <= peak + 1e-9,
        "the overshoot starts returning on the lift frame"
    );
    let (rest, duration) = motion_duration(&mut h, |h| h.scale());
    assert_close(rest, 6.0, SCALE, "the live spring lands on maxZoom");
    assert!(
        duration > 0.0 && duration < 1000.0,
        "the live zoom spring runs while the finger is down ({duration} ms)"
    );

    // Expected (GES-620 `rebasePanAfterPinch`): the first move of the remaining finger applies no
    // delta; later moves pan 1:1 in screen space.
    let before = h.zoom_pose();
    let x = at[0] - span1 / 2.0;
    h.touch(1, rune::TouchPhase::Moved, x + 5.0, at[1]);
    h.frame();
    let after = h.zoom_pose();
    assert_close(
        after.offset_x,
        before.offset_x,
        POS,
        "the first move after a pinch lift does not jump",
    );
    h.touch(1, rune::TouchPhase::Moved, x + 25.0, at[1]);
    h.frame();
    let after = h.zoom_pose();
    assert!(
        (after.offset_x - before.offset_x).abs() > 1.0,
        "the remaining finger pans"
    );
    assert_close(
        after.zoom,
        6.0,
        SCALE,
        "the remaining finger never changes the zoom",
    );

    h.touch(1, rune::TouchPhase::Ended, x + 25.0, at[1]);
    h.settle();
    assert_close(h.scale(), 6.0, SCALE, "still 6× after the lift");
}

// ---------------------------------------------------------------------------------------------------
// AT-K10 / AT-K11 through the real key path — GES-509 keyboard pan: 50 content px per arrow with the
// 617 ms friction coast (B.7 travel −48.129 px at 2×), and a pan into the edge rubber-banding to it.
// ---------------------------------------------------------------------------------------------------

#[test]
fn at_g06_keyboard_pan_coast_numbers_and_edge_clamp() {
    // Setup: AT-K10 — F-HOME desktop, item 2 (media 906.67 × 510) at 2× via `+`; both axes overflow
    // (±133.3 content px in x, ±75 in y).
    let mut h = H::new(FixtureKind::Home, Device::Desktop1280);
    h.open_at(2);
    h.key_str("+");
    let pose = h.zoom_settled();
    assert_close(pose.zoom, 2.0, SCALE, "AT-K10 setup zoom");
    assert_close(pose.offset_x, 0.0, POS, "AT-K10 setup offsetX");
    assert_close(pose.offset_y, 0.0, POS, "AT-K10 setup offsetY");

    // Input: ArrowRight. Expected: offsetX ∈ (−56, −44) content px (ideal −50, B.7 −48.129), screen x
    // ideal −100, offsetY = 0, motion duration ∈ (350, 750) ms (ideal 617 ± a frame).
    let start = pose.offset_x;
    h.clear_app_keys();
    h.key_str("ArrowRight");
    assert!(
        h.app_keys().is_empty(),
        "ArrowRight while zoomed is handled (pans)"
    );
    let (end, duration) = motion_duration(&mut h, |h| h.zoom_pose().offset_x);
    let delta = end - start;
    assert!(
        delta > -56.0 && delta < -44.0,
        "keyboard pan step: offsetX moved {delta}, expected ∈ (−56, −44)"
    );
    assert_close(
        delta,
        -48.129,
        POS,
        "B.7 friction-5 coast travel for d = 50",
    );
    assert_close(h.zoom_pose().offset_y, 0.0, POS, "ArrowRight never moves y");
    let [_, screen_x, _] = h.zoom_screen();
    assert!(
        (screen_x + 100.0).abs() <= 12.0,
        "screen x travel ideal −100 ± 12, got {screen_x}"
    );
    assert!(
        duration > 350.0 && duration < 750.0,
        "keyboard pan coast duration {duration} ms, expected ∈ (350, 750) (ideal 617)"
    );
    assert_eq!(
        h.active_index(),
        2,
        "arrows pan instead of navigating while zoomed"
    );

    // Input: ArrowDown. Expected: the same 50-content-px step on y.
    let start = h.zoom_pose().offset_y;
    h.key_str("ArrowDown");
    let (end, _) = motion_duration(&mut h, |h| h.zoom_pose().offset_y);
    let delta = end - start;
    assert!(
        delta > -56.0 && delta < -44.0,
        "ArrowDown pans y by {delta}, expected ∈ (−56, −44)"
    );

    // Input: `+` (2 → 4), settle, ArrowDown. Expected: still a constant content-px step ∈ (−56, −44)
    // (the offset is not rescaled by the zoom change; GES-512 clamps only).
    h.key_str("+");
    assert_close(h.zoom_settled().zoom, 4.0, SCALE, "second `+` reaches 4×");
    let start = h.zoom_pose().offset_y;
    h.key_str("ArrowDown");
    let (end, _) = motion_duration(&mut h, |h| h.zoom_pose().offset_y);
    let delta = end - start;
    assert!(
        delta > -56.0 && delta < -44.0,
        "at 4× ArrowDown still pans 50 content px, got {delta}"
    );
    assert_eq!(h.active_index(), 2, "still no navigation");

    // Setup: AT-K11 — a 400 px media at 2× in a 400 px viewport (pan range x = ±100), parked at the
    // −100 edge. The Mini fixture's item 0 (1600 × 1067) fits to 400 × 266.75 in a 400 × 400 window.
    let mut h = H::new(
        FixtureKind::Mini(MiniSpec {
            items: 3,
            loop_: false,
            stage: false,
            text_field: false,
            ..MiniSpec::default()
        }),
        Device::Custom {
            width: 400.0,
            height: 400.0,
            scale: 1.0,
            touch: false,
        },
    );
    assert!(h.open(), "the Mini fixture opens by default");
    assert_close(h.scale(), 1.0, 1e-9, "AT-K11 rest zoom");
    let media = h.rect(&ramka::keys::media(0));
    assert_close(
        f64::from(media[2]),
        400.0,
        POS,
        "AT-K11 media is 400 px wide",
    );
    h.key_str("+");
    assert_close(h.zoom_settled().zoom, 2.0, SCALE, "AT-K11 2×");
    // Park at the x bound: a mouse pan far past it rubber-bands, then springs back onto −100.
    h.drag_by(h.centre_of(&ramka::keys::media(0)), [-400.0, 0.0]);
    let parked = h.zoom_settled();
    assert_close(
        parked.offset_x,
        -100.0,
        0.01,
        "parked at the −100 px pan bound",
    );
    assert_close(
        parked.offset_y,
        0.0,
        POS,
        "a horizontal pan leaves y untouched",
    );

    // Input: ArrowRight into the edge. Expected: settles at −100 ± 1e-5, index unchanged.
    h.key_str("ArrowRight");
    let pose = h.zoom_settled();
    assert_close(
        pose.offset_x,
        -100.0,
        1e-5,
        "pan into the edge settles exactly on the bound",
    );
    assert_eq!(h.active_index(), 0, "AT-K11 never navigates");
}

// ---------------------------------------------------------------------------------------------------
// GES-203 / GES-803 — single-touch arbitration at rest zoom: a 6 px vertical lock belongs to the pull
// (the carousel never scrolls), a horizontal drag belongs to the carousel (the pull never starts).
// ---------------------------------------------------------------------------------------------------

#[test]
fn at_g07_pull_vs_swipe_arbitration_at_six_px() {
    // Setup: F-PHOTOS / Pixel 7, bleed, item 0: stride 432 px, the swipe target is one slide away.
    let mut h = H::new(FixtureKind::Photos, Device::Pixel7);
    h.open_at(0);
    assert_eq!(h.active_index(), 0);
    let from = h.centre_of(&ramka::keys::media(0));

    // Input: a finger moving vertically 3 px, then 5 px. Expected: under 6 px the axis is undecided.
    h.touch(1, rune::TouchPhase::Started, from[0], from[1]);
    h.frame();
    for dy in [3.0f32, 5.0] {
        h.touch(1, rune::TouchPhase::Moved, from[0], from[1] + dy);
        h.frame_ms(8.0);
        h.await_touch_ack();
        assert!(
            !h.pull_phase().0,
            "{dy} px of vertical travel is below the 6 px direction lock"
        );
        assert_close(
            h.slides_inline(),
            0.0,
            1e-9,
            "the carousel never scrolls yet",
        );
    }

    // Input: 7 px. Expected: the pull locks, re-anchors (0 px transform, no jump) and owns the touch.
    h.touch(1, rune::TouchPhase::Moved, from[0], from[1] + 7.0);
    h.frame_ms(8.0);
    h.await_touch_ack();
    assert!(h.pull_phase().0, "7 px of vertical travel locks the pull");
    assert_close(
        pull_y(&h).expect("pull transform"),
        0.0,
        POS,
        "the lock frame renders at 0 (activation travel discarded)",
    );
    assert_eq!(h.active_index(), 0, "the pull never navigates");

    // Input: gentle downward moves (2 px every 16 ms — a slow release, velocity 125 px/s < 400).
    let mut ever_scrolled = false;
    for i in 1..=14 {
        h.touch(
            1,
            rune::TouchPhase::Moved,
            from[0],
            from[1] + 7.0 + 2.0 * i as f32,
        );
        h.frame_ms(16.0);
        // The CDP sender awaits each touch event's ack: during a pull ramka.dev handles touch input every
        // other frame (`H::await_touch_ack`).
        h.await_touch_ack();
        ever_scrolled |= h.slides_inline().abs() > 1e-9;
        assert!(h.pull_phase().0, "the pull owns the touch until release");
    }
    // GES-807: 28 px raw after the re-anchor → y = 120·(1 − e^(−28/120)), progress 0.28.
    assert_close(
        pull_y(&h).expect("pull transform"),
        damped_pull_y(28.0),
        POS,
        "damped pull y at 28 px",
    );
    assert_close(
        h.pull_progress().expect("progress"),
        0.28,
        OPACITY,
        "pull progress",
    );
    assert!(
        !ever_scrolled,
        "the carousel never claimed the vertical drag (GES-203)"
    );
    h.touch(1, rune::TouchPhase::Ended, from[0], from[1] + 35.0);
    h.frame();
    h.await_touch_ack();
    assert!(
        h.pull_phase().1,
        "a 35 px slow release snaps back, it never dismisses"
    );
    h.settle();
    assert!(h.open(), "the short vertical pull does not dismiss");
    assert_eq!(
        h.active_index(),
        0,
        "the vertical pull never changes the slide"
    );

    // Input: a horizontal drag with vertical noise: (−330, +40). Expected: horizontal wins the 6 px
    // lock, the pull never starts, and the carousel claims the touch at its UA slop (GES-151: the 15 px
    // Chromium slop is subtracted, no jump) so the slide follows the finger 1:1 (GES-203, AT-E28).
    // The exact release target is the scroll profile's (GES-153/154, AT-E24); here any index change
    // proves the carousel owned the gesture.
    let mut ever_pulled = false;
    let mut inline = 0.0;
    h.touch(1, rune::TouchPhase::Started, from[0], from[1]);
    h.frame();
    for i in 1..=14 {
        let u = i as f32 / 14.0;
        h.touch(
            1,
            rune::TouchPhase::Moved,
            from[0] - 330.0 * u,
            from[1] + 40.0 * u,
        );
        h.frame_ms(8.0);
        ever_pulled |= h.pull_phase().0 || h.pull_phase().2;
        inline = h.slides_inline();
    }
    h.touch(1, rune::TouchPhase::Ended, from[0] - 330.0, from[1] + 40.0);
    h.frame();
    assert!(!ever_pulled, "a horizontal drag never starts the pull");
    assert_close(
        inline,
        315.0,
        2.0,
        "the track follows the finger 1:1 past the 15 px slop",
    );
    assert!(!h.pull_phase().0, "no pull at release");
    h.settle();
    assert_ne!(
        h.active_index(),
        0,
        "the horizontal swipe navigates (the carousel owned it)"
    );
    assert!(!h.pull_phase().2, "never pull-dismissed");
}
