//! Tests for `strip`: machine-level ports of `L/lightbox-thumbnail-strip.test.tsx` (coupling, midline
//! padding, direction, guard, scrub, lock) plus the SPEC-ui numbers of UI-502…514 and AT-T01/T02/T03/T07.
//!
//! The TS suite drives a real DOM (ResizeObserver, ScrollTimeline mocks, WAAPI mocks, data attributes);
//! everything below is the same behaviour expressed as machine inputs and [`StripView`] observables.
use super::*;
use crate::view::ThumbBox;

/// 40 px thumbs, 8 px flex gap, 320 px strip root (L/lightbox-thumbnail-strip.test.tsx:17-19, 111).
fn five_thumbs() -> StripMeasure {
    strip(
        320.0,
        &[
            (0.0, 40.0),
            (48.0, 40.0),
            (96.0, 40.0),
            (144.0, 40.0),
            (192.0, 40.0),
        ],
    )
}

/// The same track laid out RTL: thumb 0 packs against the right edge and walks left.
fn five_thumbs_rtl() -> StripMeasure {
    strip(
        320.0,
        &[
            (192.0, 40.0),
            (144.0, 40.0),
            (96.0, 40.0),
            (48.0, 40.0),
            (0.0, 40.0),
        ],
    )
}

fn strip(root_client_width: f64, boxes: &[(f64, f64)]) -> StripMeasure {
    StripMeasure {
        root_client_width,
        thumbs: boxes
            .iter()
            .enumerate()
            .map(|(index, (left, width))| ThumbBox {
                index,
                left: *left,
                width: *width,
            })
            .collect(),
    }
}

/// 14 F-HOME thumbs 82 px apart (AT-T03 scrub target −410 = 5 × 82), 96 px wide (AT-T01 592/592 at 1280).
fn home_thumbs() -> StripMeasure {
    let boxes: Vec<(f64, f64)> = (0..14).map(|i| (82.0 * i as f64, 96.0)).collect();
    strip(1280.0, &boxes)
}

/// F-HOME snug snap offsets (AT-T02/T03): o0 = 0, o1 = 593.63, o5 = 3352.43.
const HOME_OFFSETS: [f64; 14] = [
    0.0, 593.63, 1449.34, 1896.03, 2412.19, 3352.43, 3901.27, 4508.11, 4989.75, 5603.29, 6104.88,
    6720.42, 7212.06, 7830.55,
];

/// `measure_slides_geometry` output for a set of inline snap offsets (C-GEOM owns the measurement).
fn geometry(offsets: &[f64]) -> SlidesGeometry {
    let count = offsets.len();
    let base = offsets.first().copied().unwrap_or(0.0);
    let raw_step = if count > 1 {
        offsets[1] - offsets[0]
    } else {
        0.0
    };
    let step = if raw_step > 0.0 { raw_step } else { 0.0 };
    SlidesGeometry {
        offsets: offsets.to_vec(),
        base,
        step,
        count,
    }
}

fn home_geometry() -> SlidesGeometry {
    geometry(&HOME_OFFSETS)
}

fn ctx<'a>(
    geo: &'a SlidesGeometry,
    dir: Dir,
    slides_inline: f64,
    active_index: usize,
) -> StripCtx<'a> {
    StripCtx {
        locked: false,
        reduced_motion: false,
        dir,
        active_index,
        slides_inline,
        slides_geometry: geo,
        zoomed: false,
    }
}

fn fc(now: f64) -> FrameClock {
    FrameClock { frame: 1, now }
}

fn close(actual: f64, expected: f64, tol: f64) {
    assert!(
        (actual - expected).abs() <= tol,
        "expected {expected}, got {actual}"
    );
}

/// UI-506: the first successful measure positions the track and lands `positioned`; it is never cleared.
#[test]
fn ui_506_first_measure_positions_and_never_clears() {
    let geo = geometry(&[0.0, 100.0, 200.0, 300.0, 400.0]);
    let mut s = Strip::new(true);
    assert!(!s.view().positioned);
    assert_eq!(s.view().track_x, 0.0);

    s.measure(&five_thumbs(), &ctx(&geo, Dir::Ltr, 200.0, 2));
    assert!(s.view().positioned);
    // The mount refresh re-places the track from the live position (L:374-385).
    close(s.view().track_x, -96.0, 1e-12);

    s.measure(&StripMeasure::default(), &ctx(&geo, Dir::Ltr, 0.0, 0));
    assert!(s.view().positioned);
}

/// UI-504 / TS "JS fallback mirrors Slides scrollLeft onto the track transform".
#[test]
fn ui_504_js_mirror_follows_slides_scroll() {
    let geo = geometry(&[0.0, 100.0, 200.0, 300.0, 400.0]);
    let mut s = Strip::new(true);
    s.measure(&five_thumbs(), &ctx(&geo, Dir::Ltr, 0.0, 0));
    assert_eq!(s.view().track_x, 0.0);

    // 2 × 48; 4 × 48 (THUMB_STEP = 40 + 8).
    for (inline, expected) in [(200.0, -96.0), (400.0, -192.0), (50.0, -24.0)] {
        let c = ctx(&geo, Dir::Ltr, inline, 0);
        s.on_frame(fc(16.0), &c);
        close(s.view().track_x, expected, 1e-12);
        assert!(!s.view().scrubbing);
    }
}

/// UI-504 / TS "JS fallback centers variable-width thumbs by midpoint travel".
#[test]
fn ui_504_variable_width_thumbs_use_midpoint_travel() {
    let geo = geometry(&[0.0, 100.0, 200.0]);
    let mut s = Strip::new(true);
    // Landscape / portrait / landscape: lefts 0 / 88 / 136 → centres 40 / 108 / 176 → travels 0 / 68 / 136.
    let m = strip(320.0, &[(0.0, 80.0), (88.0, 40.0), (136.0, 80.0)]);
    s.measure(&m, &ctx(&geo, Dir::Ltr, 0.0, 0));
    assert_eq!(s.view().track_x, 0.0);

    for (inline, expected) in [(100.0, -68.0), (200.0, -136.0)] {
        let c = ctx(&geo, Dir::Ltr, inline, 0);
        s.on_frame(fc(16.0), &c);
        close(s.view().track_x, expected, 1e-12);
    }

    // `(320 − 80) / 2` on each side; the asymmetric-pad rule is UI-502.
    assert_eq!(s.view().pad_start, 120.0);
    assert_eq!(s.view().pad_end, 120.0);
}

/// UI-502 / AT-T01: midline padding from the first and last thumb widths.
#[test]
fn ui_502_at_t01_midline_padding() {
    let geo = geometry(&[0.0, 100.0, 200.0, 300.0, 400.0]);
    let c = ctx(&geo, Dir::Ltr, 0.0, 0);

    let mut uniform = Strip::new(true);
    uniform.measure(&five_thumbs(), &c);
    assert_eq!(
        (uniform.view().pad_start, uniform.view().pad_end),
        (140.0, 140.0)
    );

    let mut asymmetric = Strip::new(true);
    asymmetric.measure(
        &strip(320.0, &[(0.0, 80.0), (88.0, 40.0), (136.0, 80.0)]),
        &c,
    );
    assert_eq!(
        (asymmetric.view().pad_start, asymmetric.view().pad_end),
        (120.0, 120.0)
    );

    // F-HOME 1280 px, 96 px thumbs.
    let mut home = Strip::new(true);
    home.measure(&home_thumbs(), &ctx(&home_geometry(), Dir::Ltr, 0.0, 0));
    assert_eq!((home.view().pad_start, home.view().pad_end), (592.0, 592.0));
}

/// UI-503: the published travel value is the end travel as a physical distance (``${−sign·travel}px``).
#[test]
fn ui_503_travel_var_is_physical() {
    let geo = geometry(&[0.0, 100.0, 200.0, 300.0, 400.0]);
    let mut ltr = Strip::new(true);
    ltr.measure(&five_thumbs(), &ctx(&geo, Dir::Ltr, 0.0, 0));
    assert_eq!(ltr.view().travel_var, -192.0);

    let mut rtl = Strip::new(true);
    rtl.measure(&five_thumbs_rtl(), &ctx(&geo, Dir::Rtl, 0.0, 0));
    assert_eq!(rtl.view().travel_var, 192.0);
}

/// UI-512 / TS `describe.each` dir block: travels are identical, only the physical sign flips.
#[test]
fn ui_512_rtl_centres_with_the_opposite_sign() {
    let geo = geometry(&[0.0, 100.0, 200.0, 300.0, 400.0]);
    let mut s = Strip::new(true);
    s.measure(&five_thumbs_rtl(), &ctx(&geo, Dir::Rtl, 0.0, 0));
    assert_eq!(s.view().track_x, 0.0);
    assert_eq!((s.view().pad_start, s.view().pad_end), (140.0, 140.0));

    for (inline, expected) in [(100.0, 48.0), (400.0, 192.0), (0.0, 0.0)] {
        let c = ctx(&geo, Dir::Rtl, inline, 0);
        s.on_frame(fc(16.0), &c);
        close(s.view().track_x, expected, 1e-12);
    }
}

/// UI-512 / `[dir]` effect dependency: a direction change mid-scrub runs the TS cleanup (cancel the
/// scrub, clear the hold, L:402-431) and then the re-run (measure with the new direction and re-place the
/// track in the same commit, L:442-447). It must not keep scrubbing on the old physical curve until the
/// 450 ms release.
#[test]
fn ui_512_dir_flip_mid_scrub_cancels_and_replaces_the_track() {
    let geo = geometry(&[0.0, 100.0, 200.0, 300.0, 400.0]);
    let mut s = Strip::new(true);
    s.measure(&five_thumbs(), &ctx(&geo, Dir::Ltr, 0.0, 0));

    s.select_index(
        4,
        NavSource::Thumbnail,
        &ctx(&geo, Dir::Ltr, 0.0, 0),
        fc(0.0),
    );
    let ltr = ctx(&geo, Dir::Ltr, 400.0, 4);
    // WAAPI pending start: the scrub becomes ready at the first frame after the click (here at the click time).
    s.on_frame(fc(0.0), &ltr);
    s.on_frame(fc(100.0), &ltr);
    let mid = s.view().track_x;
    assert!(mid < -100.0 && mid > -192.0, "LTR mid-scrub x = {mid}");
    assert!(s.view().scrubbing);

    // The direction commits: the DOM relayouts RTL while the scrub still holds the strip. The remeasure
    // that arrives during the hold is suspended (UI-505) until the direction flip releases it.
    s.measure(&five_thumbs_rtl(), &ctx(&geo, Dir::Rtl, 400.0, 4));
    assert!(s.view().scrubbing);

    // The `[dir]` effect cleanup cancels the scrub; its re-run applies the RTL layout in the same commit.
    // Ramka quirk: the cleanup never calls `setScrubbing(false)` and the cancelled animation's rejection
    // handler bails on the cleared ref (L:628-629), so `data-scrubbing` stays set.
    let rtl = ctx(&geo, Dir::Rtl, 400.0, 4);
    s.on_frame(fc(100.0), &rtl);
    assert!(s.view().scrubbing);
    assert!(!s.wants_frame());
    close(s.view().track_x, 192.0, 1e-9);

    // No deferred jump at the old 450 ms release point; the coupling is live again.
    s.on_frame(fc(450.0), &rtl);
    close(s.view().track_x, 192.0, 1e-9);
    assert!(s.view().scrubbing);
    s.on_frame(fc(466.0), &ctx(&geo, Dir::Rtl, 200.0, 4));
    close(s.view().track_x, 96.0, 1e-9);

    // Only a later scrub's release clears the stale attribute.
    let back = ctx(&geo, Dir::Rtl, 200.0, 4);
    s.select_index(0, NavSource::Thumbnail, &back, fc(500.0));
    assert!(s.wants_frame());
    s.on_frame(fc(500.0), &ctx(&geo, Dir::Rtl, 0.0, 0));
    s.on_frame(fc(950.0), &ctx(&geo, Dir::Rtl, 0.0, 0));
    assert!(!s.view().scrubbing);
    assert!(!s.wants_frame());
    close(s.view().track_x, 0.0, 1e-9);
}

/// AT-T02: coupling at rest and mid-scroll; rubber-band past the first snap holds at 0.
#[test]
fn at_t02_coupling_numbers() {
    let geo = home_geometry();
    let mut s = Strip::new(true);
    s.measure(&home_thumbs(), &ctx(&geo, Dir::Ltr, 0.0, 0));

    let cases = [
        (0.0, 0.0),
        (296.815, -41.0),
        (593.63, -82.0),
        (-24.0, 0.0),
        (HOME_OFFSETS[5], -410.0),
        (HOME_OFFSETS[13] + 100.0, -13.0 * 82.0),
    ];
    for (inline, expected) in cases {
        let c = ctx(&geo, Dir::Ltr, inline, 0);
        s.on_frame(fc(16.0), &c);
        close(s.view().track_x, expected, 0.5);
        assert!(!s.view().scrubbing);
    }
}

/// UI-509 / AT-T03: click thumbnail 5 → synchronous commit, then a 450 ms STRIP_SCRUB curve.
#[test]
fn at_t03_click_scrub_curve() {
    let geo = home_geometry();
    let mut s = Strip::new(true);
    s.measure(&home_thumbs(), &ctx(&geo, Dir::Ltr, 0.0, 0));

    let effects = s.select_index(
        5,
        NavSource::Thumbnail,
        &ctx(&geo, Dir::Ltr, 0.0, 0),
        fc(0.0),
    );
    assert_eq!(
        effects,
        vec![StripEffect::Commit {
            index: 5,
            source: NavSource::Thumbnail
        }]
    );
    assert!(s.view().scrubbing);
    assert!(s.wants_frame());
    assert_eq!(s.view().track_x, 0.0);

    // The commit lands in this dispatch: the slides are already cut to o[5].
    let target = HOME_OFFSETS[5];
    // WAAPI pending start: the scrub becomes ready at the first frame after the click (here at the click time).
    s.on_frame(fc(0.0), &ctx(&geo, Dir::Ltr, target, 5));
    close(s.view().track_x, 0.0, 1e-12);
    let cases = [
        (45.0, -164.45),
        (112.5, -313.59),
        (225.0, -394.17),
        (337.5, -408.73),
    ];
    for (t, expected) in cases {
        let c = ctx(&geo, Dir::Ltr, target, 5);
        s.on_frame(fc(t), &c);
        close(s.view().track_x, expected, 0.01);
        assert!(s.view().scrubbing);
    }

    let c = ctx(&geo, Dir::Ltr, target, 5);
    s.on_frame(fc(450.0), &c);
    assert!(!s.view().scrubbing);
    assert!(!s.wants_frame());
    close(s.view().track_x, -410.0, 0.01);

    // Past the end the release keeps the coupled position.
    let c = ctx(&geo, Dir::Ltr, target, 5);
    s.on_frame(fc(600.0), &c);
    close(s.view().track_x, -410.0, 1e-9);
}

/// UI-509.6 / AT-T07: the second scrub starts from the live x at 100 ms (−294.24 on the 0→−410 curve).
#[test]
fn at_t07_interrupted_scrub_starts_from_the_live_x() {
    let geo = home_geometry();
    let mut s = Strip::new(true);
    s.measure(&home_thumbs(), &ctx(&geo, Dir::Ltr, 0.0, 0));

    s.select_index(
        5,
        NavSource::Thumbnail,
        &ctx(&geo, Dir::Ltr, 0.0, 0),
        fc(0.0),
    );
    let c = ctx(&geo, Dir::Ltr, HOME_OFFSETS[5], 5);
    // WAAPI pending start: the scrub becomes ready at the first frame after the click (here at the click time).
    s.on_frame(fc(0.0), &c);
    s.on_frame(fc(100.0), &c);
    close(s.view().track_x, -294.24, 0.01);

    let from = s.view().track_x;
    let effects = s.select_index(2, NavSource::Thumbnail, &c, fc(100.0));
    assert_eq!(
        effects,
        vec![StripEffect::Commit {
            index: 2,
            source: NavSource::Thumbnail
        }]
    );
    assert!(s.view().scrubbing);
    // The new scrub is pinned at the live x for its first frame.
    close(s.view().track_x, from, 1e-12);

    // Fresh 450 ms curve from the live x to −164 (travels[2] = 164).
    let c2 = ctx(&geo, Dir::Ltr, HOME_OFFSETS[2], 2);
    // WAAPI pending start: the scrub becomes ready at the first frame after the click (here at the click time).
    s.on_frame(fc(100.0), &c2);
    s.on_frame(fc(212.5), &c2);
    close(
        s.view().track_x,
        from + (-164.0 - from) * 0.7648636284607676,
        1e-6,
    );
    s.on_frame(fc(550.0), &c2);
    assert!(!s.view().scrubbing);
    close(s.view().track_x, -164.0, 1e-9);
}

/// UI-507 / TS "drops thumb navigation while a user scroll/fling is locked": equal index and locked nav are
/// complete no-ops.
#[test]
fn ui_507_guard_is_a_no_op() {
    let geo = geometry(&[0.0, 100.0, 200.0, 300.0, 400.0]);
    let mut s = Strip::new(true);
    s.measure(&five_thumbs(), &ctx(&geo, Dir::Ltr, 200.0, 2));
    let before = s.view();

    assert!(
        s.select_index(
            2,
            NavSource::Thumbnail,
            &ctx(&geo, Dir::Ltr, 200.0, 2),
            fc(0.0)
        )
        .is_empty()
    );
    assert_eq!(s.view(), before);

    let mut locked = ctx(&geo, Dir::Ltr, 200.0, 2);
    locked.locked = true;
    assert!(
        s.select_index(4, NavSource::Thumbnail, &locked, fc(0.0))
            .is_empty()
    );
    assert_eq!(s.view(), before);
    assert!(!s.wants_frame());
}

/// UI-508: a destination within 0.5 px of the live transform commits without a scrub.
#[test]
fn ui_508_sub_half_pixel_commits_without_scrub() {
    let geo = geometry(&[0.0, 100.0]);
    let mut s = Strip::new(true);
    // Two 40 px thumbs 0.2 px apart → travels 0 / 0.2.
    s.measure(
        &strip(320.0, &[(0.0, 40.0), (0.2, 40.0)]),
        &ctx(&geo, Dir::Ltr, 0.0, 0),
    );

    let effects = s.select_index(
        1,
        NavSource::Thumbnail,
        &ctx(&geo, Dir::Ltr, 0.0, 0),
        fc(0.0),
    );
    assert_eq!(
        effects,
        vec![StripEffect::Commit {
            index: 1,
            source: NavSource::Thumbnail
        }]
    );
    assert!(!s.view().scrubbing);
    assert!(!s.wants_frame());

    // The slide cut moves the strip through the coupling instead.
    let c = ctx(&geo, Dir::Ltr, 100.0, 1);
    s.on_frame(fc(16.0), &c);
    close(s.view().track_x, -0.2, 1e-12);
}

/// UI-513 / AT-T06: reduced motion disables only the scrub — the coupling still moves the strip.
#[test]
fn ui_513_reduced_motion_commits_instantly() {
    let geo = home_geometry();
    let mut s = Strip::new(true);
    s.measure(&home_thumbs(), &ctx(&geo, Dir::Ltr, 0.0, 0));

    let mut c = ctx(&geo, Dir::Ltr, 0.0, 0);
    c.reduced_motion = true;
    let effects = s.select_index(5, NavSource::Thumbnail, &c, fc(0.0));
    assert_eq!(effects.len(), 1);
    assert!(!s.view().scrubbing);

    let after = ctx(&geo, Dir::Ltr, HOME_OFFSETS[5], 5);
    s.on_frame(fc(16.0), &after);
    close(s.view().track_x, -410.0, 1e-9);
    assert!(!s.view().scrubbing);
}

/// UI-505 / UI-509.5: remeasure is suspended during the hold and applied at the release, where the track
/// jumps to the coupled position.
#[test]
fn ui_505_remeasure_is_suspended_then_applied_at_release() {
    let geo = geometry(&[0.0, 100.0, 200.0, 300.0, 400.0]);
    let mut s = Strip::new(true);
    s.measure(&five_thumbs(), &ctx(&geo, Dir::Ltr, 0.0, 0));

    s.select_index(
        4,
        NavSource::Thumbnail,
        &ctx(&geo, Dir::Ltr, 0.0, 0),
        fc(0.0),
    );
    let during = ctx(&geo, Dir::Ltr, 400.0, 4);
    // WAAPI pending start: the scrub becomes ready at the first frame after the click (here at the click time).
    s.on_frame(fc(0.0), &during);
    s.on_frame(fc(100.0), &during);
    let mid = s.view();

    // Bigger thumbs arrive mid-scrub: nothing is applied while the scrub owns the strip.
    let wider = strip(
        320.0,
        &[
            (0.0, 96.0),
            (96.0, 96.0),
            (192.0, 96.0),
            (288.0, 96.0),
            (384.0, 96.0),
        ],
    );
    s.measure(&wider, &during);
    assert_eq!(s.view().pad_start, mid.pad_start);
    assert_eq!(s.view().pad_end, mid.pad_end);
    assert_eq!(s.view().travel_var, mid.travel_var);

    s.on_frame(fc(450.0), &during);
    assert!(!s.view().scrubbing);
    assert_eq!((s.view().pad_start, s.view().pad_end), (112.0, 112.0));
    assert_eq!(s.view().travel_var, -384.0);
    close(s.view().track_x, -384.0, 1e-9);
}

/// UI-514: 0 thumbs → no padding and no travel; 1 thumb → centred by padding, track always at 0.
#[test]
fn ui_514_zero_and_one_thumb() {
    let empty_geo = geometry(&[]);
    let mut empty = Strip::new(true);
    empty.measure(&strip(320.0, &[]), &ctx(&empty_geo, Dir::Ltr, 0.0, 0));
    let v = empty.view();
    assert_eq!((v.pad_start, v.pad_end, v.travel_var), (0.0, 0.0, 0.0));
    assert_eq!(v.track_x, 0.0);

    let one_geo = geometry(&[0.0]);
    let mut one = Strip::new(true);
    one.measure(
        &strip(320.0, &[(0.0, 72.0)]),
        &ctx(&one_geo, Dir::Ltr, 0.0, 0),
    );
    assert_eq!((one.view().pad_start, one.view().pad_end), (124.0, 124.0));
    assert_eq!(one.view().travel_var, -0.0);
    for inline in [0.0, 500.0] {
        let c = ctx(&one_geo, Dir::Ltr, inline, 0);
        one.on_frame(fc(16.0), &c);
        assert_eq!(one.view().track_x, 0.0);
    }
}

/// UI-511: the coupling is computed from the slide snap geometry, so zoom never drifts the strip.
#[test]
fn ui_511_zoom_keeps_the_strip_put() {
    let geo = home_geometry();
    let mut s = Strip::new(true);
    s.measure(&home_thumbs(), &ctx(&geo, Dir::Ltr, HOME_OFFSETS[3], 3));
    let at_rest = s.view().track_x;
    close(at_rest, -246.0, 1e-9);

    let mut zoomed = ctx(&geo, Dir::Ltr, HOME_OFFSETS[3], 3);
    zoomed.zoomed = true;
    for t in [16.0, 32.0, 48.0] {
        s.on_frame(fc(t), &zoomed);
        close(s.view().track_x, at_rest, 1e-9);
    }
    assert!(!s.view().scrubbing);
}

/// UI-504 / AT-T09: a user swipe only couples — `scrubbing` never goes true and the track is the mapping.
#[test]
fn at_t09_swipe_never_scrubs() {
    let geo = home_geometry();
    let mut s = Strip::new(true);
    s.measure(&home_thumbs(), &ctx(&geo, Dir::Ltr, 0.0, 0));

    let mut t = 0.0;
    for inline in [0.0, 100.0, 296.815, 593.63, 900.0, HOME_OFFSETS[3]] {
        t += 16.0;
        let c = ctx(&geo, Dir::Ltr, inline, 0);
        s.on_frame(fc(t), &c);
        assert!(!s.view().scrubbing);
        assert!(!s.wants_frame());
        let expected =
            -82.0 * crate::slides_geometry::slides_scroll_progress_at(inline, &geo) * 13.0;
        close(s.view().track_x, expected, 0.5);
    }
}

/// UI-510: every source routed through `selectIndex` scrubs and reports itself on the commit.
#[test]
fn ui_510_sources_scrub_and_pass_the_source_through() {
    let geo = home_geometry();

    for source in [NavSource::Thumbnail, NavSource::Keyboard, NavSource::Button] {
        let mut s = Strip::new(true);
        s.measure(&home_thumbs(), &ctx(&geo, Dir::Ltr, 0.0, 0));
        let effects = s.select_index(1, source, &ctx(&geo, Dir::Ltr, 0.0, 0), fc(0.0));
        assert_eq!(effects, vec![StripEffect::Commit { index: 1, source }]);
        assert!(s.view().scrubbing);
    }
}

/// UI-510 / UI-514: rapid A→B→A clicks each commit against the previous commitment.
#[test]
fn ui_514_rapid_clicks_commit_synchronously() {
    let geo = geometry(&[0.0, 100.0, 200.0, 300.0, 400.0]);
    let mut s = Strip::new(true);
    s.measure(&five_thumbs(), &ctx(&geo, Dir::Ltr, 0.0, 0));

    let first = s.select_index(
        1,
        NavSource::Thumbnail,
        &ctx(&geo, Dir::Ltr, 0.0, 0),
        fc(0.0),
    );
    assert_eq!(first.len(), 1);
    assert!(s.view().scrubbing);

    // The caller applied the commit; the live track is still pinned at 0, so A→B is a scrub from 0.
    let second = s.select_index(
        0,
        NavSource::Thumbnail,
        &ctx(&geo, Dir::Ltr, 100.0, 1),
        fc(0.0),
    );
    assert_eq!(
        second,
        vec![StripEffect::Commit {
            index: 0,
            source: NavSource::Thumbnail
        }]
    );
    // `|fromX − toX| < 0.5`: no second scrub, just the commit (UI-508).
    assert!(s.view().scrubbing);
    assert_eq!(s.view().track_x, 0.0);
}

/// `scrubOnSelect: false` never arms a scrub; the jump arrives through the coupling.
#[test]
fn ui_508_scrub_on_select_off_commits_only() {
    let geo = home_geometry();
    let mut s = Strip::new(false);
    s.measure(&home_thumbs(), &ctx(&geo, Dir::Ltr, 0.0, 0));

    s.select_index(
        5,
        NavSource::Thumbnail,
        &ctx(&geo, Dir::Ltr, 0.0, 0),
        fc(0.0),
    );
    assert!(!s.view().scrubbing);
    assert!(!s.wants_frame());

    let c = ctx(&geo, Dir::Ltr, HOME_OFFSETS[5], 5);
    s.on_frame(fc(16.0), &c);
    close(s.view().track_x, -410.0, 1e-9);
}

/// UI-501 / ordered thumbs: measurement follows the thumb `index` order, not registration order.
#[test]
fn ui_501_travels_follow_thumb_index_order() {
    let geo = geometry(&[0.0, 100.0, 200.0]);
    let mut s = Strip::new(true);
    let m = StripMeasure {
        root_client_width: 320.0,
        thumbs: vec![
            ThumbBox {
                index: 2,
                left: 96.0,
                width: 40.0,
            },
            ThumbBox {
                index: 0,
                left: 0.0,
                width: 40.0,
            },
            ThumbBox {
                index: 1,
                left: 48.0,
                width: 40.0,
            },
        ],
    };
    s.measure(&m, &ctx(&geo, Dir::Ltr, 200.0, 2));
    assert_eq!(s.view().travel_var, -96.0);
    close(s.view().track_x, -96.0, 1e-12);
}

/// UI-507 / UI-514: the guard compares against the strip's synchronous active index, so a repeat click
/// inside the same dispatch — before the caller applied the commit — is still a no-op; a frame settles
/// the mirror from the caller's state again.
#[test]
fn ui_507_synchronous_active_index_guards_repeat_clicks() {
    let geo = home_geometry();
    let mut s = Strip::new(true);
    s.measure(&home_thumbs(), &ctx(&geo, Dir::Ltr, 0.0, 0));

    assert_eq!(
        s.select_index(
            5,
            NavSource::Thumbnail,
            &ctx(&geo, Dir::Ltr, 0.0, 0),
            fc(0.0)
        )
        .len(),
        1
    );
    // The commit is not applied yet (ctx still reports 0) — the strip remembers 5.
    assert!(
        s.select_index(
            5,
            NavSource::Thumbnail,
            &ctx(&geo, Dir::Ltr, 0.0, 0),
            fc(0.0)
        )
        .is_empty()
    );

    // A frame boundary adopts the caller's index again, so a dropped commit does not wedge the guard.
    let c = ctx(&geo, Dir::Ltr, 0.0, 0);
    s.on_frame(fc(16.0), &c);
    assert_eq!(
        s.select_index(5, NavSource::Thumbnail, &c, fc(16.0)).len(),
        1
    );
}

/// ICR C-STRIP-1: `scrubOnSelect` is a live prop; turning it off makes the next select an instant commit.
#[test]
fn ui_513_scrub_on_select_prop_change_applies_to_the_next_select() {
    let geo = home_geometry();
    let mut s = Strip::new(true);
    let c = ctx(&geo, Dir::Ltr, 0.0, 0);
    s.measure(&home_thumbs(), &c);
    s.on_frame(fc(0.0), &c);
    s.set_scrub_on_select(false);
    assert_eq!(
        s.select_index(5, NavSource::Thumbnail, &c, fc(10.0)).len(),
        1
    );
    assert!(!s.wants_frame());
    assert!(!s.view().scrubbing);
    s.set_scrub_on_select(true);
    s.on_frame(fc(16.0), &ctx(&geo, Dir::Ltr, HOME_OFFSETS[5], 5));
    s.select_index(
        0,
        NavSource::Thumbnail,
        &ctx(&geo, Dir::Ltr, HOME_OFFSETS[5], 5),
        fc(20.0),
    );
    assert!(s.wants_frame());
    assert!(s.view().scrubbing);
}

/// UI-514 / ICR C-STRIP-3: unmounting mid-scrub cancels everything and leaves no residue.
#[test]
fn ui_514_unmount_mid_scrub_leaves_no_residue() {
    let geo = home_geometry();
    let mut s = Strip::new(true);
    let c = ctx(&geo, Dir::Ltr, 0.0, 0);
    s.measure(&home_thumbs(), &c);
    s.on_frame(fc(0.0), &c);
    s.select_index(5, NavSource::Thumbnail, &c, fc(10.0));
    assert!(s.wants_frame());
    s.unmount();
    assert!(!s.wants_frame());
    assert_eq!(s.view(), Strip::new(true).view());
    // The prop survives (it belongs to the consumer, not the component instance).
    s.set_scrub_on_select(false);
    s.unmount();
    s.measure(&home_thumbs(), &c);
    s.on_frame(fc(32.0), &c);
    s.select_index(5, NavSource::Thumbnail, &c, fc(40.0));
    assert!(!s.wants_frame());
}

/// L-COMPARE (`FID-thumb-click-desk`, `UI-110-key-repeat` on ramka.dev): `track.animate()` from a click is
/// pending until the next animation frame, which renders the scrub's first keyframe; the curve runs from that
/// frame's time.
#[test]
fn scrub_holds_its_from_value_on_the_first_frame_after_the_click() {
    let geo = home_geometry();
    let mut s = Strip::new(true);
    s.measure(&home_thumbs(), &ctx(&geo, Dir::Ltr, 0.0, 0));
    s.select_index(
        4,
        NavSource::Thumbnail,
        &ctx(&geo, Dir::Ltr, 0.0, 0),
        fc(50.0),
    );
    let c = ctx(&geo, Dir::Ltr, HOME_OFFSETS[4], 4);
    s.on_frame(fc(66.8), &c);
    close(s.view().track_x, 0.0, 1e-12);
    s.on_frame(fc(66.8 + 45.0), &c);
    close(s.view().track_x, -164.45 * 328.0 / 410.0, 0.5);
}
