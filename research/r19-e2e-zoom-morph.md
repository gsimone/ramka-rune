# ramka acceptance tests → Rust headless suite

All paths below are under `/Users/gsimone/Projects/ramka-rune/reference/ramka`.

## 1. Harness contract (every test depends on it)

- App fixture: `/examples/lightbox/photos-app` (`e2e/support/lightbox.ts:9`), 48 photos (`apps/docs/app/(docs)/examples/lightbox/photos-app/images.generated.ts:54-103`), item ids `photo-0…photo-47`, captions `July 1…28, 2024`, trigger `nth(i)` opens item `i` (`photos-app-view.tsx:38-44`). First item index 0; counter renders `"N of 48"` (`lightbox-chrome.tsx:610-614`).
- Projects (`playwright.config.ts:26-29,53-99`): desktop specs on `chromium`, `webkit`, `firefox` (all 1280×720 CSS px); mobile specs (`**/mobile/**`) on `android-chrome` (Pixel 7: 412×839 viewport, screen 412×915, DSF 2.625, touch) and `ios-safari` (iPhone 15: 393×659 viewport, screen 393×852, DSF 3, touch). `mobile/touch/**` is Chromium-only (`testIgnore` for ios-safari).
- Hardware override: all tests using `e2e/support/test.ts` report `navigator.hardwareConcurrency = 8` and `deviceMemory = 8` (`support/test.ts:20-32`) so `isLowEndDevice()` is false and morphs run. Rust suite default = “capable device” profile.
- Timeouts: per test 30 000 ms, per `expect` 10 000 ms, retries 0, CI workers 1 (`playwright.config.ts:38-46`).
- Helper semantics used as test oracles:
  - `morphSettled`: wait until `<html>` lacks `data-ramka-view-transition` (`support/lightbox.ts:20-22`).
  - `morphIdle(page, sinceIndex=0, graceMs=3000)`: poll phases every 50 ms; if any phase ≠ null appeared since `sinceIndex`, wait for `morphSettled`; else after 3 s call `morphSettled` anyway (`:38-51`).
  - `openLightbox(page, index=0)`: click trigger `index`, wait for `[data-ramka-content]` attached, `morphIdle` since current phase count; returns trigger locator (`:54-63`).
  - `activeZoom`: `[data-ramka-item][data-active] [data-ramka-zoom]` — must be scoped because neighbours are preloaded (preload 3) (`:65-74`).
  - `zoomTransform`: reads `DOMMatrix(getComputedStyle(zoomHost > child).transform)`; returns `{scale: m.a, x: m.e, y: m.f}`. The engine transforms the *wrapper*, never the `<img>` (`:78-91`).
  - `zoomSettled(timeout=5000)`: sample every 60 ms; “same” = |Δscale| < 0.001 AND |Δx| < 0.5 AND |Δy| < 0.5; returns after 3 consecutive same samples (`:102-121`).
  - `phaseDuration(phases, phase)`: `t(next sample with different phase) − t(first sample with phase)`; null if never/still running (`:213-218`).
  - `dragBy`: mouse move → down → move by delta in 12 steps → up (`:221-231`). `centreOf`: bbox centre (`:234-238`).
  - `touchDrag`: CDP touchStart at `from`, 14 touchMove steps each `from + delta*i/14`, 8 ms wait after each, touchEnd at `from+delta` with empty touchPoints (`:253-273`).
  - Phase recorder: MutationObserver on `<html>` attribute `data-ramka-view-transition`, pushes `{phase: value|null, at: performance.now()}` (`:143-157`). Composited recorder observes `data-ramka-vt-composited` (WAAPI) and `data-ramka-vt-composited-css` (WebKit) once each (`:164-201`).

## 2. `e2e/zoom.spec.ts` — desktop projects only

Each test: goto app, `openLightbox(page, 0)`, so 48-photo gallery, active index 0, scale 1.

1. **is bounded at rest** (`:20-25`): at initial open, `[data-ramka-zoom-out]` is disabled; `[data-ramka-zoom-in]` enabled; active zoom host has **no** `data-zoom`; transform scale = 1 within 0.005 (`toBeCloseTo(1,2)`); initial x/y not asserted (0).
2. **scales the active image and marks the state** (`:27-39`): click zoom-in → active zoom host gains `data-zoom=""`, `[data-ramka-content]` gains `data-zoomed=""`, zoom-out becomes enabled; settled scale **> 1.5** (app maxZoom 6, default step 2 → expected 2); computed `touch-action` on the zoom host = `none` while zoomed.
3. **pans a zoomed image with a drag** (`:41-61`): click zoom-in, assert settled scale > 1.5; mouse-drag from image centre by **(−140, 0) px in 12 steps**; settled `x < before.x − 20` (image follows the pointer left); settled scale within 0.05 of before (`toBeCloseTo(before.scale, 1)`) — pan must not change zoom.
4. **pans with the arrow keys instead of navigating while zoomed** (`:63-77`): click zoom-in, scale > 1.5; press `ArrowRight`; |Δx| **> 10 px** (library keyboard pan = 50 content px; at scale 2 ≈ 100 screen px); `[data-ramka-slides]` still has `data-active-index="0"` — arrow panned, did not navigate.
5. **resets when navigating to another slide** (`:79-95`): click zoom-in, assert `data-zoom` present; press `End`; slide track `data-active-index="47"` (last of 48); `[data-ramka-content]` no longer has `data-zoomed`; zoom-out disabled again; settled scale = 1 within 0.05 (`toBeCloseTo(1,1)`). Home/End are deliberately not swallowed by zoom (`use-content-keyboard.ts:175-181`). Comment records a 200 ms `visibility` delay hiding the thumbnail strip on zoom (`:86-88`) — the Rust suite must not rely on thumbnail clicks while zoomed.
6. **zooms toward the pointer on ctrl+wheel** (`:97-113`): pointer at **(box.x + 0.25·width, box.y + 0.5·height)**; physical Control down; `mouse.wheel(0, −400)`; Control up. Settled scale **> 1.1** (wheel factor = `min(1 + 400/100, 2) = 2` for one event, `gesture-math.ts:286-288`; `lightbox-zoom.tsx:116` sensitivity 100); settled `x > 0` — anchoring left of centre pushes the image right (focal-point zoom, not centre-anchored).

## 3. `e2e/morph.spec.ts` — all five projects

Sequence model: `<html>` carries `data-ramka-view-transition` = `"opening"` then absent, or `"closing"` then absent (`use-view-transition-morph.ts:949,1100`); phase duration default 360 ms (`vt-timing.ts:153`), comments call observed open duration ~380 ms (`support/lightbox.ts:11-18`). Tests require only >80 ms.

1. **animates the trigger into a modal dialog and settles** (`:25-49`): after open, phase sequence exactly `['opening', null]`; opening duration **> 80 ms**; `[data-ramka-content]` has `data-open=""`, `role="dialog"`, `aria-modal="true"`; **zero** elements matching `[style*="lightbox-morph"]` (view-transition-name `lightbox-morph`, `vt-constants.ts:8`, must not leak); `<html>` inline style matches `overflow: hidden` (scroll lock, `lightbox-root.tsx:783`).
2. **upgrades to the composited morph on this engine’s path** (`:51-69`): WebKit must record `data-ramka-vt-composited-css` and never `data-ramka-vt-composited`; Chromium/Firefox the reverse (`vt-composited-morph.ts:82,91`). After settle `<html>` no longer has the expected attribute (transient).
3. **falls back to the stock morph when the composited upgrade is off** (`:71-87`): navigate to `PHOTOS_APP?vtstock`, re-record; open still yields phases `['opening', null]`, composited-path log is exactly `[]`, `data-open=""` present. Proves the upgrade is optional, transition is not.
4. **reverses the morph on Escape and cleans up** (`:89-116`): open, press Escape, wait content detached, `morphSettled`; phases exactly `['opening', null, 'closing', null]`; closing duration >80 ms; `<html>` no longer matches `overflow: hidden`; no inline custom properties on `<html>` starting `--lightbox-morph` or `--lightbox-vt` (geometry/radius/timing vars cleared); the trigger that opened it is focused again (`document.activeElement === trigger`).
5. **skips the morph under prefers-reduced-motion but still opens** (`:118-133`): `emulateMedia({reducedMotion:'reduce'})`, reload, record; click first trigger; `data-open=""` appears; phase log is exactly `[]` (no View Transition started at all); Escape → content count 0; phase log still `[]`.
6. **morphs again on a second open** (`:135-148`): open index 0, Escape, wait detached + settled; open index 3; phases exactly `['opening', null, 'closing', null, 'opening', null]`; `data-open=""`; `[data-ramka-item][data-active]` has `data-index="3"` (re-open from another trigger, no stale morph target).

## 4. `e2e/mobile/morph.spec.ts` — Pixel 7 + iPhone 15

Uses `tap`, not `click`; waits `[data-ramka-content]` attached then `morphIdle` (3 s grace because Android Blink may defer the transition until URL-bar snapshot root settles, up to 1.5 s, `support/lightbox.ts:26-36`).

1. **morphs on tap and settles** (`:39-56`): open by tapping first trigger; phases `['opening', null]`; opening duration > 80 ms; `data-open=""`; `aria-modal="true"`; zero `[style*="lightbox-morph"]`.
2. **takes the composited path its platform is meant to take** (`:58-71`): same tap; iPhone 15 (WebKit) records only `data-ramka-vt-composited-css`; Pixel 7 (Chromium) records only `data-ramka-vt-composited`.
3. **reverses the morph and cleans up when closed** (`:73-93`): open by tap, record phase count; tap `[data-ramka-close]` (zoom buttons and thumbnails hidden below `md`); wait detached; `morphIdle` since old index; phases `['opening', null, 'closing', null]`; closing >80 ms; `<html>` no `overflow: hidden`; `[data-ramka-portal]` count 0 (overlay held mounted on Android until `finished`, then fully removed).
4. **skips the morph under prefers-reduced-motion but still opens** (`:95-103`): reduced-motion + reload; tap first trigger; `data-open=""`; phase log exactly `[]`. No close half in this test.

## 5. `e2e/mobile/touch/swipe.spec.ts` — android-chrome only

Touch origin = centre of active zoom ≈ **(206, y)** on the 412-wide Pixel.

1. **advances to the next slide** (`:17-26`): one `touchDrag` of **(−round(centre.x·1.6), 0)** ≈ **−330 px left, 14 steps, 8 ms apart** (≈80% viewport width, deliberately past the 50 % snap midpoint, not velocity-dependent); `[data-ramka-slides]` `data-active-index="1"`; counter text exactly `"2 of 48"`.
2. **goes back on a swipe the other way** (`:28-36`): first swipe −330 px → index 1; second `touchDrag` **(+330, 0)** px from the same coordinates → index `"0"` and `[data-ramka-slides]` `data-direction="backward"`.

## 6. `e2e/mobile/touch/pull-to-dismiss.spec.ts` — android-chrome only

Pull is touch-only (`pointerType === 'touch'`; no mouse can reach it). Library constants (`use-pull-to-dismiss.ts:24-37`): direction lock 6 px, dismiss distance **100 px** OR velocity **400 px/s** in the same direction, snap duration **270 ms** (0 under reduced motion), damping 1, settle 7.5, min scale **0.85**, 5 velocity samples. Vertical damped travel: `y = 120·(1−e^(−|Δy|/120))`, ceiling 120 px; progress `min(|Δy|/100, 1)`; scale `1 − 0.15·progress` (`pull-math.ts:12-64`).

1. **dismisses on a long downward pull** (`:19-28`): open at index 0; touch-drag from active-image centre by **(0, +320) px**, 14 steps × 8 ms; content becomes detached; `morphSettled`; `<html>` no `overflow: hidden`. 320 ≥ 100 threshold; visual translation saturates at ≈111.6 px, progress 1, scale 0.85 before close.
2. **snaps back when the pull is too short to dismiss** (`:30-44`): drag **(0, +60) px**; content still `data-open=""`; no `data-pull-dismissing`; `data-pull-snapping` must become null within a 5 000 ms `toPass` poll. 60 < 100 distance; damped y ≈ 47.2 px, scale ≈ 0.91; release velocity must be read as < 400 px/s for this 14-step/8 ms gesture (the one timing-sensitive assertion). Snap-back must complete in 270 ms and clear the transient marker.
3. **does not start a pull while the carousel is being swiped** (`:46-60`): drag **(−round(centre.x·1.6), +40)** ≈ **(−330, +40) px**; content still `data-open=""`; slides `data-active-index` ≠ `"0"` (swipe advanced; fling may carry further); no `data-pull-dismissing`. Direction lock resolves horizontal on the first dominant-x move (|dx| > |dy|, `pull-math.ts:84-89`), so pull aborts and native swipe owns the gesture; vertical noise of 40 px over the whole gesture must not win.

## 7. Native-equivalence flags

- **View Transitions** (`data-ramka-view-transition` phases, composited CSS-vs-WAAPI attributes): no native analogue. Reproduce the *observable* lifecycle — opening state set at start/first frame, cleared exactly when the morph finishes; closing state likewise; default 360 ms; no phase events under reduced motion (transition skipped entirely, dialog appears instantly); morph group name never persists; all `--lightbox-morph*`/`--lightbox-vt*` animation state cleared on settle.
- **Composited-path tests** are engine-specific; in Rust collapse to one animation backend, but keep an assertion that the “stock/fallback” path is only used when explicitly disabled, and that the fast path is removed after settling.
- **CSS scroll-snap** becomes distance-based paging: a leftward finger travel > 50 % of scrollport width (330 px of 412) selects the next item; direction flips sign; `data-direction` reports `forward`/`backward`.
- **`touch-action: none`** while zoomed → the zoomed gesture recognizer must capture pans so the carousel cannot scroll under the image (assert no slide change during zoom pans).
- **Scroll lock** = document scroll disabled with `overflow: hidden` on the root only while the dialog is mounted; restored after close/pull-dismiss, including when the overlay is held mounted through the close animation.
- **Synthetic touch stream** (CDP, 14 moves, 8 ms) is the input model the Rust tests should replay: one touch point, per-frame moves; pull requires `pointerType == touch` and a non-interactive hit target; keyboard focus return and Escape are part of the same close path.