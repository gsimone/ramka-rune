//! Item and trigger registries of `L/lightbox-root.tsx` + `L/scroll-trigger.ts:129-143`: `resolveItemIndex`,
//! `pickTriggerRegistration`, `findTrigger` / stand-ins (overflow ids), `closeTargetIndex` (via
//! [`crate::scroll_into_view::resolve_trigger_index`], owned by C-STI), `focusReturnTarget`, mid-open adoption,
//! pending-open resolution.
//!
//! Spec: LIF-004, 005, 009, 010, 013, 014, IDX-001…009, CLS-020, FOC-003, TRG-002, UI-207. Owner:
//! **C-REGISTRY**. Index results that are `-1` in TS are `-1` here (`isize`) where the TS returns numbers.

use std::rc::Rc;

use crate::types::{Crossfade, ItemId, MorphTo, TriggerId};
use crate::view::TriggerMeasure;

/// One registered Item (index, itemId, caption — kept even when not visible, ITM-003).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemSpec {
    pub index: usize,
    pub id: ItemId,
    pub caption: Option<Rc<str>>,
}

/// One registered Trigger.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TriggerSpec {
    pub id: TriggerId,
    pub item: ItemId,
    /// `overflowItemIds` (stand-in for items without their own trigger).
    pub overflow: Vec<ItemId>,
    pub crossfade: Option<Crossfade>,
}

/// Registry changes the lifecycle must react to (LIF-009 count change, IDX-004 adoption).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegistryEvent {
    CountChanged {
        prev: usize,
        next: usize,
    },
    /// The item at the active index changed identity.
    ItemReplaced {
        index: usize,
    },
}

#[derive(Clone, Debug, Default)]
pub struct Registry {
    _owned_by_c_registry: (),
}

impl Registry {
    pub fn new() -> Self {
        todo!("C-REGISTRY")
    }
    pub fn set_items(&mut self, items: &[ItemSpec]) -> Vec<RegistryEvent> {
        let _ = items;
        todo!("C-REGISTRY")
    }
    /// Triggers in registration order plus their measurements (`attached` decides "mounted").
    pub fn set_triggers(&mut self, t: &[TriggerSpec], m: &[TriggerMeasure]) {
        let _ = (t, m);
        todo!("C-REGISTRY")
    }
    pub fn items(&self) -> &[ItemSpec] {
        todo!("C-REGISTRY")
    }
    pub fn triggers(&self) -> &[TriggerSpec] {
        todo!("C-REGISTRY")
    }
    /// `resolveItemIndex` (IDX-001): -1 when unknown.
    pub fn resolve_item_index(&self, id: &ItemId, item_ids: Option<&[ItemId]>) -> isize {
        let _ = (id, item_ids);
        todo!("C-REGISTRY")
    }
    pub fn item_id_at(&self, i: usize) -> Option<ItemId> {
        let _ = i;
        todo!("C-REGISTRY")
    }
    pub fn effective_item_count(&self, item_ids: Option<&[ItemId]>, virtual_: bool) -> usize {
        let _ = (item_ids, virtual_);
        todo!("C-REGISTRY")
    }
    /// `(trigger, is_stand_in)`.
    pub fn find_trigger(&self, item: &ItemId) -> Option<(TriggerId, bool)> {
        let _ = item;
        todo!("C-REGISTRY")
    }
    pub fn trigger_at(&self, index: usize) -> Option<(TriggerId, bool)> {
        let _ = index;
        todo!("C-REGISTRY")
    }
    pub fn pick_trigger_registration(
        &self,
        list: &[TriggerId],
        preferred: Option<TriggerId>,
    ) -> Option<TriggerId> {
        let _ = (list, preferred);
        todo!("C-REGISTRY")
    }
    /// CLS-020; `opening` = opening trigger's item index.
    pub fn close_target_index(
        &self,
        morph_to: MorphTo,
        active: usize,
        opening: Option<usize>,
        n: usize,
    ) -> usize {
        let _ = (morph_to, active, opening, n);
        todo!("C-REGISTRY")
    }
    /// FOC-003 / UI-207 resolution chain.
    pub fn focus_return_target(
        &mut self,
        target: Option<TriggerId>,
        close_focus_item: Option<ItemId>,
        opening: Option<TriggerId>,
    ) -> Option<TriggerId> {
        let _ = (target, close_focus_item, opening);
        todo!("C-REGISTRY")
    }
}

#[cfg(test)]
#[path = "registry_tests.rs"]
mod tests;
