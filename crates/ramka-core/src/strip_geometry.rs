//! Port of `L/lightbox-thumbnail-strip-geometry.ts` (travels from [`StripMeasure`] instead of the DOM;
//! transforms become numbers) and the midline padding rule of `L/lightbox-thumbnail-strip.tsx:170-200`.
//!
//! Spec: UI-501…504, UI-512, UI-502 examples, AT-T01/T02. Owner: **C-GEOM**.

use crate::direction::{inline_axis_sign, inline_track_translate_x};
use crate::js::{js_max, js_min, js_or};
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
///
/// The rect fallback (:45-65) runs only when no layout width is positive or every layout centre
/// coincides (jsdom, or boxes overlapped by absolute positioning). `StripMeasure` carries no rect
/// metrics, so the port takes the layout path unconditionally; in the fallback's collapsed-layout
/// case (`rect.width` 0) its centres degenerate to `offsetLeft + layoutWidth/2`, i.e. the same
/// values. Real block/flex tabs take the layout path in a browser.
pub fn measure_thumb_travels(m: &StripMeasure, dir: Dir) -> ThumbTravels {
    if m.thumbs.is_empty() {
        return ThumbTravels {
            travels: Vec::new(),
            widths: Vec::new(),
        };
    }

    let sign = inline_axis_sign(dir);
    // `thumb.offsetWidth || 0`
    let layout_widths: Vec<f64> = m
        .thumbs
        .iter()
        .map(|thumb| js_or(thumb.width, 0.0))
        .collect();
    // `thumb.offsetLeft + layoutWidths[i] / 2`
    let layout_centers: Vec<f64> = m
        .thumbs
        .iter()
        .zip(layout_widths.iter())
        .map(|(thumb, width)| thumb.left + width / 2.0)
        .collect();

    let origin = layout_centers[0];
    ThumbTravels {
        // `(c - origin) * sign`
        travels: layout_centers
            .iter()
            .map(|center| (center - origin) * sign)
            .collect(),
        widths: layout_widths,
    }
}

/// L/lightbox-thumbnail-strip-geometry.ts:68-77.
pub fn thumb_travel_at_progress(travels: &[f64], progress: f64) -> f64 {
    let max = travels.len().saturating_sub(1);
    if max == 0 {
        return travels.first().copied().unwrap_or(0.0);
    }
    // `Math.min(1, Math.max(0, progress)) * max`
    let f = js_min(1.0, js_max(0.0, progress)) * max as f64;
    let i0 = js_min(max as f64, f.floor());
    let i1 = js_min(max as f64, i0 + 1.0);
    // `travels[i0] ?? 0`, `travels[i1] ?? a`
    let a = travel_index(travels, i0).unwrap_or(0.0);
    let b = travel_index(travels, i1).unwrap_or(a);
    a + (b - a) * (f - i0)
}

/// L/lightbox-thumbnail-strip-geometry.ts:79-84.
pub fn thumb_travels_are_uniform(travels: &[f64]) -> bool {
    if travels.len() < 2 {
        return true;
    }
    let step = travels[1];
    if step <= 0.0 {
        return true;
    }
    travels
        .iter()
        .enumerate()
        .all(|(i, travel)| (travel - i as f64 * step).abs() < 1.0)
}

/// L/lightbox-thumbnail-strip-geometry.ts:86-93.
pub fn thumb_travels_equal(a: &[f64], b: &[f64]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    for i in 0..a.len() {
        if (a[i] - b[i]).abs() > 0.5 {
            return false;
        }
    }
    true
}

/// `trackTransform` (L/lightbox-thumbnail-strip-geometry.ts:95-102) as a number: the physical
/// `translateX` px (`inlineTrackTranslateX(travel, dir)`).
pub fn track_translate_x(travel: f64, dir: Dir) -> f64 {
    inline_track_translate_x(travel, dir)
}

/// L/lightbox-thumbnail-strip.tsx:180-188: `(padStart, padEnd) = (max(0, (rootW − firstW)/2),
/// max(0, (rootW − lastW)/2))`; `None` when `firstW <= 0` (padding left untouched). UI-503.
pub fn midline_padding(root_client_width: f64, widths: &[f64]) -> Option<(f64, f64)> {
    // `widths[0] ?? 0`, `widths[widths.length - 1] ?? firstWidth`
    let first_width = widths.first().copied().unwrap_or(0.0);
    let last_width = widths.last().copied().unwrap_or(first_width);
    if first_width > 0.0 {
        // Asymmetric pad so the first *and* last thumb (possibly different widths) reach the midline.
        let pad_start = js_max(0.0, (root_client_width - first_width) / 2.0);
        let pad_end = js_max(0.0, (root_client_width - last_width) / 2.0);
        Some((pad_start, pad_end))
    } else {
        None
    }
}

/// `travels[index]` in JS array-index semantics: `None` for non-integer, negative or out-of-range keys
/// (which is what `?? fallback` reacts to).
fn travel_index(travels: &[f64], index: f64) -> Option<f64> {
    if !index.is_finite() || index < 0.0 || index.fract() != 0.0 {
        return None;
    }
    travels.get(index as usize).copied()
}

#[cfg(test)]
#[path = "strip_geometry_tests.rs"]
mod tests;
