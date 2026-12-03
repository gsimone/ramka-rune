//! Zoom part (`L/lightbox-zoom.tsx` DOM side): host `keys::zoom_host(i)` (unscaled, `clip_soft(0)`) and wrapper
//! `keys::zoom_wrapper(i)` with `live_scale(z)` about the centre + `live_offset([z·ox, z·oy])` (spike S4),
//! cursor (`ZoomView.cursor`), registers `ZoomProps`.
//!
//! Spec: GES-201, 751, MED-002. Owner: **B-SLIDES**.

use ramka_core::ZoomProps;
use rune::{Cx, El};

use crate::ctx::Lb;

pub struct Zoom<'a, S: 'static> {
    pub(crate) lb: &'a Lb<'a, S>,
    pub(crate) index: usize,
    pub(crate) props: ZoomProps,
    pub(crate) child: Option<El>,
}

pub fn zoom<'a, S: 'static>(lb: &'a Lb<'a, S>, index: usize) -> Zoom<'a, S> {
    Zoom {
        lb,
        index,
        props: ZoomProps::default(),
        child: None,
    }
}

impl<'a, S: 'static> Zoom<'a, S> {
    pub fn props(mut self, props: ZoomProps) -> Self {
        self.props = props;
        self
    }
    pub fn child(mut self, el: El) -> Self {
        self.child = Some(el);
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
