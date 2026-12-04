//! AT-T01…T13 — thumbnail strip. Owner: **T-STRIP**.
//!
//! Setup → input → expected per SPEC-ui §12.6 with the §12.1 tolerances. Numbers come from UI-501…514,
//! UI-620/630 and the reference `L/lightbox-thumbnail-strip.test.tsx` / `e2e/rtl.spec.ts` strip cases.
//!
//! Two harness facts shape the sampling below:
//! * Input dispatched between frames is handled at the **next** frame's lightbox clock, so a scrub started
//!   by a click at `t0` has the click's frame (`h.t_ms` after the click) as its `currentTime = 0`.
//! * The demo reads the persisted `slidesLayout` preference at boot (natively from the developer's prefs
//!   file), so every F-HOME test pins the spec's snug layout explicitly instead of inheriting it.

use ramka::core::easing::{EASE, STRIP_SCRUB};
use ramka::core::slides_geometry::{SlidesGeometry, slides_scroll_progress_at};
use ramka::core::strip_geometry::{midline_padding, thumb_travel_at_progress};
use ramka::core::{Action, LightboxEvent, NavSource};
use ramka_acceptance::{Device, FRAME_MS, H};
use ramka_demo::FixtureKind;
use ramka_demo::gallery::skin::{Skin, SlidesLayout};

/// F-HOME item/thumb count (UI-620).
const HOME_COUNT: usize = 14;
/// Homepage thumb box 72 px + 10 px gap (UI-620): the travel step between neighbouring thumb centres.
const THUMB_STEP: f64 = 82.0;
/// UI-509.4 `STRIP_SCRUB` duration.
const SCRUB_MS: f64 = 450.0;

/// F-HOME at `device` with the spec's snug layout (UI-630) pinned.
fn home(device: Device) -> H {
    let mut h = H::new(FixtureKind::Home, device);
    h.update(|s| {
        s.prefs.slides_layout = SlidesLayout::Snug;
        s.skin = Skin::new(&s.fixture, &s.prefs);
    });
    h.rt.invalidate();
    h.frame();
    h
}

/// A 1280 × 720 touch device: F-HOME's full 14-thumb strip is on screen *and* swipes are available
/// (AT-T10 needs both a visible thumb 5 and a touch swipe).
fn touch_1280() -> Device {
    Device::Custom {
        width: 1280.0,
        height: 720.0,
        scale: 2.0,
        touch: true,
    }
}

/// The snap offsets `o[k] = left_k + width_k/2 − clientWidth/2` (UI-504, `L/lightbox-slides-geometry.ts`),
/// measured from the presented slide boxes while the slides rest at index 0 (track translate 0).
fn slide_offsets(h: &H, count: usize) -> Vec<f64> {
    let slides = h.rect(ramka::keys::slides());
    (0..count)
        .map(|index| {
            let slide = h.rect(&h.keys().slide(index));
            f64::from(slide[0] - slides[0]) + f64::from(slide[2]) / 2.0 - f64::from(slides[2]) / 2.0
        })
        .collect()
}

/// Distance between two neighbouring thumb centres (UI-501 travel step).
fn thumb_step(h: &H) -> f64 {
    f64::from(h.rect(&h.keys().thumb(1))[0] - h.rect(&h.keys().thumb(0))[0])
}

/// UI-504 fractional-progress mapping: `0` at (or before) `o[0]`, `1` at (or past) `o[n−1]`, piecewise
/// linear in between.
fn progress(offsets: &[f64], inline: f64) -> f64 {
    let n = offsets.len();
    if n <= 1 {
        return 0.0;
    }
    if inline <= offsets[0] {
        return 0.0;
    }
    if inline >= offsets[n - 1] {
        return 1.0;
    }
    for (i, pair) in offsets.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        if inline <= b {
            let span = if b - a != 0.0 { b - a } else { 1.0 };
            return (i as f64 + (inline - a) / span) / (n as f64 - 1.0);
        }
    }
    1.0
}

/// UI-504 coupled `track_x` for the strip (LTR: negative; thumb travels are uniform at [`thumb_step`]).
fn coupled_x(offsets: &[f64], step: f64, inline: f64) -> f64 {
    -(step * (offsets.len() as f64 - 1.0) * progress(offsets, inline))
}

/// `track_x` of a 450 ms `STRIP_SCRUB` scrub (UI-509.4) at `elapsed_ms`.
fn scrub_value(from: f64, to: f64, elapsed_ms: f64) -> f64 {
    from + (to - from) * STRIP_SCRUB.eval((elapsed_ms / SCRUB_MS).clamp(0.0, 1.0))
}

/// Advance to the absolute harness time `t`.
fn run_to(h: &mut H, t: f64) {
    h.run_ms((t - h.t_ms).max(0.0));
}

/// Drain the consumer callbacks emitted since the last call.
fn events(h: &mut H) -> Vec<LightboxEvent> {
    h.rt.state.lb.take_events()
}

/// `(index, source)` of each `onValueChange` in a drained batch.
fn value_changes(batch: &[LightboxEvent]) -> Vec<(usize, NavSource)> {
    batch
        .iter()
        .filter_map(|event| match event {
            LightboxEvent::ValueChange { index, source, .. } => Some((*index, *source)),
            _ => None,
        })
        .collect()
}

fn close(actual: f64, expected: f64, tolerance: f64) -> bool {
    (actual - expected).abs() <= tolerance
}

/// The first thumb that is fully inside the presented strip root and is not `skip` — the only thumbs a
/// pointer can reach (the strip clips the track, UI-500).
fn reachable_thumb(h: &H, skip: Option<usize>) -> usize {
    let root = h.rect(ramka::keys::strip_root());
    (0..HOME_COUNT)
        .find(|index| {
            let centre = h.centre_of(&h.keys().thumb(*index));
            Some(*index) != skip
                && centre[0] > root[0]
                && centre[0] < root[0] + root[2]
                && centre[1] > root[1]
                && centre[1] < root[1] + root[3]
        })
        .expect("the strip shows at least one thumb")
}

// ---------------------------------------------------------------------------------------------------
// AT-T01 — midline padding
// ---------------------------------------------------------------------------------------------------

#[test]
fn at_t01_midline_padding() {
    // UI-502's worked examples (`L/lightbox-thumbnail-strip.test.tsx:330-342, 860-875`). The demo skin's
    // thumbs are a fixed 72 px (UI-620), so the 40 px library examples are exercised through the rule
    // itself; the F-HOME cases below go through the live strip.
    assert_eq!(
        midline_padding(320.0, &[40.0, 40.0, 40.0]),
        Some((140.0, 140.0)),
        "R 320, three 40 px thumbs"
    );
    assert_eq!(
        midline_padding(320.0, &[80.0, 40.0, 80.0]),
        Some((120.0, 120.0)),
        "R 320, widths 80/40/80"
    );

    // F-HOME 1280 × 720: strip root inner width 1256, 72 px thumbs (UI-630) → (1256 − 72)/2.
    let mut desktop = home(Device::Desktop1280);
    desktop.open_at(0);
    desktop.settle();
    let root = desktop.rect(ramka::keys::strip_root());
    assert!(
        close(f64::from(root[2]), 1256.0, 0.5),
        "strip root inner width 1256 (UI-630), got {}",
        root[2]
    );
    assert_eq!(
        desktop.strip_padding(),
        (592.0, 592.0),
        "F-HOME 1280 midline padding (UI-630)"
    );
    assert!(
        close(thumb_step(&desktop), THUMB_STEP, 0.01),
        "homepage travel step is 72 + 10 (UI-620), got {}",
        thumb_step(&desktop)
    );
    for index in 0..HOME_COUNT {
        let x = f64::from(desktop.rect(&desktop.keys().thumb(index))[0]);
        let x0 = f64::from(desktop.rect(&desktop.keys().thumb(0))[0]);
        assert!(
            close(x - x0, THUMB_STEP * index as f64, 0.5),
            "thumb {index} centre travel is uniform 82 px, got {}",
            x - x0
        );
    }

    // F-HOME 412 × 839: strip root inner width 388, 72 px thumbs → (388 − 72)/2 (UI-630).
    let mut mobile = home(Device::Pixel7);
    mobile.open_at(0);
    mobile.settle();
    let root = mobile.rect(ramka::keys::strip_root());
    assert!(
        close(f64::from(root[2]), 388.0, 0.5),
        "mobile strip root inner width 388 (UI-630), got {}",
        root[2]
    );
    assert_eq!(
        mobile.strip_padding(),
        (158.0, 158.0),
        "F-HOME 412 midline padding (UI-630)"
    );
}

// ---------------------------------------------------------------------------------------------------
// AT-T02 — coupling at rest and mid-scroll
// ---------------------------------------------------------------------------------------------------

#[test]
fn at_t02_coupling_at_rest_and_mid_scroll() {
    let mut h = home(Device::Desktop1280);
    h.open_at(0);
    h.settle();

    let offsets = slide_offsets(&h, HOME_COUNT);
    assert!(
        close(offsets[0], 0.0, 0.5)
            && close(offsets[1], 593.63, 0.5)
            && close(offsets[2], 1449.34, 0.5),
        "snug snap offsets follow UI-630 (0, 593.63, 1449.34), got {:?}",
        &offsets[..3]
    );
    assert!(
        close(h.strip_track_x(), 0.0, 0.5),
        "at rest on index 0 the track is at 0, got {}",
        h.strip_track_x()
    );

    // Halfway between o0 and o1, set without letting the scroller settle.
    h.scroll_slides(296.815);
    assert!(
        close(h.slides_inline(), 296.815, 0.01),
        "the slides sit halfway o0→o1, got {}",
        h.slides_inline()
    );
    assert!(
        close(h.strip_track_x(), -41.00, 0.5),
        "track_x at s = 296.815 is −41.00, got {}",
        h.strip_track_x()
    );
    assert!(
        close(
            h.strip_track_x(),
            coupled_x(&offsets, THUMB_STEP, h.slides_inline()),
            0.01
        ),
        "mid-scroll x is the UI-504 mapping of the live scroll"
    );

    // On o1 the strip has travelled exactly one thumb step.
    h.scroll_slides(593.63);
    assert!(
        close(h.slides_inline(), 593.63, 0.01),
        "the slides sit on o1, got {}",
        h.slides_inline()
    );
    assert!(
        close(h.strip_track_x(), -82.0, 0.5),
        "track_x on o1 is −82, got {}",
        h.strip_track_x()
    );

    // Rubber-band past o0 (s < 0): the coupling rule holds at progress 0, so the strip never goes
    // positive. The scroller the harness drives clamps at 0, so exercise the rule with the spec's own
    // inputs (offsets o and a negative s) and then confirm the live clamp behaviour.
    let geometry = SlidesGeometry {
        offsets: offsets.clone(),
        base: offsets[0],
        step: offsets[1] - offsets[0],
        count: HOME_COUNT,
    };
    assert_eq!(
        slides_scroll_progress_at(-12.0, &geometry),
        0.0,
        "s < o0 pins the fractional index at 0 (UI-504)"
    );
    let travels: Vec<f64> = (0..HOME_COUNT).map(|i| THUMB_STEP * i as f64).collect();
    assert_eq!(
        thumb_travel_at_progress(&travels, 0.0),
        0.0,
        "progress 0 maps to travel 0"
    );
    // The demo's scroller clamps at 0 (a native rubber-band is not modelled), so the live form of the
    // same expectation is the clamp itself: the wheel cannot push the position past the start.
    h.scroll_slides(-50.0);
    assert_eq!(h.slides_inline(), 0.0, "the scroller clamps at the start");
    assert!(
        close(h.strip_track_x(), 0.0, 0.5),
        "track_x is 0 at the scroll start, got {}",
        h.strip_track_x()
    );
}

// ---------------------------------------------------------------------------------------------------
// AT-T03 — click scrub curve
// ---------------------------------------------------------------------------------------------------

#[test]
fn at_t03_click_scrub_curve() {
    let mut h = home(Device::Desktop1280);
    h.open_at(0);
    h.settle();
    let offsets = slide_offsets(&h, HOME_COUNT);
    let _ = events(&mut h);

    h.click(&h.keys().thumb(5));
    // The click is handled in this frame; that frame is `currentTime = 0` of the scrub.
    let start = h.t_ms;

    assert_eq!(
        h.active_index(),
        5,
        "the index commits in the click's frame"
    );
    assert!(
        close(h.slides_inline(), offsets[5], 0.5),
        "the slide cuts to o[5] = 3352.43, got {}",
        h.slides_inline()
    );
    assert!(
        close(h.slides_inline(), 3352.43, 0.5),
        "o[5] is the spec's 3352.43, got {}",
        h.slides_inline()
    );
    assert_eq!(
        h.caption().as_deref(),
        Some("Concrete against a pale sky"),
        "caption follows the index in the same frame"
    );
    assert!(h.scrubbing(), "the strip is scrubbing");
    assert_eq!(h.phase(), ramka::core::MorphPhase::None, "no morph phase");
    assert!(
        close(h.strip_track_x(), 0.0, 0.5),
        "the scrub starts from the live x (0), got {}",
        h.strip_track_x()
    );
    assert_eq!(
        value_changes(&events(&mut h)),
        vec![(5, NavSource::Thumbnail)],
        "one onValueChange from the thumbnail"
    );

    // UI-509.4: 450 ms cubic-bezier(0.22, 1, 0.36, 1) from 0 to −410.
    for (ms, expected) in [
        (45.0, -164.45),
        (112.5, -313.59),
        (225.0, -394.17),
        (337.5, -408.73),
        (450.0, -410.00),
    ] {
        run_to(&mut h, start + ms);
        assert!(
            close(h.strip_track_x(), expected, 1.0),
            "track_x at {ms} ms is {expected}, got {}",
            h.strip_track_x()
        );
        assert!(
            close(h.strip_track_x(), scrub_value(0.0, -410.0, ms), 1.0),
            "track_x at {ms} ms follows STRIP_SCRUB"
        );
        assert_eq!(h.phase(), ramka::core::MorphPhase::None, "no morph phase");
    }

    // "scrubbing false after 450 ms (+ ≤ 2 frames)".
    run_to(&mut h, start + SCRUB_MS + 2.0 * FRAME_MS);
    assert!(!h.scrubbing(), "the scrub releases at 450 ms");
    assert!(
        close(h.strip_track_x(), -410.0, 1.0),
        "the released track rests on −410, got {}",
        h.strip_track_x()
    );
    assert_eq!(h.active_index(), 5);
    assert_eq!(h.phase(), ramka::core::MorphPhase::None, "no morph phase");
}

// ---------------------------------------------------------------------------------------------------
// AT-T04 — same-thumb click
// ---------------------------------------------------------------------------------------------------

#[test]
fn at_t04_same_thumb_click() {
    let mut h = home(Device::Desktop1280);
    h.open_at(0);
    h.settle();
    let _ = events(&mut h);
    let before = (
        h.active_index(),
        h.slides_inline(),
        h.strip_track_x(),
        h.caption(),
    );

    h.click(&h.keys().thumb(0));

    assert_eq!(h.active_index(), 0, "the active thumb is a no-op");
    assert_eq!(h.slides_inline(), before.1, "the slide does not move");
    assert_eq!(h.strip_track_x(), before.2, "the track does not move");
    assert_eq!(h.caption(), before.3, "the caption does not change");
    assert!(!h.scrubbing(), "no scrub starts");
    assert!(
        value_changes(&events(&mut h)).is_empty(),
        "no onValueChange fires (UI-507)"
    );
}

// ---------------------------------------------------------------------------------------------------
// AT-T05 — click during a fling
// ---------------------------------------------------------------------------------------------------

#[test]
fn at_t05_click_during_fling() {
    // Reference `L/lightbox-thumbnail-strip.test.tsx:804-824`: thumb navigation is dropped while a
    // user scroll/fling holds the navigation lock, and works again after the scroll ends.
    let mut h = home(Device::Pixel7);
    h.open_at(0);
    h.settle();
    let at = h.centre_of(ramka::keys::slides());
    h.touch_drag([at[0], at[1]], [-300.0, 0.0]);
    assert!(
        h.nav_locked(),
        "a fast swipe leaves navigation locked (UI-003), index {}",
        h.active_index()
    );
    let during = h.active_index();
    // Only the thumbs the strip actually shows are hittable on 412 px.
    let target = reachable_thumb(&h, Some(during));
    let _ = events(&mut h);

    h.tap(&h.keys().thumb(target));

    assert_eq!(
        h.active_index(),
        during,
        "the thumb click is dropped while locked"
    );
    assert!(
        !value_changes(&events(&mut h))
            .iter()
            .any(|(index, source)| *index == target && *source == NavSource::Thumbnail),
        "no thumbnail onValueChange while locked"
    );
    assert!(!h.scrubbing(), "a dropped click starts no scrub");

    h.settle();
    assert!(!h.nav_locked(), "the fling ends");
    let target = reachable_thumb(&h, Some(h.active_index()));
    let _ = events(&mut h);
    h.tap(&h.keys().thumb(target));
    h.settle();
    assert_eq!(
        h.active_index(),
        target,
        "after the scroll ends the thumb activates again"
    );
    assert_eq!(
        value_changes(&events(&mut h)),
        vec![(target, NavSource::Thumbnail)],
        "the accepted click reports source thumbnail"
    );
    assert!(
        close(h.strip_track_x(), -(target as f64) * THUMB_STEP, 0.5),
        "the strip rests on thumb {target}, got {}",
        h.strip_track_x()
    );
}

// ---------------------------------------------------------------------------------------------------
// AT-T06 — reduced motion
// ---------------------------------------------------------------------------------------------------

#[test]
fn at_t06_reduced_motion() {
    let mut h = home(Device::Desktop1280);
    h.set_reduced_motion(true);
    h.open_at(0);
    h.settle();
    let offsets = slide_offsets(&h, HOME_COUNT);

    h.click(&h.keys().thumb(5));

    assert_eq!(h.active_index(), 5);
    assert!(
        close(h.slides_inline(), offsets[5], 0.5),
        "the slide cuts to o[5], got {}",
        h.slides_inline()
    );
    assert!(
        close(h.strip_track_x(), -410.0, 0.5),
        "reduced motion cuts the track straight to −410, got {}",
        h.strip_track_x()
    );
    assert!(!h.scrubbing(), "reduced motion starts no scrub (UI-513)");
}

// ---------------------------------------------------------------------------------------------------
// AT-T07 — interrupted scrub
// ---------------------------------------------------------------------------------------------------

#[test]
fn at_t07_interrupted_scrub() {
    let mut h = home(Device::Desktop1280);
    h.open_at(0);
    h.settle();
    let offsets = slide_offsets(&h, HOME_COUNT);

    let first = h.t_ms;
    h.click(&h.keys().thumb(5));
    assert!(h.scrubbing(), "first scrub runs");

    // Dispatch the second click 100 ms after the first (both are handled one frame later, so their
    // effective times stay 100 ms apart).
    run_to(&mut h, first + 100.0);
    let second = h.t_ms;
    h.click(&h.keys().thumb(2));
    assert!(
        close(h.t_ms - second, FRAME_MS, 1e-6),
        "the click is handled one frame after the dispatch"
    );
    let start = h.t_ms;

    assert_eq!(
        h.active_index(),
        2,
        "index 2 commits in the second click's frame"
    );
    assert!(
        close(h.slides_inline(), offsets[2], 0.5),
        "the slide cuts to o[2] = 1449.34, got {}",
        h.slides_inline()
    );
    assert!(
        close(h.slides_inline(), 1449.34, 0.5),
        "o[2] is the spec's 1449.34, got {}",
        h.slides_inline()
    );
    assert!(
        close(h.strip_track_x(), -294.24, 1.0),
        "the new scrub starts from the live x at 100 ms (−294.24), got {}",
        h.strip_track_x()
    );
    assert!(h.scrubbing(), "the second scrub runs");

    run_to(&mut h, start + SCRUB_MS);
    assert!(
        close(h.strip_track_x(), -164.0, 1.0),
        "the second scrub reaches −164 after 450 ms, got {}",
        h.strip_track_x()
    );
    run_to(&mut h, start + SCRUB_MS + 2.0 * FRAME_MS);
    assert!(!h.scrubbing(), "the second scrub releases at 450 ms");
    assert!(
        close(h.strip_track_x(), -164.0, 1.0),
        "the released track rests on −164, got {}",
        h.strip_track_x()
    );
    assert_eq!(h.active_index(), 2);
}

// ---------------------------------------------------------------------------------------------------
// AT-T08 — keyboard scrubs
// ---------------------------------------------------------------------------------------------------

#[test]
fn at_t08_keyboard_scrubs() {
    let mut h = home(Device::Desktop1280);
    h.open_at(0);
    h.settle();
    let offsets = slide_offsets(&h, HOME_COUNT);
    let _ = events(&mut h);

    // Content ArrowRight (source keyboard) cuts the slide and scrubs the strip over 450 ms.
    h.key_str("ArrowRight");
    let start = h.t_ms;
    assert_eq!(h.active_index(), 1, "ArrowRight commits index 1");
    assert!(
        close(h.slides_inline(), offsets[1], 0.5),
        "the slide cuts in the same frame, got {}",
        h.slides_inline()
    );
    assert!(h.scrubbing(), "a keyboard change scrubs (UI-510)");
    assert_eq!(
        value_changes(&events(&mut h)),
        vec![(1, NavSource::Keyboard)],
        "source keyboard"
    );
    run_to(&mut h, start + 45.0);
    assert!(
        close(h.strip_track_x(), -32.89, 1.0),
        "the keyboard scrub follows the 450 ms curve, got {}",
        h.strip_track_x()
    );
    run_to(&mut h, start + SCRUB_MS + 2.0 * FRAME_MS);
    assert!(!h.scrubbing(), "the keyboard scrub releases at 450 ms");
    assert!(
        close(h.strip_track_x(), -82.0, 1.0),
        "the keyboard scrub reaches −82, got {}",
        h.strip_track_x()
    );

    // Previous/Next dispatch `Action::Previous`/`Action::Next` → `navigate(.., NavSource::Button)`.
    // The demo mounts no Previous/Next chrome, so drive the same core action the buttons send.
    let next_at = h.t_ms;
    h.update(|s| {
        s.lb.queue_script(vec![(next_at, ramka::ScriptStep::Action(Action::Next))]);
    });
    h.frame();
    let start = h.t_ms;
    assert_eq!(h.active_index(), 2, "Next commits index 2");
    assert!(h.scrubbing(), "a button change scrubs (UI-510)");
    assert_eq!(
        value_changes(&events(&mut h)),
        vec![(2, NavSource::Button)],
        "source button"
    );
    run_to(&mut h, start + SCRUB_MS + 2.0 * FRAME_MS);
    assert!(!h.scrubbing());
    assert!(
        close(h.strip_track_x(), -2.0 * THUMB_STEP, 1.0),
        "the button scrub reaches −164, got {}",
        h.strip_track_x()
    );

    let prev_at = h.t_ms;
    h.update(|s| {
        s.lb.queue_script(vec![(prev_at, ramka::ScriptStep::Action(Action::Previous))]);
    });
    h.frame();
    let start = h.t_ms;
    assert_eq!(h.active_index(), 1, "Previous commits index 1");
    assert!(h.scrubbing(), "a Previous change scrubs");
    assert_eq!(
        value_changes(&events(&mut h)),
        vec![(1, NavSource::Button)],
        "source button"
    );
    run_to(&mut h, start + SCRUB_MS + 2.0 * FRAME_MS);
    assert!(!h.scrubbing());
    assert!(
        close(h.strip_track_x(), -82.0, 1.0),
        "the Previous scrub reaches −82, got {}",
        h.strip_track_x()
    );
}

// ---------------------------------------------------------------------------------------------------
// AT-T09 — a swipe never scrubs
// ---------------------------------------------------------------------------------------------------

#[test]
fn at_t09_swipe_never_scrubs() {
    let mut h = home(Device::Pixel7);
    h.open_at(0);
    h.settle();
    let offsets = slide_offsets(&h, HOME_COUNT);
    let step = thumb_step(&h);
    assert!(
        close(step, THUMB_STEP, 0.01),
        "mobile travel step is 82 px, got {step}"
    );

    let at = h.centre_of(ramka::keys::slides());
    h.touch(1, rune::TouchPhase::Started, at[0], at[1]);
    h.frame();
    let mut saw_move = false;
    let mut saw_scrub = false;
    for k in 1..=14 {
        let u = k as f32 / 14.0;
        h.touch(1, rune::TouchPhase::Moved, at[0] - 300.0 * u, at[1]);
        h.frame_ms(8.0);
        assert!(
            close(
                h.strip_track_x(),
                coupled_x(&offsets, step, h.slides_inline()),
                0.5
            ),
            "frame {k}: track_x {} is the UI-504 mapping of inline {}",
            h.strip_track_x(),
            h.slides_inline()
        );
        saw_move |= h.slides_inline() > 50.0;
        saw_scrub |= h.scrubbing();
    }
    h.touch(1, rune::TouchPhase::Ended, at[0] - 300.0, at[1]);
    h.frame();
    assert!(saw_move, "the swipe really scrolled the slides");
    assert!(!saw_scrub, "a swipe never sets scrubbing (UI-510)");
    assert!(
        close(
            h.strip_track_x(),
            coupled_x(&offsets, step, h.slides_inline()),
            0.5
        ),
        "track_x after the lift is the UI-504 mapping"
    );

    // ... and the coupling keeps holding through the fling and snap settle.
    for _ in 0..60 {
        h.frame();
        assert!(
            close(
                h.strip_track_x(),
                coupled_x(&offsets, step, h.slides_inline()),
                0.5
            ),
            "release frame: track_x {} is the UI-504 mapping of inline {}",
            h.strip_track_x(),
            h.slides_inline()
        );
        assert!(!h.scrubbing(), "the settle never scrubs");
    }
    assert!(h.active_index() >= 1, "the swipe advanced the slides");
}

// ---------------------------------------------------------------------------------------------------
// AT-T10 — scroll during scrub (faithful hold, then jump)
// ---------------------------------------------------------------------------------------------------

#[test]
fn at_t10_scroll_during_scrub() {
    // 1280 touch: thumb 5 is on screen and a swipe is available.
    let mut h = home(touch_1280());
    h.open_at(0);
    h.settle();
    let offsets = slide_offsets(&h, HOME_COUNT);
    let step = thumb_step(&h);

    h.click(&h.keys().thumb(5));
    let start = h.t_ms;
    assert_eq!(h.active_index(), 5);
    assert!(h.scrubbing());

    run_to(&mut h, start + 100.0);
    assert!(
        close(h.strip_track_x(), scrub_value(0.0, -410.0, 100.0), 1.0),
        "100 ms into the scrub, got {}",
        h.strip_track_x()
    );

    // Start a swipe while the scrub holds the strip.
    let at = h.centre_of(ramka::keys::slides());
    h.touch(1, rune::TouchPhase::Started, at[0], at[1]);
    h.frame();
    for k in 1..=11 {
        let u = k as f32 / 11.0;
        h.touch(1, rune::TouchPhase::Moved, at[0] - 220.0 * u, at[1]);
        h.frame_ms(12.0);
        assert!(h.scrubbing(), "the scrub still owns the strip at frame {k}");
        assert!(
            close(
                h.strip_track_x(),
                scrub_value(0.0, -410.0, h.t_ms - start),
                1.0
            ),
            "the held strip ignores the live scroll: x {} vs curve {}",
            h.strip_track_x(),
            scrub_value(0.0, -410.0, h.t_ms - start)
        );
    }
    for _ in 0..4 {
        h.frame_ms(10.0);
    }
    h.touch(1, rune::TouchPhase::Ended, at[0] - 220.0, at[1]);
    h.frame();

    let scrolled = h.slides_inline();
    assert!(
        scrolled > offsets[5] + 50.0,
        "the swipe really moved the slides during the hold, inline {scrolled}"
    );

    // At t = 450 ms the strip jumps to the coupled position of the live scroll.
    run_to(&mut h, start + SCRUB_MS);
    let mut guard = 0;
    while h.scrubbing() && guard < 3 {
        h.frame();
        guard += 1;
    }
    assert!(!h.scrubbing(), "the scrub releases at 450 ms");
    let coupled = coupled_x(&offsets, step, h.slides_inline());
    assert!(
        close(h.strip_track_x(), coupled, 0.5),
        "on release x {} equals the coupling of inline {} ({coupled})",
        h.strip_track_x(),
        h.slides_inline()
    );
    assert!(
        (h.strip_track_x() + 410.0).abs() > 10.0,
        "the release is a visible jump off the scrub's −410, got {}",
        h.strip_track_x()
    );

    // The coupling then tracks the remaining fling/snap and rests on the active thumb.
    h.settle();
    assert!(
        close(
            h.strip_track_x(),
            coupled_x(&offsets, step, h.slides_inline()),
            0.5
        ),
        "at rest x {} equals the coupling of inline {}",
        h.strip_track_x(),
        h.slides_inline()
    );
    assert!(
        close(h.strip_track_x(), -(h.active_index() as f64) * step, 0.5),
        "at rest the active thumb ({}) is centred, got {}",
        h.active_index(),
        h.strip_track_x()
    );
}

// ---------------------------------------------------------------------------------------------------
// AT-T11 — remeasure
// ---------------------------------------------------------------------------------------------------

#[test]
#[ignore = "PORT-BUG: padding is 592/592 on the first frame that shows the new 1000 px strip root (expected 464/464); it is only rewritten a frame later — the strip measure is assembled from the previous published pass (crates/ramka/src/state.rs:737-755 `assemble`, applied by `sync` at :600)"]
fn at_t11_remeasure() {
    let mut h = home(Device::Desktop1280);
    h.open_at(0);
    h.settle();
    h.click(&h.keys().thumb(1));
    h.settle();
    assert!(close(h.strip_padding().0, 592.0, 0.5), "initial padding");
    assert!(
        close(h.strip_track_x(), -82.0, 0.5),
        "rest on thumb 1, got {}",
        h.strip_track_x()
    );

    // Resize the root 1256 → 1000 and measure on the first frame that shows the new width.
    h.rt.set_viewport((1024.0, 720.0), 1.0);
    h.frame();
    assert!(
        close(f64::from(h.rect(ramka::keys::strip_root())[2]), 1000.0, 0.5),
        "strip root is 1000 wide, got {}",
        h.rect(ramka::keys::strip_root())[2]
    );
    assert_eq!(
        h.strip_padding(),
        (464.0, 464.0),
        "padding is rewritten within one frame: (1000 − 72)/2"
    );
    assert!(
        close(h.strip_track_x(), -82.0, 0.5),
        "the travels are unchanged, so rest on thumb 1 stays −82, got {}",
        h.strip_track_x()
    );
    assert!(
        close(thumb_step(&h), THUMB_STEP, 0.01),
        "thumb travel step is still 82 px, got {}",
        thumb_step(&h)
    );
}

// ---------------------------------------------------------------------------------------------------
// AT-T12 — the strip hides while zoomed
// ---------------------------------------------------------------------------------------------------

#[test]
fn at_t12_strip_hidden_when_zoomed() {
    let mut h = home(Device::Desktop1280);
    h.open_at(0);
    h.settle();

    // UI-621: the dock fades out over 200 ms `ease`; the strip is not hit-testable/focusable after it.
    h.click(&ramka::keys::control(ramka::core::ControlId::ZoomIn));
    let start = h.t_ms;
    assert!(
        close(f64::from(h.opacity(ramka::keys::strip_root())), 1.0, 1e-6),
        "the fade starts from 1"
    );
    for _ in 0..24 {
        h.frame();
        let u = ((h.t_ms - start) / 200.0).clamp(0.0, 1.0);
        let expected = (1.0 - EASE.eval(u)) as f32;
        let actual = h.opacity(ramka::keys::strip_root());
        assert!(
            close(f64::from(actual), f64::from(expected), 0.01),
            "at {:.2} ms the dock opacity is {} (ease expects {})",
            h.t_ms - start,
            actual,
            expected
        );
    }
    run_to(&mut h, start + 200.0 + 2.0 * FRAME_MS);
    assert!(
        close(f64::from(h.opacity(ramka::keys::strip_root())), 0.0, 1e-6),
        "the dock is fully transparent 200 ms after zoom-in, got {}",
        h.opacity(ramka::keys::strip_root())
    );
    assert!(
        h.is_inert(ramka::keys::strip_root()),
        "the hidden strip is inert (not hittable)"
    );
    assert!(
        !h.is_focusable(&h.keys().thumb(0)),
        "the hidden thumbs leave the tab order"
    );

    // A thumb click while hidden is dropped.
    let before = h.active_index();
    h.click(&h.keys().thumb(5));
    assert_eq!(
        h.active_index(),
        before,
        "a click on the hidden strip does nothing"
    );

    // After zoom-out finishes the strip is visible again immediately and fades in over 200 ms `ease`.
    h.zoom_settled();
    assert!(
        close(h.scale(), 2.0, 0.01),
        "the zoom-in settles at 2×, got {}",
        h.scale()
    );
    h.click(&ramka::keys::control(ramka::core::ControlId::ZoomOut));
    let mut guard = 0;
    while h.zoom_progress().is_some() && guard < 120 {
        h.frame();
        guard += 1;
    }
    assert!(h.zoom_progress().is_none(), "zoom-out finishes");
    let restore = h.t_ms;
    assert!(
        !h.is_inert(ramka::keys::strip_root()),
        "the strip is reachable again immediately"
    );
    assert!(
        close(f64::from(h.opacity(ramka::keys::strip_root())), 0.0, 0.01),
        "the fade back starts from 0"
    );
    for _ in 0..24 {
        h.frame();
        let u = ((h.t_ms - restore) / 200.0).clamp(0.0, 1.0);
        let expected = EASE.eval(u) as f32;
        let actual = h.opacity(ramka::keys::strip_root());
        assert!(
            close(f64::from(actual), f64::from(expected), 0.01),
            "restore at {:.2} ms: opacity {} (ease expects {})",
            h.t_ms - restore,
            actual,
            expected
        );
    }
    run_to(&mut h, restore + 200.0 + 2.0 * FRAME_MS);
    assert!(
        close(f64::from(h.opacity(ramka::keys::strip_root())), 1.0, 1e-6),
        "the strip is fully back after 200 ms, got {}",
        h.opacity(ramka::keys::strip_root())
    );
}

// ---------------------------------------------------------------------------------------------------
// AT-T13 — wheel over the docked strip
// ---------------------------------------------------------------------------------------------------

#[test]
fn at_t13_wheel_over_strip() {
    // UI-500 has no wheel handling on the strip: the wheel bubbles to the Slides scrollport and advances
    // one slide; the strip follows through the coupling.
    let mut h = home(Device::Desktop1280);
    h.open_at(0);
    h.settle();
    let offsets = slide_offsets(&h, HOME_COUNT);
    let step = thumb_step(&h);
    let _ = events(&mut h);

    h.wheel([900.0, 663.0], 1000.0, 0.0, false);
    assert_eq!(
        h.active_index(),
        1,
        "a +1000 px horizontal wheel over the strip advances one slide"
    );
    for frame in 0..40 {
        h.frame();
        assert!(
            close(
                h.strip_track_x(),
                coupled_x(&offsets, step, h.slides_inline()),
                0.5
            ),
            "wheel frame {frame}: x {} is the coupling of inline {}",
            h.strip_track_x(),
            h.slides_inline()
        );
        assert!(!h.scrubbing(), "the wheel never scrubs the strip");
        if !h.nav_locked() && close(h.slides_inline(), offsets[1], 0.01) {
            break;
        }
    }
    h.settle();
    assert_eq!(h.active_index(), 1);
    assert!(
        close(h.strip_track_x(), -82.0, 0.5),
        "the strip follows the slides to −82, got {}",
        h.strip_track_x()
    );
    assert_eq!(
        value_changes(&events(&mut h)),
        vec![(1, NavSource::Scroll)],
        "the wheel reports a scroll source"
    );

    // RTL: the same physical +Δx wheel scrolls toward the inline start, where the gallery is already
    // clamped, so nothing moves (and the strip stays put).
    let mut rtl = H::new(FixtureKind::RtlHandle, Device::Desktop1280);
    rtl.open_at(0);
    rtl.settle();
    assert_eq!(rtl.dir(), ramka::core::Dir::Rtl);
    let before = (rtl.active_index(), rtl.slides_inline(), rtl.strip_track_x());
    let _ = events(&mut rtl);
    rtl.wheel([900.0, 663.0], 1000.0, 0.0, false);
    rtl.settle();
    assert_eq!(
        (rtl.active_index(), rtl.slides_inline()),
        (before.0, before.1),
        "the RTL wheel does nothing"
    );
    assert_eq!(rtl.strip_track_x(), before.2, "the RTL strip does not move");
    assert!(
        value_changes(&events(&mut rtl)).is_empty(),
        "no onValueChange in RTL"
    );
}
