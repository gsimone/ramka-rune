# ICR — T-HARNESS (headless acceptance harness)

Owner: **T-HARNESS**. Files: `tests/acceptance/src/lib.rs`, `tests/acceptance/src/scenario.rs`,
`docs/icr/T-HARNESS.md`.

The harness boots the real demo (`ramka_demo::init/view/poll/on_key`) in a `rune::Runtime<DemoApp>`
with a virtual 1/120 s clock, and exposes H-01…H-08 plus the observed-state helpers the AT-* suites
assert on. Everything it needs from other packages is listed here; nothing blocks the harness today
(it implements local workarounds), but these are the gaps that will force suites to weaken assertions.

Status legend: **W** = worked around locally, **B** = blocks a spec'd test until fixed elsewhere.

## 1. Lightbox events for AT-L (callback orders) — **resolved**

`LightboxState.events` is `pub(crate) Vec<LightboxEvent>` (`crates/ramka/src/state.rs`). AT-L01… need
`OPN-028`/`CLS-012` callback *orders* (`OpenChange`, `OpenChangeComplete`, `ValueChange`,
`BeforeClose`, `ZoomChange`) and the `ValueChange.source` values of UI-002.

Requested:
```rust
impl LightboxState {
    /// Drain the consumer callbacks queued since the last call, in emit order.
    pub fn take_events(&mut self) -> Vec<ramka_core::LightboxEvent>;
    /// Non-draining read, for polling inside a frame.
    pub fn events(&self) -> &[ramka_core::LightboxEvent];
}
```
Implemented: `LightboxState::{events, take_events}`; the harness exposes `H::lightbox_events` /
`H::take_lightbox_events` (`H::events`/`H::take_events` remain Rune's input markers).

## 2. Low-end device profile for AT-E42/E43 — **resolved** (`ramka::DeviceProfile` + `LightboxState::set_device_profile`)

`ramka::env::is_low_end_device()` hard-codes `false` on native, and `rune::Env` carries no
`hardwareConcurrency`/`deviceMemory`. AT-E42 ("no morph on a low-end device") and AT-E43 ("morph on a
capable device") therefore cannot both run headless natively.

Requested, in preference order:
1. `LightboxState::set_device_profile(DeviceProfile { hardware_concurrency: f64, device_memory: f64 })`
   overriding the `web-sys` probes (native included), or
2. `LightboxState::set_environment_override(Option<ramka_core::Environment>)` — the harness would set
   `low_end: true/false`.

Implemented as option 1: `H::set_device_profile(Some(ramka::DeviceProfile { hardware_concurrency, device_memory }))`.
Reduced motion still works through `rt.set_system_reduced_motion`.

## 3. Mini fixture's Stage and text field — **resolved** (D-FIXTURES-3)

`FixtureKind::Mini(MiniSpec { stage, text_field, .. })` sets `config.has_stage` but the demo viewer
never mounts `parts::stage`, and `MiniSpec.text_field` is consumed nowhere (`demo/src/page.rs:128`
matches `Mini(_)` only; no field is rendered). Consequently:
* AT-K05 (Stage scoping: "focus a sidebar outside the Stage, ArrowRight stays index 0") has no
  `ramka/stage` element and no sidebar to focus;
* AT-K07 (typing surface inside Content) has no text field.

Implemented: `MiniSpec.stage` wraps the Slides in `parts::stage` and mounts a focusable sidebar
(`ramka/control-9`, a custom control key so the core knows it is inside Content); `MiniSpec.text_field`
mounts `ramka/text-field` (role textbox, `FocusTarget::TextField`). See `docs/icr/D-FIXTURES.md`.

## 4. `portal.dir` observable (UI-001) — **W**, owner I-CORE / W0 (`view.rs`)

AT-E41 asserts the *page* is LTR while the *viewer* is RTL (`portal.dir = rtl`). `ViewState.dir` is the
lightbox root's direction only, and `ElementInfo` has no direction field, so the harness cannot read
the page's direction or the portal layer's.

Requested: `ViewState.portal_dir: Dir` (the direction the Layer/Portal carries,
`L/lightbox-portal.tsx:121-131`), or a `page_dir`. Meanwhile suites can assert `view().dir` and the
trigger/portal tree by key.

## 5. Page-scroll observable for traces (STI-010) — **W**, owner I-BIND

PLAN §7.4's sampler list has no `page_scroll`, but STI-010 and AT-H14 need it ("page scrolled while
open so tile 11 is visible"). `ViewState` has no page scroll offset; `LightboxState::page_scroll` is
private.

Requested: `pub fn page_scroll(&self) -> ([f32; 2], [f32; 2])` (offset, max) mirroring the stored
`page_scroll: Rc<Cell<…>>`, exposed on `LightboxState` (or in `ViewState`). The harness would sample
`"page_scroll"` in `Trace`.

## 6. Trace schema alignment with L-COMPARE — **W**, owner L-COMPARE

`demo/src/trace.rs::trace_record` is still `todo!("L-COMPARE")`. Until it exists, `H::replay` samples
with its own table (`H::sample`). Please keep these names/semantics in `trace_record`:

| name | value |
|---|---|
| `active_index` | integer |
| `slides_inline` | `ViewState.slides.inline_position` |
| `zoom` | `{ scale, x, y }`, screen matrix (`x = zoom·offset_x`), as `zoomTransform` reads it |
| `pull` | `{ x, y, scale, progress }` (active item) |
| `backdrop_opacity`, `content_opacity` | `ViewState.skin.*` |
| `morph_group` | flight clip `[x, y, w, h]` or `null` |
| `strip_track_x` | `ViewState.strip.track_x` |
| `focus` | authored focus key or `null` |
| `chrome_opacity` | demo top-chrome opacity (`DemoApp.skin.top_chrome(md).opacity`) |

Extras the harness also emits: `phase`, `morph_layer_opacity`, `strip_scrubbing`,
`bottom_chrome_opacity`, `strip_opacity`, `mounted`, `open`, `scroll_locked`, `counter`, `caption`,
`direction`, `items_mounted`, `item_count`, `zoom_scale`, `zoom_progress`, `pull_progress`,
`focus_visible`. Unknown sample names are emitted as `null`, never an error.

Also requested: scenarios naming their fixture (`"fixture": "F-HOME" | "F-PHOTOS" | …`). `Scenario`
ignores unknown fields, so L-COMPARE can add it today; the harness's `H::for_scenario(sc, kind)` takes
the fixture explicitly.

## 7. Notes on values the harness chose

* `Desktop1280` is DPR **1** (H-02), not the frozen stub comment's 2.
* `IPhone15` is 393 × 852 (Playwright's descriptor); H-02's 659 is the inner height.
* `H::settle` waits on a fingerprint of the published observables (four identical frames), because
  `Runtime::frame`'s "still animating" bit is false in frames where only the core's next wake is
  pending; it is bounded at 5 s and returns `bool`.
* Key "handled" is observed by installing a `fn`-pointer `on_key` that records (thread-local) the keys
  Rune passes to the app because no control consumed them (`H::key_handled`, `H::app_keys`). Physical
  Control also arrives there; that is GES-630's own hook.
