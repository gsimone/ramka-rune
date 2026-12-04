//! Stage part (`L/lightbox-stage.tsx`): optional region scoping zoom/pan keys and pull (UI-102,
//! GES-201); registers `set_has_stage` and its measurement. Owner: **B-SLIDES**. Key: `keys::stage()`.
//!
//! Rune mapping (`L/lightbox-stage.tsx:123-154`): a plain, unroled `div` that becomes the geometry / keyboard
//! / pull scope when mounted (GES-303: `stage` = Zoom host rect, `viewport` = the Stage rect if present). The
//! port fills the space its Content/subtree hands it (`grow(1)`, `min_h(0)`) so it can act as the media pane;
//! `data-ramka-stage` has no Rune equivalent. `morphRef` (the shared morph destination) is the owned flight's
//! business (ITM-006): the port has no per-node morph registration, `Measurements.stage` is what the flight
//! reads instead.

use rune::{Cx, El};

use crate::ctx::Lb;
use crate::keys;

pub struct Stage<'a, S: 'static> {
    pub(crate) lb: &'a Lb<'a, S>,
    pub(crate) children: Vec<El>,
}

pub fn stage<'a, S: 'static>(lb: &'a Lb<'a, S>) -> Stage<'a, S> {
    Stage {
        lb,
        children: Vec::new(),
    }
}

impl<'a, S: 'static> Stage<'a, S> {
    pub fn child(mut self, el: El) -> Self {
        self.children.push(el);
        self
    }

    /// Build without a `Cx`.
    pub fn el(self) -> El {
        // UI-204 / GES-303: Content scopes gallery keys, zoom shortcuts and pull to Stage when it is mounted.
        self.lb.set_has_stage();
        self.lb.measure(keys::stage());
        let mut el = rune::col().key(keys::stage()).w_full().grow(1.0).min_h(0.0);
        for child in self.children {
            el = el.child(child);
        }
        el
    }

    pub fn build(self, cx: &mut Cx<S>) -> El {
        let _ = cx;
        self.el()
    }
}

#[cfg(test)]
mod tests {
    use ramka_core::ViewState;
    use rune::{Cx, El};

    use super::super::slides::testkit::{Test, harness, rect};
    use super::*;
    use crate::ctx::Lb;

    fn state() -> ViewState {
        ViewState {
            mounted: true,
            open: true,
            ..ViewState::default()
        }
    }

    fn build(lb: &Lb<'_, Test>, cx: &mut Cx<Test>) -> El {
        stage(lb)
            .child(rune::el().key("slides-pane").w_full().h_full())
            .child(rune::el().key("chrome").size(36.0, 36.0))
            .build(cx)
    }

    #[test]
    fn stage_fills_its_parent_and_hosts_children_in_order() {
        let rt = harness(build, state(), (1280.0, 720.0));
        assert_eq!(rect(&rt, keys::stage()), [0.0, 0.0, 1280.0, 720.0]);
        assert_eq!(rect(&rt, "slides-pane"), [0.0, 0.0, 1280.0, 720.0]);
        assert_eq!(rect(&rt, "chrome")[2], 36.0);
    }

    #[test]
    fn stage_registers_has_stage_and_its_measurement() {
        let rt = harness(build, state(), (1280.0, 720.0));
        let pass = rt.state.lb.published_pass();
        assert!(pass.has_stage, "set_has_stage");
        assert!(
            pass.measure_keys.iter().any(|k| k == keys::stage()),
            "stage rect measured for GES-201/303"
        );
        let stage_layout = pass
            .layouts
            .iter()
            .find(|(k, _)| k == keys::stage())
            .and_then(|(_, r)| *r)
            .expect("stage layout read");
        assert_eq!(stage_layout, [0.0, 0.0, 1280.0, 720.0]);
    }
}
