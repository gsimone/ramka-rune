//! Media part (`L/lightbox-media.tsx`): fit box from metadata (MED-002; never from decode), image, placeholder
//! layer (PLH; `keys::placeholder(i)`), registers `ItemVisual` and measurement (morph target, radii).
//!
//! Spec: MED-002, 004, UI-610, 611. Owner: **B-SLIDES**. Key: `keys::media(i)`.

use rune::{Cx, El, Pixels};

use crate::ctx::Lb;

pub struct Media<'a, S: 'static> {
    pub(crate) lb: &'a Lb<'a, S>,
    pub(crate) index: usize,
    /// Intrinsic `(width, height)` px (MED-001).
    pub(crate) size: Option<(f32, f32)>,
    pub(crate) image: Option<Pixels>,
    pub(crate) placeholder: Option<Pixels>,
    pub(crate) radius: f32,
    pub(crate) children: Vec<El>,
}

pub fn media<'a, S: 'static>(lb: &'a Lb<'a, S>, index: usize) -> Media<'a, S> {
    Media {
        lb,
        index,
        size: None,
        image: None,
        placeholder: None,
        radius: 0.0,
        children: Vec::new(),
    }
}

impl<'a, S: 'static> Media<'a, S> {
    pub fn size(mut self, w: f32, h: f32) -> Self {
        self.size = Some((w, h));
        self
    }
    pub fn image(mut self, pixels: &Pixels) -> Self {
        self.image = Some(pixels.clone());
        self
    }
    pub fn placeholder(mut self, pixels: &Pixels) -> Self {
        self.placeholder = Some(pixels.clone());
        self
    }
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = r;
        self
    }
    /// Overlay children (e.g. the demo hairline).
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
