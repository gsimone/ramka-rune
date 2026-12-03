# Rune visual primitives — transform, opacity, clip, stacking, backdrop, text

Verified against `dev` checkout at `/Users/gsimone/Projects/00.Anomaly/rune` (task's `reference/rune` path did not exist; this is the same source). All line numbers are from that tree.

## 0. Where visuals live in the frame

A commit runs the view → flattens `El`s → Taffy → `Measured`; then `build()` emits a flat `Vec<Instance>` (128-byte records, device px) plus hit lists; then the renderer encodes. Layout, animation sampling and instancing are all synchronous on the UI thread (`ARCHITECTURE.md` "One frame"). Every visual property below is a **paint-time** property carried on the `Instance`/paint walk, except the flex/absolute box itself. That split is the whole performance story in §11.

```rust
fn view(s: &S, cx: &mut Cx<S>) -> El   // el.rs, base builders: el() / row() / col() / text()
```

## 1. Transforms

| Builder | Signature | Pivots on | Layout | Hit test |
|---|---|---|---|---|
| `.offset(x,y)` | `pub fn offset(mut self, x: f32, y: f32) -> Self` — `el/motion.rs:119` | none (translate) | unchanged; siblings don't move | follows the shift |
| `.scale(k)` | `pub fn scale(mut self, k: f32) -> Self` — `el/visuals/motion.rs:18` | `.origin` (default centre `0.5,0.5`) | keeps unscaled size | follows the **drawn** rect |
| `.rotate(rad)` | `pub fn rotate(mut self, radians: f32) -> Self` — `el/visuals/motion.rs:41` | `.origin` | keeps upright box | follows the turned box |
| `.origin(x,y)` | `pub fn origin(mut self, x: f32, y: f32) -> Self` — `el/visuals/motion.rs:61` | — | — | — |
| `.icon_rotation(rad)` | `el/visuals/motion.rs:204` | glyph centre | — | upright box |
| `.press_scale(k)` / `.press_offset(x,y)` | README:254-265 | centre / translate | resting size | resting rect (deliberate) |

`origin` is **normalized to the element's own size** (`(0.5,1.0)` = bottom-centre), values outside `0..1` pivot outside the box, non-finite → centre. There is no percentage/px origin and no per-axis transform list.

Motion: a change springs on the element's layout spring or `.offset_motion(anim)` / `.scale_motion(anim)` / `.rotate_motion(anim)`; `Anim::INSTANT`, `Tx::instant()` and Reduce Motion land it at once.

**Layout vs hit-testing.** Layout is untouched: `sc = pinh.scale * own_sc` (`runtime/paint/build.rs:335`) multiplies the node's `rect_pt` around an anchor and pushes the scaled rect to children (`build.rs:383-401`), so children lay out inside the *unscaled* box but paint/draw inside the scaled one. Hit rects are the drawn rects (`register_node_hits(i, …, hit_rect, …)` at `build.rs:817`), clipped by the ancestor clip (`runtime/input/hit.rs:545-596`); rotation composes affine `Turn`s and unturns the point (`runtime/turn.rs`, `runtime/input/hit.rs:260-306`). Consequences:

- A scaled/offset/rotated child **paints over its siblings and takes their presses**. Rune does not clip to the parent. Put the clip on the **unscaled parent viewport**: `.clip_soft(0.0)` or `.clip_rounded(r)` (`el/visuals/paint.rs:379,396`; doc at `el.rs:538-549`).
- A clip on the *scaled* element scales with it — wrong for a viewport.
- `.press_scale`/`.press_offset` are the exception: hit testing un-scales (`build.rs:566-571`), so a thumbnail's tap target doesn't shrink.

**Nesting** composes: nested scales multiply (0.5 inside 2.0 = 1.0), nested turns compose into one matrix (`runtime/turn.rs:19-35`). Text, icons, images transform with their box; text under a *still* scale rasterizes at the scaled size (crisp), and while scale springs/`live_scale` moves it samples rest glyphs and re-rasterizes at exact rest after 0.1 s (logarithmic 2^(1/4) buckets while a `live_scale` moves) — README:283-291, `el.rs:531-537`.

**Per-frame driving (the important part).** Never re-run the view to animate a transform. Bind:

```rust
pub fn live_offset(mut self, value: impl Into<Binding<[f32;2]>>) -> Self   // el.rs:526, parent points
pub fn live_scale(mut self, value: impl Into<Binding<f32>>) -> Self        // el.rs:538
pub fn live_rotation(mut self, value: impl Into<Binding<f32>>) -> Self     // el.rs:555
pub fn live_opacity(mut self, value: impl Into<Binding<f32>>) -> Self      // el.rs:516
live.fill(&Live<Color>), live.blur(..), live.rect([x,y,w,h])
```
No view, no layout, no text rewrap; `Live` is `set()`-able from any thread and `Live::smooth(Spring)` adds rune-motion smoothing (README:2110-2123). In a handler that only mutates live values, call `tx.live_only()` (`el/tx.rs:403`).

**Pixel snapping caveat.** Boxes snap fills/borders/clips to device pixels at rest but glide sub-pixel while moving. If *you* move an element every frame with `.offset`, snapping steps it a pixel at a time — add `.pixel_snap(false)` (`el/pixel_snap.rs:18`, doc 11-17). `.motion_snaps()` opts into Chromium-style stepping.

## 2. Opacity

```rust
pub fn opacity(mut self, o: f32) -> Self        // paint.rs:268  (isolated group when it has children)
pub fn set_opacity(&mut self, o: f32)           // paint.rs:275
pub fn layer_opacity(mut self, a: f32) -> Self  // paint.rs:322  static; isolates overlaps, no anim
pub fn dim(mut self, alpha: f32) -> Self        // paint.rs:302  static; per-leaf multiply, no layer
pub fn dissolve(mut self) -> Self               // paint.rs:335  additive crossfade of two states
```

Semantics (`runtime/paint/build.rs:273-280`):
- A node with **one paint and no children** at `opacity < 1` just multiplies alpha — no offscreen target. A scrim (`el().fill(...)` at 0.55) is free.
- A node at `opacity < 1` **with children** (or an overlapping `Shape`) renders its subtree into a pooled `Rgba16Float` layer once per presentation and applies opacity once, so overlapping opaque children never show through each other (README:3708-3717). That is one target + one extra pass **every presented frame**, even static.
- `opacity ≤ 0.001` emits no draws **and registers no hits** (`build.rs:817`, `hit.rs:548-570`) — a transparent element doesn't absorb events. Use `.inert()` (`README:221`) or take it out of the tree instead of opacity 0 for "hidden but present".
- Fading a whole lightbox with `.opacity(t)` therefore costs a full-screen layer per frame **and** breaks `backdrop_blur` inside it (§7). Fade the scrim's *colour alpha* (`.live_fill`) and per-element opacities instead.

## 3. Clipping

| Builder | Fn | Notes |
|---|---|---|
| `.clip_soft(fade)` | `paint.rs:379` | hard rect clip with soft edges; `0.0` = hard crop = the `overflow: hidden`. This is the idiomatic viewport clip (`rune-kit/src/zoom_pan/canvas.rs:137`, `image_zoom/stage.rs:329`) |
| `.clip_fade(l,t,r,b)` | `paint.rs:464` | per-side fade widths, eased |
| `.clip_fade_linear(..)` | `paint.rs:472` | linear ramps (fade under a bar / toward a composer) |
| `.clip_rounded(r)` | `paint.rs:396` | clips element **and descendants** to presented rounded rect; follows `.corners`/`.continuous_corners` when set |
| `.clip_corners([tl,tr,br,bl])` | `paint.rs:407` | per-corner clip, ignores paint radii |
| `.cutout_circle([x,y], inner, outer)` / `.cutout_circles(..)` | `paint.rs:424,446` | alpha holes through a subtree |

Rules and caveats:
- Clips are inherited rectangles applied to painting, hit rects, and children; nested rounded masks intersect without moving corners (README:3799-3804).
- **Hit testing is rectangular**: a rounded-clipped corner still catches presses (`paint.rs:393-395`). For a thumbnail strip this is usually fine; for a circular close button, add `.inert()` on a sibling or accept the square target.
- `.scroll()` / `.scroll_x()` give Taffy `overflow: hidden/scroll` and install the same clip on the viewport (`runtime/scroll`; `paint.rs:366-375`). So a horizontally swipeable strip is `.scroll_x()` — clipped, wheel/touch-scrolled, snap-free by default.
- Filters run **before** a rounded layer clip: a blurred card clipped by `.clip_rounded` clips the finished blur (README:3799-3802). Ordinary paints clip directly (cheap, per-instance `fade` attribute); an isolated subtree (opacity<1, blur, rotate, cache) clips after filtering.

## 4. Radius, borders, per-corner

```rust
.radius(20.0)                 // paint.rs:20  uniform
.corners([20.0, 20.0, 0.0, 0.0])   // paint.rs:43 [tl,tr,br,bl]
.continuous_corners()         // paint.rs:37  Apple curve (~1.53r), also affects clip + material
.border(0.5, c)               // paint.rs:57  inside the box, zero layout space
.border_sides([0.,0.,0.5,0.], c)   // paint.rs:81  hairline divider
.border_layout()              // paint.rs:98  make borders take layout space
.outline(w, offset, c)        // paint.rs:262
.border_gradient(w, top, bottom)   // paint.rs:127
```

Radius only paints; it does **not** clip children — pair `.radius(r)` with `.clip_rounded(r)` (or `.corners(..)` + `.clip_corners(..)`) as `examples/matched/src/main.rs:143` and `examples/glass-panel/src/main.rs:164` do. Clip radius clamps to half the shorter edge. **RTL swaps radii/padding/border sides/gradients left↔right** (`el/direction.rs:1-12`), so per-corner arrays are logical, not physical — `.unmirrored()` keeps an element physical.

## 5. Z-order / stacking

Paint order = tree order; that is also pointer order (topmost drawn wins, `runtime/input/hit.rs:104-120`). Two overrides:

- `.paint_order(i16)` — `el/motion.rs:148`. CSS `z-index` among **siblings only**, stays inside the parent's compositing layers, focus/AX order unchanged.
- `.raise()` — `el/motion.rs:138`. Lifts the element + subtree above *everything in the window* and gives it pointers first; ancestors' clips/offsets/opacity still apply, but an ancestor that composites as a group (partial opacity, blur) no longer groups it. Used for dragged rows/pills (`rune-kit/src/shell/split.rs:407`, `tab_strip/tab.rs:213`).
- `El::matched` flights paint after the rest of the window by default, outside ancestors' opacity/scale/blur/rounded clips, unless `.matched_in_place()` (README:1910-1915).

There is no global stacking context per se: a child can't escape a parent's clip except via `raise` (which doesn't escape clips) or a `matched` flight (which does). Plan the lightbox as one full-window layer above the page.

## 6. Positioning relative to the window

```rust
.absolute(left, top)                       // place.rs:149  in parent's *padding box*, out of flow
.pin(Some(0.), Some(0.), Some(0.), Some(0.))  // place.rs:162  pin/stretch to edges, None leaves free
.anchored(key, Side, Align, gap)           // anchor.rs:44  out-of-flow, flips/clamps to the window
.anchored_fit(..) .anchored_in(key) .anchored_unscaled()
```

Every element is `position: relative` by default (`CompactStyle::rune_base`, README:35), so any parent is a containing block for its absolute children. **There is no `position: fixed` / window-anchored inset.** The workaround is structural: the root view *is* the window rect, so `el().pin(Some(0.0),Some(0.0),Some(0.0),Some(0.0))` as a direct child of the root spans the window. Watch padding: `absolute`/`pin` resolve against the parent's **padding box**, so `examples/overlay/src/main.rs` pads its root and its pinned children start at `(80,80)`, not the window corner. Do not pad the root of a lightbox.

For a surface that must live in a real separate window (above other apps, spanning displays) use `WindowSpec` + `WindowOptions::overlay(display)` (`examples/overlay`) or `App::overlay` / `ConfiguredOverlay` (README:2947-2961, 3470+); it has its own `Runtime`, so morphing into it means a `matched` hand-off as in `examples/glass-panel`.

`anchored` draws at its anchor's zoom unless `.anchored_unscaled()` — remember this for popovers over a zoomed image.

## 7. Backdrop blur and frosted surfaces

Four different things, pick by *what is behind* (README:4014-4031):

```rust
// app's own content behind the element — works everywhere, headless-deterministic
col().pin(Some(0.0), None, Some(0.0), Some(0.0)).h(60.0)
    .backdrop_blur(8.0)
    .fill(Color::WHITE.alpha(0.45))
    .child(tabs)                     // examples/frosted-bar/src/main.rs:122-125
```
- `pub fn backdrop_blur(mut self, sigma: f32)` — `el/backdrop.rs:149`. Sigma in points = CSS `backdrop-filter: blur()`, capped at 64 device px (~78 pt at 2×). The renderer ends the pass, copies the target, runs a half-res dual-filter pyramid (13 down / 9 up taps, `Rgba16Float`), reopens and draws through the corner mask; a still frame doesn't redraw (README:4047-4053). Requires `COPY_SRC` on the target (web asks the canvas; a caller's own `wgpu::RenderPass` gets fill only). Every blurred element in the frame is served, with the uniform buffer growing past `MAX_BACKDROP_BLURS = 4` (`render/backdrop_blur.rs:13`).
- **Gotcha for a lightbox:** inside any ancestor that draws as one layer — opacity < 1 *including a fade transition*, `group_opacity`, `El::blur`, `El::cache`, a rotation — the "backdrop" is only what that layer has drawn so far (CSS Backdrop Root; README:4059-4061). So don't wrap the viewer in `.opacity(t)` and expect the blurred page behind it. Keep the blurred bar as a sibling of the scrim, and fade the scrim's fill.
- `El::blur(σ)` (`paint.rs:282`) blurs the element's **own subtree**, not the backdrop; `live_blur(&Live<f32>)` animates sigma. It always opens a scope/layer, sigma is scaled by ancestor scale (`build.rs:373`).
- `El::system_material(SystemMaterial::Glass|Popover|Sidebar)` (`el/backdrop.rs:93`, enum at `system_material/mod.rs:47-59`) blurs *behind the window*: macOS native views, Wayland shaped blur, opt-in Windows 11 Acrylic. One radius only, at most `App::max_native_materials` (default 4) per window; past that, elements draw their fallback fill; OS-composited material views "sit under everything the window draws and ignore ancestor clips"; they never appear in offscreen/headless output (`README:3822-3836`, `3919-3923`). Fills decide behaviour on Windows/Wayland: opaque fill ⇒ no material, translucent fill ⇒ tint over blur, no fill ⇒ material alone.
- `WindowBackdrop::{Mica,MicaAlt,Acrylic,Blur}` blurs the whole window over the desktop; query `Cx::window_backdrop()` / `window_backdrop_supported()` and skip drawing an opaque background when active (README:3943-3965).
- Refraction/glass grain: `rune-fx`'s `Fx::lens(LensParams { .. })` with `.effect_backdrop(true)`, `Renderer::draw_with_backdrop`, `FxRenderer::blur_backdrop` (`crates/rune-fx/README.md:52-58`, `examples/lab`).
- Reduced transparency (`cx.system_reduced_transparency()`): backdrop blur is skipped, fill only (README:2086-2087). Always draw a translucent fill fallback.
- Web: `backdrop_blur` works via WebGPU; `system_material`/`WindowBackdrop` are no-ops there, and a DOM `<img>` layer (`web_image`) can never be composited over by canvas shaders (`WEB.md:263-265`).

## 8. Shadows and gradients

```rust
pub fn shadow(mut self, y: f32, blur: f32, color: Color) -> Self   // paint.rs:164
pub fn box_shadow(mut self, s: Shadow) -> Self                      // paint.rs:174
pub struct Shadow { x, y, blur, spread, color, inset }             // el/visuals/mod.rs:19-26
Shadow::core_animation(x, y, radius, color)                        // blur = 2*shadowRadius
```
`blur = 2σ` (CSS), unlike `.blur(σ)`. Repeated `.box_shadow` stacks (card elevation, `examples/glass-panel/src/main.rs:166-167`); the first four spring geometry on the layout spring and colour on the colour spring. Outer shadows draw behind, `inset` over the fill, inset shadows between border ring and fill; outer shadows leave a material's interior clear.

```rust
.gradient(top, bottom)                       // paint.rs:180  vertical 2-stop
.radial_gradient([0.5,0.5], r_or_[rx,ry], stops) // paint.rs:192  16 stops max, normalized centre
.linear_gradient(angle, stops)               // paint.rs:219  0=up, PI/2=right, 16 stops
```
Gradients paint over `.fill` and under hover/press overlays and borders, clipped to `.radius`, composited with opacity/blur; the first 8 stop colours spring in Oklab. `linear_gradient` with many stops is the tool for scrims/vignettes (`linear-gradient(180deg, bg, …, transparent)`).

## 9. Text styling

Text style is one `Copy` struct; there are no per-property setters on `El`:

```rust
pub struct TextStyle { size, weight, family, line_height, tracking,
                       variations: &'static str, features: &'static str,
                       optical_size, italic }             // rune-core/src/tok.rs:63-80
TextStyle::new(size, weight)   // :92   .lh(..) .tracking(..) .mono() .family(Family::Named("Anton"))
.italic() .variations("'opsz' 14, 'wght' 500") .features("'tnum' 1, 'ss01' 1") // :96-124
```
Applied with `text("…").font(style).color(c)` (`el/text.rs:32,123`); tokens `tok::type_::{BODY 13/400, LABEL 12/500, SECTION 11.5/600, TITLE 13/600, MONO_CAPTION 12/500}` (`tok.rs:136-143`). Also `.align(Align)`, `.align_y(Align)`, `.wrap()`, `.max_lines(n)`, `.truncate/truncate_middle/truncate_head/truncate_fade` (`el/text.rs`, README:2049-2065).

**Counter that doesn't jitter:** enable tabular figures and reserve the box, then update through `LiveText` (no view rebuild, no sibling reflow; digits that are provably tabular swap glyph ids without reshaping — README:1939-1955):

```rust
text("1 / 12").w(72.0).truncate()
    .font(TextStyle::new(13.0, 500.0).features("'tnum' 1"))
    .live_text(&s.counter);        // counter.set("3 / 12")
```
Real usage: `examples/frosted-bar/src/main.rs:106-114` (badge `.w(118.0).truncate()` + `'tnum' 1` + `live_text`). Captions: `.max_lines(2)` + `.color(...); text under a scale keeps its size (doesn't pop in a morph, README:1908-1909).

## 10. What Rune can't do (and the workaround)

- **No arbitrary 2D matrix / skew / 3D / non-uniform scale / transform lists.** Only translate + uniform scale + clockwise rotate, pivoting on one normalized origin. Workaround for stretch animations: animate `live_rect([x,y,w,h])` (presentation size, no sibling reflow) or lay out at final size and scale.
- **No `position: fixed`.** Full-window layer = direct child of the root with `.pin(0,0,0,0)`; separate window/overlay for anything outside the window.
- **No transform-aware clipping.** Scaling escapes the parent; you must add `.clip_soft(0.0)`/`.clip_rounded` on the unscaled viewport. This is the #1 lightbox trap (zoom-pan inside a swipe strip).
- **No rounded-corner hit testing** (rectangular only) and **no `pointer-events` shorthand** — a filled box takes no input until `.hit()` (`el/layout/pointer.rs:125`) or a handler (`on_press`, …) makes it a hit target (`runtime/paint/build.rs:556-562`). A click-to-dismiss scrim needs `.on_press`; `.modal(true, ..)` (`el/focus.rs:669`) traps focus, handles Esc and makes the page inert but won't fire on a press *inside* the modal's own rect.
- **No per-element backdrop blur of a different window**, no `backdrop-filter: saturate()` in-core (rune-fx lens or Windows `MaterialParams.saturation` only), and backdrop blur inside a composited ancestor sees only that layer.
- **`z-index` is sibling-scoped**; cross-parent layering = `raise()` or tree order.
- **`opacity` on a container is a per-frame offscreen pass**; `.dim`/`layer_opacity` are static-only (no animation, and `layer_opacity` doesn't affect hit testing).
- `El::scale` springs are scalar; `Beat`/`Sequence` choreography also has no separate x/y scale (README:1876-1877).

## 11. Relayout vs repaint (per-frame budget)

- **Relayout** happens only in a commit, when Taffy inputs change: width/height/insets/padding/gap/flex/display/grid, children added/removed, text measurement. Keyed nodes keep Taffy's constraint cache; text colour does not invalidate measurement (README:17-19).
- **Repaint only** (still needs a commit, but no layout): fill, border, radius, shadow, gradient, clip, text colour. `scale`/`offset`/`rotate`/`opacity` changes are pure presentation: layout keeps the unscaled box (`build.rs:335-484`). A view commit that only changes these still re-runs the view function, so prefer live bindings.
- **Zero commit** (cheapest): `.live_*` bindings + `tx.live_only()`. No view run, no flatten, no Taffy, no reshape (`ARCHITECTURE.md`; README:2110-2123). This is the only path appropriate for 120 fps pinch/pan/pull.
- **Costly per frame**: any ancestor `opacity < 1` with children (target + pass, README:3710-3717), any `.rotate` (isolated turned layer, `runtime/turn.rs:37-61`), any `.blur`/`dissolve` (scope), `.backdrop_blur` (target copy + pyramid, but only for a frame that changed), `.matched` flights (per-node scan, README:1930-1931). `translate`+`scale` alone open no layer — that is why the zoom canvas is `scale + live_offset` inside a hard clip (`rune-kit/src/zoom_pan/canvas.rs:125`).
- **Text**: a moving `live_scale` samples rest-size glyphs and re-rasterizes at buckets, then crisp after 0.1 s idle — a pinch doesn't flood the glyph atlas. A *changing* `.scale` through commits does the same but draws live until settled (README:283-291).
- **Caching**: `.cache()` / `.cache_key(u64)` rasterizes a settled subtree into one `Rgba16Float` layer and composites a single quad while an ancestor's `live_offset`/`live_scale` moves it; it invalidates on content/animation/native surfaces and re-caches when settled (`paint.rs:345-355`, README:292-311, 64 MiB default budget). Good for a static caption/controls overlay inside a zooming stage; useless (bypassed) for the image that is itself zooming.

Suggested budget for the lightbox: scrim = one childless translucent fill (**0 layers**), slide strip = `.scroll_x()` viewport with `.clip_soft(0.0)` and per-slide `.absolute` + `live_offset` for the swipe (**0 layers**), zoom/pan on the current slide via `live_scale`+`live_offset` inside a second unscaled `.clip_soft(0.0)` (**0 layers**), counter/caption on `live_text` + `live_fill`, and **no** ancestor opacity layer, so `backdrop_blur` on the control bar still sees the photo.

## 12. Minimal correct visual skeleton

```rust
// After: matched tile → stage (examples/matched/src/main.rs:141-158, 404-412)
el().key("lightbox").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))   // full window (root, unpadded)
    .modal_tx(true, |s: &mut S, tx: &mut Tx| { s.open = false; tx.instant(); })
    .child(el().key("scrim").absolute(0.0, 0.0).size(win.0, win.1)      // childless: no layer
        .fill(BLACK.alpha(0.0))
        .live_fill(&s.scrim)                                           // fade alpha, not opacity
        .on_press(|s: &mut S| s.open = false))                         // takes the press
    .child(row().key("stage").w_full().h_full().clip_soft(0.0)         // overflow: hidden viewport
        .child(el().key("strip").scroll_x()                            // swipeable slides, snap pending
            .child(slide(s, i))                                        // .w_full().h_full(), radius+clip_rounded
        )
    )
    .child(row().key("bar").pin(None, None, Some(12.0), Some(12.0))    // controls bottom-right
        .padding(4.0).radius(8.0).continuous_corners()
        .backdrop_blur(14.0).fill(WHITE.alpha(0.45))                   // frosted, sees the slide behind
        .box_shadow(Shadow::core_animation(0.0, 8.0, 18.0, BLACK.alpha(0.35)))
        .child(text("1 / 12").w(64.0).truncate()
            .font(TextStyle::new(12.0, 500.0).features("'tnum' 1"))
            .live_text(&s.counter)))
```