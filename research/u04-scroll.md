## Where it lives

`crates/rune/src/el/scroll.rs` (builders), `el/tx/scroll.rs` (scroll requests), `el/layout_watch.rs` (`ScrollPos`, `ScrollSource`, `on_scroll_offset`), `runtime/scroll/` (offset, wheel, touch, chaining, stick-bottom, anchor), `runtime/input/pointer/wheel.rs` (wheel target), `runtime/scroll/x.rs` (horizontal), `platform/scroll_bars.rs`, `crates/rune-kit/src/scroll_bar*`. This checkout is `/Users/gsimone/Projects/00.Anomaly/rune` (the path in the brief does not exist); refs below are repo-relative.

## 1. Containers

```rust
pub fn scroll(self, spec: ScrollSpec) -> Self          // vertical, overflow hidden/scroll
pub fn scroll_x(self) -> Self                          // horizontal
pub fn scroll_xy(self) -> Self                         // both axes
pub fn set_scroll(&mut self, spec: ScrollSpec) -> &mut Self   // same three as set_*
```
`scroll.rs:16`, `:54`, `:72`, `:22`. All set `taffy` overflow directly: `viewport(spec, axes, Overflow::Hidden, Overflow::Scroll)` (`scroll.rs:23,61,80`).

Sizing rules (they bite):

- Vertical viewport needs a bounded height: a fixed `.h(..)` or `.grow(1.0)` under a bounded ancestor; **every flex column between that ancestor and the viewport needs `.min_h(0.0)`** or it grows to content and never overflows (`scroll.rs:8-13`). Debug builds warn once per call site when a viewport lands 0 pt tall over content.
- `scroll_xy` needs the same bounded height (`scroll.rs:64-69`).
- `scroll_x`: content is laid out at natural width, **unwrapped**, at least as wide as the viewport (CSS `max-content; min-width:100%`), and **never shrinks**; a `w_full` child grows past a narrower viewport (`scroll.rs:38-42`). Confirmed by `crates/rune/tests/integration/scroll_x.rs:70-72` (ten 100 pt tiles in a 300 pt viewport keep 100 pt and sit at 0..900) and `:212-218` (wrapped text stays one line and scrolls).
- Default flex shrink is 0 (`el/layout/place.rs:27-38` sets `flex-shrink:1` only when you call `.shrink()`), so fixed-width slide children stay put instead of compressing — good for a carousel.
- Viewport height for `scroll_x` is the content's unless set; width comes from the parent (`scroll.rs:41-42`).

Minimal, real horizontal strip (`crates/rune-kit/examples/scroll_x.rs:31-32`):

```rust
let strip = col().key("strip").w_full().h(96.0).scroll_x().scroll_edge_fade(16.0)
    .child((0..12).fold(row().gap(10.0), |r, i| r.child(tile(i))));
```

RTL: `El::dir(Direction::Rtl)` mirrors rows and horizontal scrolling (`el/direction.rs:24-29`); a horizontal offset is measured from the **start edge, i.e. the right** (`runtime/scroll/x.rs:648-658, 684-688`; `el/layout_watch.rs:52-55`). `El::offset` stays physical even in RTL (`direction.rs:10-12`).

## 2. Reading the offset

The only public read is the callback:

```rust
pub struct ScrollPos {
    pub offset: [f32; 2], pub max: [f32; 2],
    pub viewport: [f32; 2], pub drawn: [f32; 2],
    pub direction: crate::Direction, pub source: ScrollSource,
}
pub fn on_scroll_offset(self, f: impl Fn(ScrollPos) + 'static) -> Self   // layout_watch.rs:287
```
(`el/layout_watch.rs:56-65`; in-place variant `el/layout.rs:260`.) It runs once after first layout, whenever the viewport or its content resizes, in the frame that draws a commit with a new handler, and **every frame scrolling moves it, before the frame draws** (`layout_watch.rs:272-286`). A `Live` set inside it shows the same frame; `chain_scroll_offset` composes listeners (`:293`).

Hard constraint: **"It can't change state; set live values from it"** (`layout_watch.rs:276-277`). No `&mut S`, no `&mut Tx`. There is **no synchronous getter** — no `Cx::scroll_offset`, no `Runtime::scroll_offset`; an exhaustive grep for `pub fn scroll*` on `Cx`/`Tx` yields only `Tx::stop_scroll` (`el/tx/scroll.rs:179`). Workarounds:

- Keep a `Live<ScrollPos>` (or `Live<f32>` for the axis) fed by `on_scroll_offset`, render from `live_text`/`live_offset`, read in `poll` with `Live::get` (`rune-core/src/live.rs:207`). See `examples/frosted-bar/src/main.rs:100-105`, and `rune-kit/src/shell/tab_strip/auto_scroll.rs:47-61` which stores `ScrollPos` in a `Cell` and reads offset/max synchronously.
- Or derive it from a child: `on_layout`/`Cx::window_layout` report post-scroll rects (`layout_watch.rs:67-82`), but those re-run the view unless the handler is `_tx` + `Tx::live_only()` (`layout_watch.rs:83-97`).

Per-frame "what moved it": `ScrollSource::{None,Direct,Momentum,EdgeReturn,Programmatic}`, priority `Direct > Momentum > EdgeReturn > Programmatic > None` (`layout_watch.rs:10-46`). `Direct` = touch drag, wheel/trackpad, wheel-notch ease, scroll keys, middle-click autoscroll, selection edge-scroll, bar drag. `EdgeReturn` = rubber-band spring after release. `Programmatic` = every `Tx::scroll_*`, `stick_bottom` growth, anchoring, caret follow.

Other callbacks: `on_at_bottom(|s, bool|)` / `on_far_from_bottom(min, …)` (vertical viewports only), fired once after layout then only when the boolean changes (`scroll.rs:83-113`). `stick_bottom` is a `ScrollSpec` field, not a callback (`scroll.rs:374-395`).

## 3. Programmatic scrolling (all keyed; no viewport handle)

Every request takes a **key** (element key/path resolved "inside this element, then its parent…"), never a node id (`el/tx/scroll.rs:48-52`). All are clamped to `[0, max]` and re-checked as content measures.

| API | Motion |
|---|---|
| `scroll_to_x(key, x)` | instant (`tx/scroll.rs:103`) |
| `scroll_to_y(key, y)` | instant (`:109`) |
| `scroll_to_instant(key, x, y)` | instant (`:139`) |
| `scroll_to(key, x, y)` | glide on `tok::motion::GLIDE` (`:119`) |
| `scroll_to_with(key, x, y, spring)` | glide on your spring (`:133`) |
| `scroll_into_view(key)` / `_in(scope,key)` | just far enough, both axes (`:53,59`) |
| `scroll_center(key)` / `_in` / `_in_instant` | **vertical centring only** (`:66-77`) |
| `scroll_to_bottom(key)` / `_instant` (`:81,85`) | vertical |
| `scroll_page(key, pages)` | vertical, 90 % of height, instant (`:88-95`) |
| `scroll_key_to(key, at)` / `scroll_key_center_at` | vertical, place keyed element (`:146-167`) |
| `stop_scroll(key)` | halts glide/momentum/wheel ease, drops pending reveal (`:168-181`) |
| `keep_on_screen(key)` | one-commit compensation (`:182-193`) |

No horizontal `scroll_page`; no horizontal centring. For a carousel use `scroll_to(key, i * page_w, 0.0)` or `scroll_to_with`. Axes the viewport doesn't scroll are ignored, and a long glide cuts to within two viewports of the target first (`runtime/scroll/offset.rs:73-102`). Reduced motion and settled frames (`Tx::instant`) jump (`tx/scroll.rs:112-118`).

Example (`examples/frosted-bar/src/main.rs:85-88`): `tx.scroll_to("list", 0.0, i as f32 * 520.0)`.

## 4. Motion model (not configurable)

`SCROLL_DECAY = 2.002` (`runtime/motion/tracks.rs:6`); momentum integrates `offset += v*(1-e^{-k dt})/k`, `v *= e^{-k dt}`, stops at `|v| ≤ 1` (`runtime/scroll/touch.rs:263-270`). Fling velocity clamped to ±8000 pt/s (`touch.rs:226`). Rubber band while dragging past an end: `offset = edge + over*0.55 / (1 + |over|*0.55/300)` (`touch.rs:235-237`), i.e. resisting with a soft asymptote (~545 pt). Release uses a critically damped rebound λ=14, integrated exactly for variable dt (`touch.rs:147-154`). Trackpad momentum is the platform's own, applied 1:1 (`runtime/input/pointer/wheel.rs:95-97`). Mouse-wheel **notches** ease to target ("Chromium's") instead of jumping, toggled by `App::wheel_glide(bool)` (`app/config.rs:322`) / `Runtime::set_wheel_glide` (`runtime/input/api.rs:166`), off under reduced motion (`wheel.rs:150-153`).

Programmatic flings exist: `Runtime::fling_xy(x, y, vx, vy)` (`runtime/scroll/x.rs:630-646`) and `Runtime::fling(x, y, v)`.

## 5. Nested scroll, chaining, axis locking

The wheel starts at the innermost viewport under the pointer that **can still move that way**, walking ancestors; a viewport at its end passes the run outward; a viewport whose content fits is skipped (`runtime/input/pointer/wheel.rs:27-41, 66-93`). A run of deltas stays on the viewport it began on even at its end (`wheel.rs:96-97,139-148`). A phased gesture (trackpad/touch) locks to one axis on its first delta and holds axis **and owner** through momentum, even when the pointer leaves — including a mostly-vertical swipe over a `scroll_x` strip scrolling the page (`README.md:543-552`; test `tests/integration/scroll_x.rs:98-131`). Without phases (plain mouse wheel) a pause ends the gesture, so Shift+wheel then plain wheel each act (`:126-130`). A vertical mouse wheel over a horizontal-only viewport does nothing to it and scrolls the page (`tests/integration/scroll_x.rs:89-96`).

`El::wheel_scrolls(key)` redirects a wheel over an element that merely sits beside a viewport (overlay scroll bar track) to that viewport, one hand-off only (`scroll.rs:184-211`).

## 6. Wheel events and consumption

```rust
pub fn on_wheel<S: 'static>(self, f: impl Fn(&mut S, WheelEvent, &mut Tx) -> bool + 'static) -> Self
pub fn on_wheel_any(self, f: impl Fn(WheelEvent, &mut Tx) -> bool + 'static) -> Self
```
(`input/canvas_input.rs:238, 266`.) Innermost handler first, bubbles through ancestors **past scroll views** like DOM `wheel`; return `true` to consume the delta and own the rest of the gesture including momentum, `false` to let outer handlers and native scrolling have it (`canvas_input.rs:205-219`). Fields: `dx`, `dy`, `x`, `y` (element-local points), `mods`, `phase`, `momentum`, `precise`, `touch`. Touchscreen two-finger midpoint panning arrives as `WheelEvent{touch:true, precise:true}` only when an `on_wheel` exists, and never falls through to scroll views (`canvas_input.rs:213-219`, `README.md:584-591`). Handlers must usually end with `tx.live_only()` to avoid a commit per frame (`canvas_input.rs:231-234`). Modals can swallow/forward outside wheels (`el/focus.rs:550-560,702-723`).

## 7. Scroll bars

Core Rune draws **no scroll bar at all** — no render code mentions them; `platform/scroll_bars.rs` only exposes the OS preference `ScrollBars::{Automatic,WhenScrolling,Always}` (`:14-43`, `system_scroll_bars()` `:110-115`). Hiding is therefore the default. Bars are opt-in from `rune-kit`:

```rust
viewport.scroll_bar(&k)                       // vertical (or scroll_x with style.horizontal())
viewport.scroll_bars_xy(&k)                   // both on an El::scroll_xy
viewport.scroll_bar_styled(style)
```
(`rune-kit/src/scroll_bar.rs:40-110`.) They are overlay thumbs driven entirely by live values (zero view commits) (`:1-15`), follow the system preference, and fade when idle (`scroll_bar/visibility.rs:19-46`). `ScrollBarStyle::scroll_view`/`menu_scroll` are always-overlay; `always_visible()` forces a track (`style.rs:382`); RTL flips the side (`scroll_bar/bar.rs:200-211`). For a `scroll_x` strip you must pass a horizontal style (`.horizontal()`, `style.rs:290`; test `scroll_bar/tests.rs:584-605`).

## 8. Web / touch

App mode: canvas gets `touch-action:none` (`platform/web.rs:535,545`), Rune synthesizes drags and does its own pan/momentum/rubber-band through `Runtime::touch` (`runtime/scroll/touch.rs`), clocked on the page's `performance.now()` so flings are frame-steppable (`WEB.md:466-471`). `App::web_document()` inverts that: the browser owns page scroll, the canvas is `touch-action:pan-y pinch-zoom` (`platform/web/platform.js:787`), and each `scroll_x` viewport is mirrored as a real DOM scroller (`overflow-x:auto;touch-action:pan-x pan-y;scrollbar-width:none`, `platform/web/bridge.js:2028-2031`) whose `scroll` events are read back and normalized across the three browser RTL models into Rune's logical offset (`bridge.js:2261-2272, 2855-2907`; `inputs.rs:593-596`, `set_page_scroll_x`). So in document mode a horizontal strip's touch flick and snap are the **browser's**, not Rune's.

## 9. Snap: does not exist

`grep -ri snap crates/rune/src` returns only `El::pixel_snap`, motion "snap" words, memo snapshots, and internal `SnapPhase` (sub-pixel phase for paint stability, `runtime/scroll/drawn.rs:66-133`). There is **no CSS-`scroll-snap`-style API**: no snap points, no per-item snap alignment, no "settle to nearest", no `scroll_end`/`on_scroll_stop` callback. `ScrollMode` has exactly Rest/Pinned/Momentum/Glide/Wheel (`runtime/scroll/mode.rs:13-27`).

Consequences for a snapping carousel on native `scroll_x`:

1. No rest event. `on_scroll_offset` cannot call `Tx`. The documented way to act on where a scroll stops is `Tx::wake_after` + `poll` (`README.md:1367-1369`), and only `on_layout_tx`/`on_drawn_layout_tx` give you a `Tx` while firing every frame of a scroll (`layout_watch.rs:67-97`). So: `on_scroll_offset` → `Live<ScrollPos>`; a `on_layout_tx` on the inner row → `tx.wake_after(Duration::from_millis(120)); tx.live_only();`; in `poll`, read the Live, compute `i = round(offset/page_w)`, `tx.scroll_to_with("strip", i*page_w, 0.0, Spring::new(0.3, 0.0))`. Guard with a `Live<bool>` "user scrolled" flag set when `source` is `Direct`/`Momentum`, since by the time poll runs `source` is back to `None`.
2. Momentum is long: with `k=2.002`, v=1200 pt/s decays to the 1 pt/s stop in ≈3.5 s. You cannot snap on lift, so you either wait seconds (feels broken) or call `tx.stop_scroll("strip")` on your wake and glide — which kills the native momentum/trackpad feel.
3. A plain vertical wheel does nothing to a horizontal-only viewport; a lightbox user wheeling over the photo will scroll the page behind. You must add `on_wheel`, consume `dy`, and drive the strip yourself (instant `scroll_to_x` per event commits per frame; a `Live` + `live_offset` does not).
4. No `scroll_page` for x, no horizontal `scroll_center`, and left/right keys never scroll (`scroll.rs:47-49`, `README.md:564-566`) — arrows must be app-routed to `scroll_to`.

## 10. Recommendation

**Build the slide carousel as a custom gesture-driven translate, not as native scroll.** Use native `scroll_x` only for the thumbnail strip (momentum, edge fade, no snapping wanted).

Custom carousel, using patterns that exist today:

```rust
// state: index: f32 (fractional while dragging), page_w from Cx::layout_size("viewport")
let viewport = el().key("viewport").w_full().grow(1.0).min_h(0.0)
    .clip_soft(0.0)                                  // hard crop, hit tests clipped (el/visuals/paint.rs:377-388)
    .on_drag(move |s: &mut S, d: &mut Drag, tx: &mut Tx| match d.phase {
        Phase::Down => d.data = s.index,
        Phase::Move => { s.index = (d.data - d.dx / page_w).clamp(0.0, max_i); tx.instant(); }
        Phase::Up   => s.index = if d.cancelled() { d.data } else { (s.index + 0.5).floor().clamp(0.0, max_i) },
    })
    .child(row().key("track")
        .offset([-s.index * page_w, 0.0])            // physical: negate sign in RTL
        .offset_motion(Spring::new(0.32, 0.0))       // el/motion.rs:111-131
        .children(slides.map(|sl| sl.w(page_w).h_full())));
```

This is the shape `examples/web-showcase/src/lib.rs:76-120` uses for its 4-stop puck: `on_drag` with `Phase::Down/Move/Up`, `tx.instant()` during Move, snap on Up, and the landing animated by the element's spring (`el/motion.rs:87-98`). Why this over native scroll: exact page snapping, a spring settle you control, no 3.5 s momentum tail to interrupt, one gesture handler that can also arbitrate zoom/pan and pull-down (`.`touch_drag_axis(true)` only if you want vertical pans to fall through to a scroller, `el/handlers.rs:136-143`). For zero-commit dragging swap `.offset` for `.live_offset(&live)` and set the Live in the handler (`el.rs:526`); for the settle, `.smooth(spring)` on a `Live<[f32;2]>` (`rune-core/src/live.rs:209-216`). Costs: you must fake fling velocity yourself (`Drag` carries `dx/dy` but no velocity, `el/handlers.rs:251-282`; use `tx.clock`), and there is no rubber band or edge fade — approximate with `.offset_motion` overshoot or a `scroll_fade` on a wrapper.

If you insist on native scroll for the slides, ship it **without** snap (hard paging only via buttons/keys/`scroll_to_with`), because the settle-hijack above is the only supported way to snap and it fights Rune's momentum.

## What is missing / awkward, in one list

- No scroll-snap of any kind; no "scroll ended" callback or velocity readout.
- No synchronous offset getter; offset only via `on_scroll_offset`, which cannot mutate state.
- No node/viewport handle: every request is keyed and resolved by ancestry, so two same-keyed strips need `_in(scope, …)` (`tx/scroll.rs:56-77`).
- No horizontal `scroll_page`/`scroll_center`; arrow keys never scroll.
- Momentum decay, rubber-band stiffness, and fling limits are constants (`SCROLL_DECAY`, λ=14, 0.55/300, ±8000) — not tunable per viewport.
- `El::scroll_xy` and `stick_bottom` need the `.min_h(0.0)` chain or silently stop scrolling.
- On the web in document mode horizontal strips are the browser's scrollers; Rune's own momentum/rubber-band/offset do not apply there, so behaviour differs from the native app.