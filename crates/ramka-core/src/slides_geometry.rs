//! Port of `L/lightbox-slides-geometry.ts`: slide snap offsets measured from layout boxes
//! ([`SlidesMeasure`] instead of the DOM), equality/uniformity, index ↔ inline position, scroll progress.
//!
//! Spec: GES-101…107, B.11, AT-T01/T02 numbers. Owner: **C-GEOM**.

use crate::direction::to_inline_offset;
use crate::js::{js_max, js_min, js_or, js_round};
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
///
/// The DOM offset-parent resolution (`slideOffsetLeftInViewport`, :26-39) belongs to the binding: `left`
/// here is already the slide's laid-out x inside the track (GES-101, RTL-003). The `getBoundingClientRect`
/// fallback is DOM-only and has no analogue in the measurement struct.
pub fn measure_slides_geometry(m: &SlidesMeasure, dir: Dir) -> SlidesGeometry {
    let count = m.slides.len();
    // `viewport.clientWidth || 1`
    let client_width = js_or(m.client_width, 1.0);
    if count == 0 {
        return SlidesGeometry {
            offsets: Vec::new(),
            base: 0.0,
            step: client_width,
            count: 0,
        };
    }

    // The RTL flip mirrors around the *client* box, not the scroll box (:76).
    let reference_width = if dir == Dir::Rtl { client_width } else { 0.0 };

    let mut offsets = Vec::with_capacity(count);
    for slide in &m.slides {
        // `slide.offsetWidth || clientWidth`
        let width = js_or(slide.width, client_width);
        let left = to_inline_offset(slide.left, width, reference_width, dir);
        // Inline position that centres this slide (:81).
        offsets.push(left + width / 2.0 - client_width / 2.0);
    }
    // `offsets[0] ?? 0` — `offsets` is non-empty whenever `count > 0`.
    let base = offsets.first().copied().unwrap_or(0.0);
    let raw_step = if count > 1 {
        offsets[1] - offsets[0]
    } else {
        client_width
    };
    let step = if raw_step > 0.0 {
        raw_step
    } else {
        client_width
    };
    SlidesGeometry {
        offsets,
        base,
        step,
        count,
    }
}

/// L/lightbox-slides-geometry.ts:90-98 (exact equality). GES-102.
pub fn slides_geometry_equal(a: &SlidesGeometry, b: &SlidesGeometry) -> bool {
    a.base == b.base
        && a.step == b.step
        && a.count == b.count
        && a.offsets.len() == b.offsets.len()
        && a.offsets.iter().zip(b.offsets.iter()).all(|(x, y)| x == y)
}

/// L/lightbox-slides-geometry.ts:101-105. GES-102.
pub fn slides_geometry_is_uniform(geometry: &SlidesGeometry) -> bool {
    let SlidesGeometry {
        offsets,
        count,
        base,
        step,
    } = geometry;
    if *count < 2 || offsets.len() != *count {
        return true;
    }
    offsets
        .iter()
        .enumerate()
        .all(|(i, offset)| (offset - (base + i as f64 * step)).abs() < 1.0)
}

/// L/lightbox-slides-geometry.ts:108-113. `index` is a JS number (may be out of range). GES-105.
pub fn slide_inline_position_for_index(index: i64, geometry: &SlidesGeometry) -> f64 {
    let SlidesGeometry {
        offsets,
        count,
        base,
        step,
    } = geometry;
    if *count == 0 {
        return 0.0;
    }
    let i = js_min(js_max(0.0, index as f64), *count as f64 - 1.0);
    // `offsets[i] ?? base + i * step` — non-integer and out-of-range indices find no entry.
    offsets.get(i as usize).copied().unwrap_or(base + i * step)
}

/// L/lightbox-slides-geometry.ts:116-136. GES-106.
pub fn slide_index_from_inline_position(inline: f64, geometry: &SlidesGeometry) -> usize {
    let SlidesGeometry {
        offsets,
        count,
        base,
        step,
    } = geometry;
    if *count <= 1 {
        return 0;
    }

    // Fast path: uniform stride (full-bleed slides). A geometry with no stored offsets is uniform by
    // construction (`Lightbox.VirtualSlides`).
    if (offsets.is_empty() || slides_geometry_is_uniform(geometry)) && *step > 0.0 {
        let rounded = js_round((inline - base) / step);
        let clamped = js_min(js_max(rounded, 0.0), *count as f64 - 1.0);
        return clamped as usize;
    }

    let mut best = 0usize;
    let mut best_dist = f64::INFINITY;
    for (i, offset) in offsets.iter().enumerate() {
        let dist = (inline - offset).abs();
        if dist < best_dist {
            best_dist = dist;
            best = i;
        }
    }
    best
}

/// L/lightbox-slides-geometry.ts:143-167. GES-107.
pub fn slides_scroll_progress_at(inline: f64, geometry: &SlidesGeometry) -> f64 {
    let SlidesGeometry {
        offsets,
        count,
        base,
        step,
    } = geometry;
    if *count <= 1 {
        return 0.0;
    }

    if offsets.len() == *count {
        let first = offsets[0];
        let last = offsets[count - 1];
        if inline <= first {
            return 0.0;
        }
        if inline >= last {
            return 1.0;
        }
        for i in 0..count - 1 {
            let a = offsets[i];
            let b = offsets[i + 1];
            if inline <= b {
                // `(b - a || 1)` — a zero-width gap never divides.
                let t = (inline - a) / js_or(b - a, 1.0);
                return (i as f64 + t) / (*count as f64 - 1.0);
            }
        }
        return 1.0;
    }

    // Legacy geometry without offsets.
    let logical_max = js_max(0.0, *count as f64 - 1.0) * step;
    if logical_max <= 0.0 {
        return 0.0;
    }
    js_min(1.0, js_max(0.0, (inline - base) / logical_max))
}

/// `pmax = max(0, scrollWidth − clientWidth)` (GES-104).
pub fn slides_pmax(m: &SlidesMeasure) -> f64 {
    js_max(0.0, m.scroll_width - m.client_width)
}

#[cfg(test)]
#[path = "slides_geometry_tests.rs"]
mod tests;
