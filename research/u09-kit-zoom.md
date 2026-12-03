# Rune-kit zoom components: `image_zoom` (`Preview`, `Stage`) and `zoom_pan` (`Canvas`)

All paths below are relative to **`/Users/gsimone/Projects/00.Anomaly/rune/`** (branch `dev`). Files read in full:

- `/Users/gsimone/Projects/00.Anomaly/rune/crates/rune-kit/src/image_zoom/mod.rs` (530 lines), `math.rs`, `gesture.rs`, `glide.rs`, `stage.rs`, `stage_tests.rs`
- `/Users/gsimone/Projects/00.Anomaly/rune/crates/rune-kit/src/zoom_pan/mod.rs` (286), `canvas.rs`, `gesture.rs`, `tests.rs`
- `/Users/gsimone/Projects/00.Anomaly/rune/crates/rune-kit/tests/integration/image_zoom.rs`, `.../zoom_pan.rs`, `.../labels.rs`, `.../closure_builders.rs`
- `/Users/gsimone/Projects/00.Anomaly/rune/crates/rune-kit/README.md`
- supporting: `crates/rune/src/el/handlers.rs`, `crates/rune/src/input/canvas_input.rs`, `crates/rune/src/el/{tx,visuals/motion,visuals/paint,focus}.rs`, `crates/rune-motion/src/spring.rs`

**Documentation gap:** `crates/rune-kit/README.md` (719 lines, sections at :99, :293, :324…) contains **zero** mentions of `ImageZoom`, `Preview`, `Stage`, `ZoomPan` or `Canvas` (grep count 0). The only docs are the module-level `//!` comments and the six integration/unit test files. There is **no example app** anywhere using them (`grep -rn 'ZoomPan|ImageZoom|StageZoom' examples/ site/` → nothing). Treat the tests as the behavioural spec.

Exports: `crates/rune-kit/src/lib.rs:90-93` (`ImageZoom`, `Preview`, `Stage`, `StageZoom`) and `:214-215` (`Canvas`, `ZoomPan`). `image_zoom::math` and `image_zoom::gesture` are `pub` (`image_zoom/mod.rs:31,33`); `glide` and `stage` are private modules; `ZoomPan`'s `gesture` is private (`zoom_pan/mod.rs:21-22`).

---

## 1. `image_zoom` — the full-window preview engine

### Public API (all on `ImageZoom`, `image_zoom/mod.rs`)

```rust
pub struct ImageZoom { /* private: State, Glide, Cell<ZoomBounds>, Cell<f32> fit_ratio, Cell<bool>, Live<[f32;2]> */ }   // :60
pub fn new() -> ImageZoom                                   // :86
pub fn view(&self) -> ZoomView                              // :89   live values
pub fn level(&self) -> u32                                  // :92   scale*fit_ratio*100
pub fn zoomed(&self) -> bool                                // :95   scale > 1
pub fn owns_escape(&self) -> bool                           // :98   goal().scale > 1
pub fn dragging(&self) -> bool                              // :101
pub fn gliding(&self) -> bool                               // :105
pub fn poll(&mut self, now: f64, tx: &mut Tx) -> bool       // :111  MUST be called by the app
pub fn reset(&mut self)                                     // :126  *= default (instant, no tx)
pub fn zoom_in(&mut self, tx: &mut Tx)                      // :135  ×√2 about centre
pub fn zoom_out(&mut self, tx: &mut Tx)                     // :138
pub fn fit(&mut self, tx: &mut Tx)                          // :141
```

`Preview<S>` builder (`:469`): `new(lens: impl for<'a> Fn(&'a mut S) -> &'a mut ImageZoom + 'static, natural: [f32;2], image: El)` `:477`, `.controls_transition(Transition)` `:482`, `.on_close(Fn(&mut S, &mut Tx))` `:487`, `.on_key(Fn(&mut S,&KeyEvent,&mut Tx)->bool)` `:495`, `.icons(&minus,&plus)` `:501`, `.labels(zoom_out,fit,zoom_in,close)` `:507`, `.format_level(fn(u32)->String)` `:513`, `.pan_cursors(bool)` `:521`, `.build(&self, zoom: &ImageZoom, k: &Kit, window: [f32;2], reduced_motion: bool) -> El` `:527`. Constants `CLOSE_KEY`, `KEY` (`:50,52`) are focus keys.

### Minimal correct usage (module doc + test, `image_zoom/mod.rs:13-29`, `tests/integration/image_zoom.rs:11-20`)

```rust
// app state: zoom: ImageZoom, viewing: Option<usize>
Preview::new(|s: &mut App| &mut s.zoom, image.size(), el().pixels(image.pixels()))
    .on_close(|s: &mut App, _tx| s.viewing = None)
    .build(&s.zoom, &kit, window, reduced_motion)
```

`poll` wiring, verbatim from `tests/integration/image_zoom.rs:54`:

```rust
rt.poll = Some(|s: &mut App, now, tx| s.zoom.poll(now, tx));
```

(`AppSpec::poll` is `Option<fn(&mut S, f64, &mut Tx) -> bool>`, `crates/rune/src/runtime.rs:328` — exactly `ImageZoom::poll`'s shape.)

### Geometry / coordinate system

`ZoomView { scale, x, y }` (`image_zoom/math.rs:12-17`): **`scale` is relative to the fitted size (1 = fit, not 100%)**, `x`/`y` are the image centre's offset from the viewport centre in points. `FIT_VIEW = {1,0,0}` (`:19`). `ZoomBounds { width, height, viewport_width, viewport_height, max_scale }` (`:22-30`) is the *fitted* image size + viewport.

`measure(window, natural)` (`:194-203`) computes, every build:
- `side = (window.w*0.03).clamp(8,36)`; body = `[side, 44, window.w-2*side, window.h-88]` (const `BAND = 44` `:55`);
- `k = min((body.w-24)/nw, (body.h-24)/nh, 1.0)` — never upscales; `PAD = 12` (`:57`);
- `max_scale = (8.0 / k).max(1.0)` (`MAX_NATURAL_ZOOM = 8`, `math.rs:7,34`) — i.e. at most **8× natural pixels**.
- Stores `fit_ratio = k`, used by `level()` and `detail_scale`.

Image placement: `image_base_rect` (`:207`) centres `fitted*scale` in the body, then the element draws at that pan-zero rect with `live_offset(&pan)` (`:410`):

```rust
self.image.absolute(x, y).size(w, h).live_offset(&zoom.pan).radius(k.radius.md * scale).instant_changes()
```

`instant_changes()` (`crates/rune/src/el/visuals/motion.rs:207`) makes the glide's per-frame size/position land at once even when the app's close transition is animating.

### Math

- **Zoom at an anchor** (`math.rs:39-46`): `next = scale.clamp(1.0, max_scale)`; `ratio = next/view.scale`; `x' = a - (a - x)*ratio` where `a` is the anchor **in viewport-centre points**; then `clamp_view`.
- **Clamp** (`math.rs:54-60, 77-81`): per axis, `limit = max((size*scale - viewport)/2, 0)`, `offset.clamp(-limit, limit)`. So a zoomed axis can reach its edges exactly; a non-overflowing axis is pinned centred; scale never goes below fit.
- **Wheel factor** (`math.rs:71-73`): `exp(-delta_y.clamp(-30,30)/100)` → one event is at most `e^±0.3` ≈ ×1.35/÷0.74. Non-finite deltas are ignored (`changelog/unreleased/2026-11-28-image-zoom-glyphs-wheel-clamp.md`).
- **Double-click target** (`math.rs:64-67`): `detail_scale(k) = if 1/k >= 1.5 { 1/k } else { 2.0 }` — 100% for a genuinely downscaled image, else 2× fit.
- **Step** `STEP = √2` (`math.rs:10`), steps build on `glide.goal()` (`:143-146`), so repeated ⌘+ compounds.

### Event handling

| Input | Path |
|---|---|
| wheel | `wheel` `:244-261`: `pinch = mods.ctrl \|\| mods.cmd`; pinch → `zoom_at(view, view.scale*wheel_zoom_factor(-e.dy), centred([e.x,e.y]))`; else `pan_by([dx,dy])`. Always returns `true` (swallows the wheel); root also stubs `on_wheel(|_,_,_| true)` `:348`. |
| macOS pinch / ctrl-wheel | `magnify` `:263-271`: converts `e.delta` to a browser-`deltaY` equivalent (`-200·delta` when `e.wheel`, else `-100·ln(1+delta)`), then the same `wheel_zoom_factor` + `zoom_at`. |
| drag on body | `press(d, on_body=true)` `:275-302`: `Down` → focus `KEY`; compute `on_backdrop = !on_body \|\| !hits_image(at)`; `Move` → `Event::PointerMoved`; `Up` → `Click{on_backdrop}` (may close), then `if on_body && d.clicks == 2 { detail(centred(at)) }`. |
| drag on root/band | same handler with `on_body=false` `:345-347`. |
| keys | `:227-242`: Escape fits if `owns_escape`, else closes; bare `0` fits; `⌘ =/+`, `⌘ -/_`, `⌘ 0`. Consumed before the app's own keys (root is modal, `:342`). |
| app keys | `.on_key(..)` runs **before** the preview's keys (`:349-356`) — this is what a gallery uses for ArrowLeft/Right. |

Buttons: `.on_press_tx` → `zoom_in/zoom_out/fit` (`:359-372`).

The preview owns focus and traps it: `el().focusable(true).no_focus_ring().modal_tx(false, |s, tx| …)` (`:422, 342`) — `modal_tx` (`crates/rune/src/el/focus.rs:676`, semantics `:659-668`) traps focus, makes the background inert and reports `modal`. This is directly reusable for a lightbox's focus trap.

### Eased zoom (glide) — private

`glide.rs`: three `Spring { value, target, velocity }` (scale/x/y). `DURATION = 0.3` s (`:8`), critically damped `ω = τ/0.3`, `ζ = 1`, analytic step (`:22-38`), `dt` clamped to `0.1` s, rest thresholds `|Δ| < 0.005` and `|v| < 0.02`. `set()` retargets targets while keeping velocity, so a mid-glide retarget keeps momentum. `follow()` (`mod.rs:156-161`) = `Glide::snap(to)` + `tx.instant()`: direct manipulation always wins over an easing. `ease()` (`:163-167`) falls back to `follow` under reduced motion.

Driver: `poll(now, tx)` (`:111-123`) steps `now - last`, syncs the live pan, and re-arms with `tx.wake_after(Duration::ZERO)` until settled, then feeds `Event::GlideSettled`.

### Gesture state machine (`image_zoom/gesture.rs`, **public**)

`Gesture::{Idle, BackdropPress, Panning{on_backdrop, moved, cursor}}`, `State::{Still(Gesture), Gliding{gesture,last}}`, `Event::{PointerDown, PointerMoved, PointerUp, PointerCancel, Click, Follow, GlideStart, GlideSettled}`, `Effect::{Pan([f32;2]), Frames, Close}` (`:12-60`). `step` (`:62-124`) is pure: pan only starts `if zoomed && on_body` (`:76`), a pan that moved never closes (`:100-104`), `GlideStart` cancels a pan, `Follow`/`GlideSettled` end a pan once un-zoomed. **Scale/offset are not in the machine** — a frame of a glide or pan changes no state (explicit design note `:1-3`). `dragging()` `:127`.

### Performance contract

Pan is `Live<[f32;2]>` + `El::live_offset` (`crates/rune/src/el.rs:526`), so an active drag or a non-pinch wheel pan calls `tx.live_only()` (`crates/rune/src/el/tx.rs:403`) and rebuilds nothing. Zoom, fit, cursor changes rebuild. Tests: `preview_dragging_and_wheeling_a_zoomed_image_move_without_building_the_view` (`tests/integration/image_zoom.rs:361`), `preview_live_pan_leaves_on_screen_what_the_view_builds` (`:414`).

### `Stage` / `StageZoom` — embedded pane variant

`stage.rs`: `Stage::new(lens, natural, image)`, `.grows(bool)` (SVG), `.icons`, `.labels`, `.build(&StageZoom, &Kit, size) -> El` (`:379-405`). No glide, no keys, no modal: everything is `tx.instant()`. Fit leaves **48 pt** total margin (`:319`). Scale range `min_zoom = min(0.25, 1/fit)`, `max_zoom = max(8, 1/fit)` (`:134-136`). Click (not double-click) toggles: reset if zoomed, else `zoom_at(1/fit)` = 100% (`:234`). Pan bound `:139-142`:

```rust
let limit = (natural * fit * (zoom - 1.0) / 2.0).max(0.0);   // clamps to the FITTED FOOTPRINT
```

Consequence (verified against `stage_tests.rs:59-71` and `tests/integration/image_zoom.rs:143-179`): at 2× in a 400×300 pane with a 336×252 fit, pan is ±168, so the image's outer letterbox margin is **unreachable** — you can never pan to the picture's right/bottom edge. Deliberate ("letterboxing included"), but wrong for a lightbox.

Drag on the image element compensates for the element moving by tracking `press + d.dx/dy` (`:217-226`, rationale in `StageGesture::Panning::press` doc `:29-30`).

### What `image_zoom` cannot do for a lightbox

- **No slides**: one image, one state; `reset()` per image, no index.
- **Layout is hard-coded full-window**: root is `absolute(0,0).w_full().h_full()` (`:422`); body = window minus `BAND=44` top/bottom and 3 % side gutters. It cannot be embedded or given a rect; it is an overlay, not a `rect`-driven lightbox body.
- **No touch pinch on iOS/touchscreens**: `on_magnify` is registered only `if cfg!(target_os = "macos")` (`:332-334`), although Rune delivers `MagnifyEvent` for touchscreens too (`crates/rune/src/input/canvas_input.rs:271-278`). On iOS a pinch therefore does nothing; only the buttons/keys zoom. Workaround is impossible cleanly: the public API has `zoom_in/zoom_out/fit` but **no public `zoom_at`/`pan`**, so a custom `on_magnify` cannot drive `ImageZoom` faithfully (`math::zoom_at` needs the private `ZoomBounds`).
- **No inertial pan/fling**, no rubber-band; wheel momentum is merely applied as deltas (`WheelEvent::momentum` is ignored).
- **No pull-down-to-dismiss, no swipe-between, no counters/captions/thumbnails, no RTL awareness** (`Drag::direction()` at `crates/rune/src/el/handlers.rs:325` is never consulted).
- Spring (`Glide`) is private; `image_zoom/gesture.rs` *is* reusable.

---

## 2. `zoom_pan` — the generic "any content in a pane" engine

### API

`ZoomPan` (`zoom_pan/mod.rs:87-94`): `new()` `:109`; `scale() -> f32` `:114`; `fitted() -> bool` `:117`; `panning() -> bool` `:120`; `content_rect() -> [f32;4]` `:123`; `to_content([f32;2]) -> [f32;2]` `:131`; `to_viewport` `:138`; `fit(&mut Tx)` `:145`; `zoom_at(scale, at, &mut Tx)` `:153`; `zoom_by(factor, &mut Tx)` `:164`; `pan_by(delta, &mut Tx) -> bool` `:170`.

`Canvas<S>` (`canvas.rs`): `new(lens, content_size: [f32;2], content: El)` `:46`; `scaled(lens, content_size, |scale| El)` `:52` (rebuild-time LOD); `.key(String)` `:72`; `.label` `:78`; `.padding(f32)` `:85`; `.min_scale(f32)` (default **0.25**) `:92`; `.max_scale(f32)` (default **8**) `:98`; `.grows(bool)` (default false; allow fit > content size) `:105`; `.build(&ZoomPan, size: [f32;2]) -> El` `:112`.

```rust
// doc example, canvas.rs:17-31
Canvas::scaled(|s: &mut App| &mut s.zoom, [784.0, 600.0], |scale| tree(scale >= 0.5))
    .min_scale(0.35)
    .padding(12.0)
    .label("Chain of command")
    .build(&s.zoom, pane)
```

### Model

`View::{Fit, Held{scale, pan}}` (`:35-41`). `scale` is **absolute: 1 = the content's own layout size** (opposite convention to `ImageZoom`). `pan` is the content centre's offset from the pane centre. `Geom` (`:45-53`) carries content, viewport, padding, min/max, grows; `fit_scale` `:67-72` = `min(room/content)` clamped to `[min_scale, max_scale]`, and `.min(1.0)` unless `grows`. A fit below `min_scale` is allowed to overflow and become pannable (test `zoom_pan/tests.rs:27-37`). `clamp_pan` `:80-83` uses the same `clamp_axis` as `image_zoom`, i.e. **viewport-coverage clamping** (edges reachable, centred when it fits).

`zoom_at` (`:153-161`) is the standard anchor formula with `a = at - viewport/2`; `hold()` (`:188-196`) clamps, rejects no-ops (so `pan_by` returns false and the view stays `Fit`), and commits with `tx.instant()`.

Transform application (`canvas.rs:113-141`):

```rust
let (scale, [x, y]) = zoom.measure(Geom { content, viewport: size, padding, min_scale, max_scale, grows });
content.absolute(x, y).size(self.content[0], self.content[1]).origin(0.0, 0.0).scale(scale).live_offset(&zoom.pan)
```

So the content is laid out at `content_size`, scaled about its **top-left** with `El::scale` (`crates/rune/src/el/visuals/motion.rs:18`, `.origin(0,0)` `:61`; layout keeps unscaled size, hit testing follows the drawn rect) and panned with a live offset. The pane is `.clip_soft(0.0)` `:137` (hard-ish clip), `focusable(true)`, cursor Grab/Grabbing `:126-130`.

Handlers (`canvas.rs:145-157`): `on_drag` (focus on Down), `on_wheel`, `on_key`, and `on_magnify` again **only on macOS**.

Semantics: drag pans always (no threshold before the first pan? `zoom_pan/gesture.rs:8` `DRAG_THRESHOLD = 3.0`, applied until `moved`); a plain wheel pans overflowing content and returns `false` when nothing moved, so an enclosing scroll view can take it (`:252-259`); ctrl/cmd wheel or pinch zooms about the pointer; double-click (no drag, `clicks == 2`) fits; `+`/`=`/`-`/`_` step by √2 about the middle and `0` fits, bare or with ⌘/Ctrl (`:267-282`). A cancelled drag restores the pre-press view (`gesture.rs:57-60`).

Performance: `pan_live` (`:200-205`) calls `tx.live_only()` only while `Held`; `measure` (`:209-214`) re-syncs the live pan each build, so a resize clamps.

### Limits relevant to a lightbox

- **Everything snaps**: `tx.instant()` everywhere, `El::scale` changes land at once; no easing, no interruptible zoom (though `El::scale` has its own layout spring, using it while `live_offset` jumps would drift the anchor).
- `content_size` is fixed at build time; a per-slide natural size means rebuilding `Canvas` per slide (fine) but there is no notion of pages.
- No image-specific "fit never above 100%" story beyond `grows(false)`; no cover mode.
- Same macOS-only pinch gate → no touch pinch on iOS.
- No momentum on drag release, no rubber-band, no pull-down dismiss, no RTL, no keyboard panning (arrows do nothing).
- `to_content`/`to_viewport` exist but no public "current pan" accessor beyond `content_rect()`.

---

## 3. Primitives underneath (what to build on)

| Need | Rune primitive | Cite |
|---|---|---|
| pointer gesture w/ Down/Move/Up, per-element points | `El::on_drag(Fn(&mut S, &mut Drag, &mut Tx))` | `crates/rune/src/el/handlers.rs:89`; `Drag { phase, x, y, w, h, start_x/y, dx, dy, data, clicks, .. }` `:255-282`, `cancelled()` `:287`, `direction()` `:325` |
| wheel / trackpad scroll, 2-finger touch pan | `El::on_wheel(Fn(&mut S, WheelEvent, &mut Tx) -> bool)`; `WheelEvent { dx, dy, x, y, mods, phase, momentum, precise, notch, touch }` | `crates/rune/src/input/canvas_input.rs:23-46, 238`; ownership/phasing `:205-219` |
| pinch, ctrl-wheel | `El::on_magnify`; `MagnifyEvent { delta, x, y, phase, wheel }` (`delta` ⇒ scale by `1+delta`) | `canvas_input.rs:83-96, 298`; runtime path `crates/rune/src/runtime/input/gesture.rs:398` |
| rotation / smart magnify (unused) | `El::on_rotate`, `El::on_smart_magnify` | `canvas_input.rs:329, 358` |
| cheapest pan | `Live<[f32;2]>` + `El::live_offset` + `Tx::live_only()` | `el.rs:526`, `tx.rs:403` |
| zoom transform | `El::scale(k)` + `El::origin(x,y)` (layout keeps unscaled size, text re-rasterizes) | `el/visuals/motion.rs:18, 61` |
| clipping | `.clip_soft(fade)`, `.clip_fade_linear(l,t,r,b)`, `.clip_rounded` | `el/visuals/paint.rs:379, 472, 396` |
| fade-out over padding instead of a hard cut | `clip_fade_linear(12,12,12,12)` | `image_zoom/mod.rs:415` |
| explicit state machine | `enum State` + `fn step(&mut State, Event) -> Effects<Effect>` (`Effects::{none, one, two}`, iterable) | `crates/rune-core/src/machine.rs:80-135` |
| easing | `Tx::instant()`, `tx.animated()`, `tx.wake_after`, `tx.wake_at`, `tx.clock()` | `tx.rs:425, 437, 240, 359, 324` |
| analytic spring | `rune::Spring::new(duration, bounce).sample(x0, v0, target, t) -> (value, velocity)` | `crates/rune-motion/src/spring.rs:30, 103`; re-export `crates/rune/src/lib.rs:419` |
| focus trap / modal | `El::modal_tx(click_outside, Fn(&mut S, &mut Tx))`, `Tx::focus(key, ring)` | `el/focus.rs:676, 40` |
| measuring the pane | `Cx::layout_size(key)`, `crate::memo::layout_size` | `crates/rune/src/runtime/layout_read.rs:351`, `crates/rune/src/memo/reads.rs:153` |

---

## 4. Reuse or template?

**Neither component can be dropped into a lightbox, and `Preview` should not be used at all.** `Preview` hard-codes full-window geometry (`BAND`, `PAD`, 3 % gutters), owns the whole focus/modal layer, and resets per `ImageZoom`. `Stage` is a pane widget with a wrong pan bound (edges unreachable) and click-to-100% semantics. `Canvas` is much closer (it *is* "content + transform + gestures"), but it snaps everything, has no slide/dismiss/swipe model, and its scale convention (1 = content size) forces you to lay the image out at natural pixels and think in absolute scale.

What is genuinely reusable **as code**:

1. **`rune_kit::image_zoom::math`** — public, dependency-free: `ZoomView`, `ZoomBounds`, `zoom_at`, `pan_by`, `clamp_view`, `clamp_axis`, `wheel_zoom_factor`, `detail_scale`, `max_scale`, `STEP`, `FIT_VIEW`. This is exactly the lightbox zoom math with the fit-relative convention. Take it as-is.
2. **`rune_kit::image_zoom::gesture`** — public, scale-free state machine (`State`/`Event`/`Effect`/`step`) with backdrop-press-vs-pan disambiguation, click suppression, and glide/pan pre-emption. Reusable verbatim for a lightbox body; extend with your own `Swipe`/`Dismiss` variants and a new `step` wrapper.
3. **Patterns to copy, not import**: the `Live<[f32;2]>` pan + `tx.live_only()` discipline (`image_zoom/mod.rs:128-132, 156-161, 300`); `instant_changes()` on the moving image; `drag` on a *stationary* container (so `Drag::x/y` don't move under you) or the `press + d.dx` trick (`stage.rs:217-226`); `tx.wake_after(Duration::ZERO)` from `poll` to drive a glide.
4. **Replace `glide.rs` with `rune::Spring`** — `Spring::new(0.3, 0.0).sample(x0, v0, target, dt)` is the same analytic critically-damped step and is public; you get retargeting-with-velocity for free (keep `target` and `velocity` per axis, exactly as `Glide` does).

**Constants to change for a lightbox** (all in `image_zoom`): `BAND 44`/`PAD 12`/3 % gutters and the ±8× natural clamp (`math.rs:7`), `STEP √2` (`math.rs:10`) and the 0.3 s glide (`glide.rs:8`), the ±30 wheel clamp/`e^0.3` per event (`math.rs:71-73`), the double-click rule `1/k if ≥1.5 else 2` (`math.rs:64`), the `MAX_NATURAL_ZOOM 8`. Pan clamping (`clamp_axis` to viewport) is the right behaviour and should be kept; `Stage`'s footprint clamp (`stage.rs:139-142`) is the one that must not be copied.

**Missing pieces you must write, with the primitive to use:**

- **Horizontal slide + snap**: no pager exists. Build `Live<f32>` page offset + `on_drag` with `Drag::direction()` for RTL (`handlers.rs:325`); snap by sampling `Spring` from `poll`, or by committing the index with `tx.instant()` and letting `El::live_offset` carry the motion.
- **Pull-down-to-dismiss**: `on_drag` on the non-zoomed body only (when `zoomed()` is false), translate + fade with `live_offset`/`live_opacity`, threshold on `dy`, and `on_close` semantics borrowed from `Preview::press` (`mod.rs:275-302`) so a drag that moved never counts as a click.
- **Inertia**: nothing exists. Track pointer velocity yourself across `Drag::Move` and run a decaying offset in `poll` (`tx.wake_after`); note `WheelEvent::momentum` gives you OS trackpad coasting for free on wheel pans, but not on drag release.
- **Pinch on touch**: register `on_magnify` **unconditionally** (do not copy the `cfg!(target_os="macos")` gate at `image_zoom/mod.rs:332`, `canvas.rs:154`), and remember touch two-finger midpoint movement also arrives as `on_wheel` with `touch == true` (`canvas_input.rs:215-219`) — `image_zoom` gets this right by only treating ctrl/cmd as pinch.
- **Fit vs 100 %**: with the fit-relative convention, 100 % is `1/fit_ratio`; expose `fit_ratio` from your measure step (as `ImageZoom::level` does) instead of `ZoomPan`'s absolute scale.
- **Counter / captions / thumbnails / close chrome**: no kit component exists; they are ordinary `row`/`text`/`el` work, but note `Preview` already solves the localized zoom bar (`rune::labels::Label::{ZoomIn,ZoomOut,ZoomToFit,Close}`, `mod.rs:430-435`, exercised in `crates/rune-kit/tests/labels.rs:42-44,157-165`) and `Tabular` digits to stop the level jumping (`mod.rs:441,453`).

Verdict: **use `image_zoom::math` and `image_zoom::gesture` directly, copy the `Live`-pan + `poll`-driven `Spring` architecture, and write a new engine**; do not wrap `Preview`/`Stage`, and only borrow `Canvas`'s `El::scale`+`origin(0,0)` + `live_offset` transform recipe if you need content that is not a single image.