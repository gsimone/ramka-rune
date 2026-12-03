//! Tests for `pull_math`: ramka's `gesture-math.test.ts` pull blocks, `lightbox.test.tsx` pull case and the
//! GES Appendix B.10 vectors (GES-803, 805, 807, 809a; Appendix C7/C8 corrections applied).
use super::*;
use crate::types::Axis;

/// Relative tolerance 1e-9 (abs 1e-9 near 0), PLAN §1.1 rule 9.
fn close(actual: f64, expected: f64) -> bool {
    let diff = (actual - expected).abs();
    diff <= 1e-9 || diff <= 1e-9 * expected.abs().max(actual.abs())
}

fn assert_close(actual: f64, expected: f64, what: &str) {
    assert!(
        close(actual, expected),
        "{what}: expected {expected}, got {actual} (diff {})",
        (actual - expected).abs()
    );
}

fn assert_stops(actual: &[f64], expected: &[f64]) {
    assert_eq!(actual.len(), expected.len(), "stop count");
    for (i, (a, e)) in actual.iter().zip(expected.iter()).enumerate() {
        assert_close(*a, *e, &format!("stop {i}"));
    }
}

fn transform_close(a: PullTransform, e: PullTransform) {
    assert_close(a.x, e.x, "x");
    assert_close(a.y, e.y, "y");
    assert_close(a.scale, e.scale, "scale");
    assert_close(a.progress, e.progress, "progress");
}

// ---------------------------------------------------------------------------
// GES Appendix B.10 — computePullTransform(dx, dy, 100, 0.85)
// ---------------------------------------------------------------------------

#[test]
fn ges_b10_compute_pull_transform_table() {
    let cases: &[(f64, f64, [f64; 4])] = &[
        (0.0, 0.0, [0.0, 0.0, 1.0, 0.0]),
        (0.0, 5.0, [0.0, 4.897265147, 0.9925, 0.05]),
        (0.0, 50.0, [0.0, 40.89112438, 0.925, 0.5]),
        (0.0, 100.0, [0.0, 67.84821498, 0.85, 1.0]),
        (0.0, 300.0, [0.0, 110.1498002, 0.85, 1.0]), // C7: y(500) is 118.1395376
        (0.0, 500.0, [0.0, 118.1395376, 0.85, 1.0]),
        (0.0, 100000.0, [0.0, 120.0, 0.85, 1.0]),
        (0.0, -40.0, [0.0, -34.01624273, 0.94, 0.4]),
        (30.0, 60.0, [18.81741403, 47.21632083, 0.91, 0.6]),
        (100000.0, 60.0, [50.0, 47.21632083, 0.91, 0.6]),
        (-100000.0, 60.0, [-50.0, 47.21632083, 0.91, 0.6]),
        (10.0, -40.0, [7.820184886, -34.01624273, 0.94, 0.4]),
        (0.0, 6.0, [0.0, 5.85246906, 0.991, 0.06]),
        (20.0, 0.0, [16.4839977, 0.0, 1.0, 0.0]),
        (-15.0, -120.0, [-8.636996841, -75.85446706, 0.85, 1.0]),
    ];
    for &(dx, dy, [x, y, scale, progress]) in cases {
        let t = compute_pull_transform(dx, dy, 100.0, 0.85);
        transform_close(
            t,
            PullTransform {
                x,
                y,
                scale,
                progress,
            },
        );
    }
}

// ---------------------------------------------------------------------------
// Pull-to-dismiss unit tests (L/gesture-math.test.ts:114-181)
// ---------------------------------------------------------------------------

#[test]
fn ges_807_is_identity_at_the_origin() {
    let t = compute_pull_transform(0.0, 0.0, 100.0, 0.85);
    assert_eq!(t.x, 0.0);
    assert_eq!(t.y, 0.0);
    assert_eq!(t.scale, 1.0);
    assert_eq!(t.progress, 0.0);
}

#[test]
fn ges_807_moves_nearly_one_to_one_for_small_drags() {
    let t = compute_pull_transform(0.0, 5.0, 100.0, 0.85);
    // Damping is asymptotic, so at 5px it's very close to 5 but slightly less.
    assert!(t.y > 4.5, "{}", t.y);
    assert!(t.y < 5.0, "{}", t.y);
}

#[test]
fn ges_807_never_lets_damped_travel_exceed_the_ceiling() {
    let ceiling = 100.0 * PULL_DAMP_TRAVEL_RATIO;
    // A finite drag stays strictly under the ceiling...
    assert!(compute_pull_transform(0.0, 500.0, 100.0, 0.85).y.abs() < ceiling);
    // ...and an extreme drag saturates at (but never past) it.
    let saturated = compute_pull_transform(0.0, 100000.0, 100.0, 0.85);
    assert!(saturated.y.abs() <= ceiling);
    assert!(saturated.y.abs() > ceiling * 0.99);
}

#[test]
fn ges_807_preserves_the_vertical_sign() {
    assert!(compute_pull_transform(0.0, 40.0, 100.0, 0.85).y > 0.0);
    assert!(compute_pull_transform(0.0, -40.0, 100.0, 0.85).y < 0.0);
}

#[test]
fn ges_807_damps_horizontal_travel_toward_its_own_asymptotic_leash() {
    let t = compute_pull_transform(30.0, 60.0, 100.0, 0.85);
    // Same construction as Y: asymptotic toward the X ceiling, with the
    // Y-coupled damping factor as the near-origin slope.
    let damp_factor = t.y / 60.0;
    let leash = 100.0 * PULL_DAMP_X_TRAVEL_RATIO;
    assert_close(
        t.x,
        leash * (1.0 - (-(30.0 * damp_factor) / leash).exp()),
        "x asymptotic",
    );
    // Small drags stay just under the old proportional slope...
    assert!(t.x < 30.0 * damp_factor);
    assert!(t.x > 30.0 * damp_factor * 0.75);
    // ...and no amount of sideways input passes the leash.
    let flick = compute_pull_transform(100000.0, 60.0, 100.0, 0.85);
    assert!(flick.x <= leash);
    assert!(flick.x > leash * 0.99);
    assert!(compute_pull_transform(-100000.0, 60.0, 100.0, 0.85).x < 0.0);
}

#[test]
fn ges_807_lightbox_case_leashes_x_to_its_own_asymptotic_ceiling() {
    // L/lightbox.test.tsx:7855-7873
    let small = compute_pull_transform(10.0, -40.0, 100.0, 0.85);
    assert!(small.x.abs() > 7.0);
    assert!(small.x.abs() < 9.0);

    let flick = compute_pull_transform(5000.0, -40.0, 100.0, 0.85);
    assert!(flick.x > 45.0);
    assert!(flick.x <= 50.0);

    let flick_left = compute_pull_transform(-5000.0, -40.0, 100.0, 0.85);
    assert!(flick_left.x < -45.0);
    assert!(flick_left.x >= -50.0);
}

#[test]
fn ges_807_clamps_progress_and_scale_at_the_threshold() {
    let at_threshold = compute_pull_transform(0.0, 100.0, 100.0, 0.85);
    assert_eq!(at_threshold.progress, 1.0);
    assert_close(at_threshold.scale, 0.85, "scale at threshold");

    let past = compute_pull_transform(0.0, 300.0, 100.0, 0.85);
    assert_eq!(past.progress, 1.0);
    assert_close(past.scale, 0.85, "scale past threshold");
}

#[test]
fn ges_807_scales_progress_and_scale_linearly_below_the_threshold() {
    let half = compute_pull_transform(0.0, 50.0, 100.0, 0.85);
    assert_close(half.progress, 0.5, "progress");
    assert_close(half.scale, 1.0 - 0.5 * (1.0 - 0.85), "scale");
}

// ---------------------------------------------------------------------------
// GES Appendix B.10 — computePullVelocity
// ---------------------------------------------------------------------------

#[test]
fn ges_b10_compute_pull_velocity_table() {
    assert_eq!(compute_pull_velocity(&[]), 0.0);
    assert_eq!(
        compute_pull_velocity(&[PullSample { y: 10.0, t: 5.0 }]),
        0.0
    );
    assert_eq!(
        compute_pull_velocity(&[
            PullSample { y: 0.0, t: 100.0 },
            PullSample { y: 50.0, t: 100.0 },
        ]),
        0.0
    );
    assert_eq!(
        compute_pull_velocity(&[
            PullSample { y: 0.0, t: 0.0 },
            PullSample { y: 20.0, t: 50.0 },
            PullSample { y: 100.0, t: 200.0 },
        ]),
        500.0
    );
    assert_eq!(
        compute_pull_velocity(&[
            PullSample { y: 100.0, t: 0.0 },
            PullSample { y: 0.0, t: 100.0 },
        ]),
        -1000.0
    );
}

// ---------------------------------------------------------------------------
// GES Appendix B.10 — resolveDragAxis / shouldDismissPull / wheelAxis
// ---------------------------------------------------------------------------

#[test]
fn ges_b10_resolve_drag_axis_table() {
    let cases: &[(f64, f64, f64, Axis)] = &[
        (3.0, 3.0, 6.0, Axis::None),
        (2.0, 40.0, 6.0, Axis::Vertical),
        (40.0, 2.0, 6.0, Axis::Horizontal),
        (30.0, 30.0, 6.0, Axis::Vertical),
        (4.24, 4.24, 6.0, Axis::None),
        (4.25, 4.25, 6.0, Axis::Vertical),
        (0.0, 6.0, 6.0, Axis::Vertical),
        (-6.0, 0.0, 6.0, Axis::Horizontal),
        (5.99, 0.0, 6.0, Axis::None),
    ];
    for &(dx, dy, lock, expected) in cases {
        assert_eq!(
            resolve_drag_axis(dx, dy, lock),
            expected,
            "resolveDragAxis({dx}, {dy}, {lock})"
        );
    }
}

#[test]
fn ges_b10_should_dismiss_pull_table() {
    let cases: &[(f64, f64, bool)] = &[
        (120.0, 0.0, true),
        (-120.0, 0.0, true),
        (30.0, 100.0, false),
        (30.0, 600.0, true),
        (-30.0, -600.0, true),
        (30.0, -600.0, false),
        (100.0, 0.0, true),
        (99.9, 399.9, false),
        (10.0, 400.0, true),
        (0.0, 1000.0, false),
    ];
    for &(dy, v, expected) in cases {
        assert_eq!(
            should_dismiss_pull(dy, v, 100.0, 400.0),
            expected,
            "shouldDismissPull({dy}, {v}, 100, 400)"
        );
    }
}

#[test]
fn ges_b10_wheel_axis_table() {
    assert_eq!(wheel_axis(10.0, 3.0), Axis::Horizontal);
    assert_eq!(wheel_axis(3.0, 10.0), Axis::Vertical);
    assert_eq!(wheel_axis(7.0, 7.0), Axis::Vertical);
    assert_eq!(wheel_axis(0.0, 0.0), Axis::None);
    assert_eq!(wheel_axis(-5.0, 4.0), Axis::Horizontal);
}

// ---------------------------------------------------------------------------
// GES Appendix B.10 — springEasingLinear(vn, 1, 7.5): the pull snap-back easing
// ---------------------------------------------------------------------------

const STOPS_SETTLE_7_5_VN_0: [f64; 40] = [
    0.0, 0.0163, 0.0575, 0.1144, 0.1802, 0.2501, 0.3206, 0.3894, 0.455, 0.5162, 0.5728, 0.6243,
    0.6709, 0.7127, 0.7499, 0.7829, 0.8121, 0.8376, 0.86, 0.8795, 0.8965, 0.9112, 0.9239, 0.9349,
    0.9444, 0.9526, 0.9596, 0.9656, 0.9707, 0.9751, 0.9789, 0.9821, 0.9848, 0.9871, 0.9891, 0.9908,
    0.9922, 0.9934, 0.9944, 1.0,
];

const STOPS_SETTLE_7_5_VN_1_2: [f64; 40] = [
    0.0, -0.0091, 0.0156, 0.0625, 0.1232, 0.1913, 0.2624, 0.3334, 0.4021, 0.4672, 0.5278, 0.5835,
    0.6342, 0.6799, 0.7208, 0.7572, 0.7894, 0.8177, 0.8426, 0.8644, 0.8833, 0.8998, 0.9141, 0.9264,
    0.9371, 0.9463, 0.9542, 0.961, 0.9668, 0.9717, 0.976, 0.9796, 0.9827, 0.9853, 0.9876, 0.9895,
    0.9911, 0.9925, 0.9936, 1.0,
];

const STOPS_SETTLE_7_5_VN_2_5: [f64; 40] = [
    0.0, -0.0366, -0.0298, 0.0064, 0.0614, 0.1276, 0.1993, 0.2727, 0.3449, 0.414, 0.4791, 0.5393,
    0.5944, 0.6443, 0.6892, 0.7292, 0.7648, 0.7962, 0.8238, 0.848, 0.8691, 0.8875, 0.9034, 0.9172,
    0.9292, 0.9395, 0.9483, 0.956, 0.9625, 0.9681, 0.9729, 0.9769, 0.9804, 0.9834, 0.9859, 0.9881,
    0.9899, 0.9915, 0.9928, 1.0,
];

const STOPS_SETTLE_7_5_VN_NEG_2_5: [f64; 40] = [
    0.0, 0.0692, 0.1447, 0.2224, 0.299, 0.3726, 0.4419, 0.5062, 0.5651, 0.6185, 0.6665, 0.7094,
    0.7474, 0.7811, 0.8107, 0.8367, 0.8593, 0.8791, 0.8962, 0.911, 0.9239, 0.9349, 0.9444, 0.9526,
    0.9596, 0.9657, 0.9708, 0.9752, 0.9789, 0.9821, 0.9849, 0.9872, 0.9892, 0.9908, 0.9922, 0.9935,
    0.9945, 0.9953, 0.9961, 1.0,
];

#[test]
fn ges_809a_pull_settle_7_5_stop_tables() {
    for (vn, expected) in [
        (0.0, STOPS_SETTLE_7_5_VN_0),
        (1.2, STOPS_SETTLE_7_5_VN_1_2),
        (2.5, STOPS_SETTLE_7_5_VN_2_5),
        (-2.5, STOPS_SETTLE_7_5_VN_NEG_2_5),
    ] {
        let (stops, _) = spring_easing_linear(vn, 1.0, 7.5, 40);
        assert_stops(&stops.0, &expected);
    }
}

#[test]
fn ges_809a_exact_linear_string_for_vn_zero() {
    let (stops, string) = spring_easing_linear(0.0, 1.0, 7.5, 40);
    assert_eq!(
        string,
        "linear(0, 0.0163, 0.0575, 0.1144, 0.1802, 0.2501, 0.3206, 0.3894, 0.455, 0.5162, 0.5728, 0.6243, 0.6709, 0.7127, 0.7499, 0.7829, 0.8121, 0.8376, 0.86, 0.8795, 0.8965, 0.9112, 0.9239, 0.9349, 0.9444, 0.9526, 0.9596, 0.9656, 0.9707, 0.9751, 0.9789, 0.9821, 0.9848, 0.9871, 0.9891, 0.9908, 0.9922, 0.9934, 0.9944, 1)"
    );
    assert_stops(&stops.0, &STOPS_SETTLE_7_5_VN_0);
}

// ---------------------------------------------------------------------------
// GES Appendix B.10 — springEasingLinear with its default settle = 6 (test vectors)
// ---------------------------------------------------------------------------

const STOPS_SETTLE_6_VN_0: [f64; 40] = [
    0.0, 0.0107, 0.0387, 0.0788, 0.127, 0.1802, 0.236, 0.2925, 0.3485, 0.4028, 0.455, 0.5044,
    0.5508, 0.594, 0.634, 0.6709, 0.7047, 0.7356, 0.7636, 0.7891, 0.8121, 0.8328, 0.8514, 0.8681,
    0.8831, 0.8965, 0.9084, 0.9191, 0.9285, 0.9369, 0.9444, 0.951, 0.9569, 0.9621, 0.9667, 0.9707,
    0.9743, 0.9774, 0.9802, 1.0,
];

#[test]
fn ges_809a_default_settle_6_vectors() {
    let (stops, _) = spring_easing_linear(0.0, 1.0, 6.0, 40);
    assert_stops(&stops.0, &STOPS_SETTLE_6_VN_0);

    let (stops, _) = spring_easing_linear(1.2, 1.0, 6.0, 40);
    assert_stops(
        &stops.0[..6],
        &[0.0, -0.0157, -0.0066, 0.0206, 0.0605, 0.1089],
    );

    let (stops, _) = spring_easing_linear(-1.0, 1.0, 6.0, 40);
    assert_stops(&stops.0[..4], &[0.0, 0.0327, 0.0764, 0.1273]);

    let (stops, _) = spring_easing_linear(0.0, 0.4, 6.0, 40);
    assert_stops(
        &stops.0[..10],
        &[
            0.0, 0.0661, 0.2322, 0.4509, 0.6807, 0.8898, 1.0, 1.0, 1.0, 1.0,
        ],
    );

    let (stops, _) = spring_easing_linear(0.0, 1.0, 6.0, 24);
    assert_eq!(stops.0.len(), 24);
    assert_stops(
        &stops.0,
        &[
            0.0, 0.0286, 0.0969, 0.185, 0.2802, 0.3747, 0.4638, 0.5449, 0.617, 0.68, 0.7343,
            0.7805, 0.8195, 0.8522, 0.8793, 0.9018, 0.9204, 0.9356, 0.948, 0.9581, 0.9663, 0.9729,
            0.9783, 1.0,
        ],
    );
}

// ---------------------------------------------------------------------------
// Pull-to-dismiss test-suite properties (L/gesture-math.test.ts:915-966)
// ---------------------------------------------------------------------------

#[test]
fn ges_809a_produces_a_valid_linear_easing_string() {
    let (_, string) = spring_easing_linear(0.0, 1.0, 6.0, 40);
    assert!(string.starts_with("linear("));
    assert!(string.ends_with(')'));
    let inner = &string["linear(".len()..string.len() - 1];
    for part in inner.split(',') {
        let value: f64 = part.trim().parse().expect("numeric stop");
        assert!(value.is_finite() || value.is_sign_negative() || value.is_sign_positive());
    }
}

#[test]
fn ges_809a_starts_at_zero_and_lands_exactly_at_rest() {
    let (stops, _) = spring_easing_linear(0.0, 1.0, 6.0, 40);
    assert_eq!(stops.0[0], 0.0);
    assert_eq!(stops.0[stops.0.len() - 1], 1.0);
}

#[test]
fn ges_809a_critically_damped_never_overshoots_past_rest() {
    for v in [-2.5, -1.0, 0.0, 1.2, 2.5] {
        let (stops, _) = spring_easing_linear(v, 1.0, 6.0, 40);
        let max = stops.0.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        assert!(max <= 1.0, "vn {v} max {max}");
        assert_eq!(stops.0[stops.0.len() - 1], 1.0);
    }
}

#[test]
fn ges_809a_follows_through_for_a_positive_release_velocity() {
    let (stops, _) = spring_easing_linear(1.2, 1.0, 6.0, 40);
    let min = stops.0.iter().copied().fold(f64::INFINITY, f64::min);
    let max = stops.0.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    assert!(min < 0.0, "min {min}");
    assert!(max <= 1.0, "max {max}");
    assert_eq!(stops.0[stops.0.len() - 1], 1.0);
}

#[test]
fn ges_809a_does_not_follow_through_toward_rest() {
    let (stops, _) = spring_easing_linear(-1.0, 1.0, 6.0, 40);
    let min = stops.0.iter().copied().fold(f64::INFINITY, f64::min);
    assert!(min >= 0.0, "min {min}");
}

#[test]
fn ges_809a_clamps_away_overshoot_for_under_damped_ratios() {
    let (stops, _) = spring_easing_linear(0.0, 0.4, 6.0, 40);
    let max = stops.0.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    assert!(max <= 1.0, "max {max}");
}

#[test]
fn ges_809a_honors_the_requested_sample_count() {
    let (stops, _) = spring_easing_linear(0.0, 1.0, 6.0, 24);
    assert_eq!(stops.0.len(), 24);
}

// ---------------------------------------------------------------------------
// JS `String(number)` conformance of the private stop formatter (ECMA-262 Number::toString)
// ---------------------------------------------------------------------------

#[test]
fn js_number_to_string_matches_ecma_ties_and_extremes() {
    // Exactly halfway between two 17-digit shortest strings: ECMA picks the even last digit
    // ("…18.2"), which JS `String` prints; Rust's `{:e}` would pick "…18.3".
    let tie = f64::from_bits(0x430d_8612_276f_cab2);
    assert_eq!(js_number_to_string(tie), "1038773356722518.2");
    assert_eq!(js_number_to_string(-tie), "-1038773356722518.2");

    // Fixed notation for 1e-6 ≤ |x| < 1e21, exponent notation outside it, no "+" below 1e-6.
    assert_eq!(js_number_to_string(1e-6), "0.000001");
    assert_eq!(js_number_to_string(1e-7), "1e-7");
    assert_eq!(js_number_to_string(1e21), "1e+21");
    assert_eq!(js_number_to_string(f64::MAX), "1.7976931348623157e+308");
    assert_eq!(js_number_to_string(5e-324), "5e-324");

    // Shortest round-trip digits, integer and fraction forms, `-0` prints "0".
    assert_eq!(
        js_number_to_string(0.30000000000000004),
        "0.30000000000000004"
    );
    assert_eq!(js_number_to_string(0.0163), "0.0163");
    assert_eq!(js_number_to_string(1.0), "1");
    assert_eq!(js_number_to_string(-2.0), "-2");
    assert_eq!(js_number_to_string(-0.0), "0");
}
