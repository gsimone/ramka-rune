# ramka — Keyboard, Focus, A11y & Chrome Buttons: Exact Behaviour Spec

All citations relative to `packages/ramka/src/lightbox/` unless absolute.

## 1. Keyboard ownership model

**Single authority:** `Lightbox.Content` owns all keys while focus is inside the dialog. The handler is attached to the Content `<div>` via `onKeyDown` (`lightbox-content.tsx:389`), built by `useContentKeyboard` (`lightbox-content.tsx:281-293` → `use-content-keyboard.ts:36`). There is **no document-level key listener** for navigation; the only global keydown listener is `Control`-key tracking for the zoom engine (`use-zoom-gestures.ts:898-918`).

Consumer `onKeyDown` is chained **before** the internal handler and both run (`render/merge-props.ts:77-90`, merged at `lightbox-content.tsx:397`), so a consumer may call `preventDefault()` to suppress internal handling (guard at `use-content-keyboard.ts:61`).

### Guard preamble — evaluated in this exact order (`use-content-keyboard.ts:50-93`)

1. `if (!mounted) return;` — parked `keepMounted` content ignores keys (`:52`).
2. `if (el && target && !el.contains(target)) return;` — keys whose DOM target lives outside this host (React-portaled menus/dialogs re-bubble through the React tree) are ignored (`:54-56`).
3. `if (event.defaultPrevented) return;` — a descendant (Slides viewport, ThumbnailGroup tablist) already handled it; no double-navigation (`:61`).
4. **Escape** → `preventDefault()`, `setOpen(false, { focusVisible: true })`, return (`:66-71`). Handled *before* the typing-surface and modifier checks, so Escape inside a text field still closes.
5. **Typing surfaces**: if `target.isContentEditable` or `target.closest('input, textarea, select, [contenteditable]:not([contenteditable="false"])')` → return (no preventDefault). All keys except Escape are ignored (`:76-83`).
6. **Modifiers**: `if (event.metaKey || event.ctrlKey || event.altKey) return;` — nothing handled, nothing prevented, so browser page-zoom (⌘/Ctrl `+ - 0`) and Alt/⌘ arrow navigation keep working (`:93`).
7. Zoom keys, then gallery-nav keys (below).

### State used

- `stage = stageElementRef.current` (Stage element or `null`).
- `focusOutsideStage = !!stage && !!target && target !== el && !stage.contains(target)` (`:99-101`). When no Stage is mounted this is always `false` → Content is the stage.
- `zoomCtl = activeZoomRef.current` — published by the **active** slide's zoom engine; `null` when `Lightbox.Zoom` isn't mounted or its chunk hasn't loaded (`lightbox-zoom-runtime.tsx:403-423`).
- `isScrollingRef = navigationLockedRef` — true while a user scroll/fling of `Lightbox.Slides` is in flight (`lightbox-root.tsx:467`).

## 2. Key table

| Key(s) | Condition | Effect |
|---|---|---|
| `Escape` | always (even zoomed, even in inputs, even outside Stage) | preventDefault; close with `focusVisible: true` (`:66-71`) |
| `+`, `=` | unmodified | preventDefault; if scrolling → no-op; if `zoomCtl && !focusOutsideStage` → `zoomIn()` (`:109-122`) |
| `-`, `_` | unmodified | same → `zoomOut()` |
| `0` | unmodified | same → `reset()` |
| `Arrow*` | `getZoom() > 1` **and** `zoomCtl` **and** not `focusOutsideStage` | preventDefault; **pan** (see §3) (`:137-162`) |
| `Arrow*` | otherwise, inside Stage (or Stage absent), `itemCount > 0` | preventDefault only if index actually changes; `navigate(next,'keyboard')` (`:164-188`) |
| `Home` | same as above | navigate to `0` — **not** intercepted by the zoomed branch (only arrows pan) |
| `End` | same as above | navigate to `itemCount-1` |
| `Tab` / `Shift+Tab` | native | browser order among tabbables; focus guards redirect past the edges (§5) |
| `Space` / `Enter` | not handled by Content | native activation of the focused button (Close/Next/Previous/ZoomIn/ZoomOut) |
| any key with ⌘/Ctrl/Alt | — | ignored entirely |

Notes:
- Zoom keys `preventDefault()` **unconditionally** even when `zoomCtl` is null, focus is outside Stage, or a scroll is in flight (`:113` then early `return` at `:116`) — the key is swallowed but does nothing.
- `Arrow`/`Home`/`End` with `focusOutsideStage` → early `return` with **no** preventDefault, so a sidebar's own arrow handling works (`:129-131`; test `lightbox.test.tsx:981-1006`).
- Keyboard remains active during the close animation (`mounted` is still true, `open` false) — only unmount stops it.

### Navigation math (`use-content-keyboard.ts:166-188`, `lightbox-direction.ts:68-81`)

```
delta(key, dir):
  ArrowRight: dir==='rtl' ? -1 : +1
  ArrowLeft:  dir==='rtl' ? +1 : -1
  ArrowDown:  +1
  ArrowUp:    -1
  else:        0

next = loop ? (activeIndex + delta + itemCount) mod itemCount
            : clamp(activeIndex + delta, 0, itemCount - 1)
Home → 0 ; End → itemCount-1   (never wrapped)
if (next !== null && next !== activeIndex) { preventDefault(); navigate(next,'keyboard') }
```
- At a non-loop boundary the index doesn't change → **no preventDefault, no navigate** (key falls through to the browser; test `:923-927`).
- `itemCount === 0` → early `return` before any nav math (`:164`).
- Direction (`forward`/`backward`) is derived from the index delta in Root (`lightbox-root.tsx:455-458`) and published as `data-direction`.
- `navigate` routes through a mounted `Lightbox.ThumbnailStrip` scrub if present, else `setActiveIndex` (`lightbox-root.tsx:928-935`).
- While `navigationLockedRef` is true, `setActiveIndex` **drops** (`returns`, not queues) requests whose source is `keyboard` / `thumbnail` / `button` (`lightbox-root.tsx:476-478`). Observable: arrow presses during a swipe/fling do nothing.
- RTL: `Lightbox.Portal` copies Root's `dir` onto the portal host so RTL survives the portal boundary (`lightbox-portal.tsx:127-131`). Only horizontal arrows mirror; `Home`/`End` and vertical arrows do not (`lightbox-direction.ts:63-81`).

### Slides movement on keyboard nav (observable)

Instant, not animated: `scrollToIndex` writes `scrollLeft` synchronously after temporarily setting `scrollSnapType: 'none'`, restoring `'x mandatory'` on the next rAF (`lightbox-slides.tsx:362-411`, `:166`). Skipped when the inline distance is `< 1px` (`:371-373`). Scroll behaviour is `auto` — no smooth scrolling ever (`:832`).

## 3. Zoom keyboard semantics

Defaults (`lightbox-zoom.tsx:113-118`): `minZoom = 1`, `maxZoom` auto from image natural size, fallback `4`; `zoomStep = 2`; `wheelSensitivity = 100`; `keyboardPanDistance = 50` (content px); `doubleClickDelay = 300`.

- `zoomIn()`: `target = z * zoomStep`, except `if (z < 1 && target > 1) target = 1`; clamped to `[min,max]`; animated (`zoom-session.ts:427-432`).
- `zoomOut()`: `target = z / zoomStep`, except `if (z > 1 && target < 1) target = 1` (`:434-439`).
- `reset()`: pose `{zoom: minZoom, offsetX: 0, offsetY: 0}`, animated (`:441-452`).
- Discrete zoom animation: **300 ms**, default easing `ease-in-out`, played as matrix keyframes so the focal point stays stable (`lightbox-zoom-runtime.tsx:37`, `pose-controller.ts:445-481`). Interrupting a step carries live zoom velocity into a re-baked path (no easing restart) (`zoom-session.ts:250-286`).
- Reduced motion → duration 0 (instant) (`pose-controller.ts:445-447`).

### Arrow pan (`use-content-keyboard.ts:143-161` → `zoom-session.ts:592-605`)

```
d = keyboardPanDistance (50)
ArrowRight: panBy(+d, 0)   ArrowLeft: panBy(-d, 0)
ArrowDown:  panBy(0, +d)   ArrowUp:  panBy(0, -d)
```
- Physical, **not** RTL-mirrored (direct manipulation of a 2D surface) (`:133-136`).
- Step is in **content px**; screen travel = `d * zoom`. Offsets store content-space values, and `changeOffsets` *subtracts* the delta, so `ArrowRight` **decreases** `offsetX` (`zoom-session.ts:231-232`).
- `panStep` returns early (key already preventDefaulted, nothing moves) if a discrete zoom animation is in flight (`:595`).
- Animated path (not reduced motion): velocity impulse `v = -(d*λ + sign(d)*STOP)` with `λ = KEYBOARD_PAN_FRICTION = 5`, `STOP = PAN_PHYSICS_STOP_SPEED = 12` (`zoom-session.ts:602-604`, `gesture-math.ts:566,579,1014`); spring `{stiffness: 480, damping: 44}` for edge settle (`gesture-math.ts:590-593`). Coast travel `= (v0 - stop)/λ = d` exactly; duration `t = ln(v0/stop)/λ = ln((50*5+12)/12)/5 ≈ 617 ms` (test allows 350–750 ms, `lightbox.test.tsx:6164-6171`). Physics baked at a fixed 60 Hz step into ≤64 WAAPI keyframes with linear easing between samples (`gesture-math.ts:654-668`).
- Pressing into the pan edge gets the same spring settle as a flick; key-repeat retargets the coast from the live pose → hold-to-glide, not notchy (`zoom-session.ts:579-590`).
- Reduced motion: `changeOffsets(dx,dy)` — instant hard-clamped step (`:596-599`; docs `lightbox.test.tsx:6210`).
- Axis with no overflow is ignored (`changeOffsets` early return when neither axis overflows, `:230`).

**Edge cases:** because `getLiveZoom()` returns the controller's *committed target* pose (`zoom-session.ts:705`, `pose-controller.ts:174-180`): during a zoom-**in** animation the zoom is already `>1`, so arrows are consumed but `panStep` bails (no motion). During a zoom-**out** to 1× the pose is already 1, so arrows **navigate** while the zoom-out animation is still playing. `Home`/`End` always navigate even when zoomed (zoom resets on index change: `lightbox-zoom-runtime.tsx:285-289`). Escape always closes; zoom state is discarded when the slide/chunk remounts.

Chrome attributes: `data-zoomed` set/removed on the **dialog element**, plus `--lightbox-zoom-progress` = `clamp((scale-min)/(min(max, min+1)-min), 0, 1)` (full at +1×), held `true` through a discrete zoom-out until finish (`zoom-chrome.ts:24-98`, `lightbox-data-attributes.ts:60-68`).

## 4. Focus management

**Initial focus** — layout effect when `mounted && !preparing` (i.e. at reveal, after the VT pre-mount): `contentRef.current.focus({ preventScroll: true })` (`lightbox-content.tsx:173-177`). Content is `tabIndex = -1` while present (`:392`). So on open, `document.activeElement` is the dialog element itself.

**Focus guards** — two `<span tabIndex={0} data-focus-guard>` elements surrounding the dialog, not rendered when parked (`:408-410, 441-443`), style `position:fixed; 1×1; inset-inline-start:0; clip:rect(0,0,0,0)` (`:83-94`). No `aria-hidden` on them (deliberate, `:402-407`).
- before-guard `onFocus` → focus the **last** tabbable, else the Content element (`:325-331`).
- after-guard `onFocus` → focus the **first** tabbable, else Content (`:333-339`).

**Tabbable query** (`:39-76`):
```
selector = a[href], area[href], input:not([disabled]):not([type=hidden]),
           select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])
filter: !hasAttribute('data-focus-guard') && el.tabIndex >= 0 && canTakeFocus(el)
canTakeFocus: !matches(':disabled') && !closest('[inert]')
              && checkVisibility({visibilityProperty:true, checkVisibilityCSS:true})
              (fallback: computed visibility not hidden/collapse; no ancestor display:none)
```
Excluding `tabIndex < 0` filters roving-tabindex thumbnails (`:71-73`).

**Focus containment** (`:209-228`): on `focusout` of the Content element, if `open` is false → ignore. If `relatedTarget` is inside Content → ignore. If `relatedTarget` is a real element outside Content (e.g. a portaled menu) → ignore (its own Escape handler must win). Only if focus goes to `null`/`<body>`/`<html>` (`isStrandedFocus`, `:79-81`), a microtask re-checks `open`, then that `document.activeElement` is still outside/stranded → `el.focus({ preventScroll: true })`. This recovers focus ejected when a slide becomes `inert`.

**Inertness:** inactive `Lightbox.Item`s get `aria-hidden` + `inert` (`lightbox-item.tsx:540-541`), so their content is neither tabbable nor clickable. `Slides` itself is **not** a tab stop (no `tabIndex`) — Content owns arrows (`lightbox-slides.tsx:810-819`). `Zoom`'s surface is never focusable (`use-zoom-gestures.ts:920-927`).

**Return focus on close** (Root):
- Escape/Close-button-keyboard → `focusVisible: true`; pointer closes → `focusVisible: false`; programmatic → omitted (`lightbox-context.tsx:30-46`, `use-content-keyboard.ts:69`, `lightbox-close.tsx:30`, `lightbox-backdrop.tsx:103`, `lightbox-content.tsx:316`).
- Hint stored at `setOpen(false, …)` (`lightbox-root.tsx:1183`), consumed once by `focusReturnTarget` (`:667-695`): resolve the trigger for the close item id; if unmounted, fall back to the opening trigger; then `el.focus({ preventScroll: true, focusVisible: hint })` (non-standard option; browsers without it fall back to their heuristic).
- Timing: after the exit animation settles (`runAfterAnimations`, `:1243-1249`) or on VT close complete (`:1121-1143`); on heavy documents the focus is deferred one `requestAnimationFrame` (`:1135-1138`).
- Pull-to-dismiss closes with `focusVisible: false` (`lightbox-content.tsx:244`).

## 5. Roles / ARIA per part

| Part | Attributes |
|---|---|
| Content | `role="dialog"`, `id="{baseId}-content"`, `aria-modal="true"` (omitted when parked), `aria-hidden` + `inert` + `visibility:hidden` + `pointer-events:none` when parked, `tabIndex=-1`, `data-ramka-content`, `data-open`/`data-closed` (`lightbox-content.tsx:349-398`) |
| Content (dev) | warns if no `aria-label`/`aria-labelledby` (trimmed, non-empty) while mounted & not parked (`:183-197`) |
| Portal host | `data-ramka-portal`, inherited `dir`, VT CSS vars `--lightbox-vt-duration/-easing/-root-easing` (`lightbox-portal.tsx:102-133`) |
| Backdrop | `aria-hidden="true"`, `data-ramka-backdrop`, `data-open`/`data-closed`, closable (`lightbox-backdrop.tsx:113-128`) |
| Close | `<button type="button">`, `data-ramka-close`, **no default `aria-label`** (`lightbox-close.tsx:38-51`) |
| Previous | `<button type="button">`, `data-ramka-previous`, `disabled`, `data-disabled` when `!loop && activeIndex <= 0` (`lightbox-previous.tsx:32,50-56`) |
| Next | same, `disabled` when `!loop && activeIndex >= itemCount-1` (`lightbox-next.tsx:32`) |
| Counter | `<div data-ramka-counter aria-live="polite" aria-atomic="true">` (`lightbox-counter.tsx:54-62`) |
| Caption | `<div data-ramka-caption aria-live="polite" aria-atomic="true" data-has-caption?>` (`lightbox-caption.tsx:82-90`) |
| Item | `role="group"` (or `role="tabpanel" aria-labelledby={tabId}` when a ThumbnailGroup registers a tablist), `aria-hidden={!isActive}`, `inert` when inactive, `data-ramka-item data-active data-index` (`lightbox-item.tsx:486-541`) |
| Stage | no role by default; identity `data-ramka-stage` only (`lightbox-stage.tsx:139-155`) |
| Slides | `role="group"`, `data-ramka-slides data-orientation="horizontal" data-active-index data-direction` (`lightbox-slides.tsx:796-819`) |
| Trigger | `aria-haspopup="dialog"` always, `aria-expanded={open}` (only the opening trigger), `aria-controls={contentId}` while open (`lightbox-trigger.tsx:462-465`) |
| ThumbnailGroup | `role="tablist"`, arrows/Home/End handled locally and `preventDefault`ed so Content defers (`lightbox-thumbnail-group.tsx:63-107`) |

**Accessible-name dev warnings** (`use-accessible-name-warning.ts`): no-op in production; per-render `setTimeout(0)` (previous timer cleared) so sibling effects can settle; skipped if element has `aria-hidden="true"`; a name counts if trimmed `aria-label`, `aria-labelledby`, or `title`, plus `textContent` when `namedByContent` (default `true`). Used by Close/Previous/Next/ZoomIn/ZoomOut (`Lightbox.*` names) and Item with `namedByContent:false` + carousel hint (`lightbox-item.tsx:210-216`). Counter and Caption do not warn.

## 6. Counter & caption content

- Counter: `current = activeIndex + 1`, `total = itemCount`; default children `` `${current} / ${total}` `` → `"1 / 12"` (`lightbox-counter.tsx:41-47`). Render-prop children receive `{current,total}`. With `itemCount === 0` it renders `"1 / 0"` (no clamp). `current`/`total` are ignored as state attributes (never emitted as `data-*`, `:24-27`).
- Caption: reads `captionsRef.get(activeIndex)` reactively; `content = caption ?? (registryEmpty ? fallback : undefined)`; `hasCaption = content !== undefined && content !== null`; children = `hasCaption ? content : null` — element always stays in the DOM for the live region (`lightbox-caption.tsx:52-90`). `registryEmpty` (server snapshot `true`) gates the consumer fallback: once any caption registers, the registry is authoritative so a missing entry means "no caption" (`:58-68`). `index` never becomes a data attribute; `data-has-caption` present only when true (`:30-33`).

## 7. Chrome buttons

- **Close**: click → `setOpen(false, { focusVisible: event.detail === 0 })` — keyboard activation of a `<button>` yields `detail === 0`, pointer `>= 1` (`lightbox-close.tsx:25-33`).
- **Next/Previous**: no-op when disabled (guard) (`lightbox-next.tsx:34-38`, `lightbox-previous.tsx:34-38`); `loop` wraps modulo, otherwise `min`/`max` clamp; `navigate(index,'button')`, which is dropped while a slide fling is in flight.
- **ZoomIn/ZoomOut**: use local `Lightbox.Zoom` context if nested, else the active-slide bridge; `disabled = ctx ? !ctx.canZoomIn / !ctx.canZoomOut : true` (no zoom mounted → disabled) (`lightbox-zoom-in.tsx:33-36`); click is dropped while `navigationLockedRef.current` (`:39-44`). At 1× ZoomOut is disabled; at maxZoom ZoomIn is disabled; a fresh slide re-enables (`lightbox.test.tsx:6823-6887`).
- All are `useRender`-based: default tag `button`, consumers may swap the element (`render` prop), so `disabled` is a plain attribute.

## 8. Backdrop / outside-to-close

- Content closes only when **pointerdown started on the scrim and click target is the container itself** (`lightbox-content.tsx:305-320`) — `dismissPressOnScrimRef` set in `onPointerDown` when `event.target === event.currentTarget`, cleared on click. Prevents the browser's mousedown/mouseup common-ancestor retargeting from false-dismissing after a drag that starts on the image and ends on chrome.
- Backdrop closes on any click (`lightbox-backdrop.tsx:99-104`), `focusVisible: false`. Both require `mounted`.
- Content itself is `overflow:hidden; overscroll-behavior:contain; user-select:none` (`lightbox-content.tsx:374-380`), a permanent scroll-containment boundary so wheel/momentum can't chain to the page.

## 9. Reduced motion

Read once at mount via `matchMedia('(prefers-reduced-motion: reduce)').matches`:
- Zoom pan/zoom animations: duration 0 (instant) (`pose-controller.ts:141-157`, `zoom-runtime.tsx:62-69`), keyboard pan = instant clamped step (`zoom-session.ts:596-598`).
- View transitions disabled (`vt-constants.ts:10-16`) → plain fade path.
- Pull-to-dismiss snap duration 0, and the published `--lightbox-pull-snap-duration` is 0 (backdrop fades instantly) (`use-pull-to-dismiss.ts:301-318`).
- Slides keyboard nav is already instant, so unaffected.

VT timing presets (open/close morph duration + CSS easing, `vt-timing.ts:151-167`): `default` 360 ms `cubic-bezier(0.44,0.58,0,1)`; `snappy` 340 ms `cubic-bezier(0.38,0.66,0,1)`; `relaxed` 400 ms `cubic-bezier(0.48,0.5,0,1)`; `spring` 450 ms, critically damped spring (`protectedSpring(1, 0.22, 0.08)`), CSS approx `cubic-bezier(0.22,1,0.36,1)`. Close crossfade `cubic-bezier(0.22,0,0.35,1)`; root fade `cubic-bezier(0.16,1,0.3,1)`.

## 10. Browser-specific → native equivalents

| Web mechanism | Observable behaviour to reproduce |
|---|---|
| `Element.focus({focusVisible})` (`:689-694`) | ring on return focus only when close was keyboard; suppress ring for pointer/touch closes |
| `:focus-visible` heuristic on buttons | Close relies on `event.detail === 0` — in a native port use "activated by keyboard" (Enter/Space) vs pointer |
| `inert` on inactive Items (`lightbox-item.tsx:541`) | inactive slides accept no focus/clicks/AT; if a focused control lives on a deactivated slide, focus must be yanked back to the dialog (microtask, `lightbox-content.tsx:213-225`) |
| Focus guard `<span>`s (Tab cycle) | native focus order must wrap last→first and first→last within Content |
| CSS scroll-snap `x mandatory` on Slides (`lightbox-slides.tsx:166`) | keyboard/programmatic nav is an instant jump; never animate; snap must not intercept the jump |
| `checkVisibility` (`:52-65`) | exclude zero-visibility/`display:none` elements from the tab cycle |
| macOS/Windows trackpad momentum | Content must not chain scroll to the page; `overscroll-behavior:contain` equivalent |
| Browser page zoom (⌘/Ctrl `+ - 0`) | must remain functional; those combos are never consumed |
| View Transitions | open/close morph per preset timings above; reduced motion → no morph |

## 11. Branch/edge-case checklist

- parked (`keepMounted && !mounted`): no keys, `aria-hidden`, `inert`, `pointer-events:none`, no guards, `tabIndex` undefined (`lightbox-content.tsx:136-137, 341, 356-359, 385-386, 392, 408-443`).
- `preparing` (VT pre-mount / Android close hold): `visibility:hidden`, no initial focus, keys suppressed only by `preparing` not gating `handleKeyDown` (the element is not focused yet).
- zoom chunk missing (`activeZoomRef === null`): `+ - 0` swallowed with no effect; arrows navigate.
- focus on Content itself counts as "inside the stage" (no Stage) — arrows navigate (`:100-101`).
- Stage mounted + focus on a sidebar/thumbnail tablist: arrows don't navigate the gallery (Stage-scoped) but Escape still closes.
- ThumbnailGroup owns arrows and calls `preventDefault` → Content defers (`lightbox-thumbnail-group.tsx:82-84`); its rove is skipped entirely while `navigationLockedRef` (`:89-96`).
- `navigate` while `itemCount === 0`: impossible (guard at `:164`); Prev and Next both disabled, counter shows `1 / 0`.
- Consumer `onKeyDown` runs first; `preventDefault` there suppresses all internal handling including Escape.