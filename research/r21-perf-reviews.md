## 0. Path key (all citations `key:line`)

| key | absolute path |
|---|---|
| `PERF` | `/Users/gsimone/Projects/ramka-rune/reference/ramka/LIGHTBOX_PERF.md` |
| `RM` | `/Users/gsimone/Projects/ramka-rune/reference/ramka/README.md` |
| `PR` | `/Users/gsimone/Projects/ramka-rune/reference/ramka/packages/ramka/README.md` |
| `RDM` | `/Users/gsimone/Projects/ramka-rune/reference/ramka/reviews/route-driven-morphs.md` |
| `SSR` | `/Users/gsimone/Projects/ramka-rune/reference/ramka/reviews/ssr-open-review.md` |
| `DOCG` | `/Users/gsimone/Projects/ramka-rune/reference/ramka/apps/docs/app/(docs)/docs/lightbox/gestures/page.tsx` |
| `DOCZ` | `/Users/gsimone/Projects/ramka-rune/reference/ramka/apps/docs/app/(docs)/docs/lightbox/zoom/page.tsx` |
| `DOCV` | `/Users/gsimone/Projects/ramka-rune/reference/ramka/apps/docs/app/(docs)/docs/lightbox/view-transitions/page.tsx` |
| `DOCS` | `/Users/gsimone/Projects/ramka-rune/reference/ramka/apps/docs/app/(docs)/docs/lightbox/state-lifecycle/page.tsx` |
| `FF` | `/Users/gsimone/Projects/ramka-rune/reference/ramka/packages/ramka/src/lightbox/is-firefox.ts` |
| `AB` | `/Users/gsimone/Projects/ramka-rune/reference/ramka/packages/ramka/src/lightbox/is-android-blink.ts` |
| `HA` | `/Users/gsimone/Projects/ramka-rune/reference/ramka/packages/ramka/src/lightbox/haptics.ts` |
| `RSH` | `/Users/gsimone/Projects/ramka-rune/reference/ramka/packages/ramka/src/lightbox/react-style-hoisting.ts` |
| `VT` | `/Users/gsimone/Projects/ramka-rune/reference/ramka/packages/ramka/src/lightbox/vt-constants.ts` |
| `MTH` | `/Users/gsimone/Projects/ramka-rune/reference/ramka/packages/ramka/src/lightbox/morph-target-hide.ts` |
| `VTT` | `/Users/gsimone/Projects/ramka-rune/reference/ramka/packages/ramka/src/lightbox/vt-timing.ts` |
| `PULL` | `/Users/gsimone/Projects/ramka-rune/reference/ramka/packages/ramka/src/lightbox/use-pull-to-dismiss.ts` |
| `PM` | `/Users/gsimone/Projects/ramka-rune/reference/ramka/packages/ramka/src/lightbox/pull-math.ts` |
| `GM` | `/Users/gsimone/Projects/ramka-rune/reference/ramka/packages/ramka/src/lightbox/gesture-math.ts` |
| `ROOT` | `/Users/gsimone/Projects/ramka-rune/reference/ramka/packages/ramka/src/lightbox/lightbox-root.tsx` |
| `CONT` | `/Users/gsimone/Projects/ramka-rune/reference/ramka/packages/ramka/src/lightbox/lightbox-content.tsx` |
| `SL` | `/Users/gsimone/Projects/ramka-rune/reference/ramka/packages/ramka/src/lightbox/lightbox-slides.tsx` |
| `ST` | `/Users/gsimone/Projects/ramka-rune/reference/ramka/packages/ramka/src/lightbox/scroll-trigger.ts` |
| `RW` | `/Users/gsimone/Projects/ramka-rune/reference/ramka/packages/ramka/src/lightbox/reveal-wait.ts` |
| `SSRS` | `/Users/gsimone/Projects/ramka-rune/reference/ramka/packages/ramka/src/lightbox/ssr-initial-slide.ts` |
| `NPG` | `/Users/gsimone/Projects/ramka-rune/reference/ramka/packages/ramka/src/lightbox/use-native-pinch-guard.ts` |
| `ZS` | `/Users/gsimone/Projects/ramka-rune/reference/ramka/packages/ramka/src/lightbox/zoom-session.ts` |
| `YLD` | `/Users/gsimone/Projects/ramka-rune/reference/ramka/packages/ramka/src/lightbox/vt-capture-yield.ts` |

## 1. What "right" means (prose intent)

- **Modal, not popup.** Dialog semantics, focus trap, Escape closes, focus returns to the opening Trigger; native page pinch-zoom suppressed while mounted so it can't fight image zoom `DOCG:171-174`, `NPG:6-23`. Scroll lock is acquired at *reveal*, not at prepare, so hiding the scrollbar is masked by the morph `ROOT:1071-1077`.
- **Navigation is a real scroller,** not a transform carousel: slides ride CSS scroll snapping so momentum/rubber-band are the platform's `RM:13-15`. Fling lock gates everything else until settle `DOCG:202-206`.
- **Morph = shared element, one photo.** Trigger image pixels interpolate into the destination Media box; only looks like one photo when both sides share the *same intrinsic aspect ratio* (same file or srcset siblings; CSS `object-fit: cover` cropping fine, CDN-baked `w&h&fit=crop` not) `DOCV:79-91`. Default is a **hard cut** of geometry, not a dissolve (`crossfade` opt-in) `DOCV:113-131`.
- **Zoom to the cursor.** Wheel, pinch and double-click all keep the point under the pointer fixed `DOCZ:205-211,379-382`. Bare wheel is a no-op at 1× by default ("don't hijack scroll") and pans when zoomed; `scrollToZoom` opts into media-viewer behaviour `DOCZ:239-245,67-68`.
- **Rubber-band, don't hard-stop.** Elastic overshoot past min/max, then a velocity-aware spring back with a light haptic tick `DOCZ:283-287,412-415`. Zoom *persists* after release (not Instagram peek) `DOCZ:367-373`.
- **Never steal swipe-to-dismiss.** At fit, horizontal swipe navigates, vertical swipe dismisses; zoomed pan takes over only above 1×; all arbitrated by `touch-action` + navigation lock `DOCZ:406-410`.
- **Close is a morph back into the tile**, and the hardest edge is close ordering: unlock scroll only *after* the close transition finishes `ROOT:1121-1127`.
- **Reduced motion** disables VT entirely and collapses physics to instant jumps `VT:10-16`, `PERF:18-19`.
- **Headless:** zero user-facing copy; nameless Close/Prev/Next/ZoomIn/ZoomOut log a dev warning, Content warns with no accessible name `PR:55-61`.

## 2. Exact constants

| Quantity | Value | Cite |
|---|---|---|
| VT support gate | `startViewTransition in document` **and** `!(prefers-reduced-motion: reduce)` | `VT:10-16` |
| Low-end gate | `deviceMemory < 4` GiB **or** `hardwareConcurrency < 4` → no VT | `VT:26-27,35-48` |
| VT group name | `lightbox-morph` | `VT:8` |
| Decode wait cap (default on) | `200` ms | `VT:1-5`, `DOCS:90-93` |
| Morph presets | `default` 360 ms `cubic-bezier(0.44,0.58,0,1)`; `snappy` 340 ms `(0.38,0.66,0,1)`; `relaxed` 400 ms `(0.48,0.5,0,1)`; `spring` 450 ms critically-damped spring ζ=1, wind-up a=0.22, q=0.08, CSS approx `cubic-bezier(0.22,1,0.36,1)` | `VTT:151-167` |
| Root snapshot fade | `cubic-bezier(0.16,1,0.3,1)` (easeOutExpo), all presets | `VTT:114` |
| Close crossfade dissolve | `cubic-bezier(0.22,0,0.35,1)` | `VTT:120` |
| Trigger hide rule | `opacity:0; transition:opacity 200ms cubic-bezier(0.16,1,0.3,1)`; `transition:none` while `[data-ramka-view-transition]` | `MTH:34-39` |
| Trigger scroll debounce (`onChange`) | 120 ms idle, re-checked at fire time | `ROOT:537-552` |
| Scroll defaults | `behavior:'smooth'`, `block:'nearest'`, `inline:'nearest'` | `ST:93-98` |
| Reveal wait (close) | max 8 frames; 2 consecutive stable rects (~130 ms @60 Hz) | `RW:1-9,40` |
| Slide fling idle fallback | 140 ms | `SL:156,587` |
| Pull direction lock | 6 px | `PULL:24` |
| Pull dismiss distance | 100 px | `PULL:25` |
| Pull dismiss velocity | 400 px/s, same direction as drag | `PULL:26`, `PM:93-101` |
| Pull velocity window | last 5 samples, avg `Δy/Δt*1000` | `PULL:41`, `PM:70-78` |
| Pull scale at threshold | 0.85 (`scale = 1 − progress·0.15`) | `PULL:40`, `PM:64-67` |
| Pull damping ceilings | Y: `1.2·dismissDistance`; X: `0.5·dismissDistance` | `PM:12,21,51-62` |
| Pull snap-back | 270 ms, ζ=1, settle 7.5, `linear()` 40 stops, velocity clamp ±2.5, fallback `cubic-bezier(0.33,1,0.68,1)`; 0 ms under reduced motion | `PULL:27-39,300-330` |
| Wheel stream end | idle 90 ms | `PULL:597` |
| Wheel stream gap | 50 ms | `PULL:601` |
| Min wheel events to dismiss | 3 | `PULL:605` |
| Wheel cross-axis ignore | `|Δx| > 2·|Δy|` and `|Δx| ≥ 4` | `PULL:609-610,789-796` |
| Haptic pattern | `snap: 10` ms | `HA:17-20` |
| Haptic perceptibility | `|zoom − clamp(zoom)| > bound·0.01` | `GM:136,144-151` |
| Capture-yield threshold (perf only) | ≥2500 elements in document | `YLD:25,33-36` |
| Keyboard pan step | 50 px | `DOCZ:74` |
| Button zoom step | ×2, about centre | `DOCZ:72,269-272` |

## 3. Lifecycle / state machine

**Open (VT path).** `prepare` (mount hidden, `open=false`, no scroll lock) → optional image decode (≤200 ms) → optional `onBeforeOpen` (may await; abortable) → `startViewTransition` → inside callback `commitReveal`. `commitReveal` does, in order: `preparing=false`, `mounted=true`, `lockScroll({deferSelectionGuard:true})`, flip uncontrolled open, fire `onOpenChange(true)` `ROOT:1060-1082`, `DOCS:82-89`. On settle: `applySelectionGuard()` → `settleOpenTransition()` → `onOpenChangeComplete(true)` `ROOT:1113-1119`. Selection guard is deferred because its inherited `user-select` write inside the capture window forces a full-document restyle `ROOT:1073-1076`.

**Close.** `commitClose` fires `onOpenChange(false)` then unmounts immediately — **except** Android Blink, where it sets `preparing=true` (keep mounted, paint-suppressed) until `transition.finished` `ROOT:1091-1111`. Complete: `unlockScroll()` → `preparing=false` → `mounted=false` → focus return (next frame if doc ≥2500 elements) → `onOpenChangeComplete(false)` `ROOT:1121-1143`.

**Interruption.** `setOpenNow` increments `closeGenRef` and aborts any pending `onBeforeOpen` `ROOT:1177-1187`. A prepare that never reveals tears down to unmounted, and never fires `onOpenChange(true)` `ROOT:1084-1089`.

**External/controlled prop flips** are deliberately *not* VT: open sets `mounted=true` + `lockScroll` and clears the stored opening trigger; close calls `onBeforeClose`, then waits for CSS transitions on the dialog element to finish before unmounting/unlocking. They never echo `onOpenChange` (`lastInternalOpenRef`) `ROOT:1352-1390`. Deep-link/hydration initial open acquires the lock in a mount effect `ROOT:1391-1398`.

**Focus.** Content self-focuses `{preventScroll:true}` in a layout effect when `mounted && !preparing` — i.e. at reveal, including the hydration commit of a deep link `CONT:165-177`. Focus trap: `focusout` landing on `<body>`/stranded focus is pulled back in a microtask; focus moving into portaled overlays outside the dialog is allowed so their own Escape handlers run first `CONT:194-235`.

## 4. Arbitration rules (each is testable)

**Pull-to-dismiss (touch).** `pullToClose` default `true` `CONT:113`. Pointer must be `touch`; rejected when a Slides fling is active, when `zoom > 1`, when `data-zooming`, when target is inside a `Stage` and outside it, or when target matches the interactive selector (`a[href], button, input, select, textarea, label, summary, [contenteditable], [role=button|link|menuitem|option|switch|tab|checkbox|radio|slider], [data-ramka-no-pull]`) `PULL:447-479,49-71`. Direction lock at 6 px; ties → **vertical** (favour dismiss); horizontal aborts and releases the pointer `PULL:490-520`, `PM:84-87`. At recognition the origin **re-anchors** to the current point so the first frame starts from 0 (no jump proportional to speed) `PULL:514-520`. Release: dismiss if `|Δy| ≥ 100` **or** `|v| ≥ 400` with matching sign; otherwise spring back with release velocity `PULL:545-569`. `pointercancel` snaps back without velocity `PULL:572-579`.

Visuals: `y` asymptotically approaches `1.2·100 = 120 px`; `x` is damped by the same factor then leashed to `0.5·100 = 50 px`, so a trackpad momentum tail can never slide the image off-axis `PM:34-62`. Progress is `min(|Δy|/100, 1)` and drives `--lightbox-pull-progress` on Content *and* Backdrop `PULL:84,270-271`.

State attributes: `data-pulling` while dragging; on commit `data-pulling` removed (backdrop starts its close fade) but `data-pull-dismissing` set so chrome stays hidden through the close `PULL:558-566`; on snap-back `data-pull-snapping` latched until parked, `--lightbox-pull-snap-duration`/`--lightbox-pull-snap-easing` written, progress reset to 0 `PULL:333-343`. The vars are removed at rest so open/close fades keep their own timing `PULL:88-99`.

**Pull-to-dismiss (trackpad wheel).** Same gesture mirrored over a stream of pixel-mode wheel events: `deltaMode !== 0` (line/page) ignored; ignored while zoomed/zooming/touching, with `ctrlKey` (pinch intent), or outside Stage `PULL:692-712`. Horizontal first-axis → give the gesture to the scroller (never `preventDefault`). Vertical first-axis with a drag target → lock Slides scroll, reset accumulators, set `data-pulling`. Accumulates `−delta` (natural scroll), applies the same transform, and dismisses as soon as `|Σy| ≥ 100 && count ≥ 3` (so one mouse notch can't dismiss) `PULL:713-811`. Otherwise the 90 ms idle ends the stream → snap back + swallow the momentum tail for 50 ms `PULL:331-345,661-665,670-680`. After dismiss, the tail is ignored and the Slides lock is released 90 ms after the stream stops (the close may be refused) `PULL:684-691,728-731`. Because the wheel listener is passive and never cancels, page protection comes from Content's `overscroll-behavior: contain` + the browser's gesture latch `PULL:815-830`.

**Slides fling lock.** Lock on user scroll; clear on `scrollend`. Engines without reliable `scrollend` (or when a pinch interrupted the swipe, or the last finger lifted while locked) use the 140 ms quiet gap. While locked, thumbs/keyboard/buttons/zoom/pull are dead; the lock must always release `SL:555-610`, `DOCG:60-63,202-212`.

**Zoom vs pull vs swipe.** Zoomed: pull blocked, arrow keys pan, Prev/Next buttons still navigate `DOCG:196-200`. Double-tap commits on `pointerup` so a flick starting near the last tap can't misfire; two-finger centroid pans immediately while zoom freezes until real pinch slop, then scale rebases `DOCZ:99-102`. `touch-action: none` zoomed, `pan-x pan-y` at 1× `DOCZ:105`.

**Keyboard.** Escape closes; unmodified arrows pan when zoomed else prev/next; `+`/`-`/`0` zoom in/out/reset on the *active* Zoom; modified combos are left to the browser so page zoom (WCAG 1.4.4) still works `DOCG:115-170`.

**scrollTriggerIntoView.** Only scrolls on a real index change while open, debounced 120 ms, with a fire-time re-check that the state is still current; config read through a ref so a consumer re-render inside the window can't cancel and never reschedule `ROOT:495-556`. Defaults `smooth/nearest/nearest`; never uses a manual `getBoundingClientRect` visibility test (sticky headers would read as "visible") `ST:101-122`. Close target resolution: `origin` → opening index; `active` or trigger exists → active; else nearest outward, **lower index first on a tie** `ST:124-143`. Morphing close with a virtualized trigger waits ≤8 frames for a stable rect, then morphs or fades `RW:1-47`. Programmatic opens (`createHandle`) morph from the item's mounted Trigger; with none, fade `DOCV:242-251`.

**Haptics.** Fire a single 10 ms tick on a *fresh* zoom rubber-band release that exceeds `bound·0.01`; not when an rAF snap is already in flight (`vz` set) and not for epsilon span jitter at a bound `ZS:506-515,551`, `GM:144-151`. Second site: the 2→1 concurrent pinch release fires the tick before starting the rAF snap `ZS:627-631`. No-op where `navigator.vibrate` is absent, and swallow activation-context throws `HA:29-39`.

## 5. Preserved bugs / tricky edges (must behave the same)

1. **Scroll-trigger debounce must survive re-renders.** With the config in the effect deps, a router re-render ~ms after the index commit cancelled the timer and the same-index early return never rescheduled → the page never scrolled. Keep the effect keyed to `[morphTo, open, activeIndex]` only; resolve config at fire time `ROOT:505-556`, `SSR:116`.
2. **Pull re-anchor at direction lock** — without it the image jumps by the pre-lock travel, worse the faster the flick `PULL:514-520`.
3. **Trackpad momentum tails.** Residual wheel events after a committed dismiss or a snap-back must not restart a pull or shove the gallery; swallow until the stream stops (50 ms), and ignore cross-axis-dominant events *without* refreshing the idle timer so the pull resolves ~90 ms after the last vertical input `PULL:331-345,789-796`.
4. **Never `preventDefault` a wheel event.** Cancelling forfeits the browser's gesture latch and the leftover momentum scrolls the bare page behind the lightbox `PULL:815-830`.
5. **Trigger must be invisible while its item is active on every path** — including non-VT, unsupported browsers, low-end devices and a server-rendered open before any morph has run. That unification is deliberate; on the non-VT path the trigger now fades out over 200 ms on open and snaps back on close (the kill rule only exists during a VT), and consumers behind a translucent backdrop see the tile vanish `MTH:6-26`, `SSR:14,24-41`.
6. **Never blank the morph source.** `open` (hence `data-morph-target`) must commit only inside the VT callback after old capture, even when the lazy morph chunk takes hundreds of ms `SSR:39,114`.
7. **Attribute stamp must be hydration-clean.** Server-only attributes not rendered on the client survive hydration untouched; the client re-syncs in a layout effect `SSR:112`. Use a server-snapshot store, not `typeof window`, to avoid React 19 attribute diffs `use-server-paint.ts:10-31`.
8. **Do not dismiss in the same commit as the mount.** Pull dismiss state is reset in a layout effect on the open edge, because the reveal commit runs inside the VT callback and stale `data-pull-dismissing` would be captured `PULL:427-436`.
9. **Focus return ordering** on close is part of the observable sequence (after unmount, before `onOpenChangeComplete(false)`), and `preventScroll` changes nothing user-visible `ROOT:1121-1143`, `CONT:165-177`.
10. **Sticky-header occlusion** is why `scrollIntoView` uses `nearest` + CSS `scroll-margin` rather than a rect check; don't "optimise" it into a visibility test `ST:106-121`.
11. **Slides hydration must derive the index from real `scrollLeft`** and jump to the active offset in a layout effect `SL:456-466`; the transform stand-in must be removed *before* the real scroll (WebKit counts transforms in scrollable overflow, so a jump under the shift lands short) `SSRS:36-44`.
12. **First/last slide:** fling lock, pull and zoom all gate on the shared navigation lock rather than index bounds — an edge swipe still locks then releases; don't special-case ends.
13. **Perf hygiene is contractual:** no forced layout reads inside the open commit (the `clientWidth` read cost ~46 ms @20×) `PERF:41-46`; no redundant ResizeObserver re-centre on first callback (re-centre only when geometry actually changed) `PERF:61-64`; batch `getComputedStyle` reads before writes in the morph `PERF:65-69`; `focus({preventScroll:true})` `PERF:70-75`. Rejected hypothesis: the universal `view-transition-name:none` selector is *not* the cost — don't remove it `PERF:50-54`.

## 6. Defects known at review time — do **not** port as intent

- SSR stamp never fires for `morphTo="closest" | "origin"` → trigger visible until hydration (the exact flash the stamp exists to prevent). Fix by stamping on `open && activeIndex === index` server-side `SSR:56-62`.
- `data-positioned` is set even when positioning bailed (late-registering Slides viewport), so consumer CSS reveals a track at offset 0 — the snap the attribute claims to prevent `SSR:85-89`.
- URL-sync guard using a render-scope `open` can `replaceState` a photo URL onto a closed viewer (latent, not reachable through current event ordering) `SSR:213-215`.
- SSR-open pre-hydration window: buttons dead, page scroll not locked, background triggers tabbable, and a swipe on the transform-shifted track reveals blank slots `SSR:249`.
- Firefox `scrollend` unreliability is a browser bug, but the *fix* (treat FF as scrollend-less) is behaviour to keep, not a workaround to skip `SL:563-576`.

## 7. Browser-specific workarounds: **skip the mechanism, keep the observable**

| Workaround | Cite | Observable to preserve |
|---|---|---|
| Firefox full-bleed capture inset: pad the Slide by 1 px on any axis flush within 0.5 px of the viewport, restore after capture | `use-view-transition-morph.ts:432,438,481-527` | Morph source/destination boxes are never edge-to-edge; no crop/clip artifact |
| Firefox: instant `replacePose` zoom reset before close capture | `use-view-transition-morph.ts:1108-1119` | A close while zoomed starts from the **fit** box |
| Firefox: set `animation.startTime` (not `currentTime`) to resolve play-pending synchronously | `vt-composited-morph.ts:905-932` | Morph plays from frame 0; no one-frame flash at intrinsic captured size, no skipped first 6–10 frames on a cold open |
| Android Blink: hold overlay mounted until `finished`; URL-bar outsets abort VT | `AB:4-20`, `ROOT:1096-1110` | Close chrome fades with the root snapshot; overlay gone only when the transition ends |
| Safari/WebKit: never give Content/Backdrop a `view-transition-name` | `ROOT:1101-1105`, `DOCV:369-372` | Only the photo is a named group; chrome crossfades with the page |
| Document-wide `view-transition-name:none` during a VT, morph target re-applies inline `!important` | `DOCV:347-354` | Unrelated page elements with their own VT names never paint over the viewer |
| iOS swallows ~100 ms of any accelerated animation on a fresh VT layer; presets get a "protected launch" wind-up (a=0.22, q=0.08) | `VTT:38-57,139-150` | Non-iOS web shows a short natural gather; iOS shows pure spring settle. **Port decision:** playing the full curve reproduces non-iOS; dropping the wind-up reproduces iOS-visible motion. Do not ship a hot-launch curve |
| `scroll-initial-target: nearest` for SSR initial scroll; disabled when the transform shift is on (else double-shift) | `SSRS:17-23,64-77` | Server-rendered open paints the active slide at offset 0 for arbitrary widths; both strategies must never compose |
| Constructor stylesheets / CSSOM, `<style href precedence>` React 19 gate, CSP hash story | `PR:69-77`, `RSH:4-18`, `SSR:45-70` | On a server-rendered open: correct first paint (hidden trigger, active slide), no inline-style dependency. React-18 fallbacks are not behaviour |
| React 18 → 200 identical `<style>` tags and structural-selector shift | `SSR:45-54` | Native: none. One document-level stylesheet |
| `prefetch` on first interaction only (idle prefetch would cost ~20 KB per visitor) | `lightbox-trigger.tsx:378-385` | Engines are warm by the time the second gesture happens; no load cost for non-users |
| `suspend`/yield: focus return deferred one frame when doc ≥2500 elements; double-rAF before capture on heavy docs | `ROOT:1128-1139`, `YLD:38-57` | Ordering of callbacks unchanged; only the focus paint moves |
| `isFirefox()` / `isAndroidBlinkSnapshotRoot()` detection itself (UA lies in Responsive Design Mode; GestureEvent, `window.chrome`, `mozInnerScreenX`) | `FF:15-27`, `AB:21-35` | Nothing — detection is not behaviour. Native has no equivalents |

## 8. SSR / first-paint contract (all of it is user-visible)

Server HTML for an open deep link must contain: `role="dialog"`, `aria-modal="true"`, the active slide correct, the active trigger hidden, per-item content only within `preload` (`default 1`, demo used 3 `SL:104-107,185`), thumbnail strip **without** `data-positioned`, and no entry transitions. `SSR:167-180`. The library-level pieces are `data-ssr-active`, `data-ssr-shift` (`--lightbox-ssr-index`, `--lightbox-ssr-shift-sign` default `-1`, `--lightbox-ssr-slide-gap` supplied by the consumer), retired in the post-hydration commit `SSRS:8-58`. Legacy consumers hand-roll: decide-once `container={null}`, a translate stand-in with hand-computed gap, double-rAF transition suppression, hide-until-`data-positioned` `SSR:122-144`. A layout-effect removal of the suppression would *restart* the fades (transitions start from the after-change style); the second rAF is what guarantees the first paint happened `SSR:126-130,177`. Native equivalents: set the initial scroll offset before the first frame (no `scroll-initial-target` needed), suppress entry animation for the first frame(s), and never let a shifted/offset frame reach the screen.

Backlog, **not implemented**: route-driven morphs (open via router navigation always fades; no origin element; browser VT auto-aborts after ~4 s; close direction is where the worst VT bugs live) `RDM:10-20,44-57`; library-owned `ssr` Portal mode, library-owned initial scroll, URL-controlled docs, `CriticalStyles`, SSR harness `SSR:120-160`. Do not implement these as if they existed.

## 9. Performance targets (native equivalents)

Open at 6× CPU: no task ≥50 ms; at 20×: ~64 ms median (54–77). Close: never a task >50 ms. Budget shape: ~140 elements mounted, ~55 ms script, ~50 ms style, ~25 ms paint, ~6–12 ms layout, ~9 ms composite `PERF:15-46`. Dev builds are 3–5× worse; ignore. Native targets: one commit per open, no synchronous layout in it, active slide + backdrop + close button first, defer thumbnails/off-screen slides, defer per-Zoom `getBoundingClientRect` until first zoom `PERF:82-99`.