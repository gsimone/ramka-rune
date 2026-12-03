# ICR C-REGISTRY-1: Registry needs the `itemIds` prop and the opening trigger as inputs

- Package: C-REGISTRY
- File/symbol: crates/ramka-core/src/root/registry.rs :: `Registry`
- Kind: add
- Why:
  1. **`itemIds` fallback (LIF-004, IDX-001).** `itemIdAt(index) = itemIdByIndexRef.get(index) ??
     itemIds?.[index]` and `indexOfItemId(itemId) = itemIndexByIdRef.get(itemId) ??
     listed.indexById?.get(itemId)` (R:424-432). The prop answers for items that are not mounted
     (server render, `VirtualSlides`, a pending open). The frozen `item_id_at(&self, i)`,
     `find_trigger(&self, item)`, `trigger_at(&self, index)` and `close_target_index(&self, …)` take no
     `item_ids`, so the registry cannot use the prop there.
  2. **Opening trigger as the pick preference (IDX-006/007/009).** ramka calls
     `pickTriggerRegistration(regs, openingTriggerElementRef.current)` (R:859-865, R:667-678). The frozen
     `find_trigger(&self, item)` has no `preferred` argument, so with two attached triggers for one item it
     can only return the newest; UI-207 / keyed-triggers "the same item rendered twice (a reply quote)" needs
     the clicked copy.
  3. **Mid-open adoption (IDX-008).** `syncTrigger` compares `reg.itemId === openingItemIdRef.current` and the
     attachment of `openingTriggerElementRef.current` (R:1503-1511) for *the registration it is syncing*;
     the frozen `Registry` has no state for either, and `find_trigger` is `&self`.
- Proposed signature: accept the additive state setters (already implemented, marked `// ICR`):
  ```rust
  pub fn set_item_ids(&mut self, item_ids: Option<Vec<ItemId>>);
  pub fn set_opening(&mut self, trigger: Option<TriggerId>, item: Option<ItemId>);
  pub fn opening_trigger(&self) -> Option<TriggerId>;
  pub fn adopt_opening_trigger(&mut self, reg: TriggerId) -> Option<TriggerId>;   // reg = the syncing one
  ```
  Alternative (only if the frozen reads may change): thread the inputs through them —
  ```rust
  pub fn item_id_at(&self, i: usize, item_ids: Option<&[ItemId]>) -> Option<ItemId>;
  pub fn find_trigger(&self, item: &ItemId, preferred: Option<TriggerId>) -> Option<(TriggerId, bool)>;
  pub fn close_target_index(&self, morph_to: MorphTo, active: usize, opening: Option<usize>, n: usize,
                            item_ids: Option<&[ItemId]>) -> usize;
  ```
- Workaround in place: the four additive methods in `registry.rs`. Every frozen signature is unchanged and
  still works registry-only when the setters are never called (`resolve_item_index` and
  `effective_item_count` also accept `item_ids` explicitly and fall back to the installed list when given
  `None`). Tests cover both paths (`lif_004_item_id_at_registry_then_listed`, `idx_009_…`,
  `idx_008_…`).
- Affected packages: **C-ROOT** — call `set_item_ids(cfg.item_ids.clone())` on every config update, and
  `set_opening(opening_trigger, opening_item)` at each open/reveal. While open, call
  `adopt_opening_trigger(reg)` **only for each TriggerSpec that actually re-synced in this pass** (a new
  `TriggerId`, or one whose measurement went detached → attached), after `set_triggers`: ramka runs the
  adoption inside `syncTrigger(reg)`, so it is keyed on the syncing registration (`reg.element?.isConnected`,
  `reg.itemId === openingItemIdRef.current`, `!openingTriggerElementRef.current?.isConnected`), not on a scan
  of the item's copies. Never call it for every trigger after every `set_triggers` — that would adopt a
  surviving duplicate (the reply-quote case) that ramka leaves alone, making it `aria-expanded` and using its
  image for the placeholder. **C-STI**: none — `close_target_index` already calls `resolve_trigger_index`,
  which is an unimplemented stub in a worker worktree (my `CLS-020` vectors assert a test-local oracle until
  it lands).

# ICR C-REGISTRY-2: `Registry::set_items` event granularity

- Package: C-REGISTRY
- File/symbol: crates/ramka-core/src/root/registry.rs :: `Registry::set_items` -> `Vec<RegistryEvent>`
- Kind: change (informational; no signature change requested)
- Why: the frozen `RegistryEvent` has only `CountChanged` and `ItemReplaced`. ramka's item registry has two
  independent registration effects — `registerItem(index)` (the `Set<number>` behind LIF-009's count) and
  `registerItemId(itemId, index)` (the id maps, IDX-002) — so one `set_items` call can change the count, the
  identity at an index, or both, and C-ROOT needs to know which. I emit `CountChanged{prev,next}` whenever the
  number of registered indices changes and `ItemReplaced{index}` for every index whose `itemId` changed while
  it stays registered (IDX-004 "same index, new item"), `CountChanged` first, then ascending indices.
- Proposed signature: unchanged. (If C-ROOT needs a stronger signal — e.g. "an itemId newly resolves to this
  index", for the pending-open / active-id adoption of IDX-002/004 — a third variant such as
  `ItemIndexed { item: ItemId, index: usize }` would be the addition.)
- Workaround in place: C-ROOT can re-resolve `resolve_item_index(active_item_id)` / the pending id after every
  `set_items` (both are O(log n)); the event list is only a hint.
- Affected packages: C-ROOT.

# ICR C-REGISTRY-3: `set_triggers` reconstructs ramka's registration identity (ordering)

- Package: C-REGISTRY
- File/symbol: crates/ramka-core/src/root/registry.rs :: `Registry::set_triggers`
- Kind: change (informational; no signature change requested)
- Why: ramka never receives a whole trigger list — `syncTrigger` appends a *registration object* to
  `keyedTriggersRef` / `overflowTriggersRef` once (`!regs.includes(reg)`, R:1514-1520) and `unsyncTrigger`
  splices it out (R:1531-1545). Order inside a list is registration order, which IDX-006's newest→oldest
  scan turns into a decision between duplicate triggers of one item. The registration object is mutated in
  place (element / image / morph node, TRG:262-270) but **re-created** whenever `handleTriggerId`, `itemId`
  or `overflowKey` changes (TRG:291, the layout-effect deps), and React runs the old cleanup first — so such
  a trigger is unsynced and synced again and ends up **last** in its lists.
- Proposed signature: unchanged.
- Workaround in place: `set_triggers` keeps a spec in its previous slot only when `id`, `item` and
  `overflow` are unchanged (the same registration object re-synced); a spec whose `item` or overflow list
  changed is appended at the end, like ramka's unsync + sync. Vectors:
  `idx_005_set_triggers_updates_in_place`.
- Affected packages: C-ROOT (no call-site change; only the pick order among duplicates of one item).
