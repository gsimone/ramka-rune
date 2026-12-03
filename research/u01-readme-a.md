# Rune core API, part 1 — app model, layout, styling, keys, events, state, async

**Checkout note:** the task's path `…/ramka-rune/reference/rune` does not exist. The real Rune checkout (branch `dev`) is `/Users/gsimone/Projects/00.Anomaly/rune`. Below `$RUNE` = `/Users/gsimone/Projects/00.Anomaly/rune`.

Verification method: every signature below was grepped from source; docs quoted from `$RUNE/crates/rune/README.md`.

---

## 1. App model

The whole app is: one `State` value, one `fn view(&State, &mut Cx<State>) -> El`, and a runtime that owns both.

```rust
pub struct AppSpec<S: 'static> {
    pub title: &'static str,
    pub size: (f32, f32),                      // logical points
    pub min_size: Option<(f32, f32)>,
    pub init: fn() -> S,
    pub view: fn(&S, &mut Cx<S>) -> El,        // a fn pointer, not a closure
    pub scenes: &'static [(&'static str, fn(&mut S))],
    pub fonts: &'static [&'static [u8]],
    pub families: (&'static str, &'static str),
    pub setup: Option<fn(&mut S, Waker)>,
    pub poll: Option<fn(&mut S, f64, &mut Tx) -> bool>,
    pub on_key: Option<fn(&mut S, &KeyEvent, &mut Tx) -> bool>,
}
impl<S> AppSpec<S> { pub fn new(title, size, init: fn() -> S, view: fn(&S, &mut Cx<S>) -> El) -> Self }
```
`$RUNE/crates/rune/src/tooling.rs:17-58`. `pub fn run<S: 'static>(spec: AppSpec<S>)` (`tooling.rs:289`) opens one window and quits when it closes.

Canonical minimal app, `$RUNE/examples/hello/src/main.rs:9-34`:

```rust
#[derive(Default)] struct State { on: bool }

fn view(s: &State, _: &mut Cx<State>) -> El {
    let t = tok::theme(true);                                     // dark tokens
    let label = text(if s.on { "Lights on" } else { "Lights off" })
        .font(type_::TITLE).color(t.text);
    let knob = el().key("knob").size(18.0, 18.0).radius(9.0).fill(t.knob)
        .absolute(if s.on { 18.0 } else { 2.0 }, 2.0);
    let switch = el().key("switch").role("switch").label("Lights").checked(s.on)
        .focusable(true).size(38.0, 22.0).radius(11.0)
        .fill(if s.on { tok::accent(0, true) } else { t.control_off })
        .motion(motion::SNAPPY)
        .on_press(|s: &mut State| s.on = !s.on)
        .child(knob);
    col().w_full().h_full().center().gap(16.0).fill(t.bg).child(label).child(switch)
}

fn main() {
    rune::run(AppSpec::<State> {
        scenes: &[("on", |s| s.on = true)],
        ..AppSpec::new("Hello", (320.0, 200.0), State::default, view)
    });
}
```

Consequences of `view` being a `fn` pointer: it cannot capture. Reusable pieces are free functions `fn thumb(s: &State, i: usize, cx: &mut Cx<State>) -> El` (see `examples/todo/src/main.rs:56` `fn progress(...)`), or `memo(id, version, build)` with a capturing closure (`memo.rs:434`). `El` is `Clone` (`el.rs:363`), so a component can build and return one; child builders consume `self` (`el.rs:610`).

**Frame model.** Handlers are queued and run between frames with `&mut S`; then the view re-runs and the diff retargets property tracks. Hover and press only retarget tracks and never re-run the view (`README.md:10-14`). Every event a handler takes re-runs the view, diffs and lays out (`README.md:722`) unless the handler says `tx.live_only()`.

**App lifetime beyond one window** (`README.md:827-858`): `rune::App::new(spec).init(closure).keep_running().on_ready(|w| ..)`, with `AppHandle` (`Clone + Send + Sync`) exposing `handle.update(|s, tx| ..)` / `handle.update_if(|s, tx| -> bool)` (`app/handle.rs:135-147`), `activate/open/close/minimize/quit`.

**Test harness** (headless, deterministic virtual clock), `hello` test at `examples/hello/src/main.rs:41-58`:

```rust
let env = Env { system_dark: true, scale: 2.0 };          // Env { system_dark, scale } (runtime/cx.rs:5-8)
let mut rt = Runtime::new(State::default(), view, (320.0, 200.0), env);   // runtime.rs:481
rt.frame(0.0);                                           // api/frame.rs:11 -> bool
let (x, y) = rt.find("switch").unwrap();                 // centre of keyed element (runtime/elements.rs:556)
rt.pointer_down(x, y); rt.pointer_up(x, y);
rt.presented("knob").unwrap().0                          // drawn [x,y,w,h] (elements.rs:607)
```

---

## 2. El builder, identity, keys

Constructors (`el.rs:436-482`): `row()`, `col()`, `el()` (all `-> El`), `text(impl Into<String>)`, `rich(impl Into<String>, Vec<Span>)`, `icon(&'static Icon, f32)`, `spacer()`, `canvas(Shape)`, `positioned_text(&PositionedText)`.

Builder shape: by-value `mut self -> Self` plus an in-place `set_*`/`push_*` twin for almost everything.

```rust
pub fn key(self, key: impl Into<String>) -> Self                 // el.rs:588
pub fn child(self, child: El) -> Self                           // el.rs:610
pub fn children(self, impl IntoIterator<Item = El>) -> Self     // el.rs:625
pub fn push_child(&mut self, child: El) -> &mut Self            // el.rs:616
```

Keys are identity among siblings. Duplicates: the first keeps the key, later ones are renamed `key#dup1`, … and a warning names both call sites (`el.rs:582-586`). Keys are one namespace shared with `rune-kit`; scope app keys with a path or prefix (`README.md:214-220`). Key paths (`"inspector/label"`, `"dialog/slide-3"`) work for `Cx::layout`, `Tx::scroll_into_view`, `tx.fly_text`, and `Runtime::find` (`elements.rs:550-556`; `README.md:214-220`).

Keyed nodes retain their runtime identity (scene node, Taffy cache, `Live` subscriptions, memo entries). For the lightbox: key each slide `format!("slide-{i}")` and each thumbnail `format!("thumb-{i}")`, and the lightbox root `"lightbox"`; do **not** key by array index of visible order under RTL/reorder unless the key really identifies the item.

Declarative animation hooks live on the same struct: `.transition(Transition::opacity())`, `.transition_motion(enter, exit)`, `.matched(id)`, `.matched_motion(anim)`, `.matched_in_place()`, `.enter_in_instant()`, `.live_scale/offset/opacity/rect`. Shared-element morph is exactly `El::matched` (`el/motion.rs:300-371`, docs `README.md:292-291`) — see §7.

---

## 3. Layout

Taffy 0.15 at the target state; text sizes round up to whole device pixels (`README.md:18`). Base defaults differ from CSS `div`: every element is `display:flex`, `position:relative`, `flex-shrink:0`, `box-sizing:border-box`; `row()`/`el()`/`text()` are `flex-direction:row`, `col()` is `column` (`README.md:35`).

Core builders (`el/layout.rs`, `el/layout/place.rs`, `el/layout/spacing.rs`):

```rust
w(f32) h(f32) size(f32,f32) w_full() w_frac(f32) w_fit()      // layout.rs:12-110
h_frac h_full h_fit  min_w  max_w  min_h  max_h  aspect_ratio(r)  aspect_fit(r)
grow(f32)            // flex: g 1 0        spacing.rs:16
shrink()             // flex-shrink:1, min-width:auto -> 0   place.rs:27
padding(f32) px(f32) py(f32) gap(f32) gaps(row,column)       spacing.rs:27-129
center() center_x() center_y() items_center() justify_start/center/end/between/around/evenly
absolute(left, top)                                          // place.rs:149
pin(Option<f32>, Option<f32>, Option<f32>, Option<f32>)      // place.rs:162
```

`absolute` and `pin` position against the parent's **padding box** (every element is a containing block, `README.md:35,43`). There is no viewport-fixed positioning: a full-window scrim must be a child of a `w_full().h_full()` root (or any ancestor sized to the window) and be the last child for paint order.

Grid exists but is limited: `.equal_columns(n)`, `.auto_fit_columns(min)`, `.auto_fill_columns(min)`, `.grid_cell(col)` (`README.md:42`); arbitrary tracks, areas, `auto-flow`, and non-first-row placement have no builder (`README.md:47`).

**Layout gotchas that bite the lightbox** (`README.md:21-33`):
- `.grow(1.0)` is `flex: 1 1 0` — zero basis. In an auto-height `col()` there is no free space, so a grown `.scroll()` viewport collapses to 0 pt. Bound an ancestor (`.h_full()`, `.h(..)`) or set `.min_h(0.0)`.
- Flex items have an automatic minimum of their content size: a nested flex column overflows its parent instead of shrinking and its scroll never scrolls. Put `.min_h(0.0)` on *each* column between the bounded ancestor and the viewport.
- `.virtualize`/`.virtual_rows` only work on a growth stack inside a `.scroll()` viewport (vertical only, `README.md:566`).

**Horizontal scrolling** (`.scroll_x()`, `.scroll_xy()`) is the filmstrip primitive: at commit a `scroll_x` viewport forces `flex-direction: row`, gives every direct child `flex-shrink: 0`, and rewrites a child whose width is `auto` or `100%`/`.w_full()` to `max-content` (`README.md:40`; implementation in `runtime/commit/flatten.rs`). So slides that must be viewport-wide need an **explicit point width**, read from the viewport:

```rust
let w = cx.layout_size("strip").map(|s| s[0]).unwrap_or(390.0);
```
`Cx::layout(key) -> Option<[f32;4]>`, `layout_size -> Option<[f32;2]>`, `layout_with(key, f)` re-runs the view only when `f` of the rect changes (`runtime/layout_read.rs:324-360`).

Layout reads are window points, "as if every scroll viewport were at its origin", so a scroll never re-runs the view (`README.md:791`).

---

## 4. Styling

Paint/visuals (`el/visuals/paint.rs`, `image.rs`, `motion.rs`):

```rust
fill(Color) radius(f32) border(w, Color) border_sides([f32;4], Color) border_layout()
shadow(y, blur, Color) box_shadow(Shadow) opacity(f32) blur(sigma)
gradient(top, bottom) radial_gradient(center:[f32;2], radius, stops) linear_gradient(angle_rad, stops)
clip_soft(fade) clip_rounded(r) clip_corners([f32;4]) clip_fade(l,t,r,b)
pixels(&Pixels) pixels_fit(&Pixels, SurfaceFit) image_filter(..) pixels_tint(..)
scale(k) rotate(rad) origin(x, y) press_scale(k) press_offset(x, y)
hover(Color) press(Color) hover_fill(Color) press_fill(Color) hover_border(..) press_border(..)
```

Notes: `shadow`'s `blur` follows CSS (`σ = blur*0.5`), whereas `.blur(sigma)` is σ directly (`README.md:89-92`). `.border` paints inside the box and takes zero layout space unless `.border_layout()` (`README.md:35`). `.scale`/`live_scale` do **not** clip to the parent; hit testing follows the drawn rect in paint order, so put `.clip_soft(0.0)` or `.clip_rounded(r)` on the **unscaled** viewport wrapping a zoomed image, not on the scaled element (`README.md:275-279`, §7).

Text (`el/text.rs`): `text(..)` does **not** wrap by default (`TextSpec.wrap = false`, `el/text_spec.rs:287`); call `.wrap()` (`el/text/wrap.rs:8`) for captions. `.color(Color)`, `.font(TextStyle)` where `TextStyle { size, weight, family, line_height, tracking, .. }` and `TextStyle::new(size, weight)` (`rune-core/src/tok.rs:63-93`), `.align(Align)`, `.align_y(Align)`, `.truncate()`.

Tokens (`rune-core/src/tok.rs`): `tok::theme(dark: bool) -> Theme` — a flat struct of 17 named `Color`s (`bg, card, card_border, text, text_secondary, separator, control_track, control_off, indicator, knob, hover, press, shadow, shadow_soft, edge, knob_shadow`) authored in OKLCH (`tok.rs:160-205`); `tok::accent(i, dark)` over six accents; `space::{S1,S2,S3,S6}`, `radius::{SM,MD,LG}`, `type_::{TITLE, BODY, LABEL, ..}`, `motion::{SNAPPY, DEFAULT, CALM, LEAD}` (`tok.rs:1-30,136`). `Theme::from_json(src, dark)` reads app themes (`rune-core/src/theme.rs:108`); these are data, not Rune-owned.

`Cx` view-level defaults: `cx.foreground(Color)`, `cx.focus_ring(w, offset, color)`, `cx.press_cursor(Cursor::Pointer)` (`runtime/cx.rs:567,574,602`). `Cx` is per-frame environment + read recorder, **not** app state; its read methods take `&self` and register dependencies.

---

## 5. Events, state updates, coordinate spaces

Handler builders (exact signatures):

```rust
// el/handlers.rs
pub fn on_press<S: 'static>(self, f: impl Fn(&mut S) + 'static) -> Self                        // :6
pub fn on_press_tx<S: 'static>(self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self            // :10
pub fn on_press_tx_any(self, f: impl Fn(&mut Tx) + 'static) -> Self                           // :43
pub fn on_background_press<S>(self, f: impl Fn(&mut S) + 'static) -> Self                      // :56 (no role/focus change)
pub fn on_double_press<S>(self, f: impl Fn(&mut S) + 'static) -> Self                          // :68
pub fn on_double_press_tx<S>(self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self              // :71
pub fn on_drag<S>(self, f: impl Fn(&mut S, &mut Drag, &mut Tx) + 'static) -> Self              // :89
pub fn on_drag_any(self, f: impl Fn(&mut Drag, &mut Tx) + 'static) -> Self                     // :95

// el/focus.rs
pub fn on_key<S>(self, f: impl Fn(&mut S, &KeyEvent, &mut Tx) -> bool + 'static) -> Self       // :143
pub fn on_key_any(self, f: impl Fn(&KeyEvent, &mut Tx) -> bool + 'static) -> Self              // :168
pub fn on_key_preview<S>(self, f: impl Fn(&mut S, &KeyEvent, &mut Tx) -> bool + 'static) -> Self // :196

// input/canvas_input.rs
pub fn on_wheel<S>(self, f: impl Fn(&mut S, WheelEvent, &mut Tx) -> bool + 'static) -> Self     // :238
pub fn on_magnify<S>(self, f: impl Fn(&mut S, MagnifyEvent, &mut Tx) -> bool + 'static) -> Self // :298
pub fn on_rotate<S>(self, f: impl Fn(&mut S, RotateEvent, &mut Tx) -> bool + 'static) -> Self   // :353

// el/layout_watch.rs
pub fn on_layout<S>(self, f: impl Fn(&mut S, [f32;4]) + 'static) -> Self                       // :77
pub fn on_visible<S>(self, f: impl Fn(&mut S, bool, &mut Tx) + 'static) -> Self                // :195
pub fn on_mount<S>(self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self                        // :244
pub fn on_scroll_offset(self, f: impl Fn(ScrollPos) + 'static) -> Self                         // :287  <-- no &mut S
```

Semantics:
- `on_press` fires on release **inside** the element (`README.md:203`), and promotes a default `group` role to `button` (`el/handlers.rs:14-19`). `on_double_press` fires on the second press within the system double-click interval and 4 pt, while `on_press` still runs for each press (`README.md:237-247`).
- `on_drag`: `Drag { phase: Phase::{Down,Move,Up}, x, y, w, h, start_x, start_y, dx, dy, data: f32, clicks: u32 }` (`el/handlers.rs:255-282`). `x/y/start_*` are element-local; `dx/dy` are **window** points; `data` is a per-gesture scratch float; `cancelled()` on a cancelled Up; `direction()` returns the resolved `Direction` (`:313-325`).
- `on_wheel` bubbles innermost-first past scroll viewports and must return `true` to take the delta and own the rest of the gesture (`README.md:569-575`). `WheelEvent` carries `dx, dy, x, y, mods, phase, momentum, precise, notch, touch` (`input/canvas_input.rs:23-46`). `on_magnify` gets `MagnifyEvent { delta, x, y, phase, wheel }` — `delta` is a fraction, so scale by `1 + delta` — and Ctrl+wheel arrives here as well (`README.md:576-583`).
- Key routing is a fixed 12-step cascade; for a lightbox the useful slots are `AppSpec::on_key` (last, and for every key when nothing is focused), `El::on_key` on the focused element and its ancestors (skipped while a text field has focus), and Escape dismissing the topmost `.modal` (`README.md:342-393`).
- Coordinate spaces table: `README.md:777-796`. `on_press_tx`/`on_double_press_tx`/`on_middle_press` expose `tx.press_point() -> Option<PointerEvent>` (local `x/y`, window `window_x/window_y`; holds for keyboard activation too) — this is how you double-click-zoom **at a point** (`README.md:798-805`).

**State updates.** Handlers only mutate `S`; nothing commits until the handler queue drains. A commit is then diffed, laid out, and animated toward the new target. Per-commit modifiers on `Tx` (`el/tx.rs`):

```rust
tx.instant()        // :425  layout snaps, entrances/exits land at once (drag-follow, no animation)
tx.settle()         // :469  no animation, land every running track
tx.animated()       // :437  force motion in a commit no input caused
tx.motion(spring)   // :444  spring for this change's layout
tx.motion_curve(anim) // :455
tx.color_motion(spring) // :474
tx.live_only()      // :403  skip view/diff/layout for this event (see below)
tx.wake_after(Duration) // :240
tx.wake_at(f64)     // :359
tx.request_poll()   // :271
tx.clock() -> f64   // :324  seconds on the runtime clock (virtual headless)
tx.scale() -> f32   // :342  device px per point
tx.scroll_to(key, x, y) / scroll_to_with(key,x,y,spring) / scroll_to_instant(key,x,y) / scroll_to_x / stop_scroll  // el/tx/scroll.rs:112-160
```

Drag-follow, pinch and pull-down should write `Live` values and call `tx.live_only()`; the docs measure 0 view runs/frame and 2.0 ms vs 13.7 ms on 2,000 cards (`README.md:720-770`). The debug build checks that a `live_only` handler did not change anything the view reads (`README.md:744-756`).

For multi-phase gestures use `rune::machine::{Attempt, Effects, Seq}` (`README.md:1466-1507`) — one `enum State`, one `fn step(&mut State, Event) -> Effects<E>`, timers fed back as `Due` events. This is the sanctioned way to model swipe/pinch/pull-down rather than a pile of bools.

---

## 6. Async / effects

There is no `useEffect`, no async view, no future in a handler.

- `AppSpec::setup: Option<fn(&mut S, Waker)>` runs once with `Waker = Arc<dyn Fn() + Send + Sync>` (`rune-core/src/lib.rs:55`). Store it where a worker can call it; calling it makes the loop run `poll`.
- `AppSpec::poll: Option<fn(&mut S, f64, &mut Tx) -> bool>` runs at the start of a frame, and again after any non-`live_only` handler, up to 4 rounds (`README.md:684-700`). Return `true` **only** when visible state changed; an idle window then draws nothing.
- Timers: `tx.wake_after(Duration)` / `tx.wake_at(tx.clock() + d)` schedule a poll, no timer thread (`el/tx.rs:240,359`). Debounce by keeping the latest due time in state.
- Off-thread work: `rune::task::spawn(name, work)` / `spawn_after(name, delay, work)` (`rune-core/src/task.rs:102,116`), or `AppHandle::update_if(|s, tx| -> bool)` from any thread (`app/handle.rs:147`).
- Latest-wins requests (`rune::Latest`): `Latest::default().debounce(d)`; `set_waker(waker)` in `setup`; `request(input, |q| work(q))` in a handler; `take()` in `poll` (`README.md:1425-1464`).
- Image loading: `ImageCache::new(waker)`, then `cache.load(bytes) -> Image` or `load_scaled(bytes, size_pt, scale)` (`rune-image/src/cache.rs:34,59,116`); the waker wakes `poll`. `examples/matched/src/main.rs:136-138`:
  ```rust
  fn setup(s: &mut State, waker: Waker) { s.cache = Some(ImageCache::new(waker)); }
  ```
- `App::on_ready(|window_handle| ..)` starts slow work after the first frame (`README.md:1295-1300`).
- `El::effect(mark)` is unrelated: it is a GPU-compositor effect slot, not a side effect.

---

## 7. What Rune cannot do for a lightbox, and the best workarounds

1. **No scroll snapping / paging.** `ScrollSpec` has exactly one field, `stick_bottom` (`el/scroll.rs:375-382`); `scroll_x` gives free momentum, rubber-banding and clamping, no `scroll-snap-type`, no page callback. Workaround: own the carousel. Track `offset: Live<f32>` and `page: usize` in state, drive the strip with `.live_offset(&offset)` inside a fixed-width `.clip_soft(0.0)` viewport, update it 1:1 in `on_drag` with `tx.live_only()`, then on `Phase::Up` pick the target page from `dx` and `rune_motion::VelocityTracker<f32>::velocity()` (`rune-motion/src/gesture.rs:53-90`) and animate the `Live` yourself (a `Tween`/spring stepped in `poll`/`wake_after`, or commit `tx.motion(SPRING); page = target` so layout animates — but layout animation cannot carry fling velocity). Use `scroll_x` **only for the thumbnail strip**, with `tx.scroll_into_view(key)` to centre the active one.
2. **No viewport-fixed / z-index.** Absolute resolves to the nearest ancestor (`README.md:35,43`); stacking is tree order plus raised modal overlays. Build the lightbox as the last child of the window-sized root with `.absolute(0.0, 0.0).w_full().h_full()` and `.modal(..)`, which also lifts it above sticky content (`README.md:528`).
3. **No built-in swipe/velocity/pinch recognizer.** `on_drag` has no velocity and no axis lock; `on_magnify` gives `delta` only. Build a `machine::step` state machine; take finger velocity with `VelocityTracker`; suppress the first-finger press by using `on_magnify`'s documented activation slop (`README.md:576-598`).
4. **`on_scroll_offset` cannot change state** — signature is `Fn(ScrollPos)` with no `&mut S` (`el/layout_watch.rs:287`). It can only write `Live`/`Cell`. Reading `ScrollPos { offset, max, viewport, drawn, direction, source }` (`layout_watch.rs:52-64`) to update a counter therefore needs `Live` + `on_layout`/`poll`, or the owned-carousel approach above.
5. **Morph from thumbnail is supported — use `El::matched`.** Both the thumbnail and the full slide carry the same id; when one leaves in the same commit the other mounts, the new one starts at the old one's drawn rect with its velocity, corner radius, fill and opacity, and springs to its layout (`el/motion.rs:300-340`; working example `examples/matched/src/main.rs:143`). Constraints: ids are per window; the swap must be one commit (toggle `s.open` in a single handler); children keep final layout and are scaled to cover (that's what makes a `pixels_fit(.., SurfaceFit::Fill)` zoom undistorted); under Reduce Motion nothing flies. Do **not** try to hand-animate the thumbnail rect.
6. **Captions don't wrap by default** (`text()` → `wrap:false`); add `.wrap()` and a bounded `.w_frac(0.9)`.
7. **Slides need explicit widths inside `scroll_x`** because auto/`w_full` children are rewritten to `max-content` (`README.md:40`). Read `Cx::layout_size("strip")`.
8. **No `display:none`.** Omit elements from the tree instead (`README.md:47`); exits then play through `.transition(..)` and stay drawn until settled.
9. **Text under a moving scale re-rasterizes at bucketed sizes** and only goes crisp after 0.1 s of rest (`README.md:283-291`) — acceptable for zoom, but don't expect crisp glyphs *during* a pinch.
10. **`on_double_press` has no coordinates**; use `on_double_press_tx` + `tx.press_point()` to zoom about the click.
11. **RTL is real but mirrored at commit time**, not math you get for free: `.dir(Direction::Rtl)` mirrors rows, start/end alignment, padding, border sides, radii, horizontal scrolling and text base direction (`el/direction.rs:1-40`); `Drag::direction()` tells you the resolved flow, and `ScrollPos.direction` does the same for scroll. For a custom carousel, compute `logical_x = if rtl { w - d.x } else { d.x }` (`el/handlers.rs:313-325`) and negate the fling direction.
12. **Focus trap is solved** by `.modal(click_outside, dismiss)` / `.modal_tx(...)`: traps Tab, handles Escape, makes the background inert, restores the opener, nests in stack order (`el/focus.rs:659-720`, `README.md:333-341`). Add `.autofocus()` (`focus.rs:565`) to the close button or the dialog container so `El::on_key` (Left/Right/Escape) can be placed on the lightbox element; use `.focus_group()` only if you build a roving thumbnail row.
13. **Transform does not clip.** For pinch-zoom: scale wrapper `el().live_scale(&zoom).live_offset(&pan)`, and clip the *outer* viewport with `.clip_soft(0.0)` (`README.md:275-279`). Hit testing follows drawn rects; presses outside the drawn image go to siblings.
14. **No per-frame animation callback.** Motion comes from layout springs (`tx.motion`), `Live` values stepped in `poll`, `El::looping`, or `El::on_layout` (which fires per scroll frame and can say `live_only`). There is no generic `requestAnimationFrame` closure attached to an element.

Minimal correct shape of the overlay (compiles against the APIs above):

```rust
fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = tok::theme(true);
    let mut root = col().w_full().h_full().fill(Color::BLACK);
    // ... thumbnails strip: row().key("strip").scroll_x(), each thumb .key(..).matched(..)
    if s.open {
        let w = cx.layout_size("lightbox").map(|r| r[0]).unwrap_or(800.0);
        let slide = el().key(format!("slide-{}", s.i))
            .matched(format!("photo-{}", s.i))
            .w(w).h_full()
            .pixels_fit(&s.pictures[s.i], SurfaceFit::Fill);   // Fill: zoom without distortion
        let overlay = col().key("lightbox").absolute(0.0, 0.0).w_full().h_full()
            .fill(Color::BLACK.alpha(0.94))
            .modal(true, |s: &mut State| s.open = false)
            .autofocus()
            .on_key(|s: &mut State, ev: &KeyEvent, tx: &mut Tx| match ev.key {
                Key::ArrowRight => { s.i = (s.i + 1).min(s.pictures.len() - 1); tx.instant(); true }
                Key::ArrowLeft  => { s.i = s.i.saturating_sub(1); tx.instant(); true }
                _ => false,
            })
            .child(slide)
            .child(text(format!("{} / {}", s.i + 1, s.pictures.len())).font(type_::LABEL).color(t.text));
        root = root.child(overlay);
    }
    root
}
```

(ArrowRight/ArrowLeft through `Key` per `README.md:381-405`; swap for `tx.key_base()` if the binding must follow keyboard layout.)