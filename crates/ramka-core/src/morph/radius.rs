//! Port of `L/vt-morph-radius.ts` (radius track, roundness interpolation) and the numeric part of
//! `resolveMorphBorderRadius` (L/use-view-transition-morph.ts:298-412).
//!
//! Spec: MOR-040, MOR-041. Owner: **C-MORPHMATH**. Radii order `[tl, tr, br, bl]` px.

use crate::js::{js_max, js_min, js_min_all, js_round, js_to_fixed, lerp};
use crate::types::Radii;

/// `MorphRadiusCorners` (L/vt-morph-radius.ts:18).
pub type MorphRadiusCorners = Radii;

/// The `box` argument of `compensatedMorphRadiusAt`: old size, sampled size, new size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RadiusBox {
    pub w0: f64,
    pub h0: f64,
    pub w: f64,
    pub h: f64,
    pub w1: f64,
    pub h1: f64,
}

/// `fmt(n) = Number(n.toFixed(4))` (L/vt-morph-radius.ts:20).
// L/vt-morph-radius.ts:20
fn fmt(n: f64) -> f64 {
    js_to_fixed(n, 4)
}

/// JS `\s` for the tokenizer (whitespace that can appear in a computed style list).
fn is_js_space(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

/// `Number.parseFloat(value)` for the shapes `border-radius` tokens take: leading whitespace, a sign,
/// `Infinity`, decimal digits with an optional fraction and exponent; trailing garbage is ignored.
// L/use-view-transition-morph.ts:377-391 (the `Number.parseFloat` calls it feeds)
fn js_parse_float(value: &str) -> f64 {
    let cs: Vec<char> = value.trim_start_matches(is_js_space).chars().collect();
    let n = cs.len();
    let mut i = 0usize;
    let mut sign = 1.0;
    if i < n && (cs[i] == '+' || cs[i] == '-') {
        if cs[i] == '-' {
            sign = -1.0;
        }
        i += 1;
    }
    let infinity = ['I', 'n', 'f', 'i', 'n', 'i', 't', 'y'];
    if i + infinity.len() <= n && cs[i..i + infinity.len()] == infinity {
        return sign * f64::INFINITY;
    }
    let start = i;
    let mut int_digits = 0usize;
    while i < n && cs[i].is_ascii_digit() {
        i += 1;
        int_digits += 1;
    }
    let mut frac_digits = 0usize;
    if i < n && cs[i] == '.' {
        let mut j = i + 1;
        while j < n && cs[j].is_ascii_digit() {
            j += 1;
        }
        let fd = j - (i + 1);
        if int_digits > 0 || fd > 0 {
            i = j;
            frac_digits = fd;
        }
    }
    if int_digits == 0 && frac_digits == 0 {
        return f64::NAN;
    }
    if i < n && (cs[i] == 'e' || cs[i] == 'E') {
        let mut j = i + 1;
        if j < n && (cs[j] == '+' || cs[j] == '-') {
            j += 1;
        }
        let mut exp_digits = 0usize;
        while j < n && cs[j].is_ascii_digit() {
            j += 1;
            exp_digits += 1;
        }
        if exp_digits > 0 {
            i = j;
        }
    }
    let num: String = cs[start..i].iter().collect();
    match num.parse::<f64>() {
        Ok(v) => sign * v,
        Err(_) => f64::NAN,
    }
}

/// L/vt-morph-radius.ts:25-33 (parses `"a b c d"` px lists; kept for the oracle).
// L/vt-morph-radius.ts:25-33
pub fn parse_morph_radius_list(value: &str) -> MorphRadiusCorners {
    let tokens: Vec<f64> = value
        .trim()
        .split(is_js_space)
        .map(js_parse_float)
        .filter(|n| n.is_finite() && *n >= 0.0)
        .collect();
    let a = tokens.first().copied().unwrap_or(0.0);
    let b = tokens.get(1).copied().unwrap_or(a);
    let c = tokens.get(2).copied().unwrap_or(a);
    let d = tokens.get(3).copied().unwrap_or(b);
    [a, b, c, d]
}

/// `roundness(r, minSide) = minSide > 0 ? r / minSide : 0` (L/vt-morph-radius.ts:35-37).
// L/vt-morph-radius.ts:35-37
fn roundness(r: f64, min_side: f64) -> f64 {
    if min_side > 0.0 { r / min_side } else { 0.0 }
}

/// L/vt-morph-radius.ts:43-64. The TS returns a CSS `"rH… / rV…"` string of `fmt` (4-decimal,
/// `js_to_fixed`) values; the port returns the same numbers as `(horizontal, vertical)` local radii
/// (in the new box's space, MOR-041).
// L/vt-morph-radius.ts:43-64
pub fn compensated_morph_radius_at(
    r_from: MorphRadiusCorners,
    r_to: MorphRadiusCorners,
    q: f64,
    bx: RadiusBox,
) -> (Radii, Radii) {
    let RadiusBox {
        w0,
        h0,
        w,
        h,
        w1,
        h1,
    } = bx;
    let min0 = js_min(w0, h0);
    let min1 = js_min(w1, h1);
    let min_q = js_min(w, h);
    let div_w = if w > 0.0 { w } else { 1.0 };
    let div_h = if h > 0.0 { h } else { 1.0 };

    let r_ua = [
        lerp(roundness(r_from[0], min0), roundness(r_to[0], min1), q) * min_q,
        lerp(roundness(r_from[1], min0), roundness(r_to[1], min1), q) * min_q,
        lerp(roundness(r_from[2], min0), roundness(r_to[2], min1), q) * min_q,
        lerp(roundness(r_from[3], min0), roundness(r_to[3], min1), q) * min_q,
    ];

    let r_h = [
        fmt((r_ua[0] * w1) / div_w),
        fmt((r_ua[1] * w1) / div_w),
        fmt((r_ua[2] * w1) / div_w),
        fmt((r_ua[3] * w1) / div_w),
    ];
    let r_v = [
        fmt((r_ua[0] * h1) / div_h),
        fmt((r_ua[1] * h1) / div_h),
        fmt((r_ua[2] * h1) / div_h),
        fmt((r_ua[3] * h1) / div_h),
    ];
    (r_h, r_v)
}

/// `roundRadiusPx(v) = Math.round(v * 100) / 100` (L/use-view-transition-morph.ts:381-383).
// L/use-view-transition-morph.ts:381-383
fn round_radius_px(v: f64) -> f64 {
    js_round(v * 100.0) / 100.0
}

/// `NON_FINITE_RADIUS_PX` (L/use-view-transition-morph.ts:328): the px value a non-finite or unparsable
/// `border-radius` token resolves to (`calc(infinity * 1px)`, Tailwind's `rounded-full`). The port's radii are
/// resolved px handed over by the parts (ICR C-MORPHMATH-1), so a pill endpoint passes this constant and
/// [`resolve_morph_border_radius`] clamps it to half the short side.
pub const NON_FINITE_RADIUS_PX: f64 = 1e9;

/// `resolveMorphBorderRadius` (L/use-view-transition-morph.ts:370-412) after CSS token resolution:
/// input = resolved px corner radii and the element's layout box; applies the ≥0 clamp, the CSS overlap
/// factor and `round(r·f, 0.01)`. Non-positive box → zeros. MOR-040.
///
/// The TS also resolves computed-style tokens (`%`, `rem`, `em`, `calc(infinity * 1px)`) and
/// re-serializes the shorthand; those are the binding's job (a computed-style read), so only the numeric
/// core is ported here (see `docs/icr/C-MORPHMATH.md`).
// L/use-view-transition-morph.ts:370-412
pub fn resolve_morph_border_radius(radii_px: Radii, w: f64, h: f64) -> Radii {
    if !(w > 0.0 && h > 0.0) {
        return [0.0; 4];
    }
    // `Math.max(0, n)` per corner (L/use-view-transition-morph.ts:344-360).
    let [tl, tr, br, bl] = radii_px.map(|r| js_max(0.0, r));
    // CSS corner-overlap rule (css-backgrounds-3 §5.5): one uniform factor over all four edges.
    // Zero sums divide to Infinity, which `Math.min` ignores in favour of 1.
    let f = js_min_all(&[
        1.0,
        w / (tl + tr),
        w / (bl + br),
        h / (tr + br),
        h / (tl + bl),
    ]);
    [tl, tr, br, bl].map(|r| round_radius_px(r * f))
}
