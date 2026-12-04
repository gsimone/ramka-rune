//! Item and trigger registries of `L/lightbox-root.tsx` + `L/scroll-trigger.ts:129-143`: `resolveItemIndex`,
//! `pickTriggerRegistration`, `findTrigger` / stand-ins (overflow ids), `closeTargetIndex` (via
//! [`crate::scroll_into_view::resolve_trigger_index`], owned by C-STI), `focusReturnTarget`, mid-open adoption,
//! pending-open resolution.
//!
//! Spec: LIF-004, 005, 009, 010, 013, 014, IDX-001…009, CLS-020, FOC-003, TRG-002, UI-207. Owner:
//! **C-REGISTRY**. Index results that are `-1` in TS are `-1` here (`isize`) where the TS returns numbers.
//!
//! Data flow. ramka keeps three structures in Root dispatchers:
//! - `registeredItemsRef: Set<number>` (LIF-009's registered item count) and the two id maps
//!   `itemIndexByIdRef` / `itemIdByIndexRef` (R:415-416, written by `registerItemId`, R:1624-1641);
//! - `keyedTriggersRef: Map<string, Registration[]>` (own registrations, R:847) and
//!   `overflowTriggersRef` (stand-ins for `overflowItemIds`, R:852), appended by `syncTrigger`
//!   (R:1499-1529) and spliced by `unsyncTrigger` (R:1531-1545);
//!   and the `itemIds` prop, which answers before items mount (R:417-423).
//!
//! This type holds exactly those, with `Option<TriggerId>` in place of element identity and
//! [`TriggerMeasure::attached`] in place of `element.isConnected`.
//!
//! Additive methods (beyond the frozen signature list) carry the state the frozen reads need; they are
//! requested for formalisation in `docs/icr/C-REGISTRY.md` (ICR C-REGISTRY-1):
//! [`Registry::set_item_ids`] (the `itemIds` fallback of `itemIdAt`), [`Registry::set_opening`] /
//! [`Registry::opening_trigger`] (the `origin` preference of `pickTriggerRegistration` inside `findTrigger`)
//! and [`Registry::adopt_opening_trigger`] (IDX-008, which takes the registration that `syncTrigger` is
//! currently syncing — ramka never guesses by scanning).

use std::collections::BTreeMap;
use std::rc::Rc;

use crate::scroll_into_view::resolve_trigger_index;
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

/// R:415-423, R:847-872, R:1499-1545: the two id maps, the `itemIds` fallback and the two trigger
/// registration lists.
#[derive(Clone, Debug, Default)]
pub struct Registry {
    /// Mounted items, ascending by `index` (`itemIdByIndex` order).
    items: Vec<ItemSpec>,
    /// `itemIndexByIdRef`: `itemId` → index (R:415).
    item_index_by_id: BTreeMap<ItemId, usize>,
    /// `itemIdByIndexRef`: index → `itemId` (R:416).
    item_id_by_index: BTreeMap<usize, ItemId>,
    /// The `itemIds` prop (`listedItemsRef`, R:417-423): answers for items that are not mounted.
    listed: Option<Vec<ItemId>>,
    /// Registrations in registration order (oldest first; `pick` scans newest → oldest).
    triggers: Vec<TriggerSpec>,
    /// `element?.isConnected` per registration (IDX-006).
    trigger_attached: BTreeMap<TriggerId, bool>,
    /// `keyedTriggersRef`: own registrations per `itemId` (R:847).
    keyed: BTreeMap<ItemId, Vec<TriggerId>>,
    /// `overflowTriggersRef`: stand-ins per `overflowItemIds` entry (R:852).
    overflow: BTreeMap<ItemId, Vec<TriggerId>>,
    /// `openingTriggerElementRef` (R:850) — the registration `pick` prefers.
    opening: Option<TriggerId>,
    /// `openingItemIdRef` (R:878) — the item a remounted opening trigger is adopted for (IDX-008).
    opening_item: Option<ItemId>,
}

impl Registry {
    pub fn new() -> Self {
        Self::default()
    }

    /// R:554-564, R:1624-1641: the set of registered `(itemId, index)` pairs.
    ///
    /// `registeredItemsRef` is a `Set<number>`, so the count is over distinct indices; a second
    /// registration of one index replaces the first (IDX-002 "set both maps"). Events, in this order:
    /// [`RegistryEvent::CountChanged`] when the registered index count changes (LIF-009), then one
    /// [`RegistryEvent::ItemReplaced`] per index whose `itemId` changed while both are registered
    /// (IDX-004), ascending. A gallery swap raises both; the consumer treats them as "re-resolve".
    pub fn set_items(&mut self, items: &[ItemSpec]) -> Vec<RegistryEvent> {
        let prev_ids = std::mem::take(&mut self.item_id_by_index);
        let prev_count = prev_ids.len();

        let mut by_index: BTreeMap<usize, ItemSpec> = BTreeMap::new();
        for item in items {
            by_index.insert(item.index, item.clone());
        }
        self.items = by_index.into_values().collect();
        self.item_index_by_id.clear();
        for item in &self.items {
            // IDX-002: two items sharing an `itemId` — the last registration wins the id → index map.
            self.item_index_by_id.insert(item.id.clone(), item.index);
            self.item_id_by_index.insert(item.index, item.id.clone());
        }

        let mut events = Vec::new();
        let next_count = self.item_id_by_index.len();
        if prev_count != next_count {
            events.push(RegistryEvent::CountChanged {
                prev: prev_count,
                next: next_count,
            });
        }
        for (index, id) in &self.item_id_by_index {
            if prev_ids.get(index).is_some_and(|prev| prev != id) {
                events.push(RegistryEvent::ItemReplaced { index: *index });
            }
        }
        events
    }

    /// Triggers in registration order plus their measurements (`attached` decides "mounted").
    ///
    /// IDX-005 / TRG:262-270: a re-sync updates a registration in place (same slot), so a trigger keeps
    /// its place in the newest→oldest scan when only its element/image/morph node changed. A registration
    /// with no measurement is treated as detached (`element?.isConnected` false).
    ///
    /// Which re-syncs are "in place": the registration object in ramka is re-created when `handleTriggerId`,
    /// `itemId` or `overflowKey` changes (TRG:291, the layout-effect deps), and React runs the old effect's
    /// cleanup first — `unsyncTrigger` (`splice`, R:1531-1545) then `syncTrigger` (`push`, R:1514-1520) — so
    /// such a registration moves to the end of its lists. Only a sync with the same `id`, `item` and
    /// `overflow` is a mutation of the same object (`regs.includes(reg)`, R:1518-1520) and keeps its slot.
    pub fn set_triggers(&mut self, t: &[TriggerSpec], m: &[TriggerMeasure]) {
        let mut attached: BTreeMap<TriggerId, bool> = BTreeMap::new();
        for measure in m {
            attached.insert(measure.id, measure.attached);
        }

        // Keep registrations that are still the same object in their previous order (a re-sync appends
        // nothing: `add` finds the registration already in the list, R:1514-1520)...
        let mut next: Vec<TriggerSpec> = Vec::with_capacity(t.len());
        for existing in &self.triggers {
            if let Some(spec) = t.iter().find(|spec| same_registration(spec, existing)) {
                next.push(spec.clone());
            }
        }
        // ...and append the ones registering for the first time (a new trigger, or one whose `itemId` /
        // `overflowItemIds` changed and was therefore unsynced and synced again), in registration order.
        for spec in t {
            if !next
                .iter()
                .any(|existing| same_registration(existing, spec))
            {
                next.push(spec.clone());
            }
        }
        self.triggers = next;
        self.trigger_attached = self
            .triggers
            .iter()
            .map(|spec| (spec.id, attached.get(&spec.id).copied().unwrap_or(false)))
            .collect();
        self.rebuild_trigger_index();
    }

    pub fn items(&self) -> &[ItemSpec] {
        &self.items
    }

    pub fn triggers(&self) -> &[TriggerSpec] {
        &self.triggers
    }

    /// `resolveItemIndex` (IDX-001): -1 when unknown.
    ///
    /// R:424-436: `indexOfItemId(itemId) ?? -1`, i.e. the registry wins over the `itemIds` prop.
    /// `item_ids` `None` falls back to the list installed by [`Registry::set_item_ids`] (the same prop).
    pub fn resolve_item_index(&self, id: &ItemId, item_ids: Option<&[ItemId]>) -> isize {
        if let Some(index) = self.item_index_by_id.get(id) {
            return *index as isize;
        }
        let listed = item_ids.or(self.listed.as_deref());
        match listed.and_then(|ids| ids.iter().position(|listed| listed == id)) {
            Some(index) => index as isize,
            None => -1,
        }
    }

    /// R:429-432: `itemIdByIndex.get(index) ?? itemIds[index]`.
    pub fn item_id_at(&self, i: usize) -> Option<ItemId> {
        self.item_id_by_index
            .get(&i)
            .cloned()
            .or_else(|| self.listed.as_ref().and_then(|ids| ids.get(i).cloned()))
    }

    /// LIF-009 (R:571-577): `virtualSlidesCount > 0 && itemIds ? itemIds.length : itemCount > 0 ?
    /// itemCount : itemIds?.length ?? 0`.
    ///
    /// `virtual_` is "a VirtualSlides is registered"; `item_ids` `None` falls back to
    /// [`Registry::set_item_ids`]. The registry count is the number of registered item indices.
    pub fn effective_item_count(&self, item_ids: Option<&[ItemId]>, virtual_: bool) -> usize {
        let listed = item_ids.or(self.listed.as_deref());
        if virtual_ && listed.is_some() {
            return listed.map_or(0, <[ItemId]>::len);
        }
        let item_count = self.item_id_by_index.len();
        if item_count > 0 {
            item_count
        } else {
            listed.map_or(0, <[ItemId]>::len)
        }
    }

    /// `(trigger, is_stand_in)`.
    ///
    /// IDX-007 (R:859-865): the item's own connected registration first, else a `+N` stand-in (which
    /// lends no image). Both scans use [`Registry::pick_trigger_registration`] with the opening trigger
    /// as the preferred element (IDX-006), so a duplicated item resolves to the copy that opened the
    /// viewer.
    pub fn find_trigger(&self, item: &ItemId) -> Option<(TriggerId, bool)> {
        let origin = self.opening;
        if let Some(id) = self.pick_trigger_registration(self.keyed_list(item), origin) {
            return Some((id, false));
        }
        if let Some(id) = self.pick_trigger_registration(self.overflow_list(item), origin) {
            return Some((id, true));
        }
        None
    }

    /// R:866-872: `triggerAt(index) = findTrigger(itemIdAt(index))`.
    pub fn trigger_at(&self, index: usize) -> Option<(TriggerId, bool)> {
        let item = self.item_id_at(index)?;
        self.find_trigger(&item)
    }

    /// IDX-006 (R:327-340): scan newest→oldest, skip registrations whose element is not attached;
    /// return `preferred` (the opening trigger) if it is attached, else the newest attached.
    pub fn pick_trigger_registration(
        &self,
        list: &[TriggerId],
        preferred: Option<TriggerId>,
    ) -> Option<TriggerId> {
        let mut pick: Option<TriggerId> = None;
        for id in list.iter().rev() {
            if !self.is_attached(*id) {
                continue;
            }
            if Some(*id) == preferred {
                return Some(*id);
            }
            if pick.is_none() {
                pick = Some(*id);
            }
        }
        pick
    }

    /// CLS-020; `opening` = opening trigger's item index.
    ///
    /// R:959-969 → L/scroll-trigger.ts:129-143 via C-STI's [`resolve_trigger_index`] (PLAN §9.3: must
    /// call it, not re-port it). `hasTrigger(index)` is `triggerAt(index) !== null`, so a stand-in counts;
    /// `n` is the caller's `max(effectiveItemCount, itemIdByIndex.size)` (R:966).
    ///
    /// `opening = None` is the TS Root's `openingTriggerIndexRef` default: `React.useRef(0)` (R:842), a
    /// number, and the only values it ever holds are resolved indexes (R:1459, R:1615), so `origin` always
    /// yields a real index (CLS-020 "origin → openingTriggerIndex", ICR C-POSE-4).
    pub fn close_target_index(
        &self,
        morph_to: MorphTo,
        active: usize,
        opening: Option<usize>,
        n: usize,
    ) -> usize {
        // `triggerAt(index) !== null` for any JS number: nothing is registered outside `0..`.
        let has_trigger =
            |index: i64| usize::try_from(index).is_ok_and(|i| self.trigger_at(i).is_some());
        resolve_trigger_index(active, morph_to, opening.unwrap_or(0), &has_trigger, n)
    }

    /// FOC-003 / UI-207 resolution chain.
    ///
    /// R:667-695, in order: (1) `target` if attached; (2) else with a closing item id, the own
    /// registration for it (preferring `opening`), else its stand-in registration; (3) else the opening
    /// trigger if attached; (4) forget the opening trigger when it is detached (the closing item id is
    /// consumed by this call, like the ref clear at R:681); (5) none → no focus return.
    pub fn focus_return_target(
        &mut self,
        target: Option<TriggerId>,
        close_focus_item: Option<ItemId>,
        opening: Option<TriggerId>,
    ) -> Option<TriggerId> {
        let mut el = target.filter(|id| self.is_attached(*id));
        if el.is_none()
            && let Some(item) = &close_focus_item
        {
            el = self
                .pick_trigger_registration(self.keyed_list(item), opening)
                .or_else(|| self.pick_trigger_registration(self.overflow_list(item), opening));
        }
        if el.is_none()
            && let Some(id) = opening
            && self.is_attached(id)
        {
            el = Some(id);
        }
        // R:681: `closeFocusItemIdRef.current = null` — `close_focus_item` is consumed above.
        // R:682-685: don't pin a row the virtualizer already removed until the next open.
        if let Some(id) = self.opening
            && !self.is_attached(id)
        {
            self.opening = None;
        }
        el
    }

    /// The `itemIds` prop (R:417-423), for [`Registry::item_id_at`]'s fallback.
    ///
    /// ICR C-REGISTRY-1: `item_id_at` / `trigger_at` / `find_trigger` / `close_target_index` have no
    /// `item_ids` argument, so the list is installed here instead.
    pub fn set_item_ids(&mut self, item_ids: Option<Vec<ItemId>>) {
        self.listed = item_ids;
    }

    /// The opening trigger (`openingTriggerElementRef`) and its item id (`openingItemIdRef`): the
    /// preference of IDX-006 and the adoption key of IDX-008. ICR C-REGISTRY-1: the frozen API has no
    /// way to give [`Registry::find_trigger`] its `origin` argument.
    pub fn set_opening(&mut self, trigger: Option<TriggerId>, item: Option<ItemId>) {
        self.opening = trigger;
        self.opening_item = item;
    }

    pub fn opening_trigger(&self) -> Option<TriggerId> {
        self.opening
    }

    /// IDX-008 (R:1503-1511): `syncTrigger(reg)` adopts *the registration it is syncing* when, while
    /// open, that registration is connected, its `itemId` is the opening item id, and the current opening
    /// trigger element is not connected ⇒ `reg.element` / `reg.image` become the opening element / image.
    /// Returns the adopted registration (the caller re-reads its image).
    ///
    /// Two parts of the TS are the caller's: the `openRef.current` gate (R:1504) and *which* registration
    /// is syncing. `reg` MUST be the registration that just synced — ramka runs this inside `syncTrigger`,
    /// so it never adopts a copy of the same item that merely happens to be mounted (the reply-quote case:
    /// the surviving copy is found by `findTrigger` but is not the opener / `aria-expanded` trigger).
    /// The checks are in TS order:
    /// `reg.element?.isConnected`, `reg.itemId === openingItemIdRef.current`,
    /// `!openingTriggerElementRef.current?.isConnected`.
    pub fn adopt_opening_trigger(&mut self, reg: TriggerId) -> Option<TriggerId> {
        if !self.is_attached(reg) {
            return None;
        }
        // `reg.itemId === openingItemIdRef.current`: the registration's own item id (never an overflow id).
        let opening_item = self.opening_item.as_ref()?;
        if !self
            .triggers
            .iter()
            .any(|spec| spec.id == reg && &spec.item == opening_item)
        {
            return None;
        }
        if self.opening.is_some_and(|id| self.is_attached(id)) {
            return None;
        }
        self.opening = Some(reg);
        Some(reg)
    }

    fn is_attached(&self, id: TriggerId) -> bool {
        self.trigger_attached.get(&id).copied().unwrap_or(false)
    }

    fn keyed_list(&self, item: &ItemId) -> &[TriggerId] {
        self.keyed.get(item).map_or(&[], Vec::as_slice)
    }

    fn overflow_list(&self, item: &ItemId) -> &[TriggerId] {
        self.overflow.get(item).map_or(&[], Vec::as_slice)
    }

    /// R:1510-1529: own registrations under `itemId`, stand-ins under every `overflowItemIds` entry,
    /// appended unless the same registration is already there (`!regs.includes(reg)`).
    fn rebuild_trigger_index(&mut self) {
        let mut keyed: BTreeMap<ItemId, Vec<TriggerId>> = BTreeMap::new();
        let mut overflow: BTreeMap<ItemId, Vec<TriggerId>> = BTreeMap::new();
        for spec in &self.triggers {
            push_unique(keyed.entry(spec.item.clone()).or_default(), spec.id);
            for item in &spec.overflow {
                push_unique(overflow.entry(item.clone()).or_default(), spec.id);
            }
        }
        self.keyed = keyed;
        self.overflow = overflow;
    }
}

/// One ramka registration object (TG:291): re-created — hence unsynced then synced again, which moves it
/// to the end of its lists — when its id, `itemId` or overflow list changes.
fn same_registration(a: &TriggerSpec, b: &TriggerSpec) -> bool {
    a.id == b.id && a.item == b.item && a.overflow == b.overflow
}

fn push_unique(list: &mut Vec<TriggerId>, id: TriggerId) {
    if !list.contains(&id) {
        list.push(id);
    }
}

#[cfg(test)]
#[path = "registry_tests.rs"]
mod tests;
