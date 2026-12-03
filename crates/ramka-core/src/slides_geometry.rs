//! Port of `L/lightbox-slides-geometry.ts`: slide snap offsets measured from layout boxes
//! ([`SlidesMeasure`] instead of the DOM), equality/uniformity, index ↔ inline position, scroll progress.
//!
//! Spec: GES-101…107, B.11, AT-T01/T02 numbers. Owner: **C-GEOM**.

use crate::types::Dir;
use crate::view::SlidesMeasure;

/// `SlidesGeometry` (L/lightbox-slides-geometry.ts:43-58).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SlidesGeometry {
    /// Inline scroll position that centres each slide (length = `count`).
    pub offsets: Vec<f64>,
    /// `offsets[0]`.
    pub base: f64,
    /// Stride between slide 0 and 1 (uniform tracks).
    pub step: f64,
    pub count: usize,
}

/// L/lightbox-slides-geometry.ts:63-87, measured from `m.slides` (layout `left`/`width`, physical) and
/// `m.client_width`. GES-101.
pub fn measure_slides_geometry(m: &SlidesMeasure, dir: Dir) -> SlidesGeometry {
    let _ = (m, dir);
    todo!("C-GEOM")
}

/// L/lightbox-slides-geometry.ts:90-98 (exact equality). GES-102.
pub fn slides_geometry_equal(a: &SlidesGeometry, b: &SlidesGeometry) -> bool {
    let _ = (a, b);
    todo!("C-GEOM")
}

/// L/lightbox-slides-geometry.ts:101-105. GES-102.
pub fn slides_geometry_is_uniform(geometry: &SlidesGeometry) -> bool {
    let _ = geometry;
    todo!("C-GEOM")
}

/// L/lightbox-slides-geometry.ts:108-113. `index` is a JS number (may be out of range). GES-105.
pub fn slide_inline_position_for_index(index: i64, geometry: &SlidesGeometry) -> f64 {
    let _ = (index, geometry);
    todo!("C-GEOM")
}

/// L/lightbox-slides-geometry.ts:116-136. GES-106.
pub fn slide_index_from_inline_position(inline: f64, geometry: &SlidesGeometry) -> usize {
    let _ = (inline, geometry);
    todo!("C-GEOM")
}

/// L/lightbox-slides-geometry.ts:143-167. GES-107.
pub fn slides_scroll_progress_at(inline: f64, geometry: &SlidesGeometry) -> f64 {
    let _ = (inline, geometry);
    todo!("C-GEOM")
}

/// `pmax = max(0, scrollWidth − clientWidth)` (GES-104).
pub fn slides_pmax(m: &SlidesMeasure) -> f64 {
    let _ = m;
    todo!("C-GEOM")
}

#[cfg(test)]
#[path = "slides_geometry_tests.rs"]
mod tests;
