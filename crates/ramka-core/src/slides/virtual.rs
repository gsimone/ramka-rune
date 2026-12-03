//! Port of `L/lightbox-virtual-slides.tsx` (core part): mounted window, spacers, whole-collection geometry.
//! The Rune part is `ramka::parts::virtual_slides`.
//!
//! Spec: VIR-001…010. Owner: **C-VIRTUAL**. Module path: `slides::virtual_slides` (file `virtual.rs`).

use crate::slides_geometry::SlidesGeometry;

/// Mounted window `[start, end)` (VIR-002).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VirtualWindow {
    pub start: usize,
    pub end: usize,
}

/// VIR-002: `radius = max(1, preload + overscan)`; `start = max(0, min(active, count−1) − radius)`;
/// `end = min(count, active + radius + 1)`.
pub fn virtual_window(
    count: usize,
    active_index: usize,
    preload: usize,
    overscan: usize,
) -> VirtualWindow {
    let _ = (count, active_index, preload, overscan);
    todo!("C-VIRTUAL")
}

/// VIR-004 spacer width for `n` slides: `n·(slide_width + gap) − gap` (≤ 0 ⇒ omitted, returns None).
pub fn spacer_width(n: usize, slide_width: f64, gap: f64) -> Option<f64> {
    let _ = (n, slide_width, gap);
    todo!("C-VIRTUAL")
}

/// VIR-005 whole-collection geometry from the mounted slides' measured geometry.
pub fn virtual_geometry(
    measured: &SlidesGeometry,
    start: usize,
    count: usize,
    client_width: f64,
) -> SlidesGeometry {
    let _ = (measured, start, count, client_width);
    todo!("C-VIRTUAL")
}

#[cfg(test)]
#[path = "virtual_tests.rs"]
mod tests;
