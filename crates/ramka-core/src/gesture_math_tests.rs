//! Tests for `gesture_math`: the cases of `L/gesture-math.test.ts` plus every row of SPEC-gestures.md
//! Appendix B.2-B.8 (and the B.1 rows that exercise the re-exported primitives). Owner: C-GMATH.
//!
//! Reals are asserted with relative tolerance 1e-9 (absolute 1e-9 near zero, PLAN §1.1 rule 9);
//! booleans, options, path lengths and frame counts exactly.

#![allow(clippy::float_cmp)]

use super::*;
use crate::js::{clamp as js_clamp, round_to};

#[track_caller]
fn close(actual: f64, expected: f64) {
    let scale = actual.abs().max(expected.abs());
    let tol = 1e-9_f64.max(1e-9 * scale);
    assert!(
        (actual - expected).abs() <= tol,
        "expected {expected}, got {actual} (tol {tol})"
    );
}

#[track_caller]
fn close_slice(actual: &[f64], expected: &[f64]) {
    assert_eq!(actual.len(), expected.len(), "length mismatch");
    for (i, (a, e)) in actual.iter().zip(expected.iter()).enumerate() {
        let scale = a.abs().max(e.abs());
        let tol = 1e-9_f64.max(1e-9 * scale);
        assert!(
            (a - e).abs() <= tol,
            "index {i}: expected {e}, got {a} (tol {tol})"
        );
    }
}

#[track_caller]
fn assert_range(actual: AxisRange, min: f64, max: f64, overflows: bool) {
    close(actual.min, min);
    close(actual.max, max);
    assert_eq!(actual.overflows, overflows, "overflows mismatch");
}

fn range(min: f64, max: f64, overflows: bool) -> AxisRange {
    AxisRange {
        min,
        max,
        overflows,
    }
}

fn rect_like(left: f64, top: f64, width: f64, height: f64) -> RectLike {
    RectLike {
        left,
        top,
        right: left + width,
        bottom: top + height,
        width,
        height,
    }
}

fn spring_mouse() -> PanPhysicsSpring {
    PAN_PHYSICS_SPRING_MOUSE
}

fn spring_touch() -> PanPhysicsSpring {
    PAN_PHYSICS_SPRING_TOUCH
}

fn pose(zoom: f64, offset_x: f64, offset_y: f64) -> SettlePose {
    SettlePose {
        zoom,
        offset_x,
        offset_y,
    }
}

fn sample(x: f64, y: f64, t: f64) -> MomentumSample {
    MomentumSample { x, y, t }
}

fn axis(position: f64, velocity: f64, min: f64, max: f64, can_coast: bool) -> PanPhysicsAxisInput {
    PanPhysicsAxisInput {
        position,
        velocity,
        min,
        max,
        can_coast,
    }
}

fn step_default(a: PanPhysicsAxisInput, dt: f64) -> PanPhysicsAxisResult {
    step_pan_physics_axis(
        a,
        dt,
        PAN_PHYSICS_FRICTION,
        PAN_PHYSICS_SPRING_MOUSE.stiffness,
        PAN_PHYSICS_SPRING_MOUSE.damping,
        PAN_PHYSICS_STOP_SPEED,
        PAN_PHYSICS_STOP_DISTANCE,
    )
}

struct Seq {
    frames: usize,
    first: Vec<PanPhysicsAxisResult>,
    last: PanPhysicsAxisResult,
    settled: bool,
}

fn run_axis(
    start: PanPhysicsAxisInput,
    dt: f64,
    spring: PanPhysicsSpring,
    friction: f64,
    limit: usize,
) -> Seq {
    let mut a = start;
    let mut first: Vec<PanPhysicsAxisResult> = Vec::new();
    let mut last = PanPhysicsAxisResult {
        position: a.position,
        velocity: a.velocity,
        settled: false,
    };
    for i in 0..limit {
        let step = step_pan_physics_axis(
            a,
            dt,
            friction,
            spring.stiffness,
            spring.damping,
            PAN_PHYSICS_STOP_SPEED,
            PAN_PHYSICS_STOP_DISTANCE,
        );
        if i < 3 {
            first.push(step);
        }
        last = step;
        a.position = step.position;
        a.velocity = step.velocity;
        if step.settled {
            return Seq {
                frames: i + 1,
                first,
                last,
                settled: true,
            };
        }
    }
    Seq {
        frames: limit,
        first,
        last,
        settled: false,
    }
}

fn resolve(
    initial_zoom: f64,
    initial_distance: f64,
    current_distance: f64,
    engaged: bool,
    alignment: Option<f64>,
    pan_travel: f64,
) -> ResolvedPinchZoom {
    resolve_pinch_zoom(ResolvePinchZoomInput {
        initial_zoom,
        initial_distance,
        current_distance,
        engaged,
        alignment,
        pan_travel,
    })
}

fn discrete(
    from: SettlePose,
    to: SettlePose,
    v_zoom: Option<f64>,
    duration_ms: f64,
) -> Option<BakedDiscreteZoom> {
    bake_discrete_zoom_path(BakeDiscreteZoomInput {
        from,
        to,
        v_zoom,
        duration_ms,
    })
}

// ---------------------------------------------------------------------------
// Shared helpers (L/gesture-shared.ts, re-exported by L/gesture-math.ts:17-18)
// ---------------------------------------------------------------------------

#[test]
fn distance_returns_zero_for_the_same_point() {
    assert_eq!(distance(5.0, 5.0, 5.0, 5.0), 0.0);
}

#[test]
fn distance_computes_a_3_4_5_triangle() {
    assert_eq!(distance(0.0, 0.0, 3.0, 4.0), 5.0);
}

#[test]
fn distance_is_order_independent() {
    assert_eq!(distance(1.0, 2.0, 4.0, 6.0), distance(4.0, 6.0, 1.0, 2.0));
}

#[test]
fn clamp_passes_values_inside_the_range_through() {
    close(clamp(5.0, 0.0, 10.0), 5.0);
}

#[test]
fn clamp_clamps_below_min_and_above_max() {
    close(clamp(-3.0, 0.0, 10.0), 0.0);
    close(clamp(42.0, 0.0, 10.0), 10.0);
}

#[test]
fn clamp_returns_the_bounds_at_the_edges() {
    close(clamp(0.0, 0.0, 10.0), 0.0);
    close(clamp(10.0, 0.0, 10.0), 10.0);
}

#[test]
fn round_rounds_to_the_requested_precision() {
    close(round_to(1.23456, 2), 1.23);
    close(round_to(1.23556, 3), 1.236);
}

#[test]
fn round_removes_floating_point_noise() {
    close(round_to(0.1 + 0.2, 5), 0.3);
}

#[test]
fn round_rounds_to_an_integer_with_0_decimals() {
    close(round_to(2.7, 0), 3.0);
}

// ---------------------------------------------------------------------------
// Zoom - clamping (L/gesture-math.test.ts, SPEC B.2)
// ---------------------------------------------------------------------------

#[test]
fn elastic_clamp_passes_in_range_values_through_untouched() {
    close(elastic_clamp(3.0, 1.0, 4.0, ELASTIC_FACTOR), 3.0);
    close(elastic_clamp(1.0, 1.0, 4.0, ELASTIC_FACTOR), 1.0);
    close(elastic_clamp(4.0, 1.0, 4.0, ELASTIC_FACTOR), 4.0);
}

#[test]
fn elastic_clamp_applies_resistance_past_the_max() {
    close(
        elastic_clamp(5.0, 1.0, 4.0, ELASTIC_FACTOR),
        4.0 + ELASTIC_FACTOR,
    );
}

#[test]
fn elastic_clamp_applies_resistance_below_the_min() {
    close(
        elastic_clamp(0.0, 1.0, 4.0, ELASTIC_FACTOR),
        1.0 - ELASTIC_FACTOR,
    );
}

#[test]
fn elastic_clamp_honors_a_custom_factor() {
    close(elastic_clamp(5.0, 1.0, 4.0, 0.5), 4.5);
}

#[test]
fn invert_elastic_clamp_is_the_identity_inside_the_range() {
    close(invert_elastic_clamp(3.0, 1.0, 4.0, ELASTIC_FACTOR), 3.0);
    close(invert_elastic_clamp(1.0, 1.0, 4.0, ELASTIC_FACTOR), 1.0);
    close(invert_elastic_clamp(4.0, 1.0, 4.0, ELASTIC_FACTOR), 4.0);
}

#[test]
fn invert_elastic_clamp_round_trips_elastic_clamp_past_max_and_min() {
    close(
        invert_elastic_clamp(
            elastic_clamp(8.0, 1.0, 4.0, ELASTIC_FACTOR),
            1.0,
            4.0,
            ELASTIC_FACTOR,
        ),
        8.0,
    );
    close(
        invert_elastic_clamp(
            elastic_clamp(0.5, 1.0, 4.0, ELASTIC_FACTOR),
            1.0,
            4.0,
            ELASTIC_FACTOR,
        ),
        0.5,
    );
}

#[test]
fn is_perceptible_zoom_snapback_is_false_at_rest_and_inside_the_range() {
    assert!(!is_perceptible_zoom_snapback(2.0, 1.0, 4.0));
    assert!(!is_perceptible_zoom_snapback(1.0, 1.0, 4.0));
    assert!(!is_perceptible_zoom_snapback(4.0, 1.0, 4.0));
}

#[test]
fn is_perceptible_zoom_snapback_ignores_epsilon_overshoot_at_a_bound() {
    assert!(!is_perceptible_zoom_snapback(4.00001, 1.0, 4.0));
    assert!(!is_perceptible_zoom_snapback(
        4.0 + 4.0 * ZOOM_SNAPBACK_HAPTIC_MIN_OVERSHOOT * 0.99,
        1.0,
        4.0
    ));
    assert!(!is_perceptible_zoom_snapback(0.999, 1.0, 4.0));
}

#[test]
fn is_perceptible_zoom_snapback_detects_a_deliberate_overshoot() {
    assert!(is_perceptible_zoom_snapback(
        elastic_clamp(5.0, 1.0, 4.0, ELASTIC_FACTOR),
        1.0,
        4.0
    ));
}

#[test]
fn is_perceptible_zoom_snapback_detects_a_deliberate_pinch_out_below_min() {
    assert!(is_perceptible_zoom_snapback(
        elastic_clamp(0.5, 1.0, 4.0, ELASTIC_FACTOR),
        1.0,
        4.0
    ));
}

#[test]
fn is_perceptible_zoom_snapback_scales_the_threshold_with_the_bound() {
    assert!(is_perceptible_zoom_snapback(1.0 - 0.02, 1.0, 4.0));
    assert!(!is_perceptible_zoom_snapback(4.0 + 0.02, 1.0, 4.0));
}

#[test]
fn rubber_band_distance_is_zero_for_non_positive_inputs() {
    assert_eq!(rubber_band_distance(0.0, 400.0, RUBBER_BAND_CONSTANT), 0.0);
    assert_eq!(
        rubber_band_distance(-10.0, 400.0, RUBBER_BAND_CONSTANT),
        0.0
    );
    assert_eq!(rubber_band_distance(50.0, 0.0, RUBBER_BAND_CONSTANT), 0.0);
}

#[test]
fn rubber_band_distance_matches_the_uiscrollview_formula() {
    let x = 100.0;
    let d = 400.0;
    let c = RUBBER_BAND_CONSTANT;
    close(rubber_band_distance(x, d, c), (x * d * c) / (d + c * x));
}

#[test]
fn rubber_band_distance_stays_strictly_below_the_dimension_asymptote() {
    assert!(rubber_band_distance(1e9, 400.0, RUBBER_BAND_CONSTANT) < 400.0);
    assert!(rubber_band_distance(1e9, 400.0, RUBBER_BAND_CONSTANT) > 399.0);
}

#[test]
fn rubber_band_distance_is_stiffer_for_small_pulls_than_a_linear_factor() {
    let small = rubber_band_distance(20.0, 400.0, RUBBER_BAND_CONSTANT);
    assert!(small > 0.0);
    assert!(small < 20.0);
}

#[test]
fn rubber_band_clamp_passes_in_range_values_through_untouched() {
    close(
        rubber_band_clamp(3.0, 1.0, 4.0, 400.0, RUBBER_BAND_CONSTANT),
        3.0,
    );
    close(
        rubber_band_clamp(1.0, 1.0, 4.0, 400.0, RUBBER_BAND_CONSTANT),
        1.0,
    );
    close(
        rubber_band_clamp(4.0, 1.0, 4.0, 400.0, RUBBER_BAND_CONSTANT),
        4.0,
    );
}

#[test]
fn rubber_band_clamp_rubber_bands_past_max_and_min() {
    let past_max = rubber_band_clamp(4.0 + 100.0, 1.0, 4.0, 400.0, RUBBER_BAND_CONSTANT);
    close(
        past_max,
        4.0 + rubber_band_distance(100.0, 400.0, RUBBER_BAND_CONSTANT),
    );
    assert!(past_max < 4.0 + 100.0);

    let past_min = rubber_band_clamp(1.0 - 100.0, 1.0, 4.0, 400.0, RUBBER_BAND_CONSTANT);
    close(
        past_min,
        1.0 - rubber_band_distance(100.0, 400.0, RUBBER_BAND_CONSTANT),
    );
    assert!(past_min > 1.0 - 100.0);
}

#[test]
fn rubber_band_clamp_keeps_screen_space_feel_when_dimension_is_viewport_over_zoom() {
    let finger = 80.0;
    let viewport = 400.0;
    let z1 = 1.5;
    let z2 = 3.0;
    let screen1 = rubber_band_distance(
        finger / z1,
        rubber_band_pan_dimension(viewport, z1, RUBBER_BAND_DIMENSION_FACTOR),
        RUBBER_BAND_CONSTANT,
    ) * z1;
    let screen2 = rubber_band_distance(
        finger / z2,
        rubber_band_pan_dimension(viewport, z2, RUBBER_BAND_DIMENSION_FACTOR),
        RUBBER_BAND_CONSTANT,
    ) * z2;
    close(screen1, screen2);
}

#[test]
fn rubber_band_pan_dimension_scales_viewport_by_the_dimension_factor_and_zoom() {
    close(
        rubber_band_pan_dimension(400.0, 2.0, RUBBER_BAND_DIMENSION_FACTOR),
        (400.0 * RUBBER_BAND_DIMENSION_FACTOR) / 2.0,
    );
}

#[test]
fn rubber_band_pan_dimension_is_zero_for_non_positive_inputs() {
    assert_eq!(
        rubber_band_pan_dimension(0.0, 2.0, RUBBER_BAND_DIMENSION_FACTOR),
        0.0
    );
    assert_eq!(
        rubber_band_pan_dimension(400.0, 0.0, RUBBER_BAND_DIMENSION_FACTOR),
        0.0
    );
}

#[test]
fn elastic_clamp_symmetric_passes_values_within_the_bound_through() {
    close(elastic_clamp_symmetric(10.0, 20.0, ELASTIC_FACTOR), 10.0);
    close(elastic_clamp_symmetric(-20.0, 20.0, ELASTIC_FACTOR), -20.0);
}

#[test]
fn elastic_clamp_symmetric_applies_resistance_past_the_positive_bound() {
    close(
        elastic_clamp_symmetric(30.0, 20.0, ELASTIC_FACTOR),
        20.0 + 10.0 * ELASTIC_FACTOR,
    );
}

#[test]
fn elastic_clamp_symmetric_applies_resistance_past_the_negative_bound_and_preserves_sign() {
    close(
        elastic_clamp_symmetric(-30.0, 20.0, ELASTIC_FACTOR),
        -(20.0 + 10.0 * ELASTIC_FACTOR),
    );
}

#[test]
fn max_pan_offset_is_zero_when_content_does_not_overflow() {
    close(max_pan_offset(100.0, 200.0, 1.0), 0.0);
}

#[test]
fn max_pan_offset_grows_as_the_content_is_zoomed_past_the_container() {
    close(max_pan_offset(200.0, 200.0, 2.0), 50.0);
}

#[test]
fn pan_offset_range_matches_max_pan_offset_when_the_stage_is_centered() {
    let max = max_pan_offset(200.0, 200.0, 2.0);
    let r = pan_offset_range(200.0, 2.0, 0.0, 200.0, 100.0, 1.0);
    assert!(r.overflows);
    close(r.min, -max);
    close(r.max, max);
}

#[test]
fn pan_offset_range_locks_to_zero_at_min_zoom_when_content_still_fits() {
    assert_range(
        pan_offset_range(100.0, 1.0, 0.0, 200.0, 100.0, 1.0),
        0.0,
        0.0,
        false,
    );
}

#[test]
fn pan_offset_range_extends_pan_toward_the_side_with_less_chrome() {
    let asymmetric = pan_offset_range(300.0, 2.0, 0.0, 400.0, 180.0, 1.0);
    let symmetric = pan_offset_range(300.0, 2.0, 0.0, 400.0, 200.0, 1.0);
    assert!(asymmetric.overflows);
    assert!(asymmetric.max > symmetric.max);
    assert!(asymmetric.min > symmetric.min);
}

#[test]
fn pan_offset_range_lerps_home_toward_delta_while_fitting() {
    let content = 200.0;
    let zoom_fit = 400.0 / content;
    let delta_at_fit = (200.0 - 180.0) / zoom_fit;
    let mid = pan_offset_range(content, 1.5, 0.0, 400.0, 180.0, 1.0);
    assert!(!mid.overflows);
    close(mid.min, mid.max);
    close(mid.min, ((1.5 - 1.0) / (zoom_fit - 1.0)) * delta_at_fit);

    let at_fit = pan_offset_range(content, zoom_fit, 0.0, 400.0, 180.0, 1.0);
    assert!(!at_fit.overflows);
    close(at_fit.min, delta_at_fit);

    let over_zoom = (400.0 + 0.5) / content + 0.01;
    let just_over = pan_offset_range(content, over_zoom, 0.0, 400.0, 180.0, 1.0);
    let delta = (200.0 - 180.0) / over_zoom;
    assert!(just_over.overflows);
    close((just_over.min + just_over.max) / 2.0, delta);
    assert!(just_over.min <= delta + 1e-9);
    assert!(just_over.max >= delta - 1e-9);
}

#[test]
fn clamp_offset_to_viewport_matches_clamp_offset_when_centers_agree() {
    let b = rect_like(0.0, 0.0, 200.0, 200.0);
    let a = clamp_offset(1000.0, -1000.0, 200.0, 200.0, 200.0, 200.0, 2.0);
    let c = clamp_offset_to_viewport(1000.0, -1000.0, 200.0, 200.0, 2.0, b, b, 1.0);
    close(c.x, a.x);
    close(c.y, a.y);
}

#[test]
fn clamp_offset_clamps_both_axes_to_the_pannable_region() {
    let c = clamp_offset(1000.0, -1000.0, 200.0, 200.0, 200.0, 200.0, 2.0);
    close(c.x, 50.0);
    close(c.y, -50.0);
}

#[test]
fn clamp_offset_leaves_in_range_offsets_untouched() {
    let c = clamp_offset(10.0, -20.0, 200.0, 200.0, 200.0, 200.0, 2.0);
    close(c.x, 10.0);
    close(c.y, -20.0);
}

#[test]
fn clamp_offset_pins_to_zero_when_there_is_no_overflow() {
    let c = clamp_offset(30.0, 30.0, 100.0, 100.0, 200.0, 200.0, 1.0);
    close(c.x, 0.0);
    close(c.y, 0.0);
}

// ---------------------------------------------------------------------------
// Zoom - scaling / focal / pinch (L/gesture-math.test.ts, SPEC B.4)
// ---------------------------------------------------------------------------

#[test]
fn scale_zoom_zooms_in_for_a_positive_delta() {
    close(scale_zoom(1.0, 100.0, 100.0), 2.0);
}

#[test]
fn scale_zoom_zooms_out_for_a_negative_delta() {
    close(scale_zoom(2.0, -100.0, 100.0), 1.0);
}

#[test]
fn scale_zoom_caps_a_single_step_at_doubling() {
    close(scale_zoom(1.0, 100000.0, 100.0), 2.0);
}

#[test]
fn scale_zoom_caps_a_single_step_at_halving() {
    close(scale_zoom(4.0, -100000.0, 100.0), 2.0);
}

#[test]
fn scale_zoom_is_a_no_op_for_a_zero_delta() {
    close(scale_zoom(3.0, 0.0, 100.0), 3.0);
}

#[test]
fn is_trackpad_pinch_wheel_treats_synthesized_ctrl_key_as_a_pinch() {
    assert!(is_trackpad_pinch_wheel(true, false));
}

#[test]
fn is_trackpad_pinch_wheel_treats_ctrl_with_a_physical_key_as_ctrl_scroll() {
    assert!(!is_trackpad_pinch_wheel(true, true));
}

#[test]
fn is_trackpad_pinch_wheel_is_false_when_ctrl_key_is_not_set() {
    assert!(!is_trackpad_pinch_wheel(false, false));
    assert!(!is_trackpad_pinch_wheel(false, true));
}

#[test]
fn compute_max_zoom_returns_the_fallback_when_the_container_is_unmeasured() {
    close(compute_max_zoom(4000.0, 3000.0, 0.0, 0.0, 1.0, 4.0), 4.0);
}

#[test]
fn compute_max_zoom_derives_max_zoom_from_natural_size_vs_container() {
    close(compute_max_zoom(800.0, 400.0, 200.0, 200.0, 1.0, 4.0), 4.0);
}

#[test]
fn compute_max_zoom_floors_at_min_zoom_plus_one_for_small_images() {
    close(compute_max_zoom(210.0, 210.0, 200.0, 200.0, 1.0, 4.0), 2.0);
}

#[test]
fn pinch_pan_offset_matches_focal_offset_when_the_centroid_does_not_move() {
    close(
        pinch_pan_offset(10.0, 50.0, 2.0, 50.0, 3.0),
        focal_offset(10.0, 50.0, 2.0, 3.0),
    );
}

#[test]
fn pinch_pan_offset_is_a_no_op_when_neither_zoom_nor_centroid_change() {
    close(pinch_pan_offset(10.0, 40.0, 2.0, 40.0, 2.0), 10.0);
}

#[test]
fn pinch_pan_offset_pans_by_the_centroid_travel_when_zoom_is_unchanged() {
    close(pinch_pan_offset(0.0, 20.0, 2.0, 80.0, 2.0), 30.0);
}

#[test]
fn pinch_pan_offset_composes_pinch_zoom_and_centroid_pan() {
    close(pinch_pan_offset(0.0, 0.0, 1.0, 40.0, 2.0), 20.0);
}

#[test]
fn pinch_pan_offset_returns_the_origin_offset_for_non_positive_zooms() {
    close(pinch_pan_offset(7.0, 10.0, 0.0, 20.0, 2.0), 7.0);
    close(pinch_pan_offset(7.0, 10.0, 2.0, 20.0, 0.0), 7.0);
}

#[test]
fn focal_offset_is_a_no_op_when_the_zoom_does_not_change() {
    close(focal_offset(10.0, 50.0, 2.0, 2.0), 10.0);
}

#[test]
fn focal_offset_shifts_the_offset_toward_the_focal_point_when_zooming_in() {
    close(focal_offset(0.0, 100.0, 1.0, 2.0), -50.0);
}

#[test]
fn focal_offset_shifts_the_offset_back_when_zooming_out() {
    close(focal_offset(0.0, 100.0, 2.0, 1.0), 50.0);
}

#[test]
fn project_focal_zoom_keeps_the_unconstrained_focal_offset_inside_the_range() {
    let next = project_focal_zoom(
        2.0,
        0.0,
        0.0,
        1.5,
        80.0,
        0.0,
        MinMax {
            min: -100.0,
            max: 100.0,
        },
        MinMax {
            min: -100.0,
            max: 100.0,
        },
    );
    close(next.zoom, 1.5);
    close(next.offset_x, focal_offset(0.0, 80.0, 2.0, 1.5));
    close(next.offset_y, 0.0);
}

#[test]
fn project_focal_zoom_clamps_pan_but_still_applies_the_target_zoom() {
    let next = project_focal_zoom(
        3.0,
        40.0,
        0.0,
        1.2,
        200.0,
        0.0,
        MinMax {
            min: -20.0,
            max: 20.0,
        },
        MinMax { min: 0.0, max: 0.0 },
    );
    close(next.zoom, 1.2);
    close(next.offset_x, 20.0);
    assert!(focal_offset(40.0, 200.0, 3.0, 1.2) > 20.0);
}

#[test]
fn pinch_zoom_scales_zoom_proportionally_to_finger_spread() {
    close(pinch_zoom(1.0, 100.0, 200.0), 2.0);
}

#[test]
fn pinch_zoom_shrinks_zoom_when_fingers_close() {
    close(pinch_zoom(2.0, 200.0, 100.0), 1.0);
}

#[test]
fn pinch_finger_alignment_is_one_when_both_fingers_travel_the_same_way() {
    close(
        pinch_finger_alignment(
            0.0,
            0.0,
            40.0,
            0.0,
            80.0,
            0.0,
            120.0,
            0.0,
            PINCH_ALIGNMENT_MIN_TRAVEL,
        )
        .unwrap(),
        1.0,
    );
}

#[test]
fn pinch_finger_alignment_is_minus_one_when_fingers_travel_opposite_ways() {
    close(
        pinch_finger_alignment(
            40.0,
            0.0,
            0.0,
            0.0,
            80.0,
            0.0,
            120.0,
            0.0,
            PINCH_ALIGNMENT_MIN_TRAVEL,
        )
        .unwrap(),
        -1.0,
    );
}

#[test]
fn pinch_finger_alignment_is_none_until_both_fingers_have_moved_enough() {
    assert_eq!(
        pinch_finger_alignment(
            0.0,
            0.0,
            2.0,
            0.0,
            80.0,
            0.0,
            140.0,
            0.0,
            PINCH_ALIGNMENT_MIN_TRAVEL
        ),
        None
    );
}

#[test]
fn pinch_motion_components_reads_a_two_finger_slide_as_pan_with_no_spread() {
    let m = pinch_motion_components(0.0, 0.0, 50.0, 0.0, 80.0, 0.0, 130.0, 0.0);
    close(m.pan, 50.0);
    assert!(m.spread < 1.0);
}

#[test]
fn pinch_motion_components_reads_a_planted_finger_pinch_as_spread() {
    let m = pinch_motion_components(0.0, 0.0, 0.0, 0.0, 80.0, 0.0, 160.0, 0.0);
    close(m.spread, 80.0);
    close(m.pan, 40.0);
}

#[test]
fn pinch_intent_treats_aligned_travel_as_pan_and_raises_the_zoom_slop() {
    assert!(is_two_finger_pan_intent(8.0, 40.0, Some(0.95)));
    close(pinch_engage_spread(80.0, true), PINCH_ENGAGE_SPREAD_PAN);
}

#[test]
fn pinch_intent_keeps_a_tight_slop_for_a_decisive_pinch() {
    assert!(!is_two_finger_pan_intent(40.0, 10.0, Some(-0.9)));
    close(pinch_engage_spread(80.0, false), PINCH_ENGAGE_SPREAD);
}

#[test]
fn resolve_pinch_zoom_freezes_zoom_while_two_fingers_slide_with_span_jitter() {
    let next = resolve(2.0, 80.0, 92.0, false, Some(0.95), 50.0);
    assert!(!next.engaged);
    close(next.zoom, 2.0);
}

#[test]
fn resolve_pinch_zoom_engages_a_real_pinch_from_the_original_baseline() {
    let next = resolve(2.0, 80.0, 160.0, false, Some(-1.0), 0.0);
    assert!(next.engaged);
    close(next.zoom, 4.0);
    close(next.baseline_distance, 80.0);
}

#[test]
fn resolve_pinch_zoom_eats_pan_mode_slop_so_zoom_starts_at_one_relative() {
    let next = resolve(
        2.0,
        80.0,
        80.0 + PINCH_ENGAGE_SPREAD_PAN + 1.0,
        false,
        Some(0.95),
        40.0,
    );
    assert!(next.engaged);
    close(next.baseline_distance, 80.0 + PINCH_ENGAGE_SPREAD_PAN);
    close(
        next.zoom,
        pinch_zoom(
            2.0,
            80.0 + PINCH_ENGAGE_SPREAD_PAN,
            80.0 + PINCH_ENGAGE_SPREAD_PAN + 1.0,
        ),
    );
}

#[test]
fn double_tap_target_zoom_zooms_back_to_min_when_already_zoomed_in() {
    close(double_tap_target_zoom(2.5, 1.0, 4.0, 2.0), 1.0);
}

#[test]
fn double_tap_target_zoom_zooms_to_the_step_from_rest() {
    close(double_tap_target_zoom(1.0, 1.0, 4.0, 2.0), 2.0);
}

#[test]
fn double_tap_target_zoom_caps_the_step_at_max_zoom() {
    close(double_tap_target_zoom(1.0, 1.0, 1.5, 2.0), 1.5);
}

// ---------------------------------------------------------------------------
// Momentum (L/gesture-math.test.ts, SPEC B.5)
// ---------------------------------------------------------------------------

#[test]
fn compute_momentum_target_returns_none_with_fewer_than_two_samples() {
    assert_eq!(
        compute_momentum_target(&[], 0.0, 0.0, 2.0, 300.0, 50.0),
        None
    );
    assert_eq!(
        compute_momentum_target(&[sample(0.0, 0.0, 0.0)], 0.0, 0.0, 2.0, 300.0, 50.0),
        None
    );
}

#[test]
fn compute_momentum_target_returns_none_when_the_time_delta_is_non_positive() {
    assert_eq!(
        compute_momentum_target(
            &[sample(0.0, 0.0, 100.0), sample(50.0, 50.0, 100.0)],
            0.0,
            0.0,
            2.0,
            300.0,
            50.0
        ),
        None
    );
}

#[test]
fn compute_momentum_target_returns_none_when_release_speed_is_at_or_below_threshold() {
    assert_eq!(
        compute_momentum_target(
            &[sample(0.0, 0.0, 0.0), sample(1.0, 0.0, 1000.0)],
            0.0,
            0.0,
            2.0,
            300.0,
            50.0
        ),
        None
    );
}

#[test]
fn compute_momentum_target_projects_the_release_velocity_scaled_by_zoom() {
    let t = compute_momentum_target(
        &[sample(0.0, 0.0, 0.0), sample(100.0, 0.0, 100.0)],
        0.0,
        0.0,
        2.0,
        300.0,
        50.0,
    )
    .unwrap();
    close(t.0, 150.0);
    close(t.1, 0.0);
}

#[test]
fn compute_momentum_target_adds_the_projection_onto_the_current_offset() {
    let t = compute_momentum_target(
        &[sample(0.0, 0.0, 0.0), sample(0.0, 100.0, 100.0)],
        10.0,
        20.0,
        1.0,
        300.0,
        50.0,
    )
    .unwrap();
    close(t.1, 320.0);
    close(t.0, 10.0);
}

#[test]
fn compute_momentum_velocity_returns_offset_space_velocity_scaled_by_zoom() {
    let v = compute_momentum_velocity(
        &[sample(0.0, 0.0, 0.0), sample(100.0, 0.0, 100.0)],
        2.0,
        50.0,
    )
    .unwrap();
    close(v.vx, 500.0);
    close(v.vy, 0.0);
}

// ---------------------------------------------------------------------------
// Integrator (L/gesture-math.test.ts, SPEC B.6)
// ---------------------------------------------------------------------------

#[test]
fn step_pan_physics_axis_coasts_inside_bounds_with_friction() {
    let a = step_default(axis(0.0, 400.0, -100.0, 100.0, true), 1.0 / 60.0);
    assert!(a.position > 0.0);
    assert!(a.velocity > 0.0);
    assert!(a.velocity < 400.0);
    assert!(!a.settled);
}

#[test]
fn step_pan_physics_axis_springs_back_past_max_while_carrying_outward_velocity() {
    let mut state = axis(100.0, 600.0, -100.0, 100.0, true);
    let mut peak = state.position;
    for _ in 0..12 {
        let step = step_default(state, 1.0 / 60.0);
        state.position = step.position;
        state.velocity = step.velocity;
        peak = peak.max(state.position);
    }
    assert!(peak > 100.0);
    assert!(state.velocity < 600.0);
}

#[test]
fn step_pan_physics_axis_settles_onto_the_bound_from_an_overscrolled_rest() {
    let mut state = axis(130.0, 0.0, -100.0, 100.0, true);
    let mut settled = false;
    for _ in 0..180 {
        let step = step_default(state, 1.0 / 60.0);
        state.position = step.position;
        state.velocity = step.velocity;
        if step.settled {
            settled = true;
            break;
        }
    }
    assert!(settled);
    // L/gesture-math.test.ts: toBeCloseTo(100, 0) -> within half a pixel.
    assert!((state.position - 100.0).abs() < 0.5);
    assert_eq!(state.velocity, 0.0);
}

#[test]
fn step_pan_physics_axis_does_not_coast_a_locked_axis_at_rest() {
    let step = step_default(axis(0.0, 500.0, 0.0, 0.0, false), 1.0 / 60.0);
    close(step.position, 0.0);
    assert_eq!(step.velocity, 0.0);
    assert!(step.settled);
}

#[test]
fn step_pan_physics_2d_coasts_independently_per_axis() {
    let next = step_pan_physics_2d(
        PanPhysicsState {
            x: 0.0,
            y: 0.0,
            vx: 300.0,
            vy: 0.0,
            settled: false,
        },
        MinMax {
            min: -100.0,
            max: 100.0,
        },
        MinMax { min: 0.0, max: 0.0 },
        true,
        false,
        1.0 / 60.0,
        spring_mouse(),
        PAN_PHYSICS_FRICTION,
    );
    assert!(next.x > 0.0);
    close(next.y, 0.0);
    assert_eq!(next.vy, 0.0);
    assert!(!next.settled);
}

// ---------------------------------------------------------------------------
// bakeSettlePath (L/gesture-math.test.ts, SPEC B.7)
// ---------------------------------------------------------------------------

fn settle_geometry(zoom: f64) -> Option<(AxisRange, AxisRange)> {
    Some((
        range(-100.0 * zoom, 100.0 * zoom, true),
        range(0.0, 0.0, false),
    ))
}

fn settle_rest(zoom: f64, x: f64, y: f64) -> Point {
    Point::new(
        js_clamp(x, -100.0 * zoom, 100.0 * zoom),
        js_clamp(y, 0.0, 0.0),
    )
}

struct SettleCase {
    zoom: f64,
    offset_x: f64,
    offset_y: f64,
    vx: f64,
    vy: f64,
    vz: Option<f64>,
    spring: PanPhysicsSpring,
    focal: Option<(f64, f64)>,
    friction: Option<f64>,
    min_zoom: f64,
    max_zoom: f64,
}

impl SettleCase {
    fn new(zoom: f64) -> Self {
        SettleCase {
            zoom,
            offset_x: 0.0,
            offset_y: 0.0,
            vx: 0.0,
            vy: 0.0,
            vz: None,
            spring: spring_mouse(),
            focal: None,
            friction: None,
            min_zoom: 1.0,
            max_zoom: 4.0,
        }
    }
    fn bake(&self) -> Option<BakedSettle> {
        bake_settle_path(&BakeSettleInput {
            zoom: self.zoom,
            min_zoom: self.min_zoom,
            max_zoom: self.max_zoom,
            vz: self.vz,
            offset_x: self.offset_x,
            offset_y: self.offset_y,
            vx: self.vx,
            vy: self.vy,
            pan_spring: self.spring,
            pan_friction: self.friction,
            geometry_at: &settle_geometry,
            rest_offsets_at: &settle_rest,
            focal_x: self.focal.map(|f| f.0),
            focal_y: self.focal.map(|f| f.1),
        })
    }
}

fn zooms(baked: &BakedSettle) -> Vec<f64> {
    baked.path.iter().map(|p| p.zoom).collect()
}

fn offsets_x(baked: &BakedSettle) -> Vec<f64> {
    baked.path.iter().map(|p| p.offset_x).collect()
}

fn discrete_zooms(baked: &BakedDiscreteZoom) -> Vec<f64> {
    baked.path.iter().map(|p| p.zoom).collect()
}

#[test]
fn bake_settle_path_returns_none_when_everything_is_at_rest() {
    let mut c = SettleCase::new(2.0);
    c.offset_x = 50.0;
    assert_eq!(c.bake(), None);
}

#[test]
fn bake_settle_path_bakes_an_out_of_bounds_zoom_monotonically_back_to_the_bound() {
    let baked = SettleCase::new(6.0).bake().unwrap();
    close(baked.zoom, 4.0);
    assert!(baked.path.len() > 3);
    let mut prev = 6.0;
    for p in &baked.path {
        assert!(p.zoom < prev);
        assert!(p.zoom >= 4.0 - 1e-6);
        prev = p.zoom;
    }
    assert!(baked.path.len() < 40);
    let last = baked.path[baked.path.len() - 1];
    assert!((last.zoom - baked.zoom).abs() < 0.002);
    if baked.path.len() >= 2 {
        let penultimate = baked.path[baked.path.len() - 2];
        assert!((penultimate.zoom - last.zoom).abs() < 0.05);
    }
}

#[test]
fn bake_settle_path_snap_back_keeps_an_off_center_focal_glued() {
    let from_z = 4.8;
    let bound = 4.0;
    let focal_x = 80.0;
    let start_x = focal_offset(0.0, focal_x, bound, from_z);
    assert!((start_x).abs() > 1e-5);

    let mut c = SettleCase::new(from_z);
    c.offset_x = start_x;
    c.focal = Some((focal_x, 0.0));
    let baked = c.bake().unwrap();
    close(
        baked.offset_x,
        focal_offset(start_x, focal_x, from_z, bound),
    );
    close(baked.offset_x, 0.0);
    for p in &baked.path {
        close(p.offset_x, focal_offset(start_x, focal_x, from_z, p.zoom));
    }
}

#[test]
fn bake_settle_path_under_min_snap_back_does_not_pan_when_not_pannable() {
    let letterbox = |_zoom: f64| Some((range(0.0, 0.0, false), range(0.0, 0.0, false)));
    let rest_zero = |_zoom: f64, _x: f64, _y: f64| Point::new(0.0, 0.0);
    let baked = bake_settle_path(&BakeSettleInput {
        zoom: 0.8,
        min_zoom: 1.0,
        max_zoom: 4.0,
        vz: None,
        offset_x: 0.0,
        offset_y: 0.0,
        vx: 0.0,
        vy: 0.0,
        pan_spring: spring_mouse(),
        pan_friction: None,
        geometry_at: &letterbox,
        rest_offsets_at: &rest_zero,
        focal_x: Some(80.0),
        focal_y: Some(60.0),
    })
    .unwrap();
    close(baked.zoom, 1.0);
    close(baked.offset_x, 0.0);
    close(baked.offset_y, 0.0);
    for p in &baked.path {
        close(p.offset_x, 0.0);
        close(p.offset_y, 0.0);
    }
}

#[test]
fn bake_settle_path_glides_out_of_range_offsets_to_rest_with_the_zoom_return() {
    let mut c = SettleCase::new(6.0);
    c.offset_x = 600.0;
    let baked = c.bake().unwrap();
    close(baked.offset_x, 400.0);
    let last = baked.path[baked.path.len() - 1];
    // L/gesture-math.test.ts: toBeCloseTo(400, 0) -> within half a pixel.
    assert!((last.offset_x - 400.0).abs() < 0.5);
}

#[test]
fn bake_settle_path_rubber_band_snap_does_not_teleport_the_last_offset_pixels() {
    let mut c = SettleCase::new(2.0);
    c.offset_x = 280.0;
    let baked = c.bake().unwrap();
    close(baked.offset_x, 200.0);
    let last = baked.path[baked.path.len() - 1];
    assert!((last.offset_x - baked.offset_x).abs() < 0.1);
}

#[test]
fn bake_settle_path_bakes_a_flick_coast_that_slows_under_friction_and_stays_in_range() {
    let mut c = SettleCase::new(2.0);
    c.vx = 800.0;
    let baked = c.bake().unwrap();
    assert!(baked.offset_x > 0.0);
    assert!(baked.offset_x <= 200.0);
    let xs = offsets_x(&baked);
    let deltas: Vec<f64> = xs.windows(2).map(|w| w[1] - w[0]).collect();
    assert!(deltas[0] > deltas[deltas.len() / 2]);
}

#[test]
fn bake_settle_path_carries_an_injected_zoom_velocity_instead_of_reseeding() {
    let mut carried_case = SettleCase::new(6.0);
    carried_case.vz = Some(-1.0);
    let carried = carried_case.bake().unwrap();
    let seeded = SettleCase::new(6.0).bake().unwrap();
    assert!(carried.path[0].zoom > seeded.path[0].zoom);
}

#[test]
fn bake_settle_path_does_not_coast_a_letterboxed_axis() {
    let mut c = SettleCase::new(2.0);
    c.vy = 900.0;
    assert_eq!(c.bake(), None);
}

#[test]
fn bake_settle_path_emits_offsets_aligned_with_the_path() {
    let baked = SettleCase::new(6.0).bake().unwrap();
    assert_eq!(baked.offsets.len(), baked.path.len());
    let mut prev = 0.0;
    for t in &baked.offsets {
        assert!(*t > prev);
        assert!(*t < 1.0);
        prev = *t;
    }
    assert!(baked.duration_ms > 0.0);
    let last = baked.offsets[baked.offsets.len() - 1];
    close(last, 1.0 - (1000.0 / 60.0) / baked.duration_ms);
}

#[test]
fn bake_settle_path_decimates_long_coasts_to_a_bounded_keyframe_budget_with_true_timing() {
    let wide_geometry = |zoom: f64| {
        Some((
            range(-5000.0 * zoom, 5000.0 * zoom, true),
            range(0.0, 0.0, false),
        ))
    };
    let wide_rest = |zoom: f64, x: f64, y: f64| {
        Point::new(
            js_clamp(x, -5000.0 * zoom, 5000.0 * zoom),
            js_clamp(y, 0.0, 0.0),
        )
    };
    let baked = bake_settle_path(&BakeSettleInput {
        zoom: 2.0,
        min_zoom: 1.0,
        max_zoom: 4.0,
        vz: None,
        offset_x: 0.0,
        offset_y: 0.0,
        vx: 4000.0,
        vy: 0.0,
        pan_spring: spring_mouse(),
        pan_friction: None,
        geometry_at: &wide_geometry,
        rest_offsets_at: &wide_rest,
        focal_x: None,
        focal_y: None,
    })
    .unwrap();
    assert!(baked.path.len() <= 64);
    assert!(baked.path.len() > 16);
    assert!(baked.duration_ms > (baked.path.len() + 1) as f64 * (1000.0 / 60.0));
    let last = baked.path[baked.path.len() - 1];
    assert!((last.offset_x - baked.offset_x).abs() < 0.15);
    let o = &baked.offsets;
    let p = &baked.path;
    let speed_first = p[1].offset_x - p[0].offset_x;
    let speed_last = p[p.len() - 1].offset_x - p[p.len() - 2].offset_x;
    let dt_first = o[1] - o[0];
    let dt_last = o[o.len() - 1] - o[o.len() - 2];
    assert!(speed_first / dt_first > speed_last / dt_last);
}

// ---------------------------------------------------------------------------
// bakeDiscreteZoomPath (L/gesture-math.test.ts, SPEC B.8)
// ---------------------------------------------------------------------------

#[test]
fn bake_discrete_zoom_path_returns_none_for_a_degenerate_zero_zoom_delta() {
    assert_eq!(
        discrete(pose(2.0, 0.0, 0.0), pose(2.0, 0.0, 0.0), None, 300.0),
        None
    );
    assert_eq!(
        discrete(pose(2.0, 0.0, 0.0), pose(2.0, 10.0, 0.0), Some(1.0), 300.0),
        None
    );
}

#[test]
fn bake_discrete_zoom_path_from_rest_reproduces_the_css_ease_in_out_curve() {
    let baked = discrete(pose(1.0, 0.0, 0.0), pose(2.0, 0.0, 0.0), None, 300.0).unwrap();
    close(baked.duration_ms, 300.0);
    let mut prev = 1.0;
    for p in &baked.path {
        assert!(p.zoom > prev);
        assert!(p.zoom <= 2.0 + 1e-9);
        prev = p.zoom;
    }
    let mid_idx = baked
        .offsets
        .iter()
        .position(|o| (o - 0.5).abs() < 1e-9)
        .unwrap();
    close(baked.path[mid_idx].zoom, 1.5);
    assert!(baked.path[0].zoom - 1.0 < 0.01);
}

#[test]
fn bake_discrete_zoom_path_zoom_out_is_the_mirror_motion() {
    let baked = discrete(pose(2.0, 0.0, 0.0), pose(1.0, 0.0, 0.0), None, 300.0).unwrap();
    let mut prev = 2.0;
    for p in &baked.path {
        assert!(p.zoom < prev);
        prev = p.zoom;
    }
}

#[test]
fn bake_discrete_zoom_path_carried_velocity_makes_early_progress_faster() {
    let from = pose(1.4, 0.0, 0.0);
    let to = pose(4.0, 0.0, 0.0);
    let cold = discrete(from, to, None, 300.0).unwrap();
    let carried = discrete(from, to, Some(3.0), 300.0).unwrap();
    assert!(carried.path[0].zoom > cold.path[0].zoom);
}

#[test]
fn bake_discrete_zoom_path_large_carried_velocity_overshoots_and_eases_back() {
    let baked = discrete(pose(1.8, 0.0, 0.0), pose(2.0, 0.0, 0.0), Some(8.0), 300.0).unwrap();
    let max_zoom = baked.path.iter().fold(f64::MIN, |m, p| m.max(p.zoom));
    assert!(max_zoom > 2.0);
    assert!(max_zoom < 2.2);
    let last = baked.path[baked.path.len() - 1];
    assert!((last.zoom - 2.0).abs() < 0.01);
}

#[test]
fn bake_discrete_zoom_path_offsets_ride_the_focal_stable_matrix_lerp_line() {
    let from = pose(1.0, 0.0, 0.0);
    let to = pose(2.0, -50.0, 0.0);
    for v_zoom in [0.0, 5.0] {
        let baked = discrete(from, to, Some(v_zoom), 300.0).unwrap();
        for p in &baked.path {
            let t = (p.zoom - from.zoom) / (to.zoom - from.zoom);
            close(p.offset_x, (-100.0 * t) / p.zoom);
        }
    }
}

#[test]
fn bake_discrete_zoom_path_emits_offsets_aligned_with_the_path() {
    for v_zoom in [0.0, 3.0] {
        let baked = discrete(
            pose(1.0, 0.0, 0.0),
            pose(4.0, 0.0, 0.0),
            Some(v_zoom),
            300.0,
        )
        .unwrap();
        assert_eq!(baked.offsets.len(), baked.path.len());
        let mut prev = 0.0;
        for t in &baked.offsets {
            assert!(*t > prev);
            assert!(*t < 1.0);
            prev = *t;
        }
    }
}

// ---------------------------------------------------------------------------
// lerpSettlePoseMatrix (private in TS, exposed for the pose controller)
// ---------------------------------------------------------------------------

#[test]
fn lerp_settle_pose_matrix_matches_css_matrix_interpolation() {
    let a = pose(1.0, 0.0, 0.0);
    let b = pose(2.0, -50.0, 0.0);
    let mid = lerp_settle_pose_matrix(a, b, 0.5);
    close(mid.zoom, 1.5);
    close(mid.offset_x, -50.0 / 1.5);
    close(mid.offset_y, 0.0);
}

#[test]
fn lerp_settle_pose_matrix_returns_the_endpoints() {
    let a = pose(1.0, 10.0, -5.0);
    let b = pose(2.0, -50.0, 20.0);
    let start = lerp_settle_pose_matrix(a, b, 0.0);
    close(start.zoom, 1.0);
    close(start.offset_x, 10.0);
    close(start.offset_y, -5.0);
    let end = lerp_settle_pose_matrix(a, b, 1.0);
    close(end.zoom, 2.0);
    close(end.offset_x, -50.0);
    close(end.offset_y, 20.0);
}

#[test]
fn lerp_settle_pose_matrix_extrapolates_and_falls_back_to_b() {
    let a = pose(1.0, 0.0, 0.0);
    let b = pose(2.0, -50.0, 0.0);
    let over = lerp_settle_pose_matrix(a, b, 2.0);
    close(over.zoom, 3.0);
    close(over.offset_x, -200.0 / 3.0);
    // z = 1 + (2 - 1) * (-1) = 0 -> not > 0 -> returns b unchanged.
    let back = lerp_settle_pose_matrix(a, b, -1.0);
    assert_eq!(back, b);
}

// ---------------------------------------------------------------------------
// SPEC Appendix B.2 - elastic, rubber band, perceptibility
// ---------------------------------------------------------------------------

#[test]
fn b2_elastic_clamp_vectors() {
    close(elastic_clamp(3.0, 1.0, 4.0, ELASTIC_FACTOR), 3.0);
    close(elastic_clamp(1.0, 1.0, 4.0, ELASTIC_FACTOR), 1.0);
    close(elastic_clamp(4.0, 1.0, 4.0, ELASTIC_FACTOR), 4.0);
    close(elastic_clamp(5.0, 1.0, 4.0, ELASTIC_FACTOR), 4.2);
    close(elastic_clamp(0.0, 1.0, 4.0, ELASTIC_FACTOR), 0.8);
    close(elastic_clamp(5.0, 1.0, 4.0, 0.5), 4.5);
    close(elastic_clamp(8.0, 1.0, 4.0, ELASTIC_FACTOR), 4.8);
    close(elastic_clamp(0.5, 1.0, 4.0, ELASTIC_FACTOR), 0.9);
}

#[test]
fn b2_invert_elastic_clamp_vectors() {
    close(invert_elastic_clamp(4.2, 1.0, 4.0, ELASTIC_FACTOR), 5.0);
    close(invert_elastic_clamp(0.9, 1.0, 4.0, ELASTIC_FACTOR), 0.5);
    close(invert_elastic_clamp(4.8, 1.0, 4.0, ELASTIC_FACTOR), 8.0);
    close(invert_elastic_clamp(2.0, 1.0, 4.0, ELASTIC_FACTOR), 2.0);
    close(invert_elastic_clamp(5.0, 1.0, 4.0, 0.0), 4.0);
}

#[test]
fn b2_is_perceptible_zoom_snapback_vectors() {
    assert!(!is_perceptible_zoom_snapback(2.0, 1.0, 4.0));
    assert!(!is_perceptible_zoom_snapback(1.0, 1.0, 4.0));
    assert!(!is_perceptible_zoom_snapback(4.0, 1.0, 4.0));
    assert!(!is_perceptible_zoom_snapback(4.00001, 1.0, 4.0));
    assert!(!is_perceptible_zoom_snapback(4.0396, 1.0, 4.0));
    assert!(!is_perceptible_zoom_snapback(0.999, 1.0, 4.0));
    assert!(is_perceptible_zoom_snapback(4.2, 1.0, 4.0));
    assert!(is_perceptible_zoom_snapback(0.9, 1.0, 4.0));
    assert!(is_perceptible_zoom_snapback(0.98, 1.0, 4.0));
    assert!(!is_perceptible_zoom_snapback(4.02, 1.0, 4.0));
    assert!(is_perceptible_zoom_snapback(4.05, 1.0, 4.0));
}

#[test]
fn b2_rubber_band_distance_vectors() {
    close(rubber_band_distance(0.0, 400.0, RUBBER_BAND_CONSTANT), 0.0);
    close(
        rubber_band_distance(-10.0, 400.0, RUBBER_BAND_CONSTANT),
        0.0,
    );
    close(rubber_band_distance(50.0, 0.0, RUBBER_BAND_CONSTANT), 0.0);
    close(
        rubber_band_distance(100.0, 400.0, RUBBER_BAND_CONSTANT),
        26.1682243,
    );
    close(
        rubber_band_distance(1e9, 400.0, RUBBER_BAND_CONSTANT),
        399.9994286,
    );
    close(
        rubber_band_distance(20.0, 400.0, RUBBER_BAND_CONSTANT),
        5.522682446,
    );
    close(
        rubber_band_distance(10.0, 64.0, RUBBER_BAND_CONSTANT),
        2.682634731,
    );
    close(
        rubber_band_distance(50.0, 64.0, RUBBER_BAND_CONSTANT),
        11.48717949,
    );
    close(
        rubber_band_distance(100.0, 32.0, RUBBER_BAND_CONSTANT),
        14.93333333,
    );
}

#[test]
fn b2_rubber_band_clamp_vectors() {
    close(
        rubber_band_clamp(3.0, 1.0, 4.0, 400.0, RUBBER_BAND_CONSTANT),
        3.0,
    );
    close(
        rubber_band_clamp(104.0, 1.0, 4.0, 400.0, RUBBER_BAND_CONSTANT),
        30.1682243,
    );
    close(
        rubber_band_clamp(-99.0, 1.0, 4.0, 400.0, RUBBER_BAND_CONSTANT),
        -25.1682243,
    );
    close(
        rubber_band_clamp(230.0, -200.0, 200.0, 57.6, RUBBER_BAND_CONSTANT),
        207.3309091,
    );
    close(
        rubber_band_clamp(-260.0, -200.0, 200.0, 32.0, RUBBER_BAND_CONSTANT),
        -211.0163934,
    );
}

#[test]
fn b2_rubber_band_pan_dimension_vectors() {
    close(
        rubber_band_pan_dimension(400.0, 2.0, RUBBER_BAND_DIMENSION_FACTOR),
        32.0,
    );
    close(
        rubber_band_pan_dimension(400.0, 2.0, RUBBER_BAND_DIMENSION_FACTOR_MOUSE),
        18.0,
    );
    close(
        rubber_band_pan_dimension(1000.0, 1.5, RUBBER_BAND_DIMENSION_FACTOR),
        106.6666667,
    );
    close(
        rubber_band_pan_dimension(0.0, 2.0, RUBBER_BAND_DIMENSION_FACTOR),
        0.0,
    );
    close(
        rubber_band_pan_dimension(400.0, 0.0, RUBBER_BAND_DIMENSION_FACTOR),
        0.0,
    );
}

#[test]
fn b2_rubber_band_screen_space_vectors() {
    let a = rubber_band_distance(
        80.0 / 1.5,
        rubber_band_pan_dimension(400.0, 1.5, RUBBER_BAND_DIMENSION_FACTOR),
        RUBBER_BAND_CONSTANT,
    ) * 1.5;
    let b = rubber_band_distance(
        80.0 / 3.0,
        rubber_band_pan_dimension(400.0, 3.0, RUBBER_BAND_DIMENSION_FACTOR),
        RUBBER_BAND_CONSTANT,
    ) * 3.0;
    close(a, 16.59259259);
    close(b, 16.59259259);
}

#[test]
fn b2_elastic_clamp_symmetric_vectors() {
    close(elastic_clamp_symmetric(10.0, 20.0, ELASTIC_FACTOR), 10.0);
    close(elastic_clamp_symmetric(-20.0, 20.0, ELASTIC_FACTOR), -20.0);
    close(elastic_clamp_symmetric(30.0, 20.0, ELASTIC_FACTOR), 22.0);
    close(elastic_clamp_symmetric(-30.0, 20.0, ELASTIC_FACTOR), -22.0);
}

// ---------------------------------------------------------------------------
// SPEC Appendix B.3 - pan geometry
// ---------------------------------------------------------------------------

#[test]
fn b3_max_pan_offset_vectors() {
    close(max_pan_offset(100.0, 200.0, 1.0), 0.0);
    close(max_pan_offset(200.0, 200.0, 2.0), 50.0);
    close(max_pan_offset(300.0, 400.0, 2.0), 50.0);
}

#[test]
fn b3_clamp_offset_vectors() {
    let a = clamp_offset(1000.0, -1000.0, 200.0, 200.0, 200.0, 200.0, 2.0);
    close(a.x, 50.0);
    close(a.y, -50.0);
    let b = clamp_offset(10.0, -20.0, 200.0, 200.0, 200.0, 200.0, 2.0);
    close(b.x, 10.0);
    close(b.y, -20.0);
    let c = clamp_offset(30.0, 30.0, 100.0, 100.0, 200.0, 200.0, 1.0);
    close(c.x, 0.0);
    close(c.y, 0.0);
}

#[test]
fn b3_pan_offset_range_vectors() {
    assert_range(
        pan_offset_range(200.0, 2.0, 0.0, 200.0, 100.0, 1.0),
        -50.0,
        50.0,
        true,
    );
    assert_range(
        pan_offset_range(100.0, 1.0, 0.0, 200.0, 100.0, 1.0),
        0.0,
        0.0,
        false,
    );
    assert_range(
        pan_offset_range(300.0, 2.0, 0.0, 400.0, 180.0, 1.0),
        -40.0,
        60.0,
        true,
    );
    assert_range(
        pan_offset_range(300.0, 2.0, 0.0, 400.0, 200.0, 1.0),
        -50.0,
        50.0,
        true,
    );
    assert_range(
        pan_offset_range(200.0, 1.5, 0.0, 400.0, 180.0, 1.0),
        5.0,
        5.0,
        false,
    );
    assert_range(
        pan_offset_range(200.0, 2.0, 0.0, 400.0, 180.0, 1.0),
        10.0,
        10.0,
        false,
    );
    assert_range(
        pan_offset_range(200.0, 2.0125, 0.0, 400.0, 180.0, 1.0),
        9.316770186,
        10.55900621,
        true,
    );
    assert_range(
        pan_offset_range(0.0, 2.0, 0.0, 400.0, 200.0, 1.0),
        0.0,
        0.0,
        false,
    );
    assert_range(
        pan_offset_range(200.0, 0.0, 0.0, 400.0, 200.0, 1.0),
        0.0,
        0.0,
        false,
    );
    assert_range(
        pan_offset_range(200.0, 2.5, 0.0, 400.0, 180.0, 1.0),
        -12.0,
        28.0,
        true,
    );
    assert_range(
        pan_offset_range(800.0, 1.0, 0.0, 1000.0, 500.0, 1.0),
        0.0,
        0.0,
        false,
    );
    assert_range(
        pan_offset_range(800.0, 1.25, 0.0, 1000.0, 480.0, 1.0),
        16.0,
        16.0,
        false,
    );
}

#[test]
fn b3_clamp_offset_to_viewport_vectors() {
    let square = rect_like(0.0, 0.0, 200.0, 200.0);
    let a = clamp_offset_to_viewport(1000.0, -1000.0, 200.0, 200.0, 2.0, square, square, 1.0);
    close(a.x, 50.0);
    close(a.y, -50.0);
    assert!(a.overflows_x);
    assert!(a.overflows_y);

    let viewport = rect_like(0.0, 0.0, 400.0, 400.0);
    let stage = rect_like(0.0, 0.0, 400.0, 360.0);
    let b = clamp_offset_to_viewport(50.0, 30.0, 200.0, 200.0, 2.5, viewport, stage, 1.0);
    close(b.x, 20.0);
    close(b.y, 28.0);
    assert!(b.overflows_x);
    assert!(b.overflows_y);
}

// ---------------------------------------------------------------------------
// SPEC Appendix B.4 - zoom stepping, focal math, pinch
// ---------------------------------------------------------------------------

#[test]
fn b4_scale_zoom_vectors() {
    close(scale_zoom(1.0, 100.0, 100.0), 2.0);
    close(scale_zoom(2.0, -100.0, 100.0), 1.0);
    close(scale_zoom(1.0, 100000.0, 100.0), 2.0);
    close(scale_zoom(4.0, -100000.0, 100.0), 2.0);
    close(scale_zoom(3.0, 0.0, 100.0), 3.0);
    close(scale_zoom(1.0, 4.0, 100.0), 1.04);
    close(scale_zoom(1.0, -4.0, 100.0), 0.9615384615);
    close(scale_zoom(2.0, 10.0, 100.0), 2.2);
    close(scale_zoom(1.0, 3.0, 0.0), 2.0);
}

#[test]
fn b4_is_trackpad_pinch_wheel_vectors() {
    assert!(is_trackpad_pinch_wheel(true, false));
    assert!(!is_trackpad_pinch_wheel(true, true));
    assert!(!is_trackpad_pinch_wheel(false, false));
    assert!(!is_trackpad_pinch_wheel(false, true));
}

#[test]
fn b4_compute_max_zoom_vectors() {
    close(compute_max_zoom(4000.0, 3000.0, 0.0, 0.0, 1.0, 4.0), 4.0);
    close(compute_max_zoom(800.0, 400.0, 200.0, 200.0, 1.0, 4.0), 4.0);
    close(compute_max_zoom(210.0, 210.0, 200.0, 200.0, 1.0, 4.0), 2.0);
    close(
        compute_max_zoom(4000.0, 3000.0, 1000.0, 800.0, 1.0, 4.0),
        4.0,
    );
}

#[test]
fn b4_pinch_pan_offset_vectors() {
    close(pinch_pan_offset(10.0, 50.0, 2.0, 50.0, 3.0), 1.666666667);
    close(pinch_pan_offset(10.0, 40.0, 2.0, 40.0, 2.0), 10.0);
    close(pinch_pan_offset(0.0, 20.0, 2.0, 80.0, 2.0), 30.0);
    close(pinch_pan_offset(0.0, 0.0, 1.0, 40.0, 2.0), 20.0);
    close(pinch_pan_offset(7.0, 10.0, 0.0, 20.0, 2.0), 7.0);
    close(pinch_pan_offset(7.0, 10.0, 2.0, 20.0, 0.0), 7.0);
}

#[test]
fn b4_focal_offset_vectors() {
    close(focal_offset(10.0, 50.0, 2.0, 2.0), 10.0);
    close(focal_offset(0.0, 100.0, 1.0, 2.0), -50.0);
    close(focal_offset(0.0, 100.0, 2.0, 1.0), 50.0);
    close(focal_offset(0.0, 80.0, 4.0, 4.8), -3.333333333);
}

#[test]
fn b4_project_focal_zoom_vectors() {
    let wide = MinMax {
        min: -100.0,
        max: 100.0,
    };
    let a = project_focal_zoom(2.0, 0.0, 0.0, 1.5, 80.0, 0.0, wide, wide);
    close(a.zoom, 1.5);
    close(a.offset_x, 13.33333333);
    close(a.offset_y, 0.0);

    let b = project_focal_zoom(
        3.0,
        40.0,
        0.0,
        1.2,
        200.0,
        0.0,
        MinMax {
            min: -20.0,
            max: 20.0,
        },
        MinMax { min: 0.0, max: 0.0 },
    );
    close(b.zoom, 1.2);
    close(b.offset_x, 20.0);
    close(b.offset_y, 0.0);

    let c = project_focal_zoom(
        1.0,
        0.0,
        0.0,
        2.0,
        100.0,
        -50.0,
        MinMax {
            min: -250.0,
            max: 250.0,
        },
        MinMax { min: 0.0, max: 0.0 },
    );
    close(c.zoom, 2.0);
    close(c.offset_x, -50.0);
    close(c.offset_y, 0.0);
}

#[test]
fn b4_pinch_zoom_vectors() {
    close(pinch_zoom(1.0, 100.0, 200.0), 2.0);
    close(pinch_zoom(2.0, 200.0, 100.0), 1.0);
}

#[test]
fn b4_double_tap_target_zoom_vectors() {
    close(double_tap_target_zoom(2.5, 1.0, 4.0, 2.0), 1.0);
    close(double_tap_target_zoom(1.0, 1.0, 4.0, 2.0), 2.0);
    close(double_tap_target_zoom(1.0, 1.0, 1.5, 2.0), 1.5);
    close(double_tap_target_zoom(1.0000001, 1.0, 6.0, 2.0), 1.0);
    close(double_tap_target_zoom(6.0, 1.0, 6.0, 2.0), 1.0);
}

#[test]
fn b4_pinch_finger_alignment_vectors() {
    let m = PINCH_ALIGNMENT_MIN_TRAVEL;
    close(
        pinch_finger_alignment(0.0, 0.0, 40.0, 0.0, 80.0, 0.0, 120.0, 0.0, m).unwrap(),
        1.0,
    );
    close(
        pinch_finger_alignment(40.0, 0.0, 0.0, 0.0, 80.0, 0.0, 120.0, 0.0, m).unwrap(),
        -1.0,
    );
    assert_eq!(
        pinch_finger_alignment(0.0, 0.0, 2.0, 0.0, 80.0, 0.0, 140.0, 0.0, m),
        None
    );
    close(
        pinch_finger_alignment(0.0, 0.0, 10.0, 0.0, 80.0, 0.0, 80.0, 10.0, m).unwrap(),
        0.0,
    );
    close(
        pinch_finger_alignment(0.0, 0.0, 10.0, 0.0, 80.0, 0.0, 90.0, 0.0, m).unwrap(),
        1.0,
    );
}

#[test]
fn b4_pinch_motion_components_vectors() {
    let a = pinch_motion_components(0.0, 0.0, 50.0, 0.0, 80.0, 0.0, 130.0, 0.0);
    close(a.spread, 0.0);
    close(a.pan, 50.0);
    let b = pinch_motion_components(0.0, 0.0, 0.0, 0.0, 80.0, 0.0, 160.0, 0.0);
    close(b.spread, 80.0);
    close(b.pan, 40.0);
    let c = pinch_motion_components(0.0, 0.0, -20.0, 0.0, 80.0, 0.0, 100.0, 0.0);
    close(c.spread, 40.0);
    close(c.pan, 0.0);
    let d = pinch_motion_components(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    close(d.spread, 0.0);
    close(d.pan, 0.0);
}

#[test]
fn b4_is_two_finger_pan_intent_vectors() {
    assert!(is_two_finger_pan_intent(8.0, 40.0, Some(0.95)));
    assert!(!is_two_finger_pan_intent(40.0, 10.0, Some(-0.9)));
    assert!(is_two_finger_pan_intent(10.0, 14.0, None));
    assert!(!is_two_finger_pan_intent(10.0, 13.9, None));
    assert!(!is_two_finger_pan_intent(10.38, 14.0, None));
    assert!(is_two_finger_pan_intent(10.37, 14.0, None));
}

#[test]
fn b4_pinch_engage_spread_vectors() {
    close(pinch_engage_spread(80.0, true), 28.0);
    close(pinch_engage_spread(80.0, false), 10.0);
    close(pinch_engage_spread(300.0, true), 42.0);
}

#[test]
fn b4_resolve_pinch_zoom_table() {
    // (initialZoom, initialDistance, currentDistance, engaged, alignment, panTravel,
    //  -> zoom, engaged, baseline)
    type Row = (f64, f64, f64, bool, Option<f64>, f64, f64, bool, f64);
    let rows: [Row; 9] = [
        (2.0, 80.0, 92.0, false, Some(0.95), 50.0, 2.0, false, 80.0),
        (2.0, 80.0, 160.0, false, Some(-1.0), 0.0, 4.0, true, 80.0),
        (
            2.0,
            80.0,
            109.0,
            false,
            Some(0.95),
            40.0,
            2.018518519,
            true,
            108.0,
        ),
        (
            1.0,
            200.0,
            211.0,
            false,
            Some(-1.0),
            5.0,
            1.055,
            true,
            200.0,
        ),
        (1.0, 200.0, 210.0, false, Some(-1.0), 5.0, 1.0, false, 200.0),
        (
            1.0,
            200.0,
            160.0,
            false,
            Some(0.9),
            60.0,
            0.9302325581,
            true,
            172.0,
        ),
        (
            1.0,
            300.0,
            350.0,
            false,
            Some(0.7),
            60.0,
            1.023391813,
            true,
            342.0,
        ),
        (
            1.0,
            300.0,
            350.0,
            true,
            Some(0.7),
            60.0,
            1.166666667,
            true,
            300.0,
        ),
        (1.0, 0.0, 50.0, false, None, 0.0, 1.0, false, 1.0),
    ];
    for (i, row) in rows.iter().enumerate() {
        let r = resolve(row.0, row.1, row.2, row.3, row.4, row.5);
        close(r.zoom, row.6);
        assert_eq!(r.engaged, row.7, "row {i} engaged");
        close(r.baseline_distance, row.8);
    }
}

// ---------------------------------------------------------------------------
// SPEC Appendix B.5 - momentum velocity
// ---------------------------------------------------------------------------

#[test]
fn b5_momentum_velocity_table() {
    let a = compute_momentum_velocity(
        &[sample(0.0, 0.0, 0.0), sample(100.0, 0.0, 100.0)],
        2.0,
        50.0,
    )
    .unwrap();
    close(a.vx, 500.0);
    close(a.vy, 0.0);

    assert_eq!(
        compute_momentum_velocity(&[sample(0.0, 0.0, 0.0), sample(5.0, 0.0, 100.0)], 1.0, 50.0),
        None
    );
    assert_eq!(
        compute_momentum_velocity(&[sample(0.0, 0.0, 0.0), sample(3.0, 4.0, 100.0)], 1.0, 50.0),
        None
    );

    let b = compute_momentum_velocity(
        &[sample(0.0, 0.0, 0.0), sample(3.0, 4.01, 100.0)],
        1.0,
        50.0,
    )
    .unwrap();
    close(b.vx, 30.0);
    close(b.vy, 40.1);

    let c = compute_momentum_velocity(
        &[
            sample(0.0, 0.0, 0.0),
            sample(20.0, 0.0, 16.0),
            sample(60.0, 10.0, 48.0),
        ],
        3.0,
        50.0,
    )
    .unwrap();
    close(c.vx, 416.6666667);
    close(c.vy, 69.44444444);

    assert_eq!(
        compute_momentum_velocity(&[sample(0.0, 0.0, 10.0)], 1.0, 50.0),
        None
    );
    assert_eq!(
        compute_momentum_velocity(
            &[sample(0.0, 0.0, 10.0), sample(10.0, 0.0, 10.0)],
            1.0,
            50.0
        ),
        None
    );
}

#[test]
fn b5_momentum_target_table() {
    let a = compute_momentum_target(
        &[sample(0.0, 0.0, 0.0), sample(100.0, 0.0, 100.0)],
        0.0,
        0.0,
        2.0,
        300.0,
        50.0,
    )
    .unwrap();
    close(a.0, 150.0);
    close(a.1, 0.0);

    let b = compute_momentum_target(
        &[sample(0.0, 0.0, 0.0), sample(0.0, 100.0, 100.0)],
        10.0,
        20.0,
        1.0,
        300.0,
        50.0,
    )
    .unwrap();
    close(b.0, 10.0);
    close(b.1, 320.0);
}

// ---------------------------------------------------------------------------
// SPEC Appendix B.6 - integrator (dt = 1/60)
// ---------------------------------------------------------------------------

#[test]
fn b6_step_pan_physics_axis_vectors() {
    let dt = 1.0 / 60.0;

    let a = step_default(axis(0.0, 400.0, -100.0, 100.0, true), dt);
    close(a.position, 6.320426257);
    close(a.velocity, 379.2255754);
    assert!(!a.settled);

    let b = step_default(axis(0.0, 300.0, -100.0, 100.0, true), dt);
    close(b.position, 4.740319692);
    close(b.velocity, 284.4191815);
    assert!(!b.settled);

    let c = step_default(axis(0.0, 500.0, 0.0, 0.0, false), dt);
    close(c.position, 0.0);
    close(c.velocity, 0.0);
    assert!(c.settled);

    let d = step_default(axis(130.0, 0.0, -100.0, 100.0, true), dt);
    close(d.position, 126.0);
    close(d.velocity, -240.0);
    assert!(!d.settled);

    let e = step_default(axis(-130.0, 0.0, -100.0, 100.0, true), dt);
    close(e.position, -126.0);
    close(e.velocity, 240.0);
    assert!(!e.settled);

    let f = step_default(axis(0.0, 11.9, -100.0, 100.0, true), dt);
    close(f.position, 0.1880326811);
    close(f.velocity, 0.0);
    assert!(f.settled);

    let g = step_default(axis(99.0, 600.0, -100.0, 100.0, true), dt);
    close(g.position, 108.4806394);
    close(g.velocity, 568.8383631);
    assert!(!g.settled);

    let h = step_pan_physics_axis(
        axis(6.0, 0.0, 4.0, 4.0, false),
        dt,
        3.2,
        600.0,
        49.0,
        0.08,
        0.001,
    );
    close(h.position, 5.666666667);
    close(h.velocity, -20.0);
    assert!(!h.settled);

    let i = step_default(axis(0.0, 0.0, -1.0, 1.0, true), dt);
    close(i.position, 0.0);
    close(i.velocity, 0.0);
    assert!(i.settled);
}

#[test]
fn b6_step_pan_physics_axis_sequence_bounce_peak_and_twelve_steps() {
    let dt = 1.0 / 60.0;
    let mut state = axis(100.0, 600.0, -100.0, 100.0, true);
    let mut peak = state.position;
    let mut first: Vec<PanPhysicsAxisResult> = Vec::new();
    let mut last = step_default(state, dt);
    for i in 0..12 {
        let step = step_default(state, dt);
        state.position = step.position;
        state.velocity = step.velocity;
        peak = peak.max(state.position);
        if i < 3 {
            first.push(step);
        }
        last = step;
    }
    close(peak, 110.7447246);
    close(last.position, 101.396043);
    close(last.velocity, -20.93663127);
    assert!(!last.settled);
    close(first[0].position, 109.4806394);
    close(first[0].velocity, 568.8383631);
    close(first[1].position, 110.7447246);
    close(first[1].velocity, 75.84511508);
    close(first[2].position, 109.6491841);
    close(first[2].velocity, -65.73243307);
}

#[test]
fn b6_step_pan_physics_axis_sequence_mouse_spring_settle() {
    let dt = 1.0 / 60.0;
    let seq = run_axis(
        axis(130.0, 0.0, -100.0, 100.0, true),
        dt,
        spring_mouse(),
        3.2,
        200,
    );
    assert!(seq.settled);
    assert_eq!(seq.frames, 28);
    close(seq.last.position, 100.0663182);
    close(seq.last.velocity, 0.0);
    close(seq.first[0].position, 126.0);
    close(seq.first[0].velocity, -240.0);
    close(seq.first[1].position, 121.4666667);
    close(seq.first[1].velocity, -272.0);
    close(seq.first[2].position, 117.3955556);
    close(seq.first[2].velocity, -244.2666667);
}

#[test]
fn b6_step_pan_physics_axis_sequence_touch_spring_settle() {
    let dt = 1.0 / 60.0;
    let seq = run_axis(
        axis(130.0, 0.0, -100.0, 100.0, true),
        dt,
        spring_touch(),
        3.2,
        200,
    );
    assert!(seq.settled);
    assert_eq!(seq.frames, 42);
    close(seq.last.position, 100.0714363);
    close(seq.last.velocity, 0.0);
    close(seq.first[0].position, 128.25);
    close(seq.first[0].velocity, -105.0);
    close(seq.first[1].position, 125.7270833);
    close(seq.first[1].velocity, -151.375);
    close(seq.first[2].position, 122.9648785);
    close(seq.first[2].velocity, -165.7322917);
}

#[test]
fn b6_step_pan_physics_axis_sequence_unbounded_coast_settle() {
    let dt = 1.0 / 60.0;
    let seq = run_axis(
        axis(0.0, 800.0, -1000.0, 1000.0, true),
        dt,
        spring_mouse(),
        3.2,
        200,
    );
    assert!(seq.settled);
    assert_eq!(seq.frames, 79);
    close(seq.last.position, 239.7911187);
    close(seq.last.velocity, 0.0);
    close(seq.first[0].position, 12.64085251);
    close(seq.first[0].velocity, 758.4511508);
    close(seq.first[1].position, 24.62518893);
    close(seq.first[1].velocity, 719.0601852);
    close(seq.first[2].position, 35.98710612);
    close(seq.first[2].velocity, 681.7150312);
}

#[test]
fn b6_step_pan_physics_axis_sequence_keyboard_impulse_settle() {
    let dt = 1.0 / 60.0;
    let seq = run_axis(
        axis(0.0, -262.0, -1000.0, 1000.0, true),
        dt,
        spring_mouse(),
        KEYBOARD_PAN_FRICTION,
        200,
    );
    assert!(seq.settled);
    assert_eq!(seq.frames, 38);
    close(seq.last.position, -48.12938606);
    close(seq.last.velocity, 0.0);
}

#[test]
fn b6_step_pan_physics_axis_sequence_zoom_spring_settle() {
    // The zoom snap runs with the zoom spring (600 / 49) and the zoom stop
    // thresholds 0.08 / 0.001, not the pan defaults.
    let dt = 1.0 / 60.0;
    let seed = zoom_snap_seed_velocity(0.8, 1.0);
    close(seed, 4.898979486);
    let mut a = axis(0.8, seed, 1.0, 1.0, false);
    let mut first: Vec<PanPhysicsAxisResult> = Vec::new();
    let mut last = PanPhysicsAxisResult {
        position: a.position,
        velocity: a.velocity,
        settled: false,
    };
    let mut settled_at = 0;
    for i in 0..200 {
        let step = step_pan_physics_axis(
            a,
            dt,
            PAN_PHYSICS_FRICTION,
            ZOOM_SNAP_SPRING.stiffness,
            ZOOM_SNAP_SPRING.damping,
            ZOOM_SNAP_STOP_SPEED,
            ZOOM_SNAP_STOP_DISTANCE,
        );
        if i < 3 {
            first.push(step);
        }
        a.position = step.position;
        a.velocity = step.velocity;
        last = step;
        if step.settled {
            settled_at = i + 1;
            break;
        }
    }
    assert_eq!(settled_at, 22);
    close(last.position, 0.9991366397);
    close(last.velocity, 0.0);
    close(first[0].position, 0.8483024373);
    close(first[0].velocity, 2.898146239);
    close(first[1].position, 0.8824408113);
    close(first[1].velocity, 2.048302437);
    close(first[2].position, 0.9082927113);
    close(first[2].velocity, 1.551114001);
}

#[test]
fn b6_step_pan_physics_axis_dt_zero_is_immediately_settled() {
    let step = step_default(axis(5.0, 3.0, 0.0, 1.0, true), 0.0);
    close(step.position, 5.0);
    close(step.velocity, 3.0);
    assert!(step.settled);
}

#[test]
fn b6_zoom_snap_seed_velocity_vectors() {
    close(zoom_snap_seed_velocity(6.0, 4.0), -48.98979486);
    close(zoom_snap_seed_velocity(1.0, 1.0), 0.0);
}

// ---------------------------------------------------------------------------
// SPEC Appendix B.7 - bakeSettlePath
// ---------------------------------------------------------------------------

#[test]
fn b7_bake_settle_zoom_six() {
    let baked = SettleCase::new(6.0).bake().unwrap();
    assert_eq!(baked.path.len(), 31);
    close(baked.duration_ms, 533.3333333);
    close(baked.zoom, 4.0);
    close(baked.offset_x, 0.0);
    close(baked.offset_y, 0.0);
    close_slice(
        &zooms(&baked)[..3],
        &[5.516975627, 5.175591887, 4.917072887],
    );
    let last = baked.path[30];
    close(last.zoom, 4.000947674);
    close_slice(&baked.offsets[..2], &[0.03125, 0.0625]);
    close(baked.offsets[30], 0.96875);
}

#[test]
fn b7_bake_settle_zoom_six_full_path() {
    let baked = SettleCase::new(6.0).bake().unwrap();
    let expected = [
        5.516975627,
        5.175591887,
        4.917072887,
        4.716832256,
        4.560649431,
        4.438574341,
        4.343098185,
        4.268411192,
        4.209983378,
        4.164274382,
        4.128515336,
        4.100540288,
        4.078654815,
        4.061533342,
        4.048138848,
        4.03766005,
        4.029462262,
        4.023048957,
        4.018031692,
        4.014106578,
        4.011035877,
        4.008633603,
        4.006754252,
        4.005283996,
        4.004133783,
        4.003233946,
        4.002529985,
        4.001979262,
        4.001548419,
        4.001211361,
        4.000947674,
    ];
    assert_eq!(baked.path.len(), expected.len());
    for (i, p) in baked.path.iter().enumerate() {
        close(p.zoom, expected[i]);
        close(p.offset_x, 0.0);
    }
    for (i, o) in baked.offsets.iter().enumerate() {
        close(*o, (i + 1) as f64 / 32.0);
    }
}

#[test]
fn b7_bake_settle_zoom_six_with_carried_vz() {
    let mut c = SettleCase::new(6.0);
    c.vz = Some(-1.0);
    let baked = c.bake().unwrap();
    assert_eq!(baked.path.len(), 32);
    close(baked.duration_ms, 550.0);
    close(baked.zoom, 4.0);
    close(baked.offset_x, 0.0);
    close(baked.offset_y, 0.0);
    close_slice(
        &zooms(&baked)[..3],
        &[5.663611111, 5.324671296, 5.041753781],
    );
    close(baked.path[31].zoom, 4.000845091);
    close_slice(&baked.offsets[..2], &[0.0303030303, 0.06060606061]);
    close(baked.offsets[31], 0.9696969697);
}

#[test]
fn b7_bake_settle_overscrolled_pan() {
    let mut c = SettleCase::new(2.0);
    c.offset_x = 280.0;
    let baked = c.bake().unwrap();
    assert_eq!(baked.path.len(), 32);
    close(baked.duration_ms, 550.0);
    close(baked.zoom, 2.0);
    close(baked.offset_x, 200.0);
    close(baked.offset_y, 0.0);
    let first3: Vec<f64> = baked.path[..3].iter().map(|p| p.offset_x).collect();
    close_slice(&first3, &[269.3333333, 257.2444444, 246.3881481]);
    close(baked.path[31].offset_x, 200.0724372);
    close_slice(&baked.offsets[..2], &[0.0303030303, 0.06060606061]);
    close(baked.offsets[31], 0.9696969697);
}

#[test]
fn b7_bake_settle_flick_coast_mouse_spring() {
    let mut c = SettleCase::new(2.0);
    c.vx = 800.0;
    let baked = c.bake().unwrap();
    assert_eq!(baked.path.len(), 50);
    close(baked.duration_ms, 850.0);
    close(baked.zoom, 2.0);
    close(baked.offset_x, 200.0);
    close(baked.offset_y, 0.0);
    let first3: Vec<f64> = baked.path[..3].iter().map(|p| p.offset_x).collect();
    close_slice(&first3, &[12.64085251, 24.62518893, 35.98710612]);
    close(baked.path[49].offset_x, 200.0685862);
    close_slice(&baked.offsets[..2], &[0.01960784314, 0.03921568627]);
    close(baked.offsets[49], 0.9803921569);
}

#[test]
fn b7_bake_settle_flick_coast_touch_spring() {
    let mut c = SettleCase::new(2.0);
    c.vx = 800.0;
    c.spring = spring_touch();
    let baked = c.bake().unwrap();
    assert_eq!(baked.path.len(), 62);
    close(baked.duration_ms, 1050.0);
    close(baked.offset_x, 200.0);
    let first3: Vec<f64> = baked.path[..3].iter().map(|p| p.offset_x).collect();
    close_slice(&first3, &[12.64085251, 24.62518893, 35.98710612]);
    close(baked.path[61].offset_x, 200.0784567);
    close_slice(&baked.offsets[..2], &[0.01587301587, 0.03174603175]);
    close(baked.offsets[61], 0.9841269841);
}

#[test]
fn b7_bake_settle_fast_flick_coast_touch_spring() {
    let mut c = SettleCase::new(2.0);
    c.vx = 3000.0;
    c.spring = spring_touch();
    let baked = c.bake().unwrap();
    assert_eq!(baked.path.len(), 52);
    close(baked.duration_ms, 883.3333333);
    close(baked.offset_x, 200.0);
    let first3: Vec<f64> = baked.path[..3].iter().map(|p| p.offset_x).collect();
    close_slice(&first3, &[47.40319692, 92.3444585, 134.9516479]);
    close(baked.path[51].offset_x, 200.0750899);
    close_slice(&baked.offsets[..2], &[0.01886792453, 0.03773584906]);
    close(baked.offsets[51], 0.9811320755);
}

#[test]
fn b7_bake_settle_fast_flick_coast_mouse_spring() {
    let mut c = SettleCase::new(2.0);
    c.vx = 3000.0;
    let baked = c.bake().unwrap();
    assert_eq!(baked.path.len(), 33);
    close(baked.duration_ms, 566.6666667);
    close(baked.offset_x, 200.0);
    let first3: Vec<f64> = baked.path[..3].iter().map(|p| p.offset_x).collect();
    close_slice(&first3, &[47.40319692, 92.3444585, 134.9516479]);
    close(baked.path[32].offset_x, 200.0724872);
    close_slice(&baked.offsets[..2], &[0.02941176471, 0.05882352941]);
    close(baked.offsets[32], 0.9705882353);
}

#[test]
fn b7_bake_settle_focal_glued_snap_back() {
    let mut c = SettleCase::new(4.8);
    c.offset_x = focal_offset(0.0, 80.0, 4.0, 4.8);
    c.focal = Some((80.0, 0.0));
    let baked = c.bake().unwrap();
    assert_eq!(baked.path.len(), 28);
    close(baked.duration_ms, 483.3333333);
    close(baked.zoom, 4.0);
    close(baked.offset_x, 0.0);
    close(baked.offset_y, 0.0);
    close(baked.path[0].zoom, 4.606790251);
    close(baked.path[0].offset_x, -2.634329838);
    close(baked.path[1].zoom, 4.470236755);
    close(baked.path[1].offset_x, -2.103856152);
    close(baked.path[2].zoom, 4.366829155);
    close(baked.path[2].offset_x, -1.680071017);
    close(baked.path[27].zoom, 4.000791705);
    close(baked.path[27].offset_x, -0.003957740028);
    close_slice(&baked.offsets[..2], &[0.03448275862, 0.06896551724]);
    close(baked.offsets[27], 0.9655172414);
}

#[test]
fn b7_bake_settle_overscrolled_pan_with_zoom_return() {
    let mut c = SettleCase::new(6.0);
    c.offset_x = 600.0;
    let baked = c.bake().unwrap();
    assert_eq!(baked.path.len(), 31);
    close(baked.duration_ms, 533.3333333);
    close(baked.zoom, 4.0);
    close(baked.offset_x, 400.0);
    close(baked.offset_y, 0.0);
    close(baked.path[0].zoom, 5.516975627);
    close(baked.path[0].offset_x, 551.6975627);
    close(baked.path[1].zoom, 5.175591887);
    close(baked.path[1].offset_x, 517.5591887);
    close(baked.path[2].zoom, 4.917072887);
    close(baked.path[2].offset_x, 491.7072887);
    close(baked.path[30].zoom, 4.000947674);
    close(baked.path[30].offset_x, 400.0947674);
    close_slice(&baked.offsets[..2], &[0.03125, 0.0625]);
    close(baked.offsets[30], 0.96875);
}

#[test]
fn b7_bake_settle_letterboxed_axis_does_not_coast() {
    let mut c = SettleCase::new(2.0);
    c.vy = 900.0;
    assert_eq!(c.bake(), None);
}

#[test]
fn b7_bake_settle_letterbox_under_min_zoom() {
    let letterbox = |_zoom: f64| Some((range(0.0, 0.0, false), range(0.0, 0.0, false)));
    let rest_zero = |_zoom: f64, _x: f64, _y: f64| Point::new(0.0, 0.0);
    let baked = bake_settle_path(&BakeSettleInput {
        zoom: 0.8,
        min_zoom: 1.0,
        max_zoom: 4.0,
        vz: None,
        offset_x: 0.0,
        offset_y: 0.0,
        vx: 0.0,
        vy: 0.0,
        pan_spring: spring_mouse(),
        pan_friction: None,
        geometry_at: &letterbox,
        rest_offsets_at: &rest_zero,
        focal_x: Some(80.0),
        focal_y: Some(60.0),
    })
    .unwrap();
    assert_eq!(baked.path.len(), 22);
    close(baked.duration_ms, 383.3333333);
    close(baked.zoom, 1.0);
    close(baked.offset_x, 0.0);
    close(baked.offset_y, 0.0);
    close_slice(
        &zooms(&baked)[..3],
        &[0.8483024373, 0.8824408113, 0.9082927113],
    );
    close(baked.path[21].zoom, 0.9991366397);
    close_slice(&baked.offsets[..2], &[0.04347826087, 0.08695652174]);
    close(baked.offsets[21], 0.9565217391);
}

#[test]
fn b7_bake_settle_wide_range_decimation() {
    let wide_geometry = |zoom: f64| {
        Some((
            range(-5000.0 * zoom, 5000.0 * zoom, true),
            range(0.0, 0.0, false),
        ))
    };
    let wide_rest = |zoom: f64, x: f64, y: f64| {
        Point::new(
            js_clamp(x, -5000.0 * zoom, 5000.0 * zoom),
            js_clamp(y, 0.0, 0.0),
        )
    };
    let baked = bake_settle_path(&BakeSettleInput {
        zoom: 2.0,
        min_zoom: 1.0,
        max_zoom: 4.0,
        vz: None,
        offset_x: 0.0,
        offset_y: 0.0,
        vx: 4000.0,
        vy: 0.0,
        pan_spring: spring_mouse(),
        pan_friction: None,
        geometry_at: &wide_geometry,
        rest_offsets_at: &wide_rest,
        focal_x: None,
        focal_y: None,
    })
    .unwrap();
    assert_eq!(baked.path.len(), 55);
    close(baked.duration_ms, 1833.333333);
    close(baked.zoom, 2.0);
    close(baked.offset_x, 1213.327327);
    close(baked.offset_y, 0.0);
    let first3: Vec<f64> = baked.path[..3].iter().map(|p| p.offset_x).collect();
    close_slice(&first3, &[123.1259447, 233.7946504, 333.2664754]);
    assert!((baked.path[54].offset_x - baked.offset_x).abs() < 0.15);
    close_slice(
        &baked.offsets[..3],
        &[0.01818181818, 0.03636363636, 0.05454545455],
    );
    close(baked.offsets[54], 0.9909090909);
}

#[test]
fn b7_bake_settle_keyboard_pan_friction_five() {
    let mut c = SettleCase::new(2.0);
    c.vx = -262.0;
    c.friction = Some(KEYBOARD_PAN_FRICTION);
    let baked = c.bake().unwrap();
    assert_eq!(baked.path.len(), 38);
    close(baked.duration_ms, 650.0);
    close(baked.zoom, 2.0);
    close(baked.offset_x, -48.12938606);
    close(baked.offset_y, 0.0);
    let first3: Vec<f64> = baked.path[..3].iter().map(|p| p.offset_x).collect();
    close_slice(&first3, &[-4.017527277, -7.713830809, -11.11459423]);
    close(baked.path[37].offset_x, -48.12938606);
    close_slice(&baked.offsets[..2], &[0.02564102564, 0.05128205128]);
    close(baked.offsets[37], 0.9743589744);
}

// ---------------------------------------------------------------------------
// SPEC Appendix B.8 - bakeDiscreteZoomPath (durationMs 300)
// ---------------------------------------------------------------------------

#[test]
fn b8_bake_discrete_from_rest_offsets_and_zooms() {
    let baked = discrete(pose(1.0, 0.0, 0.0), pose(2.0, 0.0, 0.0), None, 300.0).unwrap();
    let expected_offsets = [
        0.03862915039,
        0.07583007813,
        0.111697998,
        0.146328125,
        0.1798156738,
        0.2122558594,
        0.2437438965,
        0.274375,
        0.3042443848,
        0.3334472656,
        0.3620788574,
        0.390234375,
        0.4180090332,
        0.4454980469,
        0.4727966309,
        0.5,
        0.5272033691,
        0.5545019531,
        0.5819909668,
        0.609765625,
        0.6379211426,
        0.6665527344,
        0.6957556152,
        0.725625,
        0.7562561035,
        0.7877441406,
        0.8201843262,
        0.853671875,
        0.888302002,
        0.9241699219,
        0.9613708496,
    ];
    let expected_zooms = [
        1.002868652,
        1.011230469,
        1.024719238,
        1.04296875,
        1.065612793,
        1.092285156,
        1.122619629,
        1.15625,
        1.192810059,
        1.231933594,
        1.273254395,
        1.31640625,
        1.361022949,
        1.406738281,
        1.453186035,
        1.5,
        1.546813965,
        1.593261719,
        1.638977051,
        1.68359375,
        1.726745605,
        1.768066406,
        1.807189941,
        1.84375,
        1.877380371,
        1.907714844,
        1.934387207,
        1.95703125,
        1.975280762,
        1.988769531,
        1.997131348,
    ];
    close_slice(&baked.offsets, &expected_offsets);
    close_slice(&discrete_zooms(&baked), &expected_zooms);
}

#[test]
fn b8_bake_discrete_matrix_offset_path() {
    let baked = discrete(pose(1.0, 0.0, 0.0), pose(2.0, -50.0, 0.0), None, 300.0).unwrap();
    close(baked.path[15].zoom, 1.5);
    close(baked.path[15].offset_x, -33.33333333);
    close(baked.path[15].offset_y, 0.0);
    close(baked.path[0].zoom, 1.002868652);
    close(baked.path[0].offset_x, -0.2860446717);
    close(baked.path[0].offset_y, 0.0);
    close(baked.path[30].zoom, 1.997131348);
    close(baked.path[30].offset_x, -49.92818068);
    for p in &baked.path {
        let t = p.zoom - 1.0;
        close(p.offset_x, (-100.0 * t) / p.zoom);
    }
}

#[test]
fn b8_bake_discrete_large_carried_velocity_bound() {
    let baked = discrete(pose(1.8, 0.0, 0.0), pose(2.0, 0.0, 0.0), Some(8.0), 300.0).unwrap();
    let max_zoom = baked.path.iter().fold(f64::MIN, |m, p| m.max(p.zoom));
    close(max_zoom, 2.007385254);
    let max_idx = baked.path.iter().position(|p| p.zoom == max_zoom).unwrap();
    assert_eq!(max_idx, 20);
    close(baked.path[0].zoom, 1.824035645);
    close(baked.path[30].zoom, 2.000183105);
    for (i, o) in baked.offsets.iter().enumerate() {
        close(*o, (i + 1) as f64 / 32.0);
    }
}

#[test]
fn b8_bake_discrete_carried_velocity_hermite() {
    let baked = discrete(pose(1.0, 0.0, 0.0), pose(4.0, 0.0, 0.0), Some(3.0), 300.0).unwrap();
    close_slice(
        &discrete_zooms(&baked)[..3],
        &[1.03500061, 1.083129883, 1.143453979],
    );
    close_slice(&baked.offsets[..3], &[0.03125, 0.0625, 0.09375]);
}

#[test]
fn b8_bake_discrete_tiny_carried_velocity_uses_the_bezier_branch() {
    let baked = discrete(pose(1.4, 0.0, 0.0), pose(4.0, 0.0, 0.0), Some(0.1), 300.0).unwrap();
    close(baked.offsets[0], 0.03862915039);
    close(baked.path[0].zoom, 1.407458496);
}

#[test]
fn b8_bake_discrete_null_cases() {
    assert_eq!(
        discrete(pose(2.0, 0.0, 0.0), pose(2.0, 0.0, 0.0), None, 300.0),
        None
    );
    assert_eq!(
        discrete(pose(2.0, 0.0, 0.0), pose(2.0, 10.0, 0.0), Some(1.0), 300.0),
        None
    );
    assert_eq!(
        discrete(pose(1.0, 0.0, 0.0), pose(2.0, 0.0, 0.0), None, 0.0),
        None
    );
}

// ---------------------------------------------------------------------------
// JS numeric semantics (GES-003, PLAN §9.2): NaN / ±0 / ±Infinity through the
// guards. The port keeps ramka's negated partial-order comparisons
// (`!(x > 0)`), which also cover NaN; these pin that down.
// ---------------------------------------------------------------------------

#[test]
fn js_guard_negated_comparisons_treat_nan_as_non_positive() {
    // pinchPanOffset / focalOffset: gesture-math.ts:331, :343.
    assert_eq!(pinch_pan_offset(7.0, 10.0, f64::NAN, 20.0, 2.0), 7.0);
    assert_eq!(pinch_pan_offset(7.0, 10.0, 2.0, 20.0, f64::NAN), 7.0);
    assert_eq!(focal_offset(7.0, 10.0, f64::NAN, 2.0), 7.0);

    // projectFocalZoom: gesture-math.ts:362.
    let projected = project_focal_zoom(
        f64::NAN,
        1.0,
        2.0,
        3.0,
        4.0,
        5.0,
        MinMax {
            min: -1.0,
            max: 1.0,
        },
        MinMax {
            min: -1.0,
            max: 1.0,
        },
    );
    assert!(projected.zoom.is_nan());
    assert_eq!(projected.offset_x, 1.0);
    assert_eq!(projected.offset_y, 2.0);

    // resolvePinchZoom: gesture-math.ts:514 -> max(NaN, 1) propagates NaN
    // (Math.max(NaN, 1) === NaN).
    let resolved = resolve(f64::NAN, f64::NAN, 50.0, false, None, 0.0);
    assert!(resolved.zoom.is_nan());
    assert!(resolved.baseline_distance.is_nan());
    assert!(!resolved.engaged);
}

#[test]
fn js_numeric_semantics_keep_signed_zero() {
    // Math.sign(-0) is -0; clampOffset multiplies the zero magnitude by it.
    let clamped = clamp_offset(-0.0, 0.0, 100.0, 100.0, 200.0, 200.0, 1.0);
    assert_eq!(clamped.x, 0.0);
    assert!(clamped.x.is_sign_negative());
    assert_eq!(clamped.y, 0.0);
    assert!(clamped.y.is_sign_positive());

    // In-range values pass through untouched, sign of zero included.
    let elastic = elastic_clamp_symmetric(-0.0, 20.0, ELASTIC_FACTOR);
    assert_eq!(elastic, 0.0);
    assert!(elastic.is_sign_negative());
}

#[test]
fn js_numeric_semantics_scale_zoom_with_infinite_and_nan_deltas() {
    close(scale_zoom(1.0, f64::INFINITY, 100.0), 2.0);
    close(scale_zoom(4.0, f64::NEG_INFINITY, 100.0), 2.0);
    // Math.sign(NaN) === NaN, so the whole step is NaN.
    assert!(scale_zoom(2.0, f64::NAN, 100.0).is_nan());
}

#[test]
fn bake_settle_path_returns_none_when_geometry_is_unavailable() {
    // The TS returns null as soon as geometryAt(input.zoom) is null
    // (gesture-math.ts:744-745), before any arming work.
    let no_geometry = |_zoom: f64| None;
    let rest_zero = |_zoom: f64, _x: f64, _y: f64| Point::new(0.0, 0.0);
    let baked = bake_settle_path(&BakeSettleInput {
        zoom: 6.0,
        min_zoom: 1.0,
        max_zoom: 4.0,
        vz: None,
        offset_x: 0.0,
        offset_y: 0.0,
        vx: 0.0,
        vy: 0.0,
        pan_spring: spring_mouse(),
        pan_friction: None,
        geometry_at: &no_geometry,
        rest_offsets_at: &rest_zero,
        focal_x: None,
        focal_y: None,
    });
    assert_eq!(baked, None);
}
