//! AT-E24…E28. Owner: **T-TOUCH**. Setup → Input → Expected per SPEC-ui §12 (tolerances §12.1).
//!
//! Ported from `e2e/mobile/touch/swipe.spec.ts` and `e2e/mobile/touch/pull-to-dismiss.spec.ts`: the
//! Pixel 7 profile (412 × 839, DPR 2.625, touch), F-PHOTOS opened at item 0.
//!
//! AT-E24/E25 assert the index once the carousel is at rest. Replaying ramka's `touchDrag` verbatim on
//! ramka.dev (Pixel 7, `tools/live/e2e-touchdrag.mjs`, recordings/E2E-touchdrag{,-back}.json, 5 + 3 runs)
//! Chrome settles on index 1 (`scrollLeft` 432) after the −330 px swipe and back on 0 after the +330 px one,
//! every run: the moves reach the page one per frame, so the release flings at ~1400 px/s and the first
//! snap beyond `p + v·55 ms` is the next slide (H-06 [`ramka_acceptance::TOUCH_MOVE_MS`]).

use ramka::core::NavDirection;
use ramka_acceptance::{Device, H, TOUCH_MOVE_MS};
use ramka_demo::FixtureKind;

/// H-06's `touchDrag` move for move, sampling the published state after every move and *before* the
/// release (the release clears `--lightbox-pull-progress` and starts the snap-back, so the peak pull is
/// only visible here). Same shape as [`H::touch_drag`]: down at `from`, 14 moves to `from + d·k/14`,
/// each on its own frame, then up at `from + d`.
///
/// `step_ms` is H-06's [`TOUCH_MOVE_MS`].
/// Returns one `(y, progress, scale)` triple per move; `sample` observes the phase flags too.
fn touch_drag_sampled(
    h: &mut H,
    from: [f32; 2],
    d: [f32; 2],
    step_ms: f64,
    mut sample: impl FnMut(&H),
) -> Vec<[f64; 3]> {
    let mut out = Vec::new();
    h.touch(1, rune::TouchPhase::Started, from[0], from[1]);
    h.frame();
    for k in 1..=14 {
        let u = k as f32 / 14.0;
        h.touch(
            1,
            rune::TouchPhase::Moved,
            from[0] + d[0] * u,
            from[1] + d[1] * u,
        );
        h.frame_ms(step_ms);
        h.await_touch_ack();
        sample(h);
        let pull = h.pull().map_or([f64::NAN; 3], |t| {
            [t.y, h.pull_progress().unwrap_or(f64::NAN), t.scale]
        });
        out.push(pull);
    }
    h.touch(1, rune::TouchPhase::Ended, from[0] + d[0], from[1] + d[1]);
    h.frame();
    h.await_touch_ack();
    out
}

/// GES-807's damped vertical travel: `maxY·(1 − e^(−aY/maxY))`, `maxY = 1.2·D = 120`.
fn damped_y(travel: f64) -> f64 {
    let max_y = 120.0;
    max_y * (1.0 - (-(travel / max_y)).exp())
}

#[test]
fn at_e24_swipe_advances() {
    let mut h = H::new(FixtureKind::Photos, Device::Pixel7);
    h.open_at(0);
    assert_eq!(h.active_index(), 0);
    assert_eq!(h.counter_text().as_deref(), Some("1 of 48"));

    let centre = h.centre_of(&h.keys().zoom(0));
    // centreOf(activeZoom) ≈ (206, 419.5): the active item's zoom wrapper is a full-bleed slide.
    assert!(
        (centre[0] - 206.0).abs() <= 0.5,
        "active zoom centre x = {} (expected 206)",
        centre[0]
    );
    // `Math.round(centre.x * 1.6)` = 330 px, past the 50 % midpoint of the 432 px stride.
    let d = -(centre[0] * 1.6).round();
    assert_eq!(d, -330.0);

    h.touch_drag(centre, [d, 0.0]);
    assert!(h.settle(), "the fling came to rest");

    assert_eq!(h.active_index(), 1);
    assert_eq!(h.counter_text().as_deref(), Some("2 of 48"));
    assert!(
        (h.slides_inline() - 432.0).abs() <= 0.5,
        "at rest on the second snap (one 432 px stride), got {}",
        h.slides_inline()
    );
}

#[test]
fn at_e25_swipe_back() {
    let mut h = H::new(FixtureKind::Photos, Device::Pixel7);
    h.open_at(0);
    let centre = h.centre_of(&h.keys().zoom(0));
    let d = (centre[0] * 1.6).round();
    assert_eq!(d, 330.0);

    // AT-E24's gesture, then the same swipe back, each settled.
    h.touch_drag(centre, [-d, 0.0]);
    assert!(h.settle());
    assert_eq!(h.active_index(), 1);

    let centre = h.centre_of(&h.keys().zoom(1));
    h.touch_drag(centre, [d, 0.0]);
    assert!(h.settle());
    assert_eq!(h.active_index(), 0);
    assert_eq!(h.slides_inline(), 0.0, "back at rest on the first snap");
    assert_eq!(h.direction(), NavDirection::Backward);
}

#[test]
fn at_e26_long_pull_dismisses() {
    let mut h = H::new(FixtureKind::Photos, Device::Pixel7);
    h.open_at(0);
    let centre = h.centre_of(&h.keys().zoom(0));

    h.touch_drag(centre, [0.0, 320.0]);

    // Intermediate, read before the close unmounts the item: GES-808 keeps the pulled transform.
    // The AT's 111.66 px is GES-807's formula at the full 320 px; ramka re-anchors at the 6 px
    // direction lock (`use-pull-to-dismiss.ts:504-522`), and H-06's first move is already
    // 320/14 = 22.86 px, so that move *is* the lock frame (`translate(0, 0)`) and is discarded — the
    // pull's own travel is the 13 remaining steps, 297.14 px → 109.91 px. The live recordings confirm the
    // re-anchor (GES-V6-pull-110-narrow: progress 0.0293 = 311.73 − 308.80, the 6 px lock pointermove;
    // AT-E27's live peak 0.5143). 1.75 px from the AT note, which the 0.5 px tolerance separates.
    let travel = 320.0 * 13.0 / 14.0;
    let pull = h
        .pull()
        .expect("the active item publishes a pull transform");
    assert!(
        (pull.y - damped_y(travel)).abs() <= 0.5,
        "pull y = {} (expected {})",
        pull.y,
        damped_y(travel)
    );
    let progress = h.pull_progress().expect("pull progress is published");
    assert!((progress - 1.0).abs() <= 0.01, "progress = {progress}");
    assert!((pull.scale - 0.85).abs() <= 0.01, "scale = {}", pull.scale);

    // |deltaY| = 297 px ≥ 100 px → dismiss handoff (GES-805/808), not a snap-back.
    let (_, snapping, dismissing) = h.pull_phase();
    assert!(dismissing, "a 320 px pull must dismiss");
    assert!(!snapping);
    // The close commits after Chrome's View Transition capture frame.
    h.frame();
    h.frame();
    assert!(!h.open());

    h.settle_close();
    assert!(!h.present(), "Content must be removed after the dismiss");
    assert!(!h.scroll_locked());
}

#[test]
fn at_e27_short_pull_snaps_back() {
    let mut h = H::new(FixtureKind::Photos, Device::Pixel7);
    h.open_at(0);
    let centre = h.centre_of(&h.keys().zoom(0));

    // Input cadence: H-06's moves come one per frame ([`TOUCH_MOVE_MS`], 257 px/s at release), as Chrome
    // delivers ramka's `touchDrag`. Verified live: the same 60 px drag replayed verbatim on ramka.dev
    // (`tools/live/e2e-touchdrag.mjs --dy 60`, recordings/E2E-touchdrag-dy60.json, 3 runs) snaps back and
    // stays open every run (its moves even arrive 31–62 ms apart while the pull restyles the page). An
    // 8 ms cadence (536 px/s over GES-805's last 5 samples) would dismiss instead.
    let samples = touch_drag_sampled(&mut h, centre, [0.0, 60.0], TOUCH_MOVE_MS, |_| {});

    // Intermediate at the last move (GES-807; GES-803 discards the 8.57 px lock move, which is the
    // second of H-06's 4.29 px steps here). The AT's y/progress/scale (47.22 px / 0.6 / 0.91) are the
    // same formulas at the raw 60 px, which ramka does not use: `use-pull-to-dismiss.ts:504-522`
    // re-anchors `startY` at the pointermove that resolves the 6 px direction lock, and ramka.dev's peak
    // `--lightbox-pull-progress` for this gesture is 0.5143 in all 3 live runs (= 51.43/100, the travel
    // after the lock move; the AT's 0.6 would be 60/100).
    let travel = 60.0 * 12.0 / 14.0;
    let [y, progress, scale] = samples.last().copied().expect("14 moves were sampled");
    assert!(
        (y - damped_y(travel)).abs() <= 0.5,
        "pull y = {y} (expected {})",
        damped_y(travel)
    );
    let expected_progress = travel / 100.0;
    assert!(
        (progress - expected_progress).abs() <= 0.01,
        "progress = {progress} (expected {expected_progress})"
    );
    assert!(
        (scale - (1.0 - expected_progress * 0.15)).abs() <= 0.01,
        "scale = {scale}"
    );

    // Short of the 100 px threshold and slow: `content.open` stays and it never dismisses.
    assert!(h.open(), "a short pull must not close the viewer");
    assert!(!h.pull_phase().2, "pull_dismissing must never be set");
    assert!(h.pull_phase().1, "the release starts the snap-back");

    // GES-809: the 270 ms spring, sampled on the frame clock.
    let released = h.t_ms;
    assert!(
        h.wait_ms(5000.0, |h| !h.pull_phase().1),
        "pull_snapping did not clear within 5000 ms"
    );
    let took = h.t_ms - released;
    assert!(
        (took - 270.0).abs() <= 20.0,
        "snap-back took {took} ms (ideal 270)"
    );
    assert!(h.open());
    assert!(h.pull_progress().is_none(), "the snap-back clears the vars");
}

#[test]
fn at_e28_swipe_with_vertical_noise_is_not_a_pull() {
    let mut h = H::new(FixtureKind::Photos, Device::Pixel7);
    h.open_at(0);
    let centre = h.centre_of(&h.keys().zoom(0));

    let mut pulled = false;
    let mut dismissing = false;
    let samples = touch_drag_sampled(&mut h, centre, [-330.0, 40.0], TOUCH_MOVE_MS, |h| {
        let (pulling, _, pull_dismissing) = h.pull_phase();
        pulled |= pulling;
        dismissing |= pull_dismissing;
    });
    assert_eq!(samples.len(), 14);

    // GES-803's 6 px direction lock: the first move is 23.57 px horizontal against 2.86 px vertical,
    // so the touch belongs to the carousel and pull cleans up without ever pulling.
    assert!(!pulled, "a horizontal swipe must not start a pull");
    assert!(!dismissing, "pull_dismissing must never be set");
    assert!(h.open());
    assert_ne!(
        h.active_index(),
        0,
        "the swipe was not a pull, so it navigated"
    );

    assert!(h.settle(), "the lightbox came to rest");
    assert!(h.open());
    assert!(!h.pull_phase().2);
}
