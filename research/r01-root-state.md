# Ramka Lightbox — Root State Machine & Lifecycle (exact spec)

All cites are `lightbox-root.tsx` unless prefixed. Files read in full: `lightbox-root.tsx`, `lightbox-store.ts`, `lightbox-context.tsx`, `lightbox-handle.ts`, `lightbox.ts`, `lightbox-state-attributes.ts`, `ssr-initial-slide.ts`, plus `use-view-transition-morph.ts`, `vt-timing.ts`, `vt-constants.ts`, `vt-capture-yield.ts`, `is-android-blink.ts`, `scroll-trigger.ts`, `reveal-wait.ts`.

---

## 1. State fields

| Field | Type / init | Semantics | Cite |
|---|---|---|---|
| `open` | bool; controlled `openProp` if `!== undefined`, else `uncontrolledOpen` (init `defaultOpen`, default `false`) | logical open flag. Flips at commit, **before** animations finish | 78–81, 394–396, 347 |
| `mounted` | bool; init `isControlledOpen ? Boolean(openProp) : defaultOpen` | portal in DOM; stays true through exit animation | 648 |
| `preparing` | bool, init `false` | mounted but must not paint (`visibility:hidden`): VT pre-mount, VT close hold, and keepMounted parking is separate (`parked = keepMounted && !mounted`) | 652, lightbox-content.tsx:135–137, 385 |
| `position` | `{index:number, itemId?:string}`, init `{index: max(0, resolveItemIndex(valueProp ?? defaultValue)) , itemId: valueProp ?? defaultValue}` | uncontrolled active item; index stored **without clamping** | 438–441 |
| `activeIndex` | `controlledIndex >= 0 ? controlledIndex : position.index`; `controlledIndex = isControlledValue ? resolveItemIndex(valueProp) : -1` | controlled id that doesn't resolve falls back to last position | 442–443 |
| `activeItemId` | controlled → `valueProp` raw; else `itemIdAt(position.index) ?? position.itemId` | may be `undefined` | 444 |
| `dir` | `dirProp ?? 'ltr'`; `dirAttribute = dirProp` (written only when given) | `'rtl'` mirrors arrow keys, strip travel, slide space | 369, 1785, lightbox-direction.ts:68–81 |
| `direction` | `{index, direction:'forward'|'backward'}` init `{activeIndex,'forward'}`; recomputed **during render** when `activeIndex` changed: forward if `activeIndex > prev.index` | exposed as `data-direction` | 451–459 |
| `itemCount` | `virtualSlidesCount > 0 && itemIds ? itemIds.length : itemCount > 0 ? itemCount : (itemIds?.length ?? 0)` | registry (registered items) wins over `itemIds` | 571–577 |
| `hasTablist` | bool, ref-counted registrations; true iff ≥1 `ThumbnailGroup` | switches Item role tabpanel vs group | 606–615 |
| `resolvingOpen` | bool | an open by `itemId` is waiting for its Item to register | 876, 1452 |
| `payload` | `Payload | undefined`, init `defaultPayload`; set only when `options.payload !== undefined && !Object.is(...)` | payload context; never changes on nav/close | 950–956, 1433–1435 |
| `activeZoom` | `ActiveZoomControls | null` | active slide publishes zoom controls | 1021–1037 |
| `navMeta`, `scrollSyncRef`, `scrollSyncTimerRef` | internals | see §3 | 451, 503–504 |

Controlled/uncontrolled pairs: `open`/`defaultOpen`; `value`/`defaultValue`; `payload` supplied per open (`defaultPayload` for starts-open).

## 2. Hot-state store (per-item subscription, write ordering is load-bearing)

`LightboxHotState = { open, activeIndex, activeItemId, resolvingOpen, itemCount, loop, hasTablist, morphTo, viewTransition }` (lightbox-store.ts:57–79). Root **syncs during render** via `setStateSilent` (1682–1702) and **notifies in a layout effect after re-asserting** the committed state (1706–1713). Order must not be reversed: mounting items inside `flushSync(commitPrepare)` must read the new index from their first `getSnapshot`; notification after commit avoids setState-in-render and fans out only to parts whose primitive changed (`Object.is`; selectors must return primitives — lightbox-store.ts:127–143). Equality ignores nothing (`hotStateEqual` compares all 9 fields, lightbox-store.ts:113–125).

Observable behavior to replicate: item/trigger/thumbnail parts re-evaluate only when their derived primitive flips, synchronously before paint, including inside the VT flush.

## 3. Index / item resolution

- `itemIndexById`/`itemIdByIndex` refs updated by `registerItemId(itemId, index)` from Item layout effects; duplicate `itemId` at different indices warns in dev (1624–1634). Cleanup deletes only if the entry still maps to the same pair (1643–1647).
- `indexOfItemId` = registry first, then `itemIds` prop map (424–428). `itemIdAt(index)` likewise (429–432).
- `setActiveIndex(index, source)` (469–486):
  1. Guard: if `navigationLockedRef.current` **and** `source ∈ {keyboard, thumbnail, button}` → drop the call entirely (no queue). `scroll`, `trigger`, `imperative` always pass.
  2. `setPosition` only if `(index, itemId)` differs.
  3. If `itemId !== undefined` **and** `itemId !== activeItemIdRef.current` → `onValueChange(itemId, {index, source})`.
  → No `onValueChange` when itemId is undefined or unchanged (duplicate ids across payloads), even if index changed.
- `resolveOpenIndex(index)` (1613–1623): `openingTriggerIndexRef = index`; if `activeIndex !== index || activeItemId !== itemIdAt(index)` → `setActiveIndex(index, pendingOpenSource)`; `resolvingOpen=false`.
- `registerItemId` when `pendingOpenItemId === itemId` → `resolveOpenIndex` (1635–1637). Else if `itemId === activeItemId` and index differs → `setPosition({index,itemId})` directly (no onValueChange) (1638–1641).
- Post-commit layout effect (1658–1675): if a pending open id survived the commit and `mounted`, resolve from the item map; if absent → dev warn "no mounted Item has that itemId"; then always clears `resolvingOpen` when no pending; `flushKeyedNotify()`.

## 4. Entry points and gating (`setOpen`, 1310–1344)

`setOpen(nextOpen, options?)`:
1. **If `nextOpen === false` and a close is waiting on `reveal` (`revealWaitRef`) → return** (repeat closes are dropped, not queued; 1312).
2. Abort any `revealWait` controller.
3. If `nextOpen` **or** `!openRef.current` **or** a connected close-trigger exists → `setOpenNow`. Note: closing while already closed still runs `setOpenNow(false)`; opening while open runs a full new open.
4. Else (closing, open, no connected trigger): resolve `onClose` option's `reveal`; call it via `requestReveal`. If `reveal` returns `null`/`false` **or** VT won't run → `setOpenNow(false)` immediately. Otherwise wait (`request.wait` if it returned a Promise), then `loadMorphRuntime()` → `waitForStableTrigger(resolveCloseTriggerElement, signal, finish)`; `finish` → `setOpenNow(false, options)`. Reveal wait: up to **8 frames**, needing **2 consecutive identical rects** (~130 ms at 60 Hz) (reveal-wait.ts:7–9, 18–47). Load failure → `finish` anyway.

### `setOpenNow` prologue (1177–1209) — every open *and* close
Order exactly:
1. `closeGenRef.current += 1` (invalidates all prior settles/morphs).
2. `closeFocusVisibleRef = nextOpen ? undefined : options?.focusVisible`.
3. `beforeOpenAbortRef.current?.abort(); = null` (cancel in-flight `onBeforeOpen`).
4. `lastInternalOpenRef.current = nextOpen` (suppresses external-sync effect).
5. If open: `prefetchZoomRuntime()`.
6. If open: `openTransitionPendingRef = true`, `closeFocusItemIdRef = null`. If close: `settleOpenTransition()` (**releases item placeholders gated on an interrupted open**), `notifyBeforeClose()` (synchronous, before any snapshot; receives `{destination}` = Stage morphRef / item morphRef / item), then `closeFocusItemIdRef = itemIdAt(resolveCloseTriggerIndex()) ?? null`.
7. `useVT = !!viewTransition && supportsViewTransitions() && !isLowEndDevice()` (1172–1175). `supportsViewTransitions` requires `document.startViewTransition` and `prefers-reduced-motion: reduce` **not** matching (vt-constants.ts:10–16). Low-end = `deviceMemory < 4` GiB or `hardwareConcurrency < 4` (vt-constants.ts:26–49).
8. If `useVT`: capture `gen`; `morphRef ??= runtime.createViewTransitionMorph(...)`; call `.open()` / `.close()`. Runtime is loaded synchronously if cached, else async; chunk failure (and gen still current) → **run the non-VT path** with a dev warn (1253–1283). If `!useVT` → non-VT path immediately.

### `performOpen(requestedItemId?, options?, origin?)` (1410–1484)
1. `itemId = requestedItemId ?? activeItemIdRef.current` (no id = reopen current item).
2. If no `origin.element` and `itemId` defined → resolve that item's connected trigger (`findTrigger`: own trigger preferred, else "+N" stand-in; 859–865).
3. `openingItemIdRef = itemId ?? null`.
4. Payload: `nextPayload !== undefined && !Object.is(nextPayload, payloadRef.current)` → **`payloadChanged = true`** and `setOpenPayload(nextPayload)`.
5. `pendingOpenItemIdRef = null`. If index unresolved and itemId defined: `known = payloadChanged ? undefined : indexOfItemId(itemId)`; if known → use it; else `pendingOpenItemIdRef = itemId`, and if the registry has never seen it → `resolvingOpen = true`.
6. `source = origin ? 'trigger' : 'imperative'`.
7. If index resolved: `openingTriggerIndexRef = index`; `setActiveIndex(index, source)` (**before** `setOpen`, so index commits in the same render as mount).
8. Opening trigger refs = origin element/image, else trigger at resolved index, else `null`.
9. `viewTransition !== false` → `prefetchMorphRuntime()`; always `prefetchZoomRuntime()`.
10. `setOpen(true)`.

Trigger click → `host.openFromTrigger(reg, payload)`; handle `open(itemId,{payload})` → `performOpen(itemId, options)` (1554–1572, 1481). `performClose()` = `setOpen(false)` **without** `focusVisible` (1486). `goTo(itemId)` = `setActiveIndex(index,'imperative')` or dev warn (1487–1497).

## 5. Open flows

### A. Non-VT (`runWithoutViewTransition`, 1218–1251)
1. `commitOpen()` (1043–1050): `mounted=true`; `lockScroll()` (selection guard applied now); uncontrolled → `open=true`; `onOpenChange(true)`.
2. `rAF` (gen-gated) → `runAfterAnimations(dialogElement, gen, …)`: `Promise.allSettled(el.getAnimations().map(a => a.finished))`; no element → synchronous (307–320).
3. On settle: `scrollTriggerForMoment('onOpenComplete')`, `settleOpenTransition()`, `onOpenChangeComplete(true)`. Nothing else (no morph state, no name).

### B. VT (`morph.open()`, use-view-transition-morph.ts:738–1027)
Synchronous until the first actual await:
1. Acquire document input guard (`open`): swallows touch pan/wheel for the entire morph; released on every bail path and in `finished` (764, 1004).
2. New `AbortController` stored in `beforeOpenAbortRef`.
3. `triggerIdx = openingTriggerIndexRef`; `triggerEl = openingTriggerElementRef ?? triggerAt(triggerIdx)?.element`; `triggerTarget = findTriggerMorphTarget(triggerEl)`; `useCrossfade = shouldUseCrossfade(triggerEl.dataset.crossfade, 'opening')` (`open|close|both`, 269–273).
4. Read trigger border-radius **before any writes** (783).
5. `flushSync(commitPrepare)` → `mounted=true`, `preparing=true` (1057–1063). Viewer tree exists, `visibility:hidden`, so it is absent from the old snapshot.
6. If `decodeMaxWait > 0` **and** the destination target's `<img>` is not `complete && naturalWidth>0` → await `img.decode()` or timeout `decodeMaxWait` (`awaitImageDecode`: `false`→0, `true`→**200 ms**, number→`max(0,n)`) (386–391, vt-constants.ts:5; morph 813–837). Gen changed → release guard, return **without** tearing down (newer transition owns tree).
7. If `onBeforeOpen` set: `await onBeforeOpen({destination, signal})`; thrown error + gen current → `flushSync(commitAbortPrepare)` (`preparing=false, mounted=false`) and return (no callbacks fire); gen changed → return; signal aborted w/o throw → `commitAbortPrepare` + return (842–880).
8. Android Blink only (`!('GestureEvent' in window) && !Firefox && mobile && chrome`): await snapshot root stable (**8 consecutive identical frames**, max **1000 ms**, hard cap **1500 ms**; innerHeight vs visualViewport.height within 1 px) (morph 884–893, 55–115; is-android-blink.ts:21–36).
9. Heavy documents (`document.getElementsByTagName('*').length >= 2500`): yield to rAF — **2 frames** if nothing was awaited, **1 frame** otherwise (902–910; vt-capture-yield.ts:25, 49–59).
10. Compute `canMorph = !!triggerTarget && destination target rect width>0 && height>0` (930). If false → root crossfade fallback (no morph name).
11. `applyMorphState(html,'opening',{useCrossfade: canMorph ? useCrossfade : true, preset})`: sets `data-ramka-view-transition="opening"`, promotes `--lightbox-vt-*` + `data-ramka-vt-preset`, optional `data-ramka-crossfade`, optional `data-ramka-vt-isolate` (only when page declares foreign names). Ownership token returned (morph 558–592; data attrs 238–260).
12. `setMorphName(triggerTarget)` (inline `view-transition-name: lightbox-morph !important`).
13. `startViewTransition(cb)`; `cb` (synchronous): clear trigger name → `flushSync(commitReveal)` (1068–1082: `preparing=false`, `mounted=true`, `lockScroll({deferSelectionGuard:true})`, uncontrolled `open=true`, `onOpenChange(true)`) → name destination target (+ Firefox full-bleed inset) → `item.setAttribute('data-skip-fade','')`.
14. `maybeUpgradeToCompositedMorph(transition,{fromRadius,toRadius},triggerTarget)`.
15. `transition.finished.finally`: release input guard; restore inset; **if gen changed return**; clear destination name; `clearMorphState(owner-token)`; `scrollTriggerOnOpenComplete()`; `onOpenComplete()` → `handleOpenComplete` (1113–1119): `applySelectionGuard()` (deferred touch `user-select` write), `settleOpenTransition()`, `onOpenChangeComplete(true)`.

Callback order (VT): `onBeforeOpen` → `onOpenChange(true)` (inside VT callback) → [`onOpenComplete` scroll moment] → `onOpenChangeComplete(true)`.

## 6. Close flows

`notifyBeforeClose` already fired in `setOpenNow` **before** any snapshot (1207).

### A. Non-VT (1232–1250)
1. `closeTrigger = triggerAt(resolveCloseTriggerIndex())?.element`.
2. If `onClose` scroll option present → `scrollTriggerEl(closeTrigger, opt)` (no `reveal` here).
3. uncontrolled → `open=false`; `onOpenChange(false)`.
4. `runAfterAnimations(dialogElement, gen)` → `mounted=false`; `unlockScroll()`; `requestAnimationFrame(() => focusReturnTarget(closeTrigger))`; `onOpenChangeComplete(false)`.

### B. VT (`morph.close()`, morph 1029–1160)
1. Acquire input guard synchronously.
2. Heavy doc → `rAF` (1 frame, gen-gated) before capture.
3. `runClose`: resolve item target, `trigger = triggerAt(resolveCloseTriggerIndex())`, `triggerTarget`; `canMorph = !!triggerTarget && !!itemTarget`; `useCrossfade = canMorph ? (trigger.standIn || crossfade('closing')) : true` (stand-ins always crossfade — different photo).
4. Read both radii; `applyMorphState(html,'closing',{useCrossfade,preset})`.
5. Firefox only: if `activeZoom.getZoom() > 1` → `activeZoom.reset(true)` (instant, so old snapshot is resting).
6. Firefox inset on item + `setMorphName(itemTarget)`.
7. `startViewTransition(cb)`; `cb`: restore inset, clear item name, `flushSync(commitClose)` (1091–1111: uncontrolled `open=false`; `onOpenChange(false)`; **Android Blink → `preparing=true` (stay mounted, hidden)**, else `mounted=false`) → `onClose` scroll moment → `setMorphName(triggerTarget)`.
8. `finished.finally`: release guard; restore inset; clear trigger name; `clearMorphState`; if gen current → `onCloseComplete(triggerEl)` → `handleCloseComplete` (1121–1143): `unlockScroll()` (**lock held until now**), `preparing=false`, `mounted=false`, `focusReturnTarget(triggerEl)` (rAF-deferred when doc ≥2500 elements), `onOpenChangeComplete(false)`.

Close coordinate with zoom: only Firefox resets zoom mid-close; pull-to-dismiss closes with `focusVisible:false` (lightbox-content.tsx:244). Backdrop click and content-scrim click: `focusVisible:false` (backdrop.tsx:103, content.tsx:316); Close button: `focusVisible: event.detail === 0` (keyboard activation) (lightbox-close.tsx:30); Escape: `focusVisible:true` (use-content-keyboard.ts:69).

## 7. Interruptions (generation machine)

`closeGenRef` increments at every `setOpenNow` **and** in external-sync close (1375). Any async settle whose captured `gen` ≠ current bails: `runAfterAnimations` (317–319), non-VT close/right rAF (1224–1225, 1274), morph awaits (830–835, 906–909), morph `finished` (1007, 1156), reveal wait (`controller.signal.aborted`).

| Event | Effect |
|---|---|
| Close during VT open, before reveal | Gen bump; open's awaits bail **without** unmount (leaves tree to close); `commitAbortPrepare` is **not** called on gen-change; close's `commitClose` hides/unmounts. `onOpenChange(true)` never fired; `onOpenChange(false)` fires anyway. |
| Close during non-VT open | Gen bump; open's rAF/settle aborts → **no `onOpenChangeComplete(true)`**; close fires `onOpenChange(false)`, then its own complete. |
| `onBeforeOpen` reject/abort while current | `commitAbortPrepare` → tree unmounted, `preparing=false`; **no** open or close callback fires; input guard released. |
| Reopen during close (VT) | Gen bump; close `finished` finalizer still releases guard/restores inset but returns before `clearMorphState`/`onCloseComplete` (so **no `onOpenChangeComplete(false)`, no focus restore**); open re-prepares; `mounted=true` from `commitPrepare`; a mount already false is re-mounted. Old transition finalizer cannot wipe new state (owner token, morph 545–592). |
| Reopen during close (non-VT) | Close's settle is stale → no unmount/focus/complete; open re-commits `mounted=true`. |
| Repeat close while `reveal` wait pending | Ignored (1312). |
| Open while open | Full second open transition (new gen, prepare/reveal again). |
| Aborted before decode/onBeforeOpen clears `beforeOpenAbortRef` | New `setOpenNow` always aborts it first (1185). |

`openTransitionPendingRef` is set true at open start and cleared by `settleOpenTransition` on any close start, so placeholders gated on an interrupted open release (1202–1207, 713–716; lightbox-item.tsx:392–444).

## 8. Controlled props, external sync, initial mount

- `open` differing from `lastInternalOpenRef` means the change came from outside. Effect (1361–1381):
  - open: clear `openingTriggerElement/Image` (no originating click), `mounted=true`, `lockScroll()`. **No `onOpenChange`/`onOpenChangeComplete`**, no morph, no focus move beyond Content's own focus effect.
  - close: `gen = ++closeGenRef`, `notifyBeforeClose()`, `runAfterAnimations` → `mounted=false`, `unlockScroll()`. **No `onOpenChangeComplete`, no focus restore, no scroll-trigger moment.**
- VT is deliberately skipped for programmatic prop flips ("plain mount swap").
- Starts-open: mount effect `if (mounted && !preparing) lockScroll()`; cleanup unlocks on Root unmount (1386–1391). `mounted` was initialized from `open` so no closed flash (648).
- `keepMounted` keeps parked nodes in DOM (`visibility:hidden; pointer-events:none`, `aria-hidden`, inert, no `aria-modal`) but does not affect Root flags (content 341–392).
- Content focuses itself when `mounted && !preparing` with `preventScroll:true` (content 173–177); during `preparing` focus is not moved.
- Morph warm-up while idle: only if `viewTransition !== false && supportsViewTransitions() && !isLowEndDevice()` → `scheduleWarmUp(prefetchMorphRuntime)` (1405–1408).

## 9. Scroll lock (owned by Root, imperative + idempotent) — 718–810

`lockScroll({deferSelectionGuard?})`:
- No-op if already locked or no `document`.
- `scrollbarWidth = max(0, window.innerWidth - html.clientWidth)`.
- `html.style.overflow = 'hidden'`.
- If `scrollbarWidth > 0`: `body.style.paddingInlineEnd = ${parseFloat(computed paddingInlineEnd || 0) + scrollbarWidth}px` (logical property; no-op on overlay-scrollbar platforms).
- Never sets `scrollbar-width:none` (iOS WebKit permanently loses its scroller — bug 282419, comment 784–792).
- Unless `deferSelectionGuard`: `applySelectionGuard()` — only when `navigator.maxTouchPoints > 0`, and only while the lock is held: `html.style.userSelect='none'` + `-webkit-user-select:'none'`, restoring originals on unlock (746–766).

`unlockScroll()`: selection guard cleanup → null → scroll-lock cleanup (restore `overflow`, `paddingInlineEnd`) → null.

Acquire points: non-VT `commitOpen`; VT `commitReveal` (deferred guard, guard applied at `handleOpenComplete`); external open; initial mount. Release points: non-VT close settle; `handleCloseComplete`; external close settle; Root unmount. VT close keeps the page locked across the whole transition (comment 718–723, 1123–1125).

## 10. Focus restore (`focusReturnTarget`, 667–695)

Called only from close completion paths. Resolution order:
1. `target` if `isConnected`.
2. Else if `closeFocusItemIdRef` set (only when closed through `setOpenNow`): `pickTriggerRegistration(keyedTriggers[itemId], origin)` then `overflowTriggers[itemId]` — scanning newest→oldest, only connected elements, preferring the opening element (327–340).
3. Else `openingTriggerElement` if connected.
Then: clear `closeFocusItemIdRef`; if `openingTriggerElement` is no longer connected, null both opening refs (don't pin virtualized rows); if nothing → clear hint and return; else `el.focus({preventScroll:true, focusVisible: hint?})` and clear the hint (`focusVisible` is non-standard; browsers ignoring it fall back to heuristics). Hint comes from `setOpen(false,{focusVisible})`; opening clears it. Deferred by one `requestAnimationFrame` when `shouldYieldBeforeCapture()` (≥2500 elements) to avoid a synchronous restyle flush (1128–1139).

## 11. SSR initial slide (`ssr-initial-slide.ts`)

Two cooperating stand-ins for an open, server-rendered viewer (a scroller offset can't be serialized):
- Item emits `data-ssr-active` for the active item **on server paint** (lightbox-item.tsx:534). CSS `[data-ssr-active]{scroll-initial-target:nearest}` directs Chromium's initial layout scroll; other engines ignore it and jump after hydration.
- `Slides ssrSlideShift` (opt-in) emits `data-ssr-shift` + `--lightbox-ssr-index` (= activeIndex), `--lightbox-ssr-shift-sign` (`-1` LTR, `+1` RTL) (lightbox-slides.tsx:877–883), and each slide gets `transform: translateX(calc(var(--lightbox-ssr-index) * var(--lightbox-ssr-shift-sign) * (100% + var(--lightbox-ssr-slide-gap,0px))))`; consumer supplies `--lightbox-ssr-slide-gap`.
- When both active, the shift wins: `[data-ssr-shift] [data-ssr-active]{scroll-initial-target:none}` (double shift would show a blank).
- Transform retired in the hydration re-render, then the real scroll jump in that same commit; ThumbnailStrip holds `data-positioned` while shifted. Delivered as a hoistable `<style href="ramka-ssr-initial-slide" precedence="ramka">` (deduped); degrades to "correct slide after hydration jump" if unavailable (React 18/CSP).

## 12. Other Root behaviors

- **Scroll-into-view `onChange`** (534–551): only when open, previous state was open and index actually changed; **idle-debounced 120 ms**; at fire time re-checks `open` and index unchanged; resolves the option fresh from a layout-effect-updated ref (never a dep — inline-literal config identity churn would cancel the timer). Posts `reveal` to `abortRef`; aborted by next navigation/close/unmount.
- **`onOpenComplete` scroll moment** runs before `onOpenChangeComplete(true)` in both paths; **`onClose`** runs inside the close (VT: after `commitClose` in the callback; non-VT: before flipping `open`).
- **`resolveTriggerIndex`** (scroll-trigger.ts:129–143): `origin` → `openingTriggerIndex`; `active` (or active has trigger) → active; `closest` → outward scan `d=1,2,…`, checking `activeIndex-d` **before** `activeIndex+d` (earlier wins ties), fallback active.
- **Handle** (`lightbox-handle.ts`): unbound calls warn in dev and no-op; `isOpen` getter = `host?.getOpen() ?? false`; bind on Root layout effect, rebind warns "already bound"; binding re-syncs all existing trigger regs. Trigger registration/unregistration notifies subscribers only while open, batched per microtask (229–236).
- **Directional keys / RTL** live outside Root; Root only supplies `dir` and `direction` (lightbox-direction.ts:68–81).
- `lightbox-state-attributes.ts` is only `ignoreStateAttribute` (suppresses Base UI's `data-${key.toLowerCase()}` serialization); no root attrs come from it.

## 13. Native (Rune) equivalents to build

- **`startViewTransition` + old/new snapshots**: not available natively. Reproduce the *state machine*: `preparing` (mounted, invisible, laid out, decode+gates awaited) → reveal commit → animate trigger↔item box+radius over the preset duration/easing → settle. Ordering guarantees that must hold: `onOpenChange(true)` at reveal; `onOpenChangeComplete(true)` after settle and after the `onOpenComplete` reposition; `open=false` at close commit while the overlay stays painted/mounted until close settle; `onChange`/`onClose` scroll moments in the positions above.
- **Document attributes** `data-ramka-view-transition=opening|closing`, `data-ramka-crossfade`, `data-ramka-vt-preset`, `data-ramka-vt-isolate` on `<html>` with per-morph ownership (owner token) so interleaved morphs never clear each other — mirror as global scene state.
- **Timing presets** (vt-timing.ts:151–167): `default` 360 ms `cubic-bezier(0.44,0.58,0,1)`; `snappy` 340 ms `cubic-bezier(0.38,0.66,0,1)`; `relaxed` 400 ms `cubic-bezier(0.48,0.5,0,1)`; `spring` 450 ms custom `protectedSpring(zeta=1,a=0.22,q=0.08)` (CSS approx `cubic-bezier(0.22,1,0.36,1)`). Root fade `cubic-bezier(0.16,1,0.3,1)`; close crossfade `cubic-bezier(0.22,0,0.35,1)`. Unknown/`true` → default.
- **`scroll-initial-target`, `Element.scrollIntoView`, CSS scroll-snap**: implement as "set scroll offset to active slide before first paint" plus `scrollIntoView({block,inline,behavior})` semantics honoring `scroll-margin`/`scroll-padding`; `reveal` callbacks replace virtualized triggers.
- **`prefers-reduced-motion`** → never VT (fade path); **low-end** heuristics (`deviceMemory<4`, `hardwareConcurrency<4`) → fade path.
- **`navigator.maxTouchPoints`**, `window.innerWidth - html.clientWidth` gutter math, `getAnimations()` settling (native: track your own animation set with matching duration; empty set = settle on next microtask/rAF as specified).

## 14. Constant table

| Constant | Value | Cite |
|---|---|---|
| decode wait default (`awaitImageDecode:true`) | 200 ms | vt-constants.ts:5 |
| scroll-into-view idle debounce (`onChange`) | 120 ms | root 547 |
| reveal-wait frames / stable frames | 8 / 2 | reveal-wait.ts:7–9 |
| capture-yield element gate | ≥ 2500 elements | vt-capture-yield.ts:25 |
| capture-yield frames | open: 2 (no prior await) / 1; close: 1 | morph 903, 1046 |
| Android snapshot settle | 8 stable frames, 1000 ms soft, 1500 ms hard, ≤1 px tolerance | morph 55–56, 104–106 |
| preset durations | 360 / 340 / 400 / 450 ms | vt-timing.ts:153–161 |
| low-end gates | deviceMemory < 4 GiB, cores < 4 | vt-constants.ts:26–27 |
| min morph radius | 0 (0×0 destination box ⇒ no morph) | morph 200–204, 930 |