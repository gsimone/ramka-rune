//! Port of `L/vt-morph-radius.ts` (radius track, roundness interpolation) and the numeric part of
//! `resolveMorphBorderRadius` (L/use-view-transition-morph.ts:298-412).
//!
//! Spec: MOR-040, MOR-041. Owner: **C-MORPHMATH**. Radii order `[tl, tr, br, bl]` px.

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

/// L/vt-morph-radius.ts:25-33 (parses `"a b c d"` px lists; kept for the oracle).
pub fn parse_morph_radius_list(value: &str) -> MorphRadiusCorners {
    let _ = value;
    todo!("C-MORPHMATH")
}

/// L/vt-morph-radius.ts:43-64. The TS returns a CSS `"rH… / rV…"` string of `fmt` (4-decimal,
/// `js_to_fixed`) values; the port returns the same numbers as `(horizontal, vertical)` local radii
/// (in the new box's space, MOR-041).
pub fn compensated_morph_radius_at(
    r_from: MorphRadiusCorners,
    r_to: MorphRadiusCorners,
    q: f64,
    bx: RadiusBox,
) -> (Radii, Radii) {
    let _ = (r_from, r_to, q, bx);
    todo!("C-MORPHMATH")
}

/// `resolveMorphBorderRadius` (L/use-view-transition-morph.ts:370-412) after CSS token resolution:
/// input = resolved px corner radii and the element's layout box; applies the ≥0 clamp, the CSS overlap
/// factor and `round(r·f, 0.01)`. Non-positive box → zeros. MOR-040.
pub fn resolve_morph_border_radius(radii_px: Radii, w: f64, h: f64) -> Radii {
    let _ = (radii_px, w, h);
    todo!("C-MORPHMATH")
}
