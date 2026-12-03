# Acceptance tests — behavioural spec

## Harness contract (must exist in the Rust port to run these tests)

| Fact | Cite |
|---|---|
| All specs except `low-end-device` run with `navigator.hardwareConcurrency = 8`, `navigator.deviceMemory = 8` injected before navigation (configurable, so specs may override) — i.e. the morph path is enabled by default | support/test.ts:20-32 |
| CI runners report <4 cores and are therefore classified low-end by the library (`isLowEndDevice()` reads only those two hints) | support/test.ts:8-13 |
| Gallery under test: `PHOTOS_APP = /examples/lightbox/photos-app`, 48 photos, `loop` enabled | support/lightbox.ts:9; carousel.spec.ts:55-56, 66 |
| `morphSettled` = `<html>` has no `data-ramka-view-transition` attribute | support/lightbox.ts:20-22 |
| `morphIdle(grace=3000ms)`: poll every 50 ms for a non-null phase in the log; if one appears wait `morphSettled`; else after grace just `morphSettled` | support/lightbox.ts:38-51 |
| `openLightbox(index=0)`: click `[data-ramka-trigger]` nth(index), wait for `[data-ramka-content]` **attached**, then `morphIdle` | support/lightbox.ts:54-63 |
| `data-open` appears ≈30 ms after commit; the morph keeps running ≈380 ms after that | support/lightbox.ts:15-18 |
| `opening` phase attribute is set and removed within ≈400 ms | support/lightbox.ts:139 |
| Android Blink defers the transition up to 1.5 s (URL-bar settle) | support/lightbox.ts:29-31 |
| `zoomSettled(timeout=5000ms)`: sample the transform every 60 ms; "stable" = |Δscale|<0.001 **and** |Δx|<0.5 px **and** |Δy|<0.5 px vs previous sample; return after **3 consecutive** stable samples (one sample can land inside a spring tail) | support/lightbox.ts:102-121 |
| Zoom transform is read from `[data-ramka-item][data-active] [data-ramka-zoom] > *` computed matrix: `scale = m.a`, `x = m.e`, `y = m.f`; the engine transforms that wrapper, never the `<img>` | support/lightbox.ts:84-91 |
| Several zoom hosts are mounted at once (Slides preloads neighbours) — already true at rest | support/lightbox.ts:66-71 |
| Morph phases recorded by a `MutationObserver` on `<html>` `data-ramka-view-transition`, each entry `{phase: value|null, at: performance.now()}`; a phase *starts* when the attribute is set to its name and *ends* when the value becomes anything else; `phaseDuration` = first entry with a different value minus start; `null` if never ran or still running | support/lightbox.ts:143-161, 212-218 |
| Composited-path markers, transient for the morph duration: `data-ramka-vt-composited` (WAAPI, all engines but WebKit), `data-ramka-vt-composited-css` (WebKit) | support/lightbox.ts:163-197 |
| `dragBy`: mouse move→down→move with **12 intermediate steps**→up | support/lightbox.ts:221-231 |
| `touchDrag`: CDP `touchStart`, then **14** `touchMove` events, **8 ms** apart, then `touchEnd` with empty touchPoints; each move a separate frame (back-to-back collapses into one frame = teleport, not drag) | support/lightbox.ts:253-273 |
| `centreOf`: boundingBox centre | support/lightbox.ts:234-238 |

DOM contract these tests bind to: `[data-ramka-slides]` with `data-active-index`, `data-direction`; `[data-ramka-counter]` text `"<i+1> of 48"`; `[data-ramka-slide]` (48 boxes) and `[data-ramka-item]` (windowed) with `data-index`, `data-active`, `inert`; `[data-ramka-thumbnail-strip]`, `[data-ramka-thumbnail-strip-track]`, `[role="tab"]` with `data-active`; `[data-ramka-content]` with `data-open` (valueless) and `data-zoomed`; `[data-ramka-trigger]`; `[data-ramka-portal]` with `dir`; `[data-ramka-zoom]`, `[data-ramka-zoom-in]`.

---

## carousel.spec.ts (`test.describe('carousel')`, beforeEach: goto PHOTOS_APP + `openLightbox(page, 0)` :9-13)

| # | Assertion | Cite |
|---|---|---|
| C1 | At rest `data-active-index="0"` and counter reads exactly `1 of 48` | :19-20 |
| C2 | `ArrowRight` → `data-active-index="1"`, `data-direction="forward"`, counter `2 of 48` | :22-25 |
| C3 | `ArrowLeft` → `data-active-index="0"`, `data-direction="backward"`, counter `1 of 48` | :27-30 |
| C4 | Horizontal wheel: move pointer to the centre of the **active slide's** zoom host, `wheel(deltaX=1000, deltaY=0)` → `data-active-index="1"`, counter `2 of 48`. 1000 px is chosen to be comfortably past the snap midpoint (a delta that barely clears it is engine-rounding dependent). Skipped on WebKit (Playwright segfault) | :33-53 |
| C5 | Horizontal wheel is a *scroll* gesture on a native scroll-snap scroller, not a pointer drag; the library maps scroll offset → index and detects a fling | :40-46 |
| C6 | Loop backward: from index 0, `ArrowLeft` → `data-active-index="47"`, counter `48 of 48` | :55-60 |
| C7 | Exactly **48** `[data-ramka-slide]` boxes exist (all boxes must exist or scroll length/snap positions are wrong) | :62-66 |
| C8 | `0 < count([data-ramka-item]) < 48` — items are windowed around the active index | :68-70 |
| C9 | Exactly **1** `[data-ramka-item][data-active]`, and its `data-index="0"` | :72-74 |
| C10 | First non-active `[data-ramka-item]` carries `inert`; the active item does **not** carry `inert` | :77-81 |
| C11 | Real-window resize, `full-width slides`: PHOTOS_APP opened at index **20**, window **1280×800**; resize sequence **1180×800 → 1060×700 → 940×600 → 1060×700 → 1280×800**, 150 ms dwell each → still `data-active-index="20"` | :94-97, 113-118, 130-141 |
| C12 | Real-window resize, `aspect-fit slides`: `/` opened at index **9**, same viewport, same resize sequence → still `data-active-index="9"` | :96, 130-141 |
| C13 | During either resize the `data-active-index` attribute must **never mutate**: a `MutationObserver` log of all intermediate values must equal `[]` (no re-index churn, not even a transient) | :120-127, 142-144 |
| C14 | Resize test requires Chromium/CDP `Browser.setWindowBounds` on a real window (`viewport: null`, `deviceScaleFactor: undefined`); emulated `setViewportSize` is insufficient because the browser's own re-centring `scroll`/`scrollend` must reach the scroller **before** its ResizeObserver runs | :84-92, 102-112 |

Failure semantics for C11-C13: any transition of active index during relayout breaks them; the landing-page slides are height-derived (aspect-fit with neighbours peeking), so a height change moves every offset.

---

## rtl.spec.ts

App: `RTL_APP = /examples/lightbox/photos-app-rtl`, docs `RTL_DOCS = /docs/lightbox/rtl` (:16-17). `scrollLeft` is read straight off `[data-ramka-slides]` (:22-27). Premise (:8-13): an RTL scroller reports `scrollLeft = 0` at its **inline-start (right)** edge and runs **negative** down to `-(scrollWidth − clientWidth)`.

### `describe('rtl')` — beforeEach: goto RTL_APP + `openLightbox(page, 0)` (:29-33)

| # | Assertion | Cite |
|---|---|---|
| R1 | Computed `direction` of `[data-ramka-slides]` is `rtl` | :35-44 |
| R2 | At rest index 0, counter `1 of 48` | :50-51 |
| R3 | `ArrowLeft` → index **1**, `data-direction="forward"`, counter `2 of 48` (arrows are physically mirrored: left = forward in RTL) | :53-58 |
| R4 | `ArrowRight` → index **0**, `data-direction="backward"`, counter `1 of 48` | :60-63 |
| R5 | Slide 0 sits at `scrollLeft === 0` exactly | :71 |
| R6 | After one forward step (index 1) `scrollLeft < 0` | :73-77 |
| R7 | After a second forward step (index 2) `scrollLeft < scrollLeft@1`, and `|scrollLeft@2| ≈ 2·|scrollLeft@1|` within 0.5 px (uniform full-bleed slides: each step = one viewport width) | :79-85 |
| R8 | Two `ArrowLeft` → index **2** with `scrollLeft < 0`; `Home` → index **0** and `scrollLeft === 0` **exactly** (clamp must land on the edge, not "close to") | :88-99 |
| R9 | For indices 1,2,3,4 reached by `ArrowLeft`: |centre(active item) − centre(viewport)| < **2 px** every time (sub-pixel snap rounding tolerance; active item is what the user sees) | :101-124 |
| R10 | Thumbnail strip, if mounted (skip when `count == 0`): `translateX` (DOMMatrix `.e`) of `[data-ramka-thumbnail-strip-track]` ≈ 0 (tol 0.5 px) at index 0 | :126-139 |
| R11 | After `ArrowLeft` → index 1 **and 600 ms wait (the scrub duration)**, track `translateX > 0` — in RTL the track pulls the active thumb to the midline by translating **positively** (opposite sign from LTR) | :141-148 |
| R12 | Same moment: centre of `[role="tab"][data-active]` ≈ centre of `[data-ramka-thumbnail-strip]` within 0.5 px (catches correct sign with wrong midline padding) | :154-166 |

### `describe('rtl morph')` (:183-232)

| # | Assertion | Cite |
|---|---|---|
| R13 | During the **open** morph (click `[data-ramka-trigger]` nth(**3**)), the live `::view-transition-old(lightbox-morph)` pseudo has used `left === "0px"`; a live snapshot is detected by `getComputedStyle(html,'::view-transition-old(lightbox-morph)').width` ending in `px` (initial value is `auto`), polled until a **5000 ms** deadline; must be non-null | :193-223 |
| R14 | During the **close** morph (`Escape`), same probe: `left === "0px"` | :228-230 |
| R15 | Pre-fix regression values (what must NOT happen): `left ≈ +739 px` on open, `≈ −739 px` on close — the trigger↔destination width difference | :217-218 |

Observable rule for a native port: the morph snapshot's box must be anchored at the group's **physical top-left** in both directions. The browser bug: the composited morph sets the snapshots' captured intrinsic size (replacing `width/height:100%`) against UA `inset:0`; a definite size + `inset:0` is over-constrained, and CSS drops one inset according to the containing block's `direction` — under `rtl` the snapshot anchored to the **right** edge while counter-transforms still assumed left. Native equivalent: explicit left-anchored rect, direction-independent.

### `describe('rtl zoom')` (:241-302) — helper: goto app, `openLightbox(0)`, click `[data-ramka-zoom-in]`, `zoomSettled`; expects `scale > 1.5` after zoom-in (:243-253)

| # | Assertion | Cite |
|---|---|---|
| R16 | `ArrowRight` while zoomed (scale>1.5): |Δx| > **10 px** in **both** LTR (PHOTOS_APP) and RTL (RTL_APP); `sign(Δx_rtl) === sign(Δx_ltr)`; `Δx_rtl ≈ Δx_ltr` within 0.5 px — panning is physical, never mirrored | :255-264 |
| R17 | After that arrow, the carousel did **not** navigate: `data-active-index="0"` | :266-267 |
| R18 | Scale is preserved by the pan: `rtl.scale ≈ rtl.before.scale` within 0.05 | :268 |
| R19 | `ArrowLeft` while zoomed in RTL (the key that *advances* an RTL gallery) still pans: |Δx| > **10 px**, index stays `"0"` | :271-286 |
| R20 | `End` is **not** swallowed by the zoom layer: → `data-active-index="47"`, `[data-ramka-content]` no longer has `data-zoomed`, scale ≈ 1 (within 0.05) — navigating releases zoom | :288-301 |

Zoom arrow routing rule: horizontal arrows pan when zoomed (`scale > 1` branch); non-arrow navigation keys (`Home`/`End`, per R8/R20) still navigate and reset zoom.

### `describe('rtl thumbnail selection')` (:309-330)

| # | Assertion | Cite |
|---|---|---|
| R21 | Clicking `[role="tab"]` nth(**5**) → `data-active-index="5"`, `[data-ramka-item][data-active]` has `data-index="5"`, `tabs.nth(5)` has `data-active=""`. Index 5 is chosen so an off-by-mirror lands on another existing thumb instead of clamping to an edge and passing accidentally. Skips if no tabs | :310-329 |

### `describe('rtl imperative api')` (:343-389) — LTR docs page, RTL viewer

| # | Assertion | Cite |
|---|---|---|
| R22 | Clicking the Hebrew button `פתיחת הגלריה` on the LTR docs page opens a visible `[data-ramka-slides]`; computed direction: `<html>` = `ltr`, viewer = `rtl` — the `dir` prop crossed the portal boundary | :350-367 |
| R23 | `[data-ramka-portal]` has attribute `dir="rtl"` | :368 |
| R24 | `open(0)` → index `"0"`, `scrollLeft === 0` (first photo at inline-start edge) | :371-372 |
| R25 | `goTo(3)` (button `[data-rtl-goto="3"]`) → index `"3"`, `scrollLeft < 0`, active item `data-index="3"` | :376-379 |
| R26 | `goTo(0)` → index `"0"`, `scrollLeft === 0` | :381-383 |
| R27 | Zero console messages of type warning/error containing `[ramka]` — the dev-time `dir`-prop vs CSS-direction mismatch warning must stay silent when the two agree | :345-348, 385-388 |

Indices never mirror: `open`/`goTo` take indices, so index → same photo in either direction.

---

## low-end-device.spec.ts (imports Playwright `test` directly, no hardware normalisation :1)

| # | Assertion | Cite |
|---|---|---|
| L1 | With `hardwareConcurrency = 2`, `deviceMemory = 1`: clicking `[data-ramka-trigger]` first → `[data-ramka-content]` gets `data-open=""` (lightbox still opens) | :19-27 |
| L2 | No View Transition is started: recorded morph phases equal `[]` (nothing ever published on `<html>`) | :29-30 |
| L3 | `Escape` on the low-end path still tears down cleanly: `[data-ramka-content]` count becomes **0** | :34-35 |
| L4 | Phases still equal `[]` after close; `<html>` `style` does **not** match `/overflow:\s*hidden/` (scroll-lock released) | :36-37 |
| L5 | With `hardwareConcurrency = 8`, `deviceMemory = 8` (both "just above"): click trigger, content attaches, and within **5000 ms** the phase log maps to exactly `['opening', null]` — one opening phase, then cleared | :43-55 |

Gate semantics observable from these two points only: (≤2 cores, ≤1 GB) ⇒ morph skipped; (8, 8) ⇒ morph runs. Combined with support/test.ts:8-13 (<4 cores on CI ⇒ classified low-end), the concurrency threshold lies in `(2, 8)` and is `≤ 4`; the memory threshold is `≤ 8` and `> 1`. The precise constants are not pinned by these tests.

---

## Browser-specific items needing native equivalents

1. **Native scroll-snap scroller** (carousel.spec.ts:40-46): the track is a real CSS scroller; wheel/trackpad produces scroll offsets that the library maps to an index, with fling detection. Native port must reproduce: one viewport-width per index (R7), snapping to exact edges (R8 `scrollLeft===0` exactly), scroll-position → index mapping with midpoint rounding, and a fling threshold. Emitted observable: `data-active-index` changes once per gesture; C4 shows a 1000 px horizontal delta on one viewport yields exactly +1 index.
2. **View Transitions pseudo tree** (rtl.spec.ts:171-231): snapshots exist only mid-transition, are not in DOM or screenshots. Native port must expose the equivalent of a transient `<html>` phase attribute (`data-ramka-view-transition` = `opening`/`closing`) lasting ~400 ms (support/lightbox.ts:139) and left-anchored morph geometry (R13-R15).
3. **RTL `scrollLeft` sign convention** (rtl.spec.ts:8-13): 0 at right edge, negative leftwards. Native scroll model must adopt this, or the port's equivalent must be tested against the same observable (index→physical offset monotone negative, exact 0 at index 0).
4. **`inert`** (carousel.spec.ts:77-81): inactive slides must be skipped by tab order; native port needs a focus-skip flag with identical semantics (only one focusable slide at a time).
5. **Window resize** (carousel.spec.ts:84-144): relayout must preserve index with **zero** attribute mutations, and the re-centring must complete before any resize handler re-derives offsets — i.e. recompute snap geometry only after relayout settles, and clamp/re-scroll without emitting an index change.
6. **`deviceMemory`/`hardwareConcurrency` gate** (low-end-device.spec.ts): native equivalent must read two capability hints with the same thresholds and take the no-morph path (no transition published, no scroll-lock leak).
7. **`MutationObserver` timing** (support/lightbox.ts:143-157): phase attribute must be a single attribute whose value transitions `opening` → (null) monotonically, and `data-active-index` must be written only on real index changes (C13 asserts zero writes during resize).
8. **Physical-pan invariance under RTL** (R16-R19): arrow panning must not consult writing direction; navigation mirroring lives in a separate branch keyed on zoom state.