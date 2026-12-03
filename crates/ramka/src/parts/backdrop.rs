//! Backdrop part (`L/lightbox-backdrop.tsx`): inside the modal layer, full-window fill, `a11y_hidden`,
//! `on_background_press_tx` → `Action::BackdropClick`, opacity = `ViewState.skin.backdrop_opacity`.
//!
//! Spec: UI-403…406, STY-015. Owner: **B-OVERLAY**. Key: `keys::backdrop()`.

use ramka_core::ContentView;
use rune::{Color, Cx, El};

use crate::ctx::Lb;

pub struct Backdrop<'a, S: 'static> {
    pub(crate) lb: &'a Lb<'a, S>,
    pub(crate) fill: Option<Color>,
    pub(crate) style: Option<super::StyleFn<'a, ContentView>>,
}

pub fn backdrop<'a, S: 'static>(lb: &'a Lb<'a, S>) -> Backdrop<'a, S> {
    Backdrop {
        lb,
        fill: None,
        style: None,
    }
}

impl<'a, S: 'static> Backdrop<'a, S> {
    pub fn fill(mut self, c: Color) -> Self {
        self.fill = Some(c);
        self
    }
    pub fn with_state(mut self, f: impl Fn(El, &ContentView) -> El + 'a) -> Self {
        self.style = Some(Box::new(f));
        self
    }
    pub fn build(self, cx: &mut Cx<S>) -> El {
        let _ = (cx, self.lb);
        todo!("B-OVERLAY")
    }
}

#[cfg(test)]
mod tests {
    #[allow(unused_imports)]
    use super::*;

    #[test]
    #[ignore = "W0 stub: B-OVERLAY replaces this with real tests (use LightboxState::for_test + rune::Runtime)"]
    fn placeholder() {}
}
