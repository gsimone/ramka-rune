# ICRs from W0-SPIKES

Spike verdicts are in docs/SPIKES.md. The spikes needed no interface change to finish (all work is inside `spikes/`). These are the changes the verdicts call for in files other packages own.

# ICR W0-SPIKES-1: PLAN §3.2 names the wrong Tx method; deferral needs a guard

- Package: W0-SPIKES (affects I-BIND)
- File/symbol: docs/PLAN.md §3.2 "Input-before-rAF ordering"; crates/ramka/src/state.rs :: LightboxState::poll
- Kind: change (doc + I-BIND implementation note)
- Why: `Tx::has_pending_input()` doesn't exist. The in-poll signal is `tx.input_waiting()`. It stays true in every follow-up round of an input frame, so naive deferral spins to MAX_POLL_ROUNDS (S3).
- Proposed: `if tx.input_waiting() && self.deferred_at != Some(now) { self.deferred_at = Some(now); tx.request_poll(); return false; }` then run `core.frame(now)`. Add a private `deferred_at: Option<f64>` field to LightboxState.
- Workaround in place: none needed (spike only).
- Affected packages: I-BIND

# ICR W0-SPIKES-2: demo App options + forwarding AppSpec::on_key to the binding

- Package: W0-SPIKES (affects W0-SKEL demo/src/app.rs, I-BIND)
- File/symbol: demo/src/app.rs :: run/AppSpec; crates/ramka/src/state.rs :: LightboxState
- Kind: add
- Why: GES-630 physical Control tracking. `Key::Modifier` reaches only `AppSpec::on_key`, and only with `App::modifier_keys()` (S8). UI-202 Tab stops on macOS need `App::tab_visits_controls(true)` (S7).
- Proposed signature:
  ```rust
  // crates/ramka/src/state.rs
  impl LightboxState { pub fn on_app_key(&mut self, e: &rune::KeyEvent, tx: &mut rune::Tx) -> bool; } // Key::Modifier{Control*} → Input::KeyDown/KeyUp(Key::Control)
  // demo/src/app.rs
  App::new(AppSpec { on_key: Some(|s, e, tx| s.lb.on_app_key(e, tx)), ..spec }).modifier_keys().tab_visits_controls(true)
  ```
- Workaround in place: none (spike only).
- Affected packages: W0-SKEL (app.rs), I-BIND, I-INPUT

# ICR W0-SPIKES-3: page-scroll measurement source (ctx.rs Lb::begin)

- Package: W0-SPIKES (affects ctx.rs, integrator-owned, and I-BIND)
- File/symbol: crates/ramka/src/ctx.rs :: Lb::begin; crates/ramka/src/state.rs
- Kind: add
- Why: `cx.window_layout`/`on_layout` lag a scroll by one frame, while `on_scroll_offset` reports `(offset, max)` in the scrolling frame (S6, S11). `cx.layout` is fresh but unscrolled and untransformed.
- Proposed: `LightboxState` gets a binding-only `page_scroll: Rc<Cell<([f32;2],[f32;2])>>` plus a builder for the page viewport (`lb.page_scroll_watch() -> impl Fn(ScrollPos)`) that D-PAGE attaches with `.on_scroll_offset(..)`. `Measurements.page_scroll{,_max}` is read from it. Core keeps its own requested offset after `Effect::ScrollPageTo` until the next Measurements (the scroll lands next frame).
- Workaround in place: none.
- Affected packages: I-BIND, D-PAGE, C-STI

# ICR W0-SPIKES-4: macOS raw input needs a crate allowed to use unsafe

- Package: W0-SPIKES (affects W0-SKEL Cargo.toml/Cargo.lock, I-RAWINPUT)
- File/symbol: Cargo.toml [workspace.lints.rust] unsafe_code = "forbid"; new crate
- Kind: add
- Why: an NSEvent local monitor needs `objc2`/`block2` + `unsafe` (S10). `forbid` can't be overridden per crate. Deferred for v1 (Rune events suffice), so only needed if I-RAWINPUT (macOS) is scheduled.
- Proposed: `crates/ramka-macos-tap` (publish = false) that doesn't inherit workspace lints, with objc2/block2 pinned to Rune's Cargo.lock versions.
- Workaround in place: none (S10 deferred).
- Affected packages: I-RAWINPUT

# ICR W0-SPIKES-5: annotate package cards with the spike verdicts

- Package: W0-SPIKES (affects docs/PLAN.md, integrator-owned)
- Kind: change (doc)
- Why: PLAN §6.2 "Done" for W0-SPIKES says the affected cards get annotated, and I can't edit PLAN.md.
- Proposed one-liners per card: **I-INPUT**: kind from `tx.hovered()` on Down; drop zero-travel Moves; harness injects `MagnifyEvent{wheel}` for Ctrl+wheel; GES-633 Σ-vs-∏ conflict to settle. **B-OVERLAY/I-FLIGHT**: `instant_changes()` + `transition(Transition::none())`; Tab owned in `on_key_preview`; override Rune's return focus. **B-THUMBS**: no `on_press` on thumbnails (taps via the strip's `on_drag`). **B-SLIDES**: pose mapping confirmed. **I-BIND**: ICR-1, ICR-3. **DEVIATIONS**: R2 multi-touch (S2).
- Affected packages: I-INPUT, I-BIND, I-FLIGHT, B-OVERLAY, B-THUMBS, B-SLIDES, F-SIGNOFF
