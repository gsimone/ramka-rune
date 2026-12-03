//! Port of `L/lightbox-thumbnail-strip.tsx`: measure/padding/remeasure (0.5 px rule), zero-latency coupling to
//! the slides position, `selectIndex` guard, 450 ms `STRIP_SCRUB` scrub, hold-then-jump, interruption from the
//! live x, reduced motion, zoom interplay.
//!
//! Spec: UI-504…514, AT-T02/T03/T07. Owner: **C-STRIP**. Fields private; type stays `Clone + Debug`.

use crate::slides_geometry::SlidesGeometry;
use crate::types::{Dir, FrameClock, NavSource};
use crate::view::{StripMeasure, StripView};

/// Facts the strip reads each call.
#[derive(Clone, Copy, Debug)]
pub struct StripCtx<'a> {
    pub locked: bool,
    pub reduced_motion: bool,
    pub dir: Dir,
    pub active_index: usize,
    /// Slides inline position `p` (GES-103).
    pub slides_inline: f64,
    pub slides_geometry: &'a SlidesGeometry,
    pub zoomed: bool,
}

/// Cross-machine writes requested by the strip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StripEffect {
    /// `commit()` → `setActiveIndex(index, source)` (possibly deferred by hold-then-jump).
    Commit { index: usize, source: NavSource },
}

#[derive(Clone, Debug)]
pub struct Strip {
    _owned_by_c_strip: (),
}

impl Strip {
    /// `scrubOnSelect` prop (default true).
    pub fn new(scrub_on_select: bool) -> Self {
        let _ = scrub_on_select;
        todo!("C-STRIP")
    }
    pub fn measure(&mut self, m: &StripMeasure, c: &StripCtx) {
        let _ = (m, c);
        todo!("C-STRIP")
    }
    /// `selectIndex(i, { source })` (UI-005 routing target).
    pub fn select_index(
        &mut self,
        i: usize,
        source: NavSource,
        c: &StripCtx,
        fc: FrameClock,
    ) -> Vec<StripEffect> {
        let _ = (i, source, c, fc);
        todo!("C-STRIP")
    }
    pub fn on_frame(&mut self, fc: FrameClock, c: &StripCtx) -> Vec<StripEffect> {
        let _ = (fc, c);
        todo!("C-STRIP")
    }
    pub fn view(&self) -> StripView {
        todo!("C-STRIP")
    }
    pub fn wants_frame(&self) -> bool {
        todo!("C-STRIP")
    }
}

#[cfg(test)]
#[path = "strip_tests.rs"]
mod tests;
