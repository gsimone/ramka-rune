# ICR B-CHROME — buttons, counter, caption

Owner: **B-CHROME**. Three requests plus five platform notes for the integrator. Each is written so the package
works today with a documented workaround; nothing here blocks the gate.

---

# ICR B-CHROME-1: `ViewState` has no "caption registry is empty" signal (UI-451, AT-C03)

- Package: B-CHROME
- File/symbol: `crates/ramka-core/src/view.rs` :: `ViewState`
- Kind: add
- Why: UI-451 / `L/lightbox-caption.tsx:58-70` define the fallback window as
  `content = caption ?? (registryEmpty ? fallback : undefined)`, where `registryEmpty` is
  `captionsRef.current.size === 0` — *no item anywhere registered a caption*, not "the active item has
  none". `ViewState` publishes only the resolved `caption: Option<Rc<str>>`, so a part cannot tell
  "three items, none with a caption" (registry empty → the fallback shows) from "three items, one has a
  caption, the active one has none" (registry non-empty → nothing shows). AT-C03 asserts both.
- Proposed signature:
  ```rust
  impl ViewState {
      /// `captionsRef.current.size > 0` (L/lightbox-root.tsx:631-636): at least one registered Item has a
      /// `caption`. The Caption part uses it to decide whether its fallback may render (UI-451).
      pub captions_registered: bool,
  }
  ```
  (`Registry` already holds `items: Vec<ItemSpec>` with `caption: Option<Rc<str>>`, so
  `captions_registered = items.iter().any(|i| i.caption.is_some())`; C-REGISTRY/C-ROOT only has to copy it
  into the view.)
- Workaround in place: `parts/caption.rs` reads the previous build pass' `PassRegistry.items`
  (`Lb::state().published_pass().items`, each `ItemSpec.caption`) and treats "no item registered a caption"
  as the empty registry. This reproduces ramka's timing too (item captions land in effects after the first
  client paint, so the first build shows the fallback). It is exact **provided every Item part registers its
  `ItemSpec { caption }` on every pass, including items whose content is not mounted** (ITM-003 keeps
  non-visible items registered; `L/lightbox-item.tsx:463-472` registers the caption before the
  `if (!isVisible) return null`). B-SLIDES/C-REGISTRY own that guarantee.
- Affected packages: C-ROOT (fill the flag), B-SLIDES (register every item's caption), B-CHROME (switch the
  one expression over).

---

# ICR B-CHROME-2: parts need a way to forward an `Action` to the core

- Package: B-CHROME (applies to B-TRIGGER, B-OVERLAY, B-THUMBS too)
- File/symbol: `crates/ramka/src/state.rs` :: `LightboxState`
- Kind: add (or confirm the existing queue as the contract)
- Why: PLAN §3.4 / §4.7 say parts "forward activations as `Action`s", but the only channel visible to a part
  is `pub(crate) pending_actions: Vec<Action>` (`for_test` has no core, and a part has no lightbox clock).
  The field's doc says it is for handlers that ran *without* a core, so it is unclear whether I-BIND will
  drain it when a core exists. If it does not, every chrome activation is silently dropped at integration.
- Proposed signature:
  ```rust
  impl LightboxState {
      /// Apply a part's semantic activation at the current lightbox time (`tx.clock() * 1000.0`), or queue
      /// it for the next `poll` when there is no core yet (UI-802 handle calls use the same path).
      pub fn dispatch(&mut self, action: ramka_core::Action, tx: &mut rune::Tx);
  }
  ```
  Minimum acceptable alternative: I-BIND documents that `pending_actions` is drained at the start of every
  `poll` (core or not) and keeps the field `pub(crate)`.
- Workaround in place: `parts/buttons.rs::activate` pushes onto `pending_actions`; its tests assert the queue
  contents. (B-TRIGGER/B-THUMBS/Content will need the same channel, so one decision settles all four.)
- Affected packages: I-BIND (implement/drain), B-TRIGGER, B-OVERLAY, B-THUMBS.

Related convention B-CHROME relies on for GES-801 (`HitTarget.no_pull`): the part calls
`Lb::register_control(control)` **and** `Lb::measure(keys::control(control))`, so I-BIND can build
`Measurements.controls` from `published.controls` + `published.layouts` keyed by `keys::control(c)`.
Please keep that key.

---

# ICR B-CHROME-3: `ButtonState` interaction fields cannot be sampled at build time

- Package: B-CHROME
- File/symbol: `crates/ramka/src/parts/buttons.rs` :: `ButtonState` (`hovered`, `pressed`, `focus_visible`);
  `crates/ramka/src/ctx.rs` :: `PassEnv`
- Kind: add (optional; visual parity is already achievable without it)
- Why: UI-613/UI-208 style the glass buttons from `:hover`, `:active` and `:focus-visible`. A part builds in
  `view(&S, &mut Cx)` and Rune's `Cx` exposes neither the hovered key nor the focused key nor the pressed
  element (`Cx::hover_none`/`touch_controls` only; `Tx::hovered`/`focused`/`focus_visible`/`pressing` exist
  only inside handlers). So the frozen `ButtonState` can only report `disabled`.
- Proposed signature (only if the integrator wants the fields live rather than painted):
  ```rust
  pub struct PassEnv {
      // …existing fields…
      pub hovered: Option<Rc<str>>,   // Tx::hovered() sampled by I-BIND in poll
      pub focused: Option<Rc<str>>,   // Tx::focused()
      pub focus_visible: bool,        // Tx::focus_visible()
      pub pressing: bool,             // Tx::pressing() (pointer held anywhere)
  }
  ```
  with `Lb::hovered(key)`/`Lb::focused(key)` helpers. `Lb::begin` would read the last poll's snapshot, which a
  non-live handler refreshes in the same frame (S3), so the state is fresh for the rebuild after an input.
- Workaround in place: `hovered`/`pressed`/`focus_visible` are `false` and documented; the skin paints those
  three with Rune's own tracks — `hover()`/`hover_fill()`, `press()`/`press_fill()`/`press_scale(0.96)` and
  `focus_ring()` — which are exactly CSS `:hover`/`:active`/`:focus-visible` semantics and need no view run.
  Recommend D-CHROME use them (UI-613's press overlay and 0.96 scale, its 2 px ring, its 150 ms colour
  transitions) and treat `ButtonState.disabled` as the only state-driven variant (opacity 0.3, no pointer).
- Affected packages: I-BIND, D-CHROME.

---

# Notes (no interface change requested)

1. **Space activates at key-down.** `L/lightbox-close.tsx` is an HTML `<button>`: Return fires at key-down
   (and on auto-repeat, which `El::press_on_return` would *ignore*), Space at key-up. B-CHROME owns Return in
   `on_key` (repeats included, UI-110/UI-111) and leaves Space to Rune, which presses a focused button at
   key-down. Observable consequence: releasing Space after focus moved away still activates in Rune and not
   in Chromium; holding Space activates 0–1 frame earlier. Everything the specs assert (activation kind,
   `focusVisible` hint, disabled behaviour) matches. Candidate for `docs/DEVIATIONS.md` (F-SIGNOFF owns it).
2. **No `aria-atomic`.** Rune has `LiveRegion::Polite` (which `role("status")` implies) but no atomic flag.
   Counter and Caption publish a single text value replaced whole, which is what atomic means for them; the
   a11y tree reports `live-polite` and the new name/value (asserted in the package tests).
3. **`data-has-caption` has no Rune counterpart.** `Caption`'s `has_caption` is observable as the element's
   text/value being non-empty (and, for the core, as `ViewState.caption`); STY-021's marker attribute is a
   DOM-only requirement.
4. **Focus on click (UI-208).** The button asks for focus itself (`tx.focus(key, false)`) on a *pointer*
   activation, mirroring Chromium; `Cx::web_focus()` remains the app-wide switch the demo should set, and the
   two agree (no ring either way).

5. **No nested-Zoom binding on `Button`.** `L/lightbox-zoom-in.tsx:33-36` binds to an enclosing
   `Lightbox.Zoom` when nested and to the active slide's zoom otherwise. The frozen `Button` builder only has
   `label/child/style`, and keys are one per control (`keys::control`), so a button placed inside every Slide's
   Zoom (or one capsule per slide) would both target the active zoom and collide on keys
   (`ramka/zoom-in#dup1`). The homepage mounts one global capsule against the active slide, which the current
   surface covers exactly; if a consumer needs per-Zoom buttons, add
   `Button::for_zoom(&lb, index, ControlId)` that registers a per-slide key/control (e.g.
   `keys::control(c)` + `-{index}`) and emits the same action at integration.
