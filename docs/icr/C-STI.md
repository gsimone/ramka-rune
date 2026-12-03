# ICR C-STI-1: `resolve_trigger_index` cannot express the TS `-1` return

- Package: C-STI
- File/symbol: crates/ramka-core/src/scroll_into_view.rs :: `resolve_trigger_index`
- Kind: change
- Why: `L/scroll-trigger.ts:129-143` is `resolveTriggerIndex(activeIndex, morphTo, openingIndex, hasTrigger, itemCount): number`
  and returns `openingIndex` **verbatim** for `morphTo === 'origin'` — including the `-1` the Root passes when the open
  had no trigger (`openingTriggerIndex = -1`, R:959-969 / CLS-020). `-1` then makes `triggerAt(closeTargetIndex())`
  resolve to "no element", so the close has `canMorph = false` and fades (CLS-023). The frozen signature returns
  `usize`, and `ScrollOption::…`/`MorphTo` give no other out-of-band channel, so "no trigger index" is currently
  inexpressible (returning `0` would morph into item 0's trigger — a behaviour change).
- Proposed signature:
  ```rust
  /// CLS-020; `None` = the TS `-1`.
  pub fn resolve_trigger_index(
      active_index: usize,
      morph_to: MorphTo,
      opening_index: Option<usize>,
      has_trigger: &dyn Fn(usize) -> bool,
      item_count: usize,
  ) -> Option<usize>;
  ```
  (`Registry::close_target_index` — C-REGISTRY, same `usize` problem — would then be `-> Option<usize>` or `-> isize`;
  its module doc already says "`-1` results are `isize`".)
- Workaround in place: that case returns `NO_TRIGGER_INDEX` (`usize::MAX`, documented + exported by C-STI), an index
  no registry can hold, so `Registry::trigger_at(NO_TRIGGER_INDEX)` yields `None` exactly like the TS `-1`.
  **C-REGISTRY must not assume `close_target_index()` is a valid index**; until this ICR is applied it must treat
  `usize::MAX` as "no index" (do not use it for unchecked indexing).
- Affected packages: C-REGISTRY (`Registry::close_target_index`), C-ROOT (close/reveal path, CLS-020/CLS-023).

# ICR C-STI-2: `has_trigger` predicate cannot be asked about JS out-of-range indices

- Package: C-STI
- File/symbol: crates/ramka-core/src/scroll_into_view.rs :: `resolve_trigger_index` (predicate argument)
- Kind: change
- Why: the TS loop (`ST:135-140`) calls `hasTrigger(activeIndex - d)` and `hasTrigger(activeIndex + d)` before checking
  the bound on the *other* side, so it really asks about `-1` and about `itemCount` (e.g. `activeIndex = 0, itemCount = 10`
  asks about `-1`; `activeIndex = 9, itemCount = 10` asks about `10`). ramka's own predicate is
  `Boolean(triggerAt(index))`, which answers `false` for those, and `L/scroll-trigger.test.ts` counts the calls.
  `&dyn Fn(usize) -> bool` cannot be called with `-1`.
- Proposed signature:
  ```rust
  has_trigger: &dyn Fn(isize) -> bool,   // JS numbers: may be negative or == item_count
  ```
- Workaround in place: the loop is ported on `i64` and only calls the predicate for indices in `0..item_count`
  (skipping the `-1`/`itemCount` probes). Behaviour is identical for any predicate that answers `false` outside the
  item range — which is what `Registry::trigger_at` based predicates do — and the ported test keeps the TS
  assertion `calls <= 2 * itemCount + 1` instead of the exact JS count (10 vs 11 for the no-trigger fallback).
- Affected packages: C-REGISTRY (predicate it passes), none otherwise.
