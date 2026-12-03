# RUNE-NOTES: building the ramka lightbox on Rune

A checked reference for porting ramka (React lightbox) to Rune. It is organised by what the lightbox needs.

- **Rune checkout:** `/Users/gsimone/Projects/00.Anomaly/rune`, `HEAD = cbe95190fa10cd69a309ffa26fa9ed92f47721e7`, branch `dev`, remote `https://github.com/anomalyco/rune.git`. Below, `$RUNE` means this path. Do not edit it.
- **How this was checked:** every signature used here was grepped in `$RUNE` at that rev. File:line references point at that source. Where a research report (`research/u*.md`) was wrong, the source wins, and §1 lists the correction.
- **Parity rule:** the owner requires every interaction to be identical to ramka. That decides most choices here. Rune's built-in motion (springs, presence fades, matched flights, scroll momentum) is useful only where its maths can be made exactly ramka's. Everything else is ramka's own code, ported, driven from one per-frame hook, and drawn through `Live` bindings.

---

## 0. Verdicts at a glance

| Need | Verdict |
|---|---|
| Per-frame custom animation | **Supported.** Use `AppSpec::poll` + `Tx::wake_after(Duration::ZERO)` + `Live::snap`. This is the documented path (`el/tx.rs:229-240`). Port ramka's bezier, spring and physics code; don't use Rune's curves for anything that must match ramka. |
| Slide carousel | **Build it as a custom gesture-driven translate.** Don't use a native `scroll_x` viewport. Rune has no snap, no scroll-end callback, a fixed momentum model, and an offset you can only read from a callback (§9). |
| Thumbnail strip | **Use a custom translate too.** ramka's strip is already transform-driven (r12). |
| Overlay + focus trap + Esc | **Supported.** A full-window child mounted last on an unpadded root, with `.modal_tx(..)`, `role("dialog")`, `.autofocus()` and `on_key`/`on_key_preview` (§4). |
| Open/close morph | **Two options.** (A) `El::matched` + `matched_motion(Curve::tween(..))` gives roughly ramka's geometry for free. (B) An owned "flight" element driven by `live_rect` is needed for exact parity (keyframe sampling, counter-transform, radius track). **Recommendation: B, with A as the prototype.** |
| Pinch / wheel / drag / double-tap | Events exist, but the data is coarser than ramka's PointerEvents. There are no raw per-finger touches, no pointer type on `Drag`, and web wheel events are coalesced per rAF (§6, §13). Most of the "identical" risk is here. |
| Images | `ImageCache::file/url` + `pixels_fit`. Take natural sizes from metadata, not from decode (§5). |
| Headless tests | `Runtime::new` + `rt.poll = Some(..)`, virtual `dt`, scripted pointer/touch/wheel/magnify/key events, then assert `rt.presented(key)` rects (§11). |
| Web | Same crate builds a `cdylib`. Build with `$RUNE/scripts/web-build.sh`, copy `assets/` yourself, and pin `wasm-bindgen` to `=0.2.129` (§12). |

---

## 1. Corrections to the research reports

| Report | Claim | Source says |
|---|---|---|
| u01 §7 snippet | `Key::ArrowRight` / `Key::ArrowLeft` | The variants are `Key::Left`, `Key::Right`, `Key::Up`, `Key::Down`, `Key::Home`, `Key::End`, `Key::Escape` and `Key::Text(String)` (`crates/rune-edit/src/keys.rs:160-185`). |
| u01 §7.1 | Use `rune_motion::VelocityTracker` | It is **not** re-exported by `rune`. `rune` re-exports only selected `rune_motion` items (`crates/rune/src/lib.rs:399-427`, which has no `VelocityTracker`, `Animated` or `rubber_band`). You would need a `rune-motion` git dep at the same rev. Don't use it anyway: ramka has its own velocity estimators. |
| u01 §7.14, u05 §10 | "No per-frame animation callback" | Strictly true: there is no per-element tick. But `poll` + `wake_after(ZERO)` is the documented per-frame driver (`el/tx.rs:233-236`). |
| u05 §3 | "There is no `ZoomIn`/`ZoomOut` cursor" | **Wrong.** `Cursor::ZoomIn`, `Cursor::ZoomOut` and `Cursor::Hidden` exist (`crates/rune/src/input/cursor.rs:168,171,192`). |
| u15 §9 | "Pinch is `on_magnify` and is `cfg!(target_os = "macos")`-only" | Only **rune-kit** gates it that way. Core `El::on_magnify` (`input/canvas_input.rs:298`) receives macOS trackpad pinch, touchscreen pinch, and Ctrl+wheel on every platform (`runtime/input/gesture.rs:383-401`). |
| u15 §10 | `cx.window_size()` | Doesn't exist. Use `cx.layout_size("<root key>")` (`runtime/layout_read.rs:351`). |
| u13 §1 | `layout_size` is `None` on the very first run | The doc says it "settles on the first layout … so the first frame already has the right value" (`layout_read.rs:328-333`). The view re-runs inside the first frame. Keep an `unwrap_or` fallback anyway. |
| u14 §12, u03 | Slides inside a `.scroll_x()` strip | This conflicts with the parity verdict in §9. Don't do it. |
| u01 §6 / u05 | `Drag` velocity / pointer type | Confirmed absent. `Drag` has no velocity, and it does not say whether the pointer is touch or mouse (`el/handlers.rs:255-282`). `Tx::touch_tap()` exists only in press handlers (`el/tx/press.rs:40`). |
| u12 | Patch list has 9 entries, wasm-bindgen is 0.2.129 | **Confirmed**: `git show cbe9519:Cargo.toml` and `Cargo.lock:5339-5340`. |
| u07 | `Live::get()` returns the last *published* value, not the smoothed sample | Confirmed (`crates/rune-core/src/live.rs:207`). |
| (new) | Elements have no fade by default | **Wrong in the other direction.** Every element has a default `Transition::opacity()` (0.3 s in, 0.24 s out) in animated commits (`el/motion.rs:227-246`). Unless you suppress it, mounts and unmounts fade. This is a parity trap (§7.6). |

---

## 2. Project and Cargo setup

### 2.1 Layout

```
ramka-rune/
  Cargo.toml            # workspace root (below)
  rust-toolchain.toml   # copy of Rune's
  ramka/                # library crate `ramka`
  demo/                 # app crate `ramka-demo`: lib (cdylib+rlib) + tiny main.rs
    assets/*.jpg        # the 14 homepage photos (r15 §1)
```

### 2.2 `rust-toolchain.toml` (copied from `$RUNE/rust-toolchain.toml:1-4`)

```toml
[toolchain]
channel = "1.99.1"
components = ["clippy", "rustfmt"]
targets = ["wasm32-unknown-unknown"]
```

Rune uses edition 2024 and let-chains (`$RUNE/Cargo.toml` `[workspace.package] edition = "2024"`).

### 2.3 Root `Cargo.toml` (exact)

Cargo doesn't pass `[patch.crates-io]` on from a dependency. Each of the 9 entries must sit in **our** root and use the **same URL and rev** as `rune`. Otherwise Rune's types don't unify. The list below matches `git -C $RUNE show cbe9519:Cargo.toml` (the `[patch.crates-io]` table: wgpu-hal, naga, winit, sctk-adwaita, parley_engine, accesskit_windows, accesskit_atspi_common, accesskit_unix, accesskit_macos). The doc snippet in Rune's README lists only 8 and omits `accesskit_unix`. Trust the manifest. The consumer form `{ git, rev }` is exactly what `rune new` emits (`crates/rune-cli/src/new.rs:180-201`).

```toml
[workspace]
resolver = "3"
members = ["ramka", "demo"]

[workspace.package]
version = "0.1.0"
edition = "2024"
license = "MIT"

[workspace.dependencies]
rune = { git = "https://github.com/anomalyco/rune", rev = "cbe95190fa10cd69a309ffa26fa9ed92f47721e7" }
# Must equal the wasm-bindgen-cli you install; Rune's own lock has 0.2.129 (Cargo.lock:5339-5340).
wasm-bindgen = "=0.2.129"

# Cargo does not inherit [patch.crates-io] from dependencies; same URL + rev as `rune`.
[patch.crates-io]
wgpu-hal               = { git = "https://github.com/anomalyco/rune", rev = "cbe95190fa10cd69a309ffa26fa9ed92f47721e7" }
naga                   = { git = "https://github.com/anomalyco/rune", rev = "cbe95190fa10cd69a309ffa26fa9ed92f47721e7" }
winit                  = { git = "https://github.com/anomalyco/rune", rev = "cbe95190fa10cd69a309ffa26fa9ed92f47721e7" }
sctk-adwaita           = { git = "https://github.com/anomalyco/rune", rev = "cbe95190fa10cd69a309ffa26fa9ed92f47721e7" }
parley_engine          = { git = "https://github.com/anomalyco/rune", rev = "cbe95190fa10cd69a309ffa26fa9ed92f47721e7" }
accesskit_windows      = { git = "https://github.com/anomalyco/rune", rev = "cbe95190fa10cd69a309ffa26fa9ed92f47721e7" }
accesskit_atspi_common = { git = "https://github.com/anomalyco/rune", rev = "cbe95190fa10cd69a309ffa26fa9ed92f47721e7" }
accesskit_unix         = { git = "https://github.com/anomalyco/rune", rev = "cbe95190fa10cd69a309ffa26fa9ed92f47721e7" }
accesskit_macos        = { git = "https://github.com/anomalyco/rune", rev = "cbe95190fa10cd69a309ffa26fa9ed92f47721e7" }

# Same as `rune new` emits (new.rs:215-217); only needed for `rune dev` hot mode.
[profile.rune-hot]
inherits = "dev"
debug = 0
incremental = true
[profile.rune-hot.package.png]
opt-level = 3
[profile.rune-hot.package.fdeflate]
opt-level = 3
```

- Default `rune` features (`png`, `svg`, `embedded-fonts` = Inter, `accessibility`, …) are what we want. Inter is also the homepage font (r15 §0).
- Optional: copy `$RUNE/Cargo.lock` to the root before the first build. Cargo keeps compatible pins and prunes the rest, so third-party crates start at the versions Rune was tested with.
- Every Rune bump means editing 10 `rev`s. After `cargo check`, look for warnings like ``Patch `…` was not used``.

### 2.4 Member manifests

`ramka/Cargo.toml`:

```toml
[package]
name = "ramka"
version.workspace = true
edition.workspace = true
license.workspace = true

[dependencies]
rune.workspace = true
```

`demo/Cargo.toml` follows the same shape as `$RUNE/examples/web-hello/Cargo.toml:1-14`:

```toml
[package]
name = "ramka-demo"
version.workspace = true
edition.workspace = true
license.workspace = true

[lib]
crate-type = ["cdylib", "rlib"]      # web-build.sh picks the single cdylib

[features]
hot = ["rune/hot"]                   # only for `rune dev`; never on wasm
webgl = ["rune/webgl"]               # wasm: WebGL2 fallback when WebGPU is missing

[dependencies]
rune.workspace = true
ramka = { path = "../ramka" }

[target.'cfg(target_arch = "wasm32")'.dependencies]
wasm-bindgen.workspace = true
```

`demo/src/main.rs` is one line, like `examples/web-hello/src/main.rs:3`:

```rust
fn main() { ramka_demo::start(); }
```

`demo/src/lib.rs` entry follows `examples/web-hello/src/lib.rs:99-126`:

```rust
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen(start))]
pub fn start() {
    rune::App::new(rune::AppSpec {
        setup: Some(setup),           // ImageCache with the waker (§5)
        poll: Some(poll),             // forwards to LightboxState::poll (§3, §7)
        ..rune::AppSpec::new("ramka", (1100.0, 760.0), init, view)
    })
    .run();                           // wasm: run() == try_run().unwrap() (app/run.rs:49-76)
}
```

### 2.5 Commands

```sh
cargo run -p ramka-demo                                   # native window
cargo test -p ramka                                        # headless tests (§11)
cargo run -p ramka-demo -- --snap out/open.png --settle --size 1100x760 --scale 2   # debug builds accept tooling flags
cargo check -p ramka-demo --target wasm32-unknown-unknown  # wasm compile gate
```

For the web, see §12.

---

## 3. App and component model, and the reusable-component idiom

### 3.1 Model (verified)

```rust
// crates/rune/src/tooling.rs:17-57
pub struct AppSpec<S: 'static> {
    pub title: &'static str, pub size: (f32, f32), pub min_size: Option<(f32, f32)>,
    pub init: fn() -> S,
    pub view: fn(&S, &mut Cx<S>) -> El,                   // fn pointer: cannot capture
    pub scenes: &'static [(&'static str, fn(&mut S))],
    pub fonts: &'static [&'static [u8]], pub families: (&'static str, &'static str),
    pub setup: Option<fn(&mut S, Waker)>,                 // :34
    pub poll: Option<fn(&mut S, f64, &mut Tx) -> bool>,   // :44  — THE per-frame hook
    pub on_key: Option<fn(&mut S, &KeyEvent, &mut Tx) -> bool>, // :48
}
impl<S> AppSpec<S> { pub fn new(title, size, init: fn() -> S, view: fn(&S, &mut Cx<S>) -> El) -> Self } // :54
pub fn run<S: 'static>(spec: AppSpec<S>)                  // :289
```

- One app state `S`. Handlers get `&mut S` and run between frames. A non-`live_only` handler re-runs `view`, which is then diffed and laid out.
- **Frame order** (`runtime/frame.rs:276-524`): `poll(clock)` (`:351-357`), then queued input handlers (`:379-421`), then follow-up polls if a non-live handler ran (`:426`), then commit (`:514`), then draw. Handlers in a frame see the **same clock** the poll just used. That makes interrupting an animation from a handler jump-free (§7.3).
- Element handlers are type-erased and downcast to the app's `S` at run time. A component registered with the wrong `S` panics: "handler registered for a different state type than the app's" (`el/handlers.rs`, the `drag_out` body).

### 3.2 The idiom: state in the app, a lens for handlers, `poll` forwarded

Use the shape rune-kit's stateful widgets use (`ImageZoom`/`Preview<S>`, `crates/rune-kit/src/image_zoom/mod.rs:60-123, 305, 477`):

1. All persistent state lives in a plain struct the **app** owns (`LightboxState`). The builder is a per-frame descriptor and keeps nothing between builds.
2. The builder is generic over `S` and holds a **lens** with the HRTB signature rune-kit uses everywhere: `for<'a> Fn(&'a mut S) -> &'a mut LightboxState`.
3. Each handler closure captures an `Rc` clone of the lens and forwards to a method on `LightboxState`. That method takes `&mut Tx`, so the same code runs for pointer, key and accessibility input.
4. Gesture-rate values live in `Live<T>` fields of `LightboxState`, bound with `.live_*`.
5. The component exposes `poll(&mut self, now, tx) -> bool`, and the app forwards `AppSpec::poll` to it. `poll` is a fn pointer, so a component can't register its own.

```rust
// ramka/src/lib.rs — shape only
use std::rc::Rc;
use std::time::Duration;
use rune::{Cx, Drag, El, KeyEvent, Live, Tx, WheelEvent, MagnifyEvent, el};

pub type Lens<S> = Rc<dyn for<'a> Fn(&'a mut S) -> &'a mut LightboxState>;

pub struct LightboxState {
    pub(crate) open: bool,
    pub(crate) index: usize,
    pub(crate) track_x: Live<[f32; 2]>,   // carousel translate
    pub(crate) backdrop: Live<f32>,       // backdrop opacity
    pub(crate) anims: Anims,              // ported ramka tweens/springs, clock-stamped
    pub(crate) reduced_motion: bool,      // copied from cx.is_reduced_motion() each build
    // gesture machines (pull, zoom session, slides lock, strip)…
}

impl LightboxState {
    /// Call from AppSpec::poll. True only when something the *view* reads changed.
    pub fn poll(&mut self, now: f64, tx: &mut Tx) -> bool {
        let busy = self.anims.step(now, &self.track_x, &self.backdrop); // Live::snap inside
        if busy { tx.wake_after(Duration::ZERO); }
        self.anims.take_structural_change()
    }
    pub(crate) fn drag(&mut self, d: &mut Drag, tx: &mut Tx) { /* state machine */ }
    pub(crate) fn wheel(&mut self, e: WheelEvent, tx: &mut Tx) -> bool { /* … */ true }
    pub(crate) fn magnify(&mut self, e: MagnifyEvent, tx: &mut Tx) -> bool { /* … */ true }
    pub(crate) fn key(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool { false }
}

pub struct Lightbox<S> { lens: Lens<S> /*, items, slots… */ }

impl<S: 'static> Lightbox<S> {
    pub fn new(lens: impl for<'a> Fn(&'a mut S) -> &'a mut LightboxState + 'static) -> Self {
        Lightbox { lens: Rc::new(lens) }
    }
    pub fn build(self, st: &LightboxState, cx: &mut Cx<S>) -> El {
        let (l1, l2, l3) = (self.lens.clone(), self.lens.clone(), self.lens.clone());
        el().key("ramka/content")
            .on_drag(move |s: &mut S, d: &mut Drag, tx: &mut Tx| (l1)(s).drag(d, tx))
            .on_wheel(move |s: &mut S, e: WheelEvent, tx: &mut Tx| (l2)(s).wheel(e, tx))
            .on_magnify(move |s: &mut S, e: MagnifyEvent, tx: &mut Tx| (l3)(s).magnify(e, tx))
            .live_offset(&st.track_x)
    }
}

// demo app
struct App { lb: ramka::LightboxState /*, cache, images… */ }
fn poll(s: &mut App, now: f64, tx: &mut rune::Tx) -> bool { s.lb.poll(now, tx) }
fn view(s: &App, cx: &mut rune::Cx<App>) -> rune::El {
    let page = rune::col().key("page") /* grid */;
    let mut root = rune::col().key("root").w_full().h_full().child(page); // NO padding on root
    if s.lb.is_mounted() { root = root.child(ramka::Lightbox::new(|s: &mut App| &mut s.lb).build(&s.lb, cx)); }
    root
}
```

Gotchas:
- `Preview::build(&s.zoom, …)` takes the state *again* for reading during the build. Do the same: the lens is for handlers, and `&LightboxState` is for reading.
- Write `.on_drag(move |s: &mut S, …|)` with the closure parameter types spelled out. Inference across the generic `S` sometimes fails otherwise.
- `_any` handler variants (`on_drag_any`, `on_wheel_any`, `el/handlers.rs:95`, `canvas_input.rs:266`) avoid `S` entirely, but then the state has to live outside `S` (`Rc<RefCell<…>>`). Headless tests can't inspect it then. Don't use them.
- Keys share one namespace with everything else in the window. Prefix them all (`"ramka/…"`). Duplicate sibling keys get renamed `key#dup1`, and a warning is printed (`el.rs:582-588`).

---

## 4. Overlay layer, input blocking, focus trap, keys

### 4.1 Layering facts

- There is no portal and no `position: fixed`. `absolute`/`pin` place an element relative to its **parent's padding box** (`el/layout/place.rs:149,162`). So mount the lightbox as the **last child of an unpadded, window-sized root**.
- Paint order and hit order are tree order. `.paint_order(i16)` is a sibling-only z-index (`el/motion.rs:148`). `.raise()` lifts a subtree above the whole window and gives it pointers first (`el/motion.rs:138`). Matched flights paint above the window by default (`el/motion.rs:300-310`).
- `.modal(..)` does **not** raise anything. Mount it last.

### 4.2 API (verified, `crates/rune/src/el/focus.rs`)

```rust
pub fn modal<S>(self, click_outside: bool, dismiss: impl Fn(&mut S) + 'static) -> Self               // :669
pub fn modal_tx<S>(self, click_outside: bool, dismiss: impl Fn(&mut S, &mut Tx) + 'static) -> Self   // :676
pub fn modal_trap(self) -> Self                       // :683  trap + inert, no Esc / outside dismissal
pub fn modal_wheel_outside(self, enabled: bool) -> Self   // :721 (off: outside wheels swallowed)
pub fn autofocus(self) -> Self                        // :565  modal's initial focus
pub fn focusable(self, enabled: bool) -> Self         // :202
pub fn keyboard_focus_only(self) -> Self              // :229
pub fn on_key<S>(self, f: impl Fn(&mut S, &KeyEvent, &mut Tx) -> bool + 'static) -> Self          // :143
pub fn on_key_preview<S>(self, f: impl Fn(&mut S, &KeyEvent, &mut Tx) -> bool + 'static) -> Self  // :196
pub fn focus_ring(self, width: f32, offset: f32, color: Color) -> Self   // :571
pub fn no_focus_ring(self) -> Self                    // :653
// app level: App::on_key_capture(fn(&mut S,&KeyEvent,&mut Tx)->bool)    // app/options.rs:282
// Tx: tx.focus(key, ring) (el/tx/focus.rs:40), tx.blur() (:31), tx.focused(), tx.text_focused(), tx.focus_within(key) (el/tx/keys.rs:72-102)
```

`.modal(..)` traps Tab and makes the background inert to pointer, hover, focus and accessibility. It dismisses on **unmodified Escape** through the `dismiss` callback and restores focus to the opener when unmounted (doc `focus.rs:659-668`). Only `role("dialog")`/`"alertdialog"` (or a plain group) report the modal state to assistive tech.

### 4.3 Shell (adapted from `examples/launcher/src/main.rs:261-281` and `rune-kit/src/image_zoom/mod.rs:420-423`)

```rust
let lb = el().key("ramka/root")
    .absolute(0.0, 0.0).w_full().h_full()
    .role("dialog").label(label)
    .focusable(true).no_focus_ring().autofocus()      // arrows work immediately
    .modal_tx(false, move |s: &mut S, tx: &mut Tx| (lc)(s).request_close(tx)) // Esc
    .on_key_preview(move |s: &mut S, e: &KeyEvent, tx: &mut Tx| (lp)(s).key_preview(e, tx)) // e.g. Esc while zoomed
    .on_key(move |s: &mut S, e: &KeyEvent, tx: &mut Tx| (lk)(s).key(e, tx))   // arrows, Home/End, +/-/0
    .child(el().key("ramka/backdrop").absolute(0.0, 0.0).w_full().h_full()
        .fill(Color::BLACK).live_opacity(&st.backdrop)        // childless: no offscreen layer
        .on_background_press_tx(move |s: &mut S, tx: &mut Tx| (lb)(s).backdrop_press(tx)))
    .child(content /* stage, slides, chrome, strip */);
```

Gotchas:
- A backdrop **outside** an active modal is inert, so its `on_press` never fires (u08 §2, `runtime/input/modal_focus_tests.rs:139-210`). Put it **inside**, as above. `on_background_press(_tx)` (`el/handlers.rs:55-62`) doesn't become a button and isn't a Tab stop.
- Presses don't bubble. Exactly one element takes a press: the innermost hit target with a handler. Elements without handlers aren't hit targets, so the press falls through to the nearest ancestor that has one. ramka's "letterbox / empty stage / decorative chrome still pull" behaviour follows from this for free. So does "buttons don't pull" (`PULL_IGNORED_TARGET_SELECTOR`, r08).
- `on_key` runs only while focus is on that element or a descendant, and it is **skipped while a text field has focus**. `on_key_preview` runs outermost-first, before the modal's Escape (routing order: `crates/rune/README.md:342-379`).
- macOS Tab visits only text fields and lists unless `App::tab_visits_controls(true)` is set (`app/options.rs:253`). ramka's buttons are Tab stops, so set it on the demo `App`.
- Opening a modal cancels active drags and presses, and clears hover (u08, `runtime/input/modal_focus.rs:214-220`).
- Scroll lock comes for free: outside wheels are swallowed while the modal is open (`focus.rs:702-721`).
- Web: `mod + r/l/t/w/n/f/g/=/+/-/0`, F5 and F12 are left to the browser unless a handler consumes them synchronously (u10 §6). ramka binds bare `+ = - _ 0` (r02 §5), which do reach Rune.

---

## 5. Images

### 5.1 API (verified)

```rust
// crates/rune-image/src/cache.rs
ImageCache::new(waker: Waker) -> ImageCache                                   // :38 native, :34 wasm
fn load(&self, bytes: impl Into<Arc<[u8]>>) -> Image                          // :59
fn load_scaled(&self, bytes, size_pt: f32, scale: f32) -> Image               // :116 (thumbnails)
fn file(&self, path: impl AsRef<Path>, size_pt: f32, scale: f32) -> Image     // :174 raster ignores size;
                                                                              //      on wasm the path is a page-relative URL
fn url(&self, url: &str, size_pt: f32, scale: f32) -> Image                   // from_url.rs:55 (web fetch; native: file:/paths only)
// crates/rune-image/src/image.rs
fn pixels(&self) -> &Pixels   // :39
fn size(&self) -> Option<[u32;2]>  // :41 device px of mip 0, None while pending
fn intrinsic_size(&self) -> Option<[f32;2]> // :69
fn is_ready(&self) -> bool // :105    fn error(&self) -> Option<&ImageError> // :106
// crates/rune/src/el/visuals/image.rs
fn pixels(self, &Pixels) -> El                       // :11 stretches
fn pixels_fit(self, &Pixels, SurfaceFit) -> El       // :22 Fit = contain, Fill = cover
fn surface_anchor(self, Align, Align) -> El          // :148 (Fill crop edge)
fn surface_unscaled(self, bool) -> El                // :168 1 texel : 1 device px
// layout: aspect_ratio(r) (el/layout.rs:48), aspect_fit(r) (:66)
```

### 5.2 Recipe

```rust
// setup (examples/matched/src/main.rs:136-138)
fn setup(s: &mut App, waker: rune::Waker) {
    let cache = s.cache.insert(rune::ImageCache::new(waker));
    s.images = PHOTOS.iter().map(|p| cache.file(asset(p.file), 0.0, 2.0)).collect(); // full-res raster
}
#[cfg(target_arch = "wasm32")]       fn asset(f: &str) -> String { format!("assets/{f}") }
#[cfg(not(target_arch = "wasm32"))]  fn asset(f: &str) -> String { format!("{}/assets/{f}", env!("CARGO_MANIFEST_DIR")) }

// view: a tile (centre object-cover, r15 §1)
el().key(format!("tile-{i}")).aspect_ratio(tile_ratio).radius(10.0).clip_rounded(10.0)
    .fill(neutral_100)                                   // the placeholder shows until decode
    .child(el().w_full().h_full().pixels_fit(s.images[i].pixels(), SurfaceFit::Fill))
```

Gotchas:
- **Lay out from metadata, never from decode.** A pending image draws nothing and has `size() == None`. An element with only one side set gets its other side from the decoded size and jumps once the decode lands (u06 §2). ramka's slide geometry comes from `width`/`height` props (r15 §1 lists the intrinsic sizes). Hard-code them in a `PHOTOS` table.
- Keep `Image` handles in state. Calling `cache.load(include_bytes!(..))` in `view` copies and blake3-hashes the bytes on every build (u06 §1).
- With `file`/`url`, a raster is decoded at full resolution and `size_pt` is ignored (`cache.rs:169-173`). Use `load_scaled` (or `file` on an SVG) only for real thumbnails, and remember it reports the **downsampled** size.
- Zooming past 100% samples bilinearly from mip 0. There is no higher-quality upscale (u06 §6). ramka's auto max zoom is `natural/container` (r04 §1), so 100% is the most a "natural" view shows. Fine.
- `web-build.sh` does **not** copy `assets/`. Copy them yourself (§12).
- Headless tests use a no-op waker and decoding happens on worker threads. Tests must not depend on decode state. That's one more reason to take sizes from metadata.
- Native has no HTTP client. `cache.url("https://…")` errors on native (u06 §10).

---

## 6. Pointer, drag, wheel, pinch, double-press: what each event carries

### 6.1 Signatures (verified)

```rust
// crates/rune/src/el/handlers.rs
pub fn on_press_tx<S>(self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self                    // :10
pub fn on_background_press_tx<S>(self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self         // :59
pub fn on_double_press_tx<S>(self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self             // :71
pub fn on_drag<S>(self, f: impl Fn(&mut S, &mut Drag, &mut Tx) + 'static) -> Self             // :89
pub fn touch_drags_at_once(self) -> Self   // :132 no 8 pt touch slop, Down at contact
pub fn touch_drag_axis(self, horizontal: bool) -> Self   // :140
pub fn on_any_press<S>(…PointerButton, PointerEvent…)    // :511 passive observer
// crates/rune/src/input/canvas_input.rs
pub fn on_wheel<S>(self, f: impl Fn(&mut S, WheelEvent, &mut Tx) -> bool + 'static) -> Self    // :238
pub fn on_magnify<S>(self, f: impl Fn(&mut S, MagnifyEvent, &mut Tx) -> bool + 'static) -> Self // :298
pub fn on_rotate<S>(…) // :353     pub fn on_smart_magnify<S>(…) // :360 macOS only
// pointer move: on_pointer_move_local(Fn(&mut S, PointerEvent, &mut Tx)) (el/layout/pointer.rs:155)
// cursor: El::cursor(Cursor) (el/layout/pointer.rs:9); Cursor::{Default, Pointer, Grab, Grabbing, ZoomIn, ZoomOut, Hidden,…}
```

### 6.2 Event data

| Event | Fields | Notes |
|---|---|---|
| `Drag` (`handlers.rs:255-282`) | `phase: Phase::{Down,Move,Up}`, `x,y` (element-local, **divided by the element's drawn scale**), `w,h`, `start_x,start_y`, `dx,dy` (travel since press, **window points**), `data: f32` scratch, `clicks: u32`; methods `cancelled()` (:287), `direction()` (:325), `window_point()` (:331) | **No velocity, no timestamp, no pointer type, no pointer id.** Mouse Down is immediate. Touch drags wait for 8 pt of slop (`runtime/input/touch_machine.rs:16`) unless `.touch_drags_at_once()`. The press is captured for the whole gesture. Move commits are instant by default. |
| `WheelEvent` (`canvas_input.rs:23-46`) | `dx,dy` (points; **positive = content moves right/down**, so DOM `deltaY == -dy`), `x,y` (element-local), `mods`, `phase: GesturePhase::{Began,Moved,Ended}`, `momentum`, `precise`, `notch`, `touch` | Bubbles innermost-first past scroll views. Returning `true` owns the rest of the gesture, momentum included. **Web: phase is always `Moved` and momentum is never true** (`platform/web/input.rs:725`). Web wheel events are **coalesced to one per rAF** (WEB.md:324). Use `precise` as the "pixel mode" (`deltaMode == 0`) proxy. |
| `MagnifyEvent` (`canvas_input.rs:83-96`) | `delta` (scale by `1+delta`), `x,y`, `phase`, `wheel` | Sources: macOS trackpad pinch (phased); touchscreen two-finger pinch (16 pt span slop, the first finger's drag is cancelled); Ctrl+wheel when an `on_magnify` is under the pointer, with `delta = dy/200` for precise input (so `deltaY_dom = -200·delta`) or `1.2^ticks − 1` per notch (`runtime/input/gesture.rs:383-401`). |
| touch two-finger pan | arrives as `WheelEvent{touch: true, precise: true}`, before the magnify on the same move | Only handlers receive it; it never scrolls. |
| `PointerEvent` (`handlers.rs:384-397`) | `x,y,w,h` local; `window_x/y`; `pressing` | From `tx.press_point()` (`el/tx/press.rs:68`) inside press/double-press handlers. |
| `Tx` extras | `tx.clock()` (`el/tx.rs:324`, the frame clock, virtual when headless), `tx.input_time()` (`el/tx/keys.rs:55`, the platform event time, keeps each coalesced event's own time, `None` headless), `tx.mods()` (:47), `tx.touch_tap()` (`press.rs:40`), `tx.cancel_pointer()` (`press.rs:155`) | Use `input_time().unwrap_or(clock)` to timestamp velocity samples. |

### 6.3 Mapping ramka's gesture code

- **Centralise.** ramka spreads listeners over Content, Stage, Zoom host and Slides, in capture and bubble phases. In Rune, one element takes a press. Give the stage/content element the single `on_drag` and run ramka's arbitration in one state machine (`pull` vs `slides` vs `zoom pan` vs tap). Wheel and magnify also go on that element, with `return true` when consumed.
- Compute in **window points** (`d.window_point()`, `d.dx/dy`), because our own transforms move the element under the finger.
- **Double-tap/click:** `on_double_press` uses the system interval and a **4 pt** radius (`handlers.rs:63-72`). ramka uses 300 ms, 50 px and a 10 px tap threshold (r04 §1). Implement ramka's detector inside the `on_drag` state machine from `Down`/`Up` timestamps and positions. Don't register `on_double_press`.
- **Velocity:** port ramka's estimators (pull: last 5 samples; zoom pan: 100 ms window, r04/r08), fed with `(input_time or clock, window point)` on each `Move`.
- **Pointer type** (ramka's pull-to-dismiss and carousel swipe are `pointerType === 'touch'` only; mouse drag never moves the carousel, r02 §6, r08 §2): see the risk table in §13. Workaround: treat drags as touch iff `cx.hover_none() || cx.touch_controls()` (`runtime/cx.rs:722,731`), copied into state at build time. On desktop that gives exactly ramka's desktop behaviour (no mouse pull or swipe). On phones and tablets it gives touch behaviour.
- **Wheel** for ramka's horizontal trackpad snapping and vertical wheel-pull: `on_wheel` returning `true`. ramka counts wheel events and uses 50/90/120 ms stream gaps. Rune on the web coalesces per rAF, so event counts differ (§13).
- **Pinch:** register `on_magnify` on every platform. Ctrl+wheel then arrives as `MagnifyEvent{wheel: true}`. Recover the DOM delta as `-200·delta` when precise. Rune exposes no raw finger positions, so ramka's two-pointer pinch gates (alignment, pan mode, dominance; r04 §1) can't be reproduced exactly (§13).

---

## 7. Per-frame custom animation (the core)

### 7.1 The driver

- `AppSpec::poll` runs at the **start of every frame** with `now` = frame clock seconds (virtual when headless; `tooling.rs:35-44`).
- `tx.wake_after(Duration::ZERO)` from `poll` "asks for the next frame … a poll that steps its own animation from the frame clock keeps a shown window drawing at the display's rate this way, until it stops asking" (`el/tx.rs:229-240`).
- Publish to `Live` channels. `Live::snap(v)` "lands immediately on bound elements … cancelling any running or delayed motion" (`rune-core/src/live.rs:186`). `Live::get()` returns the published value (`:207`).
- Bindings: `live_opacity` (`el.rs:516`), `live_offset([f32;2])` (:526), `live_scale` (:538), `live_fill(Color)` (:564), `live_rect([x,y,w,h])` (:569), plus `live_rotation` and `live_blur`. The bindable properties are exactly `Opacity, Offset, Scale, Rotation, Fill, Rect, Blur, Trim, TextColor, Border, Shadow, GradientTop/Bottom, RangeValue` (`live.rs:257`). There is **no live radius and no live clip**.
- `poll` returns `true` **only** when something the *view* reads changed. Returning `false` with only Live writes costs no view run, no diff and no layout.
- In handlers that change only Live values, call `tx.live_only()` (`el/tx.rs:403`). In debug builds that triggers a consistency check 0.25 s after the last commit. Disable it in commit-counting tests with `rt.check_live_only(false)` (`runtime/api/motion.rs:27`).

```rust
pub struct Tween { from: [f64; 2], to: [f64; 2], t0: f64, dur: f64, ease: Bezier } // f64: JS numbers
impl Tween {
    pub fn sample(&self, now: f64) -> ([f64; 2], bool) {
        let p = ((now - self.t0) / self.dur).clamp(0.0, 1.0);
        let q = self.ease.eval(p);                              // ramka's evaluator, §7.2
        ([lerp(self.from[0], self.to[0], q), lerp(self.from[1], self.to[1], q)], p >= 1.0)
    }
}

impl LightboxState {
    pub fn poll(&mut self, now: f64, tx: &mut Tx) -> bool {
        let mut busy = false;
        if let Some(t) = &self.strip_tween {
            let (v, done) = t.sample(now);
            self.strip_x.snap([v[0] as f32, v[1] as f32]);
            if done { self.strip_tween = None; } else { busy = true; }
        }
        // … pull snap-back spring, zoom pose path, slide settle, morph flight …
        if busy { tx.wake_after(Duration::ZERO); }
        self.view_dirty.take()          // e.g. a phase flip that mounts/unmounts something
    }
}
```

### 7.2 Exact easing and physics: port ramka's, don't reuse Rune's

- `rune::Easing::cubic(x1,y1,x2,y2)` (`rune-motion/src/easing.rs:41`) solves `x(t)` with **8 Newton steps, then bisection, in `f32`** (`:114-…`). ramka's `vt-timing.ts:18-36` does a **32-step bisection from `t = x` with ε = 1e-6, in f64** (r09 §1, r10 §2). The results differ at about 1e-6, which is visually nothing. Under the owner's rule, though, port ramka's function verbatim. Keep all maths in `f64` and convert to `f32` only at the `Live` boundary.
- ramka's springs (pull snap-back ω = 7.5 critical; zoom snap k = 600, d = 49; mouse/touch pan springs; `protectedSpring` easing; r04, r08, r09) and friction (`PAN_PHYSICS_FRICTION = 3.2`) must be ported **as ramka integrates them** (per-frame step or analytic sample, whichever ramka does), clocked by `poll`'s `now`. `rune::Spring::from_stiffness_damping(k, d, 1.0).sample(x0, v0, target, t)` (`rune-motion/src/spring.rs:49,103`) is an exact closed form. It only matches ramka if ramka is also closed-form.
- ramka's morph is **sampled keyframes**: `steps = clamp(round(duration/8), 24, 120)`, each frame at `q = ease(i/steps)`, played back linearly (r10 §3). Reproduce that: evaluate the piecewise-linear keyframe track, not the continuous curve. With an owned flight (§7.5 B) this is trivial.
- The time base: ramka's WAAPI and rAF clocks become `poll`'s `now`. An animation started in a handler should use `t0 = tx.clock()`. That is the same frame clock `poll` used just before (§3.1), so the first sampled frame matches a WAAPI animation starting on the next frame.

### 7.3 Interrupting mid-flight

Handlers run after `poll` in the same frame and at the same clock. To interrupt, sample the running animation at `tx.clock()`, which gives exactly the value `poll` just published, and start the new one from there:

```rust
fn retarget_strip(&mut self, to: f64, tx: &mut Tx) {
    let now = tx.clock();
    let from = self.strip_tween.as_ref().map(|t| t.sample(now).0[0]).unwrap_or(self.strip_x.get()[0] as f64);
    self.strip_tween = Some(Tween::new(from, to, now, 0.45, Bezier::new(0.22, 1.0, 0.36, 1.0))); // r12
    tx.wake_after(Duration::ZERO);   // ensure poll runs next frame even if this handler is live_only
    tx.live_only();
}
```

Direct manipulation (finger down) writes `Live::snap` from the handler and clears any running tween, as ramka's `catchSettle()` does (r04 §3).

### 7.4 Renderer-owned alternatives (use only where parity allows)

| Tool | Signature | Why not by default |
|---|---|---|
| `Live::smooth_with(anim)` | `live.rs:214`, e.g. `live.smooth_with(Curve::tween(0.45, Easing::cubic(..)))` | Retargeting uses `Blend::Auto`, and "tweens add" (Core Animation additive, `rune-motion/src/curve.rs:97-107`). CSS/WAAPI restarts from the current value instead. `.merge()` changes that but carries velocity. You can't read the mid-flight value. |
| `El::transition` + `transition_motion(enter, exit)` | `el/motion.rs:247, 271` | Plays only in commits caused by input in this window (`:239-246`), and Reduce Motion swaps it for Rune's 0.18 s fade. |
| `El::frame_motion`, `offset_motion`, `opacity_motion`, `tx.motion_curve` | `el/motion.rs:170,128,179`, `el/tx.rs:455` | Same caveats; layout springs also inherit velocity. |
| `Sequence`/`Beat` | static keyframes | Only `&'static`; uniform scale only. |

### 7.5 The open/close morph

**A. `El::matched`** (`el/motion.rs:311-370`, working example `examples/matched/src/main.rs:141-171, 400-411`; timed-curve test `:494-506`):

```rust
const MORPH: Curve = Curve::tween(0.36, Easing::cubic(0.44, 0.58, 0.0, 1.0)); // ramka "default" preset
// thumbnail (grid) and destination (stage media) carry the same id; key differs by place
el().key(format!("tile-{i}")).matched(format!("ramka/morph-{i}")).matched_motion(MORPH) …
el().key(format!("ramka/media-{i}")).matched(format!("ramka/morph-{i}")).matched_motion(MORPH) …
```

- Source and destination must swap in **one animated commit**: unmount the one and mount the other in the same handler. There is no flight in `tx.instant()`/`settle()` commits or under Reduce Motion (`flights.rs:370`).
- The flight starts at the source's **presented** rect, radius, fill and opacity. It lerps the rect and radius on the given curve. Children keep their final layout, scaled uniformly to **cover** the moving frame and clipped to it. It paints above the whole window.
- Differences from ramka: no keyframe sampling (continuous curve); radius is circular, not ramka's elliptical radius in frozen-box space (r10 §4); interruption inherits velocity (ramka's View Transition is not interruptible, and input is guarded during it, r09 §2); `tx.motion_curve` turns tweens into "a zero-bounce spring of the curve's duration" for flights (`el/tx.rs:449-455`), but `matched_motion` keeps the tween. The ramka backdrop crossfade (`cubic-bezier(0.16,1,0.3,1)`) has to be driven separately.

**B. Owned flight (recommended for parity).** Mount a dedicated `ramka/flight` element as the last child of the lightbox root. Run ramka's frozen-box maths (r10 §4) in `poll`:

```rust
el().key("ramka/flight").absolute(0.0, 0.0).live_rect(&st.flight_box)   // box [x,y,w,h], per frame
    .clip_rounded(st.flight_radius)        // radius: commit per frame (poll returns true), see gotcha
    .instant_changes()                     // a prompted commit must not spring the radius
    .pixel_snap(false)
    .child(el().absolute(0.0, 0.0).live_rect(&st.flight_img)          // cover rect inside the box
        .pixels(st.flight_pixels()))
```

- Hide the real thumbnail and destination while the flight runs. Use `live_opacity` 0, not unmounting, so layout doesn't change. Note that `opacity ≤ 0.001` also removes the element from hit testing (`runtime/input/hit.rs:561`).
- `live_rect` sets presentation geometry only, with no reflow (`el.rs:567-569`; `runtime/motion/live_latch.rs:478-490`).
- The radius has no Live binding. Re-commit it per frame by returning `true` from `poll`. A commit started from `poll` is "unprompted" and lands instantly (`el/motion.rs:239-246`). A frame that also processed input is *prompted*, though, so put `.instant_changes()` (`el/motion.rs:207`) on the flight to keep the radius from springing.
- Spike first (§13): A vs B side by side, recorded at 120 Hz with `--trace`.

### 7.6 Suppress Rune's implicit motion

- Every element has a default presence fade, 0.3 s in and 0.24 s out (`el/motion.rs:227-238`). In ramka, things appear and disappear at once unless ramka animates them. Options:
  - Put `.instant_changes()` on the lightbox root. Everything inside then lands at once: layout, opacity, transforms, gained and lost elements. Colours still use springs.
  - Or call `tx.instant()` in every handler that mounts or unmounts something.
  - Or set `.transition_motion(Anim::INSTANT, Anim::INSTANT)` on individual elements.
- Don't wrap the matched destination in `instant_changes` without checking that the flight still runs (unverified; spike).
- `tx.instant()` (`el/tx.rs:425`) snaps one commit. `tx.settle()` (:469) also lands running tracks.
- Layout springs: anything whose box changes in an input-caused commit springs unless the commit is instant. Ramka has no layout animation, so default to instant.

---

## 8. Transforms, opacity, clip, radius, z-order

- **Translate:** `.offset(x,y)` (`el/motion.rs:119`) or `.live_offset([x,y])`. The offset is in **parent space** and is **not** scaled by the element's own scale. It stays physical in RTL (`el/direction.rs:9-11`).
- **Scale:** `.scale(k)` / `.live_scale(k)` (`el/visuals/motion.rs:18`, `el.rs:538`). Uniform only, about `.origin(x,y)` (normalised, default centre; `visuals/motion.rs:61`). Layout keeps the unscaled box, and hit testing follows the drawn rect. **There is no non-uniform scale and no matrix.**
- **ramka zoom pose → Rune.** ramka draws `scale(z) translate(ox,oy)` about the centre, so a point lands at `centre + z·p + z·o` (r07 §1). In Rune, `live_scale(z)` about the centre plus `live_offset([z·ox, z·oy])` gives the same. Confirm the order in a test (§13 spike 4).
- **Clip:** scaling doesn't clip. Clip the **unscaled parent** with `.clip_soft(0.0)` (hard crop) or `.clip_rounded(r)` (`el/visuals/paint.rs:379,396`). Never clip the scaled element (`el.rs:531-537`). Hit testing is rectangular even with rounded clips (u14 §3).
- **Radius:** `.radius(r)` paints but doesn't clip. Pair it with `.clip_rounded(r)` (`examples/matched/src/main.rs:143`). `.corners([tl,tr,br,bl])` and `.clip_corners` take per-corner radii. Radii and padding swap left and right in RTL.
- **Opacity:** a **childless** node's opacity just multiplies its alpha, which is cheap. A node with children at `opacity < 1` renders into an offscreen layer every presented frame. Fading a whole content tree that way costs a layer and breaks `backdrop_blur` inside it (u14 §2, §7). Fade the backdrop fill and individual leaves instead. `opacity ≤ 0.001` means no draws **and no hits**.
- **Z-order:** tree order; `paint_order(i16)` among siblings; `raise()` across the window. See §4.1.
- **Pixel snapping:** on by default. For anything moved per frame through `Live`, add `.pixel_snap(false)` (`el/pixel_snap.rs:5-21`: "turn it off for an element an app moves itself frame by frame at sub-pixel speeds"). Otherwise it steps a pixel at a time.
- **Backdrop blur:** `.backdrop_blur(sigma)` (`el/backdrop.rs:149`) works on web and headless. Inside an opacity layer it sees only that layer.

---

## 9. Scrolling: verdict

**Use a custom gesture-driven translate for the slides and for the thumbnail strip. Don't use `scroll_x`.**

Reasons, all checked against source:
1. **No snap of any kind.** `ScrollSpec` has one field, `stick_bottom` (`el/scroll.rs:374-395`). There are no snap points, no "settle to nearest" and no scroll-end callback (u04 §9).
2. **The offset can only be read from a callback that can't change state.** `on_scroll_offset(f: impl Fn(ScrollPos))` takes no `&mut S` and no `Tx` (`el/layout_watch.rs:287`). There is no synchronous getter.
3. **Fixed momentum model.** Decay 2.002, rubber band 0.55/300, release spring λ = 14, ±8000 fling clamp (u04 §4, not re-verified line by line). None of it is tunable. ramka's carousel physics is the browser's `scroll-snap-type: x mandatory` + `scroll-snap-stop: always` (r02 §7), which you have to emulate anyway.
4. **Left and Right arrows never scroll it** (doc at `el/scroll.rs:47-49`), and a plain vertical wheel over an x-only viewport scrolls the page instead.
5. **Web document mode** hands `scroll_x` to real DOM scrollers (u04 §8). Native and web would behave differently.

Implementation:
- A track `row()` of fixed-width slides (explicit point widths from `cx.layout_size("ramka/slides")`) inside an unscaled viewport with `.clip_soft(0.0)`.
- The track carries `.live_offset(&st.track_x).pixel_snap(false)`.
- Position → index uses ramka's geometry formula exactly (r02 §2), including round-half-up and ties to the lower index.
- Programmatic navigation is an **instant jump**, with no animation (r02 §3).
- User swipes, wheel and fling use a "one snap per gesture, settle to nearest" emulation. **The settle curve is engine-defined in ramka.** The owner must choose which engine's snap animation is the reference (Chrome desktop trackpad, iOS Safari touch). See §13.
- RTL: `live_offset` is physical, so negate the inline offset (ramka's `readInlineScroll = rtl ? -scrollLeft : scrollLeft`).
- The thumbnail strip is transform-driven in ramka too (r12 §0): a `Live` translate plus a 450 ms `cubic-bezier(0.22,1,0.36,1)` tween (§7.3).
- `scroll_x` is fine for anything ramka scrolls *natively* outside the lightbox. The homepage itself has no horizontal scroller.

---

## 10. Accessibility, RTL, reduced motion

- **Roles:** `role(&'static str)` (`el/a11y.rs:845`), `label` (:861), `description` (:304), `labelled_by` (:371), `controls` (:626), `position_in_set(pos, size)` (:683), `live_region(LiveRegion)` (:675), `a11y_hidden` (:659), `aria_disabled` (:516), `current` (:608), `a11y_action(id, label, f)` (:813). The roles ramka uses all exist: `dialog`, `tab`, `tablist`, `tabpanel`, `img`, `status`, `group`, `button` (`a11y/roles.rs:136-184`). The thumbnail strip (`role=tablist`, `tab` with roving focus, r12 §1) maps onto `focus_group()` (`el/focus.rs:245`). Arrow roving with role `tablist` uses Left/Right (u08 §4). A focused `focus_group` consumes the arrows.
- **RTL:** `.dir(Direction::Rtl)` (`el/direction.rs:30`) mirrors rows, start/end alignment, absolute left/right insets, padding, radii and horizontal scrolling. **`offset` and `live_offset` stay physical** (`:9-11`). `Drag::direction()` (`handlers.rs:325`) gives the resolved direction, and `x`/`start_x` stay physical (`w - x` for logical). Direction starts LTR at each window root, so set it on the lightbox root. ramka's `arrowKeyIndexDelta` and sign helpers port directly.
- **Reduced motion:** `cx.is_reduced_motion()` (`runtime/cx.rs:878`; the host preference plus any per-commit override) and `cx.system_reduced_motion()` (:753). **`Tx` has no query.** Copy the flag into `LightboxState` at each build (rune-kit does the same: `image_zoom/mod.rs:403`). ramka under reduced motion skips the view-transition morph and the strip scrub tween (r09 §2, r02 §3). Our own tweens must check the flag. Rune's built-in motion reduces on its own: matched flights don't fly and transitions become a 0.18 s fade. With §7.6 suppression that doesn't matter. Headless: `rt.set_system_reduced_motion(bool)` (`runtime/api/settings.rs:156`).
- **Focus visuals:** `.focus_ring(2.0, 2.0, BLUE_500)` matches the tiles' 2 px outline with 2 px offset (r15 §2). Rings are keyboard-only (`:focus-visible`) by default.
- **Haptics** (ramka `haptics.ts`): `tx.haptic(..)` is a no-op on web, Windows and Linux (u13 §7).

---

## 11. Headless testing

### 11.1 API (verified)

```rust
Runtime::new(state: S, view: fn(&S,&mut Cx<S>)->El, viewport: (f32,f32), env: Env) -> Runtime<S>  // runtime.rs:481
Env::new(system_dark: bool, scale: f32)                                       // runtime/cx.rs:10
rt.poll = Some(fn(&mut S, f64, &mut Tx) -> bool); rt.on_key = Some(..)        // pub fields, runtime.rs:328-330
rt.double_click_interval: f64                                                 // runtime.rs:414 (0.5 headless)
App::new(spec).headless_runtime(size, env) -> Runtime<S>   // wires init/setup(no-op waker)/poll/on_key (playground/testing.rs:13)
rt.frame(dt: f64) -> bool          // api/frame.rs:11; 0.0 = commit only; returns "still animating"
rt.find(key) -> Option<(f32,f32)>  rt.presented(key) -> Option<([f32;4], f32)>  rt.elements() -> Vec<ElementInfo>
rt.presented_pose(key) -> Option<Pose>   rt.presented_focus_key() -> Option<&str>     // api/elements.rs:11-154
rt.pointer_move/down/up(x,y)   rt.button_down/up(x,y,PointerButton)   rt.cancel_pointer()   // input/api.rs:21-216
rt.touch(id: u64, TouchPhase::{Started,Moved,Ended,Cancelled}, x, y, time: f64)          // :231
rt.wheel_event(WheelEvent::new(dx,dy).at(x,y).phase(..).precise(true).mods(..))           // :201; builders canvas_input.rs:51-78
rt.magnify_event(MagnifyEvent::new(delta).at(x,y).phase(..).wheel(..))                   // :203
rt.key(KeyEvent { key: Key::Right, mods: Mods::default() })   rt.key_up(ev) -> bool        // :277, :221
rt.update(|s, tx| ..)              // api/update.rs:11 — counts as caused (matched test relies on it)
rt.set_viewport((w,h), scale)      rt.set_system_reduced_motion(b)   rt.check_live_only(false)
rt.wake_deadline() -> Option<f64>  rt.has_pending_input() -> bool    rt.accessibility_json()
```

`ElementInfo` (`runtime/elements.rs:22-61`) has `key`, `rect` (presented), `target` (layout), `opacity`, `layer_opacity`, `scale`, `radius`, `fill`, `focused`, `inert`, `exiting`, `role`, `label`, `text`, …

### 11.2 Pattern

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Key, KeyEvent, Mods, Runtime, TouchPhase};
    const DT: f64 = 1.0 / 120.0;              // ramka timings are ms-level; step finer than 60 Hz

    fn rt() -> Runtime<Demo> {
        let mut rt = Runtime::new(Demo::new(), view, (1100.0, 760.0), Env::new(false, 2.0));
        rt.poll = Some(|s, now, tx| s.lb.poll(now, tx));   // Runtime::new does NOT wire poll
        rt.check_live_only(false);
        rt.frame(0.0);
        rt
    }
    fn run(rt: &mut Runtime<Demo>, secs: f64) { for _ in 0..(secs / DT).round() as usize { rt.frame(DT); } }
    fn rect(rt: &Runtime<Demo>, k: &str) -> [f32; 4] { rt.presented(k).unwrap_or_else(|| panic!("{k}")).0 }

    #[test]
    fn arrow_right_jumps_instantly_one_slide() {
        let mut rt = rt();
        rt.update(|s, _| s.lb.open_at(3));
        run(&mut rt, 1.0);
        let before = rect(&rt, "ramka/slide-3");
        rt.key(KeyEvent { key: Key::Right, mods: Mods::default() });
        rt.frame(0.0);                                       // same frame: no animation in ramka
        let after = rect(&rt, "ramka/slide-4");
        assert!((after[0] - before[0]).abs() < 0.5, "slide 4 now where 3 was: {before:?} {after:?}");
    }

    #[test]
    fn pull_below_threshold_snaps_back_on_270ms_critical_spring() {
        let mut rt = rt();
        rt.update(|s, _| s.lb.open_at(0));
        run(&mut rt, 1.0);
        let (x, y) = rt.find("ramka/stage").unwrap();
        let mut t = 2.0;                                     // touch times are seconds on our own timeline
        rt.touch(1, TouchPhase::Started, x, y, t);
        for i in 1..=8 { t += 0.016; rt.touch(1, TouchPhase::Moved, x, y + 8.0 * i as f32, t); rt.frame(0.016); }
        rt.touch(1, TouchPhase::Ended, x, y + 64.0, t);
        rt.frame(0.0);
        let samples: Vec<f32> = (0..40).map(|_| { rt.frame(DT); rect(&rt, "ramka/item-0")[1] }).collect();
        // compare against the ported pull-math spring sampled at the same times (oracle from r08 / pull-math.test)
    }
}
```

Gotchas:
- `Runtime::new` wires no `poll`. Either set `rt.poll` or use `App::new(spec).headless_runtime(..)`.
- `dt` is the only clock, and there is no public `rt.clock()`. Track elapsed time in the test, or record `now` inside `poll`. A coarse `dt` still polls at timer deadlines (`runtime/frame.rs:229-235`).
- Our own tweens sample `poll`'s `now`, so assertions can be **exact** against the ported ramka oracle (the ramka unit tests in r20 make good fixtures). Assert on `presented` rects (they include `live_*`), with ≤ 0.5 pt tolerance for f32.
- `rt.update` counts as caused input, so transitions and flights animate. Commits started from `poll` don't animate.
- Debug-build `live_only` self-checks bump `stats.commits`, so call `check_live_only(false)`.
- `exiting` elements are absent from `find`/`elements` but present in `presented` (u11).
- Text pixels vary by OS. Assert geometry and opacity, not pixels. If you need pixels: `Gpu::test_headless()` + `Renderer` + `Offscreen` + `write_png` (u11 §2, not re-verified).
- Curve-quality gate: `rune::motion_gate::Run` (`crates/rune/src/motion_gate/mod.rs`) flags pops, jumps and overshoot. ramka's spring presets overshoot on purpose, so add them to the allowlist.
- CLI alternative: `cargo run -p ramka-demo -- --script s.json --trace run.jsonl` writes per-frame rects for every keyed element (u03/u11). Good for checking curves against a browser recording of ramka.dev.

---

## 12. Web build and serve

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.129 --locked        # must equal Cargo.lock's wasm-bindgen
cd /Users/gsimone/Projects/ramka-rune                            # the script reads `cargo metadata` in CWD
/Users/gsimone/Projects/00.Anomaly/rune/scripts/web-build.sh ramka-demo --out target/web   # [--dev] [--watch] [--opt] [--names]
cp -R demo/assets target/web/                                    # NOT copied by the script
python3 -m http.server 8000 -d target/web                        # http://localhost:8000 (WebGPU needs localhost or https)
```

- Usage line, verified: `web-build.sh PACKAGE [--example NAME] [--out DIR] [--opt] [--dev] [--watch] [--no-html] [--names]` (`scripts/web-build.sh:4`). `PACKAGE` must be a workspace member, and the script picks its single cdylib (`:48-63`).
- The generated `index.html` sets `touch-action:none`. Mount mode is a full-window canvas by default. ramka.dev is a scrolling document page with the gallery inline, and the lightbox is fixed over the page. Options:
  - Full-window canvas (default or `.full_viewport()`, `app/web.rs:95`). Rune owns all scrolling, wheel and pinch (non-passive listeners). **Recommended**: it is the only mode where Rune receives touch pinch and Ctrl+wheel (u10 §6).
  - `web_document()` / `fit_content_height()` (`app/web.rs:109`). The browser owns page scroll and pinch, so the lightbox can't intercept pinch. That conflicts with parity.
- Pin `wasm-bindgen` (§2.3). Otherwise a fresh lock may resolve a newer 0.2.x than the CLI, and the script refuses to build (u12 §6).
- Use `rune::time::Instant`, not `std::time::Instant`, for anything time-based on wasm (WEB.md:70-95).
- There's no `--hot` on wasm. `--watch` reloads the page and resets state.

---

## 13. Gaps and risks

Each row lists the problem, the recommended workaround, and a small spike to settle it. Do spikes 1–4 before writing the engine.

| # | Gap / risk | Impact on "identical" | Workaround | Spike |
|---|---|---|---|---|
| 1 | **Carousel physics is browser-defined** in ramka (`scroll-snap x mandatory` + `snap-stop: always`, native fling/bounce; r02 §7). Rune has no snap and its `scroll_x` momentum is fixed. | Highest: "identical" has no single reference. | Custom translate (§9). Pick a reference engine per input: touch = iOS Safari, trackpad = Chrome/macOS. Record it from ramka.dev (positions per frame via a Playwright/devtools trace) and fit a model (e.g. a snap tween of measured duration and easing). | Record 5 swipes and 5 trackpad flicks on ramka.dev in Chrome and Safari. Fit the settle curve and compare against a prototype driven by `rt.touch`/`wheel_event` sequences. |
| 2 | **No pointer type on `Drag`**, and touch drags hide behind an 8 pt slop unless `touch_drags_at_once`. ramka's pull and swipe are touch-only, with a 6 px lock and 10 px tap threshold (r08 §1, r02 §4). | Desktop vs touch behaviour; thresholds. | Gate on `cx.hover_none() \|\| cx.touch_controls()`. Use `.touch_drags_at_once()` on the stage so ramka's own 6/10 px thresholds apply from first contact. Check that taps still reach the state machine (Down/Up with no Move). | `rt.touch` tap, slow drag and 7 px drag on an element with `touch_drags_at_once` + `on_drag`. Log the phases and `dx`. Also check whether `tx.pressing()` differs between touch and mouse inside `on_drag`, which would be a cleaner discriminator. |
| 3 | **No raw multi-touch.** Pinch is `MagnifyEvent{delta}` after a 16 pt span slop, and two-finger pan arrives as wheel deltas. A second finger cancels the first finger's drag. ramka gates pinch with per-pointer geometry and ignores a second finger mid-swipe at 1× (r04 §1, §3). | Pinch start, pan-vs-zoom classification, mid-swipe second finger. | Reconstruct a pinch session from `on_magnify` + `on_wheel{touch}` (centroid pan + scale). Accept the slop differences, or ask the Rune team for a raw touch hook (we may not modify Rune). Document the deviation. | Script a two-finger pinch with `rt.touch(1..)`/`rt.touch(2..)` and log the order of `on_drag` cancel, `on_wheel{touch}` and `on_magnify`. Check whether returning `false` from `on_magnify` restores the drag. |
| 4 | **Zoom pose composition**: `live_offset` is parent-space and unscaled, so we expect `offset = z·o`. | A wrong order gives wrong focal points. | Map as in §8. | Test: `live_scale(2)` + `live_offset([20,0])` on a 100×100 box. Assert the `presented` rect. |
| 5 | **Morph fidelity**: `matched` doesn't sample keyframes, has no elliptical radius and is interruptible. ramka's morph is a View Transition with a counter-transformed cover snapshot and a root crossfade (r10). | Visible on close (r10 §1: errors show on close). | Owned flight with `live_rect` box + cover image, radius re-committed per frame with `instant_changes` (§7.5 B). Circular radius approximates ramka's elliptical one. | Build A and B. Record `--trace` at 120 Hz next to a frame capture of ramka.dev. Check that `clip_rounded` follows a `live_rect` box and that per-frame `poll`→commit radius doesn't spring. |
| 6 | **No live radius/clip**, so animating a radius needs a view commit per frame. | Cost only. | Return `true` from `poll` only while a radius animates. Keep the flight subtree small. Use `memo` if needed. | Measure `rt.stats` view commits and frame time with a 14-slide tree during the morph. |
| 7 | **Web wheel coalesced per rAF, no phases or momentum.** ramka counts wheel events (`MIN_WHEEL_EVENTS = 3`) and uses 50/90/120/140 ms gap timers (r08 §1, r02 §10, r04 §1). Native wheel has phases; web doesn't. | Wheel-pull and trackpad-swipe thresholds on web. | Count *deltas*, not events, where possible. Run ramka's gap timers on `input_time()/clock` with `wake_at` deadlines. Treat a coalesced event as N events with `N = max(1, round(|Δ| / typical))` only if traces show it matters. | Log `WheelEvent`s on web for a slow and a fast trackpad swipe, next to ramka.dev's DOM `wheel` count. |
| 8 | **Ctrl+wheel converted to `MagnifyEvent`** when an `on_magnify` handler exists. Notch wheels lose the raw `deltaY`. ramka's `wheelSensitivity` maths uses `deltaY` (r04). | Ctrl+wheel zoom rate with notched mice. | Precise: `deltaY = -200·delta`. Notch: `ticks = ln(1+delta)/ln(1.2)`, then map ticks to Chromium's 100 px/line `deltaY`. | Unit-test the inverse mapping against `runtime/input/gesture.rs:391-401`. |
| 9 | **Double-click is 4 pt / system interval** in Rune. ramka uses 300 ms / 50 px / 10 px tap. | Double-tap zoom. | Own detector in `on_drag` (§6.3). Never register `on_double_press`. | Covered by spike 2's logging. |
| 10 | **Default presence fades and layout springs** on every element (§7.6). | Stray 0.24 s fades and springing boxes. | `instant_changes()` on the lightbox root, or `tx.instant()` everywhere. Check that matched still works inside it if Option A is kept. | Mount/unmount a chrome button with and without `instant_changes`, then check `presented` opacity on the next frame. |
| 11 | **Multi-column grid** on the homepage (CSS `columns-3/4`, column-major, forced breaks; r15 §2). Rune has no multicol, and grid builders are limited (`crates/rune/README.md:42-47`). | Grid layout. | Explicit `row()` of `col()`s, assigning tiles to columns from ramka's forced-break classes (r15 has them per tile), with breakpoint 768 via `cx.layout_with("root", \|r\| r[2] >= 768.0)`. | Lay out 3/4 columns. Compare tile rects with a DOM dump of ramka.dev at 390 and 1024 px. |
| 12 | **No `position: fixed`, no portal.** | None if structured right. | Lightbox as the last child of an unpadded root (§4.1). The page under it must not be scrolled by our layout reads (`layout` reads are viewport-origin, u01 §3). | — |
| 13 | **Velocity and timestamps**: `Drag` has none, and `input_time()` is `None` headless. | Fling and dismiss decisions in tests vs real use. | `input_time().unwrap_or(tx.clock())`. In tests, step `rt.frame(dt)` between `rt.touch` calls so `clock` advances like real time. | Assert the ported velocity estimator gives ramka's numbers for a scripted 400 px/s pull. |
| 14 | **Exact easing numerics**: Rune's bezier uses f32 Newton; ramka uses f64 bisection. | ≤ 1e-6, not visible. | Port ramka's evaluator in f64 (§7.2). | Golden test: 1000 samples against ramka's TS output. |
| 15 | **Hot reload can't patch the library crate** (`rune dev` patches only app-crate files; u12 §7). | Dev speed only. | `rune dev --mode restart`, or put tuning constants in `demo`. | — |
| 16 | **Image limits**: >8192 px per side is refused, and upscaling is bilinear from mip 0. | None for the 1600 px homepage assets. | Ship the assets at ≤ 3840 px (ramka's largest Next size). | — |
| 17 | **`poll` is app-global** (fn pointer). The component can't tick itself. | API ergonomics only. | Document "forward `AppSpec::poll` to `LightboxState::poll`". Make `poll` cheap when idle (one bool check), like `ImageZoom::gliding` (`image_zoom/mod.rs:105`). | — |
| 18 | **Modal opening cancels drags and clears hover**, and modal Escape comes before `on_key`. | Edge cases at open and close. | Use `on_key_preview` to intercept Escape when ramka would handle it differently (e.g. while zoomed). | Escape while zoomed: assert the zoom resets and the lightbox stays open, if ramka does that (check r11). |
