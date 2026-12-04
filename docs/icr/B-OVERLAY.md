# ICRs from B-OVERLAY (Layer/Backdrop/Content)

Package: **B-OVERLAY** (`crates/ramka/src/parts/{portal,backdrop,content}.rs`). Everything below is a change
in a file this package does not own; the workarounds are in place and the owned-file tests pass.

## B-OVERLAY-1: the overlay needs `Live` handles for the root fade and skin opacities

- Package: B-OVERLAY
- File/symbol: `crates/ramka/src/ctx.rs :: Lb` (+ `crates/ramka/src/live.rs :: Lives`, `crates/ramka/src/state.rs`)
- Kind: add
- Why: MOR-050/051 make `ViewState.morph.layer_opacity` (the root-crossfade factor `r`) change every morph
  frame, and PLAN §4.10 makes `ViewState.skin.{content,backdrop}_opacity` change every skin-transition frame.
  Both are published to `Live` and bound with `live_opacity` (RUNE-NOTES §7.1/§7.6), but `Lb` exposes no
  `Lives` and the frozen `LightboxState` shell has no lives field, so a part cannot reach a `Live<f32>`.
  `live_opacity` is not expressible through the current builder API, and a static `.opacity(..)` only changes
  when the view rebuilds (it does not during a CSS-transition or a root fade).
- Proposed signature:
  ```rust
  // ctx.rs
  impl<'a, S: 'static> Lb<'a, S> {
      pub fn lives(&self) -> &'a crate::live::Lives;
  }
  // live.rs
  impl Lives {
      pub fn layer_opacity(&self) -> &rune::Live<f32>;
      pub fn content_opacity(&self) -> &rune::Live<f32>;
      pub fn backdrop_opacity(&self) -> &rune::Live<f32>;
  }
  ```
  (or three `Lb` accessors returning `&Live<f32>`); the parts then chain `.live_opacity(lb.lives().layer_opacity())`
  etc. `LightboxState` gains the corresponding `lives: Lives` field (I-BIND owns it).
- Workaround in place: `portal.rs`, `content.rs`, `backdrop.rs` bind `.opacity(view.morph.layer_opacity as f32)`,
  `.opacity(view.skin.content_opacity as f32)`, `.opacity(view.skin.backdrop_opacity as f32)` (and force 0
  while `preparing`). Static values are exact for still views; per-frame animation needs the ICR.
- Affected packages: I-BIND, I-FLIGHT (same need for `FlightFrame` if it ever binds opacity), F-SIGNOFF.

## B-OVERLAY-2: `Content::label` must name the dialog that lives on the Layer

- Package: B-OVERLAY
- File/symbol: `crates/ramka/src/ctx.rs :: PassRegistry` (+ `parts/portal.rs`, `parts/content.rs`)
- Kind: add
- Why: UI-300 names the Dialog with consumer copy and ramka's `aria-label` sits on `Lightbox.Content`, which
  *is* the dialog element. In this binding the dialog (modal, `role("dialog")`) is `ramka/layer` (S7: Rune's
  modal must carry the role), while `Content` is a child. A part cannot hand a value to a sibling/ancestor:
  `Layer` receives already-built `El` children. A `Content`-only label therefore names a child group and
  leaves the dialog unnamed (AT-A01).
- Proposed signature:
  ```rust
  // ctx.rs PassRegistry
  pub dialog_label: Option<String>;
  // ctx.rs Lb
  pub fn set_dialog_label(&self, label: impl Into<String>);
  ```
  `Content::build` writes it; `Layer::build` reads it when its own `.label(..)` was not set (explicit Layer
  label wins, matching "consumer-provided props win").
- Workaround in place: `Content` applies `.label(..)` to its own element; `Layer` has its own `.label(..)`.
  The demo must pass the accessible name to **both** (`layer(..).label("ramka demo gallery")` is the one that
  names the dialog).
- Affected packages: D-VIEWER, D-FIXTURES, T-ARIA (AT-A01), I-BIND (none functionally).

## B-OVERLAY-3: forwarding seam for Rune gesture/key events into the core

- Package: B-OVERLAY
- File/symbol: `crates/ramka/src/state.rs :: LightboxState`
- Kind: add
- Why: PLAN §3.4/§9.5 put one `on_drag` + `.touch_drags_at_once()`, `on_wheel`, `on_magnify` on Content and
  `on_key_preview`/`on_key` on the Layer, each forwarding DOM-shaped `Input`s into `LightboxCore::input` via
  `crate::input::InputAdapter` (I-INPUT) and `ramka::clock`. The frozen `LightboxState` shell has no such
  method, so the parts cannot reach the core at all.
- Proposed signature:
  ```rust
  impl LightboxState {
      pub fn drag(&mut self, d: &mut rune::Drag, tx: &mut rune::Tx);
      pub fn wheel(&mut self, e: rune::WheelEvent, tx: &mut rune::Tx) -> bool;
      pub fn magnify(&mut self, e: rune::MagnifyEvent, tx: &mut rune::Tx) -> bool;
      pub fn key_preview(&mut self, e: &rune::KeyEvent, tx: &mut rune::Tx) -> bool;
      pub fn key(&mut self, e: &rune::KeyEvent, tx: &mut rune::Tx) -> bool;
  }
  ```
  Each builds `Input`(s) with `t = InputClock` and calls `core.input(...)`, returning the core's
  `Consumed.prevent_default`/`stop_propagation` where Rune's bool is needed.
- Workaround in place: `parts/portal.rs` declares `pub(crate) trait OverlayInput` with the same five methods,
  implements it for `LightboxState` **inertly** (drag does nothing, wheel/magnify/keys return false), and the
  parts call it. The integrator replaces the trait calls with the inherent methods (delete the trait). With
  the inert impl, Escape still closes because Rune's modal dismiss fallback queues
  `Action::CloseButton { how: Keyboard }`; gestures are no-ops until I-BIND lands.
- Affected packages: I-BIND, I-INPUT, T-*/AT gesture tests.

## B-OVERLAY-4: page wheel/touch swallowing during the `preparing` frame

- Package: B-OVERLAY
- File/symbol: `crates/ramka/src/state.rs` / `crates/ramka/src/input.rs` (owner: I-BIND/I-INPUT), or the
  D-PAGE scroll viewport
- Kind: add
- Why: `modal_tx` is Rune's only page scroll lock and outside-wheel swallow (S11). B-OVERLAY attaches it only
  when `!preparing`, because during the morph pre-mount phase the modal would (a) move focus to Content,
  violating FOC-001/UI-200 ("no focus during preparing", AT-F01), and (b) make the background inert, while
  OPN-040 says pointer clicks DO reach the page during the decode/`onBeforeOpen` wait but **wheel and touch
  pans are swallowed**. With the modal off for that one frame the page can receive a wheel. Scaling the layer
  to opacity 0 cannot help: opacity ≤ 0.001 is not hit-testable (`runtime/input/hit.rs:561`), which STY-025
  requires.
- Proposed: the binding (or the page view) swallows wheels while `view.mounted && !view.open` (preparing) —
  e.g. `LightboxState` exposes a wheel guard, or D-PAGE sets a full-window wheel-only catcher while preparing
  — and keeps its input-before-rAF deferral. (The core's morph input guard, C-GUARD, already decides
  pass-through; it just cannot stop Rune's page viewport itself.)
- Workaround in place: none possible inside the three owned files (a wheel catcher inside the layer would
  have to be hit-testable, contradicting STY-025); documented in the module notes.
- Affected packages: I-BIND, C-GUARD, D-PAGE, L-COMPARE (one-frame page-scroll difference in morph opens).

## Note (no change requested): UI-404 uses the laid-out `ramka/slides` / `ramka/stage` boxes

`Content` carries the press/drag surface on a full-window, unkeyed, non-focusable scrim **child** (painted
under the real children; omitted from the accessibility tree) instead of on the Content element itself. A
press there mirrors ramka's `event.target === event.currentTarget` test with `Tx::read_layout` on
`keys::slides()` and `keys::stage()` inside the press handler (live geometry, no stale build snapshot): a tap
inside either box belongs to that child and never closes. Two reasons for the child rather than Content:
Rune's accessibility mapping resolves a pressable + focusable group to a Button (`a11y/roles.rs:270-277`), and
Content must stay a focusable group; and moving `on_drag` off Content is what allows that (a drag surface is
"pressable" too). This relies on B-SLIDES keeping those keys on the laid-out scrollport / stage elements.

When I-ARBITER lands, the cleaner owner is the core: `HitTarget.content_self` on pointer-down + pointer-up
would give the same answer without a layout read, and `Action::ContentScrimClick` could then be emitted there
(same action, same behaviour); the scrim child would stay only as the drag surface (it is also where the
Rune press routing falls through for media/Slides taps).
## Note (no change requested): the pull transform is not Content's

PLAN §3.3 applies the pull transform (`translate(x, y) scale(s)`) to the drag target, which in ramka is the
active Item element (`data-pulling` on `[data-ramka-item]`), not Content. In the port that is `ItemView.pull`,
rendered by B-SLIDES' Item/Media part; Content only forwards the gesture. The stub header's "pull drag-target
transform host" is therefore intentionally not implemented here.
