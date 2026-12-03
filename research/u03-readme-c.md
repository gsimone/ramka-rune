## Paths used

The stated checkout `/Users/gsimone/Projects/ramka-rune/reference/rune` does not exist on this machine. I read the `dev` checkout instead; its README is byte-identical in length (4864 lines) to the one described.

- `DOC` = `/Users/gsimone/Projects/00.Anomaly/rune/crates/rune/README.md` (lines 3300–4864)
- `SRC` = `/Users/gsimone/Projects/00.Anomaly/rune/crates/rune/src`

Everything below was checked against the source; signatures are copied from it.

# Media (DOC:3300–3468)

**Player / video.** `Player` plays video on macOS (AVPlayer, zero-copy IOSurface) and Windows (Media Foundation, DXVA), audio on both; Linux/web report `Failed("video playback isn't supported on this platform yet")` and video draws a grey placeholder (DOC:3310). A video is an element: `El::video(self, video: &crate::Player, fit: crate::SurfaceFit) -> El` (`SRC/el/visuals/image.rs:176`), or `El::native_surface(&surface, fit)` (same file:131). Paused/off-screen videos draw nothing and request no frames; poster is decoded on a worker.

**Thumbnails — the closest thing to a lightbox filmstrip** (DOC:3313). Off-thread still extraction into auto-waking `Pixels`:

```rust
let strip = rune::Thumbnails::request("clip.mp4")
    .times([0.0, 2.0, 4.0, 6.0])
    .max_size(320)
    .precision(rune::ThumbnailPrecision::NearestKeyframe)
    .start();
let row = rune::row().children(strip.frames().iter().map(|t| {
    rune::el().w(80.0).h(45.0).pixels_fit(t.pixels(), rune::SurfaceFit::Fill)
}));
```
(DOC:3318–3327; verified `times/at/max_size/precision/waker/start` at `crates/rune-media/src/video/thumbnails.rs:125–170`.)

- `Thumbnails::{frames, frame(i), len, is_empty, completed, is_done, cancel, wait}`; `Thumbnail::{pixels, requested_time, actual_time, size, is_ready, error}` (DOC:3335).
- Default `max_size` 320 (clamped 1..=8192, never upscales); 4 decoders process-wide; duplicate times decode once; negative times clamp to 0, past-duration clamps to last frame, non-finite fails per-slot (DOC:3330–3344).
- macOS uses `AVAssetImageGenerator` (request headers work); Windows Media Foundation (headers unsupported); Linux/web fail every slot immediately (DOC:3345–3351).

**Recorder / streaming audio** (DOC:3355–3468). `Recorder::to_file(path)`, `.start()`, `.stop() -> Result<Recording, String>`, `.state()`, `.elapsed()`, `.level()`, `.live_level() -> Live<f32>` (`crates/rune-media/src/recorder/mod.rs:231–358`); headless uses `FakeMicrophone`. `AudioOutput::open(AudioOutputSpec::new(SampleFormat::I16, 48_000, 2)…)` or `open_silent` (`rune-media/src/audio/mod.rs:303,509,525`), non-blocking `push_bytes/has_capacity/position/take_events`.

**Lightbox relevance.** Use `El::video(&player, SurfaceFit::Fit)` for a video slide and `Thumbnails` for the strip; thumbnails are decoded once and can back both strip and full-size preview. Captions are ordinary `El::text`. Videos are Windows/macOS only — a portable lightbox must degrade to `pixels` with a poster.

# Edge overlays (DOC:3470–3576)

`app.overlay(spec, state) -> OverlayHandle<T>` (`SRC/app.rs:274`):

```rust
pub fn overlay<T: 'static>(
    &mut self,
    spec: impl Into<crate::ConfiguredOverlay<T>>,
    state: T,
) -> crate::overlay::OverlayHandle<T>
```

`OverlaySpec<T>` is a public literal (`SRC/overlay.rs:147`): `{ name: &'static str, size: (f32,f32), edge: ScreenEdge, margin: f32, align: Align, inset: f32, interactive: bool, view: fn(&T,&mut Cx<T>) -> El }`. Build with `OverlaySpec::new(name, size, view)` (`SRC/overlay/options.rs:685`) then `.options(OverlayOptions { .. })`. Real example (`examples/background/src/main.rs:238–252`):

```rust
let overlay = app.overlay(
    rune::OverlaySpec { name: "background-hud", size, edge: rune::ScreenEdge::Top,
        margin: 16.0, align: rune::Align::Center, inset: 0.0, interactive: false, view: hud }
        .options(OverlayOptions::default())
        .on_availability(on_hud_availability),
    Hud::new(app.handle()),
);
```

Handle (all callable from any thread): `show`, `hide`, `close`, `after_hidden(f)`, `fade_in(Duration)`, `fade_out(Duration)`, `place(edge, margin)`, `set_edge`, `set_align(align, inset)`, `set_placement(Option<OverlayPlacement>)`, `set_display`, `resize`, `update/update_urgent/update_if`, `availability() -> Availability`, `failure()`, `request_keys`/`release_keys`, `send_pointer(PointerInput)`, `screen_to_local((i32,i32)) -> Option<(f32,f32)>`, `activation_token`, `capabilities()`, `set_window_backdrop`, `set_macos_level`, `set_exclude_from_capture` (`SRC/overlay.rs:371–660`).

Key config types (`SRC/overlay/options.rs`):
- `OverlayPlacement::{Edge{edge,margin,align,inset}, Rect{x,y,width,height}, FullScreen}` (:52). Full-display placement exists only through `OverlayOptions::placement` / `set_placement`, not the bare `OverlaySpec`.
- `OverlayInput::{Legacy,None,Regions,All}` (:115) — `Regions` makes only `El::hit()` elements intercept.
- `KeyPolicy::{None,OnDemand,Exclusive}` (:86). `None` is the default: never focused, never activates.

Platform truth (DOC:3484–3576): Wayland layer-shell (v4 keys), X11 override-redirect, macOS non-activating `NSPanel` at level 25 on every Space, Windows topmost `WS_EX_NOACTIVATE` tool window. Click-through unless interactive. `fade_in/fade_out` only animate on macOS/Windows; elsewhere they snap. CUDA-ish caveats: no hover in a non-key macOS panel; Wayland layer-shells can't be dragged.

**Lightbox verdict.** Do **not** build the lightbox's full-screen view as an overlay: an overlay is a separate top-level surface with its own `Runtime`, it is disconnected in headless runs (`AppHandle::overlay` says so, `SRC/app/requests.rs:441–469`), never appears in `--snap`/`--tree` of the host window, and it needs `placement: FullScreen` + `input: All` + `keys: OnDemand` to behave like a viewer. Use an overlay only for the "detached, above other apps" mode. Otherwise make the lightbox an in-window layer: `el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))` (or `.absolute`) + `.paint_order(i16)` (`SRC/el/motion.rs:149`) + `El::modal(click_outside, dismiss)` (`SRC/el/focus.rs:669`), which traps Tab, makes the background inert, routes Escape, and hides the background from a11y. Overlays do not trap focus for the host window; nesting `El::modal` inside the overlay's view traps only within it.

# Compositor hook (DOC:3578–3706)

`rune::run_with(spec, compositor)` = `App::compositor` (`SRC/tooling.rs:431`). Trait (`SRC/compose.rs:45`):

```rust
pub trait Compositor<S: 'static>: 'static {
    fn features(&self) -> wgpu::Features { wgpu::Features::empty() }
    fn render(&mut self, f: &mut Frame<'_, S>);
    fn release_gpu(&mut self) {}
    fn animating(&self) -> bool { false }
    fn draws_own(&self) -> bool { .. }
    fn summary(&mut self, _device: &wgpu::Device) -> Option<String> { .. }
}
```

`Frame<'a,S>` (`SRC/compose.rs:109`): `device`, `queue`, `encoder`, `target`, `format`, `size`, `dt`, `update_ms`, `rt: &mut Runtime<S>`, `ui: &mut Renderer`; plus `device_key()`, `gpu_handle()`, `instance()`, `adapter()`, `write_buffer`, `effect_slots()`, `effect_slot(mark)`. Effective rect+opacity of a key: `Runtime::presented(key) -> Option<([f32;4], f32)>` (`SRC/runtime/api/elements.rs:20`).

Slots: `El::effect(mark)` draws nothing but keeps a painter-ordered rect/clip with payload `El::effect_data([f32;4])`; `effect_applies_opacity(true)` hands the fade to the hook; `effect_backdrop(true)` makes the hook read what was drawn before; `effect_bleed(pt)` grows layer bounds (`SRC/el/effect.rs:54–105`). `EffectSite` (`SRC/render.rs:236`) gives `index, instance, mark, data, scale, opacity, format, origin, size, in_layer, srgb_blend, backdrop`. Record with `Renderer::draw_with(encoder, view, clear, hook)` / `draw_with_backdrop` / `encode_layers_with` (`SRC/render.rs:534`).

**Lightbox relevance.** This is the only way to do GPU-driven effects on slides (custom zoom blur, refraction, a wipe between slides) — and the only escape hatch for effects Rune lacks. Cost: a hook per slot, pipelines per format, a custom compositor means reimplementing the frame path (`Frame::draw_ui` is the default). `Compositor::animating` returning true pins the display link; return false at rest or the app draws forever.

# Isolated opacity and crossfades (DOC:3708–3768)

Container `opacity < 1` renders the subtree into a pooled offscreen target and applies opacity once, so overlapping children fade as a group (0.5 coverage everywhere), nested inside-out; zero-opacity emits no draws; `live_opacity` updates without rebuild or layout. Targets bucket at 64 px, occupy ≤2× the needed area, are released at both endpoints (DOC:3710–3717). Static translucent containers pay a target + pass per frame (contents redrawn).

`El::dim(alpha)` (`SRC/el/visuals/paint.rs:302`) distributes a fixed alpha into each leaf's own paint (fills, strokes, text, icons, images, surfaces), creates no layer, does not affect hit testing; use it for "disabled/behind" styling.

Crossfading two states with source-over gives `alpha = 1-t+t²`, i.e. a visible dip. `El::dissolve()` (`SRC/el/visuals/paint.rs:335`) composites children internally with source-over then adds them with premultiplied One/One:

```rust
el().dissolve()
    .child(state_a.opacity(1.0 - t))
    .child(state_b.opacity(t)) // position the states over the same rectangle
```
(DOC:3748–3751.) Low-level equivalent `LayerSpec { blend: Blend::PlusLighter, .. }`; direct primitives add and must be wrapped per multi-draw state. The completed dissolve clamps before applying its own opacity.

**Lightbox relevance.** This is exactly right for a crossfade between two images over a shared backdrop, or fading a caption/backdrop behind chrome. `rune-ref` cannot replay layer records yet (DOC:3765), so golden pixel tests of a fading lightbox must go through `--snap`/GPU tests, not `rune-ref`.

# Blur and rounded clips (DOC:3770–3811)

```rust
el().blur(1.5).blur_motion(rune_motion::Curve::ease_in_out(0.2)).child(content)
el().live_blur(blur.smooth(Spring::new(0.3, 0.0))).child(content)
```
`El::blur(sigma: f32)` is Gaussian σ in points on the element's own subtree (`SRC/el/visuals/paint.rs:282`); `blur_motion(impl Into<Anim>)` chooses the curve instead of the element spring (:291); `El::live_blur` binds a `Live<f32>` (`SRC/el.rs:521`). Zero σ costs nothing; a single blurred primitive still opens a scope; σ capped at 64 device px; bounds expanded `ceil(3σ)`; ≤2/255 error vs full Gaussian; targets released at zero (DOC:3783–3789).

`el().clip_rounded(radius)` (`SRC/el/visuals/paint.rs:396`) clips an element and descendants to a rounded rect in **logical points**; the low-level form is `Instance::begin_layer(bounds, [l,t,r,b], LayerSpec { clip_radius /* device px */, .. })` (`SRC/render/instance.rs:440`, `LayerSpec` at `SRC/render.rs:204` with `opacity, blend, blur, clip_radius`). Ordinary paint clips directly; isolated subtrees clip after filtering. **Hit tests stay rectangular even when corners are visually clipped** (DOC:3802) — for a lightbox, a rounded image corner still catches pointers, and a blurred backdrop still hit-tests its full rect.

`El::backdrop_blur(sigma)` (`SRC/el/backdrop.rs:149`) blurs what the window already drew behind the element, inside its corners, then draws its own fill as tint (DOC:4033–4063): ends the pass, copies the target, half-res pyramid (13 taps down, 9 up, `Rgba16Float`), reopens. Follows scroll/springs/opacity; `MAX_BACKDROP_BLURS` = 4 default, buffer grows as needed; skipped when `cx.system_reduced_transparency()`; inside an ancestor layer (opacity < 1, `group_opacity`, `blur`, `cache`, rotation) the backdrop is only that layer's content (CSS Backdrop Root). `examples/frosted-bar` is the working reference.

# System materials, backdrops (DOC:3813–4063)

`El::system_material(SystemMaterial::{Glass,Popover,Sidebar})` (`SRC/el/backdrop.rs:93`, `SRC/system_material/mod.rs:47`), optional `.motion(Spring)`, `.radius`, `.shadow`. macOS: native `NSGlassEffectView` (macOS 26+) / `NSVisualEffectView` under the Metal layer, animated in the same CATransaction — it tracks springs. Max 4 materials per window by default (`App::max_native_materials`, clamp 64); beyond it the fallback fill draws and `--tree` reports `materialFallback` (DOC:3832–3836). Fill rules: no fill = material only; translucent fill = tint over blur; opaque fill = no material (DOC:3838–3857).

`WindowBackdrop::{None,Mica,MicaAlt,Acrylic,Blur}` (`SRC/window/backdrop.rs:105`) via `App::window_backdrop` / `WindowSpec` / `Tx::set_window_backdrop` (`SRC/el/tx/window.rs:167`) / `OverlayHandle::set_window_backdrop`; query `Cx::window_backdrop()` and `Cx::window_backdrop_supported(b)` (`SRC/runtime/cx.rs:504,531`), both memo-tracked; headless: `Runtime::set_window_backdrop`, `set_window_backdrop_supported` (`SRC/runtime/api/settings.rs:84,108`). Windows: DWM attribute on transparent GPU windows only; reports `None` on CPU painter/WARP/opaque. Wayland: untinted blur, must add a translucent fill yourself. macOS/web/headless: `None`, and Rune paints an opaque theme fallback so no transparent hole appears (DOC:4000–4005).

`Cx::system_reduced_transparency()` (`SRC/runtime/cx.rs:750`) must gate decorative blur/materials.

**Lightbox verdict.** A frosted caption bar or bottom thumbnail strip = `El::backdrop_blur(σ).fill(white.alpha(.45))` over the image content (works headless, deterministic). A frosted whole lightbox over the desktop is only possible with a transparent window + `WindowBackdrop`/`system_material`, and degrades to a tint on macOS/web — do not design around it. `rune-fx`'s `Fx::lens` with `effect_backdrop(true)` is the Liquid-Glass route (DOC:4026–4029).

# Accessibility, focus, keyboard (DOC:4065–4122)

AccessKit (UIA/NSAccessibility/AT-SPI) + the same tree for automation; free until a client asks; rebuilt only when something the tree shows changed (DOC:4073–4076). Defaults come from what the element already is: role (`El::role`), label (`El::label`, else text), key as automation id, focus, `level`, `expanded`, `focus_selected`, scroll viewport offsets, **modal dialogs (background leaves the tree)**, secure text. Builders: `description`, `role_description`, `a11y_value`, `range_value/step`, `checked`, `disabled`/`aria_disabled`, `read_only`, `invalid`, `required`, `multiselectable`, `has_popup`, `orientation`, `auto_complete`, `current`, `controls`, `owns`, `sorted`, `a11y_hidden`, `live_region`, `position_in_set`, `shortcut_hint`, `active_descendant` (DOC:4085–4095). Actions: `El::on_a11y_action(|s, key, action, tx| ..)` for composite containers; `Runtime::accessibility_action(key, action, data)` in tests.

Web mirror: DOM landmarks/roles, `aria-disabled`, range attributes, HTML `dir` (`rtl`/`ltr`) and `lang`, `aria-activedescendant` (DOC:4112–4116). `dir` is set per element with `El::dir(Direction)` (`SRC/el/direction.rs:30`) — the only RTL lever, and it is logical (`text-align: start/end`), not a mirrored transform.

**Lightbox verdict.** `col().role("dialog").label("Image 4 of 12").modal(true, |s| s.open = false)` gives dialog semantics, focus trap, inert background and Escape; counter/caption are plain text with `aria-live` via `live_region(LiveRegion::Polite)`. Thumbnails should be a `"tablist"`/`"listbox"` with `position_in_set(i+1)` and `focus_selected`. Arrow keys are not automatic: `El::on_key`/`AppSpec::on_key` + `El::modal` (modal handles Tab and Escape only). There is **no** roving-focus/index helper or `aria-keyshortcuts` beyond `shortcut_hint`.

# Headless tooling and testing (DOC:4252–4526)

Debug builds always accept flags; release needs `features=["tooling"]` (DOC:4254).

```
$S --snap out.png [--scene light] [--at 0.4] [--settle] [--size 620x520] [--scale 2] [--theme dark]
$S --script s.json --frames 30 --start 0.1 --out frames/
$S --script s.json --video demo.mp4 [--fps 60] [--duration 3|auto]
$S --tree tree.json [--at T] [--settle]
$S --trace run.jsonl
$S --native --trace run.jsonl --frames 240
```

Script events (DOC:4298–4338) matter directly for a lightbox: `move`, `down`, `up`, `tap`, `double-click` (`hold`, `gap`), `drag` (`dx`,`dy`,`dur`) at `x,y` or `key`/key path; `{"type":"wheel","dx":0,"dy":-40,"phase":"began"|"moved"|"ended","precise":true}`; `{"type":"magnify","delta":0.1}`, `{"type":"rotate","degrees":15}`, `{"type":"smart-magnify"}`; `{"type":"key","name":"Enter","cmd":true}` and `{"type":"type","text":"hi"}`; `key-up`; `resize`. Keycaps/`--pointer`/`--desktop` compose recordings.

`rune::tooling::headless_run()` is `Some` from `init` in a headless run and gives events, `scale()`, `fps()`, `size()`, `start()`, `frames()`, `mark(name)`, `script_end()` (DOC:4396–4409).

Direct runtime testing (DOC:4467–4526):

```rust
let mut rt = App::new(spec).headless_runtime((800.0, 500.0), Env::new(false, 1.0));
rt.frame(0.0);
let (x, y) = rt.find("search").unwrap();
rt.pointer_down(x, y); rt.pointer_up(x, y); rt.frame(0.0);
rt.key(KeyEvent { key: Key::Enter, mods: Mods::default() }); rt.frame(0.0);
```

`App::headless_runtime(size, env)` (`SRC/playground/testing.rs:13`) wires init/view/fonts/poll/on_key/setup and never runs `on_ready`. Input: `pointer_move/down/up`, `secondary_*`, `wheel_xy`, `wheel_event`, `magnify_event`, `rotate_event`, `smart_magnify`, `wheel_began/ended`, `fling_xy`, `touch`, `key`, `paste`, `ime` (`SRC/runtime/input/api.rs:21–285`). Step with `rt.frame(dt)` — `0.0` commits, `1.0/60.0` advances springs; `dt` is the *only* animation clock. Inspect `rt.state`, `rt.elements()`, `rt.presented(key)`, `presented_focus_key()`, `rt.element_at*`, `rt.accessibility_json()/accessibility_tree()`, `rt.popup_menu()`/`resolve_popup`.

`--tree` rows carry `opacity`, `layerOpacity`, `scale`, `blur`, `backdropBlur`, `radius`, `moving`, `exiting` (DOC:4271–4273; `ElementInfo` at `SRC/runtime/elements.rs:22`); `--trace` is motion-trace JSONL with `cm`/`c`/`cg` scalar channels; `scripts/trace-quality.py` scores it.

**Motion gate** (DOC:4436–4439; `SRC/motion_gate/mod.rs:190–253`): `Run::new(rt, hz)`, `.idle(secs)`, `.step()`, `.play(secs)`, `.act("tap", |rt| …)`, `.finish() -> Vec<Finding>`; fails on pops, jumps, overshoot, flicker, never-settles unless allowlisted. This is the right test for a morph open/close and pull-to-dismiss spring.

# Playground and live editing (DOC:4528–4844)

`App::playground(Playground::new().page/trigger/side/story(...))`, ⌘⇧D in debug. Headless story testing (DOC:4653–4673):

```rust
let mut rt = App::new(spec).playground(playground()).headless_runtime((800.0, 500.0), Env::new(false, 1.0));
rt.open_playground("Lightbox/Open", Some("Large"));
for _ in 0..36 { rt.frame(1.0 / 60.0); }
rt.playground_trigger('f');
let label = rt.playground_element("upload").and_then(|e| e.text);
```

`Play::after(secs, step)` runs on the logical clock (deterministic replay), `Play::press(Key)` sends a real key through focus, `play.clear()`, `Story::variant`, `Story::overlay` (draws an overlay's view inside a dashed frame so it shows headless), `Stage::{Fill,Scroll}`, `--snap --playground`, `--crop KEY`. Slack spot: a scene gets a fresh state each open; a story keeps state until the playground closes.

Live editing: `scripts/rune-dev`/`scripts/rune-hot`, `hot` feature, function-body patches only; scroll offsets, state and **spring tracks stay in the runtime** (DOC:4709–4710), which is ideal for tuning a morph. `--hot-control` JSON accepts `{"tap":"login"}`, `{"scroll":[800,400,180]}`, `{"pause":true}`, `{"step":0.05}` — pause/step lets you inspect mid-transition frames (DOC:4828–4840). Media streaming / GPU work is not the point here.

# Web and platform notes in range

- Web: `AppHandle::overlay` returns a disconnected handle (`SRC/app/requests.rs:463–469`); `RendererKind::Cpu` is ignored on web (DOC:3521); `WindowBackdrop` is always `None` (DOC:4002); backdrop blur asks the canvas for `COPY_SRC` and works (DOC:4058); accessibility DOM mirror incl. `dir`/`lang` (DOC:4112); video unsupported (DOC:3310); `AudioOutput::open` is `Unsupported` on wasm, `open_silent` works (DOC:3465–3468).
- Windows: `--cpu` layered overlays pace with `PollPace` (~4–5% cadence drift at 165 Hz), and non-90° `El::rotate`, `El::blur`, `NativeSurface`, nested `backdrop_blur` require GPU (DOC:3524–3535). **This forbids a CPU-rendered rotated/zoomed image path on Windows.**
- Measured (DOC:4846–4856): mean 0.13 ms frame CPU, p95 0.29 ms, 174 instances, 10.9 MB binary, ~11 ms GPU init. Cheap enough that a lightbox's motion budget is GPU-bound, not CPU.

# What this range does not give the lightbox

- **No matched-geometry / morph in this range.** DOC:3578–3706 gives compositor slots and `Runtime::presented`, but the actual shared-element primitives live elsewhere: `El::matched(id)` (`SRC/el/motion.rs:311`), `matched_motion`, `matched_crop()`, `matched_in_place()`, and `examples/matched` implements exactly the thumbnail→full-screen zoom with Esc to return. Build the open/close on that, not on the compositor.
- **No scroll paging/snap.** `ScrollSpec` has one field, `stick_bottom` (`SRC/el/scroll.rs:375`); there is no `scroll-snap`, no page-width paging, no `scrollToIndex` animation exposed here (`Tx::scroll_into_view` exists but reveals rows, not snap points). Workaround: one horizontal `el().scroll_xy()` with each slide `w_full()`-sized, or drive `live_offset` from `on_drag` + `on_wheel`/`on_magnify` with your own spring and snap in `El::on_drag`'s `Phase::Up` using drag velocity — you own the physics.
- **No pinch state machine, no zoom/pan primitive.** Only the events (`MagnifyEvent { delta, x, y, phase, wheel }`, `SRC/input/canvas_input.rs:83`; `RotateEvent`) and the transforms (`El::live_scale`, `El::live_offset`, `El::origin(x,y)`, `SRC/el/visuals/motion.rs:61`). Clamp zoom, anchor at `origin` relative to the pointer, and call `Tx::live_only()` in handlers so a pan doesn't rebuild the view.
- **No gesture arbitration between horizontal swipe and vertical pull-to-dismiss** beyond `on_drag` phase + `El::hit`. Decide on the first delta sign yourself.
- **Overlays cannot be snapshot-tested**, and have their own state type; `Story::overlay` is the only headless rendering of an overlay view.
- **No image-fade-in / decode placeholder helpers here** and no `<img>` src loading — pixels come from `rune-image`'s cache (`ImageCache`/`Pixels`), which is outside this range.
- **`--tree`/`take_pointer` are the only introspection; there is no live inspector socket** (DOC:4864).