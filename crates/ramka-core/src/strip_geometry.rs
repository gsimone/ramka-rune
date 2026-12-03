//! Port of `L/lightbox-thumbnail-strip-geometry.ts` (travels from [`StripMeasure`] instead of the DOM;
//! transforms become numbers) and the midline padding rule of `L/lightbox-thumbnail-strip.tsx:170-200`.
//!
//! Spec: UI-501…504, UI-512, UI-502 examples, AT-T01/T02. Owner: **C-GEOM**.

use crate::types::Dir;
use crate::view::StripMeasure;

/// Return of `measureThumbTravels` (L/lightbox-thumbnail-strip-geometry.ts:29-32).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ThumbTravels {
    /// Inline travel of each thumb centre from thumb 0 (sign-flipped in RTL).
    pub travels: Vec<f64>,
    pub widths: Vec<f64>,
}

/// L/lightbox-thumbnail-strip-geometry.ts:26-66 (layout path; the rect fallback is jsdom-only, SKIP).
/// Thumbs are taken in index order from `m.thumbs`.
pub fn measure_thumb_travels(m: &StripMeasure, dir: Dir) -> ThumbTravels {
    let _ = (m, dir);
    todo!("C-GEOM")
}

/// L/lightbox-thumbnail-strip-geometry.ts:68-77.
pub fn thumb_travel_at_progress(travels: &[f64], progress: f64) -> f64 {
    let _ = (travels, progress);
    todo!("C-GEOM")
}

/// L/lightbox-thumbnail-strip-geometry.ts:79-84.
pub fn thumb_travels_are_uniform(travels: &[f64]) -> bool {
    let _ = travels;
    todo!("C-GEOM")
}

/// L/lightbox-thumbnail-strip-geometry.ts:86-93.
pub fn thumb_travels_equal(a: &[f64], b: &[f64]) -> bool {
    let _ = (a, b);
    todo!("C-GEOM")
}

/// `trackTransform` (L/lightbox-thumbnail-strip-geometry.ts:95-102) as a number: the physical
/// `translateX` px (`inlineTrackTranslateX(travel, dir)`).
pub fn track_translate_x(travel: f64, dir: Dir) -> f64 {
    let _ = (travel, dir);
    todo!("C-GEOM")
}

/// L/lightbox-thumbnail-strip.tsx:180-188: `(padStart, padEnd) = (max(0, (rootW − firstW)/2),
/// max(0, (rootW − lastW)/2))`; `None` when `firstW <= 0` (padding left untouched). UI-503.
pub fn midline_padding(root_client_width: f64, widths: &[f64]) -> Option<(f64, f64)> {
    let _ = (root_client_width, widths);
    todo!("C-GEOM")
}

#[cfg(test)]
#[path = "strip_geometry_tests.rs"]
mod tests;
