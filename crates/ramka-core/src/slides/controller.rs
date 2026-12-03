//! Port of `L/lightbox-slides.tsx` behaviour: programmatic jump (two-frame window), scroll observation +
//! `process()`, settle, navigation lock + 140 ms watchdog, speculative touch lock, pinch interrupt, refit
//! generations, preload gating.
//!
//! Spec: GES-110…130, 158, UI-003, UI-006, AT-E06/E07. Owner: **C-SLIDES**. Position `p` is the inline
//! position (GES-103) owned by the [`super::Scroller`]; jumps are requested via `SlidesEffect::JumpTo`.
//! Fields private; type stays `Clone + Debug`.

use crate::input::TouchInput;
use crate::slides_geometry::SlidesGeometry;
use crate::types::{Dir, FrameClock, Ms};
use crate::view::SlidesMeasure;

/// Facts the controller reads.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SlidesCtx {
    pub active_index: usize,
    pub item_count: usize,
    /// Active slide committed zoom (GES-130).
    pub active_zoom: f64,
    pub dir: Dir,
    pub loop_: bool,
}

/// Cross-machine writes requested by the controller.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SlidesEffect {
    /// `setActiveIndex(i, 'scroll')`.
    AdoptIndex(usize),
    /// Instant scroller write of inline position `p` (programmatic jump, GES-110).
    JumpTo(f64),
    /// Stop scroller motion (GES-155/126).
    StopScroller,
}

#[derive(Clone, Debug)]
pub struct SlidesController {
    _owned_by_c_slides: (),
}

impl SlidesController {
    /// Slides `preload` prop (default 1).
    pub fn new(preload: usize) -> Self {
        let _ = preload;
        todo!("C-SLIDES")
    }
    /// Refit on geometry change (GES-127).
    pub fn measure(
        &mut self,
        m: &SlidesMeasure,
        c: &SlidesCtx,
        fc: FrameClock,
    ) -> Vec<SlidesEffect> {
        let _ = (m, c, fc);
        todo!("C-SLIDES")
    }
    /// `activeIndex` committed (same frame, before paint): GES-110 jump.
    pub fn on_index_commit(
        &mut self,
        c: &SlidesCtx,
        fc: FrameClock,
        position: f64,
    ) -> Vec<SlidesEffect> {
        let _ = (c, fc, position);
        todo!("C-SLIDES")
    }
    /// "position changed" (≙ `scroll`), GES-120.
    pub fn on_position(&mut self, p: f64, c: &SlidesCtx, fc: FrameClock) {
        let _ = (p, c, fc);
        todo!("C-SLIDES")
    }
    /// "scroll end" (≙ `scrollend`), GES-121.
    pub fn on_scroll_end(&mut self, c: &SlidesCtx) -> Vec<SlidesEffect> {
        let _ = c;
        todo!("C-SLIDES")
    }
    /// Touch start/move/end on the scrollport (GES-123 speculative lock).
    pub fn on_touch(
        &mut self,
        ev: &TouchInput,
        c: &SlidesCtx,
        fc: FrameClock,
    ) -> Vec<SlidesEffect> {
        let _ = (ev, c, fc);
        todo!("C-SLIDES")
    }
    /// GES-126.
    pub fn on_pinch_interrupt(&mut self, now: Ms) {
        let _ = now;
        todo!("C-SLIDES")
    }
    /// Timers (140 ms watchdog) then rAF passes (`process()`, jump second frame, refit).
    pub fn on_frame(&mut self, fc: FrameClock, c: &SlidesCtx, position: f64) -> Vec<SlidesEffect> {
        let _ = (fc, c, position);
        todo!("C-SLIDES")
    }
    /// `navigationLocked` (UI-003).
    pub fn locked(&self) -> bool {
        todo!("C-SLIDES")
    }
    pub fn geometry(&self) -> &SlidesGeometry {
        todo!("C-SLIDES")
    }
    pub fn pmax(&self) -> f64 {
        todo!("C-SLIDES")
    }
    /// ITM-002 / GES-128 visibility window.
    pub fn item_visible(&self, index: usize, c: &SlidesCtx) -> bool {
        let _ = (index, c);
        todo!("C-SLIDES")
    }
    pub fn next_deadline(&self) -> Option<Ms> {
        todo!("C-SLIDES")
    }
    pub fn wants_frame(&self) -> bool {
        todo!("C-SLIDES")
    }
}

#[cfg(test)]
#[path = "controller_tests.rs"]
mod tests;
