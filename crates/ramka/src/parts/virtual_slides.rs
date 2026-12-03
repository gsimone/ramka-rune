//! VirtualSlides part (`L/lightbox-virtual-slides.tsx` DOM side): mounted window + spacers from
//! `ramka_core::slides::virtual_slides`, slides keyed by itemId (VIR-003).
//!
//! Spec: VIR-001…010. Owner: **C-VIRTUAL**.

use ramka_core::ItemId;
use rune::{Cx, El};

use crate::ctx::Lb;

pub struct VirtualSlides<'a, S: 'static> {
    pub(crate) lb: &'a Lb<'a, S>,
    pub(crate) preload: usize,
    pub(crate) overscan: usize,
    pub(crate) gap: f32,
    pub(crate) slide: Option<super::slides::SlideByIdFn<'a>>,
}

/// Defaults: `preload 1`, `overscan 2` (VIR-001).
pub fn virtual_slides<'a, S: 'static>(lb: &'a Lb<'a, S>) -> VirtualSlides<'a, S> {
    VirtualSlides {
        lb,
        preload: 1,
        overscan: 2,
        gap: 0.0,
        slide: None,
    }
}

impl<'a, S: 'static> VirtualSlides<'a, S> {
    pub fn preload(mut self, n: usize) -> Self {
        self.preload = n;
        self
    }
    pub fn overscan(mut self, n: usize) -> Self {
        self.overscan = n;
        self
    }
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }
    /// `children(index, itemId)`.
    pub fn slide(mut self, f: impl Fn(usize, &ItemId) -> El + 'a) -> Self {
        self.slide = Some(Box::new(f));
        self
    }
    pub fn build(self, cx: &mut Cx<S>) -> El {
        let _ = (cx, self.lb);
        todo!("C-VIRTUAL")
    }
}

#[cfg(test)]
mod tests {
    #[allow(unused_imports)]
    use super::*;

    #[test]
    #[ignore = "W0 stub: C-VIRTUAL replaces this with real tests (use LightboxState::for_test + rune::Runtime)"]
    fn placeholder() {}
}
