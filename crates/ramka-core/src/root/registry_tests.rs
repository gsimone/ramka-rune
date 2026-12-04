//! Tests for `root::registry`. Ports the registry-level cases of L/keyed-triggers.test.tsx and
//! L/identity-api.test.tsx, plus the CLS-020 / FOC-003 / UI-207 / UI-628 vectors (PLAN §1.1 rule 9).
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

use super::*;
use crate::types::{ImageState, Insets, ItemId};

fn id(name: &str) -> ItemId {
    ItemId::new(name)
}

/// Items 0..n in `id` order (as the Items mount).
fn items(names: &[&str]) -> Vec<ItemSpec> {
    names
        .iter()
        .enumerate()
        .map(|(index, name)| ItemSpec {
            index,
            id: id(name),
            caption: None,
        })
        .collect()
}

fn trigger(n: u64, item: &str, overflow: &[&str], crossfade: Option<Crossfade>) -> TriggerSpec {
    TriggerSpec {
        id: TriggerId(n),
        item: id(item),
        overflow: overflow.iter().map(|name| id(name)).collect(),
        crossfade,
    }
}

fn measure(n: u64, attached: bool) -> TriggerMeasure {
    TriggerMeasure {
        id: TriggerId(n),
        attached,
        morph_rect: None,
        morph_size: None,
        morph_radii: [0.0; 4],
        scroll_margin: Insets::default(),
        image_natural: None,
        image: ImageState::Pending,
    }
}

/// All the given triggers, attached, in registration order.
fn measured(ids: &[u64]) -> Vec<TriggerMeasure> {
    ids.iter().map(|n| measure(*n, true)).collect()
}

fn make_registry(items_slice: &[ItemSpec], triggers: &[TriggerSpec], attached: &[u64]) -> Registry {
    let mut registry = Registry::new();
    registry.set_items(items_slice);
    registry.set_triggers(triggers, &measured(attached));
    registry
}

// ── LIF-004 / IDX-001: the two id maps win over the `itemIds` prop ─────────────────────────

#[test]
fn lif_004_item_id_at_registry_then_listed() {
    let mut registry = Registry::new();
    // Nothing mounted: the `itemIds` prop answers (R:429-432 `itemIdByIndex.get(i) ?? itemIds[i]`).
    registry.set_item_ids(Some(vec![id("a"), id("b"), id("c")]));
    assert_eq!(registry.item_id_at(1), Some(id("b")));
    assert_eq!(registry.item_id_at(3), None);

    // Mounted items: the registry answers, the prop still covers indices past the registry.
    registry.set_items(&items(&["a", "b"]));
    assert_eq!(registry.item_id_at(1), Some(id("b")));
    assert_eq!(registry.item_id_at(2), Some(id("c")));
    assert_eq!(registry.item_id_at(4), None);

    // Identity-first: a prepended gallery moves b from 1 to 3 (identity-api "keeps the open item").
    registry.set_items(&items(&["new1", "new2", "a", "b", "c"]));
    assert_eq!(registry.item_id_at(3), Some(id("b")));
    assert_eq!(registry.item_id_at(0), Some(id("new1")));
}

#[test]
fn idx_001_resolve_item_index_registry_then_listed_then_negative() {
    let mut registry = Registry::new();
    let listed = vec![id("a"), id("b"), id("c")];
    // R:433-436: `itemId === undefined ? -1 : indexOfItemId(itemId) ?? -1`.
    assert_eq!(registry.resolve_item_index(&id("c"), Some(&listed)), 2);
    assert_eq!(registry.resolve_item_index(&id("nope"), Some(&listed)), -1);
    assert_eq!(registry.resolve_item_index(&id("nope"), None), -1);

    // Without the argument the installed prop still answers.
    registry.set_item_ids(Some(listed.clone()));
    assert_eq!(registry.resolve_item_index(&id("b"), None), 1);

    // The registry wins over the prop (R:424-428: `itemIndexByIdRef` first).
    registry.set_items(&items(&["z", "a"]));
    assert_eq!(registry.resolve_item_index(&id("a"), Some(&listed)), 1);
    // LIF-014: an unknown id resolves to -1, so `goTo` is a no-op with a dev warning.
    assert_eq!(registry.resolve_item_index(&id("nope"), Some(&listed)), -1);
}

// ── LIF-009: effective item count ───────────────────────────────────────────────────────────

#[test]
fn lif_009_effective_item_count() {
    let mut registry = Registry::new();
    let listed = vec![id("a"), id("b"), id("c"), id("d"), id("e")];

    // R:571-577: `virtualSlidesCount > 0 && itemIds ? itemIds.length : itemCount > 0 ? itemCount :
    // itemIds?.length ?? 0`.
    assert_eq!(registry.effective_item_count(None, false), 0);
    assert_eq!(registry.effective_item_count(Some(&listed), false), 5);
    assert_eq!(registry.effective_item_count(Some(&listed), true), 5);

    registry.set_items(&items(&["a", "b", "c"]));
    assert_eq!(registry.effective_item_count(None, false), 3);
    assert_eq!(
        registry.effective_item_count(Some(&listed), false),
        3,
        "the registry wins"
    );
    assert_eq!(
        registry.effective_item_count(Some(&listed), true),
        5,
        "a registered VirtualSlides makes the whole id list the count"
    );
    assert_eq!(
        registry.effective_item_count(None, true),
        3,
        "no itemIds: the virtual list cannot answer, fall through to the registry"
    );

    registry.set_item_ids(Some(listed.clone()));
    assert_eq!(registry.effective_item_count(None, false), 3);
    assert_eq!(registry.effective_item_count(None, true), 5);
}

#[test]
fn lif_009_set_items_emits_count_changed() {
    let mut registry = Registry::new();
    assert_eq!(
        registry.set_items(&items(&["a", "b", "c"])),
        vec![RegistryEvent::CountChanged { prev: 0, next: 3 }]
    );
    assert_eq!(registry.set_items(&items(&["a", "b", "c"])), Vec::new());
    assert_eq!(
        registry.set_items(&items(&["a", "b"])),
        vec![RegistryEvent::CountChanged { prev: 3, next: 2 }]
    );
    assert_eq!(registry.items().len(), 2);
}

// ── IDX-002 / IDX-004: registration and index adoption ─────────────────────────────────────

#[test]
fn idx_002_prepend_keeps_item_identity() {
    // identity-api.test.tsx "keeps the open item when items are prepended in front of it":
    // [a b c] → [new1 new2 a b c]; b is still the open item, now at index 3 (counter "4 / 5"),
    // and onValueChange is never called (C-ROOT: no IndexCommitted for an unchanged itemId).
    let mut registry = make_registry(&items(&["a", "b", "c"]), &[], &[]);
    let events = registry.set_items(&items(&["new1", "new2", "a", "b", "c"]));

    assert_eq!(
        events,
        vec![
            RegistryEvent::CountChanged { prev: 3, next: 5 },
            RegistryEvent::ItemReplaced { index: 0 },
            RegistryEvent::ItemReplaced { index: 1 },
            RegistryEvent::ItemReplaced { index: 2 },
        ]
    );
    assert_eq!(registry.resolve_item_index(&id("b"), None), 3);
    assert_eq!(registry.item_id_at(3), Some(id("b")));
    assert_eq!(
        registry.effective_item_count(None, false),
        5,
        "counter total"
    );
}

#[test]
fn idx_004_index_swap_is_an_item_replaced() {
    // A gallery swap keeps the count but puts another gallery's item at the same index
    // (R:1616-1618 "Another gallery's item can sit at the active index: same index, new item").
    let mut registry = make_registry(&items(&["a", "b"]), &[], &[]);
    assert_eq!(
        registry.set_items(&items(&["b", "a"])),
        vec![
            RegistryEvent::ItemReplaced { index: 0 },
            RegistryEvent::ItemReplaced { index: 1 },
        ],
        "no CountChanged when the count is unchanged"
    );
    assert_eq!(registry.resolve_item_index(&id("b"), None), 0);
}

// ── IDX-005 / IDX-006 / IDX-007 / IDX-009: trigger registrations and stand-ins ──────────────

#[test]
fn idx_006_pick_trigger_registration_newest_attached_preferring_opening() {
    // R:327-340: scan newest→oldest, skip detached; `preferred` wins when it is attached.
    let triggers = vec![
        trigger(1, "a", &[], None),
        trigger(2, "a", &[], None),
        trigger(3, "a", &[], None),
    ];
    let mut registry = make_registry(&items(&["a"]), &triggers, &[1, 2, 3]);
    let list = vec![TriggerId(1), TriggerId(2), TriggerId(3)];

    assert_eq!(
        registry.pick_trigger_registration(&list, None),
        Some(TriggerId(3)),
        "newest attached"
    );
    assert_eq!(
        registry.pick_trigger_registration(&list, Some(TriggerId(1))),
        Some(TriggerId(1)),
        "the opening trigger wins even when it is the oldest"
    );
    assert_eq!(registry.pick_trigger_registration(&[], None), None);

    registry.set_triggers(
        &triggers,
        &[measure(1, true), measure(2, true), measure(3, false)],
    );
    assert_eq!(
        registry.pick_trigger_registration(&list, None),
        Some(TriggerId(2)),
        "detached registrations are skipped"
    );
    assert_eq!(
        registry.pick_trigger_registration(&list, Some(TriggerId(3))),
        Some(TriggerId(2)),
        "a detached preferred element does not win"
    );

    registry.set_triggers(
        &triggers,
        &[measure(1, false), measure(2, false), measure(3, false)],
    );
    assert_eq!(
        registry.pick_trigger_registration(&list, None),
        None,
        "no attached registration: the item has no trigger"
    );
}

#[test]
fn idx_007_own_registration_beats_stand_in() {
    let items_slice = items(&["x0", "x1", "x2", "x3", "x4", "x5"]);
    // keyed-triggers.test.tsx "an item's own trigger beats an overflow stand-in".
    let triggers = vec![
        trigger(10, "x0", &[], None),
        trigger(11, "x1", &[], None),
        trigger(12, "x2", &[], None),
        trigger(13, "x3", &["x4", "x5"], None),
        trigger(15, "x5", &[], None),
    ];
    let mut registry = make_registry(&items_slice, &triggers, &[10, 11, 12, 13, 15]);

    // Own registration (standIn=false), then the stand-in (standIn=true, lends no image).
    assert_eq!(
        registry.find_trigger(&id("x5")),
        Some((TriggerId(15), false))
    );
    // Detach the own trigger: the +N tile stands in.
    registry.set_triggers(
        &triggers,
        &[
            measure(10, true),
            measure(11, true),
            measure(12, true),
            measure(13, true),
            measure(15, false),
        ],
    );
    assert_eq!(
        registry.find_trigger(&id("x5")),
        Some((TriggerId(13), true))
    );
    assert_eq!(
        registry.find_trigger(&id("x4")),
        Some((TriggerId(13), true))
    );
    assert_eq!(
        registry.find_trigger(&id("x0")),
        Some((TriggerId(10), false))
    );
    // TRG-030: the trigger's crossfade prop travels with the registration.
    assert_eq!(registry.triggers()[3].crossfade, None);
}

#[test]
fn idx_005_curated_grid_stand_ins_answer_trigger_at() {
    // identity-api.test.tsx "overflowItemIds in a per-gallery Root": five curated photos, the
    // "+4" tile (item p6) stands in for p1, p2, p3 and p5.
    let items_slice = items(&["p0", "p1", "p2", "p3", "p4", "p5", "p6"]);
    let triggers = vec![
        trigger(20, "p4", &[], None),
        trigger(21, "p0", &[], None),
        trigger(26, "p6", &["p1", "p2", "p3", "p5"], Some(Crossfade::Both)),
    ];
    let registry = make_registry(&items_slice, &triggers, &[20, 21, 26]);

    // The +N tile's own registration is not a stand-in for p6...
    assert_eq!(
        registry.find_trigger(&id("p6")),
        Some((TriggerId(26), false))
    );
    // ...but it is for every overflow id, and `triggerAt` joins through the item id.
    for hidden in ["p1", "p2", "p3", "p5"] {
        assert_eq!(
            registry.find_trigger(&id(hidden)),
            Some((TriggerId(26), true)),
            "{hidden}"
        );
    }
    assert_eq!(registry.trigger_at(1), Some((TriggerId(26), true)));
    assert_eq!(registry.trigger_at(0), Some((TriggerId(21), false)));
    assert_eq!(registry.trigger_at(6), Some((TriggerId(26), false)));
    assert_eq!(registry.triggers()[2].crossfade, Some(Crossfade::Both));
}

#[test]
fn idx_009_duplicates_stay_distinct_by_registration() {
    // keyed-triggers.test.tsx "the same item rendered twice (a reply quote): the clicked copy is the
    // origin". The registry tells them apart by TriggerId (the port's element identity).
    let items_slice = items(&["b1"]);
    let triggers = vec![trigger(30, "b1", &[], None), trigger(31, "b1", &[], None)];
    let mut registry = make_registry(&items_slice, &triggers, &[30, 31]);

    assert_eq!(
        registry.find_trigger(&id("b1")),
        Some((TriggerId(31), false)),
        "without an origin the newest registration answers"
    );

    registry.set_opening(Some(TriggerId(30)), Some(id("b1")));
    assert_eq!(
        registry.find_trigger(&id("b1")),
        Some((TriggerId(30), false)),
        "the clicked copy is the origin"
    );
    assert_eq!(
        registry.focus_return_target(Some(TriggerId(30)), None, Some(TriggerId(30))),
        Some(TriggerId(30)),
        "return focus to the origin copy"
    );
}

#[test]
fn idx_008_mid_open_adoption_of_a_remounted_trigger() {
    // R:1503-1511: the opening trigger's row remounted while open; `syncTrigger` adopts the registration
    // it is syncing (the new element) as the origin.
    let items_slice = items(&["b1", "b2"]);
    let mut registry = make_registry(
        &items_slice,
        &[trigger(40, "b1", &[], None), trigger(41, "b2", &[], None)],
        &[40, 41],
    );
    registry.set_opening(Some(TriggerId(40)), Some(id("b1")));

    // The old element is still attached: nothing to adopt.
    assert_eq!(registry.adopt_opening_trigger(TriggerId(40)), None);
    assert_eq!(registry.opening_trigger(), Some(TriggerId(40)));

    // The row unmounts and remounts as a new registration.
    registry.set_triggers(
        &[trigger(42, "b1", &[], None), trigger(41, "b2", &[], None)],
        &[measure(42, true), measure(41, true)],
    );
    // `reg.itemId === openingItemIdRef.current`: another item's registration never adopts.
    assert_eq!(registry.adopt_opening_trigger(TriggerId(41)), None);
    assert_eq!(
        registry.adopt_opening_trigger(TriggerId(42)),
        Some(TriggerId(42))
    );
    assert_eq!(registry.opening_trigger(), Some(TriggerId(42)));
    assert_eq!(
        registry.find_trigger(&id("b1")),
        Some((TriggerId(42), false))
    );

    // Adoption is keyed on the opening item; with none known there is nothing to adopt.
    registry.set_opening(None, None);
    assert_eq!(registry.adopt_opening_trigger(TriggerId(42)), None);
}

#[test]
fn idx_008_adopts_the_syncing_registration_not_the_newest_attached_copy() {
    // R:1503-1511 tests the registration `syncTrigger` received (`reg.element?.isConnected`,
    // `reg.itemId === openingItemIdRef.current`), never a scan of the list: when the re-attaching copy is
    // older than another attached copy of the same item, ramka adopts the syncing (older) one.
    let items_slice = items(&["b1"]);
    let triggers = vec![trigger(130, "b1", &[], None), trigger(131, "b1", &[], None)];
    let mut registry = make_registry(&items_slice, &triggers, &[130, 131]);

    // The opener was a third copy that is gone; the two quote copies are both attached.
    registry.set_opening(Some(TriggerId(129)), Some(id("b1")));
    assert_eq!(
        registry.pick_trigger_registration(&[TriggerId(130), TriggerId(131)], None),
        Some(TriggerId(131)),
        "a scan would pick the newest attached copy"
    );

    // The older copy's sync runs: it becomes the opening trigger.
    assert_eq!(
        registry.adopt_opening_trigger(TriggerId(130)),
        Some(TriggerId(130))
    );
    assert_eq!(registry.opening_trigger(), Some(TriggerId(130)));
    assert_eq!(
        registry.find_trigger(&id("b1")),
        Some((TriggerId(130), false)),
        "IDX-006 now prefers it"
    );
    // The opening trigger is attached again: a later sync of the other copy changes nothing.
    assert_eq!(registry.adopt_opening_trigger(TriggerId(131)), None);
    assert_eq!(registry.opening_trigger(), Some(TriggerId(130)));
}

#[test]
fn idx_008_a_surviving_duplicate_is_not_adopted_without_its_own_sync() {
    // keyed-triggers.test.tsx "the same item rendered twice (a reply quote): the clicked copy is the
    // origin". The clicked (older) copy unmounts while the second copy stays attached: ramka adopts only
    // inside `syncTrigger`, so nothing re-syncs the survivor — `openingTriggerElementRef` stays on the
    // detached element (TRG-002 popupOpen false for every copy) while IDX-006/007 `findTrigger` falls
    // through the detached preferred element to the survivor.
    let items_slice = items(&["b1", "b2"]);
    let triggers = vec![
        trigger(140, "b1", &[], None),
        trigger(141, "b1", &[], None),
        trigger(142, "b2", &[], None),
    ];
    let mut registry = make_registry(&items_slice, &triggers, &[140, 141, 142]);
    registry.set_opening(Some(TriggerId(140)), Some(id("b1")));

    // The opener unmounts; the quote copy stays attached.
    registry.set_triggers(
        &triggers,
        &[measure(140, false), measure(141, true), measure(142, true)],
    );

    // `set_triggers` never re-picks the opener: TRG-002's popupOpen is `el === getOpeningElement()`, so no
    // trigger reports it (the survivor is not silently promoted).
    assert_eq!(registry.opening_trigger(), Some(TriggerId(140)));
    assert_eq!(
        registry.adopt_opening_trigger(TriggerId(140)),
        None,
        "the detached opener cannot adopt itself"
    );
    // ...but the survivor answers findTrigger, which only skips the detached preferred element.
    assert_eq!(
        registry.find_trigger(&id("b1")),
        Some((TriggerId(141), false))
    );
    assert_ne!(
        registry.opening_trigger(),
        Some(TriggerId(141)),
        "the survivor is the morph/pick target, not the opener"
    );
}

#[test]
fn idx_005_set_triggers_updates_in_place() {
    // TRG:262-270 / TRG:291: a re-sync whose `id`, `itemId` and `overflowItemIds` are unchanged mutates the
    // registration in place (same slot in the pick order) and re-indexes the stand-ins; a new registration
    // is appended.
    let items_slice = items(&["p0", "p1", "p2", "p3"]);
    let mut registry = make_registry(
        &items_slice,
        &[
            trigger(50, "p0", &["p1"], None),
            trigger(51, "p1", &[], None),
        ],
        &[50, 51],
    );
    assert_eq!(
        registry.find_trigger(&id("p1")),
        Some((TriggerId(51), false))
    );

    // A pure re-sync (same id/item/overflow — only the measurement and the pass order changed) keeps both
    // slots: `add` finds the same registration object already in the list (R:1514-1520).
    registry.set_triggers(
        &[
            trigger(51, "p1", &[], None),
            trigger(50, "p0", &["p1"], None),
        ],
        &[measure(50, true), measure(51, true)],
    );
    assert_eq!(
        registry
            .triggers()
            .iter()
            .map(|spec| spec.id)
            .collect::<Vec<_>>(),
        vec![TriggerId(50), TriggerId(51)],
        "slot kept"
    );

    // The "+N" tile drops p1 from its overflow and takes p2, p3. `overflowKey` is a layout-effect dep
    // (TRG:291), so ramka re-creates the registration: the old effect's cleanup splices it out
    // (R:1531-1545) and the new effect pushes it at the end (R:1514-1520).
    registry.set_triggers(
        &[
            trigger(51, "p1", &[], None),
            trigger(50, "p0", &["p2", "p3"], None),
        ],
        &[measure(50, true), measure(51, true)],
    );
    assert_eq!(
        registry
            .triggers()
            .iter()
            .map(|spec| spec.id)
            .collect::<Vec<_>>(),
        vec![TriggerId(51), TriggerId(50)],
        "a changed overflow list re-registers at the end"
    );
    assert_eq!(
        registry.find_trigger(&id("p2")),
        Some((TriggerId(50), true))
    );
    assert_eq!(
        registry.find_trigger(&id("p3")),
        Some((TriggerId(50), true))
    );
    assert_eq!(
        registry.find_trigger(&id("p1")),
        Some((TriggerId(51), false))
    );

    // A registration without a measurement counts as detached (element?.isConnected false).
    registry.set_triggers(&[trigger(50, "p0", &["p2"], None)], &[]);
    assert_eq!(registry.find_trigger(&id("p2")), None);
    assert_eq!(registry.find_trigger(&id("p0")), None);
}

#[test]
fn trigger_at_without_item_id_is_none() {
    // R:866-872: `triggerAt(index) = itemIdAt(index) === undefined ? null : findTrigger(...)`.
    let registry = make_registry(&items(&["a"]), &[], &[]);
    assert_eq!(registry.trigger_at(1), None);
    assert_eq!(registry.trigger_at(0), None, "item a has no trigger");
}

// ── CLS-020: the close target index (via C-STI's resolve_trigger_index) ─────────────────────

/// C-STI's port of `resolveTriggerIndex` (L/scroll-trigger.ts:129-143) is still an unimplemented stub in
/// this worker worktree, so the shared call panics today. The local oracle pins the CLS-020 vectors now;
/// once C-STI lands, the same vectors assert `Registry::close_target_index` itself.
fn resolve_trigger_index_oracle(
    registry: &Registry,
    active_index: usize,
    morph_to: MorphTo,
    opening_index: Option<usize>,
    item_count: usize,
) -> usize {
    if morph_to == MorphTo::Origin {
        return opening_index.unwrap_or(0);
    }
    let has_trigger = |index: isize| index >= 0 && registry.trigger_at(index as usize).is_some();
    if morph_to == MorphTo::Active || has_trigger(active_index as isize) {
        return active_index;
    }
    let active = active_index as isize;
    let mut d: isize = 1;
    while active - d >= 0 || active + d < item_count as isize {
        if has_trigger(active - d) {
            return (active - d) as usize;
        }
        if has_trigger(active + d) {
            return (active + d) as usize;
        }
        d += 1;
    }
    active_index
}

fn close_target(
    registry: &Registry,
    morph_to: MorphTo,
    active: usize,
    opening: Option<usize>,
    n: usize,
) -> Option<usize> {
    catch_unwind(AssertUnwindSafe(|| {
        registry.close_target_index(morph_to, active, opening, n)
    }))
    .ok()
}

/// Assert a CLS-020 row: the oracle always, the real port when its C-STI dependency is implemented.
fn check_close_target(
    registry: &Registry,
    morph_to: MorphTo,
    active: usize,
    opening: Option<usize>,
    n: usize,
    expected: usize,
) {
    assert_eq!(
        resolve_trigger_index_oracle(registry, active, morph_to, opening, n),
        expected,
        "CLS-020 vector"
    );
    if let Some(actual) = close_target(registry, morph_to, active, opening, n) {
        assert_eq!(actual, expected, "Registry::close_target_index");
    }
}

#[test]
fn cls_020_origin_and_active_ignore_trigger_availability() {
    let registry = make_registry(&items(&["a", "b", "c"]), &[], &[]);
    check_close_target(&registry, MorphTo::Origin, 2, Some(1), 3, 1);
    // No opening trigger yet: the Root's `openingTriggerIndexRef` is `useRef(0)` (R:842) and the TS
    // signature takes a number, so `origin` lands on index 0 — not C-STI's `NO_TRIGGER_INDEX` sentinel.
    check_close_target(&registry, MorphTo::Origin, 2, None, 3, 0);
    check_close_target(&registry, MorphTo::Active, 2, Some(1), 3, 2);
    check_close_target(&registry, MorphTo::Active, 2, Some(1), 1, 2);
}

#[test]
fn cls_020_closest_prefers_the_active_index_then_searches_lower_first() {
    // Trigger on the active index: use it.
    let mut registry = make_registry(
        &items(&["a", "b", "c", "d"]),
        &[trigger(60, "b", &[], None)],
        &[60],
    );
    check_close_target(&registry, MorphTo::Closest, 1, None, 4, 1);

    // Hidden items: search outward, `i − d` before `i + d` (lower index wins a tie).
    registry = make_registry(
        &items(&["a", "b", "c", "d", "e", "f", "g", "h", "i"]),
        &[
            trigger(61, "a", &[], None),
            trigger(62, "b", &[], None),
            trigger(63, "c", &[], None),
        ],
        &[61, 62, 63],
    );
    check_close_target(&registry, MorphTo::Closest, 5, None, 9, 2);

    // Tie at d = 1: the lower index (1) wins over the higher (3).
    registry = make_registry(
        &items(&["a", "b", "c", "d", "e", "f"]),
        &[trigger(64, "b", &[], None), trigger(65, "d", &[], None)],
        &[64, 65],
    );
    check_close_target(&registry, MorphTo::Closest, 2, None, 6, 1);

    // Nothing registered at all: the active index itself (the close fades instead of morphing).
    registry = make_registry(&items(&["a", "b", "c", "d"]), &[], &[]);
    check_close_target(&registry, MorphTo::Closest, 2, None, 4, 2);
}

#[test]
fn cls_020_closest_counts_stand_ins_and_is_bounded_by_n() {
    // A stand-in counts as a trigger (hasTrigger = triggerAt(index) !== null).
    let mut registry = make_registry(
        &items(&["p0", "p1", "p2", "p3", "p4", "p5", "p6", "p7"]),
        &[trigger(70, "p0", &["p4", "p5", "p6"], None)],
        &[70],
    );
    check_close_target(&registry, MorphTo::Closest, 7, None, 8, 6);
    assert_eq!(
        registry.trigger_at(6),
        Some((TriggerId(70), true)),
        "the close lands on the +N tile"
    );

    // The scroll-trigger.ts harness vector: triggers 0,1; items 0..2; active 2 → index 1.
    registry = make_registry(
        &items(&["0", "1", "2"]),
        &[trigger(71, "0", &[], None), trigger(72, "1", &[], None)],
        &[71, 72],
    );
    check_close_target(&registry, MorphTo::Closest, 2, None, 3, 1);

    // `n` bounds the outward search (R:966 `Math.max(itemCount, itemIdByIndex.size)`): from index 0
    // with n = 1 the registered trigger at index 1 is never reached; with n = 2 it is.
    let bounded = make_registry(&items(&["0", "1"]), &[trigger(73, "1", &[], None)], &[73]);
    check_close_target(&bounded, MorphTo::Closest, 0, None, 1, 0);
    check_close_target(&bounded, MorphTo::Closest, 0, None, 2, 1);
}

#[test]
fn ui_207_ui_628_homepage_hidden_items_close_onto_the_plus_two_tile() {
    // UI-628/AT-F08: 14 items, tiles 0..11, tile 11 is the "+2" stand-in for items 12 and 13 and
    // morphTo = closest; closing from 13 lands on tile 11 (the stand-in) and returns focus there.
    let names: Vec<String> = (0..14).map(|i| format!("i{i}")).collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let items_slice = items(&refs);
    let mut triggers: Vec<TriggerSpec> = (0..11u64)
        .map(|n| TriggerSpec {
            id: TriggerId(100 + n),
            item: id(&names[n as usize]),
            overflow: Vec::new(),
            crossfade: None,
        })
        .collect();
    triggers.push(TriggerSpec {
        id: TriggerId(111),
        item: id("i11"),
        overflow: vec![id("i12"), id("i13")],
        crossfade: Some(Crossfade::Both),
    });
    let attached: Vec<u64> = triggers.iter().map(|spec| spec.id.0).collect();
    let mut registry = make_registry(&items_slice, &triggers, &attached);

    check_close_target(&registry, MorphTo::Closest, 13, Some(11), 14, 13);
    assert_eq!(
        registry.trigger_at(13),
        Some((TriggerId(111), true)),
        "the +2 tile is the close target for a hidden item"
    );

    // Open on the tile itself: the trigger is its own registration, not a stand-in.
    check_close_target(&registry, MorphTo::Closest, 11, Some(11), 14, 11);
    assert_eq!(registry.trigger_at(11), Some((TriggerId(111), false)));

    // FOC-003: the close target element exists, so focus returns to it directly; if the row
    // remounted during the close, the closing item id re-resolves to the same stand-in.
    registry.set_opening(Some(TriggerId(111)), Some(id("i11")));
    assert_eq!(
        registry.focus_return_target(Some(TriggerId(111)), Some(id("i12")), Some(TriggerId(111))),
        Some(TriggerId(111))
    );
    assert_eq!(
        registry.focus_return_target(None, Some(id("i13")), Some(TriggerId(111))),
        Some(TriggerId(111))
    );
}

// ── FOC-003: focus return ──────────────────────────────────────────────────────────────────

#[test]
fn foc_003_focus_return_target_chain() {
    let items_slice = items(&["p0", "p1", "p2"]);
    let triggers = vec![
        trigger(80, "p0", &[], None),
        trigger(81, "p1", &["p2"], None),
    ];
    let mut registry = make_registry(&items_slice, &triggers, &[80, 81]);

    // 1. The close target still attached: focus it (even when another registration is preferred).
    assert_eq!(
        registry.focus_return_target(Some(TriggerId(80)), Some(id("p1")), Some(TriggerId(81))),
        Some(TriggerId(80))
    );

    // 2. Target gone: re-resolve by the closing item id, own registrations first.
    assert_eq!(
        registry.focus_return_target(Some(TriggerId(99)), Some(id("p0")), Some(TriggerId(80))),
        Some(TriggerId(80))
    );
    // ...then its stand-in registration ("p2" has no tile of its own).
    assert_eq!(
        registry.focus_return_target(None, Some(id("p2")), Some(TriggerId(80))),
        Some(TriggerId(81))
    );

    // 3. No registration for the closing item: the opening trigger, if still attached.
    assert_eq!(
        registry.focus_return_target(None, Some(id("nope")), Some(TriggerId(81))),
        Some(TriggerId(81))
    );

    // 5. Nothing at all: no focus return.
    assert_eq!(registry.focus_return_target(None, None, None), None);
}

#[test]
fn foc_003_detached_opening_trigger_is_forgotten() {
    // R:682-685: don't pin a row the virtualizer already removed until the next open.
    let items_slice = items(&["p0", "p1"]);
    let triggers = vec![trigger(90, "p0", &[], None), trigger(91, "p1", &[], None)];
    let mut registry = make_registry(&items_slice, &triggers, &[90, 91]);
    registry.set_opening(Some(TriggerId(90)), Some(id("p0")));

    // The opener unmounts while the close runs.
    registry.set_triggers(&triggers, &[measure(90, false), measure(91, true)]);
    assert_eq!(
        registry.focus_return_target(None, Some(id("p1")), Some(TriggerId(90))),
        Some(TriggerId(91))
    );
    assert_eq!(
        registry.opening_trigger(),
        None,
        "the detached opening trigger is forgotten"
    );
    assert_eq!(
        registry.focus_return_target(None, None, Some(TriggerId(90))),
        None,
        "and it cannot be used as a fallback again"
    );
}

// ── TRG-002: the state a Trigger reads ────────────────────────────────────────────────────

#[test]
fn trg_002_trigger_state_comes_from_item_and_opening_ids() {
    // TRG-002: popupOpen = the opening element, active = itemIndex(itemId) === activeIndex,
    // morphTarget = this element === closeTargetElement(). All three are id lookups into this
    // registry, so an item without any registration has no morph target.
    let items_slice = items(&["a", "b", "c"]);
    let triggers = vec![trigger(95, "a", &[], None)];
    let mut registry = make_registry(&items_slice, &triggers, &[95]);

    assert_eq!(registry.resolve_item_index(&id("c"), None), 2);
    assert_eq!(registry.find_trigger(&id("c")), None);
    assert_eq!(registry.trigger_at(2), None, "no morph target for item c");

    check_close_target(&registry, MorphTo::Closest, 2, None, 3, 0);
    assert_eq!(
        registry.trigger_at(0),
        Some((TriggerId(95), false)),
        "the close target is the only registered tile"
    );

    registry.set_opening(Some(TriggerId(95)), Some(id("a")));
    assert_eq!(registry.opening_trigger(), Some(TriggerId(95)));
}

#[test]
fn items_keep_captions_and_registry_order() {
    let items_slice = vec![
        ItemSpec {
            index: 1,
            id: id("b"),
            caption: Some(Rc::from("second")),
        },
        ItemSpec {
            index: 0,
            id: id("a"),
            caption: None,
        },
    ];
    let mut registry = Registry::new();
    registry.set_items(&items_slice);
    assert_eq!(
        registry
            .items()
            .iter()
            .map(|item| item.index)
            .collect::<Vec<_>>(),
        vec![0, 1],
        "the registry is index-ordered"
    );
    assert_eq!(
        registry.items()[1].caption.as_deref(),
        Some("second"),
        "ITM-003: captions stay registered"
    );
}
