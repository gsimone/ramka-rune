//! Sampling/keyframe math of `L/vt-composited-morph.ts` (CM:700-820), the crossfade opacity schedule
//! (`L/vt-structural-styles.ts`), and `shouldUseCrossfade` (L/use-view-transition-morph.ts:265-273).
//!
//! Spec: MOR-005, 006, 010, 020, 021, 022, 033, 034, 041. Owner: **C-MORPHMATH**.

use super::frame::Endpoint;
use super::timing::MorphEase;
use crate::types::{Crossfade, Radii};
use crate::view::MorphPhase;

/// An axis-aligned `translate(tx, ty) scale(sx, sy)` applied about origin `0 0`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Xform {
    pub tx: f64,
    pub ty: f64,
    pub sx: f64,
    pub sy: f64,
}

/// One keyframe of the group/counter/radius tracks (values rounded to 4 decimals, MOR-005).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MorphKeyframe {
    /// Keyframe offset `i / N`.
    pub offset: f64,
    /// Group transform applied to a `w1×h1` box (MOR-020).
    pub group: Xform,
    /// Counter transform for the old image (`w0×h0`).
    pub old: Xform,
    /// Counter transform for the new image (`w1×h1`).
    pub new: Xform,
    /// Local radii (new-box space) when a radius track exists (MOR-041).
    pub radii: Option<(Radii, Radii)>,
}

/// `N = clamp(round(D / 8), 24, 120)` (MOR-005).
pub fn sample_steps(duration_ms: f64) -> usize {
    let _ = duration_ms;
    todo!("C-MORPHMATH")
}

/// Build the N+1 keyframes for endpoints `from` (old, `w0×h0`) → `to` (new, `w1×h1`) with the preset
/// ease (MOR-005, MOR-020, MOR-041). `with_counter` = false for crossfade (MOR-034: no counter tracks;
/// `old`/`new` are then identity).
pub fn build_keyframes(
    from: &Endpoint,
    to: &Endpoint,
    duration_ms: f64,
    ease: MorphEase,
    with_counter: bool,
) -> Vec<MorphKeyframe> {
    let _ = (from, to, duration_ms, ease, with_counter);
    todo!("C-MORPHMATH")
}

/// Linear interpolation between keyframes at `p = clamp(t / D, 0, 1)` (MOR-006, WAAPI `easing: linear`).
pub fn interpolate_keyframes(keyframes: &[MorphKeyframe], p: f64) -> MorphKeyframe {
    let _ = (keyframes, p);
    todo!("C-MORPHMATH")
}

/// Crossfade opacities `(old, new)` at `t` ms: `e = easing(min(1, t / (0.48·D)))`, old = `1 − e`, new = `e`
/// (MOR-034). `easing` = preset css easing (opening) or `CLOSE_DISSOLVE` (closing).
pub fn crossfade_opacities(
    t_ms: f64,
    duration_ms: f64,
    easing: crate::easing::CubicBezier,
) -> (f64, f64) {
    let _ = (t_ms, duration_ms, easing);
    todo!("C-MORPHMATH")
}

/// L/use-view-transition-morph.ts:269-277: `crossfade` prop vs phase. TRG-030.
pub fn should_use_crossfade(mode: Option<Crossfade>, phase: MorphPhase) -> bool {
    let _ = (mode, phase);
    todo!("C-MORPHMATH")
}

/// MOR-010: endpoint from a rendered viewport rect `(L, T, W, H)` and untransformed layout size `(w, h)`:
/// `sx = W/w, sy = H/h, tx = L − 0.5·w·(1−sx), ty = T − 0.5·h·(1−sy)`.
pub fn endpoint_from_rects(
    rendered: crate::types::Rect,
    layout: crate::types::Size,
    radii: Radii,
) -> Endpoint {
    let _ = (rendered, layout, radii);
    todo!("C-MORPHMATH")
}
