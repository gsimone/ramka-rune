//! Layer part (Portal, `L/lightbox-portal.tsx`): returns `ramka/portal` = an unpadded full-window host whose
//! children are `ramka/layer` (full-window modal: `modal_tx`, `role("dialog")`, `autofocus`,
//! `instant_changes`, `dir`, root-fade `live_opacity`, hidden + non-hit-testable while `preparing`) and the
//! morph flight (`crate::flight::flight`). Mount it as the last child of an unpadded root, only while
//! `LightboxState::is_mounted()`.
//!
//! Spec: UI-200, 201, 300, 301, STY-015, 018, 025, RTL-001, FOC-001, LCK-001 (via modal). Owner: **B-OVERLAY**.

use ramka_core::Dir;
use rune::{Cx, El};

use crate::ctx::Lb;

pub struct Layer<'a, S: 'static> {
    pub(crate) lb: &'a Lb<'a, S>,
    pub(crate) dir: Option<Dir>,
    pub(crate) label: Option<String>,
    pub(crate) children: Vec<El>,
}

pub fn layer<'a, S: 'static>(lb: &'a Lb<'a, S>) -> Layer<'a, S> {
    Layer {
        lb,
        dir: None,
        label: None,
        children: Vec::new(),
    }
}

impl<'a, S: 'static> Layer<'a, S> {
    pub fn dir(mut self, dir: Dir) -> Self {
        self.dir = Some(dir);
        self
    }
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }
    pub fn child(mut self, el: El) -> Self {
        self.children.push(el);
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
