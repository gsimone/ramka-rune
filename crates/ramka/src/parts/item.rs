//! Item part (`L/lightbox-item.tsx`): registers `ItemSpec` (index, itemId, caption) even when not visible
//! (ITM-003); renders content only while `ItemView.visible`; inert/`a11y_hidden` when inactive (ITM-004);
//! `tabpanel`/`group` role (ITM-012); pull transform host when it is the drag target.
//!
//! Spec: ITM-001…012, UI-304. Owner: **B-SLIDES**. Key: `keys::item(i)`.
//!
//! Rune mapping (`L/lightbox-item.tsx:474, 518-561`):
//! - `if (!isVisible) return null` → an empty, zero-size, inert element with **no key** (Rune has no null
//!   child); the Slide box around it keeps its layout and snap (ITM-003).
//! - `width/height: 100%` → `.w_full().h_full()` (ITM-004).
//! - `aria-hidden={!isActive}` + `inertWhen(!isActive)` → `.a11y_hidden()` + `.inert()` from `ItemView.inert`
//!   (ITM-004; inactive items leave the a11y tree, focus and hit testing).
//! - `role: hasTablist ? 'tabpanel' : 'group'` + `aria-labelledby` (`ItemView.role_tabpanel`, ITM-012/UI-304);
//!   the tab's element key stands in for the DOM id.
//! - `data-skip-fade` (STY-014) → `Transition::none()` (no entrance fade); `hidden_for_morph` (MOR-031) →
//!   opacity 0 while retained for layout.
//! - Pull-to-dismiss writes `translate(x, y) scale(s)` on the active item (`use-pull-to-dismiss.ts:263`), which
//!   is Rune's `live_offset([x, y])` + `live_scale(s)` about the centre (SPIKES S4). The channels are bound
//!   every build so I-BIND can move them without a rebuild (ICR B-SLIDES-1); without an external channel a
//!   build-latched channel presents the published value.

use std::rc::Rc;

use ramka_core::{ItemId, ItemSpec, ItemView};
use rune::{Cx, El, Live, Transition};

use crate::ctx::Lb;
use crate::keys;

pub struct Item<'a, S: 'static> {
    pub(crate) lb: &'a Lb<'a, S>,
    pub(crate) index: usize,
    pub(crate) id: Option<ItemId>,
    pub(crate) caption: Option<Rc<str>>,
    pub(crate) children: Vec<El>,
    pub(crate) style: Option<super::StyleFn<'a, ItemView>>,
    live_offset: Option<Live<[f32; 2]>>,
    live_scale: Option<Live<f32>>,
    label: Option<String>,
    role_description: Option<String>,
}

pub fn item<'a, S: 'static>(lb: &'a Lb<'a, S>, index: usize) -> Item<'a, S> {
    Item {
        lb,
        index,
        id: None,
        caption: None,
        children: Vec::new(),
        style: None,
        live_offset: None,
        live_scale: None,
        label: None,
        role_description: None,
    }
}

impl<'a, S: 'static> Item<'a, S> {
    pub fn id(mut self, id: ItemId) -> Self {
        self.id = Some(id);
        self
    }
    pub fn caption(mut self, caption: impl Into<Rc<str>>) -> Self {
        self.caption = Some(caption.into());
        self
    }
    pub fn child(mut self, el: El) -> Self {
        self.children.push(el);
        self
    }
    pub fn with_state(mut self, f: impl Fn(El, &ItemView) -> El + 'a) -> Self {
        self.style = Some(Box::new(f));
        self
    }
    /// Bind the pull transform offset to a persistent channel (I-BIND `Lives`; ICR B-SLIDES-1).
    pub fn live_offset(mut self, live: Live<[f32; 2]>) -> Self {
        self.live_offset = Some(live);
        self
    }
    /// Bind the pull transform scale to a persistent channel (I-BIND `Lives`; ICR B-SLIDES-1).
    pub fn live_scale(mut self, live: Live<f32>) -> Self {
        self.live_scale = Some(live);
        self
    }
    /// Consumer copy for `aria-label` (UI-304: the `"i+1 of n"` slide name when there is no tablist).
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }
    /// Consumer copy for `aria-roledescription` (UI-304: `"slide"`).
    pub fn role_description(mut self, text: impl Into<String>) -> Self {
        self.role_description = Some(text.into());
        self
    }

    fn view(&self) -> ItemView {
        let view = self.lb.view();
        view.items
            .iter()
            .find(|item| item.index == self.index)
            .cloned()
            .unwrap_or_else(|| {
                // Not registered yet (the pass that mounts the overlay): ramka renders an Item in the same
                // React commit that mounts it, from `activeIndex` and `preload` alone (ITM-002), so the part
                // applies the same rule instead of waiting a frame for the registry.
                let cfg = self.lb.state().config();
                let distance = ramka_core::media::item_distance(
                    self.index,
                    view.active_index,
                    view.item_count,
                    cfg.root.loop_,
                );
                let visible =
                    view.mounted && ramka_core::media::item_visible(distance, cfg.preload as f64);
                let active = visible && self.index == view.active_index;
                ItemView {
                    index: self.index,
                    visible,
                    active,
                    inert: !active,
                    ..ItemView::default()
                }
            })
    }

    /// Build without a `Cx` (for a `Slides::slide` callback).
    pub fn el(self) -> El {
        let state = self.view();
        // ITM-003: registration is independent of visibility (`registerItem` runs in an effect that also
        // runs for an item that renders null, `L/lightbox-item.tsx:459-463`).
        let id = self.id.clone().unwrap_or_else(|| {
            // ramka needs a string `itemId` (dev error when missing); the port falls back to the index so the
            // registry stays keyed and unique.
            ItemId::new(&self.index.to_string())
        });
        self.lb.register_item(ItemSpec {
            index: self.index,
            id,
            caption: self.caption.clone(),
        });

        // ITM-003 / `L/lightbox-item.tsx:561`: nothing rendered at all. No key, so `find`/`presented` see no
        // item element; the Slide box keeps its size and snap offset.
        if !state.visible {
            return rune::el().size(0.0, 0.0).a11y_hidden().inert();
        }

        // `Measurements.items[]` reads this box for the item fallback host (`parts::media`).
        self.lb.measure(keys::item(self.index));

        // ICR B-SLIDES-1: the binding's persistent per-item pull channels.
        let (live_offset, live_scale) = self.lb.lives().pull(self.index);
        let offset = self.live_offset.unwrap_or(live_offset);
        let scale = self.live_scale.unwrap_or(live_scale);

        let mut el = rune::el()
            .key(keys::item(self.index))
            // ITM-004: the Item fills its Slide (`width/height: 100%`).
            .w_full()
            .h_full()
            // Pull transform host (`translate(x, y) scale(s)`).
            .live_offset(&offset)
            .live_scale(&scale)
            .pixel_snap(false)
            .role(if state.role_tabpanel {
                "tabpanel"
            } else {
                "group"
            });
        if state.role_tabpanel {
            // UI-304: `aria-labelledby={baseId}-tab-{i}` — the tab's element key.
            el = el.labelled_by(keys::thumb(self.index));
        }
        if let Some(label) = self.label {
            el = el.label(label);
        }
        if let Some(text) = self.role_description {
            el = el.role_description(text);
        }
        if state.inert {
            // `aria-hidden={!isActive}` + `inertWhen(!isActive)` (ITM-004).
            el = el.a11y_hidden().inert();
        }
        if state.skip_fade {
            // STY-014 `data-skip-fade`: no entrance fade for this element.
            el = el.transition(Transition::none());
        }
        if state.hidden_for_morph {
            // MOR-031: retained for layout/measurement, invisible while the flight carries it.
            el = el.opacity(0.0);
        }
        for child in self.children {
            el = el.child(child);
        }
        match self.style {
            Some(style) => style(el, &state),
            None => el,
        }
    }

    pub fn build(self, cx: &mut Cx<S>) -> El {
        let _ = cx;
        self.el()
    }
}

#[cfg(test)]
mod tests {
    use ramka_core::{ItemId, ItemView, PullTransformView, ViewState};
    use rune::{Cx, El};

    use super::super::slides::testkit::{BuildRoot, Test, approx, harness, info, rect};
    use super::*;
    use crate::ctx::Lb;

    fn state(item: ItemView) -> ViewState {
        ViewState {
            mounted: true,
            open: true,
            item_count: 1,
            items: vec![item],
            ..ViewState::default()
        }
    }

    #[test]
    fn itm_003_invisible_item_renders_nothing_but_stays_registered() {
        fn build(lb: &Lb<'_, Test>, cx: &mut Cx<Test>) -> El {
            rune::col()
                .w_full()
                .h_full()
                .child(item(lb, 0).id(ItemId::new("a")).caption("cap").el())
                .child(rune::el().key("sibling").size(10.0, 10.0))
                .build(cx)
        }
        let rt = harness(build, state(ItemView::default()), (400.0, 300.0));
        assert!(rt.presented(&keys::item(0)).is_none(), "no item element");
        assert!(rt.find(&keys::item(0)).is_none());
        assert!(rt.find("sibling").is_some(), "siblings still lay out");
        let pass = rt.state.lb.published_pass();
        assert_eq!(pass.items.len(), 1);
        assert_eq!(pass.items[0].index, 0);
        assert_eq!(pass.items[0].id.as_str(), "a");
        assert_eq!(pass.items[0].caption.as_deref(), Some("cap"));
    }

    #[test]
    fn itm_004_visible_item_fills_its_slide_and_inactive_is_inert_and_hidden() {
        fn build(lb: &Lb<'_, Test>, cx: &mut Cx<Test>) -> El {
            rune::col()
                .w_full()
                .h_full()
                .child(item(lb, 0).el())
                .build(cx)
        }
        let active = harness(
            build,
            state(ItemView {
                index: 0,
                visible: true,
                active: true,
                ..ItemView::default()
            }),
            (400.0, 300.0),
        );
        assert_eq!(rect(&active, &keys::item(0)), [0.0, 0.0, 400.0, 300.0]);
        let active_info = info(&active, &keys::item(0));
        assert!(!active_info.inert);
        assert_eq!(active_info.role, "group");

        let neighbour = harness(
            build,
            state(ItemView {
                index: 0,
                visible: true,
                inert: true,
                ..ItemView::default()
            }),
            (400.0, 300.0),
        );
        assert!(
            info(&neighbour, &keys::item(0)).inert,
            "inactive items leave hit testing and focus"
        );
    }

    #[test]
    fn ui_304_tabpanel_role_when_a_tablist_is_registered() {
        fn build(lb: &Lb<'_, Test>, cx: &mut Cx<Test>) -> El {
            rune::col()
                .w_full()
                .h_full()
                .child(item(lb, 0).label("3 of 12").role_description("slide").el())
                .build(cx)
        }
        let tabbed = harness(
            build,
            state(ItemView {
                index: 0,
                visible: true,
                role_tabpanel: true,
                ..ItemView::default()
            }),
            (400.0, 300.0),
        );
        assert_eq!(info(&tabbed, &keys::item(0)).role, "tabpanel");
        let plain = harness(
            build,
            state(ItemView {
                index: 0,
                visible: true,
                ..ItemView::default()
            }),
            (400.0, 300.0),
        );
        let plain_info = info(&plain, &keys::item(0));
        assert_eq!(plain_info.role, "group");
        assert_eq!(plain_info.label.as_deref(), Some("3 of 12"));
    }

    #[test]
    fn pull_to_dismiss_transform_translates_then_scales_about_the_centre() {
        fn build(lb: &Lb<'_, Test>, cx: &mut Cx<Test>) -> El {
            rune::col()
                .w_full()
                .h_full()
                .child(item(lb, 0).el())
                .build(cx)
        }
        let rt = harness(
            build,
            state(ItemView {
                index: 0,
                visible: true,
                active: true,
                pull: Some(PullTransformView {
                    x: 10.0,
                    y: 20.0,
                    scale: 1.2,
                }),
                ..ItemView::default()
            }),
            (1000.0, 600.0),
        );
        // CSS `translate(10px, 20px) scale(1.2)` about the centre of a 1000×600 box at the origin.
        let (cx, cy) = (500.0, 300.0);
        let (w, h) = (1000.0 * 1.2, 600.0 * 1.2);
        approx(
            rect(&rt, &keys::item(0)),
            [cx - w / 2.0 + 10.0, cy - h / 2.0 + 20.0, w, h],
            1e-3,
        );
    }

    #[test]
    fn mor_031_hidden_item_keeps_its_box_at_opacity_zero() {
        fn build(lb: &Lb<'_, Test>, cx: &mut Cx<Test>) -> El {
            rune::col()
                .w_full()
                .h_full()
                .child(item(lb, 0).el())
                .build(cx)
        }
        let rt = harness(
            build,
            state(ItemView {
                index: 0,
                visible: true,
                hidden_for_morph: true,
                ..ItemView::default()
            }),
            (400.0, 300.0),
        );
        let (rect, opacity) = rt.presented(&keys::item(0)).unwrap();
        assert_eq!(rect, [0.0, 0.0, 400.0, 300.0]);
        assert_eq!(opacity, 0.0);
    }

    #[test]
    fn item_measures_its_box_for_media_and_hit_testing_fallbacks() {
        fn build(lb: &Lb<'_, Test>, cx: &mut Cx<Test>) -> El {
            rune::col()
                .w_full()
                .h_full()
                .child(items_child(lb))
                .build(cx)
        }
        fn items_child<'a>(lb: &'a Lb<'a, Test>) -> El {
            item(lb, 0).el()
        }
        let rt = harness(
            build,
            state(ItemView {
                index: 0,
                visible: true,
                ..ItemView::default()
            }),
            (400.0, 300.0),
        );
        let pass = rt.state.lb.published_pass();
        assert!(
            pass.measure_keys.contains(&keys::item(0)),
            "item box measured"
        );
    }
}
