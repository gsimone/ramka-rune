//! Content part (`L/lightbox-content.tsx`): the gesture surface (`on_drag` + `.touch_drags_at_once()`,
//! `on_wheel`, `on_magnify` delegating to `LightboxState` input methods), key handlers (`on_key_preview`/`on_key`
//! on the layer per PLAN §3.4), scrim click rule (UI-404 → `Action::ContentScrimClick`), label, skin opacity
//! (`ViewState.skin.content_opacity`), pull drag-target transform host.
//!
//! Spec: UI-200, 403…406, STY-018, FOC-001, RUNE-NOTES §4.1-4.3. Owner: **B-OVERLAY**. Key: `keys::content()`.

use ramka_core::ContentView;
use rune::{Cx, El};

use crate::ctx::Lb;

pub struct Content<'a, S: 'static> {
    pub(crate) lb: &'a Lb<'a, S>,
    pub(crate) label: Option<String>,
    pub(crate) children: Vec<El>,
    pub(crate) style: Option<super::StyleFn<'a, ContentView>>,
}

pub fn content<'a, S: 'static>(lb: &'a Lb<'a, S>) -> Content<'a, S> {
    Content {
        lb,
        label: None,
        children: Vec::new(),
        style: None,
    }
}

impl<'a, S: 'static> Content<'a, S> {
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }
    pub fn child(mut self, el: El) -> Self {
        self.children.push(el);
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
