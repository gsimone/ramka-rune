//! Tests for `morph::*`: L/vt-timing.test.ts, L/vt-morph-radius.test.ts, L/morph-border-radius.test.ts,
//! L/vt-composited-morph.test.ts (pure parts, MOR-022 anchor), L/crossfade.test.ts. Name tests `mor_0xx_…`.
//!
//! Every real number below was produced by executing the reference TypeScript (Bun) — either the module
//! itself (`vt-timing.ts`, `vt-morph-radius.ts`) or a faithful transcription of the sampling loop of
//! `vt-composited-morph.ts:741-813`. Tolerances: relative `1e-9` (absolute `1e-9` near 0).

use super::composited::{
    MorphKeyframe, Xform, build_keyframes, crossfade_opacities, endpoint_from_rects,
    interpolate_keyframes, sample_steps, should_use_crossfade,
};
use super::frame::{Endpoint, MorphPlan, MorphRun};
use super::radius::{
    RadiusBox, compensated_morph_radius_at, parse_morph_radius_list, resolve_morph_border_radius,
};
use super::timing::{MorphEase, morph_timing, preset_timing, protected_spring};
use crate::easing::{CLOSE_DISSOLVE, CubicBezier, ROOT_FADE};
use crate::types::{Crossfade, MorphPreset, Radii, Rect, Size, TriggerId};
use crate::view::{FlightSource, MorphPhase};

fn assert_close(actual: f64, expected: f64) {
    let tol = 1e-9 + 1e-9 * expected.abs();
    assert!(
        (actual - expected).abs() <= tol,
        "expected {expected}, got {actual} (diff {})",
        actual - expected
    );
}

/// `expect(x).toBeCloseTo(expected, digits)` (Jest: tolerance 0.5·10^−digits) — used where the ported
/// ramka test asserts at a fixed decimal precision.
fn assert_close_to(actual: f64, expected: f64, digits: i32) {
    let tol = 0.5 / 10f64.powi(digits);
    assert!(
        (actual - expected).abs() < tol,
        "expected {expected} to {digits} digits, got {actual} (diff {})",
        actual - expected
    );
}

fn assert_radii(actual: Radii, expected: Radii) {
    for c in 0..4 {
        assert_close(actual[c], expected[c]);
    }
}

fn assert_xform(actual: Xform, tx: f64, ty: f64, sx: f64, sy: f64) {
    assert_close(actual.tx, tx);
    assert_close(actual.ty, ty);
    assert_close(actual.sx, sx);
    assert_close(actual.sy, sy);
}

fn default_ease() -> MorphEase {
    preset_timing(MorphPreset::Default).ease
}

/// Placement endpoint (MOR-010) with identity scale.
fn place(w: f64, h: f64, tx: f64, ty: f64) -> Endpoint {
    Endpoint {
        w,
        h,
        sx: 1.0,
        sy: 1.0,
        tx,
        ty,
        radii: [0.0; 4],
    }
}

// ---------------------------------------------------------------------------
// vt-timing.test.ts + MOR-001…004
// ---------------------------------------------------------------------------

#[test]
fn mor_001_resolve_view_transition_timing_maps_none_to_default() {
    // vt-timing.test.ts:16-22: true / undefined / unknown strings → the default preset.
    let default = preset_timing(MorphPreset::Default);
    assert_eq!(super::timing::resolve_view_transition_timing(None), default);
    assert_eq!(default.duration, 360.0);
}

#[test]
fn mor_001_resolves_each_named_preset() {
    // vt-timing.test.ts:24-28 + MOR-001 table.
    let table = [
        (MorphPreset::Default, 360.0),
        (MorphPreset::Snappy, 340.0),
        (MorphPreset::Relaxed, 400.0),
        (MorphPreset::Spring, 450.0),
    ];
    for (preset, duration) in table {
        let spec = super::timing::resolve_view_transition_timing(Some(preset));
        assert_eq!(spec, preset_timing(preset));
        assert_eq!(spec.duration, duration);
    }
    // css easings (TM:151-167).
    assert_eq!(
        preset_timing(MorphPreset::Default).css_easing,
        CubicBezier::new(0.44, 0.58, 0.0, 1.0)
    );
    assert_eq!(
        preset_timing(MorphPreset::Snappy).css_easing,
        CubicBezier::new(0.38, 0.66, 0.0, 1.0)
    );
    assert_eq!(
        preset_timing(MorphPreset::Relaxed).css_easing,
        CubicBezier::new(0.48, 0.5, 0.0, 1.0)
    );
    assert_eq!(
        preset_timing(MorphPreset::Spring).css_easing,
        CubicBezier::new(0.22, 1.0, 0.36, 1.0)
    );
    assert_eq!(
        preset_timing(MorphPreset::Spring).ease,
        MorphEase::ProtectedSpring {
            zeta: 1.0,
            a: 0.22,
            q: 0.08
        }
    );
}

#[test]
fn mor_001_preset_table_invariants() {
    // vt-timing.test.ts:31-45.
    for preset in [
        MorphPreset::Default,
        MorphPreset::Snappy,
        MorphPreset::Relaxed,
        MorphPreset::Spring,
    ] {
        let spec = preset_timing(preset);
        assert_eq!(spec.ease.eval(0.0), 0.0);
        assert_eq!(spec.ease.eval(1.0), 1.0);
        let mid = spec.ease.eval(0.5);
        assert!(mid > 0.0, "{preset:?} mid {mid}");
        assert!(mid < 1.2, "{preset:?} mid {mid}");
        assert!(spec.duration > 0.0);
        assert_eq!(
            spec.css_crossfade_close_easing,
            CubicBezier::new(0.22, 0.0, 0.35, 1.0)
        );
        assert_eq!(spec.css_root_easing, CubicBezier::new(0.16, 1.0, 0.3, 1.0));
    }
}

#[test]
fn mor_002_ease_samples_match_the_typescript() {
    // Executed from L/vt-timing.ts with Bun: VIEW_TRANSITION_PRESETS[p].ease(p).
    let ps = [0.01, 0.1, 0.22, 0.25, 1.0 / 3.0, 0.5, 0.75, 0.9, 0.99];
    let expected: [(MorphPreset, [f64; 9]); 4] = [
        (
            MorphPreset::Default,
            [
                0.013357070806405457,
                0.15415723499740963,
                0.4678248180578775,
                0.5867398890688175,
                0.8017873120361634,
                0.932371438492682,
                0.9886429960604862,
                0.9984614643421148,
                0.9999858727188424,
            ],
        ),
        (
            MorphPreset::Snappy,
            [
                0.017606134107959946,
                0.2045315033820105,
                0.6074697978956128,
                0.7050397432472609,
                0.8466562882199333,
                0.9453132304728794,
                0.9907665702635926,
                0.998751912499926,
                0.9999885606408855,
            ],
        ),
        (
            MorphPreset::Relaxed,
            [
                0.010565010832912773,
                0.12263674311533226,
                0.37299940008843285,
                0.4800041571481716,
                0.7553862765225858,
                0.919517177015358,
                0.9865241549876047,
                0.9981711017125025,
                0.999983188966665,
            ],
        ),
        (
            MorphPreset::Spring,
            [
                0.00016528925619834712,
                0.016528925619834715,
                0.08,
                0.14102831397600557,
                0.4572677427994472,
                0.8626263928729145,
                0.9887611974255254,
                0.9983243111857387,
                0.9998998922002493,
            ],
        ),
    ];
    for (preset, samples) in expected {
        let ease = preset_timing(preset).ease;
        for (p, want) in ps.iter().zip(samples) {
            assert_close(ease.eval(*p), want);
        }
    }
}

#[test]
fn mor_003_protected_spring_windup_and_endpoints() {
    // MOR-003: p ≤ 0 → 0; p ≥ 1 → 1; p < a → q·(p/a)²; p == a → q (the segment starts at 1).
    let ease = preset_timing(MorphPreset::Spring).ease;
    assert_eq!(ease.eval(0.0), 0.0);
    assert_eq!(ease.eval(1.0), 1.0);
    assert_eq!(ease.eval(-0.5), 0.0);
    assert_eq!(ease.eval(1.5), 1.0);
    // q·(0.11/0.22)² = 0.08 · 0.25 = 0.02 exactly.
    assert_eq!(ease.eval(0.11), 0.02);
    assert_eq!(ease.eval(0.22), 0.08);
    // Direct function form (TM:58-85) agrees with the enum arm.
    assert_eq!(protected_spring(1.0, 0.22, 0.08, 0.5), ease.eval(0.5));
    // zeta is clamped into [0.2, 1] (TM:59).
    assert_eq!(
        protected_spring(0.0, 0.22, 0.08, 0.5),
        protected_spring(0.2, 0.22, 0.08, 0.5)
    );
    assert_eq!(
        protected_spring(5.0, 0.22, 0.08, 0.5),
        protected_spring(1.0, 0.22, 0.08, 0.5)
    );
    // Underdamped branch (z < 1) is finite and ends at 1.
    assert_eq!(protected_spring(0.6, 0.22, 0.08, 1.0), 1.0);
    assert!(protected_spring(0.6, 0.22, 0.08, 0.5) > 0.5);
}

#[test]
fn mor_003_protected_spring_constants() {
    // MOR-003: for the shipped preset v ≈ 0.616601, C ≈ 8.583399.
    let q: f64 = 0.08;
    let a: f64 = 0.22;
    let v: f64 = ((2.0 * q) / a) * (1.0 - a) / (1.0 - q);
    let c: f64 = 9.2 - v;
    assert!((v - 0.616601).abs() < 1e-6, "v = {v}");
    assert!((c - 8.583399).abs() < 1e-6, "C = {c}");
}

#[test]
fn sty_030_portal_vars_come_from_the_root_preset() {
    // STY-030 (PRT:95-107): vtDuration = "<D>ms", vtEasing = preset css easing,
    // vtRootEasing = cubic-bezier(0.16,1,0.3,1) — for the Root's preset, morph or not.
    let spec = preset_timing(MorphPreset::Default);
    assert_eq!(spec.duration, 360.0);
    assert_eq!(spec.css_easing, CubicBezier::new(0.44, 0.58, 0.0, 1.0));
    assert_eq!(spec.css_root_easing, ROOT_FADE);
    assert_eq!(
        preset_timing(MorphPreset::Spring).css_root_easing,
        ROOT_FADE
    );
    assert_eq!(
        preset_timing(MorphPreset::Relaxed).css_easing,
        CubicBezier::new(0.48, 0.5, 0.0, 1.0)
    );
}

#[test]
fn mor_001_morph_timing_returns_duration_and_ease() {
    // vt-timing.test.ts:57-73 (fallback + promoted attribute) reduced to the explicit-preset port.
    let (duration, ease) = morph_timing(MorphPreset::Default);
    assert_eq!(duration, 360.0);
    assert_eq!(ease, preset_timing(MorphPreset::Default).ease);
    let (duration, _) = morph_timing(MorphPreset::Relaxed);
    assert_eq!(duration, 400.0);
}

// ---------------------------------------------------------------------------
// vt-morph-radius.test.ts + MOR-041
// ---------------------------------------------------------------------------

#[test]
fn mor_041_parse_morph_radius_list_expands_single_token() {
    // vt-morph-radius.test.ts:28-36.
    assert_eq!(parse_morph_radius_list("28px"), [28.0, 28.0, 28.0, 28.0]);
    assert_eq!(
        parse_morph_radius_list("16px 16px 160px 160px"),
        [16.0, 16.0, 160.0, 160.0]
    );
}

#[test]
fn mor_041_parse_morph_radius_list_shorthand_and_junk() {
    // `[a = 0, b = a, c = a, d = b]` expansion (RAD:31) with the Number.parseFloat filter.
    assert_eq!(parse_morph_radius_list(""), [0.0, 0.0, 0.0, 0.0]);
    assert_eq!(
        parse_morph_radius_list("10px 20px"),
        [10.0, 20.0, 10.0, 20.0]
    );
    assert_eq!(
        parse_morph_radius_list("0px 100px 100px"),
        [0.0, 100.0, 100.0, 100.0]
    );
    // Garbage tokens are dropped, `parseFloat` keeps the numeric prefix.
    assert_eq!(parse_morph_radius_list("16abc 4"), [16.0, 4.0, 16.0, 4.0]);
    // Negative / non-finite tokens are filtered out (RAD:29-30).
    assert_eq!(parse_morph_radius_list("-8px 8px"), [8.0, 8.0, 8.0, 8.0]);
}

#[test]
fn mor_041_compensated_preserves_from_radius_at_q0() {
    // vt-morph-radius.test.ts:38-55: 1.75rem stage (28px on 400×711) → 56px rounded-full.
    let close = RadiusBox {
        w0: 400.0,
        h0: 711.0,
        w: 400.0,
        h: 711.0,
        w1: 56.0,
        h1: 56.0,
    };
    let (r_h, r_v) = compensated_morph_radius_at([28.0; 4], [28.0; 4], 0.0, close);
    // On-screen radii implied by the frozen-box local value (test helper visualAt).
    let visual_h = (r_h[0] * close.w) / close.w1;
    let visual_v = (r_v[0] * close.h) / close.h1;
    assert_close_to(visual_h, 28.0, 2);
    assert_close_to(visual_v, 28.0, 2);
    // Local values in the new box's space: 28·56/400 and 28·56/711.
    assert_close(r_h[0], 3.92);
    assert_close(r_v[0], 2.2053);
}

#[test]
fn mor_041_compensated_preserves_to_radius_at_q1() {
    let close = RadiusBox {
        w0: 400.0,
        h0: 711.0,
        w: 56.0,
        h: 56.0,
        w1: 56.0,
        h1: 56.0,
    };
    let (r_h, r_v) = compensated_morph_radius_at([28.0; 4], [28.0; 4], 1.0, close);
    assert_radii(r_h, [28.0; 4]);
    assert_radii(r_v, [28.0; 4]);
}

#[test]
fn mor_041_compensated_morphs_roundness_mid_close() {
    // vt-morph-radius.test.ts:67-82: absolute-px lerp would hold ~28px (a rectangle); the port
    // interpolates roundness instead.
    let w = (400.0 + 56.0) / 2.0;
    let h = (711.0 + 56.0) / 2.0;
    let bx = RadiusBox {
        w0: 400.0,
        h0: 711.0,
        w,
        h,
        w1: 56.0,
        h1: 56.0,
    };
    let (r_h, r_v) = compensated_morph_radius_at([28.0; 4], [28.0; 4], 0.5, bx);
    let visual_h = (r_h[0] * bx.w) / bx.w1;
    let visual_v = (r_v[0] * bx.h) / bx.h1;
    assert!(visual_h > 50.0);
    let expected = (28.0 / 400.0 + 28.0 / 56.0) / 2.0 * w.min(h);
    assert_close_to(visual_h, expected, 3);
    assert_close_to(visual_v, expected, 3);
    // Reference TS output of compensatedMorphRadiusAt at this box.
    assert_radii(r_h, [15.96; 4]);
    assert_radii(r_v, [9.4886; 4]);
}

#[test]
fn mor_041_compensated_stays_a_circle_for_pills() {
    // vt-morph-radius.test.ts:84-91.
    let bx = RadiusBox {
        w0: 64.0,
        h0: 64.0,
        w: 64.0,
        h: 64.0,
        w1: 64.0,
        h1: 64.0,
    };
    let (r_h, _) = compensated_morph_radius_at([32.0; 4], [32.0; 4], 0.5, bx);
    assert_close((r_h[0] * bx.w) / bx.w1, 32.0);
}

#[test]
fn mor_041_compensated_asymmetric_corners() {
    // Reference TS: [16,16,160,160] → [8,8,8,8] at q=0.5 in a 157×98 frozen box.
    let bx = RadiusBox {
        w0: 314.0,
        h0: 196.0,
        w: 157.0,
        h: 98.0,
        w1: 314.0,
        h1: 196.0,
    };
    let (r_h, r_v) =
        compensated_morph_radius_at([16.0, 16.0, 160.0, 160.0], [8.0, 8.0, 8.0, 8.0], 0.5, bx);
    assert_radii(r_h, [12.0, 12.0, 84.0, 84.0]);
    assert_radii(r_v, [12.0, 12.0, 84.0, 84.0]);
}

#[test]
fn mor_041_compensated_zero_box_is_zero_not_nan() {
    // w/h ≤ 0 divide by 1 (RAD:53-54); min sides of 0 give roundness 0 (RAD:35-37).
    let bx = RadiusBox {
        w0: 0.0,
        h0: 0.0,
        w: 0.0,
        h: 0.0,
        w1: 0.0,
        h1: 0.0,
    };
    let (r_h, r_v) = compensated_morph_radius_at([0.0; 4], [0.0; 4], 0.5, bx);
    assert_radii(r_h, [0.0; 4]);
    assert_radii(r_v, [0.0; 4]);
}

// ---------------------------------------------------------------------------
// morph-border-radius.test.ts + MOR-040 (numeric core; tokens resolved by the binding)
// ---------------------------------------------------------------------------

#[test]
fn mor_040_keeps_ordinary_px_radii() {
    // morph-border-radius.test.ts:56-59.
    assert_radii(
        resolve_morph_border_radius([8.0; 4], 800.0, 600.0),
        [8.0; 4],
    );
}

#[test]
fn mor_040_rewrites_infinite_radius_to_half_the_short_side() {
    // morph-border-radius.test.ts:61-78: calc(infinity * 1px) → NON_FINITE_RADIUS_PX = 1e9.
    assert_eq!(super::radius::NON_FINITE_RADIUS_PX, 1e9);
    assert_radii(resolve_morph_border_radius([1e9; 4], 64.0, 64.0), [32.0; 4]);
    assert_radii(resolve_morph_border_radius([1e9; 4], 40.0, 80.0), [20.0; 4]);
}

#[test]
fn mor_040_rewrites_pill_values_to_the_used_radius() {
    // morph-border-radius.test.ts:66-73, 168-173 (50% on 64×64 = 32px; on 300×100 = 50px).
    assert_radii(
        resolve_morph_border_radius([32.0; 4], 64.0, 64.0),
        [32.0; 4],
    );
    assert_radii(
        resolve_morph_border_radius([150.0; 4], 300.0, 100.0),
        [50.0; 4],
    );
}

#[test]
fn mor_040_resolves_mixed_units_to_px_unchanged() {
    // morph-border-radius.test.ts:80-86: 50% 0.5rem 2em 4px on 64×64 with a 10px font.
    assert_radii(
        resolve_morph_border_radius([32.0, 8.0, 20.0, 4.0], 64.0, 64.0),
        [32.0, 8.0, 20.0, 4.0],
    );
}

#[test]
fn mor_040_returns_zero_for_a_collapsed_box() {
    // morph-border-radius.test.ts:88-92.
    assert_radii(resolve_morph_border_radius([16.0; 4], 0.0, 0.0), [0.0; 4]);
}

#[test]
fn mor_040_overlap_scales_bottom_heavy_radii() {
    // morph-border-radius.test.ts:108-114 (the reported bug): f = 314/320.
    assert_radii(
        resolve_morph_border_radius([16.0, 16.0, 160.0, 160.0], 314.0, 196.0),
        [15.7, 15.7, 157.0, 157.0],
    );
}

#[test]
fn mor_040_overlap_does_not_cap_large_corners_when_no_edge_overflows() {
    // morph-border-radius.test.ts:116-128.
    assert_radii(
        resolve_morph_border_radius([16.0, 16.0, 120.0, 16.0], 314.0, 196.0),
        [16.0, 16.0, 120.0, 16.0],
    );
    assert_radii(
        resolve_morph_border_radius([16.0, 16.0, 80.0, 80.0], 314.0, 196.0),
        [16.0, 16.0, 80.0, 80.0],
    );
}

#[test]
fn mor_040_overlap_uses_the_vertical_edge_when_height_constrains() {
    // morph-border-radius.test.ts:130-134: f = 120/200 = 0.6.
    assert_radii(
        resolve_morph_border_radius([0.0, 100.0, 100.0, 0.0], 300.0, 120.0),
        [0.0, 60.0, 60.0, 0.0],
    );
}

#[test]
fn mor_040_overlap_takes_the_most_constraining_edge() {
    // morph-border-radius.test.ts:136-142: f = 196/260.
    assert_radii(
        resolve_morph_border_radius([100.0, 16.0, 160.0, 160.0], 314.0, 196.0),
        [75.38, 12.06, 120.62, 120.62],
    );
}

#[test]
fn mor_040_overlap_resolves_infinite_corners_to_a_semicircular_arch() {
    // morph-border-radius.test.ts:144-154.
    assert_radii(
        resolve_morph_border_radius([16.0, 16.0, 1e9, 1e9], 314.0, 196.0),
        [0.0, 0.0, 157.0, 157.0],
    );
}

#[test]
fn mor_040_overlap_gives_one_infinite_corner_the_full_box() {
    // morph-border-radius.test.ts:156-166.
    assert_radii(
        resolve_morph_border_radius([1e9, 4.0, 4.0, 4.0], 64.0, 64.0),
        [64.0, 0.0, 0.0, 0.0],
    );
}

#[test]
fn mor_040_negative_radii_are_clamped_to_zero() {
    // Math.max(0, n) per corner (VM:344-360).
    let used = resolve_morph_border_radius([-8.0, 8.0, -1.0, 0.0], 64.0, 64.0);
    assert_radii(used, [0.0, 8.0, 0.0, 0.0]);
}

// ---------------------------------------------------------------------------
// vt-composited-morph.test.ts (pure parts) + MOR-005/006/020/021/022/033/034
// ---------------------------------------------------------------------------

#[test]
fn mor_005_sample_steps_table() {
    // MOR-005: N = clamp(round(D/8), 24, 120) → 45 / 43 / 50 / 56.
    assert_eq!(sample_steps(360.0), 45);
    assert_eq!(sample_steps(340.0), 43);
    assert_eq!(sample_steps(400.0), 50);
    assert_eq!(sample_steps(450.0), 56);
    // The clamps.
    assert_eq!(sample_steps(1000.0), 120);
    assert_eq!(sample_steps(100.0), 24);
    // Math.round (half toward +∞): 42.5 → 43.
    assert_eq!(sample_steps(340.0), 43);
}

#[test]
fn mor_005_keyframe_count_offsets_and_4dp_rounding() {
    let from = place(200.0, 150.0, 100.0, 200.0);
    let to = place(800.0, 600.0, 0.0, 0.0);
    let kfs = build_keyframes(&from, &to, 360.0, default_ease(), true);
    assert_eq!(kfs.len(), 46);
    for (i, kf) in kfs.iter().enumerate() {
        assert_close(kf.offset, i as f64 / 45.0);
        // Every serialized value is `Number(x.toFixed(4))` (CM:538).
        for v in [kf.group.tx, kf.group.ty, kf.group.sx, kf.group.sy] {
            assert_close(v, (v * 10_000.0).round() / 10_000.0);
        }
    }
    // No radius track without any endpoint corner.
    assert!(kfs.iter().all(|kf| kf.radii.is_none()));
}

#[test]
fn mor_022_group_endpoints_anchor() {
    // MOR-022 / vt-composited-morph.test.ts:27-28: FROM 200×150 at (100,200) → TO 800×600 at (0,0),
    // identity scales: offset 0 = translate(100px,200px) scale(0.25,0.25); offset 1 = identity.
    let from = place(200.0, 150.0, 100.0, 200.0);
    let to = place(800.0, 600.0, 0.0, 0.0);
    let kfs = build_keyframes(&from, &to, 360.0, default_ease(), true);

    assert_xform(kfs[0].group, 100.0, 200.0, 0.25, 0.25);
    assert_xform(kfs[45].group, 0.0, 0.0, 1.0, 1.0);
    assert_xform(kfs[0].old, 0.0, 0.0, 4.0, 4.0);
    assert_xform(kfs[0].new, 0.0, 0.0, 1.0, 1.0);
    assert_xform(kfs[45].old, 0.0, 0.0, 4.0, 4.0);
    assert_xform(kfs[45].new, 0.0, 0.0, 1.0, 1.0);
}

#[test]
fn mor_020_scaled_endpoints_and_radius_track() {
    // Reference TS sampling loop at exact keyframe offsets i/45 (default preset).
    let from = Endpoint {
        w: 200.0,
        h: 150.0,
        sx: 0.9,
        sy: 0.8,
        tx: 120.0,
        ty: 260.0,
        radii: [16.0, 16.0, 160.0, 160.0],
    };
    let to = Endpoint {
        w: 800.0,
        h: 600.0,
        sx: 1.0,
        sy: 1.0,
        tx: 0.0,
        ty: 0.0,
        radii: [10.0; 4],
    };
    let kfs = build_keyframes(&from, &to, 360.0, default_ease(), true);

    assert_xform(kfs[0].group, 130.0, 275.0, 0.225, 0.2);
    let r0 = kfs[0].radii.expect("radius track");
    assert_radii(r0.0, [64.0, 64.0, 640.0, 640.0]);
    assert_radii(r0.1, [64.0, 64.0, 640.0, 640.0]);

    assert_close(kfs[11].offset, 11.0 / 45.0);
    assert_xform(kfs[11].group, 63.9629, 130.768, 0.6442, 0.6149);
    let r11 = kfs[11].radii.expect("radius track");
    assert_radii(r11.0, [33.506, 33.506, 284.2365, 284.2365]);
    assert_radii(r11.1, [33.506, 33.506, 284.2365, 284.2365]);

    assert_xform(kfs[22].group, 11.4237, 22.926, 0.9389, 0.932);
    let r22 = kfs[22].radii.expect("radius track");
    assert_radii(r22.0, [13.9086, 13.9086, 55.5998, 55.5998]);

    assert_xform(kfs[34].group, 1.7219, 3.4456, 0.9908, 0.9898);
    let r34 = kfs[34].radii.expect("radius track");
    assert_radii(r34.0, [10.5823, 10.5823, 16.7939, 16.7939]);

    assert_xform(kfs[45].group, 0.0, 0.0, 1.0, 1.0);
    let r45 = kfs[45].radii.expect("radius track");
    assert_radii(r45.0, [10.0; 4]);
    assert_radii(r45.1, [10.0; 4]);
}

#[test]
fn mor_020_counter_transforms_cover_crop_on_aspect_mismatch() {
    // 200×150 → 500×500: the old snapshot is cropped by the cover fit at q=0, the new one vertically.
    let from = place(200.0, 150.0, 60.0, 80.0);
    let to = place(500.0, 500.0, 0.0, 0.0);
    let kfs = build_keyframes(&from, &to, 360.0, default_ease(), true);
    assert_xform(kfs[0].group, 60.0, 80.0, 0.4, 0.3);
    assert_xform(kfs[0].old, 0.0, 0.0, 2.5, 3.3333);
    assert_xform(kfs[0].new, 0.0, -83.3333, 1.0, 1.3333);
    assert_xform(kfs[45].old, -83.3333, 0.0, 3.3333, 3.3333);
    assert_xform(kfs[45].new, 0.0, 0.0, 1.0, 1.0);
}

#[test]
fn mor_034_crossfade_keyframes_have_no_counter_tracks() {
    // CM:807-812: crossfade morphs get the group (and radius) tracks only.
    let from = Endpoint {
        w: 200.0,
        h: 150.0,
        sx: 1.0,
        sy: 1.0,
        tx: 100.0,
        ty: 200.0,
        radii: [28.0; 4],
    };
    let to = place(800.0, 600.0, 0.0, 0.0);
    let kfs = build_keyframes(&from, &to, 360.0, default_ease(), false);
    assert_xform(kfs[0].group, 100.0, 200.0, 0.25, 0.25);
    for kf in &kfs {
        assert_eq!(kf.old, Xform::IDENTITY);
        assert_eq!(kf.new, Xform::IDENTITY);
        assert!(kf.radii.is_some());
    }
}

#[test]
fn mor_006_interpolates_between_keyframes() {
    // MOR-006: j = floor(p·N), fraction p·N − j — NOT the closed form at p.
    let from = place(200.0, 150.0, 100.0, 200.0);
    let to = place(800.0, 600.0, 0.0, 0.0);
    let kfs = build_keyframes(&from, &to, 360.0, default_ease(), true);

    let half = interpolate_keyframes(&kfs, 0.5);
    assert_xform(half.group, 6.7778, 13.5556, 0.94915, 0.94915);

    let quarter = interpolate_keyframes(&kfs, 0.25);
    assert_xform(quarter.group, 41.439925, 82.87985, 0.689175, 0.689175);

    // Endpoints are reproduced exactly.
    assert_eq!(interpolate_keyframes(&kfs, 0.0).group, kfs[0].group);
    assert_eq!(interpolate_keyframes(&kfs, 1.0).group, kfs[45].group);
    // p is clamped (MOR-006).
    assert_eq!(interpolate_keyframes(&kfs, -2.0).group, kfs[0].group);
    assert_eq!(interpolate_keyframes(&kfs, 2.0).group, kfs[45].group);
}

#[test]
fn mor_006_interpolates_radius_components() {
    let from = Endpoint {
        w: 200.0,
        h: 150.0,
        sx: 0.9,
        sy: 0.8,
        tx: 120.0,
        ty: 260.0,
        radii: [16.0, 16.0, 160.0, 160.0],
    };
    let to = Endpoint {
        w: 800.0,
        h: 600.0,
        sx: 1.0,
        sy: 1.0,
        tx: 0.0,
        ty: 0.0,
        radii: [10.0; 4],
    };
    let kfs = build_keyframes(&from, &to, 360.0, default_ease(), true);
    let mid = interpolate_keyframes(&kfs, 0.5);
    let (h, v) = mid.radii.expect("radius track");
    // Between keyframe 22 and 23, fraction 0.5.
    let a = kfs[22].radii.expect("radius");
    let b = kfs[23].radii.expect("radius");
    for c in 0..4 {
        assert_close(h[c], (a.0[c] + b.0[c]) / 2.0);
        assert_close(v[c], (a.1[c] + b.1[c]) / 2.0);
    }
}

#[test]
fn mor_006_empty_keyframes_are_degenerate() {
    let empty: [MorphKeyframe; 0] = [];
    let kf = interpolate_keyframes(&empty, 0.5);
    assert_eq!(kf, MorphKeyframe::default());
    let single = [MorphKeyframe {
        offset: 0.0,
        group: Xform {
            tx: 1.0,
            ty: 2.0,
            sx: 3.0,
            sy: 4.0,
        },
        old: Xform::IDENTITY,
        new: Xform::IDENTITY,
        radii: None,
    }];
    assert_eq!(interpolate_keyframes(&single, 0.9), single[0]);
}

#[test]
fn mor_034_crossfade_opacity_schedule() {
    // MOR-034: e = easing(min(1, t / (0.48·D))), old = 1 − e, new = e.
    let d = 360.0;
    let (old, new) = crossfade_opacities(0.0, d, CLOSE_DISSOLVE);
    assert_eq!((old, new), (1.0, 0.0));
    // t = 0.24·D → x = 0.5.
    let (old, new) = crossfade_opacities(0.24 * d, d, CLOSE_DISSOLVE);
    assert_close(new, 0.7398518967684211);
    assert_close(old, 0.2601481032315789);
    // Opening uses the preset's css easing (default = cubic-bezier(0.44, 0.58, 0, 1)).
    let (_, new) = crossfade_opacities(0.24 * d, d, CubicBezier::new(0.44, 0.58, 0.0, 1.0));
    assert_close(new, 0.932371438492682);
    // Held after 0.48·D (fill both).
    let (old, new) = crossfade_opacities(0.5 * d, d, CLOSE_DISSOLVE);
    assert_eq!((old, new), (0.0, 1.0));
    let (old, new) = crossfade_opacities(d, d, CLOSE_DISSOLVE);
    assert_eq!((old, new), (0.0, 1.0));
}

#[test]
fn trg_030_should_use_crossfade() {
    // crossfade.test.ts:5-24.
    for phase in [MorphPhase::Opening, MorphPhase::Closing] {
        assert!(!should_use_crossfade(None, phase));
        assert!(should_use_crossfade(Some(Crossfade::Both), phase));
    }
    assert!(should_use_crossfade(
        Some(Crossfade::Open),
        MorphPhase::Opening
    ));
    assert!(!should_use_crossfade(
        Some(Crossfade::Open),
        MorphPhase::Closing
    ));
    assert!(!should_use_crossfade(
        Some(Crossfade::Close),
        MorphPhase::Opening
    ));
    assert!(should_use_crossfade(
        Some(Crossfade::Close),
        MorphPhase::Closing
    ));
    // The TS treats any non-'opening' phase as the close rule; `None` maps the same way.
    assert!(should_use_crossfade(
        Some(Crossfade::Close),
        MorphPhase::None
    ));
    assert!(!should_use_crossfade(
        Some(Crossfade::Open),
        MorphPhase::None
    ));
}

#[test]
fn mor_010_endpoint_from_rects_round_trips() {
    // MOR-010: sx = W/w, sy = H/h, tx = L − 0.5·w·(1−sx), ty = T − 0.5·h·(1−sy).
    let e = endpoint_from_rects(
        Rect::new(100.0, 200.0, 200.0, 150.0),
        Size::new(200.0, 150.0),
        [8.0; 4],
    );
    assert_close(e.sx, 1.0);
    assert_close(e.sy, 1.0);
    assert_close(e.tx, 100.0);
    assert_close(e.ty, 200.0);
    assert_eq!(e.radii, [8.0; 4]);

    // A scaled endpoint: the rendered rect must be reconstructed by MOR-020's `left/top` form.
    let e = endpoint_from_rects(
        Rect::new(120.5, 250.0, 240.0, 180.0),
        Size::new(200.0, 150.0),
        [0.0; 4],
    );
    assert_close(e.sx, 1.2);
    assert_close(e.sy, 1.2);
    assert_close(e.tx, 140.5);
    assert_close(e.ty, 265.0);
    let left = e.tx + 0.5 * e.w * (1.0 - e.sx);
    let top = e.ty + 0.5 * e.h * (1.0 - e.sy);
    assert_close(left, 120.5);
    assert_close(top, 250.0);
    assert_close(e.w * e.sx, 240.0);
    assert_close(e.h * e.sy, 180.0);
}

// ---------------------------------------------------------------------------
// MorphRun sampler: MOR-005/006/007/021/033/034/050/070
// ---------------------------------------------------------------------------

fn plan(phase: MorphPhase, crossfade: bool, can_morph: bool) -> MorphPlan {
    MorphPlan {
        phase,
        preset: MorphPreset::Default,
        can_morph,
        crossfade,
        from: Some(place(200.0, 150.0, 100.0, 200.0)),
        to: Some(place(800.0, 600.0, 0.0, 0.0)),
        old_source: Some(FlightSource::Trigger(TriggerId(1))),
        new_source: Some(FlightSource::Item(0)),
    }
}

#[test]
fn mor_005_morph_run_builds_the_preset_keyframes() {
    let run = MorphRun::new(plan(MorphPhase::Opening, false, true), 1000.0);
    assert_eq!(run.duration_ms, 360.0);
    assert_eq!(run.keyframes.len(), 46);
    assert_eq!(run.start, 1000.0);

    // No morph → no keyframes (root crossfade only, MOR-070).
    let run = MorphRun::new(plan(MorphPhase::Opening, false, false), 0.0);
    assert!(run.keyframes.is_empty());
    assert_eq!(run.duration_ms, 360.0);
}

#[test]
fn mor_021_flight_frame_at_start() {
    let run = MorphRun::new(plan(MorphPhase::Opening, false, true), 1000.0);
    let (frame, r, done) = run.sample(1000.0);
    let frame = frame.expect("morph flight");
    assert!(!done);
    assert_eq!(r, 0.0);
    // Clip = (group.tx, group.ty, w1·sx, h1·sy).
    assert_close(frame.clip.left, 100.0);
    assert_close(frame.clip.top, 200.0);
    assert_close(frame.clip.width, 200.0);
    assert_close(frame.clip.height, 150.0);
    assert_eq!(frame.radii_h, [0.0; 4]);
    assert_eq!(frame.radii_v, [0.0; 4]);

    let old = frame.old.expect("old image");
    assert_eq!(old.source, FlightSource::Trigger(TriggerId(1)));
    assert_close(old.rect.left, 100.0);
    assert_close(old.rect.top, 200.0);
    assert_close(old.rect.width, 200.0);
    assert_close(old.rect.height, 150.0);
    assert_eq!(old.opacity, 1.0);
    assert_close(old.content_scale, 1.0);

    let new = frame.new.expect("new image");
    assert_eq!(new.source, FlightSource::Item(0));
    assert_close(new.rect.left, 100.0);
    assert_close(new.rect.top, 200.0);
    assert_close(new.rect.width, 200.0);
    assert_close(new.rect.height, 150.0);
    assert_eq!(new.opacity, 1.0);
    assert_close(new.content_scale, 0.25);
}

#[test]
fn mor_021_flight_frame_at_half_time() {
    let run = MorphRun::new(plan(MorphPhase::Opening, false, true), 1000.0);
    let (frame, r, done) = run.sample(1180.0);
    let frame = frame.expect("morph flight");
    assert!(!done);
    // MOR-050: r = cubic-bezier(0.16,1,0.3,1)(0.5).
    assert_close(r, 0.9717792539106347);
    // Interpolated keyframe group at p = 0.5 (see mor_006_interpolates_between_keyframes).
    assert_close(frame.clip.left, 6.7778);
    assert_close(frame.clip.top, 13.5556);
    assert_close(frame.clip.width, 800.0 * 0.94915);
    assert_close(frame.clip.height, 600.0 * 0.94915);
    let old = frame.old.expect("old image");
    assert_close(old.rect.width, frame.clip.width);
    assert_close(old.rect.height, frame.clip.height);
    assert_close(old.content_scale, 0.94915 * 4.0);
    assert_eq!(old.opacity, 1.0);
}

#[test]
fn mor_021_flight_frame_at_end_shows_the_live_state() {
    let run = MorphRun::new(plan(MorphPhase::Opening, false, true), 1000.0);
    let (frame, r, done) = run.sample(1360.0);
    let frame = frame.expect("morph flight");
    assert!(done);
    assert_eq!(r, 1.0);
    assert_close(frame.clip.left, 0.0);
    assert_close(frame.clip.top, 0.0);
    assert_close(frame.clip.width, 800.0);
    assert_close(frame.clip.height, 600.0);
    let old = frame.old.expect("old image");
    assert_close(old.rect.width, 800.0);
    assert_close(old.rect.height, 600.0);
    assert_close(old.content_scale, 4.0);
    let new = frame.new.expect("new image");
    assert_close(new.content_scale, 1.0);
    assert_eq!(new.opacity, 1.0);
}

#[test]
fn mor_007_morph_ends_at_the_first_frame_with_t_geq_d() {
    let run = MorphRun::new(plan(MorphPhase::Opening, false, true), 500.0);
    assert!(!run.sample(859.999).2);
    assert!(run.sample(860.0).2);
    assert!(run.sample(900.0).2);
    // Before the first frame the progress clamps to 0.
    let (frame, r, done) = run.sample(400.0);
    assert!(!done);
    assert_eq!(r, 0.0);
    let frame = frame.expect("morph flight");
    assert_close(frame.clip.left, 100.0);
}

#[test]
fn mor_033_hard_cut_opacities() {
    // Open: old 1, new 1. Close: old 1, new 0 (MOR-033).
    let open = MorphRun::new(plan(MorphPhase::Opening, false, true), 0.0);
    let (frame, _, _) = open.sample(0.0);
    let frame = frame.expect("flight");
    assert_eq!(frame.old.expect("old").opacity, 1.0);
    assert_eq!(frame.new.expect("new").opacity, 1.0);

    let close = MorphRun::new(plan(MorphPhase::Closing, false, true), 0.0);
    let (frame, _, _) = close.sample(0.0);
    let frame = frame.expect("flight");
    assert_eq!(frame.old.expect("old").opacity, 1.0);
    assert_eq!(frame.new.expect("new").opacity, 0.0);
    // No counter transforms change this: at the end the destination is still transparent.
    let (frame, _, _) = close.sample(360.0);
    assert_eq!(frame.expect("flight").new.expect("new").opacity, 0.0);
}

#[test]
fn mor_034_crossfade_flight_emulates_plus_lighter() {
    // MOR-034 emulation: old at opacity 1 under new at opacity e; both fill the clip rect.
    let open = MorphRun::new(plan(MorphPhase::Opening, true, true), 0.0);
    let (frame, _, _) = open.sample(0.24 * 360.0);
    let frame = frame.expect("flight");
    let old = frame.old.expect("old");
    let new = frame.new.expect("new");
    assert_eq!(old.opacity, 1.0);
    assert_close(new.opacity, 0.932371438492682);
    assert_close(old.rect.left, frame.clip.left);
    assert_close(old.rect.width, frame.clip.width);
    assert_close(new.rect.left, frame.clip.left);
    assert_close(new.rect.width, frame.clip.width);
    // `object-fit: fill`: content scale = drawn width / natural width (per endpoint).
    assert_close(old.content_scale, frame.clip.width / 200.0);
    assert_close(new.content_scale, frame.clip.width / 800.0);

    // Closing uses the close dissolve easing.
    let close = MorphRun::new(plan(MorphPhase::Closing, true, true), 0.0);
    let (frame, _, _) = close.sample(0.24 * 360.0);
    let frame = frame.expect("flight");
    assert_close(frame.new.expect("new").opacity, 0.7398518967684211);
    assert_eq!(frame.old.expect("old").opacity, 1.0);
}

#[test]
fn mor_050_root_fade_curve() {
    // MOR-050 / AT-H07: cubic-bezier(0.16,1,0.3,1) over 360 ms → 0.826 at 90 ms, 0.972 at 180 ms.
    let run = MorphRun::new(plan(MorphPhase::Opening, false, true), 0.0);
    assert_close(run.sample(90.0).1, 0.8256224307061865);
    assert_close(run.sample(180.0).1, 0.9717792539106347);
    assert_eq!(run.sample(0.0).1, 0.0);
    assert_eq!(run.sample(360.0).1, 1.0);
    // The root fade uses the fixed root easing, not the preset ease (MOR-001).
    assert_eq!(ROOT_FADE.eval(90.0 / 360.0), 0.8256224307061865);
}

#[test]
fn mor_070_root_crossfade_only_when_the_morph_cannot_run() {
    // MOR-070/071: no flight layer, but the root fade still runs for D.
    let run = MorphRun::new(plan(MorphPhase::Closing, true, false), 0.0);
    let (frame, r, done) = run.sample(180.0);
    assert!(frame.is_none());
    assert_close(r, 0.9717792539106347);
    assert!(!done);
    let (_, _, done) = run.sample(360.0);
    assert!(done);
}

#[test]
fn mor_041_flight_frame_scales_the_radius_track() {
    // Screen radii = (rH·group.sx, rV·group.sy) (MOR-041/MOR-021).
    let mut p = plan(MorphPhase::Opening, false, true);
    p.from = Some(Endpoint {
        w: 200.0,
        h: 150.0,
        sx: 0.9,
        sy: 0.8,
        tx: 120.0,
        ty: 260.0,
        radii: [16.0, 16.0, 160.0, 160.0],
    });
    p.to = Some(Endpoint {
        w: 800.0,
        h: 600.0,
        sx: 1.0,
        sy: 1.0,
        tx: 0.0,
        ty: 0.0,
        radii: [10.0; 4],
    });
    let run = MorphRun::new(p, 0.0);
    let (frame, _, _) = run.sample(0.0);
    let frame = frame.expect("flight");
    // Keyframe 0: group (130, 275, 0.225, 0.2); radii (64, 64, 640, 640) both axes.
    assert_close(frame.radii_h[0], 64.0 * 0.225);
    assert_close(frame.radii_h[2], 640.0 * 0.225);
    assert_close(frame.radii_v[0], 64.0 * 0.2);
    assert_close(frame.radii_v[2], 640.0 * 0.2);
    assert_close(frame.clip.left, 130.0);
    assert_close(frame.clip.top, 275.0);
    assert_close(frame.clip.width, 800.0 * 0.225);
    assert_close(frame.clip.height, 600.0 * 0.2);
}
