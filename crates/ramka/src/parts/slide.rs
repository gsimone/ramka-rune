//! Slide part (`L/lightbox-slide.tsx`): one snap box `keys::slide(i)` (always laid out; width from the
//! slides layout; `scroll-snap-align: center` semantics handled by core). Owner: **B-SLIDES**.

use rune::{Cx, El};

use crate::ctx::Lb;

pub struct Slide<'a, S: 'static> {
    pub(crate) lb: &'a Lb<'a, S>,
    pub(crate) index: usize,
    pub(crate) width: Option<f32>,
    pub(crate) children: Vec<El>,
}

pub fn slide<'a, S: 'static>(lb: &'a Lb<'a, S>, index: usize) -> Slide<'a, S> {
    Slide {
        lb,
        index,
        width: None,
        children: Vec::new(),
    }
}

impl<'a, S: 'static> Slide<'a, S> {
    /// Explicit slide width (px); default = scrollport width.
    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }
    pub fn child(mut self, el: El) -> Self {
        self.children.push(el);
        self
    }
    pub fn build(self, cx: &mut Cx<S>) -> El {
        let _ = (cx, self.lb, self.index);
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
