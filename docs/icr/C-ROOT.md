# ICR C-ROOT-1: Root owns the morph input guard

- Package: C-ROOT
- File/symbol: crates/ramka-core/src/root/lifecycle.rs :: `Root::{input_guard, input_guard_mut}`
- Kind: add
- Why: OPN-040/041 — the open/close morphs acquire/release `InputGuard` holds (VM:764, VM:1038, every bail
  path and both finalizers). The frozen `Root` API takes no guard argument and `RootOut` has no
  acquire/release variants, so the guard cannot live in `LightboxCore` beside the Root. PLAN §9.3 says "one
  InputGuard per LightboxCore"; with one Root per core, the Root owning it is the same thing.
- Proposed signature (implemented):
  ```rust
  pub fn input_guard(&self) -> &InputGuard;
  pub fn input_guard_mut(&mut self) -> &mut InputGuard;   // arbiter: on_wheel / on_touch_* verdicts
  ```
  `Root::next_deadline` includes the guard's wheel-quiet timer and `Root::on_timers` fires it.
- Workaround in place: as above. `RootView.input_block`: `pointer` = a View Transition is pending or running,
  `wheel`/`touch_pan` = guard attached (per-event wheel verdicts still come from `on_wheel`).
- Affected packages: I-ARBITER, I-CORE.

# ICR C-ROOT-2: item/trigger registration must go through Root

- Package: C-ROOT
- File/symbol: `Root::{set_items, set_triggers}`
- Kind: add
- Why: IDX-002 (`registerItemId`: pending-open resolution, `value`/`defaultValue` adoption), IDX-003 (the
  pending-open layout effect) and IDX-008 (mid-open adoption inside `syncTrigger`) run when items/triggers
  register. Through `registry_mut().set_items(..)` the Root never sees them. The wrappers also snapshot
  `activeIndexRef`/`activeItemIdRef` as of the render that mounted the items, which ramka's
  `registerItemId` compares against (e.g. the first open of a fresh gallery fires
  `onValueChange(itemId, {source: 'trigger'})` *after* `onOpenChange(true)`, because the items mount with the
  open — ported as-is).
- Proposed signature (implemented):
  ```rust
  pub fn set_items(&mut self, items: &[ItemSpec], f: &RootFacts);     // after every build pass (mounted items only)
  pub fn set_triggers(&mut self, t: &[TriggerSpec], f: &RootFacts);  // attachment from f.m.triggers
  ```
- Workaround in place: as above; `registry_mut()` stays for other edits. I-CORE must register Items only while
  the overlay is mounted (they live inside Portal/Content) and pass an empty list after unmount.
- Affected packages: I-CORE, I-BIND.

# ICR C-ROOT-3: clock, timers and microtasks

- Package: C-ROOT
- File/symbol: `Root::{set_clock, on_timers, flush_microtasks}`
- Kind: add
- Why: (a) `set_active_index` / `go_to` take no `FrameClock`, but the STI-003 120 ms timer starts at the
  index change; (b) PLAN §3.2 step 1 fires timers with `due ≤ t` before input at `t` (decode cap
  `setTimeout(settle, maxWait)`, STI-003 debounce, guard wheel quiet); (c) ramka's settled-now
  `runAfterAnimations` (`Promise.allSettled([]).then`) runs after the current task — e.g.
  `handle.close(); handle.open()` in one task never completes the close (lightbox.test.tsx:1958-1983).
- Proposed signature (implemented):
  ```rust
  pub fn set_clock(&mut self, fc: FrameClock);           // before any entry point without a FrameClock
  pub fn on_timers(&mut self, now: Ms, f: &RootFacts);   // before dispatching input at `now`; on_frame calls it
  pub fn flush_microtasks(&mut self, f: &RootFacts);     // after each input/action dispatch (task)
  ```
  Alternative: add `fc: FrameClock` to `set_active_index` / `go_to`.
- Workaround in place: frozen entry points use the last clock seen; `on_frame`/`on_timers` flush their own
  microtasks.
- Affected packages: I-CORE.

# ICR C-ROOT-4: RootConfig has no `onBeforeOpen`, payload or close destination

- Package: C-ROOT
- File/symbol: `RootConfig`, `LightboxEvent::BeforeClose`, `Root::perform_open`
- Kind: add
- Why: OPN-022 (`onBeforeOpen` with the sync-result API: resolve / throw / abort), LIF-023.4 (`options.payload`
  and `payloadChanged`), LIF-030.5 / CLS-012 (`onBeforeClose({destination})`).
- Proposed signature (implemented):
  ```rust
  pub struct RootConfig { …, pub before_open: bool }             // Root then waits on:
  pub fn resolve_before_open(&mut self, result: BeforeOpenResult, f: &RootFacts);
  pub enum BeforeOpenResult { Resolved, Threw }                    // abort = Resolved after a newer gen
  ```
  `RootView`/`ViewState::before_open_pending` names the wait; `LightboxState::resolve_before_open` is the
  binding entry point. `Threw` unmounts the prepared tree (no callbacks) and releases the morph guard.
- Still open: `payload`/`payloadChanged` are always false; `BeforeClose` carries no destination.
  `reveal` callbacks (C-STI: unsupported in v1) behave as a callback returning `undefined`: `setOpen(false)`
  with an `onClose` `reveal` and a detached close target still runs the CLS-021 stable-trigger wait
  (tests `cls_021_*`).
- Affected packages: I-CORE, I-BIND.

# ICR C-ROOT-5: the prepared overlay is read at the next frame boundary (timing contract)

- Package: C-ROOT
- File/symbol: `Root::on_frame` (morph open)
- Kind: change (contract)
- Why: ramka lays the prepared overlay out synchronously (`flushSync(commitPrepare)`) and decides decode wait /
  `canMorph` / `toRadius` / `applyMorphState` inside the click (VM:793-952). Core cannot lay out. The port runs
  the decode check and the decide step in the first `on_frame` after the open, reading `f.m` — so the binding
  MUST build, register (`Root::set_items`) and measure the prepared tree (ItemMeasure of the active index:
  `morph_target`, `media`, `image`, `morph_radii`) before that frame. The morph then starts in that same frame
  (p = 0 on the frame after the activation frame, OPN-026). The decode cap still runs from the activation time.
- Deviations (≤ 1 frame): `MorphView.phase` (STY-040) is published at the reveal frame instead of in the click;
  an open superseded before its decide frame bails (releasing its guard hold) instead of starting a View
  Transition that the next one skips — ramka would then still run the skipped open's update callback
  (`onOpenChange(true)`) before the newer transition.
- Also: `ItemMeasure` has no "no image" state — the decode wait treats `ImageState::Pending` as a pending image,
  so non-image items should report `Decoded`; the endpoint layout size is `media` when measured (else the morph
  rect); a Stage `morphRef` destination is not represented (the item target is always used).
- Affected packages: I-CORE, I-BIND, B-SLIDES.

# ICR C-ROOT-6: `RootFacts.content_animating` semantics

- Package: C-ROOT
- File/symbol: `RootFacts::content_animating`
- Kind: change (contract)
- Why: `runAfterAnimations` waits for the animations *sampled* on Content (OPN-011 at the plain open's rAF,
  CLS-002/003 synchronously in the close, EXT-001 after the closed state commits). A bool cannot name a sample.
- Contract: Root settles at the first check where `!content_animating`. I-CORE must (a) start the skin
  transitions a state change triggers before the next `root.on_frame` reads the facts, and (b) report a
  transition that was *replaced or cancelled* by a later style change as settled (its `finished` rejects —
  CLS-003: a close during the open fade unmounts on the next frame, not after the reverse fade). EXT-001 close is
  first checked on the next frame (the exit transition starts at the commit); with no exit transition the
  unmount is therefore one frame later than ramka's microtask.
- Affected packages: I-CORE.

# ICR C-ROOT-7: additive views and the close-morph frozen layer

- Package: C-ROOT
- File/symbol: `Root::{trigger_views, skip_fade, resolving_open, opening_trigger_index, close_target}`,
  `MorphView.layer_opacity`
- Kind: add
- Why: `TriggerView` (TRG-002 + TRG-020…022 opacity), `ItemView.skip_fade` (STY-014), ITM-001/002's
  `resolvingOpen`, PLH-002's `openingTriggerIndex` and CLS-020's close target are Root state with no frozen read.
- Workaround in place: implemented as above. During a close morph `mounted` is false (commitClose unmounts inside
  the update, R:1091-1111) while `MorphView.layer_opacity = 1 − r`: I-BIND / I-FLIGHT must keep drawing a frozen
  copy of the layer as captured (MOR-051); during an open morph `layer_opacity = r` on the live layer.
- Affected packages: I-CORE, I-BIND, I-FLIGHT.

# ICR C-ROOT-8: selection guard needs a touch-capability fact

- Package: C-ROOT
- File/symbol: `RootFacts`
- Kind: add (optional)
- Why: LCK-003 arms only when `navigator.maxTouchPoints > 0`. No fact carries it; the port's pages have no
  selectable text (SKP-015), so the guard never arms (`CAN_TOUCH = false`). Add `can_touch: bool` if a consumer
  page needs it.
- Affected packages: I-CORE.

# Note: gate failure outside C-ROOT

`cargo test -p ramka-core` fails on `root::registry::tests::cls_020_origin_and_active_ignore_trigger_availability`
(C-REGISTRY's test expects `close_target_index(Origin, …, opening = None, …) == 0`; C-STI returns
`NO_TRIGGER_INDEX` per ICR C-STI-1). It fails identically without any C-ROOT change. Root always passes
`Some(openingTriggerIndex)` (ramka's ref is a number initialised to 0), so it is unaffected.

Verified again: with C-ROOT's two files stashed (`git stash`), the same test fails with the same values
(`left: 18446744073709551615` = `NO_TRIGGER_INDEX`, `right: 0`). In ramka `openingTriggerIndexRef` is
`useRef(0)` (R:842) and is only ever assigned a resolved index (R:1459, R:1615), so `opening = None` never
reaches `resolveTriggerIndex` from the Root. Fix belongs to C-REGISTRY/C-STI (not C-ROOT): either the
registry test's oracle/vector should expect `NO_TRIGGER_INDEX` for `opening = None` (matching C-STI-1), or
the row with `opening = None` should be dropped as unreachable.
