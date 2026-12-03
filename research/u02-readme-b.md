# Rune core API, part 2 — README lines 1650–3300

**Path correction:** the checkout named in the brief does not exist. Rune `dev` lives at `/Users/gsimone/Projects/00.Anomaly/rune` (4864-line README, branch `dev`). Every citation below is relative to that root.

## 1. Windows, chrome, shell controls (README:1650–1842)

Window sizing is spring-driven on macOS and immediate on Windows/Linux:

```rust
// tx/window.rs:315
tx.motion(rune::tok::motion::SNAP);   // optional commit curve (tok::motion::DEFAULT otherwise)
tx.resize_window((480.0, 600.0));     // content points
tx.center_window();
// tx.resize_window_instant(size) / tx.instant() jump
window.resize((480.0, 600.0));        // WindowHandle, event thread
rune::App::new(spec).fit_content_height().run();
```

Sizes clamp to `min_size`/`max_size`; `center_window` uses AppKit's quarter/three-quarter rule; overlays ignore `Tx::resize_window` and use `OverlayHandle::resize(size)` (`overlay.rs:616`) or `ConfiguredOverlay::sizing(ContentSizing::{Fixed,Fit,FitHeight,FitWidth})`, `.min_size/.max_size`, `.fit_content_height()` (`overlay/options.rs:424–481`). Content-sized overlays are measured before show and resize in the same frame, with **no spring** (README:1720–1722).

Chrome: `Chrome { full_size_content: bool, traffic_lights: Option<(f32,f32)>, drag_regions: bool }`, `Chrome::DEFAULT` (`tooling.rs:75–92`); `Titlebar::new(height)` keeps native controls over an app-drawn bar; `.window_drag()` / `.no_window_drag()`; `El::window_resize(ResizeEdge)` with 8 edges; `Cx::chrome_insets()`, `Cx::caption_color`, `Cx::titlebar_height`, `Cx::is_maximized`, `Cx::is_full_screen`, `Tx::toggle_full_screen`, `Tx::set_full_screen(bool)`, `Tx::toggle_maximized` (README:1726–1842). For a lightbox that is a separate window, `WindowOptions::overlay(display)` gives a transparent, borderless, topmost, click-through surface at a display's physical origin/size; `Display::work_area()` gives usable bounds (README:2949–2956). `MacWindowOptions::nonactivating_panel(true)` / `WindowOptions::launcher_panel()` keep a viewer panel on all Spaces; `.corner_radius(16.0)` clips the whole window (README:2986–2993).

Hover groups (a ready-made thumbnail-strip behaviour): `.hover_group()` or `.hover(color)` tracks a subtree; `.hover_motion(enter, exit)`, `.hover_motion_within(enter, exit)`, `.group_opacity(rest, hovered)`, `.group_color(c)`, `.hover_fill(c)`, `.press_fill(c)`, `.hover_border(c)`, `.press_border(c)`, `.press_motion(down, up)` (README:1814–1829).

Per-element motion overrides, all taking `impl Into<Anim>` (spring, `Curve::tween(dur, Easing)`, or `Anim::INSTANT`): `.offset_motion`, `.opacity_motion`, `.scale_motion`, `.rotate_motion`, `.blur_motion`, `.frame_motion` (own layout curve, non-inherited), `.transition_motion(enter, exit)` (README:1830–1835; `el/motion.rs:170,271`, `el/visuals/motion.rs:24,50`). `.cycle(Cycle { period, phase, stops, still, fps })` is a render-clock opacity loop (`Cycle` fields: `rune-motion/src/cycle.rs:8–14`); `Cycle::DISPLAY_RATE` samples per frame, any other `fps` wakes only at that rate. `.on_drag` reports `Drag { phase, x, y, w, h, start_x, start_y, dx, dy, clicks, data, .. }`, `dx/dy` = travel since press in window points, plus `Drag::direction() -> Direction` (resolved RTL) and `Drag::cancelled()` (`el/handlers.rs:255–289,325`). **No drag velocity is provided.**

## 2. Finite choreography: `Sequence` / `Beat` (README:1844–1878)

```rust,ignore
use rune::{Beat, Sequence, el};
const MOMENT: &[Beat] = &[
    Beat::new(0.0).opacity(0.0).scale(0.96),
    Beat::new(0.3),
    Beat::new(0.6).opacity(0.6).scale(1.04),
    Beat::new(0.9),
];
el().key("moment").sequence(Sequence::new(MOMENT).delay(0.1))
```

`Beat` is `{ at: f64, opacity: f32, scale: f32, translate: [f32;2], rotate: f32, easing: Easing }` with const builders `.opacity`, `.scale`, `.translate(x,y)`, `.rotate(rad)`, `.easing` (`rune-motion/src/sequence.rs:6–50`). `Sequence::new(&'static [Beat])` asserts ≥2 beats, first at 0, strictly increasing times, finite poses (`sequence.rs:64–69`); `.delay(f64)`, `.release()` (CSS `fill-mode:none`), `.repeating()`. Default holds the last pose and sleeps. Translate/rotate add to `El::offset`/`El::rotate`, carry subtree + hit-testing, and pivot on `El::origin`; **scale is uniform only, there is no x/y scale**. Specs are `&'static`, so per-item durations cannot be computed at runtime; use `matched_motion`/`Transition::springs` for dynamic timing. Unchanged spec keeps progress; a changed spec or new `key` replays; reduce-motion and settle land the final pose (README:1874–1878).

Presence animation is separate: `.transition(Transition::opacity())`, `Transition::scale(0.96)`, `Transition::offset(x,y)`, `.springs(SpringPair)`, and `.transition_motion(enter, exit)` (`el/motion.rs:247`; `rune-motion/src/transition.rs:211–240`). Effects are enter/exit-only; there is no implicit animation of arbitrary property changes.

## 3. Shared-element motion — the lightbox open/close morph (README:1880–1931)

```rust
// el/motion.rs:311
pub fn matched(self, id: impl Into<String>) -> Self;
pub fn matched_motion(self, anim: impl Into<Anim>) -> Self;
pub fn matched_in_place(self) -> Self;
pub fn matched_crop(self) -> Self;
```

When an element carrying id `X` leaves the tree in the **same commit** another `X` mounts elsewhere, the new one starts at the old one's presented rect, velocity, corner radius, fill and opacity and springs to its own layout. Both places are ordinary layout. The canonical example is already a grid→single-photo viewer (`examples/matched/src/main.rs:136–160,393–414`):

```rust
fn tile(s: &State, i: usize) -> El {
    let id = format!("tile-{}", i + 1);
    el().key(id.as_str()).matched(id.as_str()).grow(1.0).radius(20.0).clip_rounded(20.0)
        .fill(Color::BLACK)
        .on_press(move |s: &mut State| { (s.picked, s.zoomed) = (i, true) })
        .child(el().w_full().h_full().pixels_fit(&s.pictures[i], SurfaceFit::Fill))
}
// view:
if s.zoomed { stage.child(tile(s, s.picked)) }
else { stage.child(col().key("grid")...transition(Transition::scale(0.96)).child(tile(s,0))...) }
```

Semantics that matter for a lightbox:
- **Scale, not reflow.** Children keep their final layout, uniformly scaled to *cover* the moving frame and clipped to it, so a `SurfaceFit::Fill` picture zooms without distorting; text keeps its size (README:1906–1909). A `Fit` (letterboxed) destination will visibly re-fit at landing — match fill modes on both ends, or use `.matched_crop()` for a leading-edge crop instead of cover.
- **Paints above the rest of the window** by default, outside ancestors' opacity/scale/blur/rounded clips, so a fading/scaling grid never hides it; `.matched_in_place()` keeps destination paint order instead (README:1910–1915).
- Keeps destination rectangular clips (including scroll viewports), is interruptible mid-flight with velocity, and lands when its ancestors stop moving.
- Curve: `tok::motion::REFLOW` unless `.matched_motion`, `Tx::motion`/`Tx::motion_curve`, or `.motion()` sets one. Reduced motion performs no match (old exits, new enters by transitions).
- Ids are **per window**; duplicate ids match the last in tree order. No cross-window morph.
- Cost: one scan of the flying list per drawn node; subtree paints in tree order.

## 4. High-frequency values (README:1933–2150)

`LiveText` swaps glyphs in a reserved box without a view rebuild: `LiveText::new("00:00")`, `.live_text(&clock)`, `clock.set("00:01")` (`live.rs:77`). Only the changed run reshapes; incompatible content (rich spans, editors) ignores the binding.

`Live<T>` is a cloneable, thread-safe latest-wins handle over `f32`, `[f32;2]`, `[f32;4]`, `Color`. `Live::new(v)`, `.set(v) -> bool`, `.get()`, `.set_with_velocity(value, velocity)`, `.snap(v)`, `.pulse(active, rest, hold)`, `.smooth(Spring) -> Binding<T>` (`live.rs:145–214`). Bind with `.live_opacity`, `.live_offset([f32;2])`, `.live_scale(f32)`, `.live_rotation(f32)`, `.live_rect([x,y,w,h])`, `.live_fill`, `.live_text_color`, `.live_border`, `.live_shadow`, `.live_gradient(&top,&bottom)` (`el.rs:516–575`, `el/live_colors.rs:19–24`). Views and layout do **not** re-run; rects are presentation-only, so text does not rewrap. `live_scale` pivots on `El::origin` (default centre) and — critical — **does not clip to the parent**: wrap it in an unscaled viewport with `.clip_soft(0.0)` or `.clip_rounded(r)` (`el.rs:530–537`).

`Tween::linear(from, to, Duration)` is a render-clock track bound like a Live value and needing no ticks (`live.rs:18`); endpoint sleeps, headers retained across rebuilds, deterministic under virtual time.

Reduced motion: `cx.system_reduced_motion()` (host preference, refreshed on focus), `cx.reduced_motion(value)` for the current commit only; `rt.set_system_reduced_motion`. Reduced transparency: `cx.system_reduced_transparency()`; while true `El::backdrop_blur` draws only its fill (README:2079–2087). `cx.system_languages()`, `cx.locale()`. Window focus: root `.on_window_focus(|s, focused, tx| ..)`; `Runtime::window_focus(bool)` injects it. `tx.window_visible()` reports on-screen/covered/tab-hidden state and wakes `poll` on change. Fonts/OpenType are covered at 1957–2041 (`TextStyle::features`, `.variations`, `Family::Named`, `Family::SystemMono`, `installed_families`, `add_font`).

## 5. Text, clipboard, selection (README:2151–2593)

`TextEdit::focused` is runtime-maintained (set once, don't force per rebuild); `Tx::blur()` drops focus; `.on_input_selection`, `.on_input_change`, undo (Cmd/Ctrl-Z, 128 edits/1 MiB), `.read_only(true)`, `.nowrap()`, `.align_y`, `.reveal_caret_on_focus(true)`, `.secure()`, `.ime_cursor()` + `App::on_ime`, `tx.copy_secret(text, Duration)`, `.on_paste`, `.on_paste_content`, `tx.read_clipboard`, `tx.copy_rich(ClipboardContent::new(t).with_html(..))`, image paste via `content.image(): Option<ClipboardImage>` (`.png()`, `.size()`), `tx.copy_image(&image)`, `content.has_own_pills()` (README:2151–2346). Rich editing: `Mark::{Bold,Italic,Underline,Strike,Code,Link,Color,Pill}`, `Block::{Paragraph,Bullet,Numbered,Quote,Code}`, `edit.insert_pill`, `.allow_marks/.allow_blocks`, `.spans/.decorations/.line_fill`, `TextEdit::from_html`, `to_html`, `history_json` (README:2348–2457). Spellcheck: `.spellcheck(true)`, `.on_spellcheck`, `.on_spellcheck_languages` (README:2459–2481).

Selectable text: `text(..).selectable(true)`, `.selection_group(true)`, `.selection_enabled(bool)`, `.caret_browsing(true)`, `.selection_color`, `.uncopied(range)`, `tx.select_text(key, range)`, `tx.select_all_text(key)`, `El::selection_copy`, `.on_selection_change` (README:2482–2592). Captions in a lightbox can be selectable/copyable with two calls; keyboard selection requires `caret_browsing(true)`.

## 6. Desktop integration (README:2594–2865)

| Feature | API | Lightbox relevance |
|---|---|---|
| Tooltips | `.help("Copy")`, `cx.help_look(HelpLook)`, `.help_delay`, `.help_keys` | caption/close-button affordances |
| File dialogs | `tx.open_file(options, |s,res,tx|)`, `open_files`, `save_file`, `open_folder`; `FileDialogs::native()` | export/download |
| Drag out | `.drag_out(|s| Option<DragItem>).on_drag_end` | drag photo to Finder |
| Drop in | `.on_drop_files`, `.on_drop_hover`, `.on_drop_move`, `.accepts_extensions`, `tx.drop_point()` | import photos |
| Local paths | `Tx::open_path`, `Tx::reveal_path` (http/https/mailto only for `open_url`) | reveal original |
| Credentials | `Credentials::system().read/write/delete`, `Credentials::memory()`, block off-UI | not needed |
| Haptics | `tx.haptic(Haptic::Selection / Impact(..) / Notify(..))`, 30 ms coalescing | snap detents, dismiss |

## 7. Pop-up and context menus (README:2866–2944)

`Tx::popup_menu(menu: PopupMenu, anchor: impl Into<PopupAnchor>, on_pick: impl FnOnce(&mut S, Option<&str>, &mut Tx))` (verified `popup_menu/mod.rs:453`). Anchors: element key, `PointerPress`, `(x,y)`. Items: `PopupItem::new(id,title).enabled/checked/key_equivalent/symbol`; `PopupMenu::picker`, `.separator()`, `.submenu()`. `key_equivalent` is a **hint only** — the menu does not register the shortcut. Native on macOS/Windows, `false` on Linux/web via `popup_menu_supported()`; provide the in-window fallback with `App::on_popup_menu` + `tx.resolve_popup_menu(id)` or `rune_kit::Menu::from_popup_menu`. Headless: `rt.popup_menu()`, `rt.resolve_popup(id)`.

## 8. Multiple windows and overlays (README:2945–3055)

`run_windows(|displays| Vec<WindowSpec<S>>)`, `App::window(WindowSpec)` returning `(AppHandle<T>, WindowHandle)`, `App::overlay(ConfiguredOverlay<T>, state) -> OverlayHandle<T>` (`app.rs:274,315`); `WindowSpec::on_created(weak WindowHandle)`, `from_app`, `AnyWindowSpec::boxed`, `open_window`, `Tx::quit`. Windows share one GPU device but have independent renderers/atlases and window-local input, focus, clocks and live wakes. Overlay windows never activate unless configured; `App::overlay`'s edge-overlay presets and `MacWindowOptions` are documented at 3460+. For a fullscreen viewer, `Cx::is_full_screen()` reports confirmed OS state (flipping at the start of the macOS Space transition); `Tx::set_full_screen(bool)` requests it.

## 9. Images and `Pixels` (README:3056–3191)

```rust
let cache = rune::ImageCache::new(waker);
let icon  = cache.load(png_bytes);                                   // cache.rs:59
let thumb = cache.load_scaled(bytes, 32.0, env.scale);               // cache.rs:116
let mark  = cache.svg(svg_bytes, 16.0, env.scale);                   // cache.rs:152
let photo = cache.file("assets/a.avif", 96.0, env.scale);            // cache.rs:174
el().size(32.0, 32.0).pixels(icon.pixels());
```

`Pixels` is a cloneable, thread-safe RGBA surface: `Pixels::new()`, `.set(w: u32, h: u32, rgba: Vec<u8>)`, `.replace(..) -> Vec<u8>` (recycles the old buffer), `.with_rgba(|w,h,bytes| ..)`, `.size()` (`rune-image/src/pixels.rs:167,214,242,318,410`). `set` from any thread wakes only scenes showing it; sets coalesce per frame; 1024² pages, standalone pages up to 8192 px/axis (`README:3063–3068`). Cache retention is bounded (16 pages, 64 MiB, 4096 slots) but every image drawn in the current frame stays resident (`README:3075–3081`). Decoding is on ≤4 worker threads; deduplicated by content; `Image::size()`, `intrinsic_size()`, `is_animated()`, `is_ready()`, `error()`, `wait()` (`image.rs:39–132`). EXIF orientation is applied; animated formats copy frame 0 for `load_scaled`.

Drawing: `El::pixels(&Pixels)` (fills the rect, clips to radius), `El::pixels_fit(&Pixels, SurfaceFit::{Fit,Fill})`, `El::pixels_wrap(&Pixels, [x,y,w,h], PixelsWrap::{Repeat,Mirror,Extend})`, `El::pixels_tile(&Pixels,[w,h])`, `El::pixels_tint(Color)`, `El::image_filter(ImageFilter::{Linear,Nearest})` (`el/visuals/image.rs:11–123`; `rune-image/src/place.rs:13–17`). `.pixels_fit(Fit)` is SwiftUI `.fit` + `.clipped()`; `Fill` covers and crops. A picture with one side set takes the other from the image; `.aspect_ratio(r)` overrides it; `.aspect_fit(iw/ih)` sizes the element itself to the largest box at that ratio inside its parent (README:3134–3177) — ideal for a slide that must letterbox a caption underneath:

```rust
col().w(cell_w).h(cell_h).center().gap(6.0)
    .child(el().aspect_fit(iw / ih).radius(8.0).pixels_fit(image.pixels(), SurfaceFit::Fill))
    .child(text(caption))
```

Optional image context menu: `El::image_menu(ImageMenu::new(&img).save_bytes(..).file_name(..).address(..))` adds Save Image As / Copy Image / Copy Image Address (`runtime/selection/image_menu.rs:177`).

## 10. Video (README:3192–3300)

`NativeSurface::new()` bound with `.native_surface(&surface, SurfaceFit::Fit|Fill)` (zero-copy macOS IOSurface). `Player::file(path)` / `Player::url(url)` / `Player::audio(path)`; `.play()`, `.pause()`, `.seek()`, `.seek_fast()`, `.step(frames)`, `.set_rate`, `.set_looping`, `.set_muted`, `.set_volume`, `.state()`, `.time()`, `.presented_time()`, `.duration()`, `.natural_size()`, `.has_sound()`; view with `el().video(&clip, SurfaceFit::Fit)` (3 s undrawn decoders release; 4 paused decoders retained). Useful if the lightbox supports video slides; audio needs no element.

## 11. What Rune cannot do here, and workarounds

1. **No non-uniform (x/y) scale, no matrix transform.** `El::scale(f32)`, `live_scale(f32)`, and `Beat::scale` are uniform; `matched` covers with a uniform scale. Consequence: a thumbnail of different aspect ratio morphs by *covering and cropping*, never by stretching. Workarounds: use `SurfaceFit::Fill` at both ends and let the flight crop; `.matched_crop()` for leading-edge behaviour; or animate a frame with `live_rect([x,y,w,h])` while the image inside uses `pixels_fit(..., Fit)` — the box tweens, the picture letterboxes (a visible "frame grows, image settles" effect), with no text distortion since `live_rect` never relays out.
2. **No pager / scroll snap anywhere in Rune.** Horizontal strip: `.scroll_x()` with `tx.scroll_to_with(key, x, y, spring)`, `tx.stop_scroll`, `.on_scroll_offset(|pos: ScrollPos|)` (`pos.source: ScrollSource::{Direct,Momentum,EdgeReturn,Programmatic,None}`) — README:480–486,543–560. There is no snap/anchor-to-slide API; implement snapping by calling `scroll_to_with` when `source` becomes `Momentum`/`None`, or drive a `Live<f32>` offset manually from `on_drag` and settle with `live.set_with_velocity(0.0, -v)`.
3. **Gestures live outside this README range but are what you need**: `El::on_magnify(|s, MagnifyEvent, tx| -> bool)`, `on_wheel`, `on_rotate`, `on_smart_magnify`, `on_drag`, `on_double_press` (`canvas_input.rs:238–360`; `MagnifyEvent { delta, x, y, phase, wheel }` at `canvas_input.rs:83–96`). A pan/pinch that only writes `Live` values must call `tx.live_only()` (`el/tx.rs:403`) to skip view/diff/layout (README:720–763). Pinch about the pointer is not built in: `live_scale` pivots on `El::origin`, so compensate with `live_offset += (pointer - origin) * (1 - new_scale)`.
4. **No drag inertia/velocity.** `Drag` gives `dx/dy` and `Tx::clock() -> f64`; compute `v = Δoffset/Δt` yourself and hand it to `Live::set_with_velocity` on `Phase::Up` so a smoothed binding continues at that speed. `Drag::cancelled()` handles Escape/focus loss.
5. **Focus trap and Escape are not in this range.** Use `.modal(click_outside, dismiss)` or `.modal_trap()` (Escape + Tab trap + inert background + opener restore), `.modal_wheel_outside(true)`, `.on_escape` — documented at README:312–340 (`el/focus.rs:669,683,721`). In-window lightboxes should be `.modal` roots over a dim `El::fill(Color::BLACK.alpha(0.8))`; paint order is tree order only (no z-index), with `.matched` flights lifted above everything and modals/anchored overlays above normal siblings.
6. **Cross-window morph is impossible** (`matched` ids are per window). Keep the viewer in the same window as the thumbnail grid; a separate OS window must animate geometry by hand with `Live<[f32;4]>`.
7. **`Sequence` cannot be data-driven** (`&'static [Beat]`, asserts at construction). Per-open durations must use `matched_motion(Curve::tween(..))`, `Transition::springs(..)`, or `Tx::motion_curve(..)`, all of which accept runtime `Anim`s.
8. **No built-in preview zoom from scroll wheel without handlers**; Ctrl+wheel is routed to `on_magnify` with `delta = 1.2^ticks - 1` or `dy/200` (`canvas_input.rs:91–95`), so one handler covers pinch and wheel.
9. **RTL is real but manual**: `El::dir(Direction)`, and `Drag::direction()` tells you the resolved flow, so swipe-left/right mapping must branch on it (`el/direction.rs:30`; `el/handlers.rs:325`). There is no mirrored carousel component.
10. **Native popup menus don't exist on Linux/web**; ship `App::on_popup_menu` + `PopupMenuRequest` + `tx.resolve_popup_menu` (README:2918–2927), or use an in-window `.modal` menu for the lightbox toolbar.
11. **Large originals must be downsampled yourself** (`cache.load_scaled(bytes, size_pt, scale)`), because standalone pixel pages cap at 8192 px per axis and the atlas keeps 64 MiB of unshown decoded pixels. Animation in the lightbox is frame-0-only unless you stream `Pixels` yourself.
12. **Group opacity/clip caveats** are treated later in the README ("Isolated opacity", README:3708; "Subtree blur and rounded layer clips", README:3770). Within this range: `El::clip_rounded(r)` clips descendants and hit-testing follows the rectangular bounds; `.clip_soft(0.0)`/`.clip_rounded` on an **unscaled** wrapper is the supported way to contain a `live_scale` zoom.