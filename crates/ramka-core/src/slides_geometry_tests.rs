//! Tests for `slides_geometry`: ports `L/lightbox-slides-geometry.test.ts` case for case, plus the
//! B.11 appendix table. Spec: GES-101…107, RTL-003, B.11, AT-T01/T02.
use super::*;
use crate::view::SlideBox;

fn grid(client_width: f64, boxes: &[(f64, f64)]) -> SlidesMeasure {
    SlidesMeasure {
        client_width,
        client_height: 720.0,
        scroll_width: boxes
            .iter()
            .map(|(left, width)| left + width)
            .fold(client_width, crate::js::js_max),
        slides: boxes
            .iter()
            .enumerate()
            .map(|(index, (left, width))| SlideBox {
                index,
                left: *left,
                width: *width,
            })
            .collect(),
    }
}

fn measure(client_width: f64, boxes: &[(f64, f64)], dir: Dir) -> SlidesGeometry {
    measure_slides_geometry(&grid(client_width, boxes), dir)
}

fn geometry(offsets: Vec<f64>, base: f64, step: f64) -> SlidesGeometry {
    let count = offsets.len();
    SlidesGeometry {
        offsets,
        base,
        step,
        count,
    }
}

/// GES-101 / B.11: uniform full-width slides measure the same in both directions.
#[test]
fn ges_101_measures_uniform_full_width_slides_in_both_directions() {
    // LTR: slides at 0 / 1000 / 2000.
    let ltr = measure(
        1000.0,
        &[(0.0, 1000.0), (1000.0, 1000.0), (2000.0, 1000.0)],
        Dir::Ltr,
    );
    // RTL (B.11): slide 0 packs against the right edge, later slides run negative.
    let rtl = measure(
        1000.0,
        &[(0.0, 1000.0), (-1000.0, 1000.0), (-2000.0, 1000.0)],
        Dir::Rtl,
    );
    for g in [&ltr, &rtl] {
        assert_eq!(g.count, 3);
        assert_eq!(g.offsets, vec![0.0, 1000.0, 2000.0]);
        assert_eq!(g.base, 0.0);
        assert_eq!(g.step, 1000.0);
        assert!(slides_geometry_is_uniform(g));
    }
    assert!(slides_geometry_equal(&ltr, &rtl));
}

/// GES-101 / B.11: the snug track (400/600/300 with a 20 px gap in a 1000 px scrollport).
#[test]
fn ges_101_measures_variable_width_snug_slides_with_gap() {
    let ltr = measure(
        1000.0,
        &[(0.0, 400.0), (420.0, 600.0), (1040.0, 300.0)],
        Dir::Ltr,
    );
    let rtl = measure(
        1000.0,
        &[(600.0, 400.0), (-20.0, 600.0), (-340.0, 300.0)],
        Dir::Rtl,
    );
    for g in [&ltr, &rtl] {
        assert_eq!(g.offsets, vec![-300.0, 220.0, 690.0]);
        assert_eq!(g.base, -300.0);
        assert_eq!(g.step, 520.0);
        assert_eq!(g.count, 3);
        assert!(!slides_geometry_is_uniform(g));
        assert_eq!(slide_inline_position_for_index(1, g), 220.0);
        assert_eq!(slide_index_from_inline_position(220.0, g), 1);
        assert_eq!(slide_index_from_inline_position(300.0, g), 1);
        assert_eq!(slide_index_from_inline_position(700.0, g), 2);
    }
    assert!(slides_geometry_equal(&ltr, &rtl));
}

/// GES-101 (ltr inset case of the TS suite): the binding already subtracted the scroller's
/// `offsetLeft` (L/lightbox-slides-geometry.ts:26-39), so the scrollport sits at x = 0 in the track.
#[test]
fn ges_101_uses_track_relative_lefts() {
    let g = measure(
        468.0,
        &[(0.0, 468.0), (468.0, 468.0), (936.0, 468.0)],
        Dir::Ltr,
    );
    assert_eq!(g.offsets, vec![0.0, 468.0, 936.0]);
    assert_eq!(g.base, 0.0);
    assert_eq!(g.step, 468.0);
    assert_eq!(slide_index_from_inline_position(0.0, &g), 0);
    assert_eq!(slide_index_from_inline_position(200.0, &g), 0);
    assert_eq!(slide_index_from_inline_position(468.0, &g), 1);
    assert_eq!(slide_index_from_inline_position(936.0, &g), 2);
}

/// GES-101 (C11): `clientWidth || 1` feeds the empty step, the RTL reference width and the slide
/// width fallback even at 0.
#[test]
fn ges_101_zero_client_width_is_one() {
    // One collapsed slide in a 0-wide RTL scrollport: client width 1, reference width 1.
    let g = measure(0.0, &[(0.0, 0.0)], Dir::Rtl);
    assert_eq!(g.offsets, vec![0.0]);
    assert_eq!(g.base, 0.0);
    assert_eq!(g.step, 1.0);
    assert_eq!(g.count, 1);
}

/// GES-101: an empty track reports `step = clientWidth || 1` and no offsets.
#[test]
fn ges_101_empty_track_uses_client_width_or_one() {
    let g = measure(1000.0, &[], Dir::Ltr);
    assert_eq!(g.offsets, Vec::<f64>::new());
    assert_eq!(g.base, 0.0);
    assert_eq!(g.step, 1000.0);
    assert_eq!(g.count, 0);

    let zero = measure(0.0, &[], Dir::Rtl);
    assert_eq!(zero.step, 1.0);
}

/// GES-101 (C11): `offsetWidth || clientWidth` — a collapsed slide box measures scrollport-wide.
#[test]
fn ges_101_zero_slide_width_falls_back_to_client_width() {
    let g = measure(1000.0, &[(0.0, 0.0), (1000.0, 0.0)], Dir::Ltr);
    assert_eq!(g.offsets, vec![0.0, 1000.0]);
    assert_eq!(g.step, 1000.0);
}

/// GES-101: `step = rawStep > 0 ? rawStep : clientWidth`.
#[test]
fn ges_101_non_positive_step_falls_back_to_client_width() {
    // Equal snap offsets (raw step 0).
    let flat = measure(1000.0, &[(0.0, 1000.0), (0.0, 1000.0)], Dir::Ltr);
    assert_eq!(flat.offsets, vec![0.0, 0.0]);
    assert_eq!(flat.step, 1000.0);
    // Offsets running backwards (raw step −1000).
    let backwards = measure(1000.0, &[(1000.0, 1000.0), (0.0, 1000.0)], Dir::Ltr);
    assert_eq!(backwards.offsets, vec![1000.0, 0.0]);
    assert_eq!(backwards.step, 1000.0);
}

/// GES-102: exact equality of base, step, count, offsets length and every offset.
#[test]
fn ges_102_geometry_equal() {
    let base = geometry(vec![0.0, 100.0, 400.0], 0.0, 100.0);
    assert!(slides_geometry_equal(
        &base,
        &geometry(vec![0.0, 100.0, 400.0], 0.0, 100.0)
    ));
    assert!(!slides_geometry_equal(
        &base,
        &geometry(vec![0.0, 100.0, 401.0], 0.0, 100.0)
    ));
    assert!(!slides_geometry_equal(
        &base,
        &geometry(vec![0.0, 100.0], 0.0, 100.0)
    ));
    assert!(!slides_geometry_equal(
        &base,
        &geometry(vec![0.0, 100.0, 400.0], 0.0, 100.000_000_1)
    ));
    // Same count, shorter offsets vec: the length clause alone rejects it.
    let short = SlidesGeometry {
        offsets: vec![0.0, 100.0],
        base: 0.0,
        step: 100.0,
        count: 3,
    };
    assert!(!slides_geometry_equal(&base, &short));
    // Equality is exact, and -0 equals +0 as in JS (`===`).
    assert!(slides_geometry_equal(
        &geometry(vec![-0.0, 100.0, 400.0], 0.0, 100.0),
        &geometry(vec![0.0, 100.0, 400.0], 0.0, 100.0)
    ));
}

/// GES-102 / B.11: uniformity uses a strict 1 px band and is trivially true for short or
/// offset-less geometries.
#[test]
fn ges_102_geometry_is_uniform() {
    assert!(slides_geometry_is_uniform(&geometry(
        vec![0.0, 1000.0, 2000.9],
        0.0,
        1000.0
    )));
    assert!(!slides_geometry_is_uniform(&geometry(
        vec![0.0, 1000.0, 2001.0],
        0.0,
        1000.0
    )));
    // count < 2.
    assert!(slides_geometry_is_uniform(&geometry(
        vec![42.0],
        42.0,
        100.0
    )));
    assert!(slides_geometry_is_uniform(&SlidesGeometry::default()));
    // offsets.length != count (legacy / virtual geometry).
    let legacy = SlidesGeometry {
        offsets: Vec::new(),
        base: 0.0,
        step: 100.0,
        count: 5,
    };
    assert!(slides_geometry_is_uniform(&legacy));
}

/// GES-105 / B.11: `positionForIndex` clamps the index into the measured range.
#[test]
fn ges_105_position_for_index_clamps() {
    let g = geometry(vec![-300.0, 220.0, 690.0], -300.0, 520.0);
    let cases = [
        (-1, -300.0),
        (0, -300.0),
        (1, 220.0),
        (2, 690.0),
        (5, 690.0),
    ];
    for (index, expected) in cases {
        assert_eq!(
            slide_inline_position_for_index(index, &g),
            expected,
            "i={index}"
        );
    }
}

/// GES-105: `offsets[i] ?? base + i·step` and the empty-count early return.
#[test]
fn ges_105_position_for_index_falls_back_without_offsets() {
    let legacy = SlidesGeometry {
        offsets: Vec::new(),
        base: 10.0,
        step: 100.0,
        count: 3,
    };
    assert_eq!(slide_inline_position_for_index(0, &legacy), 10.0);
    assert_eq!(slide_inline_position_for_index(2, &legacy), 210.0);
    assert_eq!(slide_inline_position_for_index(9, &legacy), 210.0);
    assert_eq!(
        slide_inline_position_for_index(1, &SlidesGeometry::default()),
        0.0
    );
}

/// GES-106 / B.11: the uniform fast path flips exactly at `base + (i + 0.5)·step`.
#[test]
fn ges_106_index_from_position_uniform_boundaries() {
    let g = geometry(vec![0.0, 1000.0, 2000.0], 0.0, 1000.0);
    let cases = [
        (-600.0, 0),
        (0.0, 0),
        (499.0, 0),
        (500.0, 1),
        (500.000_1, 1),
        (1400.0, 1),
        (1500.0, 2),
        (1600.0, 2),
        (2600.0, 2),
    ];
    for (inline, expected) in cases {
        assert_eq!(
            slide_index_from_inline_position(inline, &g),
            expected,
            "p={inline}"
        );
    }
}

/// GES-106 / B.11: variable widths use `argmin |p − offsets[i]|` with ties to the lower index.
#[test]
fn ges_106_index_from_position_variable_widths() {
    let g = geometry(vec![-300.0, 220.0, 690.0], -300.0, 520.0);
    let cases = [
        (-300.0, 0),
        (-40.0, 0), // exact midpoint → lower index
        (-39.0, 1),
        (220.0, 1),
        (300.0, 1),
        (455.0, 1), // exact midpoint 220↔690 → lower index
        (456.0, 2),
        (700.0, 2),
    ];
    for (inline, expected) in cases {
        assert_eq!(
            slide_index_from_inline_position(inline, &g),
            expected,
            "p={inline}"
        );
    }
}

/// GES-106: `count <= 1` short-circuits and the offset-less geometry takes the uniform path.
#[test]
fn ges_106_index_from_position_legacy_and_short_tracks() {
    let single = geometry(vec![42.0], 42.0, 100.0);
    assert_eq!(slide_index_from_inline_position(999.0, &single), 0);
    assert_eq!(
        slide_index_from_inline_position(999.0, &SlidesGeometry::default()),
        0
    );

    let legacy = SlidesGeometry {
        offsets: Vec::new(),
        base: 0.0,
        step: 100.0,
        count: 5,
    };
    assert_eq!(slide_index_from_inline_position(250.0, &legacy), 3);
    assert_eq!(slide_index_from_inline_position(-50.0, &legacy), 0);
    assert_eq!(slide_index_from_inline_position(1000.0, &legacy), 4);
}

/// GES-106 / B.11 (DOM suite): a uniform track of width W maps `scrollLeft` 1.6W / 1.4W to 2 / 1.
#[test]
fn ges_106_dom_scroll_left_rounds_to_index() {
    let width = 100.0;
    let g = geometry(vec![0.0, width, 2.0 * width], 0.0, width);
    assert_eq!(slide_index_from_inline_position(1.6 * width, &g), 2);
    assert_eq!(slide_index_from_inline_position(1.4 * width, &g), 1);
}

/// GES-107: index-linear progress across per-slide snap offsets, clamped outside the range.
#[test]
fn ges_107_scroll_progress_piecewise() {
    let g = geometry(vec![0.0, 100.0, 400.0], 0.0, 100.0);
    let cases = [
        (0.0, 0.0),
        (50.0, 0.25),
        (100.0, 0.5),
        (250.0, 0.75),
        (400.0, 1.0),
        (-50.0, 0.0),
        (500.0, 1.0),
    ];
    for (inline, expected) in cases {
        let got = slides_scroll_progress_at(inline, &g);
        assert!(
            (got - expected).abs() < 1e-12,
            "p={inline}: {got} vs {expected}"
        );
    }
}

/// GES-107: the legacy (offset-less) branch and the `count <= 1` early return.
#[test]
fn ges_107_scroll_progress_legacy() {
    let legacy = SlidesGeometry {
        offsets: Vec::new(),
        base: 0.0,
        step: 100.0,
        count: 5,
    };
    assert_eq!(slides_scroll_progress_at(200.0, &legacy), 0.5);
    assert_eq!(slides_scroll_progress_at(-1.0, &legacy), 0.0);
    assert_eq!(slides_scroll_progress_at(500.0, &legacy), 1.0);
    // logicalMax <= 0.
    let flat = SlidesGeometry {
        offsets: Vec::new(),
        base: 0.0,
        step: 100.0,
        count: 1,
    };
    assert_eq!(slides_scroll_progress_at(200.0, &flat), 0.0);
    assert_eq!(
        slides_scroll_progress_at(200.0, &SlidesGeometry::default()),
        0.0
    );
}

/// GES-107: duplicate snap offsets — the earlier segment claims `inline == b`, and the final
/// equality hits the `inline >= last` early return, so the `(b − a) || 1` denominator is defensive.
#[test]
fn ges_107_scroll_progress_duplicate_offsets() {
    let g = SlidesGeometry {
        offsets: vec![0.0, 100.0, 100.0],
        base: 0.0,
        step: 100.0,
        count: 3,
    };
    assert_eq!(slides_scroll_progress_at(50.0, &g), 0.25);
    assert_eq!(slides_scroll_progress_at(100.0, &g), 1.0);
    let four = SlidesGeometry {
        offsets: vec![0.0, 100.0, 100.0, 200.0],
        base: 0.0,
        step: 100.0,
        count: 4,
    };
    // `inline == offsets[1]` is swallowed by the segment that starts at 0.
    assert!((slides_scroll_progress_at(100.0, &four) - 1.0 / 3.0).abs() < 1e-12);
}

/// GES-104: `pmax = max(0, scrollWidth − clientWidth)`.
#[test]
fn ges_104_slides_pmax() {
    let mut m = grid(1000.0, &[]);
    m.scroll_width = 1768.0;
    assert_eq!(slides_pmax(&m), 768.0);
    m.scroll_width = 1000.0;
    assert_eq!(slides_pmax(&m), 0.0);
    m.scroll_width = 900.0;
    assert_eq!(slides_pmax(&m), 0.0);
}

/// AT-T01/T02 (measurement half): the snug F-HOME desktop track of UI-630 — 510-high cards,
/// 20 px gaps, leading spacer 428.75 — measures offsets 0 / 593.63 / 1449.34 in the 1280 px scrollport.
#[test]
fn at_t01_t02_snug_demo_offsets() {
    let g = measure(
        1280.0,
        &[(448.75, 382.5), (851.25, 764.76), (1636.01, 906.67)],
        Dir::Ltr,
    );
    assert!((g.offsets[0] - 0.0).abs() < 1e-9);
    assert!((g.offsets[1] - 593.63).abs() < 0.01);
    assert!((g.offsets[2] - 1449.34).abs() < 0.01);
    assert_eq!(g.base, g.offsets[0]);
    assert!(!slides_geometry_is_uniform(&g));
}
