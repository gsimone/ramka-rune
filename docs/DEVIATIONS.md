# DEVIATIONS

Owner: F-SIGNOFF. Every accepted deviation from ramka: spec id, cause (Rune limitation, measurement gap, …),
magnitude, decision.

| Spec id | Deviation | Cause | Magnitude | Decision |
|---|---|---|---|---|
| STI-002 | `scrollTriggerIntoView.reveal` callbacks are not called (option carried, no callout) | no async consumer callbacks in core v1 (W0 decision) | virtualized-list consumers only; homepage unaffected | provisional |
| OPN-022, LIF-023.4, CLS-012 | `onBeforeOpen`, open `payload`/`payloadChanged` and `onBeforeClose({destination})` are not supported (ICR C-ROOT-4 deferred) | no async consumer callbacks in core v1 | library consumers only; homepage unaffected | provisional |
| OPN-020…026, STY-040 | the prepared overlay is measured and the morph decided at the next frame boundary, not inside the click (`MorphView.phase` published one frame later; an open superseded before its decide frame bails) | core cannot lay out synchronously (ICR C-ROOT-5) | ≤ 1 frame | provisional |
| LCK-003 | selection guard never arms (`maxTouchPoints > 0` fact not modelled) | port pages have no selectable text (SKP-015; ICR C-ROOT-8 rejected) | none on the homepage | accepted |
| GES-154, GES-156 | trackpad wheel gestures end on the first frame without a wheel event, not at the fingers-lift phase | `ScrollPhase` has no end markers (ICR C-SCROLLER-2 partial) | a resting trackpad may snap ≤ 1 frame early; next contact event interrupts | provisional |
| UI-110 | Space activates chrome buttons at key-down (Rune) instead of key-up (HTML button) | Rune press semantics | 0–1 frame earlier; release-after-focus-move still activates | provisional |
| UI-302, TRG-001 | web DOM mirror drops `aria-controls` (slashed `ramka/…` keys are not anchor-safe in Rune's web a11y mirror) | Rune web a11y (ICR B-TRIGGER-4 rejected) | web screen readers only; native tree correct | provisional |
| UI-613, UI-706 | glass chrome lacks `backdrop-filter: saturate(1.5)` | Rune has `backdrop_blur` only (ICR D-CHROME-1) | pixel ΔE over saturated photos | provisional |
| UI-617 | tooltip arrow is Rune's triangle (not a 2 px-rounded diamond); enter lacks the 8 px slide | Rune `HelpLook` (ICR D-CHROME-2) | a few px of arrow shape; enter motion | provisional |
| UI-619 | a drag starting on a thumbnail reaches the core through the thumb's own `on_drag` (forwarded to `LightboxState::drag`), not through Content | Rune gives the gesture to the innermost drag handler (S1) | none expected; unverified on touch hardware | provisional |
| PLAN §3.2 (a) | pull's wheel timers and the zoom recogniser's timers (`data-zooming` 350 ms, wheel-pinch 120 ms) fire inside their own frame slot, after the scroll steps, not all before them | machines fold their timers into `on_frame` (I-CORE) | same frame; ordering only | provisional |
| GES-801, UI-619 | the whole strip rect is a no-pull region (gaps between thumbnails included); the RTL undocked strip still counts as inside the scrollport for wheel scrolling (D-VIEWER-2) | `StripMeasure` has no per-thumb vertical extents; `hit_target` has no dir | strip padding only | provisional |
| GES-202 | the carousel claim (and the `pointercancel` it sends) is decided on the `touchmove`, after that move's `pointermove` reached zoom/pull | arbiter model of Chrome's touch-action pan start | ≤ 1 event | provisional |
| ITM-006, GES-808 | with a Stage the pull transform has no `ViewState` slot (`ItemView.pull` stays `None`); the Stage morph destination is not represented | frozen `ViewState` has no Stage frame view | Stage layouts only; homepage has no Stage | open |
| GES-750 | per-slide `Zoom` prop overrides from the pass registry are not wired: every engine uses `LightboxConfig.zoom` | no core API for per-slide props yet (I-BIND) | consumers with per-slide zoom props | open |
| UI-404 | the scrim click is detected in core from pointer down/up targets (the Content part no longer dispatches `ContentScrimClick`) | ownership moved to I-ARBITER (PLAN §9.8) | none | resolved (I-BIND) |
| UI-202 | Tab / Shift+Tab inside the dialog use Rune's modal trap (Content is focusable, not a Tab stop) rather than ramka's focus guards + `tab_wrap` | Rune owns Tab traversal (S7); the trap reproduces the UI-202 endpoints in the B-OVERLAY tests | none observed | provisional |
| GES-860, haptics | `Effect::Haptic` is dropped | desktop Chrome parity (DECISIONS Q3) | none on desktop | accepted |
| GES-6xx (R2) | touchscreen pinch is synthesised: pointers 2/3 symmetric about Rune's magnify centroid, span `d0·∏(1+δ)` (`d0` from finger 1's last point, min 16), moved by touch-pan wheel deltas; Rune cancels finger 1 when finger 2 lands and reports nothing until 16 pt of span change; the remaining finger is dead after the pinch | Rune exposes no raw touches (S2) | per-finger alignment/dominance and pinch→pan hand-off differ; unverified on hardware | provisional |
| GES-633 | trackpad pinch takes Chrome's synthetic ctrl-wheel path on every target (native macOS included) | reference engine = Chrome desktop (DECISIONS.md) | none vs Chrome | accepted |
| MOR-040/041 (R4) | the flight clip's elliptical corner radii `(h, v)` are drawn as circles of radius `√(h·v)` | Rune `clip_corners` is circular per corner | sub-pixel at the homepage's 8/12 px radii unless the aspect changes a lot mid-morph | provisional |
| MOR-030 | flight endpoints are re-rendered (registered image cover-fit + decor), not rasterised snapshots of the source/destination subtree | Rune has no subtree snapshot API (PLAN §3.3) | exact for image endpoints; other trigger content (text, borders) is not in the flight | provisional |
