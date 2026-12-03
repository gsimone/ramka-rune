//! Tests for `strip_geometry`: ramka has no `lightbox-thumbnail-strip-geometry.test.ts`; the vectors are the
//! geometry cases of `L/lightbox-thumbnail-strip.test.tsx` (travels, midline padding, RTL) and SPEC-ui
//! UI-501…504, UI-512, UI-514, AT-T01/T02.
use super::*;
use crate::view::ThumbBox;

fn strip(boxes: &[(f64, f64)]) -> StripMeasure {
    StripMeasure {
        root_client_width: 0.0,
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

fn measure(boxes: &[(f64, f64)], dir: Dir) -> ThumbTravels {
    measure_thumb_travels(&strip(boxes), dir)
}

/// The TS fixture: 40 px thumbs, 8 px flex gap (`THUMB` / `THUMB_GAP`), track 232 wide.
const FIVE_LTR: [(f64, f64); 5] = [
    (0.0, 40.0),
    (48.0, 40.0),
    (96.0, 40.0),
    (144.0, 40.0),
    (192.0, 40.0),
];
/// RTL packs thumb 0 against the right edge and walks left (L/lightbox-thumbnail-strip.test.tsx:82-104).
const FIVE_RTL: [(f64, f64); 5] = [
    (192.0, 40.0),
    (144.0, 40.0),
    (96.0, 40.0),
    (48.0, 40.0),
    (0.0, 40.0),
];

/// UI-501: travels are inline distances from thumb 0's centre, identical in both directions.
#[test]
fn ui_501_measures_uniform_thumb_travels_in_both_directions() {
    for dir in [Dir::Ltr, Dir::Rtl] {
        let boxes: &[(f64, f64)] = if dir == Dir::Ltr {
            &FIVE_LTR
        } else {
            &FIVE_RTL
        };
        let t = measure(boxes, dir);
        assert_eq!(t.travels, vec![0.0, 48.0, 96.0, 144.0, 192.0]);
        assert_eq!(t.widths, vec![40.0, 40.0, 40.0, 40.0, 40.0]);
        assert!(thumb_travels_are_uniform(&t.travels));
    }
}

/// UI-501 (TS suite): landscape / portrait / landscape thumbs keep unequal strides between centres.
#[test]
fn ui_501_measures_variable_width_thumb_travels() {
    // Track 216 wide: lefts 0 / 88 / 136, widths 80 / 40 / 80 → centres 40 / 108 / 176.
    let ltr = measure(&[(0.0, 80.0), (88.0, 40.0), (136.0, 80.0)], Dir::Ltr);
    assert_eq!(ltr.travels, vec![0.0, 68.0, 136.0]);
    assert_eq!(ltr.widths, vec![80.0, 40.0, 80.0]);
    // Uniformity only looks at the 0→1 step: 136 == 2 × 68, so this track reads as uniform even
    // though the widths differ (L/lightbox-thumbnail-strip-geometry.ts:79-84).
    assert!(thumb_travels_are_uniform(&ltr.travels));

    // Same track laid out RTL: cursor 216 → lefts 136 / 88 / 0 (each step −width, −gap).
    let rtl = measure(&[(136.0, 80.0), (88.0, 40.0), (0.0, 80.0)], Dir::Rtl);
    assert_eq!(rtl.travels, vec![0.0, 68.0, 136.0]);
    assert!(thumb_travels_equal(&ltr.travels, &rtl.travels));
}

/// UI-501 / UI-514: one thumb sits on the midline with zero travel; no thumbs means empty.
#[test]
fn ui_501_514_single_and_empty_strips() {
    let one = measure(&[(12.0, 72.0)], Dir::Ltr);
    assert_eq!(one.travels, vec![0.0]);
    assert_eq!(one.widths, vec![72.0]);
    assert_eq!(track_translate_x(one.travels[0], Dir::Ltr), -0.0);

    for dir in [Dir::Ltr, Dir::Rtl] {
        let empty = measure(&[], dir);
        assert!(empty.travels.is_empty());
        assert!(empty.widths.is_empty());
        assert!(thumb_travels_are_uniform(&empty.travels));
    }
}

/// UI-501: `thumb.offsetWidth || 0` — a collapsed layout box contributes width 0.
#[test]
fn ui_501_zero_thumb_width_measures_zero() {
    let t = measure(&[(0.0, 40.0), (48.0, 0.0)], Dir::Ltr);
    assert_eq!(t.widths, vec![40.0, 0.0]);
    // Centres 20 and 48 → travel 28.
    assert_eq!(t.travels, vec![0.0, 28.0]);
}

/// UI-501: with every layout width 0 the TS rect fallback degenerates to the layout centres
/// (`rect.width` 0 → `offsetLeft`), exactly what this port's layout path computes.
#[test]
fn ui_501_collapsed_layout_boxes_degenerate_to_layout_centres() {
    let t = measure(&[(0.0, 0.0), (50.0, 0.0)], Dir::Ltr);
    assert_eq!(t.widths, vec![0.0, 0.0]);
    assert_eq!(t.travels, vec![0.0, 50.0]);
    assert!(thumb_travels_are_uniform(&t.travels));
}

/// UI-501 / UI-504: piecewise-linear travel for index-linear progress, clamped to [0, 1].
#[test]
fn ui_501_thumb_travel_at_progress_piecewise() {
    let travels = [0.0, 48.0, 96.0, 144.0, 192.0];
    let cases = [
        (0.0, 0.0),
        (0.25, 48.0),
        (0.5, 96.0),
        (0.6, 115.2),
        (1.0, 192.0),
        (-1.0, 0.0),
        (2.0, 192.0),
    ];
    for (progress, expected) in cases {
        let got = thumb_travel_at_progress(&travels, progress);
        assert!(
            (got - expected).abs() < 1e-12,
            "p={progress}: {got} vs {expected}"
        );
    }

    // Variable strides interpolate between their own stops.
    let variable = [0.0, 68.0, 136.0];
    assert!((thumb_travel_at_progress(&variable, 0.25) - 34.0).abs() < 1e-12);
    assert!((thumb_travel_at_progress(&variable, 0.75) - 102.0).abs() < 1e-12);
    // One thumb / no thumbs.
    assert_eq!(thumb_travel_at_progress(&[7.5], 0.8), 7.5);
    assert_eq!(thumb_travel_at_progress(&[], 0.5), 0.0);
}

/// UI-501: uniformity uses a strict 1 px band and treats non-positive or short lists as uniform.
#[test]
fn ui_501_thumb_travels_are_uniform() {
    assert!(thumb_travels_are_uniform(&[0.0, 48.0, 96.0]));
    assert!(thumb_travels_are_uniform(&[0.0, 48.0, 96.9]));
    assert!(!thumb_travels_are_uniform(&[0.0, 48.0, 97.0]));
    assert!(thumb_travels_are_uniform(&[]));
    assert!(thumb_travels_are_uniform(&[12.0]));
    // `step <= 0` → uniform by construction.
    assert!(thumb_travels_are_uniform(&[0.0, 0.0, 0.0]));
    assert!(thumb_travels_are_uniform(&[0.0, -48.0, -96.0]));
}

/// UI-505: remeasure compares travels with a 0.5 px threshold.
#[test]
fn ui_505_thumb_travels_equal() {
    assert!(thumb_travels_equal(&[0.0, 48.0, 96.0], &[0.0, 48.0, 96.0]));
    // Exactly 0.5 px is still equal (the test is `> 0.5`).
    assert!(thumb_travels_equal(&[0.0, 48.0], &[0.0, 48.5]));
    assert!(!thumb_travels_equal(&[0.0, 48.0], &[0.0, 48.500_001]));
    assert!(!thumb_travels_equal(&[0.0, 48.0], &[0.0]));
}

/// UI-503 / UI-512: the track translate is `−travel·sign`; RTL flips the sign only.
#[test]
fn ui_503_512_track_translate_x() {
    let t = measure(&FIVE_LTR, Dir::Ltr);
    let end = t.travels[t.travels.len() - 1];
    assert_eq!(end, 192.0);
    assert_eq!(track_translate_x(end, Dir::Ltr), -192.0);
    assert_eq!(track_translate_x(end, Dir::Rtl), 192.0);
    // RTL's own measurement yields the same travel, opposite translation.
    let rtl = measure(&FIVE_RTL, Dir::Rtl);
    let rtl_end = rtl.travels[rtl.travels.len() - 1];
    assert_eq!(rtl_end, 192.0);
    assert_eq!(track_translate_x(rtl_end, Dir::Rtl), 192.0);
    // Rest positions.
    assert_eq!(track_translate_x(0.0, Dir::Rtl), 0.0);
}

/// UI-502 / AT-T01: asymmetric midline padding from the first and last thumb widths.
#[test]
fn ui_502_midline_padding() {
    // TS suite: root 320, 40 px thumbs → 140/140.
    assert_eq!(
        midline_padding(320.0, &[40.0, 40.0, 40.0]),
        Some((140.0, 140.0))
    );
    // TS suite: 80 / 40 / 80 → 120/120.
    assert_eq!(
        midline_padding(320.0, &[80.0, 40.0, 80.0]),
        Some((120.0, 120.0))
    );
    // One thumb pads both ends.
    assert_eq!(midline_padding(320.0, &[40.0]), Some((140.0, 140.0)));
    // Last-width asymmetry.
    assert_eq!(midline_padding(320.0, &[40.0, 0.0]), Some((140.0, 160.0)));
    // No thumbs: first width 0 → padding left untouched.
    assert_eq!(midline_padding(320.0, &[]), None);
    // `firstWidth > 0` gate.
    assert_eq!(midline_padding(320.0, &[0.0, 40.0]), None);
    // `max(0, …)`: a scrollport narrower than the thumb pads zero.
    assert_eq!(midline_padding(0.0, &[40.0]), Some((0.0, 0.0)));

    // AT-T01 (UI-630): F-HOME 1280 strip root x 12–1268 → inner width 1256, 72 px thumbs →
    // 592/592; 412 root x 12–400 → inner width 388 → 158/158.
    assert_eq!(midline_padding(1256.0, &[72.0]), Some((592.0, 592.0)));
    assert_eq!(midline_padding(388.0, &[72.0]), Some((158.0, 158.0)));
}

/// AT-T02: the whole coupling chain — Slides progress → thumb travel → physical track x — on the
/// F-HOME desktop track (UI-630 offsets, 72 px thumbs with a 10 px gap → 82 px travel steps).
#[test]
fn at_t02_coupling_at_rest_and_mid_scroll() {
    use crate::slides_geometry::{SlidesGeometry, slides_scroll_progress_at};

    let geometry = SlidesGeometry {
        offsets: vec![0.0, 593.63, 1449.34],
        base: 0.0,
        step: 593.63,
        count: 3,
    };
    let travels = [0.0, 82.0, 164.0];

    // Halfway o0 → o1: index-linear progress 0.25 → travel 41 → track_x −41.
    let half = slides_scroll_progress_at(296.815, &geometry);
    assert!((half - 0.25).abs() < 1e-12);
    let x = track_translate_x(thumb_travel_at_progress(&travels, half), Dir::Ltr);
    assert!((x - (-41.0)).abs() < 1e-9, "x={x}");

    // At o1 = 593.63: progress 0.5 → travel 82 → track_x −82.
    let at1 = slides_scroll_progress_at(593.63, &geometry);
    let x1 = track_translate_x(thumb_travel_at_progress(&travels, at1), Dir::Ltr);
    assert!((x1 - (-82.0)).abs() < 1e-9, "x={x1}");

    // Rubber-banding past o0 clamps to progress 0 → track_x 0.
    let past = slides_scroll_progress_at(-12.0, &geometry);
    let x0 = track_translate_x(thumb_travel_at_progress(&travels, past), Dir::Ltr);
    assert_eq!(x0, 0.0);

    // RTL mirrors the sign only (UI-512).
    assert!((track_translate_x(82.0, Dir::Rtl) - 82.0).abs() < 1e-12);
}
