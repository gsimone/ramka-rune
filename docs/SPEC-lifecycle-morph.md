# SPEC — Root state machine, lifecycle, morph transitions, trigger/item/media, virtualization, RTL and styling hooks

Status: normative. Audience: implementers of the ramka → Rune port (library crate + homepage demo, native macOS + Rune web/WebGPU).
Source of truth: ramka TypeScript at `reference/ramka`. Where this document and the source disagree, the source wins and this document is a bug.

---

## 0. Conventions

### 0.1 Normative language
MUST / MUST NOT / SHOULD / MAY as in RFC 2119. Every normative statement has an id `XXX-nnn`. Ids are stable; new requirements get new ids.

Tags:
- **[BROWSER-EMULATED]** — ramka gets this from the browser; the port MUST reproduce the *observable* behaviour with the stated parameters. §17 collects validation procedures.
- **[VERIFY-LIVE]** — source analysis is confident but not certain about the runtime outcome; the implementer MUST confirm on https://ramka.dev (desktop Chrome, see GEN-002) before closing the requirement.
- **[DEMO]** — informative note on what the homepage demo configures; the demo itself is specified elsewhere.

### 0.2 Citation keys
All paths relative to `reference/ramka/packages/ramka/src/lightbox/` unless noted. `R:123` = file:line.

| key | file |
|---|---|
| R | lightbox-root.tsx |
| VM | use-view-transition-morph.ts |
| CM | vt-composited-morph.ts |
| SS | vt-structural-styles.ts |
| TM | vt-timing.ts |
| RAD | vt-morph-radius.ts |
| VC | vt-constants.ts |
| IG | vt-input-guard.ts |
| YLD | vt-capture-yield.ts |
| RW | reveal-wait.ts |
| ST | scroll-trigger.ts |
| MTH | morph-target-hide.ts |
| MT | morph-target.ts |
| TRG | lightbox-trigger.tsx |
| ITM | lightbox-item.tsx |
| MED | lightbox-media.tsx |
| PH | lightbox-placeholder.ts |
| VS | lightbox-virtual-slides.tsx |
| SL | lightbox-slides.tsx |
| SG | lightbox-slides-geometry.ts |
| SLD | lightbox-slide.tsx |
| STG | lightbox-stage.tsx |
| CNT | lightbox-content.tsx |
| BDP | lightbox-backdrop.tsx |
| PRT | lightbox-portal.tsx |
| STO | lightbox-store.ts |
| CTX | lightbox-context.tsx |
| DIR | lightbox-direction.ts |
| CSSV | lightbox-css-vars.ts |
| DA | lightbox-data-attributes.ts |
| ZM | lightbox-zoom.tsx |
| ZC | zoom-chrome.ts |
| CLS | lightbox-close.tsx |
| KBD | use-content-keyboard.ts |
| AB | is-android-blink.ts |
| SWU | schedule-warm-up.ts |
| DEMO | `reference/ramka/apps/docs/app/_components/landing-demo.tsx` |
| OCC | `reference/ramka/apps/docs/app/lightbox-demo/open-close.css` |
| SSRR | `reference/ramka/reviews/ssr-open-review.md` |

### 0.3 Terms
- **Root** — the lightbox state owner (one per gallery viewer). **Trigger** — a gallery tile that opens an item. **Item** — one slide's content in the viewer. **Media** — sized destination media host inside an Item. **Stage** — optional media interaction surface. **Portal/Backdrop/Content** — the overlay host, scrim and dialog surface. **Slides / VirtualSlides** — the horizontal snap scroller.
- **Overlay** — Backdrop + Content and all their descendants.
- **Morph** — the open/close shared-element transition (ramka: a document View Transition). **Plain path** — open/close without a morph.
- **Source / destination** — the two elements a morph interpolates between. On open: source = trigger morph element, destination = item morph element. On close: reversed.
- **Close target** — the trigger the close would land on now (§6.6).
- **Frame** — one presented display frame (the port's equivalent of one `requestAnimationFrame` tick).
- **Gen** — the Root's monotonically increasing transition generation counter (`closeGenRef`, R:653).
- **SPEC-slides / SPEC-pull / SPEC-zoom / SPEC-thumbnails / SPEC-keyboard-a11y / SPEC-chrome** — sibling specs in `docs/` that own those subsystems; this document only states their interface with the lifecycle.

---

## 1. Reference platform and global decisions

**GEN-001** The port MUST implement exactly one morph engine equivalent to ramka's *composited* morph (CM) as run by desktop Chromium. The stock UA morph (CM fallback when `__RAMKA_VT_COMPOSITED__ === false` or a precondition fails, CM:566-622) MUST NOT be implemented.

**GEN-002** The behavioural reference for all timing and visuals is ramka.dev on **desktop Chromium (macOS)**, which takes the WAAPI composited path with hold-time handover (CM:925-933). WebKit-specific behaviour (first ~100 ms of every accelerated morph swallowed on iOS, TM:44-52, CM:830-847) and Android-Blink behaviour (AB, R:1106-1110) MUST NOT be reproduced. Rationale: native macOS and the Rune web canvas have no such compositor artefacts; the presets were designed to look right on both (TM:139-150).

**GEN-003** The library MUST expose the same configuration surface as Root (R:59-275) with the same defaults: `defaultOpen=false`, `loop=false`, `viewTransition=true`, `scrollTriggerIntoView=null`, `morphTo='active'`, `awaitImageDecode=true`, `dir` unset (behaviour `ltr`) (R:343-369).

**GEN-004** [DEMO] The homepage Root uses: `morphTo="closest"`, `awaitImageDecode={false}`, `scrollTriggerIntoView=[{type:'onChange',behavior:'instant'},{type:'onOpenComplete',behavior:'instant'}]`, default `viewTransition` (= `default` preset, 360 ms), no `dir`, the last tile `crossfade="both"` with two hidden items behind it, triggers wiring `imageRef` and `scroll-margin-block: 3rem` (`scroll-my-12`) (DEMO:205-249). Slides `preload=3` (`_components/lightbox-chrome.tsx:270`).

**GEN-005** "Identical" in this spec means: same state transitions, same ordering of callbacks and observable state flips (to the frame where specified), same durations/easings/geometry to within 1 device pixel and 1 frame.

---

## 2. Root state model

### 2.1 Fields

**LIF-001** Root MUST hold: `open` (logical), `mounted` (overlay present), `preparing` (overlay present but not painted and not hit-testable), `position {index, itemId?}`, `navMeta {index, direction}`, `payload`, `resolvingOpen`, the item registry, the trigger registry, `hasTablist`, `activeZoom`, and the transition generation `gen` (R:393-460, 640-653, 876, 950).

**LIF-002** `open` = controlled prop when provided (`open !== undefined`), else internal state initialised to `defaultOpen` (R:394-396).

**LIF-003** `mounted` MUST be initialised to the resolved initial open value (`controlled ? Boolean(open) : defaultOpen`), so a Root that starts open is visible on its first frame (R:648). `preparing` initialises `false` and is never true for an initially-open Root (R:649-652).

**LIF-004** Position: `position.index` initialises to `max(0, resolveItemIndex(value ?? defaultValue))` and `position.itemId` to `value ?? defaultValue` (R:438-441). `resolveItemIndex(id)` = registry index, else `itemIds` list index, else `-1` (R:424-436).

**LIF-005** `activeIndex` = `controlledIndex` if `value` is controlled and resolves (≥0), else `position.index`. `activeItemId` = `value` when controlled (raw, even if unresolved), else `itemIdAt(position.index) ?? position.itemId` (R:442-444). An unresolvable controlled `value` therefore keeps showing the last resolved position.

**LIF-006** `direction` ∈ {`forward`,`backward`}: whenever `activeIndex` differs from `navMeta.index`, direction = `activeIndex > navMeta.index ? forward : backward`, computed in the same update that changed the index (not one frame later), including controlled `value` changes (R:448-459). Initial: `forward`. Note: this is index order, not reading direction.

**LIF-007** `dir` (behaviour) = `dir` prop ?? `ltr`; `dirAttribute` = the prop exactly as given or unset (R:365-369, 1784-1785). See §13.

**LIF-008** `decodeMaxWait` = `0` if `awaitImageDecode === false`; `200` if `true`; else `max(0, n)` (R:386-391, VC:5).

**LIF-009** `effectiveItemCount` = `itemIds.length` if any VirtualSlides is registered and `itemIds` is given; else registered item count if > 0; else `itemIds?.length ?? 0` (R:571-577). The registered item count is the size of the set of registered item *indices* (R:554-564).

**LIF-010** `hasTablist` is true iff ≥1 thumbnail group is registered (ref-counted) (R:606-615). It switches Item semantics (ITM-012).

### 2.2 Derived per-part state ("hot state")

**LIF-011** Parts (Trigger, Item, Thumbnail) MUST derive their state from the tuple `{open, activeIndex, activeItemId, resolvingOpen, itemCount, loop, hasTablist, morphTo, viewTransition≠false}` (STO:57-79). A part that is created during an update MUST read the *new* values in that same update (render-phase sync, STO:34-45; R:1697-1702); parts that already exist MUST observe changes before the next frame is presented (STO:46-51; R:1703-1713). Observable consequence: there is never a frame in which the viewer shows the new index while a Trigger/Item still shows the old one, and the active Item created by an open's prepare step is the one the morph targets.

**LIF-012** A part MUST only be re-evaluated when its own derived primitive changes (performance contract; galleries of 1000 items must not re-layout all triggers on navigation) (STO:5-27).

### 2.3 Navigation primitive

**LIF-013** `setActiveIndex(index, source)`, `source ∈ {trigger, keyboard, thumbnail, button, scroll, imperative}` (CTX:19):
1. If the navigation lock is held (a user scroll/fling is in flight, owned by Slides) **and** `source ∈ {keyboard, thumbnail, button}` → drop the call entirely (not queued). `scroll`, `trigger`, `imperative` always pass (R:469-478).
2. `itemId = itemIdAt(index)`; update `position` only if `(index,itemId)` changed (R:479-480).
3. If `itemId !== undefined && itemId !== activeItemId` (before this call) → fire `onValueChange(itemId, {index, source})` synchronously (R:481-483). No callback when `itemId` is undefined or unchanged, even if the index changed.

**LIF-014** `goTo(itemId)` = `setActiveIndex(indexOfItemId(itemId), 'imperative')` if known, else no-op (dev warning) (R:1487-1497).

---

## 3. Item registry and index resolution

**IDX-001** Items register `(itemId, index)` synchronously when they are created/updated, before any placeholder logic of the same Item (ITM:242-250). Registry lookups prefer the registry, then the `itemIds` prop (R:414-432).

**IDX-002** Registering `(itemId, index)`: if another index was registered for the same id → dev warning; set both maps; if an open is pending on this `itemId` → resolve it (IDX-004); else if `itemId === activeItemId` and `activeIndex !== index` → set `position = {index,itemId}` directly (no `onValueChange`) (R:1624-1641). Unregistering removes an entry only if it still maps to the same pair (R:1643-1647).

**IDX-003** After every Root update (post-commit), if an open is pending on `itemId` and `mounted`: clear the pending id; if the id is in the registry → resolve (IDX-004); else dev warning "no mounted Item has that itemId". Then, if `resolvingOpen` is set and nothing is pending → `resolvingOpen = false` (R:1652-1675).

**IDX-004** `resolveOpenIndex(index)`: `openingTriggerIndex = index`; if `activeIndex !== index || activeItemId !== itemIdAt(index)` → `setActiveIndex(index, pendingOpenSource)`; `resolvingOpen = false` (R:1613-1623).

**IDX-005** Trigger registry: each Trigger registers `{id, itemId, overflowItemIds?, element, image, morphElement}` under `itemId`, and additionally under every `overflowItemIds` entry as a *stand-in* (R:1499-1529, TRG:276-291). Registrations update in place when the element/image/morph node changes (TRG:262-270).

**IDX-006** `pickTriggerRegistration(list, preferred)`: scan newest→oldest, skip registrations whose element is not attached; return the one whose element is `preferred` (the opening trigger) if present, else the newest attached (R:327-340).

**IDX-007** `findTrigger(itemId)` = own registration (`standIn=false`, with its image) else stand-in registration (`standIn=true`, image = null) else none (R:859-865). `triggerAt(index)` = `findTrigger(itemIdAt(index))` (R:866-872).

**IDX-008** Mid-open adoption: while open, if a registration for `openingItemId` attaches and the current opening trigger element is detached, the new element becomes the opening trigger (and its image the opening image) (R:1503-1511).

**IDX-009** Duplicate triggers for one item stay distinct by element identity (open/opener state, morph target) (TRG:206-213, 223-234).

---

## 4. Entry points

**LIF-020** Trigger activation (pointer click or keyboard Enter/Space on the trigger, which is a button) → `openFromTrigger(reg, payload)` = `performOpen(reg.itemId, {payload}, {element: reg.element, image: reg.image})` (TRG:361-370, R:1557-1558). No modifier/double-click handling, no hover/pointerdown open (TRG:460-469).

**LIF-021** Imperative handle: `open(itemId?, {payload?})` → `performOpen(itemId, options)`; `close()` → `setOpen(false)` with no focus hint; `goTo(itemId)`; `isOpen` getter. Unbound handle calls are no-ops (dev warning) (R:1554-1572, lightbox-handle.ts:143-166).

**LIF-022** Close sources and their focus hint (used by FOC-004): Escape → `focusVisible: true` (KBD:66-70); Close button → `focusVisible: (activation was keyboard)` (`event.detail === 0`) (CLS:25-31); Backdrop click → `false` (BDP:99-104); click on Content background whose press also *started* on Content itself → `false` (CNT:305-320); pull-to-dismiss → `false` (CNT:244); `handle.close()` → unset (R:1486).

**LIF-023** `performOpen(requestedItemId?, options?, origin?)` MUST perform, in order (R:1410-1484):
1. `itemId = requestedItemId ?? activeItemId`; if `itemId` is undefined, `resolvedIndex = activeIndex`.
2. If no origin element and `itemId` defined → origin element/image = `findTrigger(itemId)` if any.
3. `openingItemId = itemId ?? null`.
4. If `options.payload !== undefined`: `payloadChanged = !Object.is(payload, currentPayload)`; set payload (always, when defined).
5. Clear pending id. If index unresolved and `itemId` defined: `known = payloadChanged ? undefined : indexOfItemId(itemId)`; if known → `resolvedIndex = known`; else pending = `itemId` and, if the registry has never seen `itemId`, `resolvingOpen = true`.
6. `source = origin ? 'trigger' : 'imperative'`; remember as pending-open source.
7. If resolved: `openingTriggerIndex = resolvedIndex`; `setActiveIndex(resolvedIndex, source)` (so `onValueChange` fires **before** `onOpenChange(true)`).
8. Opening trigger element/image = origin's, else `triggerAt(resolvedIndex)`'s, else null.
9. (prefetch — SKIP-020) 10. `setOpen(true)`.

**LIF-024** `setOpen(next, options?)` (R:1310-1344):
1. If `next === false` and a close is already waiting on `reveal` → return (the repeat close joins the pending one).
2. Abort any pending reveal wait.
3. If `next` **or** not currently open **or** the close target element exists and is attached → `setOpenNow(next, options)`; return.
4. Otherwise (closing, open, no attached close target): resolve the `onClose` scroll option's `reveal`. `request = reveal ? requestReveal(reveal,'onClose',signal) : null` where `requestReveal` returns null if the active index has no itemId or `reveal` returned `false`, else `{wait: returnedPromise | null}` (R:979-993).
5. If `request` is null **or** the morph path would not be used (OPN-001) → `setOpenNow(false, options)` immediately.
6. Else: store the abort controller as the pending reveal wait; after `request.wait` settles (either way; immediately if null) run `waitForStableTrigger` (CLS-020); on settle (unless aborted) clear the pending wait and `setOpenNow(false, options)`.

**LIF-025** Calling `setOpen(false)` while closed still runs `setOpenNow(false)` (gen bump, `onBeforeClose`, `onOpenChange(false)` on the plain path). Calling `setOpen(true)` while open runs a full new open (re-prepare + new morph) (R:1315-1316). Ported as-is.

### 4.1 `setOpenNow` prologue (every internal open and close)

**LIF-030** `setOpenNow(next, options)` MUST, synchronously and in this order (R:1177-1213):
1. `gen += 1`.
2. `closeFocusVisible = next ? undefined : options?.focusVisible`.
3. Abort the pending `onBeforeOpen` controller, if any; clear it.
4. `lastInternalOpen = next` (suppresses EXT-001 for this change).
5. If opening: `openTransitionPending = true`, `closeFocusItemId = null`.
   If closing: `settleOpenTransition()` (sets pending=false and notifies every waiting placeholder, PLH-010), then `onBeforeClose({destination})` **synchronously, before any capture**, where `destination` = Stage morph node ?? active item's morph target ?? active item element (R:833-841, MT:54-62); then `closeFocusItemId = itemIdAt(closeTargetIndex()) ?? null`.
6. Choose the path (OPN-001) and run it.

---

## 5. Open flows

**OPN-001** Path selection: the morph path is used iff `viewTransition !== false` **and** reduced motion is not requested **and** the device is not low-end (R:1172-1175, VC:10-49). [BROWSER-EMULATED] Reduced motion = OS "Reduce motion" (macOS `NSWorkspace.accessibilityDisplayShouldReduceMotion`; web target: `matchMedia('(prefers-reduced-motion: reduce)')`). Low-end = reported device memory < 4 GiB **or** logical CPU count < 4 (VC:26-48); absent signals ⇒ not low-end. The check is made at every open/close, not cached.

**OPN-002** Programmatic/controlled `open` prop flips never morph (EXT-001).

### 5.1 Plain open

**OPN-010** Plain open (R:1218-1231), synchronous part: `mounted = true`; acquire scroll lock *with* selection guard (LCK-001); if uncontrolled `open = true`; fire `onOpenChange(true)` (R:1043-1050).

**OPN-011** Then, on the next frame (gen-checked), wait until every animation currently running *on the Content element itself* has finished or been cancelled (none ⇒ immediately); if gen still current: run the `onOpenComplete` scroll moment (STI-002), `settleOpenTransition()`, fire `onOpenChangeComplete(true)` (R:1224-1231, 307-320). [BROWSER-EMULATED] In the port "animations on the Content element" = the skin's own open animation(s) attached to the Content node (e.g. the demo's 360 ms opacity fade, OCC:28-44).

**OPN-012** The library itself animates nothing on the plain path. The skin MUST be able to animate Backdrop/Content from a "starting style" on the frame they become open (`@starting-style` semantics, EMU-005) using the published tokens (STY-030).

**OPN-013** On the plain path the active trigger fades to opacity 0 over **200 ms** with `cubic-bezier(0.16,1,0.3,1)` starting the frame `open` becomes true (TRG-020, MTH:34-39, SSRR:37).

### 5.2 Morph open

**OPN-020** Morph open (VM:738-1027). Steps 1–5 run synchronously in the activation event:
1. Capture `gen`. Acquire the morph input guard (OPN-040).
2. Create an abort controller for `onBeforeOpen` and store it as the current one (VM:766-768).
3. Resolve `triggerEl` = opening trigger element ?? `triggerAt(openingTriggerIndex).element`; `triggerTarget` = its registered morph node ?? `triggerEl` (MT:39-44); `useCrossfade = shouldUseCrossfade(triggerEl.crossfade, opening)` (VM:770-775; TRG-030).
4. `fromRadius = resolveMorphBorderRadius(triggerTarget)` read **now**, before any state change (VM:777-783; MOR-040).
5. **Prepare**: `mounted = true`, `preparing = true` applied synchronously (VM:793, R:1060-1063). The overlay is laid out (slides measured and scrolled to the active index, SL:486-525), images start loading, items create their placeholders (PLH-001), but nothing of the overlay is painted or hit-testable (CNT:370-388, BDP:119-125). `open` is still false; Content carries `closed`, Backdrop `closed`.

**OPN-021** Decode wait (VM:813-837): only if `decodeMaxWait > 0` and the **item** morph target (morphRef ?? Media ?? imageRef ?? item element — *not* the Stage shared destination, VM:814-816) is, or contains, an image that is not yet decoded (`complete && naturalWidth > 0` false) (VM:172-178). Then wait until it decodes, fails, or `decodeMaxWait` ms elapse, whichever first (VM:142-160). After the wait: if `gen` changed → release the input guard, clear the abort ref if it is ours, and return **without** tearing anything down (the newer transition owns the tree) (VM:827-835). If no wait is needed the path stays synchronous (no added frame).

**OPN-022** `onBeforeOpen({destination, signal})` if provided, awaited; destination = Stage morph node ?? item morph target ?? item element (VM:842-880, MT:54-62):
- throws → if gen still current: un-prepare (`preparing=false, mounted=false`); release guard; return. No open or close callback fires.
- resolves but gen changed → release guard; return (no teardown).
- resolves, gen current, but `signal` aborted → un-prepare; release guard; return.

**OPN-023** (SKIP-003/004) Android settle and heavy-document capture yield are not ported; see SKIP list and GEN-002. Exception: EMU-019.

**OPN-024** Decide (VM:912-952): `destTarget` = Stage morph node ?? item morph target ?? item element. `canMorph = triggerTarget exists && destTarget has layout width > 0 && height > 0` (layout box as rendered, even though hidden — VM:196-204). If `canMorph`: `toRadius = resolveMorphBorderRadius(destTarget)`. Morph-state token `= applyMorphState('opening', {crossfade: canMorph ? useCrossfade : true, preset})` (MOR-060).

**OPN-025** Start the morph (VM:967-995). The port MUST, as one atomic step at the next frame boundary:
1. Capture the **old** state: frozen image of the source (`triggerTarget`) if `canMorph`, and the frozen page (EMU-002).
2. **Reveal**: `preparing = false`, `mounted = true`, acquire scroll lock *deferring* the selection guard, if uncontrolled `open = true`, fire `onOpenChange(true)` (R:1068-1082). Content/Backdrop now carry `open`; the active trigger receives `morph-target` (instantly opaque 0, TRG-021).
3. Mark the active Item element `skip-fade` (VM:992-994; never removed by the library — STY-014).
4. Capture the **new** state: live destination (`destTarget`) if `canMorph`, live root (page + overlay).
5. Begin the morph animation (§7) at progress 0.
No layout reads may happen between 2 and 4 that change geometry (VM:976-979); geometry is what was laid out at OPN-020.5/OPN-024.

**OPN-026** [BROWSER-EMULATED] Latency: Chromium presents the unchanged old state for the frame in which it captures, then the first morph frame (p=0). The port MUST present p=0 on the frame after the activation frame when no wait occurred (≤1 frame difference from Chromium). [VERIFY-LIVE] count frames between `pointerup` and first changed pixel in a Performance recording.

**OPN-027** Finish (VM:1003-1026): when the morph completes (t ≥ D), or is interrupted: release the input guard. If `gen` changed → stop (do not touch morph state or callbacks). Else: end the morph (destination rendered live in place), clear morph state if the token still owns it (MOR-061), run the `onOpenComplete` scroll moment (STI-002) **while the overlay covers the page**, then `handleOpenComplete`: apply the deferred selection guard (only if still locked), `settleOpenTransition()`, fire `onOpenChangeComplete(true)` (R:1113-1119).

**OPN-028** Callback order, morph open: `onValueChange` (if index/item changed) → [`onBeforeOpen`] → `onOpenChange(true)` (at reveal) → `onOpenChangeComplete(true)`.
Callback order, plain open: `onValueChange` → `onOpenChange(true)` (synchronous) → `onOpenChangeComplete(true)`.

### 5.3 Input during a morph

**OPN-040** [BROWSER-EMULATED] While a morph (open or close) runs — from OPN-020.1 / CLS-010.1 until the morph finishes — the port MUST:
- deliver **no** pointer/click/hover input to the page or the overlay (Chromium hit-tests everything to the root during a VT, IG:5-11); clicks are dropped;
- swallow every touch pan and wheel event (no page scroll, no slide scroll, no pull, no zoom) (IG:96-143);
- deliver keyboard events normally to the focused element (Content is focused at reveal, FOC-001, so Escape during an open morph closes; IG does not touch keys).
During the decode / `onBeforeOpen` wait (overlay hidden) pointer clicks DO reach the page (the hidden overlay is not hit-testable) but touch pans/wheel are swallowed (VM:758-764).

**OPN-041** Gesture tails (IG:17-61, 90-94, 123-143, 185-203): the guard is ref-counted across Roots. When the last hold releases:
- if a touch that began while guarded is still down → keep swallowing touch pans until all fingers lift (`touches.length === 0`);
- if a wheel stream is live (any wheel event in the last **1000 ms**, `WHEEL_QUIET_MS`) → keep the guard until 1000 ms of wheel silence;
- after the last hold released, a wheel event passes through (and the guard switches to pass-through for the rest of its life) iff it is targeted at live content (not the root) **and** (no close-tail is armed **or** the gap since the previous wheel event ≥ **50 ms**, `WHEEL_STREAM_GAP_MS`); otherwise it is swallowed and not delivered to any lightbox handler;
- close-tail: when a close hold starts, if the next wheel event arrives < 50 ms after that start, arm close-tail (the momentum of the flick that closed the viewer is swallowed until a ≥50 ms gap);
- any new hold switches pass-through off again.
In the port "targeted at the root" = the wheel stream's latched target was assigned while the morph covered the screen (i.e. the stream started during the morph).

---

## 6. Close flows

### 6.1 Plain close

**CLS-001** Plain close (R:1232-1250), synchronous: `closeTrigger = triggerAt(closeTargetIndex()).element`; if an `onClose` scroll option exists → `scrollTriggerEl(closeTrigger, option)` (STI-010; `reveal` is not used here); if uncontrolled `open = false`; fire `onOpenChange(false)`.

**CLS-002** Then wait for animations running on the Content element (sampled at that instant), gen-checked; then `mounted = false`, release scroll lock, schedule focus return for the next frame (FOC-003), fire `onOpenChangeComplete(false)` (R:1240-1249). Note the order: on the plain path `onOpenChangeComplete(false)` fires **before** focus returns.

**CLS-003** [VERIFY-LIVE] Source analysis: ramka samples `Content.getAnimations()` synchronously inside the close event, before the framework has committed the `closed` state, so the list is normally empty and the overlay unmounts before the next paint — **no exit fade** on the plain path, unless the close interrupted an animation already running on Content (e.g. during the open fade), in which case unmount waits for that animation to finish/cancel. The port MUST reproduce this (overlay disappears on the frame after the close input; active trigger snaps back to opacity 1 in the same frame, TRG-022). Validate on ramka.dev with DevTools → Rendering → "Emulate prefers-reduced-motion: reduce".

### 6.2 Morph close

**CLS-010** Morph close (VM:1029-1160):
1. Capture `gen`; acquire the input guard in *close* mode (OPN-041 close-tail), synchronously.
2. (SKIP-004: no heavy-document yield.)
3. `itemTarget` = Stage morph node ?? active item morph target ?? active item element; `trigger = triggerAt(closeTargetIndex())`; `triggerTarget` = its morph node ?? element. `canMorph = triggerTarget exists && itemTarget exists` — **no size check on close** (VM:1088). `useCrossfade = canMorph ? (trigger.standIn || shouldUseCrossfade(trigger.crossfade, closing)) : true` (VM:1089-1091).
4. Read radii before any write: `fromRadius = R(itemTarget)`, `toRadius = R(triggerTarget)` (VM:1095-1096).
5. Token = `applyMorphState('closing', {crossfade: useCrossfade, preset})` (VM:1100-1103).
6. At the next frame boundary, atomically:
   a. capture **old**: frozen `itemTarget` image (if `canMorph`) and frozen root (page + overlay **as currently painted**, including any in-flight skin animation and pull/zoom transforms);
   b. `commitClose`: if uncontrolled `open = false`; fire `onOpenChange(false)`; `mounted = false` (overlay removed from the live tree; it now exists only in the frozen old root) (R:1091-1111; Android hold SKIP);
   c. `onClose` scroll moment: `scrollTriggerEl(triggerEl, option)` if configured (VM:1133-1136) — instant or smooth per option, applied to the *live* page;
   d. capture **new**: live `triggerTarget` (if `canMorph`) and live root (page without overlay);
   e. start the morph animation at p=0.
7. Finish (VM:1148-1159): release guard; end morph; clear morph state if owned (unconditional on gen, owner-guarded); **if gen current**: `handleCloseComplete(triggerEl)` = release scroll lock (held until now), `preparing=false`, `mounted=false`, focus return (FOC-003; synchronous here), fire `onOpenChangeComplete(false)` (R:1121-1143).

**CLS-011** The page MUST stay scroll-locked for the entire close morph (R:718-723, 1123-1125).

**CLS-012** Callback order, morph close: `onBeforeClose` (synchronous at input) → `onOpenChange(false)` (at morph start) → focus return → `onOpenChangeComplete(false)`.

**CLS-013** Close while zoomed: the old image is the Media as currently displayed (zoomed and panned; the zoom transform lives on Media's parent wrapper, ZM:359-376, so it is part of the source endpoint transform, MOR-010). Chromium morphs from the zoomed on-screen rect. The Firefox instant zoom reset (VM:1105-1115) MUST NOT be ported (SKIP-006).

**CLS-014** Close during a pull: the source endpoint includes the Item's live pull transform (translate + scale ≤1) at the moment of capture (MOR-010). The overlay in the frozen old root keeps its pulled opacity values.

### 6.3 Close target and reveal

**CLS-020** `closeTargetIndex()` (R:959-969, ST:129-143), with `N = max(effectiveItemCount, number of registered index→id entries)`:
- `morphTo = origin` → `openingTriggerIndex`;
- `morphTo = active` → `activeIndex`;
- `closest` → `activeIndex` if it has an attached trigger (own or stand-in); else for `d = 1, 2, …` while `activeIndex−d ≥ 0 || activeIndex+d < N`: return `activeIndex−d` if it has a trigger, else `activeIndex+d` if it has one (lower index wins ties); fallback `activeIndex`.
`closeTargetElement()` = `triggerAt(closeTargetIndex()).element` or null (R:971-974).

**CLS-021** `waitForStableTrigger(get, signal, onSettled)` (RW:18-47): on each frame (first check on the next frame), `frames += 1`; read the close target's viewport rect; if a rect exists: `stable = (rect equals previous rect exactly in top,left,width,height) ? stable+1 : 0`, remember rect (no rect ⇒ `stable` unchanged); settle when `stable ≥ 2` or `frames ≥ 8`; aborted signal stops silently. Minimum settle = 3 frames; maximum = 8 frames (~133 ms at 60 Hz).

**CLS-022** While a reveal wait is pending, the viewer stays fully open and interactive; any new open aborts the wait (LIF-024.2) (R:1300-1309).

**CLS-023** If the close target is still absent when the morph close runs, `canMorph = false` → root fade only (MOR-070) (VM:1084-1091).

---

## 7. Interruption, generations, ownership

**INT-001** Every async continuation (decode wait, `onBeforeOpen`, plain-path settle frame and animation wait, morph finish, close reveal wait) MUST capture `gen` when scheduled and do nothing (beyond releasing its own input-guard hold) if `gen` changed (R:317-319, 1224-1225, 1274; VM:829, 868, 906, 1007, 1156; RW:27).

**INT-002** A new morph started while another morph is running MUST end the running one instantly: its animation is discarded and the screen shows the **live** state (jump to end); the new morph's old capture is that live state (EMU-001.skip). The old morph's finish handler then runs (INT-001) and MUST NOT clear the newer morph's document state (MOR-061).

**INT-003** Required outcomes (R:1177-1298, VM:738-1160):

| Event | Outcome |
|---|---|
| Close during morph open, before reveal (decode / `onBeforeOpen` wait) | Open bails at its next check without un-preparing; close proceeds (morph or plain). `onOpenChange(true)` never fires; `onOpenChange(false)` does. Prepared overlay is removed by the close. |
| Close (e.g. Escape) during morph open, after reveal | Open morph jumps to its end; close morph starts from the fully-revealed live state (skin fades mid-flight as painted). No `onOpenChangeComplete(true)`. |
| Close during plain open | No `onOpenChangeComplete(true)`; close runs normally. |
| `onBeforeOpen` throws / aborts while current | Un-prepare; no callbacks; guard released (OPN-022). |
| Open during morph close (only reachable imperatively — pointer input is blocked, OPN-040) | Close morph jumps to end; its completion is stale ⇒ **no** scroll unlock, **no** focus return, **no** `onOpenChangeComplete(false)`. New open re-prepares (re-mounts the overlay). Scroll lock remains held (lock is idempotent). |
| Open during plain close settle | Close settle stale ⇒ no unmount/unlock/focus/complete; open re-commits `mounted=true`. |
| Repeated close while a reveal wait is pending | Ignored (LIF-024.1). |
| Open while open | Full new open: prepare hides the overlay (`preparing=true`) and a new morph runs from the trigger (LIF-025). |

**INT-004** `openTransitionPending` is set at every open start and cleared (with listener notification) at open completion **and** at every close start, so placeholders gated on an interrupted open are always released (R:697-716, 1198-1209).

---

## 8. Controlled `open` and initial mount

**EXT-001** When the resolved `open` changes and differs from `lastInternalOpen` (a controlled prop flipped from outside) (R:1361-1381):
- to true: clear opening trigger element/image; `mounted = true`; acquire scroll lock (with selection guard). No morph, no `onOpenChange`, no `onOpenChangeComplete`.
- to false: `gen += 1`; `onBeforeClose`; after the Content element's animations finish (sampled **after** the closed state is committed, so a skin exit transition does play): `mounted = false`, release scroll lock. No callbacks, **no focus return**, no scroll moment.

**EXT-002** Initial open (`defaultOpen` or controlled `open=true` at creation): acquire the scroll lock once at Root creation if `mounted && !preparing`; release it when the Root is destroyed (R:1383-1391).

**EXT-003** Content focuses itself whenever `mounted && !preparing` becomes true (initial open, external open, plain open, morph reveal) (CNT:162-177).

---

## 9. Scroll lock

**LCK-001** `lockScroll({deferSelectionGuard?})` is idempotent (no-op if held) (R:767-804). While held: the page MUST NOT scroll from user input (wheel, touch, keyboard, scrollbar), MUST still be programmatically scrollable (STI moments scroll it), and its content MUST NOT shift horizontally (ramka compensates a classic scrollbar's width with `padding-inline-end` on body; overlay scrollbars need nothing, R:772-796). [BROWSER-EMULATED] on macOS overlay scrollbars the visible effect is only that the page scroll indicator disappears.

**LCK-002** Acquire points: plain open (with guard), morph reveal (guard deferred to open completion), external open, initial open. Release points: plain close settle, morph close completion, external close settle, Root destruction (R:1043-1143, 1361-1391).

**LCK-003** Selection guard (R:726-766): only while locked and only on touch-capable devices, page text selection MUST be disabled. Applied at lock (plain/external/initial) or at open completion (morph). Port: SKIP-015 if the page has no selectable text; otherwise implement "no text selection on the page while locked" on touch devices.

---

## 10. Focus

**FOC-001** When the overlay becomes painted (`mounted && !preparing`), Content takes focus without scrolling anything (CNT:173-177). During `preparing` focus does not move.

**FOC-002** While open, if focus leaves Content to nowhere (document body / root) it is pulled back to Content in the same tick; focus moving to an element outside Content that is not body/root (a portaled overlay) is allowed (CNT:209-228). Tab/Shift-Tab wrap via guards (CNT:322-339). (Keyboard details: SPEC-keyboard-a11y.)

**FOC-003** `focusReturnTarget(target)` (R:667-695), called only from close completions (plain: next frame after unmount; morph: synchronously in completion):
1. `el = target` if attached;
2. else if `closeFocusItemId` set: `pickTriggerRegistration(own[closeFocusItemId], opening) ?? pickTriggerRegistration(standIns[closeFocusItemId], opening)`;
3. else the opening trigger element if attached;
4. clear `closeFocusItemId`; if the opening trigger element is detached, forget opening element and image;
5. if none → clear the hint, stop; else focus `el` without scrolling, with `focusVisible = closeFocusVisible` when defined, then clear the hint.

**FOC-004** [BROWSER-EMULATED] `focusVisible` hint semantics: `true` → the returned trigger MUST show its keyboard focus ring; `false` → MUST NOT; unset → platform heuristic (Chromium: ring shown iff the last interaction was keyboard). The trigger's focus-ring style is consumer/skin-owned (DEMO `triggerFocusClass`).

---

## 11. Scroll trigger into view

**STI-001** Option resolution per moment `m ∈ {onChange, onOpenComplete, onClose}`: config may be one option or a list; first option with `type === m` wins; defaults `behavior='smooth'`, `block='nearest'`, `inline='nearest'` (ST:85-99). The config is read at fire time, never captured at scheduling (R:505-523).

**STI-002** `scrollTriggerForMoment(m)` for `onChange`/`onOpenComplete` (R:997-1013): if the close target element exists → `scrollTriggerEl(el, opt)`; else if `opt.reveal` → abort the previous open-time reveal, create a new controller, call `reveal({itemId, index, payload, reason:m, signal})` for the active index (if it has an itemId). Open-time reveal controllers are aborted on any change of `open` or `activeIndex` and on Root destruction (R:526-533).

**STI-003** `onChange` scheduling (R:534-551): when (`open` is true) and (previous `open` was true) and (`activeIndex` changed) and an `onChange` option exists → cancel any pending timer and start a **120 ms** timer; at fire time, if still open and `activeIndex` unchanged → `scrollTriggerForMoment('onChange')`. The timer is cancelled when `open`, `activeIndex` or `morphTo` change. Never fires on the open edge itself.

**STI-004** `onOpenComplete` runs at open completion before `onOpenChangeComplete(true)` (both paths). `onClose` runs: plain path — before `open` flips; morph path — after the overlay is removed and before the new capture (CLS-010.6c).

**STI-010** [BROWSER-EMULATED] `scrollTriggerEl(el, {behavior, block, inline})` = CSSOM `scrollIntoView` on every scroll container ancestor of `el` (normally just the page), honouring the element's `scroll-margin` and the scroller's `scroll-padding` (ST:101-122). For each axis (block = vertical, inline = horizontal, logical — mirrored under RTL) with alignment `nearest`, using the margin-inflated element box E=[a,b] and padding-deflated scrollport P=[A,B]:
- if `a < A` and `b > B` → no scroll on this axis;
- if (`a < A` and `|E| < |P|`) or (`b > B` and `|E| > |P|`) → align `a` with `A`;
- if (`a < A` and `|E| > |P|`) or (`b > B` and `|E| < |P|`) → align `b` with `B`;
- else no scroll.
`start`/`center`/`end` align that edge/center. The target offset is clamped to the scroll range. MUST NOT be replaced by a viewport visibility test (ST:106-116).

**STI-011** [BROWSER-EMULATED] `behavior: 'instant'` → jump in the same frame. `'smooth'` → Chromium programmatic smooth scroll: duration (s) = `min(sqrt(|Δ|), 42) / 60` where `|Δ|` = largest axis distance in px, easing cubic-bezier(0.42, 0, 0.58, 1) (Chromium `cc/animation/scroll_offset_animation_curve.cc`, DELTA_BASED, `kDeltaBasedMaxDuration = 0.7·60`). [VERIFY-LIVE] (feature-param dependent; the homepage only uses `instant`, GEN-004).

**STI-012** [DEMO] With `onChange`+`onOpenComplete` instant and `scroll-margin-block: 48px` on tiles, the page is repositioned invisibly behind the overlay so the close morph lands on an on-screen tile with ≥48 px clearance.

---

## 12. Morph rendering model

The port renders the morph itself. This section defines the exact visuals of ramka's composited morph under Chromium.

### 12.1 Timing presets

**MOR-001** Presets (TM:151-167):

| preset | D (ms) | numeric ease q(p) | css easing (dissolve/open) |
|---|---|---|---|
| default | 360 | cubic-bezier(0.44, 0.58, 0, 1) | same bezier |
| snappy | 340 | cubic-bezier(0.38, 0.66, 0, 1) | same bezier |
| relaxed | 400 | cubic-bezier(0.48, 0.5, 0, 1) | same bezier |
| spring | 450 | protectedSpring(ζ=1, a=0.22, q=0.08) | cubic-bezier(0.22, 1, 0.36, 1) |

All presets: root fade easing `cubic-bezier(0.16, 1, 0.3, 1)` (TM:113-114); close dissolve easing `cubic-bezier(0.22, 0, 0.35, 1)` (TM:116-120). `viewTransition` = `true`, `undefined` or unknown string → `default` (TM:169-183).

**MOR-002** Numeric cubic-bezier (TM:18-36), MUST be ported verbatim: `B(t; p1, p2) = (1−3p2+3p1)t³ + (3p2−6p1)t² + 3p1·t`. For x ≤ 0 return 0; x ≥ 1 return 1. Else `lo=0, hi=1, t=x`; repeat up to 32 times: `cx = B(t; x1, x2)`; if `|cx−x| < 1e-6` break; if `cx < x` lo=t else hi=t; `t=(lo+hi)/2`. Return `B(t; y1, y2)`.

**MOR-003** protectedSpring (TM:58-85), verbatim: `z = clamp(ζ, 0.2, 1)`; `vSeg = (2q/a)(1−a)`; `v = vSeg/(1−q)`.
If `z ≥ 1`: `A = 9.2`, `C = A − v`, `f(u) = e^(−A·u)(1 + C·u)`.
Else: `α=6.9, ω=α/z, ωd=ω√(1−z²), B=(α−v)/ωd, f(u)=e^(−αu)(cos ωd·u + B·sin ωd·u)`.
`end = 1 − f(1)`, `seg(u) = (1 − f(u))/end`. `ease(p)`: p ≤ 0 → 0; p ≥ 1 → 1; p < a → `q·(p/a)²` (quadratic wind-up); else `q + (1−q)·seg((p−a)/(1−a))`. For the shipped preset: v ≈ 0.616601, C ≈ 8.583399.

**MOR-004** CSS easings (dissolves, root fade) MAY be evaluated with MOR-002 (difference to Chromium's solver < 1e-5).

### 12.2 Sampling

**MOR-005** The geometry/radius/counter tracks are sampled at `N = clamp(round(D/8), 24, 120)` steps (N+1 keyframes at offsets `i/N`), each sampled at `q = ease(i/N)` with the preset's numeric ease (CM:745, 802-813). Default N=45 (46 keyframes), snappy 43 (`round(42.5)=43`), relaxed 50, spring 56. Values are rounded to 4 decimals (CM:538, RAD:20).

**MOR-006** At time t since the morph's first frame, `p = clamp(t/D, 0, 1)`; each numeric component of each track is **linearly interpolated** between keyframes `j = floor(p·N)` and `j+1` with fraction `p·N − j` (the WAAPI animations use `easing: linear`, CM:815-820; transform lists of identical shape interpolate component-wise). The port MUST interpolate the sampled tracks this way rather than evaluating the closed form at p (difference is sub-pixel but this is the reference).

**MOR-007** The morph ends at the first frame with `t ≥ D`; that frame shows the live state (no morph layer) (EMU-001).

### 12.3 Endpoints

**MOR-010** [BROWSER-EMULATED] For each endpoint element E (old: source at old capture; new: destination at new capture) the port MUST obtain:
- `(w, h)` = E's untransformed border-box size (layout size);
- the accumulated 2D transform from E's box to the viewport, decomposed as axis-aligned `(sx, sy, tx, ty)` interpreted about origin `(fx·w, fy·h)` with `fx = fy = 0.5` (UA default transform-origin of the group), so that the rendered rect is `left = tx + 0.5·w·(1−sx)`, `top = ty + 0.5·h·(1−sy)`, `width = w·sx`, `height = h·sy` (CM:700-720, 763-776). Equivalently, from E's rendered viewport rect `(L,T,W,H)`: `sx=W/w, sy=H/h, tx = L − 0.5·w·(1−sx), ty = T − 0.5·h·(1−sy)`.
For untransformed elements (all homepage cases except close-while-pulled/zoomed) `sx=sy=1`, `tx=L, ty=T`. Rotation/skew is not supported (ramka bails to the stock morph, CM:428-454; the port MAY treat such endpoints as their axis-aligned bounding box). [VERIFY-LIVE] `fx=fy=0.5`: read `getComputedStyle(document.documentElement,'::view-transition-group(lightbox-morph)').transformOrigin` during a morph.

**MOR-011** Notation: old endpoint `(w0,h0,from)`, new endpoint `(w1,h1,to)`.

### 12.4 Per-keyframe sample (exact, CM:763-800)

**MOR-020** For eased progress q:
```
w   = lerp(w0, w1, q);           h   = lerp(h0, h1, q)
sxm = lerp(from.sx, to.sx, q);   sym = lerp(from.sy, to.sy, q)
tx  = lerp(from.tx, to.tx, q);   ty  = lerp(from.ty, to.ty, q)
renderedW = w·sxm;               renderedH = h·sym
left = tx + 0.5·w·(1 − sxm);     top = ty + 0.5·h·(1 − sym)
group  = { tx: left, ty: top, sx: renderedW / w1, sy: renderedH / h1 }      // applied to a w1×h1 box, origin 0 0
counter(wi, hi):
   k  = max(w/wi, h/hi)
   dx = ((w − k·wi)/2) · w1/w ;   dy = ((h − k·hi)/2) · h1/h
   → { tx: dx, ty: dy, sx: k·w1/w, sy: k·h1/h }                              // applied to a wi×hi image at local 0,0
old = counter(w0, h0);  new = counter(w1, h1)
```
**MOR-021** Rendering a frame (after MOR-006 interpolation), in viewport coordinates:
- **clip rect** `Rc = (group.tx, group.ty, w1·group.sx, h1·group.sy)`; corner radii MOR-041 scaled by `(group.sx, group.sy)` per axis; everything of the morph layer outside Rc (rounded) is clipped (SS:127-133 `overflow:hidden`).
- an image with natural size `(wi,hi)` and counter `c` is drawn at `x = group.tx + group.sx·c.tx`, `y = group.ty + group.sy·c.ty`, size `(group.sx·c.sx·wi, group.sy·c.sy·hi)`.
Net effect: each image is `object-fit: cover` into the animated box, centred, without distortion (CM:28-48).

**MOR-022** Test anchor (vt-composited-morph.test.ts:27-28, 834-841): FROM 200×150 at (100,200), TO 800×600 at (0,0), identity scales ⇒ group at offset 0 = `translate(100px,200px) scale(0.25,0.25)`, at offset 1 = `translate(0,0) scale(1,1)`. The port's unit tests MUST include this case.

### 12.5 Images (snapshots)

**MOR-030** [BROWSER-EMULATED] The **old** image is a frozen raster of the source element and its descendants taken at capture, at size `(w0,h0)` (device-pixel resolution), *excluding* ancestor effects (ancestor opacity, clip, transform) but including the element's own painting, clipping and radius. The **new** image is a **live** raster of the destination element and descendants at `(w1,h1)`, re-rendered every frame (so a destination image that finishes loading mid-morph appears mid-morph; the placeholder, PLH, shows until then), also excluding ancestor effects (so Content's skin opacity fade does not dim the morph image).

**MOR-031** During the morph the source and destination elements MUST NOT also be painted in their normal place (they are lifted out of the root images; EMU-002).

**MOR-032** Z-order: page/root layer(s) below; morph layer above them (z-index 2, SS:132); within the morph layer **new above old** (UA order).

**MOR-033** Hard-cut (no crossfade) (SS:95-105, 137-152): both images `object-fit: cover` via MOR-021, normal blending, no opacity animation. Old opacity **1**. New opacity **1** when opening, **0** when closing. Observable: on open the destination (or its placeholder) grows out of the tile and fully hides the old tile image; on close only the item image is visible, shrinking and cropping into the tile box, and the live tile appears in the frame the morph ends.

**MOR-034** Crossfade (`data-ramka-crossfade` set for this phase) (SS:154-186, CM:50-57, 807-812, 857-874): only the group and radius tracks animate (no counter transforms). Both images are stretched to fill the clip rect (`object-fit: fill`, i.e. drawn at Rc ignoring aspect). Opacities: `e = easing(min(1, t / (0.48·D)))`; old = `1 − e`, new = `e`; held after `0.48·D` (fill both). `easing` = preset css easing when opening (MOR-001 last column), `cubic-bezier(0.22,0,0.35,1)` when closing. Blend: the two images are combined **additively** (`plus-lighter`: premultiplied colour sum, alpha = min(1, αo·ao + αn·an)) in isolation, and the result composited normally over the page. Do not delay one image relative to the other (SS:161-164).

### 12.6 Radius

**MOR-040** `resolveMorphBorderRadius(el)` (VM:298-412), evaluated at the moments given in OPN-020.4/OPN-024/CLS-010.4:
- computed border-radius; empty → `0`; el layout box w×h not positive → `0`;
- drop the vertical (`/`) half; split tokens at top level; expand 1–4 tokens to `[tl,tr,br,bl]` (`[a, b=a, c=a, d=b]`);
- token → px: contains `infinity` → 1e9; `%` → `w·pct/100` (non-finite → 1e9); unparsable → 1e9; `rem` → ×root font size (default 16); `em` → ×element font size (default 16); else px; clamp ≥ 0;
- overlap factor `f = min(1, w/(tl+tr), w/(bl+br), h/(tr+br), h/(tl+bl))` (division by 0 ⇒ ∞, ignored); each corner `round(r·f, 0.01)`.
In the port "computed border-radius" is the element's resolved corner radii in px; apply the same overlap rule.

**MOR-041** Radius track (RAD:35-64, CM:741-743, 777-782): only if any endpoint corner > 0. For each corner c, at sample q with `min0=min(w0,h0)`, `min1=min(w1,h1)`, `minQ=min(w,h)`, `rn(r,m) = m>0 ? r/m : 0`:
`rUa = lerp(rn(rFrom[c],min0), rn(rTo[c],min1), q) · minQ`; local radii `rH = rUa·w1/w`, `rV = rUa·h1/h` (w,h ≤ 0 ⇒ divide by 1). Screen radii = `(rH·group.sx, rV·group.sy)` = `(rUa·sxm, rUa·sym)`. Interpretation: *roundness* (r / short side) interpolates, so a circle stays a circle and a rounded rect morphs proportionally. Radius keyframes interpolate linearly per component like MOR-006. `rFrom` = source radii, `rTo` = destination radii (open: trigger→media; close: media→trigger).

### 12.7 Root layer, backdrop and chrome

**MOR-050** [BROWSER-EMULATED] Root crossfade (SS:112-121): everything that is not the morph element is part of the root images. Old root = frozen raster of the whole screen at old capture (minus the morph source). New root = live raster of the screen (minus the morph destination). Combined additively: `out = oldRoot·(1−r) + newRoot·r`, `r = cubic-bezier(0.16,1,0.3,1)(t/D)`, duration D.

**MOR-051** Consequences that MUST hold:
- Open: page pixels are unchanged (identical in both); the overlay appears with effective opacity `r(t) × (its own live skin opacity)`. [DEMO] the demo skin fades Content and Backdrop 0→1 over `--lightbox-vt-duration` with `cubic-bezier(0.16,1,0.3,1)` (OCC:10-44), so the visible overlay alpha on open is ≈ `r(t)²`.
- Close: the overlay is frozen as it was at the close input (no skin exit animation plays — Content is already removed) and fades out as `1−r(t)`; if `onClose` scrolled the page, the old and new page positions cross-dissolve.
- Chrome (close button, counter, thumbnails, captions) is part of the overlay and fades with it; it MUST NOT get its own morph layer (SS:113-116).
- The trigger slot is empty (page background visible beneath the fading overlay) from the first morph frame on both open and close, because the trigger is either lifted out (named) or at opacity 0 (TRG-021).
The port MAY implement the open case as "draw the live overlay with alpha r over the live page" and the close case as "draw the frozen overlay texture with alpha 1−r over the live page" when the page did not change between captures; otherwise it MUST dissolve two page renders.

**MOR-052** Backdrop and Content are never morph elements (R:1096-1105).

### 12.8 Document-level morph state

**MOR-060** `applyMorphState(phase, {crossfade, preset})` (VM:547-592) MUST set, and expose as readable global state (STY-040): `viewTransition = phase` (`opening`/`closing`), `vtPreset` = preset name if known else `default`, `crossfade` flag iff crossfade; and return a new global token `++owner` (global across all Roots, VM:526-545).

**MOR-061** `clearMorphState(token)` (VM:617-631) clears all of the above iff `token === owner` (newest wins). Open finish clears only if gen is current (VM:1007, 1018); close finish clears regardless of gen (owner-guarded) (VM:1155).

**MOR-062** While `viewTransition` is set, the trigger hide transition is disabled (TRG-021).

### 12.9 Fallbacks within the morph path

**MOR-070** Open with `canMorph = false` (no trigger, or destination box 0×0): no morph layer; crossfade flag forced on (inert); only the root crossfade runs (MOR-050) for D ms (VM:925-952). The trigger (if any) is not lifted, so it fades out with the old page under the overlay while being opacity 0 in the new root.

**MOR-071** Close with `canMorph = false` (no close target): root crossfade only (VM:1084-1091). The overlay fades out over D.

**MOR-072** Destination box resolvable but image not yet decoded (e.g. homepage, `awaitImageDecode=false`): morph runs; the live new image shows the placeholder (PLH) then the real image as it decodes (MOR-030).

---

## 13. Trigger

**TRG-001** Trigger is a button (focusable, Enter/Space activation) with `aria-haspopup="dialog"`; `aria-expanded` = this trigger is the opener and open; `aria-controls` = the dialog id only while that holds (TRG:395-408, 460-466).

**TRG-002** Trigger state (TRG:223-234), all false while closed:
- `popupOpen` = open && this element is the opening trigger element;
- `active` = open && `itemIndex(itemId) === activeIndex` (index must resolve, else all false);
- `morphTarget` = open && this element === `closeTargetElement()` (CLS-020) — for every `morphTo` including `origin` (R:1566).

**TRG-003** Warm-up on pointer-enter/focus/pointer-down has no observable effect (SKIP-020) (TRG:372-391).

**TRG-010** Morph element of a trigger = its registered morph node if attached, else the trigger root (TRG:320-347, MT:39-44). `imageRef` designates the thumbnail image used for placeholders (PLH-002).

**TRG-020** Hide rule (MTH:34-39): while `morphTarget` is true, the trigger's morph element MUST render at opacity 0. When the flag turns on while no morph is running (`viewTransition` unset), opacity animates 1→0 over **200 ms** with `cubic-bezier(0.16,1,0.3,1)`.

**TRG-021** When the flag turns on while a morph is running (the morph-open reveal), opacity becomes 0 instantly (MTH:38-39).

**TRG-022** When the flag turns off (navigation moved the close target elsewhere, or close committed), opacity returns to the element's normal value **instantly** (CSS transitions use the after-change style, in which the hide rule no longer applies) (SSRR:37). [BROWSER-EMULATED] If the consumer gave the trigger its own opacity transition, that transition applies instead.

**TRG-023** Consequences while open: navigating changes which tile is hidden (`closest`: the nearest tile); the previously hidden tile pops back instantly, the new one fades out over 200 ms (both under the overlay).

**TRG-030** `crossfade` ∈ {unset, `open`, `close`, `both`}: `shouldUseCrossfade(mode, phase)` = both → true; opening → mode=open; closing → mode=close (VM:265-273). Read from the trigger at morph time (opening trigger on open, close target on close). A stand-in trigger always crossfades on close (VM:1089-1091). [DEMO] the "+2" tile uses `both`.

---

## 14. Item, Media, placeholder

### 14.1 Item

**ITM-001** `isActive = !resolvingOpen && index === activeIndex` (ITM:154).

**ITM-002** `isVisible = !resolvingOpen && distance ≤ preload`, `d = |index − activeIndex|`, `distance = (loop && itemCount>0) ? min(d, itemCount − d) : d` (ITM:156-162). `preload` = enclosing Slides' `preload` (default **1**, SL:185) or ∞ outside any Slides (SL:89-93). VirtualSlides passes its own `preload` (VS:136).

**ITM-003** A non-visible Item renders nothing (no element, no media), but stays registered (index, itemId, caption) (ITM:463-478, 561). The Slide box around it still exists (layout/snap unaffected).

**ITM-004** The Item fills its Slide: width 100%, height 100% (ITM:542-545). Inactive items are excluded from hit-testing, focus and accessibility (`inert` + `aria-hidden`) (ITM:537-541).

**ITM-005** When an Item becomes active its element becomes the Root's "active item element" (retained after it becomes inactive until another item becomes active) (ITM:454-461).

**ITM-006** Item morph target = morph node ?? Media node ?? imageRef node, else the Item element itself (dev warning when the bare item is morphed, VM:214-236) (ITM:174-187, MT:18-23). Stage morph node, when attached, overrides it as the capture destination for every item (STG:91-111, MT:54-62) but decode/placeholder still use the item target.

**ITM-010** Item render input: `{active, visible, index, imageRef, morphRef}` (ITM:473-478).

**ITM-012** Item role: `tabpanel` labelled by its tab when `hasTablist`, else `group` (ITM:497-501). (a11y details: keyboard/a11y spec.)

### 14.2 Media sizing

**MED-001** Intrinsic dims: `width = prop ?? autoDims.width`, `height = prop ?? autoDims.height`; autoDims from the discovered image: HTML width attr (numeric, non-zero) else natural width, same for height; both must be > 0 (MED:52-57, 140-142).

**MED-002** Fit box when dims known (MED:59-68, 273-276; ZM:389-398, 359-376) [BROWSER-EMULATED container units]: let `(W,H)` = the enclosing Zoom host's content box (Zoom fills its Item 100%×100%), `ratio = width/height`: `mediaW = min(W, H·ratio)`, `mediaH = mediaW / ratio`; Media is centred in `(W,H)` (Zoom's inner wrapper is a 100%×100% flex box with centre alignment) and never shrinks. Zoom/pan transforms apply to the inner wrapper (parent of Media), with transform-origin centre.

**MED-003** Without dims Media has no fit box and takes its child's intrinsic size (dev warning on a collapsed morph, VM:238-259); its morph box may be 0×0 ⇒ MOR-070.

**MED-004** Direct `img` (not the managed poster), `video`, `canvas` children fill the Media box exactly (100%×100%, min size 0) (MED:86-91). Object-fit of the child is consumer-owned.

**MED-005** Image discovery (MED:172-254): first direct-child image else first descendant image (excluding the managed poster). Found ⇒ remove managed poster, update autoDims (only if changed), wire as the Item's `imageRef`. Else a `video` with a non-empty poster ⇒ create (once) a managed hidden poster image (absolutely filling Media, opacity 0, not hit-testable, inserted first), mirror the video's object-fit (`contain` iff contain else cover) and object-position (default centre), set its source to the poster, autoDims = none, wire it as `imageRef`. Else clear everything. Re-run on any child insertion/removal in Media's subtree; **not** on attribute changes.

**MED-006** Media carries `placeholder` state while the canvas placeholder bridges (MED:30-50, ITM:343-349) and `width`/`height` state when the fit box resolved (MED:306-311).

### 14.3 Image readiness

**MED-010** [BROWSER-EMULATED] "Decoded" = the image's pixels are ready to display (`complete && naturalWidth > 0` after `decode()`); a failed image counts as "complete" with zero natural size (never decoded). `currentSrc` = the resource actually selected/fetched (srcset). The port's image loader MUST expose: loading, decoded(natural size), failed.

### 14.4 Placeholder bridge

**PLH-001** Runs each time an Item becomes visible (ITM:257-452): if no `imageRef` node → nothing; if the destination image is already decoded → nothing.

**PLH-002** Source = (`openingTriggerIndex === index` ? opening trigger image : null) ?? `triggerAt(index).image` ?? none (stand-ins have no image). No source or source has empty `currentSrc` → nothing (dev warning only if the trigger visibly contains an image that wasn't wired and isn't a stand-in) (ITM:276-308).

**PLH-003** `fit` = `contain` iff the destination image's object-fit is `contain`, else `cover` (ITM:310-311). `objectPosition` = destination image's object-position.

**PLH-004** Canvas path (PH:64-135), used when host = item morph node ?? Media node exists and is not the image itself: requires a decoded source (`complete`, natural w,h > 0) and a box `boxW = img.width || host.width`, `boxH` likewise > 0. Draw the source into a layer the size of the box, placed at the host's top/inline-start, filling it, **beneath** the destination image and above everything behind the host, not hit-testable: `scale = cover ? max(boxW/natW, boxH/natH) : min(…)`, `drawW=natW·scale`, `drawH=natH·scale`, offset `resolveObjectPosition(objectPosition, boxW−drawW, boxH−drawH)`. Raster resolution `max(1, round(box·min(DPR,3)))` per axis. Media's `placeholder` state turns on (if the host is Media).

**PLH-005** `resolveObjectPosition(s, freeX, freeY)` (PH:28-49): tokens split on whitespace; x token = first, y token = second or `center`; token → fraction: missing/`center` → 0.5; `left`(x)/`top`(y) → 0; `right`(x)/`bottom`(y) → 1; `N%` → N/100 (NaN → 0.5); anything else (lengths, swapped keywords) → 0.5. Result `(freeX·fx, freeY·fy)`.

**PLH-006** Fallback when the canvas path is unavailable (no host, or canvas fails): paint the source as the destination image's own background: size `natW·scale × natH·scale` (same scale rule, using the image's own box only) or the fit keyword if any dimension is 0; position = object-position or centre; no repeat (ITM:350-380). Restore the previous values on removal.

**PLH-010** Removal (ITM:382-448): both (a) **painted** = the destination image fired `load`, then `decode()` settled (either way), then **2 frames** elapsed; and (b) **open settled** = no open transition was pending when the placeholder was created, or the Root later signalled settle (open complete or close start, INT-004). Whichever completes last removes the placeholder once. Becoming non-visible or destroyed removes it immediately (cancelling pending frames).

**PLH-011** Edge cases MUST match: image decoded before the check ⇒ no placeholder; broken destination image ⇒ placeholder persists until the item leaves visibility; `decode()` rejection still schedules removal; items becoming visible after the open (neighbours) wait only on (a).

---

## 15. Virtualized slides

**VIR-001** VirtualSlides = the Slides scroll engine (SPEC-slides) with whole-collection geometry and a mounted window; it requires Root `itemIds` (else dev warning, no slides, no spacers) (VS:15-34, 73-79, 124-130). Props: `preload` default 1, `overscan` default 2 (VS:36-48, 69).

**VIR-002** Window (VS:83-85): `count = itemIds.length`; `radius = max(1, preload + overscan)`; `start = max(0, min(activeIndex, count−1) − radius)`; `end = min(count, activeIndex + radius + 1)`; mounted indices `[start, end)`. Not rebalanced at the ends (4 boxes at index 0 with defaults), never wraps with `loop`.

**VIR-003** Slides are identified by `itemId`: a window shift keeps surviving slides (and their decoded images/placeholder state) alive (VS:128).

**VIR-004** Spacers (VS:140-142, 150-166): before the window, a spacer standing for `start` slides; after, one for `count − end`; omitted when ≤ 0. Width = `n·(slideWidth + gap) − gap` where slideWidth = scrollport width (100%) and gap = the track's column gap measured at the last geometry measure (`normal` → 0) (VS:57-65, 91). As flex items the spacers also take one gap each, so total extent and every snap offset equal a fully mounted track. Not hit-testable, hidden from a11y.

**VIR-005** Geometry (VS:89-116, SG:63-124): measure mounted slides as Slides does; if nothing measured or count=0 → `{offsets: [], base: 0, step: clientWidth || 1, count: 0}`; else `base = measured.offsets[0] − start·measured.step`, `step = measured.step`, `count`, `offsets = []` (uniform fast path only): `indexFromInline(x) = clamp(round((x − base)/step), 0, count−1)` (count ≤ 1 → 0), `inlineForIndex(i) = base + clamp(i, 0, count−1)·step`. Re-measured only on mount, count change, direction change, or viewport resize — not on window shift.

**VIR-006** Element-by-index lookup = mounted slide at `index − start` or none (VS:118-122).

**VIR-007** Window shifts happen in the same update as the `activeIndex` change; during a swipe that is the moment the scroll position crosses the 0.5·step midpoint (SL scroll→index); because each gesture stops at the next slide (`scroll-snap-stop: always`, SLD:52-61) the destination is always inside the window, and the shift produces no visible movement (VS:20-30).

**VIR-008** Appending ids grows `count`/`end`/trailing spacer; no scroll jump; Counter/Next see the new total (LIF-009).

**VIR-009** Dev warnings (once per instance, shared flag): non-uniform slides (`|offset_i − (base + i·step)| ≥ 1`); `count·step > 8,000,000` px (VS:59-60, 98-112). The port MUST support tracks up to at least 8e6 px using f64 offsets.

**VIR-010** Item content inside VirtualSlides follows ITM-002 with `preload` = VirtualSlides' `preload` and `itemCount = itemIds.length` ⇒ defaults: 7 slide boxes, middle 3 with content.

---

## 16. RTL

**RTL-001** Behaviour direction = Root `dir` (default `ltr`). When `dir` is given, the Portal host MUST lay out its subtree in that direction (so a single RTL lightbox works inside an LTR page); when omitted no direction is imposed and the subtree inherits the app's direction (R:365-369, PRT:121-133). An explicit direction on the Portal overrides (PRT:127-131). Dev warning when the Slides' laid-out direction ≠ behaviour `dir` (use-direction-mismatch-warning.ts:24-40).

**RTL-002** Inline space (DIR:1-38): all slide/strip math uses distance from the inline-start edge. Physical mapping: LTR `physical = inline`; RTL `physical = −inline` with the scroller's `scrollLeft` = 0 at the right (inline-start) edge and negative leftward. `-0` MUST be normalised to `0` in inline space.

**RTL-003** `toInlineOffset(left, width, ref, dir)` = RTL ? `ref − (left + width)` : `left`, where `ref` = scrollport client width (not scroll width) (DIR:54-61, SG:69-82).

**RTL-004** Arrow keys (DIR:68-81): ArrowRight → RTL −1 / LTR +1; ArrowLeft → RTL +1 / LTR −1; ArrowDown +1; ArrowUp −1. Home/End are absolute. While zoomed, arrows pan physically (no mirroring).

**RTL-005** Thumbnail strip translate = `−travel·sign`, sign = RTL ? −1 : 1 (DIR:89-99); travels measured in inline space; strip midline padding uses logical start/end (SPEC-thumbnails).

**RTL-006** Morph is direction-agnostic: all morph geometry is physical, images anchored at physical top-left (CM:236-261). The port MUST NOT mirror morph geometry.

**RTL-007** `scrollTriggerIntoView.inline` is logical (`start` = right edge in RTL) (ST:45-52).

**RTL-008** RTL changes nothing else: DOM/child order, counters, item indices, window and spacer counts are identical (VS, DIR).

---

## 17. Styling hooks (readable state)

ramka exposes state as data attributes and CSS custom properties. The port MUST expose each item below as readable, reactive state on the corresponding part (e.g. `part.state().active`), updated in the same frame as the underlying change, so skins can style from it. Names are given as ramka's for traceability; the port MAY rename consistently. The port MUST NOT expose other derived state as if it were part of this contract (lightbox-state-attributes.ts).

### 17.1 Part identity
**STY-001** Every part has a stable identity marker (DA:262-293): trigger, portal, content, backdrop, close, stage, item, slides, slide, previous, next, counter, caption, thumbnail-group, thumbnail, thumbnail-strip, thumbnail-strip-track, media, zoom, zoom-in, zoom-out.

### 17.2 Per-part state

| id | part | state | values / when | cite |
|---|---|---|---|---|
| STY-010 | Trigger | `popupOpen` | TRG-002 | TRG:148-159, 223-234 |
| STY-011 | Trigger | `active` | TRG-002 | same |
| STY-012 | Trigger morph element | `morphTarget` | TRG-002; lives on the morph node if one is attached, else the trigger | TRG:320-347, DA:31-37 |
| STY-013 | Trigger | `crossfade` | prop value | TRG:475 |
| STY-014 | Item | `active`, `index` (string), `skipFade` | `skipFade` set on the active item element at morph-open reveal, never cleared while that element lives (VM:992-994) | ITM:107-110, DA:93-114 |
| STY-015 | Content | exactly one of `open` / `closed` | `open` mirrors Root `open`; during morph prepare it is `closed` and hidden | CNT:388 |
| STY-016 | Content | `pulling`, `pullSnapping`, `pullDismissing` | SPEC-pull | DA:54-63 |
| STY-017 | Content | `zooming` (cleared 350 ms after the gesture ends), `zoomed` (zoom>1, held through zoom-out animation) | SPEC-zoom | use-zoom-gestures.ts:256-278, ZC:53-98 |
| STY-018 | Backdrop | `open`/`closed`, `pulling`, `pullSnapping` | mirrors Content | BDP:20-29, DA:70-81 |
| STY-019 | Slides | `activeIndex` (string), `direction` (`forward`/`backward`, LIF-006), `orientation=horizontal` | | SL:176-179, 799-819 |
| STY-020 | Previous/Next/ZoomIn/ZoomOut | `disabled` | SPEC-chrome | DA:142-236 |
| STY-021 | Caption | `hasCaption` | | DA:161-166 |
| STY-022 | ThumbnailGroup / Thumbnail / Strip | `focusWithin`; `active`, `index`; `scrubbing`, `positioned` | SPEC-thumbnails | DA:168-202 |
| STY-023 | Media | `placeholder`; `width`/`height` (strings) when fit box resolved | MED-006 | MED:48-50, 302-311 |
| STY-024 | Zoom | `zoom` (>1), `dragging` | SPEC-zoom | DA:215-222 |
| STY-025 | Content, Backdrop | hidden-while-preparing / parked | `visibility:hidden` and not hit-testable while `preparing` or parked | CNT:385-387, BDP:122-125 |

### 17.3 Variables
**STY-030** Portal host, always (PRT:95-107): `vtDuration = "<D>ms"`, `vtEasing` = preset css easing, `vtRootEasing = cubic-bezier(0.16,1,0.3,1)` — for the Root's preset, regardless of whether a morph runs. (Not `vtCrossfadeCloseEasing`.)

**STY-031** Content and Backdrop: `pullProgress` (0…1, `min(|dy|/100,1)`), `pullSnapDuration` (`270ms`, `0ms` under reduced motion), `pullSnapEasing` — present only during the pull/snap-back (SPEC-pull; pull-math.ts:64, use-pull-to-dismiss.ts:24-40). Content: `zoomProgress = clamp((scale − min)/max(0.01, min(max, min+1) − min), 0, 1)` from the *visual* scale (ZC:24-27). These MUST survive any re-render of Content (CNT:17-35).

**STY-032** Thumbnail strip track: `travel` (physical px, negative LTR / positive RTL) (SPEC-thumbnails).

### 17.4 Global morph state
**STY-040** Global (ramka: attributes on `<html>`) readable state, MOR-060/061: `viewTransition ∈ {none, opening, closing}`, `vtPreset`, `crossfade` flag. Skins MAY key styles on it (e.g. suppressing transitions during a morph, MTH:38-39). The per-morph opacity vars (`--lightbox-morph-old/new-opacity`) and VT pseudo vars are internal to the morph renderer (SS:57-105) and need not be exposed.

---

## 18. Browser-emulated behaviour — summary and validation

| id | behaviour | port obligation | validate on ramka.dev (desktop Chrome) |
|---|---|---|---|
| EMU-001 | View Transition pipeline: capture old → update → capture new → animate pseudo tree → teardown; starting a new VT skips the running one (instant jump to its end, its `finished` resolves) | OPN-025, CLS-010.6, INT-002, MOR-007 | DevTools Animations panel (record, slow to 10%); `document.startViewTransition` monkey-patch logging timestamps of callback, `ready`, `finished` |
| EMU-002 | Named element snapshots: old frozen, new live, ancestor effects excluded, lifted out of root | MOR-030/031 | Throttle network so the destination loads mid-morph; observe placeholder→image swap inside the morph |
| EMU-003 | Root crossfade, plus-lighter, easing `(0.16,1,0.3,1)`, D | MOR-050/051 | Screen-record at 120 fps; sample backdrop pixel luminance vs time; expect ≈ `r(t)²` on open with the demo skin |
| EMU-004 | Group interpolation of size+transform, origin 50% | MOR-010/020 | `getComputedStyle(html,'::view-transition-group(lightbox-morph)')` and `document.getAnimations()` keyframes during a morph; compare to MOR-022 |
| EMU-005 | CSS transitions & `@starting-style` in the skin; transitions use after-change style | OPN-012, TRG-020..022 | Toggle reduced motion; observe trigger fade-out (200 ms) vs snap-back |
| EMU-006 | `scrollIntoView` nearest/start/center/end with scroll-margin/padding | STI-010 | Open far tile, navigate with arrows, close; page offset must equal STI-010 result with 48 px margin |
| EMU-007 | Smooth programmatic scroll | STI-011 | Configure a smooth option on a test page; record `scrollY` per frame |
| EMU-008 | `focus({preventScroll, focusVisible})` and focus-visible heuristic | FOC-001..004 | Close with Escape vs click; check `:focus-visible` on the tile |
| EMU-009 | CSS scroll-snap (x mandatory, centre, `snap-stop: always`), native momentum, `scrollend` + 140 ms idle fallback | VIR-007 (SPEC-slides owns parameters) | see SPEC-slides |
| EMU-010 | `prefers-reduced-motion`, `deviceMemory`, `hardwareConcurrency` | OPN-001 | DevTools Rendering → reduced motion; `navigator.hardwareConcurrency` override via CDP |
| EMU-011 | Image `complete`/`naturalWidth`/`decode()`/`currentSrc` | MED-010, OPN-021, PLH | Network throttling; `img.currentSrc` in console |
| EMU-012 | Container query units + `aspect-ratio` fit box | MED-002 | Compare Media rect (`getBoundingClientRect`) to formula at several window sizes |
| EMU-013 | `requestAnimationFrame` ticks | CLS-021, PLH-010, OPN-011 | — (frames = display frames; 60 Hz and 120 Hz must both be supported; counts are frames, not ms) |
| EMU-014 | `element.getAnimations()` settle on the plain path | OPN-011, CLS-002/003, EXT-001 | Reduced-motion open/close timing of `onOpenChangeComplete` via a console-patched demo |
| EMU-015 | `overflow:hidden` scroll lock, scrollbar gutter compensation | LCK-001 | Wheel over backdrop must not move the page; no horizontal shift |
| EMU-016 | `inert` / `aria-hidden` on inactive items, `visibility:hidden` while preparing | ITM-004, STY-025 | Tab through the open viewer |
| EMU-017 | RTL scroll coordinates (`scrollLeft ≤ 0`) | RTL-002 | Docs RTL example; `slides.scrollLeft` |
| EMU-018 | Hit-testing to root during VT; touch/wheel guard | OPN-040/041 | Click another tile during a 10%-speed morph: nothing happens |
| EMU-019 | Heavy-document frame yields (≥2500 elements: +2 frames before open capture when nothing was awaited, +1 otherwise; +1 before close capture; focus return deferred 1 frame) (YLD:25-59, VM:895-910, 1040-1058, R:1128-1139) | Port MUST measure `document.getElementsByTagName('*').length` on ramka.dev once; if ≥ 2500, add the same frame delays so open/close latency matches; else omit | console on ramka.dev home |

---

## 19. SKIP list (MUST NOT be ported as behaviour)

**SKP-001** SSR/hydration: `data-ssr-active`, `ssrSlideShift`, `data-ssr-shift`, `--lightbox-ssr-*`, `scroll-initial-target`, server-paint trigger bits (`readServerBits`), `useIsServerPaint`, hoistable `<style>` delivery, hydration-clean attribute stamping (TRG:235-245, 476-495; ITM:521-534; ssr-initial-slide.ts).
**SKP-002** CSP & stylesheet plumbing: `CSPProvider`, nonces, constructed/adopted sheets, `ensureLibrarySheet`, React-18 fallbacks (lightbox-style-sheets.ts, react-style-hoisting.ts).
**SKP-003** Android Blink: snapshot-root settle wait (8 stable frames / 1000 / 1500 ms) and close-hold (`preparing=true` until finish) (VM:42-125, R:1096-1110, AB).
**SKP-004** Heavy-document capture yield — except as EMU-019 latency matching.
**SKP-005** Firefox full-bleed 1 px capture inset (VM:431-524).
**SKP-006** Firefox instant zoom reset before close capture (VM:1105-1115).
**SKP-007** Firefox `startTime` handover vs Blink hold time (CM:899-933) — the port starts at p=0 on its first morph frame.
**SKP-008** WebKit CSS-keyframe path, 16 keyframe slots, 1500 ms idle sheet cleanup, multicol endpoint correction (CM:84-234, 363-398, 463-533, 851-876).
**SKP-009** Stock UA morph fallback, `__RAMKA_VT_COMPOSITED__`, endpoint parse/rotation bails, `to`-frame fallback (CM:566-677, 889-897).
**SKP-010** View-transition-name isolation (`data-ramka-vt-isolate`, stylesheet scan) (vt-name-isolation.ts, SS:70-85).
**SKP-011** Safari half-decoded tile repaint (`REPAINT_IDLE_MS` 120) (SL:158-163).
**SKP-012** iOS `scrollbar-width` note; body `padding-inline-end` gutter math beyond LCK-001's "no shift".
**SKP-013** React plumbing: contexts, `flushSync`, hot-store implementation, `useSyncExternalStore`, render props, `mergeProps`, `ignoreStateAttribute`, ref callbacks, microtask-batched trigger notifications — keep only the observable ordering (LIF-011/012).
**SKP-014** Lazy runtime chunks, prefetch on hover/focus/pointerdown, idle warm-up (`requestIdleCallback` 1000 ms / 200 ms fallback), chunk-load-failure fallback (R:1253-1283, 1393-1408; TRG:372-391; SWU).
**SKP-015** Selection guard (`user-select` on the root) where the port's page has no selectable text (LCK-003).
**SKP-016** Input-guard mechanics (`overscroll-behavior-x`, passive/non-passive listeners) — keep the observable OPN-040/041.
**SKP-017** Dev-only warnings (MAY be logged; not behaviour).
**SKP-018** Browser engine detection (`isFirefox`, `isWebKit`, `isAndroidBlinkSnapshotRoot`).
**SKP-019** `keepMounted` parking MAY be ported (hidden, inert, not hit-testable, no modal semantics, CNT:135-137, 341-392) but is not used by the demo.
**SKP-020** Performance-only measures (`willChange`, perf comments, read/write batching) — keep only "no forced layout in the reveal frame" as a performance goal.

---

## 20. Open verification items

1. CLS-003 — plain-path close has no exit fade (reduced motion on ramka.dev).
2. MOR-010 — group transform-origin 50% 50% (only matters for close while pulled/zoomed).
3. OPN-026 — frames between input and first morph frame in Chromium.
4. STI-011 — Chromium smooth-scroll curve (not used by the homepage).
5. EMU-019 — element count of ramka.dev home.
6. MOR-051 — demo overlay alpha ≈ r(t)² on open (skin × root fade).

---

## Appendix A — Corrections to research

| # | report | claim | correction (source) |
|---|---|---|---|
| A1 | r09 §7 | `data-morph-target` is present only when `morphTo !== 'origin'` | That gate is server-paint only (TRG:241-245). On the client the bit is `host.getMorphTargetElement() === el` (TRG:231) and `getMorphTargetElement` = close target for every `morphTo` incl. `origin` (R:1566, ST:136). |
| A2 | r09 §7 | removing `data-morph-target` fades the thumbnail back in over 200 ms | It snaps back: the 200 ms transition only exists while the rule matches; transitions use the after-change style (SSRR:37; r13 §1.5 and r21 §5.5 are correct). |
| A3 | r01 §5B.6, r09 §2.6 | decode waits on the "destination target" image | It waits on the **item** target (morphRef → Media → imageRef → item), never the Stage shared destination; the image is the target itself if an `img`, else its first descendant `img` (VM:814-816, 172-178). |
| A4 | r01/r09/r21 | plain close keeps the viewer mounted for the consumer's exit transition | `getAnimations()` is sampled before the `closed` state commits, so normally no exit animation is found and the overlay unmounts before the next paint (R:1236-1249, 307-320). Flagged [VERIFY-LIVE] (CLS-003). External (controlled) close is different: sampled after commit, so the exit transition plays (R:1361-1381). |
| A5 | r09 §6, r10 §8 | overlay fades in via the root crossfade | Incomplete: the new root image is live, so skin CSS transitions on Backdrop/Content also run; visible alpha = root fade × skin alpha (MOR-051, OCC:10-44). |
| A6 | r14 §4 | `data-skip-fade` is set "immediately before the open VT capture" | Set inside the update callback: after the old capture, before the new one (VM:992-994). |
| A7 | r10 §2 | spring wind-up "linear-in-shape" | Quadratic: `q·(p/a)²` (TM:82). |
| A8 | r13 §3.1, ZM docstring | Media `cqw/cqh` resolve against Zoom's padding box | CSS container units resolve against the content box; Zoom has no padding, so no observable difference (MED-002). |
| A9 | r03 §1 | with no `itemIds` "nothing renders at all" | The scroll engine still renders an empty track; only slides and spacers are absent (VS:124-143). |
| A10 | r01 §4, r03 §10 | reveal wait "~130 ms" / "2 consecutive identical rects" | Settles at the earliest on the 3rd frame (first tick has no previous rect) and at the latest on the 8th; a missing rect does not reset the stable count (RW:23-46). |
| A11 | r14 §3, CSSV docstring | `--lightbox-vt-*` are written on `documentElement` during a morph | They are declared on the `::view-transition` pseudo (SS:47-67), so in-page skin rules only ever see the Portal-host copies (PRT:101-107). |
| A12 | r01 §5B.13 | destination named + inset "→ data-skip-fade" | Naming the destination happens only when `canMorph`; `skip-fade` is set whenever an active item element exists (VM:981-994). |
