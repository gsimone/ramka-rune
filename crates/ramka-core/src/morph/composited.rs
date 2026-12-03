//! Sampling/keyframe math of `L/vt-composited-morph.ts` (CM:700-820), the crossfade opacity schedule
//! (`L/vt-structural-styles.ts`), and `shouldUseCrossfade` (L/use-view-transition-morph.ts:265-273).
//!
//! Spec: MOR-005, 006, 010, 020, 021, 022, 033, 034, 041. Owner: **C-MORPHMATH**.

use super::frame::Endpoint;
use super::radius::{RadiusBox, compensated_morph_radius_at};
use super::timing::MorphEase;
use crate::easing::CubicBezier;
use crate::js::{clamp, js_max, js_min, js_round, js_to_fixed, lerp};
use crate::types::{Crossfade, Radii, Rect, Size};
use crate::view::MorphPhase;

/// An axis-aligned `translate(tx, ty) scale(sx, sy)` applied about origin `0 0`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Xform {
    pub tx: f64,
    pub ty: f64,
    pub sx: f64,
    pub sy: f64,
}

impl Xform {
    /// Identity (the crossfade case, which carries no counter tracks).
    pub const IDENTITY: Xform = Xform {
        tx: 0.0,
        ty: 0.0,
        sx: 1.0,
        sy: 1.0,
    };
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

/// `fmt(n) = Number(n.toFixed(4))` (L/vt-composited-morph.ts:538).
// L/vt-composited-morph.ts:538
fn fmt(n: f64) -> f64 {
    js_to_fixed(n, 4)
}

/// `N = clamp(round(D / 8), 24, 120)` (MOR-005).
// L/vt-composited-morph.ts:745 `Math.min(120, Math.max(24, Math.round(duration / 8)))`
pub fn sample_steps(duration_ms: f64) -> usize {
    let steps = js_min(120.0, js_max(24.0, js_round(duration_ms / 8.0)));
    steps as usize
}

/// `lerp(a, b, q) = a + (b - a) * q` (L/vt-composited-morph.ts:751) — see `crate::js::lerp`.
fn lerp_xform(a: Xform, b: Xform, q: f64) -> Xform {
    Xform {
        tx: lerp(a.tx, b.tx, q),
        ty: lerp(a.ty, b.ty, q),
        sx: lerp(a.sx, b.sx, q),
        sy: lerp(a.sy, b.sy, q),
    }
}

/// `sampleAt(q)` (L/vt-composited-morph.ts:763-800): the tracks at eased progress `q`.
///
/// Track values are re-expressed against the frozen `w1×h1` group box; the counter transform is the
/// `object-fit: cover` placement of a `wi×hi` snapshot in the UA-interpolated `w×h` box, mapped into
/// group-local coordinates.
// L/vt-composited-morph.ts:763-800
fn sample_at(
    from: &Endpoint,
    to: &Endpoint,
    q: f64,
    has_radius: bool,
    with_counter: bool,
) -> (Xform, Option<(Radii, Radii)>, Xform, Xform) {
    let (w0, h0) = (from.w, from.h);
    let (w1, h1) = (to.w, to.h);
    let w = lerp(w0, w1, q);
    let h = lerp(h0, h1, q);
    let sxm = lerp(from.sx, to.sx, q);
    let sym = lerp(from.sy, to.sy, q);
    let tx = lerp(from.tx, to.tx, q);
    let ty = lerp(from.ty, to.ty, q);

    // Rendered rect of that state; the UA transform origin is 50% 50% (MOR-010).
    let rendered_w = w * sxm;
    let rendered_h = h * sym;
    let left = tx + 0.5 * w * (1.0 - sxm);
    let top = ty + 0.5 * h * (1.0 - sym);

    let radii = if has_radius {
        Some(compensated_morph_radius_at(
            from.radii,
            to.radii,
            q,
            RadiusBox {
                w0,
                h0,
                w,
                h,
                w1,
                h1,
            },
        ))
    } else {
        None
    };

    let counter = |wi: f64, hi: f64| -> Xform {
        let k = js_max(w / wi, h / hi);
        let dx = (((w - k * wi) / 2.0) * w1) / w;
        let dy = (((h - k * hi) / 2.0) * h1) / h;
        Xform {
            tx: fmt(dx),
            ty: fmt(dy),
            sx: fmt((k * w1) / w),
            sy: fmt((k * h1) / h),
        }
    };

    let group = Xform {
        tx: fmt(left),
        ty: fmt(top),
        sx: fmt(rendered_w / w1),
        sy: fmt(rendered_h / h1),
    };
    let (old, new) = if with_counter {
        (counter(w0, h0), counter(w1, h1))
    } else {
        // Crossfade snapshots fill the frozen box and stretch with the group's scale
        // (L/vt-composited-morph.ts:807-812): no counter tracks.
        (Xform::IDENTITY, Xform::IDENTITY)
    };
    (group, radii, old, new)
}

/// Build the N+1 keyframes for endpoints `from` (old, `w0×h0`) → `to` (new, `w1×h1`) with the preset
/// ease (MOR-005, MOR-020, MOR-041). `with_counter` = false for crossfade (MOR-034: no counter tracks;
/// `old`/`new` are then identity).
// L/vt-composited-morph.ts:741-813
pub fn build_keyframes(
    from: &Endpoint,
    to: &Endpoint,
    duration_ms: f64,
    ease: MorphEase,
    with_counter: bool,
) -> Vec<MorphKeyframe> {
    let steps = sample_steps(duration_ms);
    // L/vt-composited-morph.ts:741-743 `hasRadius`: any endpoint corner > 0.
    let has_radius = from.radii.iter().chain(to.radii.iter()).any(|r| *r > 0.0);
    let mut frames = Vec::with_capacity(steps.saturating_add(1));
    for i in 0..=steps {
        let offset = i as f64 / steps as f64;
        let q = ease.eval(offset);
        let (group, radii, old, new) = sample_at(from, to, q, has_radius, with_counter);
        frames.push(MorphKeyframe {
            offset,
            group,
            old,
            new,
            radii,
        });
    }
    frames
}

/// Linear interpolation between keyframes at `p = clamp(t / D, 0, 1)` (MOR-006, WAAPI `easing: linear`).
// L/vt-composited-morph.ts:815-820 (`easing: 'linear'` over the sampled frames)
pub fn interpolate_keyframes(keyframes: &[MorphKeyframe], p: f64) -> MorphKeyframe {
    if keyframes.is_empty() {
        return MorphKeyframe::default();
    }
    if keyframes.len() == 1 {
        return keyframes[0];
    }
    let p = clamp(p, 0.0, 1.0);
    let n = (keyframes.len() - 1) as f64;
    let x = p * n;
    let j = (x.floor() as usize).min(keyframes.len() - 2);
    let frac = x - j as f64;
    let a = &keyframes[j];
    let b = &keyframes[j + 1];
    let radii = match (a.radii, b.radii) {
        (Some((ah, av)), Some((bh, bv))) => {
            let mut rh = [0.0; 4];
            let mut rv = [0.0; 4];
            for c in 0..4 {
                rh[c] = lerp(ah[c], bh[c], frac);
                rv[c] = lerp(av[c], bv[c], frac);
            }
            Some((rh, rv))
        }
        _ => None,
    };
    MorphKeyframe {
        offset: lerp(a.offset, b.offset, frac),
        group: lerp_xform(a.group, b.group, frac),
        old: lerp_xform(a.old, b.old, frac),
        new: lerp_xform(a.new, b.new, frac),
        radii,
    }
}

/// Crossfade opacities `(old, new)` at `t` ms: `e = easing(min(1, t / (0.48·D)))`, old = `1 − e`, new = `e`
/// (MOR-034). `easing` = preset css easing (opening) or `CLOSE_DISSOLVE` (closing).
// L/vt-structural-styles.ts:45, 154-186
pub fn crossfade_opacities(t_ms: f64, duration_ms: f64, easing: CubicBezier) -> (f64, f64) {
    let e = easing.eval(js_min(1.0, t_ms / (0.48 * duration_ms)));
    (1.0 - e, e)
}

/// L/use-view-transition-morph.ts:269-277: `crossfade` prop vs phase. TRG-030.
// L/use-view-transition-morph.ts:265-273
pub fn should_use_crossfade(mode: Option<Crossfade>, phase: MorphPhase) -> bool {
    match mode {
        Some(Crossfade::Both) => true,
        _ if phase == MorphPhase::Opening => mode == Some(Crossfade::Open),
        _ => mode == Some(Crossfade::Close),
    }
}

/// MOR-010: endpoint from a rendered viewport rect `(L, T, W, H)` and untransformed layout size `(w, h)`:
/// `sx = W/w, sy = H/h, tx = L − 0.5·w·(1−sx), ty = T − 0.5·h·(1−sy)`.
// L/vt-composited-morph.ts:700-720, 763-776 (the fx = fy = 0.5 origin); MOR-010
pub fn endpoint_from_rects(rendered: Rect, layout: Size, radii: Radii) -> Endpoint {
    let w = layout.width;
    let h = layout.height;
    let sx = rendered.width / w;
    let sy = rendered.height / h;
    Endpoint {
        w,
        h,
        sx,
        sy,
        tx: rendered.left - 0.5 * w * (1.0 - sx),
        ty: rendered.top - 0.5 * h * (1.0 - sy),
        radii,
    }
}
