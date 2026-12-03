# ICR C-SLIDES-1: `refitIfResized()` has no viewport at the scroll entry points

- Package: C-SLIDES
- File/symbol: crates/ramka-core/src/slides/controller.rs :: `SlidesController::{measure, on_position, on_scroll_end, on_touch}`
- Kind: change (call order) + add (optional argument)
- Why: L/lightbox-slides.tsx:476-483 compares `viewport.clientWidth/clientHeight` with `measuredSizeRef` at
  **every** scroll entry point and refits early (`:645` in `onScroll`, `:555` in `settle`, both via
  `refitIfResized`), so a scroll that a resize produced *before* the ResizeObserver callback is not read as a
  swipe (GES-127; AT-E06/E07 record "no transient index writes"). The frozen callbacks receive no layout:
  only `measure` gets a fresh `&SlidesMeasure`.
- Proposed: keep the signatures and specify the ordering for I-CORE — for each frame, call
  `controller.measure(&m, &ctx, fc)` with that frame's `Measurements.slides` **before** dispatching the
  frame's "position changed" / "scroll end" events to the controller (PLAN §3.2 step b). `measure` then runs
  the whole `measure(viewport)` + `refit` + `refitIfResized` chain of the TS (:415-421, :436-466, :476-483).
  If an inline check is preferred instead:
  ```rust
  pub fn on_position(&mut self, p: f64, size: Size, c: &SlidesCtx, fc: FrameClock);
  ```
- Workaround in place: `measure` performs the check (documented on the method and cited as
  `// refitIfResized() — performed by measure() (ICR C-SLIDES-1)` at the `on_position` and `settle` call
  sites); `on_position`/settle therefore do not repeat it. Behaviour is identical as long as the ordering
  above holds, because `measure` receives the same `clientWidth/clientHeight` the TS reads.
- **Additionally:** call `measure` once with the frame's layout **before** dispatching the frame's index
  commit to `on_index_commit`. The mount order in the TS is the measure layout effect (:486-495) and then
  the activeIndex layout effect (:513-525), and `refit`'s target comes from the geometry that
  `measure` just stored. A commit that reaches `on_index_commit` before the first `measure` sees the
  empty geometry and cannot jump (the same is true after an item-count change).
- Decision recorded in the port: `measure` refits whenever the freshly computed geometry differs from the
  previous one (after the first call), which is `refit`'s own guard (:441). It deliberately does **not**
  also require `clientWidth/clientHeight` to differ: `refitIfResized`'s size comparison only *schedules* a
  refit, and the item-count path re-measures through the observer being re-observed (:492-494) with an
  unchanged viewport size. Height-only resizes still return early because every offset is unchanged
  (:339-362).
- Affected packages: I-CORE, I-ARBITER.

# ICR C-SLIDES-2: `on_scroll_end` / `measure` should receive the inline position

- Package: C-SLIDES
- File/symbol: crates/ramka-core/src/slides/controller.rs :: `SlidesController::{on_scroll_end, measure}`
- Kind: add (argument)
- Why: `settle` (:543-562) derives the index from `readInlineScroll(viewport)` when the scroll comes to rest
  (scrollend, the 140 ms watchdog, or a touch lift), and `refit`'s re-pin (:450) reads the same value before
  `scrollToIndex(activeIndex)`. `on_scroll_end(&SlidesCtx)` and `measure(&SlidesMeasure, …)` carry no
  position.
- Proposed signature:
  ```rust
  pub fn on_scroll_end(&mut self, p: f64, c: &SlidesCtx) -> Vec<SlidesEffect>;
  pub fn measure(&mut self, m: &SlidesMeasure, c: &SlidesCtx, fc: FrameClock, p: f64) -> Vec<SlidesEffect>;
  ```
- Workaround in place: the controller keeps the last observed inline position (updated by `on_position`,
  `on_index_commit` and `on_frame`) and uses it. GES-158 guarantees one "position changed" per frame in which
  `p` changes, so that stored value *is* the resting position when "scroll end" arrives. Only a position
  change that raises no event (a core-applied `JumpTo`, or a harness moving `p` silently) would be missed.
  For `measure`'s re-pin the target the TS writes is the snapshot offset either way, so at most a redundant
  `JumpTo` can differ (the "within 1 px" early return at :371-373).
- Affected packages: I-CORE.

# ICR C-SLIDES-3: notes for the integrator (no signature change requested)

- Package: C-SLIDES
- File/symbol: crates/ramka-core/src/slides/controller.rs :: `SlidesEffect`, `SlidesCtx`, consts
- Kind: notes
- `SlidesEffect::StopScroller` is **not** emitted by this package: ramka's carousel never stops scroller
  motion itself (a programmatic jump only ever runs at rest, GES-110/GES-155, and a new touch is the
  scroller's own concern). The variant stays available for C-SCROLLER/I-CORE.
- `SCROLLEND_RELIABLE` is hardcoded `true` (Chrome desktop, docs/DECISIONS.md) because `SlidesCtx` carries
  no `ScrollProfile`; with it, the 140 ms quiet gap only arms after a pinch interrupt (GES-126) or a touch
  that lifted while locked (GES-123), exactly like the Chromium reference. A WebKit profile would need
  `ScrollProfile` in `SlidesCtx` (GES-122, Appendix D Q2).
- GES-122's unconditional "140 ms watchdog while locked" line is therefore **not** armed in the Chrome
  profile: ramka explicitly must not run it beside a reliable `scrollend` (:150-155, a trackpad swipe that
  turns vertical stops emitting `scroll` mid-gesture, and unlocking on that quiet gap lets pull-to-dismiss
  start mid-swipe), and docs/DECISIONS.md picks the Chromium behaviour. Settling at rest is C-SCROLLER's
  "scroll end" (GES-121/GES-158); `next_deadline()` reports `None` while no fallback is armed, and only
  the pinch/lift paths arm it. If I-CORE wants a last-resort watchdog anyway it belongs above this machine
  and must not fire before the scroller's own rest detection.
- DOM-only pieces intentionally reduced to bookkeeping/omitted, all listed in the module doc: the
  `scrollSnapType: 'none'` suppression (:379-392, only the depth counter is kept), the 120 ms WebKit
  `repaintSlide` timer (:401-409), `ssrSlideShift`/server-paint handoff (:274-301, :512-525) and
  `notifySlidesViewport()` (:451).
