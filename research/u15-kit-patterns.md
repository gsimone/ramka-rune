# Reusable components on Rune (rune-kit / rune-knobs)

**Checkout note:** `/Users/gsimone/Projects/ramka-rune/reference/rune` does not exist on this machine. Everything below was read from the live `dev` checkout at **`$R = /Users/gsimone/Projects/00.Anomaly/rune`** (HEAD `cbe9519`, branch `dev`), which contains `crates/rune-kit` and `crates/rune-knobs`.

---

## 1. Topology

`crates/rune-kit/src/lib.rs:1-42` is the whole map. Components sit in five folders by capability — `containers/`, `controls/`, `overlays/`, `feedback.rs`, plus standalone `scroll_bar.rs`, `tree/`, `shell/`, `diff/`, `markdown/`, `image_zoom/`, `zoom_pan/`. Each folder's `mod.rs` doc-comments what belongs there (`overlays/mod.rs:1`: "Anchored and modal overlay surfaces"; `controls/mod.rs:1`: "Interactive form and action controls"; `containers/mod.rs:1`: "Disclosure, data-display and container components").

`lib.rs` is a flat, sorted re-export list with one item per line (`lib.rs:44-215`) — files are `pub(crate) mod` and only names the app needs are re-exported (`AGENTS.md` "Changes"). The token schema lives here too (`tokens/kit.rs:359` `Kit`): `k.c` (Palette), `k.ty` (Type), `k.radius`, `k.motion`, `k.glyph`, `k.elevation`, `k.metrics`. **Components never name a raw colour, size or font** (`tokens/kit.rs:1-3`). A second theme crate fills a `Kit`; `Kit::neutral(dark)` (`tokens/neutral.rs:17`) renders everything on core tokens.

Everything above `rune-kit` in the dependency order: `rune` → `rune-kit` → themes / `rune-knobs` (`AGENTS.md`).

---

## 2. The one component shape

Every component is a **consuming builder that ends in `.build(...)` returning `El`** (never a handle, never `&mut self` after construction):

```rust
pub struct Collapsible {            // crates/rune-kit/src/containers/collapsible.rs:16
    title: String, open: bool, ghost: bool, /* … */ state: State, acts: Acts,
}
impl Collapsible {
    pub fn new(title: impl Into<String>, open: bool) -> Collapsible { … }
    pub fn ghost(mut self) -> Self { … }                         // bool shorthand
    pub fn arrow_end(mut self) -> Self { … }
    pub fn trailing(mut self, e: El) -> Self { … }                // slot
    pub fn child(mut self, c: El) -> Self { … }                   // slot
    pub fn on_toggle<S: 'static>(mut self, f: impl Fn(&mut S) + 'static) -> Self { … }
    pub fn build(self, k: &Kit) -> El { … }
}
```

Idioms, all consistently applied:

* **`new(key, …)` when instances coexist** — `Dialog::new(key, title)` (`overlays/dialog.rs:25`), `Popover::new(key)` (`overlays/overlay.rs:252`), `Slider::new(key, value)` (`controls/slider.rs:197`). Key-less `new(payload)` for singular controls — `Button::new(label)`, `Switch::new(on)`, `TextInput::new(&edit)` (`controls/text_input/mod.rs:542`). The key becomes the DOM id prefix: `{key}-trigger`, `{key}-content`, `{key}-scrim` (`overlays/overlay.rs:141-152`), `{key}-dialog` (`overlays/dialog.rs:116`).
* **Options are nouns**, `mut self -> Self`, no `set_` prefix; booleans take an argument *or* are a bare verb (`ghost()`, `fit()`, `flat()`).
* **Two event forms, always**: `on_x(f: impl Fn(&mut S))` and `on_x_tx(f: impl Fn(&mut S, &mut Tx))`. The `_tx` variant exists so the callback can focus, scroll, animate or announce *in the same commit* (`overlays/overlay.rs:339-359`).
* **Style escape hatch**: `build(&Kit)` for themed, plus `render(&Style, …)` / `*_styled(style)` for kit-less use — `Tooltip::render(&TooltipStyle, layer)` (`overlays/overlay.rs:696`), `scroll_bar_styled` (`scroll_bar.rs`), `TooltipStyle::neutral(dark)` (`overlays/overlay.rs:520`).
* **`State` forcing** for galleries/tests: `.state(State::Hover|Pressed|Focus|Disabled)` (`lib.rs:220-228`); the `state_setters!` macro (`controls/mod.rs:8-30`) generates `state()`/`disabled()` so every control does it identically.
* **Disabled drops handlers.** Handlers are not attached directly; they are queued in `Acts` (`lib.rs:243-264`) and applied at build time only if enabled:

```rust
pub(crate) struct Acts(Vec<Apply>);   // Apply = Box<dyn FnOnce(El) -> El>
impl Acts {
    pub(crate) fn press<S: 'static>(&mut self, f: impl Fn(&mut S) + 'static);
    pub(crate) fn press_tx<S: 'static>(&mut self, f: impl Fn(&mut S, &mut Tx) + 'static);
    pub(crate) fn apply(self, mut e: El, enabled: bool) -> El;
}
```

Doc comments carry **doctests**; every public builder method that isn't obvious has a runnable ```` ``` ```` example (e.g. `overlays/dialog.rs:42-53`). That is the de-facto API contract test.

---

## 3. Generic over the app's `State` — four techniques, pick by cost

**(a) Generic method, concrete struct (default).** The struct is not generic; only the handler method is. Cheap to call, but each `S` monomorphizes the closure into `build`:

```rust
pub fn on_close<S: 'static>(mut self, f: impl Fn(&mut S) + Clone + 'static) -> Self {
    let button = f.clone();
    self.button = Some(Box::new(move |e| e.on_press(button)));
    self.close  = Some(Box::new(move |e| e.modal(true, f)));   // Box<dyn FnOnce(El)->El>
    self
}
```
`overlays/dialog.rs:80-86`. Note the trick: the closure is erased into a `Box<dyn FnOnce(El) -> El>` immediately, so the *struct* stays non-generic while the *call site* is generic.

**(b) Struct generic over `S`, state reached through a "lens".** Used when the component owns real gesture state and needs many handlers over one state object — `Preview<S>`, `Stage<S>`, `Canvas<S>`:

```rust
type Lens<S> = Rc<dyn for<'a> Fn(&'a mut S) -> &'a mut ImageZoom>;   // image_zoom/mod.rs:305
pub struct Preview<S> { core: PreviewCore, handlers: PreviewHandlers<S> }

impl<S: 'static> Preview<S> {
    pub fn new(lens: impl for<'a> Fn(&'a mut S) -> &'a mut ImageZoom + 'static,
               natural: [f32; 2], image: El) -> Preview<S> { … }        // :477
    pub fn on_close(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self;
    pub fn on_key(mut self, f: impl Fn(&mut S, &KeyEvent, &mut Tx) -> bool + 'static) -> Self;
    pub fn build(self, zoom: &ImageZoom, k: &Kit, window: [f32; 2], reduced_motion: bool) -> El;
}
```
The HRTB `for<'a> Fn(&'a mut S) -> &'a mut T` is the canonical lens signature — the same shape as `TextInput::on_edit` (`controls/text_input/mod.rs:693`) and `Canvas::new` (`zoom_pan/canvas.rs:46`). `test/closure_builders.rs:1-3` exists purely to guarantee these accept fn items, fn pointers, non-capturing *and* capturing closures.

**(c) Type-erased binder (perf escape hatch).** `controls/number_field/bind.rs:1-80` erases `S` to `dyn Any` so the builder and layout compile **once** instead of per app state:

```rust
pub(super) type Erased = dyn Any;
pub(super) type LensFn = Rc<dyn for<'a> Fn(&'a mut Erased) -> &'a mut NumberFieldState>;
pub(super) fn erase_lens<S: 'static>(f: impl for<'a> Fn(&'a mut S) -> &'a mut NumberFieldState + 'static) -> LensFn {
    Rc::new(move |s| f(state::<S>(s)))
}
pub(super) fn typed<S: 'static>() -> Rc<dyn Bind> { Rc::new(Typed::<S>(PhantomData)) }
```
`state::<S>` does `downcast_mut::<S>().expect(MIXED)` where `MIXED = "NumberField: on_edit and callbacks must take the same state type"` — the documented rule for every component: **all callbacks of one instance must share one `S`**, enforced at runtime, not compile time.

**(d) Plain `fn` pointer lens when the builder must be `'static`/non-generic across a table.** `rune-knobs`: `pub fn side<S: 'static>(page: El, k: &Knobs, groups: &'static [Group], st: Style, lens: fn(&mut S) -> &mut Knobs) -> El` (`crates/rune-knobs/src/side.rs:37`; same for `view.rs:30,107,114`). A `fn` pointer, not a closure, keeps the entry point minimal and copyable; `rune_knobs::side_key` returns `impl Fn(&mut S, &KeyEvent, &mut Tx) -> bool` (`lib.rs:732`) to hand straight to `AppSpec::on_key`.

---

## 4. Where state lives

**In the app's state, always** — a component never keeps authoritative state across builds.

| Owner | Type | Given to the builder as |
|---|---|---|
| app | `ImageZoom` (`image_zoom/mod.rs:60`) | `&s.zoom` + lens |
| app | `StageZoom`, `ZoomPan` | `&s.stage` + lens |
| app | `ToastStack<O>` (`overlays/toast/stack.rs:43`) | app steps it, renders `entries()` at `place()` |
| app | `TableState`, `TreeModel<T>`, `PaneState`, `ComboboxState`, `TextEdit`, `Knobs` | `&` / lens |
| app | `NumberFieldState` (`controls/number_field/mod.rs:25`) | `new(&s.num)` + `on_edit(lens)` |

The struct is a **per-build descriptor** of that state (`open`, `value`, `labels`, closures). Anything mutable inside it is only *ephemeral measurement* for the current build, held in `Cell<T>` fields on the state object: `ImageZoom { bounds: Cell<ZoomBounds>, fit_ratio: Cell<f32>, reduced_motion: Cell<bool>, pan: Live<[f32;2]> }` (`image_zoom/mod.rs:60-70`). Same in `ZoomPan` (`zoom_pan/mod.rs:87-94`).

60 Hz / gesture-rate values live in **`Live<T>`** (`crates/rune-core/src/live.rs:140`: cloneable, lock-free, `set`/`snap`/`get`/`smooth(spring)`), bound to the element with `El::live_offset(&live)` and friends (`crates/rune/src/el.rs:526`). This is what makes panning free: the image is `el().absolute(x, y).size(w, h).live_offset(&zoom.pan)` (`image_zoom/mod.rs:410`) and every pan/glide frame writes `pan.set(..)` and calls `tx.live_only()` — **zero view rebuilds**.

Note the small wart: `Preview::build(&s.zoom, &kit, …)` takes the state **again** as an argument while the builder also holds the lens (`image_zoom/mod.rs:527`, test at `tests/integration/image_zoom.rs:20`). Two sources of the same object; the lens is for handlers, the `&ImageZoom` for reading geometry during build.

---

## 5. Per-frame ticking

The component exposes

```rust
pub fn poll(&mut self, now: f64, tx: &mut Tx) -> bool   // image_zoom/mod.rs:111
```

* returns `true` while it is still animating (view must run again), `false` when idle;
* requests the next frame itself with `tx.wake_after(Duration::ZERO)` (`:117`, and `Effect::Frames` at `:184`);
* cheap early-out: `pub fn gliding(&self) -> bool { matches!(self.state, State::Gliding { .. }) }` (`:105`) so an app that polls unconditionally pays one bool.

The app wires it with `AppSpec::poll` (`crates/rune/src/tooling.rs:44`):

```rust
pub poll: Option<fn(&mut S, f64, &mut Tx) -> bool>,          // "Return true when state changed"
// in tests:
rt.poll = Some(|s: &mut App, now, tx| s.zoom.poll(now, tx)); // tests/integration/image_zoom.rs:54
```

`poll` runs at the start of every frame before input routing, and repeats up to 4 rounds after any non-`live_only` handler (`tooling.rs:35-43`). Rules from `AGENTS.md` "Performance": poll returns true **only** when visible state changed; use `tx.instant()` for direct-manipulation, `tx.live_only()` for transform-only frames, `tx.motion(spring)` to set the commit's spring.

Components with *timers* use the state-machine idiom instead: one `enum State`, one `fn step(state, Event) -> Effects<Effect>` (`ToastStack::step`, `overlays/toast/stack.rs:189`; `stage_step`, `image_zoom/stage.rs:54`), and the app converts the effects to `wake_at`/`wake_after`. `ImageZoom` is the hybrid: `gesture::step` for the machine, `glide.step(dt)` for the springs.

---

## 6. Customisation surface (in priority order)

1. **`Kit` tokens** — global theme (`k.c.*`, `k.ty.*`, `k.radius.*`, `k.motion.*`, `k.glyph.*`, `k.elevation.*`).
2. **`Kit::metrics`** — per-component geometry, all `Option<T>` defaulting to `None` (keep built-ins). Each metrics type has `::kit(&k)` so you write `SegmentedMetrics { height: 24.0, ..SegmentedMetrics::kit(&k) }` (README:58-71). Applies to overlays too: `DialogMetrics`, `PopoverMetrics`, `MenuMetrics` (`lib.rs:186-200`).
3. **Per-instance builder options** — `.width(f32)`, `.gutter(f32)`, `.placement(Placement)`, `.backdrop_blur(f32)`, `.surface_fill(Color)`, `.padding(f32)`.
4. **Slots** — `.child(El)` (repeatable, ordered body), `.children(iter)`, `.trailing(El)`, `.lead(El)`, `.trigger(El)`, and *element factories*: `Button::label_with(|font, ink| El)` (`README:220`), `DiffView::file_header(|s, file, collapsed| El)`, `DiffView::annotation(|s, a| El)`.
5. **Localisation** — never hard-code English: `rune::labels::label(rune::Label::Close)` (`overlays/dialog.rs:105`), `.labels(..)` / `.label(..)` / `labels(|DiffLabel| -> Option<String>)` overrides (README:647).

---

## 7. Overlay / portal contract (relevant to a full-window lightbox)

Two shapes coexist:

* **Layer portal** — `build(&kit, &mut layer) -> El` returns the *trigger* in place and pushes content + scrim into `layer`; the view ends with `root(base, layer)` (`lib.rs:303-310`), which stacks overlays above the base in paint and hit order. Used by `Dialog`, `Popover`, `Menu`, `Select`, `Tooltip`, `Toast` (README:83-84). `Dialog::build` is the reference implementation (`overlays/dialog.rs:87-128`): scrim element + centred layer + panel with `.role("dialog").label(..)`, then
  ```rust
  (Some(close), false) => close(panel).modal_click_outside(self.outside),  // focus trap + Esc + outside
  _ => panel.modal_trap(),                                                // trap only
  ```
* **Self-mounting full-window child** — `Preview` returns one absolute `0,0 w_full h_full` element and applies the modal itself: `el().key(KEY).absolute(0,0).w_full().h_full().focusable(true).no_focus_ring()` then `.modal_tx(false, |s, tx| if owns_escape { fit } else { close })` (`image_zoom/mod.rs:342-357, 422`). This is the pattern a lightbox should copy: it needs its own key handling (`on_key`) *before* Escape, which the modal wrapper composes cleanly.

---

## 8. Testing

Three layers, no mocking framework:

**Unit tests beside the source**, wired by `#[cfg(test)] #[path = "dialog_tests.rs"] mod tests;` (`overlays/dialog.rs:131-133`) — files live at `src/overlays/dialog_tests.rs`, `src/scroll_bar/tests.rs`, `src/image_zoom/stage_tests.rs`. Kept under 1,000 lines (`AGENTS.md`).

**Integration tests** in `tests/integration/*.rs` against a headless `Runtime`:

```rust
let mut rt = Runtime::new(State { dialog: true, .. }, view, (1400.0, 800.0), Env::new(true, 1.0));
rt.frame(0.0);
let (x, y) = rt.find("choice-trigger").unwrap();
rt.pointer_down(x, y); rt.pointer_up(x, y); rt.frame(0.0);
let panel = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("dialog-dialog")).unwrap();
assert!(!option.inert);
```
`tests/integration/dialog_select.rs:28-48`. Shared helpers in `tests/integration/support.rs`: `find(rt, key)`, `find_all`, `press(rt, Key::…)`, `tick`, and `settle(rt, dt, max_frames)` which runs until `!rt.frame(dt) && rt.wake_deadline().is_none()` — the correct way to wait out springs, hover delays and `wake_after` timers (`support.rs:40-50`).

**A11y goldens**: `tests/a11y/main.rs:1-6` — each component's tree from `Runtime::accessibility_json` (role, name, value, states) compared to `tests/a11y/golden/<component>.json`; `RUNE_BLESS=1` rewrites.

Also: doctests are compiled (`cargo test -p rune-kit`), and gallery scenes (`examples/kit-gallery`) are pixel-diffed against Storybook (`scripts/kit-diff.py`, README:667-692).

---

## 9. What Rune cannot do for a lightbox (and the workaround)

* **No scroll-snap / paging primitive.** Grep for `snap` in `crates/rune/src/el/scroll.rs` returns only `pixel_snap` and motion "snap" — there is no CSS `scroll-snap-type`. A horizontally swipeable strip must be hand-driven: `El::scroll_x()` viewport + `.on_scroll_offset(|ScrollPos| …)` to derive the page, or (better, and what `Preview` does for the zoom bar) hold the index yourself and call **`Tx::scroll_to(key, x, y)` / `scroll_to_instant`** (`crates/rune/src/el/tx.rs`-adjacent `el/tx/scroll.rs:119,139`) on the strip key when the index changes. Snap = rounding the target to `index * slide_width` before calling it.
* **No generic gesture recogniser to compose.** Pinch is `on_magnify` and is `cfg!(target_os = "macos")`-only (`image_zoom/mod.rs:332-334`); elsewhere a pinch is Ctrl/Cmd + `on_wheel` (`:249-251`). A lightbox must handle `on_drag` (fields: `phase, x, y, w, h, start_x, start_y, dx, dy, data, clicks`, `Drag::direction()` for RTL — `crates/rune/src/el/handlers.rs:255-303`) for horizontal page swipes *and* delegate vertical drags to zoom-panning; the two are disambiguated by hand (axis lock from `dx`/`dy` at the threshold, as `stage.rs:16` `DRAG_THRESHOLD` does).
* **`El::matched(id)` cannot be scrubbed.** Shared-element morph (`crates/rune/src/el/motion.rs:311`) works only when an element with `id` leaves and another with `id` mounts **in the same commit**, then springs; there is no API to drive the interpolation from a finger, and under Reduce Motion it does not match at all (`motion.rs:305-310`). So pull-down-to-dismiss must interpolate manually (a `Live<[f32;2]>` + `.live_scale`/`.live_opacity`, or an `El::transition`), not via `matched`.
* **`matched` lifts the flight above the whole window** while it flies (unless `.matched_in_place()`); with an overlay layer mounted via `root()`, ensure the destination slide is in the top layer or the flight will be painted under it.
* **No carousel/list component with per-item state.** `ToastStack<O>` (`overlays/toast/stack.rs`) is the only "collection with identity + timers" in the kit and is the right model: app owns `Vec<Entry>`, component renders. `List`/`Table` are virtualised *reading* components, not paging ones.
* **One modal focus trap at a time** — dialogs stack (`overlays/dialog.rs:1-4`), so a lightbox while a dialog is open must be a child of the dialog, not a sibling.
* **`Preview` is single-image** (`image_zoom/mod.rs:1-8`) and already gives zoom/pan/double-click/Esc-fits/⌘± — reuse `ImageZoom` per slide rather than re-implementing, and add `on_key` for ←/→ (`Preview::on_key`, `:495`, is designed exactly for "arrows that step through a gallery").

---

## 10. `Lightbox` API template (in-idiom)

```rust
//! crates/rune-kit/src/lightbox.rs — full-window gallery: morph from a thumbnail, swipeable
//! slides, per-slide zoom, pull-down to dismiss, thumbnail strip, counter and captions.
//! The app owns a `LightboxState`; `Lightbox` borrows a lens to it. Call
//! [`LightboxState::poll`] from `AppSpec::poll`.

use std::rc::Rc;
use rune::{Directory, Drag, El, KeyEvent, Live, Tx, el, row, text};
use crate::{ImageZoom, Kit, Transition};

/// Where focus goes when the lightbox opens, and the key that returns it to the trigger.
pub const KEY: &str = "lightbox";

pub struct LightboxState {
    pub index: usize,
    /// One zoom per slide, so stepping back restores the slide's own framing.
    zoom: Vec<ImageZoom>,
    /// The thumbnails' horizontal offset, drawn as a live value (no view rebuilds per swipe).
    strip: Live<f32>,
    /// Pull-down distance, drawn as a live offset while the finger moves.
    pull: Live<f32>,
    dismissed_at: Option<f64>,
}

impl LightboxState {
    pub fn new(count: usize) -> LightboxState;
    pub fn index(&self) -> usize;
    pub fn zoom(&self) -> &ImageZoom;                                  // the current slide's
    pub fn go(&mut self, to: usize, tx: &mut Tx);                      // clamps, resets the slide zoom,
                                                                       // scroll_to_instant(STRIP_KEY, x, 0)
    pub fn poll(&mut self, now: f64, tx: &mut Tx) -> bool;             // glides + pull spring; wakes itself
    pub fn owns_escape(&self) -> bool;                                 // zoomed → Escape fits first
}

pub struct Lightbox<S> {
    lens: Rc<dyn for<'a> Fn(&'a mut S) -> &'a mut LightboxState>,
    slides: Vec<El>,               // one element per slide, already keyed by the app
    captions: Vec<El>,             // parallel to slides; empty = none
    thumbs: Vec<El>,               // parallel; empty = no strip
    index: usize,
    show_counter: bool,
    show_captions: bool,
    morph_id: Option<Rc<str>>,     // El::matched id shared with the thumbnail
    labels: Option<[String; 3]>,   // previous, next, close
    motion: Option<Transition>,    // the open/close transition, else k.motion.overlay
    close: Option<Rc<dyn Fn(&mut S, &mut Tx)>>,
    change: Option<Rc<dyn Fn(&mut S, usize, &mut Tx)>>,
    key: Option<Rc<dyn Fn(&mut S, &KeyEvent, &mut Tx) -> bool>>,  // runs before ←/→/Escape/⌘±
}

impl<S: 'static> Lightbox<S> {
    pub fn new(lens: impl for<'a> Fn(&'a mut S) -> &'a mut LightboxState + 'static,
               slides: impl IntoIterator<Item = El>) -> Lightbox<S>;

    pub fn captions(mut self, captions: impl IntoIterator<Item = El>) -> Self;
    pub fn thumbnails(mut self, thumbs: impl IntoIterator<Item = El>) -> Self;   // slot
    pub fn counter(mut self, on: bool) -> Self;                                  // "3 / 12"
    pub fn morph(mut self, id: impl Into<String>) -> Self;                       // → El::matched(id)
    pub fn labels(mut self, prev: impl Into<String>, next: impl Into<String>, close: impl Into<String>) -> Self;
    pub fn motion(mut self, t: Transition) -> Self;
    pub fn on_close(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self;
    pub fn on_change(mut self, f: impl Fn(&mut S, usize, &mut Tx) + 'static) -> Self;
    pub fn on_key(mut self, f: impl Fn(&mut S, &KeyEvent, &mut Tx) -> bool + 'static) -> Self;

    /// `view` is the state again for reading geometry during build, as `Preview::build` does.
    pub fn build(self, view: &LightboxState, k: &Kit, window: [f32; 2], reduced_motion: bool) -> El;
}
```

App side, i.e. what the README "Use" section would show:

```rust
let lb = Lightbox::new(|s: &mut App| &mut s.lightbox, slides)
    .thumbnails(thumbs)
    .morph(format!("photo-{}", s.lightbox.index()))
    .counter(true)
    .on_change(|s: &mut App, i, tx| s.lightbox.go(i, tx))
    .on_close(|s: &mut App, tx| s.viewing = false)
    .build(&s.lightbox, &k, cx.window_size(), cx.is_reduced_motion());

// AppSpec { poll: Some(|s, now, tx| s.lightbox.poll(now, tx)), .. }
```

Implementation notes to keep it honest with the kit:
`build` = `el().key(KEY).absolute(0,0).w_full().h_full().focusable(true).no_focus_ring().modal_tx(false, close)`, one `body` child holding `slides[index]` (each carrying `.matched(morph_id)` only for the *destination* slide, so the outgoing thumbnail → incoming slide pair matches in the open commit), a `row().pin(..)` bar with counter/captions/close, and a `scroll_x` strip whose key `Tx::scroll_to`s on index change. All handler state transitions go through `LightboxState` methods taking `&mut Tx` so the same code runs from pointer, keyboard and assistive actions.