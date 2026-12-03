# Rune — Pointer & Gesture Input

All paths are relative to `/Users/gsimone/Projects/00.Anomaly/rune` (branch `dev`, `cbe9519`). Docs paths: `crates/rune/README.md`, `crates/rune-kit/README.md`, `WEB.md`.

## 1. The input model

Three independent families:

1. **Press/grab** — `on_press`, `on_double_press`, `on_drag`, `on_middle_press`, `on_secondary_press`, `on_edge_drag`, `on_button`. A press picks **one** target (the innermost hit element that takes a press) and is captured to it. There is no bubbling and no `stopPropagation`; an ancestor's `on_press` never hears a child's press.
2. **Observe** — `on_pointer_move(_local)`, `on_hover`, `on_hover_change`, `on_any_press`. Passive; they never take the press.
3. **Canvas gestures** — `on_wheel`, `on_magnify`, `on_rotate`, `on_smart_magnify`. These **do** bubble: innermost first, ancestor by ancestor, past scroll viewports, until a handler returns `true` (`crates/rune/src/input/canvas_input.rs:205-241`, `crates/rune/README.md:570-605`).

All handlers are queued and run between frames with `&mut S` (`crates/rune/src/el/handlers.rs:1-4`); a non-`live_only` handler re-runs the view, diffs and lays it out (`crates/rune/README.md:721-730`).

### Signatures

```rust
// crates/rune/src/el/handlers.rs:89, 68, 71, 81, 511, 159
pub fn on_drag<S: 'static>(self, f: impl Fn(&mut S, &mut Drag, &mut Tx) + 'static) -> Self;
pub fn on_double_press<S: 'static>(self, f: impl Fn(&mut S) + 'static) -> Self;
pub fn on_double_press_tx<S: 'static>(self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self;
pub fn on_middle_press<S: 'static>(self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self;
pub fn on_any_press<S: 'static>(self, f: impl Fn(&mut S, PointerButton, PointerEvent, &mut Tx) + 'static) -> Self;
pub fn on_edge_drag<S: 'static>(self, edge: SwipeEdge, width: f32, f: impl Fn(&mut S, &mut Drag, &mut Tx) + 'static) -> Self;

// crates/rune/src/el/layout/pointer.rs:9, 133, 155, 173, 185, 206
pub fn cursor(self, cursor: Cursor) -> Self;
pub fn on_pointer_move<S: 'static>(self, f: impl Fn(&mut S, PointerPress) + 'static) -> Self;
pub fn on_pointer_move_local<S: 'static>(self, f: impl Fn(&mut S, PointerEvent, &mut Tx) + 'static) -> Self;
pub fn on_hover<S: 'static>(self, f: impl Fn(&mut S) + 'static) -> Self;
pub fn on_hover_change<S: 'static>(self, f: impl Fn(&mut S, bool, &mut Tx) + 'static) -> Self;
pub fn hover_delays(self, enter: Duration, leave: Duration) -> Self;

// crates/rune/src/input/canvas_input.rs:238, 298, 353, 360, 383, 409
pub fn on_wheel<S: 'static>(self, f: impl Fn(&mut S, WheelEvent, &mut Tx) -> bool + 'static) -> Self;
pub fn on_magnify<S: 'static>(self, f: impl Fn(&mut S, MagnifyEvent, &mut Tx) -> bool + 'static) -> Self;
pub fn on_rotate<S: 'static>(self, f: impl Fn(&mut S, RotateEvent, &mut Tx) -> bool + 'static) -> Self;
pub fn on_smart_magnify<S: 'static>(self, f: impl Fn(&mut S, f32, f32, &mut Tx) -> bool + 'static) -> Self;
pub fn pointer_buttons(self, buttons: impl IntoIterator<Item = PointerButton>) -> Self;
pub fn on_button<S: 'static>(self, f: impl Fn(&mut S, PointerButton, &mut Tx) -> bool + 'static) -> Self;
```

`_any` variants (`on_drag_any`, `on_wheel_any`, `on_magnify_any`, `on_pointer_move_any`, `on_hover_change_any`) drop the state type parameter, for components mounted under any host state (`README.md:822-825`).

## 2. `Drag`: the grab gesture

```rust
// crates/rune/src/el/handlers.rs:245-282
pub enum Phase { Down, Move, Up }
pub struct Drag {
    pub phase: Phase,
    pub x: f32, pub y: f32,          // pointer, element-local
    pub w: f32, pub h: f32,          // element size at press
    pub start_x: f32, pub start_y: f32,
    pub dx: f32, pub dy: f32,        // travel since press, WINDOW points
    pub data: f32,                   // scratch across phases (e.g. grab offset)
    pub clicks: u32,                 // 1, 2, 3… (AppKit clickCount)
    // + cancelled, rtl, window, screen, edge (private)
}
impl Drag {
    pub fn cancelled(&self) -> bool;            // :287
    pub fn direction(&self) -> Direction;       // :325
    pub fn window_point(&self) -> [f32; 2];     // :332
    pub fn screen_point(&self) -> Option<(i32, i32)>; // :338
    pub fn edge(&self) -> Option<SwipeEdge>;    // :316
}
```

Rules that matter for a lightbox (`README.md:203-260`, `crates/rune/src/runtime/input/pointer/press.rs:61-196`):

- `Down` is delivered **immediately** on press (before any threshold); `Move` on every move; `Up` on release, **or cancelled** (`Escape`, window focus loss, unmount, modal, `Tx::cancel_pointer`/`Runtime::cancel_pointer`). Always check `d.cancelled()` before applying a commit (`handlers.rs:85-90`).
- The element is pointer-captured for the whole gesture: moves keep arriving after leaving its bounds; the pointer leaving the window does not end it. `Drag::x/y` stay element-local (so they are stable while the element itself moves), `dx/dy` are window travel.
- Mouse press rejects a second button, and a press that moved is no longer a click: `on_press` fires only if released inside and not dragged past 4 pt (`press.rs:321`), while `on_drag` still saw everything.
- Touch: 8 pt slop before a drag starts (`crates/rune/src/runtime/input/touch_machine.rs:17`), no long-press requirement. `.touch_drags_at_once()` removes the slop; `.touch_drag_axis(true)` restricts a finger's drag to horizontal and cancels this drag if the finger goes mostly vertical, so the enclosing horizontal strip pans instead (`handlers.rs:124-141`).
- `drag_threshold` is only the drag-out threshold, not `on_drag`'s.

**Pull-to-dismiss** adapted from `examples/sketch/src/main.rs:139-160` (axis-restricted, manual velocity because `Drag` has none):

```rust
.on_drag(|s: &mut Viewer, d: &mut Drag, tx: &mut Tx| match d.phase {
    Phase::Down => { s.start = s.pull; s.vel = 0.0; s.sample = Some((tx.clock(), 0.0)); }
    Phase::Move => {
        s.pull = (d.dy * 0.9).max(0.0);                 // dy: window travel since press
        let now = tx.clock();                            // f64 seconds, virtual when headless
        if let Some((t0, y0)) = s.sample {
            let dt = (now - t0).max(1.0 / 240.0);
            s.vel = 0.75 * s.vel + 0.25 * ((d.dy - y0) / dt as f32);
        }
        s.sample = Some((now, d.dy));
        s.live_pull.set(s.pull);                         // Live<f32> the view draws
        tx.live_only();                                  // no view re-run while dragging
    }
    Phase::Up if d.cancelled() => { s.pull = s.start; tx.instant(); }
    Phase::Up => {
        if d.dy > 120.0 || s.vel > 900.0 { s.close(tx); } else { s.spring_back(tx); }
    }
})
```

`tx.clock()` is the frame/handler clock (`crates/rune/src/el/tx.rs:324`); `tx.input_time()` (`crates/rune/src/el/tx/keys.rs:55`) gives the platform event timestamp (macOS `NSEvent`), but is `None` for input fed straight into a `Runtime` (tests/scripts), so keep a clock fallback.

## 3. Hover, pointer move, cursor

- `on_hover_change(|s, inside, tx|)` reports enter/leave of the element's **visible rect, descendants included**, and a held press keeps it `true` until release (`pointer.rs:180-194`). `.hover_tracks_bounds()` switches that to clipped bounds under a held press (`README.md:806-808`).
- `on_hover` is a one-shot enter, never per frame.
- `on_pointer_move` gives `PointerPress { x, y }` in **window** points; `on_pointer_move_local` gives `PointerEvent { x, y, w, h, window_x, window_y, pressing }` in **element-local** points under `live_scale`/`El::scale` (`handlers.rs:384-411`). Use it for hover-scrub and for hiding chrome after inactivity.
- Cursor: `.cursor(Cursor::Grab)` on the zoomable stage, `Cursor::Grabbing` while `Drag` is active — exactly what rune-kit does (`crates/rune-kit/src/image_zoom/mod.rs:492-500`, `zoom_pan/canvas.rs:113-120`). `Cursor::{Grab, Grabbing, ZoomIn`? no`}` — the enum has `Default, Pointer, Text, Grab, Grabbing, NotAllowed, Move, AllScroll, Resize*, Alias, Copy, Wait, Image(CursorImage)` (`crates/rune/src/input/cursor.rs:28-130`). There is **no `ZoomIn`/`ZoomOut`**; use `Grab`.
- Cursors apply only over a *hit target* (pressable/draggable/hoverable/text) inside that element (`pointer.rs:6-8`), and ancestors' cursors are inherited. `cx.press_cursor(..)` sets a view-wide default over pressables (`README.md:227-234`).
- `Cursor::Image(CursorImage::png(bytes, [hot_x, hot_y]))` for a custom cursor; drawn by the OS, so it tracks the pointer at full rate and is not clipped by the window (`examples/sketch/src/main.rs:26,137`).
- Web maps the same variants to CSS `cursor`, `Image` to `image-set(url(blob:…) 2x)` (`WEB.md:270-275`).

## 4. Double click / multi-click

- `.on_double_press` runs on the second press **within the system interval and 4 pt**, released inside (`handlers.rs:60-72`). `on_press` still runs for the first press, immediately — no delay. A third press starts a new pair. Interval is the OS setting (50–5000 ms clamps) and 0.5 s headless (`README.md:237-247`).
- `Drag::clicks` gives the count on every phase (1, 2, 3…), breaking after 4 pt of travel (`handlers.rs:266-272`). This is how double-tap-to-zoom is implemented: on `Phase::Up`, `if on_body && d.clicks == 2 { self.detail(...) }` (`crates/rune-kit/src/image_zoom/mod.rs:305-308`).
- Touch taps synthesize clicks, so `clicks == 2` is the double-tap. `tx.touch_tap()` distinguishes a finger tap inside `on_press_tx` (`tx/press.rs:40`).
- There is **no** separate `on_triple_press`; use `clicks == 3`.
- `Runtime::double_click_interval` is a plain public field, so headless tests can shorten it.

## 5. Wheel

```rust
// crates/rune/src/input/canvas_input.rs:11-71
pub enum GesturePhase { Began, Moved, Ended }   // mouse wheels always Moved
pub struct WheelEvent {
    pub dx: f32, pub dy: f32,   // points; positive = content moves right/down (finger direction)
    pub x: f32, pub y: f32,     // element-local
    pub mods: Mods,             // shift, cmd, alt, ctrl, logo (crates/rune-edit/src/keys.rs:101-110)
    pub phase: GesturePhase,
    pub momentum: bool,         // post-lift coasting
    pub precise: bool,          // trackpad / free-spinning wheel, not line steps
    pub notch: bool,            // whole mouse-wheel notch
    pub touch: bool,            // two-finger touchscreen midpoint pan
}
```

Dispatch (`README.md:570-596`, `crates/rune/src/runtime/input/gesture.rs:59-110`): the innermost `on_wheel` under the pointer hears it first, then each ancestor (through scroll views), then it scrolls. **Returning `true` locks the rest of that gesture, momentum included, to that handler**, wherever the pointer goes, until the handler declines or the gesture ends (or modifiers change on an unphased mouse wheel). Wheel handlers require no `.hit()` — registering one makes the element a gesture hit rect (`canvas_input.rs:160-176`).

Sign convention: `dx/dy` are content-follows-finger, so a pan is `offset += [dx, dy]`, and a scroll viewport does `offset -= dy` (`runtime/input/pointer/wheel.rs:104`). A pure mouse notch is `precise == false`, `notch == true`; a trackpad is `precise == true`. Use `precise` to pick zoom-vs-pan, as the docs' canonical chart does (`canvas_input.rs:229-236`):

```rust
.on_wheel(|s: &mut Viewer, e: WheelEvent, tx| {
    if e.touch || e.precise { s.pan_by(e.dx, e.dy); } else { s.zoom_by(e.dy); }
    tx.live_only();
    true
})
```

`momentum` on native is inferred, not supplied by winit: a `Began` within 50 ms of an `Ended` becomes momentum (`crates/rune/src/runtime/scroll/x.rs:23, 355-372`). On the web `phase` is always `Moved` (`platform/web/input.rs:715-730`), so **`momentum` is never true in a browser** — no inertia-based dismiss from wheel there.

Wheel glide for unclaimed deltas is `Runtime::set_wheel_glide` / `App::wheel_glide` (`runtime/input/api.rs:163-166`, `app/config.rs:322`).

## 6. Pinch / magnify (and rotate)

```rust
// crates/rune/src/input/canvas_input.rs:83-115
pub struct MagnifyEvent {
    pub delta: f32,      // scale by 1.0 + delta; positive zooms in
    pub x: f32, pub y: f32,  // element-local anchor
    pub phase: GesturePhase,
    pub wheel: bool,     // came from Ctrl+wheel, not a gesture
}
```

Sources (`README.md:576-591`, `crates/rune/src/runtime/input/gesture.rs:391-401`, `window/host/events/window/pointer.rs:28-36`):

- **macOS trackpad**: winit `PinchGesture` → phased `Began/Moved/Ended`, `wheel == false`, owner locked from `Began` to `Ended` even if the fingers/pointer leave the element.
- **Non-macOS trackpad pinch** (and macOS Ctrl+wheel): arrives as Ctrl+wheel and is translated to `on_magnify` with `wheel == true`: `1.2^ticks − 1` per line notch, `dy / 200` per precise point (`gesture.rs:58-60, 391-399`). Only delivered if an `on_magnify` handler exists under the pointer; otherwise Ctrl+wheel stays with `on_wheel` (and on the web with browser zoom).
- **Touchscreen two-finger pinch**: requires an `on_magnify` handler under the midpoint. Span slop 16 pt (2× touch slop), 16 pt minimum span, slop subtracted on activation so the first delta does not jump; the first finger's pending press/hold/drag/pan is cancelled with no click or fling; the surviving finger stays quiescent; 3rd+ fingers ignored (`touch_machine.rs:8-26`, `runtime/input/touch.rs:1-18`).
- **`on_rotate`**: trackpad twists (macOS) and touchscreen two-finger rotation, 8° slop, ≥16 pt separation; `degrees` positive counterclockwise.
- **`on_smart_magnify`**: macOS two-finger double-tap only (`canvas_input.rs:355-360`).
- Web: Safari's `gesturestart/gesturechange` are only prevented and forwarded if the canvas is not document-mode and an `on_magnify`/`on_rotate` handler is under the point (`platform/web/bridge.js:911-934`, `input/host_events.rs:417-429`). Full-window canvases use `touch-action:none`, so touch pinch reaches Rune; document-mode canvases use `touch-action:pan-y pinch-zoom` and the browser owns pinch (`platform/web.rs:535, 545`).

Canonical pinch-about-pointer recipe (from `crates/rune/examples/canvas_input.rs:83-92`):

```rust
.on_magnify(|s: &mut Canvas, e: MagnifyEvent, tx| {
    let (q, p, c) = ([e.x, e.y], s.world([e.x, e.y]), CANVAS / 2.0);
    let zoom = (s.zoom * (1.0 + e.delta)).clamp(0.1, 8.0);
    s.set_camera([q[0] - c - (p[0] - c) * zoom, q[1] - c - (p[1] - c) * zoom], zoom);
    tx.live_only();
    true
})
```

rune-kit's `ImageZoom::magnify` normalizes both shapes to one factor (`image_zoom/mod.rs:263-273`): `delta_y = if e.wheel { -e.delta * 200.0 } else { -100.0 * (1.0 + e.delta).max(0.01).ln() }`, then `wheel_zoom_factor(delta_y) = exp(-clamp(delta_y, -30, 30)/100)` (`image_zoom/math.rs:73-75`). **Note:** rune-kit only wires `on_magnify` on macOS (`if cfg!(target_os = "macos")` in `zoom_pan/canvas.rs:139-141` and `image_zoom/mod.rs:340-342`) — copy that and Windows/Linux touch pinch does nothing. Register it on every platform.

## 7. Multi-touch and "pinch + pan"

- At most two fingers are interpreted. `on_wheel` receives two-finger **midpoint panning** on a touchscreen with `touch == true`, `precise == true`, 8 pt slop, emitted **before** `on_magnify`/`on_rotate` on the same move so pan and zoom stay pinned (`README.md:582-588`, `touch_machine.rs:546`). It is handler-only and never scrolls outer views.
- Three-finger swipes, per-finger positions, or simultaneous independent gestures are **not exposed**. A handler cannot ask how many fingers are down. `Runtime::touch(id, TouchPhase, x, y, time)` exists only to feed synthetic contacts in tests (`runtime/input/api.rs:231`).
- Swipe-to-next-slide is therefore best built on `on_drag` + `on_wheel{touch}` pan, or on a `.scroll_x()` viewport for native momentum.

## 8. Propagation and stopping

- Press/drag: exclusive, innermost target, no bubbling. The only global observers are `.on_any_press` (passive, reverse tree order, cannot consume) and `.on_button` (extra buttons, bubbles if `false`).
- `on_secondary_press` **does** walk up ancestors to the nearest handler (`runtime/input/secondary.rs:106-130`); `on_secondary_press_local` gives local points too.
- Wheel/magnify/rotate: bubble, consume by returning `true`. Returning `false` after taking an earlier event also withdraws `live_only` (`el/tx.rs:407-412`).
- Overlapping content: an element with `.hit()` blocks hover/pointer signals beneath it unless `.hover_passes_below()` (`README.md:1822-1826`). Modals block presses to covered content; `.modal_wheel_outside(true)` (or `.wheel_dismiss_below(true)` for a non-modal scrim) makes an outside non-momentum wheel dismiss (`el/focus.rs:558, 721`; `gesture.rs:104-130`). For a lightbox, put the scrim in a `.modal_tx(false, close)` root and handle clicks with `on_press`/`on_any_press`.

## 9. Hit testing with transforms

Hit tests use **presented** rects, in paint order (`README.md:203`, `1274-1290`). `El::scale`, `.rotate`, `.live_offset`, `.live_scale` and `Cx::zoom` are undone per node:

- `to_local` divides by the node's accumulated drawn scale so `Drag::x/y` and `WheelEvent::x/y` are in the element's own points (`runtime/input/hit.rs:240-251`).
- Rotation is undone through a turn scratch (`hit.rs:258-268`), so a rotated image's corners hit correctly while `on_layout` still reports upright bounds.
- **Scaling does not clip.** Put `.clip_soft(0.0)` / `.clip_rounded(r)` on the *unscaled* viewport wrapping the scaled world, never on the scaled element itself, or the zoomed subtree paints over siblings and steals their presses (`README.md:1278-1287`, comment in `examples/canvas_input.rs:73-76`).
- `Cx::element_at_in_with` / `Tx::element_at_in_with` hit-test arbitrary points under your own transforms (`runtime/api/elements.rs:29-32`), useful for thumbnail hit regions.
- `on_drawn_layout` reports where an element actually shows after live transforms (`el/layout_watch.rs:160-190`), for anchoring the counter/caption to a panned image.

## 10. Per-frame ticks and custom physics

There is **no per-element tick handler**. The only frame loop is app-level:

1. `AppSpec::poll: Option<fn(&mut S, f64, &mut Tx) -> bool>` — a function pointer (no closures), clock in seconds, returns whether visible state changed (`crates/rune/src/tooling.rs:44-46`, README `684-700`).
2. `tx.wake_after(Duration::ZERO)` from inside `poll` asks for the next frame; `wake_after(d)` schedules a poll after `d`. No timer thread; deadlines coalesce into one poll per frame (`el/tx.rs:230-251`).
3. `tx.clock()` is the frame clock in `poll` and in handlers (`el/tx.rs:324`).
4. `App::on_frame_drawn(|rt: &Runtime<S>|)` runs **after** a presented frame and cannot schedule the next one (`app/observability.rs:73`, README `1578-1585`); use it for measurement, not physics.

The pattern rune-kit uses is a pure spring stepped from the frame clock; copy `crates/rune-kit/src/image_zoom/glide.rs:24-79` (critically damped `ω = 2π/0.3`, analytic step, `dt` clamped to 0.1 s, `resting()` thresholds), driven by `ImageZoom::poll`:

```rust
// crates/rune-kit/src/image_zoom/mod.rs:100-115
pub fn poll(&mut self, now: f64, tx: &mut Tx) -> bool {
    let State::Gliding { gesture, last } = self.state else { return false };
    let moving = self.glide.step(now - last);
    self.sync_pan();
    self.state = State::Gliding { gesture, last: now };
    if moving { tx.wake_after(Duration::ZERO); } else { /* settle */ }
    true
}
```

It moves a `Live<[f32; 2]>` (`self.pan`) which the view binds with `.live_offset(&zoom.pan)`, and the image element carries `.instant_changes()` so its size/position never re-animates (`image_zoom/mod.rs:489-500`, `el/motion.rs:207`). A hand-driven pan sets `tx.live_only()` and `tx.instant()`; only a glide/tap uses the spring.

## 11. What Rune can't do (and the workaround)

| Missing / awkward | Workaround |
|---|---|
| No gesture velocity. `Drag` has no velocity; `on_drag` never reports a fling. | Sample `d.dy`/`d.dx` against `tx.clock()` (or `tx.input_time()`) in `Phase::Move`; smooth with an EMA; feed the spring in `poll`. |
| No inertial dismiss / no `on_fling`. | Same as above; or use a `.scroll()` viewport's native fling and read `on_scroll_offset(|pos: ScrollPos|)` (`el/layout_watch.rs:58-65`), whose `source: ScrollSource` distinguishes `Momentum` from `Direct`. |
| No scroll snapping for a swipeable strip. | Implement slides as `offset` + spring in `poll`, or `tx.scroll_to_with(key, x, y, spring)` to snap an `x` offset after the drag (`el/tx/scroll.rs:47-120`). |
| No per-element frame callback. | `AppSpec::poll` + `wake_after(ZERO)`; keep physics in app state keyed by the gesture. |
| `poll` cannot capture environment. | Store config in app state; the fn pointer reads it. |
| No press/drag bubbling or `stopPropagation`. | Put the handler on the only element that should react; use `on_any_press` to observe globally (e.g. close on outside press). |
| No modifier-aware press event. | Read `tx.mods()` inside `on_press_tx`/`on_drag` (`tx/keys.rs:45-47`). |
| No raw multi-touch (finger count, per-finger positions, 3-finger swipe). | Two-finger pan+pinch only; implement a 3-finger gesture via `on_key`/buttons, or accept the limitation. |
| Web gives no wheel phases/momentum. | Track velocity and time yourself; don't branch on `momentum` on wasm. |
| Web Ctrl+wheel pinch only when claimed and not document-mode. | Detect `e.mods.ctrl` in `on_wheel` as a fallback zoom, and never rely on browser zoom prevention. |
| rune-kit gates `on_magnify` on macOS. | Register `on_magnify` unconditionally for touch screens. |
| No `Cursor::ZoomIn`/`ZoomOut`. | `Cursor::{Default, Grab, Grabbing}`; a custom PNG cursor for a magnifier. |
| Double-click only pairs within 4 pt; no configurable slop/interval. | Use `Drag::clicks` and your own timer in `poll` if the lightbox needs different thresholds. |

## 12. Reference implementations to copy

- Full canvas wiring (wheel pan, pinch about pointer, rotate, middle/space drag, `live_only`): `crates/rune/examples/canvas_input.rs:70-120`; assertions for touch pinch/pan at `:215-240`.
- Zoom/pan a pane with fit, double-click fit, Ctrl/⌘+wheel, `+`/`-`/`0`, grab cursors: `crates/rune-kit/src/zoom_pan/mod.rs:241-286` and `zoom_pan/canvas.rs:113-145`.
- Image lightbox-grade zoom: pinch/⌘+wheel about the pointer, wheel pan, drag pan clamped to bounds, double-click 100%/fit, backdrop click closes, Escape fits first, glides on 0.3 s springs, pan cursor: `crates/rune-kit/src/image_zoom/mod.rs:99-320` + `gesture.rs` + `glide.rs` + `math.rs`.
- Right-button drag with context-menu coexistence: `examples/sketch/src/main.rs:137-160`, `pointer_buttons([PointerButton::Secondary])` (`canvas_input.rs:364-386`).
- Lost-release recovery for held gestures (unmount/modal without `Up`): `crates/rune-kit/src/grip.rs:1-80` — worth porting for a lightbox that can be dismissed mid-drag.