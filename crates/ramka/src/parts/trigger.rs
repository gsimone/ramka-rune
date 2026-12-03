//! Trigger part (`L/lightbox-trigger.tsx`): a button with `has_popup(dialog)`, `expanded`, `controls`, focus ring
//! hook, `live_opacity` from `TriggerView.opacity` (TRG-020…022), image/decor registration for the flight and
//! placeholders, pass-registry registration (`TriggerSpec`) and measurement requests (morph rect, radii,
//! scroll margin). Activation → `Action::ActivateTrigger { how }` (keyboard vs pointer, UI-111).
//!
//! Spec: TRG-001…030, UI-302, IDX-005, IDX-009, LIF-020. Owner: **B-TRIGGER**. Key: `keys::trigger(id)`.

use ramka_core::{Crossfade, ItemId, Size, TriggerId, TriggerView};
use rune::{Color, Cx, El, Pixels};

use crate::ctx::{DecorFn, Lb};

pub struct Trigger<'a, S: 'static> {
    pub(crate) lb: &'a Lb<'a, S>,
    pub(crate) id: TriggerId,
    pub(crate) item: ItemId,
    pub(crate) overflow: Vec<ItemId>,
    pub(crate) crossfade: Option<Crossfade>,
    pub(crate) image: Option<(Pixels, Size)>,
    pub(crate) decor: Option<DecorFn>,
    pub(crate) children: Vec<El>,
    /// `(width, offset, color)` (UI-209: 2, 2, blue-500).
    pub(crate) focus_ring: Option<(f32, f32, Color)>,
    /// Corner radius (px) of the trigger box (morph radii source).
    pub(crate) radius: f32,
    /// Block/inline scroll margin (px) for STI (UI-627: 48 block).
    pub(crate) scroll_margin: [f32; 4],
    pub(crate) label: Option<String>,
    pub(crate) style: Option<super::StyleFn<'a, TriggerView>>,
}

/// New trigger for `item` with app-chosen stable `id`.
pub fn trigger<'a, S: 'static>(lb: &'a Lb<'a, S>, id: TriggerId, item: ItemId) -> Trigger<'a, S> {
    Trigger {
        lb,
        id,
        item,
        overflow: Vec::new(),
        crossfade: None,
        image: None,
        decor: None,
        children: Vec::new(),
        focus_ring: None,
        radius: 0.0,
        scroll_margin: [0.0; 4],
        label: None,
        style: None,
    }
}

impl<'a, S: 'static> Trigger<'a, S> {
    /// `overflowItemIds` (stand-in for items without a trigger).
    pub fn overflow(mut self, items: Vec<ItemId>) -> Self {
        self.overflow = items;
        self
    }
    pub fn crossfade(mut self, c: Crossfade) -> Self {
        self.crossfade = Some(c);
        self
    }
    /// Trigger image (cover-fit) with its natural size; also the flight's old image and the placeholder source.
    pub fn image(mut self, pixels: &Pixels, natural: Size) -> Self {
        self.image = Some((pixels.clone(), natural));
        self
    }
    /// Decor drawn over the image, re-rendered by the flight at scale `k` ("+2" scrim/text).
    pub fn decor(mut self, f: DecorFn) -> Self {
        self.decor = Some(f);
        self
    }
    pub fn child(mut self, el: El) -> Self {
        self.children.push(el);
        self
    }
    pub fn focus_ring(mut self, width: f32, offset: f32, color: Color) -> Self {
        self.focus_ring = Some((width, offset, color));
        self
    }
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = r;
        self
    }
    /// `[top, right, bottom, left]` px.
    pub fn scroll_margin(mut self, m: [f32; 4]) -> Self {
        self.scroll_margin = m;
        self
    }
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }
    /// Restyle the trigger element from its state.
    pub fn with_state(mut self, f: impl Fn(El, &TriggerView) -> El + 'a) -> Self {
        self.style = Some(Box::new(f));
        self
    }
    pub fn build(self, cx: &mut Cx<S>) -> El {
        let _ = (cx, self.lb, self.id, &self.item);
        todo!("B-TRIGGER")
    }
}

#[cfg(test)]
mod tests {
    #[allow(unused_imports)]
    use super::*;

    #[test]
    #[ignore = "W0 stub: B-TRIGGER replaces this with real tests (use LightboxState::for_test + rune::Runtime)"]
    fn placeholder() {}
}
