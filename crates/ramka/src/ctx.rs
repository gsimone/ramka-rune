//! Per-build-pass context handed to every part (PLAN §4.7). **Implemented by W0; frozen.**
//!
//! `Lb::begin` starts a build pass: it snapshots the platform environment and the layout of every key the
//! previous pass asked to measure, then clears the pass registry. Parts register what they render (items,
//! triggers, images/decor for the flight and placeholders, controls, thumbs, zoom props, keys to measure)
//! through `&Lb`. `Lb::finish` publishes the pass into `LightboxState.published`, where
//! `LightboxState::poll` (I-BIND) reads it to call `core.set_items/set_triggers/measure`.
//!
//! Ownership: the `Lens` is for handlers (`&mut S` → `&mut LightboxState`); `&LightboxState` is for reading
//! during the build (RUNE-NOTES §3.2). Interior mutability (`RefCell`) is confined to the pass registry
//! because `view` only has `&S`.

use std::rc::Rc;

use std::cell::Cell;

use ramka_core::{
    ControlId, Insets, ItemSpec, Radii, Size, TriggerId, TriggerSpec, ViewState, ZoomProps,
};
use rune::{Cx, El, Pixels, ScrollPos};

use crate::keys;
use crate::live::Lives;
use crate::state::LightboxState;

/// Handler lens: `for<'a> Fn(&'a mut S) -> &'a mut LightboxState`.
pub type Lens<S> = Rc<dyn for<'a> Fn(&'a mut S) -> &'a mut LightboxState>;

/// Decor re-rendered by the morph flight at content scale `k` and opacity (TRG "+2" scrim etc.).
pub type DecorFn = fn(k: f32, opacity: f32) -> El;

/// Platform facts sampled at `Lb::begin` (Rune `Tx` has no reduced-motion query, RUNE-NOTES §10).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PassEnv {
    pub reduced_motion: bool,
    /// `cx.hover_none()` — PointerKind fallback discriminator (PLAN §3.4).
    pub hover_none: bool,
    pub touch_controls: bool,
}

/// What a Trigger contributes to the flight / placeholders.
#[derive(Clone)]
pub struct TriggerVisual {
    pub id: TriggerId,
    /// Trigger image and its natural size (px).
    pub image: Option<(Pixels, Size)>,
    pub decor: Option<DecorFn>,
}

/// What an Item/Media contributes to the flight / placeholders.
#[derive(Clone)]
pub struct ItemVisual {
    pub index: usize,
    pub image: Option<(Pixels, Size)>,
    /// Blur/LQIP placeholder pixels (PLH fallback when no trigger source).
    pub placeholder: Option<Pixels>,
    /// Resolved media corner radii `[tl, tr, br, bl]` px (MOR-040 destination input, ICR B-SLIDES-2).
    pub radii: Radii,
}

/// Trigger geometry that is not layout (ICR B-TRIGGER-2): resolved morph radii and CSS `scroll-margin`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TriggerGeometry {
    pub id: TriggerId,
    /// Resolved corner radii `[tl, tr, br, bl]` in px (MOR-040 input).
    pub radii: Radii,
    /// CSS `scroll-margin` in px.
    pub scroll_margin: Insets,
}

/// Everything one build pass registered. Fields are public for I-BIND; parts write through `Lb` methods.
#[derive(Clone, Default)]
pub struct PassRegistry {
    pub env: PassEnv,
    pub items: Vec<ItemSpec>,
    pub triggers: Vec<TriggerSpec>,
    pub trigger_visuals: Vec<TriggerVisual>,
    pub item_visuals: Vec<ItemVisual>,
    pub controls: Vec<ControlId>,
    pub thumbs: Vec<usize>,
    pub has_stage: bool,
    pub has_strip: bool,
    /// Per-slide Zoom part props.
    /// Mounted Zoom parts and their own props (`None` = `LightboxConfig.zoom`; GES-750).
    pub zoom_props: Vec<(usize, Option<ZoomProps>)>,
    /// Keys whose layout the *next* pass reads in `Lb::begin`.
    pub measure_keys: Vec<String>,
    /// Layout (`cx.layout`, window points `[x, y, w, h]`) of the previous pass's `measure_keys`.
    pub layouts: Vec<(String, Option<[f32; 4]>)>,
    /// Accessible name for the dialog (`Content::label`, ICR B-OVERLAY-2).
    pub dialog_label: Option<String>,
    /// Per-trigger radii and scroll margin (ICR B-TRIGGER-2).
    pub trigger_geometry: Vec<TriggerGeometry>,
    /// Document `scroll-padding` (UI-627), set by the page.
    pub page_scroll_padding: Insets,
    /// The slides scrollport is the dialog's only Tab stop (`Slides::only_tab_stop`, AT-F05).
    pub only_tab_stop: bool,
}

/// The build-pass handle every part takes (`&'a Lb<'a, S>`).
pub struct Lb<'a, S: 'static> {
    pub(crate) lens: Lens<S>,
    pub(crate) st: &'a LightboxState,
}

impl<'a, S: 'static> Lb<'a, S> {
    /// Start a build pass (call once per `view`, before any part).
    pub fn begin(
        st: &'a LightboxState,
        lens: impl for<'b> Fn(&'b mut S) -> &'b mut LightboxState + 'static,
        cx: &mut Cx<S>,
    ) -> Self {
        let mut keys = st.published.borrow().measure_keys.clone();
        // The page viewport (window size, STI-010) is always read (I-BIND).
        if !keys.iter().any(|k| k == keys::page()) {
            keys.push(keys::page().to_owned());
        }
        let layouts = keys.iter().map(|k| (k.clone(), cx.layout(k))).collect();
        let env = PassEnv {
            reduced_motion: cx.is_reduced_motion(),
            hover_none: cx.hover_none(),
            touch_controls: cx.touch_controls(),
        };
        *st.pass.borrow_mut() = PassRegistry {
            env,
            layouts,
            ..PassRegistry::default()
        };
        Lb {
            lens: Rc::new(lens),
            st,
        }
    }

    /// The view state the parts render from (published by the last `poll`).
    pub fn view(&self) -> &'a ViewState {
        self.st.view()
    }

    /// Read access to the state (config, etc.).
    pub fn state(&self) -> &'a LightboxState {
        self.st
    }

    /// The live channels the binding publishes the view to (ICR B-OVERLAY-1, B-SLIDES-1, B-THUMBS-1,
    /// B-TRIGGER-3).
    pub fn lives(&self) -> &'a Lives {
        &self.st.lives
    }

    /// A closure for the page viewport's `.on_scroll_offset(..)` that mirrors the page scroll offset and
    /// maximum into the binding (`Measurements.page_scroll{,_max}`, ICR W0-SPIKES-3, SPIKES S11).
    pub fn page_scroll_watch(&self) -> impl Fn(ScrollPos) + 'static {
        let cell: std::rc::Rc<Cell<([f32; 2], [f32; 2])>> = self.st.page_scroll.clone();
        move |at: ScrollPos| cell.set((at.offset, at.max))
    }

    /// Document `scroll-padding` (UI-627).
    pub fn set_page_scroll_padding(&self, insets: Insets) {
        self.st.pass.borrow_mut().page_scroll_padding = insets;
    }

    /// Name the dialog (ICR B-OVERLAY-2): `Content::label` writes it, the Layer reads it.
    pub fn set_dialog_label(&self, label: impl Into<String>) {
        self.st.pass.borrow_mut().dialog_label = Some(label.into());
    }

    /// The dialog label registered so far in this pass.
    pub fn dialog_label(&self) -> Option<String> {
        self.st.pass.borrow().dialog_label.clone()
    }

    pub fn register_trigger_geometry(&self, g: TriggerGeometry) {
        self.st.pass.borrow_mut().trigger_geometry.push(g);
    }

    /// A clone of the handler lens (each handler closure captures one).
    pub fn lens(&self) -> Lens<S> {
        self.lens.clone()
    }

    /// Environment sampled at `begin`.
    pub fn env(&self) -> PassEnv {
        self.st.pass.borrow().env
    }

    /// Layout of `key` read at `begin` (only keys registered with [`Self::measure`] in the previous pass).
    pub fn layout(&self, key: &str) -> Option<[f32; 4]> {
        self.st
            .pass
            .borrow()
            .layouts
            .iter()
            .find(|(k, _)| k == key)
            .and_then(|(_, r)| *r)
    }

    /// Ask the next pass to read `key`'s layout.
    pub fn measure(&self, key: impl Into<String>) {
        let key = key.into();
        let mut p = self.st.pass.borrow_mut();
        if !p.measure_keys.contains(&key) {
            p.measure_keys.push(key);
        }
    }

    pub fn register_item(&self, spec: ItemSpec) {
        self.st.pass.borrow_mut().items.push(spec);
    }

    pub fn register_trigger(&self, spec: TriggerSpec) {
        self.st.pass.borrow_mut().triggers.push(spec);
    }

    pub fn register_trigger_visual(&self, v: TriggerVisual) {
        self.st.pass.borrow_mut().trigger_visuals.push(v);
    }

    pub fn register_item_visual(&self, v: ItemVisual) {
        self.st.pass.borrow_mut().item_visuals.push(v);
    }

    pub fn register_control(&self, c: ControlId) {
        self.st.pass.borrow_mut().controls.push(c);
    }

    pub fn register_thumb(&self, index: usize) {
        self.st.pass.borrow_mut().thumbs.push(index);
    }

    pub fn register_zoom_props(&self, index: usize, props: Option<ZoomProps>) {
        self.st.pass.borrow_mut().zoom_props.push((index, props));
    }

    pub fn set_has_stage(&self) {
        self.st.pass.borrow_mut().has_stage = true;
    }

    pub fn set_has_strip(&self) {
        self.st.pass.borrow_mut().has_strip = true;
    }

    /// Publish this pass (call once at the end of `view`).
    ///
    /// Keys first asked for in this pass (a part that just mounted, e.g. the prepared overlay) are read here
    /// with `cx.layout`: the read makes Rune re-run the view in the same commit once they are laid out
    /// (SPIKES S6), so the next `poll` already measures them (OPN-020's prepare/decide needs the overlay's
    /// geometry one frame after the click, not two).
    pub fn finish(self, cx: &Cx<S>) {
        {
            let mut pass = self.st.pass.borrow_mut();
            let fresh: Vec<String> = pass
                .measure_keys
                .iter()
                .filter(|k| !pass.layouts.iter().any(|(l, _)| l == *k))
                .cloned()
                .collect();
            for k in fresh {
                let r = cx.layout(&k);
                pass.layouts.push((k, r));
            }
        }
        let pass = std::mem::take(&mut *self.st.pass.borrow_mut());
        *self.st.published.borrow_mut() = pass;
    }
}
