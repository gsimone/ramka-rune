//! Slides part (`L/lightbox-slides.tsx` DOM side): scrollport (`keys::slides()`, clip) + track
//! (`keys::track()`, `live_offset` = `SlidesView.track_translate_x`, `pixel_snap(false)`), slide boxes always laid
//! out (GES-100) with explicit widths, `gap`; measures `SlidesMeasure` inputs. Custom translate, never `scroll_x`
//! (RUNE-NOTES §9).
//!
//! Spec: GES-100, 128, UI-303. Owner: **B-SLIDES**.

use ramka_core::ItemView;
use rune::{Cx, El};

use crate::ctx::Lb;

/// Renders slide `i`'s content given its `ItemView` (usually `parts::slide(lb, i).child(item(..).build(cx))`).
pub type SlideFn<'a> = Box<dyn Fn(usize, &ItemView) -> El + 'a>;

/// VirtualSlides `children(index, itemId)`.
pub type SlideByIdFn<'a> = Box<dyn Fn(usize, &ramka_core::ItemId) -> El + 'a>;

pub struct Slides<'a, S: 'static> {
    pub(crate) lb: &'a Lb<'a, S>,
    pub(crate) gap: f32,
    pub(crate) slide: Option<SlideFn<'a>>,
    pub(crate) overlay: Vec<El>,
}

pub fn slides<'a, S: 'static>(lb: &'a Lb<'a, S>) -> Slides<'a, S> {
    Slides {
        lb,
        gap: 0.0,
        slide: None,
        overlay: Vec::new(),
    }
}

impl<'a, S: 'static> Slides<'a, S> {
    /// Track column gap (px).
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }
    pub fn slide(mut self, f: impl Fn(usize, &ItemView) -> El + 'a) -> Self {
        self.slide = Some(Box::new(f));
        self
    }
    /// Non-scrolling children inside the scrollport (e.g. the docked strip, UI-619).
    pub fn overlay(mut self, el: El) -> Self {
        self.overlay.push(el);
        self
    }
    pub fn build(self, cx: &mut Cx<S>) -> El {
        let _ = (cx, self.lb);
        todo!("B-SLIDES")
    }
}

#[cfg(test)]
mod tests {
    #[allow(unused_imports)]
    use super::*;

    #[test]
    #[ignore = "W0 stub: B-SLIDES replaces this with real tests (use LightboxState::for_test + rune::Runtime)"]
    fn placeholder() {}
}
