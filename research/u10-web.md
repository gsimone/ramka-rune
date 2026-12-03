# Rune web target — verified reference

**Path note:** the checkout is at `/Users/gsimone/Projects/00.Anomaly/rune` (branch `dev`), not `…/ramka-rune/reference/rune` (that folder holds the React `ramka` repo). All citations below are under `/Users/gsimone/Projects/00.Anomaly/rune`.

## 1. What the target is

One canvas (`[data-rune-canvas]`), WebGPU by default, WebGL2 with the opt-in `webgl` feature; the runtime stays on the browser main thread, requests frames only while work is pending (`WEB.md:1-7`).

```rust,ignore
// examples/web-hello/src/lib.rs:96-126 (abridged)
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen(start))]
pub fn start() {
    let app = rune::App::new(AppSpec::new("Messages", (390.0, 760.0), State::default, view));
    app.run();
}
```

`App::run()` on wasm32 forwards to `try_run()` and panics on failure; use `try_run()` (`-> Result<(), String>`) if you want to report the error yourself (`crates/rune/src/app/run.rs:43-68`). `web-showcase` does exactly this and logs through `console.error` (`examples/web-showcase/src/lib.rs:150-167`).

## 2. Crate layout: one crate, both targets

```toml
# examples/web-hello/Cargo.toml:7-14 (identical in web-showcase, fetch)
[lib]
crate-type = ["cdylib", "rlib"]

[dependencies]
rune = { workspace = true, default-features = true }

[target.'cfg(target_arch = "wasm32")'.dependencies]
wasm-bindgen = { workspace = true }
```

`src/main.rs` is a 3-line native binary calling `start()` (`examples/web-hello/src/main.rs:3`), so `cargo run -p web-hello` still works on desktop. wasm-only extra deps (`js-sys`, `web-sys`, `wasm-bindgen-futures`) go under the same `cfg(target_arch = "wasm32")` table (`examples/fetch/Cargo.toml:13-16`).

Rules for a dual-target crate (`WEB.md:70-95`):
- `[lib] crate-type` must include `cdylib`; `web-build.sh` picks the single cdylib, else the single binary, or `--example NAME`.
- Do **not** enable Rune's `hot` or `native-file-dialog` features (desktop-only); keep native fs/process/thread deps behind `cfg`.
- Use `rune::time::Instant` for deadlines (it is `std::time::Instant` natively).
- Rune's own defaults (`metal-backend`, `dbus`, `ogg-audio`, `wayland-csd-title`) are target-gated and compile fine for wasm; `cargo check-wasm` proves it (`crates/rune/Cargo.toml:9-16`, `.cargo/config.toml` aliases).
- Apps outside the Rune repo must pin `rune` plus every `[patch.crates-io]` entry at the same `rev` (`crates/rune/README.md:4131-4160`).

## 3. Build and serve — exact commands

Prereqs: `wasm32-unknown-unknown`, Python ≥ 3.11 (the script uses `tomllib`), `wasm-bindgen-cli` **exactly** the version in your `Cargo.lock` (0.2.129 at this rev), and `wasm-opt` only for `--opt` (`WEB.md:11-16`, `scripts/web-build.sh:99-103`).

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.129 --locked
scripts/web-build.sh web-hello --out target/web      # from the app's workspace (or path/to/rune/scripts/web-build.sh PKG)
python3 -m http.server 8000 -d target/web            # open http://localhost:8000
```

```
usage: web-build.sh PACKAGE [--example NAME] [--out DIR] [--opt] [--dev] [--watch] [--no-html] [--names]
```

Behaviour that matters (`scripts/web-build.sh`):
- `PACKAGE` must be a **workspace member** of the Cargo workspace you run it in; `--out` (default `target/web`) is relative to the CWD (`:48-63`).
- Uses the toolchain's own `cargo` (`rustup which cargo`) and pins `RUSTUP_TOOLCHAIN`; override with `CARGO` (`:27-34`). It refuses to finish if the `.wasm` isn't in the local target dir.
- Release build: `opt-level=s`, thin LTO, `codegen-units=1`, `strip=debuginfo`, plus `--remap-path-prefix` so home paths don't leak (`:86-93`). Override with `CARGO_PROFILE_RELEASE_LTO` etc.
- `--dev`: `web-dev` profile in a separate target dir (deps at opt1, package unoptimized); ~2 s edit rebuild vs ~12 s release (`:64-83`, `WEB.md:41-45`).
- `--watch`: polling rebuild + writes `reload.js` (polls `.stamp`) and cache-busts `app.js`/`app_bg.wasm`; each build stages into `.next/` then renames, so a mid-build page never mixes builds (`:245-303`, `WEB.md:47-60`).
- Prints raw + gzip wasm size (`:304`).
- `--opt` runs `wasm-opt -Oz --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-reference-types --enable-exception-handling` (`:262-268`).
- `--names` keeps the wasm name section (panics/profile show Rust names); release drops it, `--dev` keeps it (`:257-260`).
- Luau apps: set `WASI_SDK_PATH` to an unpacked WASI SDK ≥33 (`:35-47`, `WEB.md:97-111`).

**Output/serving contract** (`WEB.md:19-26`): the whole output folder is the site, including `snippets/` (wasm-bindgen emits `inline_js` modules there — e.g. `web-hello/src/lib.rs:81-94`, `image_proof.rs:6-28`). Serve `.wasm` as `application/wasm`; no app server, no COOP/COEP, no SharedArrayBuffer. HTTPS is needed off-`localhost` (WebGPU is gated to secure contexts). The script also copies `Inter-{Regular,Medium,SemiBold}.ttf` next to `app.js` so the post-first-frame font upgrade works (`:138-243`, `WEB.md:288-297`).

Generated `index.html` (`:113-135`): `viewport-fit=cover`, `user-scalable=no`, `touch-action:none`, `overscroll-behavior:none`, ESM `<script type="module">` doing `import init from './app.js'; await init();`. It is only written if missing or still carries `<!-- generated by rune web-build.sh … -->`; delete that line to keep your own page; `--no-html` never writes it (`WEB.md:62-68`).

## 4. Mounting modes (the page side)

```rust,ignore
// default: Rune appends its own canvas, covers the viewport, locks body scroll
// inline in an article, as tall as its content, page keeps scrolling:
App::new(spec).canvas_id("chart").fit_content_height().try_run()?;   // WEB.md:118-122
// full screen in a SPA route that owns the <canvas>:
App::new(spec).canvas_id("route-canvas").full_viewport().try_run()?;
```

Signatures: `canvas_id(impl Into<String>)` (`crates/rune/src/app/web.rs:85`), `full_viewport()` (`:95`), `web_document()` (`:109`), `fit_content_height()` (`crates/rune/src/app/options.rs:129`). `web_document()` implies `fit_content_height()` and gives the browser real document scrolling, a DOM mirror above the canvas, real `<a href>`s and anchor/find-in-page (`WEB.md:170-202`).

Element contract (`crates/rune/src/platform/web.rs:488-540`): the page must contain `<canvas id="…">` before `start()` runs — a missing element or a non-canvas logs `canvas #id not found` / `element #id is not a <canvas>` and ends the app. Rune sets `data-rune-canvas`, adds `tabindex="0"` if the page didn't set one (full-window), and for `web_document` sets `tabindex="-1"` plus its own absolute-positioned CSS. An inline canvas is styled to `display:block; width:100%;` and gets its height from CSS if present, else `AppSpec::size.1`; with `fit_content_height` no height is forced and `touch-action` becomes `pan-y` instead of `none` (`crates/rune/src/platform/web/platform.js:782-795`).

`Cx::safe_area()` is the CSS `env(safe-area-inset-*)` on web and `[0,0,0,0]` for embedded canvases / native (`crates/rune/src/runtime/cx.rs:125-132`, `platform.js:606-643`). Apply it inside a full-canvas fill, as `web-hello` does (`examples/web-hello/src/lib.rs:53,73`).

Lifecycle: one app per page at a time; `AppHandle::quit()` unmounts (loop stops, GPU device destroyed, listeners removed, body/title restored); a canvas Rune created is removed, a page-supplied canvas is left with its attributes restored; a second app started during quit mounts after (`WEB.md:113-140`). `AppHandle::update` / `update_if(|s, tx| bool)` are the web-safe way to land async results (`crates/rune/src/app/handle.rs:135-149`).

GPU lifecycle (`WEB.md:142-163`, `crates/rune/src/app/web.rs:9-59,176`): full-window apps start on a CPU 2D canvas (`CpuFirst::Auto`) and hand over to WebGPU/WebGL2. `App::cpu_first(CpuFirst::Only|Off)`, plus `globalThis.RUNE_CPU_FIRST="0"|"only"|"auto"` to override without rebuilding. On permanent failure Rune calls `App::on_gpu_fallback(|&GpuFallback| …)` and dispatches a bubbling `runegpufallback` `CustomEvent` (`detail:{stage,reason}`) on the canvas — the documented way to swap to a WebGL2 bundle. Tests/automation must select `canvas[data-rune-canvas]`, not `canvas` (`WEB.md:165-168`).

## 5. Assets and images on web

- `ImageCache::file(path, size_pt, scale)` reads from disk on native and **fetches `path` as a URL relative to the page** on wasm, so one call serves both builds (`crates/rune-image/src/cache.rs:169-187`). `ImageCache::url(url, size_pt, scale)` fetches + decodes in the browser; `fetchBytes` resolves against `document.baseURI` (`crates/rune-image/src/from_url.rs:39-63`, `crates/rune-image/src/from_url.js:1-8`).
- `web-build.sh` does **not** copy your `assets/`; the host must serve them at the same relative path as `index.html`. That is the one deployment gotcha for a lightbox with bundled images.
- The browser decodes (PNG/APNG, JPEG, GIF, WebP, BMP, ICO, AVIF stills, JXL) with its own codecs off-thread; animated GIF/WebP/APNG animate via WebCodecs `ImageDecoder` where available (Chrome/Edge/Firefox), first frame elsewhere (Safari). SVG rasterizes with Rune's renderer at the size asked. >8192 px/side refused; failed request or CORS-less cross-origin → `Image::error` (`WEB.md:225-258`).
- `ImageCache::url_set(&[(url,w)], …)` behaves like `srcset` (`from_url.rs:65-85`).
- Cross-origin images without CORS: `El::web_image(url)` / `El::web_image_fit(url, fit)` (`crates/rune/src/web_image.rs:107-128`) sync a display-only `<img>` layer (`[data-rune-web-images]`, `pointer-events:none`). It sits **above** the canvas, so canvas popovers/shaders cannot composite over it — wrong choice for a lightbox's zoomed hero; use `ImageCache::url` + `El::pixels` (`WEB.md:260-268`).
- Cache setup pattern (with waker so late decodes redraw):

```rust,ignore
// examples/web-hello/src/image_proof.rs:61-79
spec.setup = Some(|s, waker| {
    let cache = s.cache.insert(ImageCache::new(waker));
    s.images = vec![("jpeg", cache.load(&BYTES[..]))];
});
// then El::pixels(image.pixels()), and read image.size()/intrinsic_size()/error()
```

`Image::pixels() -> &Pixels`, `size() -> Option<[u32;2]>`, `intrinsic_size() -> Option<[f32;2]>`, `error() -> Option<&ImageError>` (`crates/rune-image/src/image.rs:39-106`).

Fonts: embedded Inter subset (Latin/Greek/Cyrillic) + IBM Plex Mono, then the full faces fetched from beside `app.js`; `App::font_url("fonts/brand.ttf")` fetches before the first frame (TrueType/OpenType, **not WOFF2**), `font_url_later` after it; no system-font discovery (`WEB.md:276-297`, `crates/rune/src/app/web.rs:115-143`).

HTTP: Rune ships no client. On web use `fetch` via `web-sys` + `wasm_bindgen_futures::spawn_local` and land the result with `AppHandle::update`/`update_if`, sequence-numbered so stale responses are dropped (`WEB.md:379-413`, full example `examples/fetch/src/lib.rs:37-75`). JSPI (`#[wasm_bindgen(jspi)]` + `rune::task::start_runners()`) shares `Latest`/`task::spawn` code but only works in Chromium 137+ (`WEB.md:415-439`) — avoid it in a library that must run in Safari.

## 6. Input differences on web

**Pointer/touch.** Winit's web backend supplies pointer events; Rune forwards non-touch `pointercancel`/`lostpointercapture` itself, and `preventDefault`s `pointerdown`/`mousedown` on the canvas so taps don't steal DOM focus from the hidden field (`crates/rune/src/platform/web/bridge.js:836-856`). Continuous pointer motion, pointer-lock motion and wheel coalesce to one call per rAF (`WEB.md:324`). `El::pointer_lock` uses the real Pointer Lock API with `unadjustedMovement` upgrade and clean refusal handling (`WEB.md:326-337`).

**Wheel** (`El::on_wheel`, `WheelEvent` at `crates/rune/src/input/canvas_input.rs:20-46`): `dx,dy,x,y,mods,phase,momentum,precise,notch,touch`. Return `true` to take the delta and own the rest of the gesture including momentum. On web:
- A non-`fit_height` canvas installs a non-passive `wheel` listener and `preventDefault`s, so wheel over it never scrolls the page (`bridge.js:886-910`).
- A `fit_content_height` canvas gets a **passive** listener: vertical wheel/touch pans scroll the page; only horizontal strips are handled by Rune (`bridge.js:932-936`, `crates/rune/src/input/host_events.rs:449-453`).
- `WheelEvent::DOM_DELTA_PAGE` (which winit drops) is forwarded and converted with Chromium's 0.875-page rule (`host_events.rs:404-415`, `bridge.js:889-905`).

**Pinch** (`El::on_magnify`, `MagnifyEvent{delta,x,y,phase,wheel}` at `canvas_input.rs:80-115,298`):
- macOS trackpads and **touchscreens** deliver phased `Began/Moved/Ended` pinches (touch: 16 pt span slop, 16 pt minimum span, first finger's pending press cancelled).
- On the web a trackpad pinch arrives as **Ctrl+wheel** → `on_magnify` with `wheel:true` (`delta = 1.2^ticks - 1` per notch, or `dy/200`), but only when some handler under the pointer accepts it; otherwise the browser zooms (`host_events.rs:436-456`, `bridge.js:906-930`).
- Safari/WebKit `gesturestart/change/end` is claimed only when a Rune `on_magnify`/`on_rotate` is under the point — and **never** in `web_document` or `fit_height` mode, which always leave browser pinch-zoom alone (`host_events.rs:417-429`, `bridge.js:911-930`).
- Two-finger midpoint pan also reaches `on_wheel` with `touch:true, precise:true`, emitted before `on_magnify` so pan+zoom stay pinned (`canvas_input.rs:214-219`).
- `.on_smart_magnify` (two-finger double tap) is **macOS native only** (`crates/rune/README.md:596-600`). For double-click/double-tap zoom use `El::on_double_press` / `on_double_press_tx`, which runs off the shared press path with `double_click_interval` and also fires for touch taps (`crates/rune/src/el/handlers.rs:68-72`, `crates/rune/src/runtime/input/pointer/press.rs:145-147,324`).

**Keyboard.** A full-window canvas is focused (`tabindex=0`) and Rune routes keys itself; a page canvas is `tabindex=-1` and Tab walks the DOM mirror's links/buttons (`bridge.js:3023-3031`, `WEB.md:194-200`). Browser-reserved chords are deliberately left to the browser: `F5`, `F12`, Browser Back/Forward, and `mod + r/l/t/w/n/f/g/=/+/-/0` and devtools chords — unless a Rune handler consumes them synchronously (`bridge.js:91-124`). So ⌘W/⌘R/⌘T/⌘L/⌘F/⌘± can't be bound; Escape, arrows, Space, ↵, Tab, ⌘C (in fields), and ⌘-letters not in that list do reach Rune. `Mods::cmd` is ⌘ on macOS and Ctrl elsewhere; `tx.key_base()` is derived from `KeyboardEvent.key` on web; `physical_key()` is `None` on web (`crates/rune/README.md:390-420`). A focused hidden `<textarea>`/`<input>`/password proxy carries text editing, IME composition and paste; leaving a field returns focus to the canvas (`WEB.md:299-324`). Focus trap and Escape come from `El::modal(click_outside, close)`, which works on web — proven by `?popup-modal-proof` (`examples/web-hello/src/popup_modal_proof.rs:47-105`). RTL: `Cx::locale()`, `Cx::system_languages()`, `El::dir(Direction::Rtl)`, `rune::text::set_language` and logical `Align::Start/End`, mirrored into `[data-rune-a11y] dir`/`lang`; `?rtl-proof` exercises it (`examples/web-hello/src/rtl_proof.rs:1-40`, `WEB.md:190-193`).

Other web APIs you'll want: `Cx::system_dark()` (live `prefers-color-scheme`), `system_reduced_motion`, `system_text_scale`, `system_increased_contrast`, `hover_none` (`crates/rune/src/runtime/cx.rs:291-293,743-763,722`); `Tx::copy`/`Tx::request_paste` (must be called from an input handler), `rune::web::open_url` / `Tx::open_url_same_tab` + `App::same_tab_router` (`WEB.md:339-367`).

## 7. Static first frame (optional, high value for a lightbox page)

`--html out.html` lays out without a GPU, lets entrance motion land, and writes HTML/CSS with the same tags as the a11y mirror; `--html-widths 360,640,1000` folds widths into `@media (min-width: …)`; `--html-template` fills `<!-- rune:css -->` and `<!-- rune:body -->`. When the first Rune frame appears it removes `[data-rune-static]` and dispatches a bubbling `runepresent` event. Images exported as `<img>` only when they came from `ImageCache::url`/`file`; grid layout and shader effects are not exported (`WEB.md:204-223`, `crates/rune/src/tooling/args.rs:72-77,414-416`).

## 8. What web can't do (and the workaround)

- **No overlays, extra windows, native menus, drag-out, native audio/video, hot patching**; window requests warn and Show/Open are ignored (`WEB.md:441-450`). → Lightbox must be an in-app `El::modal` layer, not a popup window.
- **One app per page** (`WEB.md:134`). → Mount/unmount with `AppHandle::quit` per route, or keep one app and drive it with state.
- **Full-screen requests are unsupported** (`Tx::set_full_screen` has no web backend — nothing in `crates/rune/src/platform/web/` mentions fullscreen). → Use a full-viewport canvas (`full_viewport`/default) for the lightbox instead of the Fullscreen API.
- **`on_smart_magnify` is macOS-only**; **`El::open_path`/`reveal_path`, credentials, `clipboard::revision` are unsupported on web** (`WEB.md:358`, `crates/rune/README.md:2809-2815`).
- **No system fonts**, only the embedded Inter subset until the full faces are fetched; WOFF2 fonts can't be passed to `App::font_url` (`WEB.md:276-282`).
- **Wheel zoom inside a `fit_content_height` canvas is awkward**: vertical wheel is passive and scrolls the page on purpose. → For a wheel-zoom lightbox either run the app with a canvas that has its own CSS height / `full_viewport`, or CSS-override `touch-action:none` on the canvas element yourself; the non-fit path already `preventDefault`s wheel and claims Ctrl+wheel pinch (`bridge.js:886-910`).
- **Cross-origin images without CORS** cannot be read for GPU drawing; `El::web_image` shows them but always above the canvas, so zoom/overlay effects on top are impossible (`WEB.md:260-268`).
- **Trackpad pinch in `web_document` mode is always the browser's zoom**; do zoom via `Ctrl+wheel`-only handling or explicit controls there (`host_events.rs:421-448`).
- **`panic!` on wasm** prints offsets in release builds (name section stripped); use `--names` when profiling (`WEB.md:22-24`).
- **Release/CI verification is Playwright-based**: `node scripts/web-smoke.mjs target/web target/web-proof` (needs Playwright Chromium; `PLAYWRIGHT_MODULE`, `CHROMIUM_PATH`, `WEB_ENGINE=webkit`). Assert on `canvas[data-rune-canvas]` (`WEB.md:455-476`). Wasm compile gates: `cargo check-wasm`, `cargo check-webgl`, `scripts/check-local.sh --wasm` (`.cargo/config.toml` aliases, `AGENTS.md`).

## 9. Minimal correct lightbox skeleton on web

```rust,ignore
// Cargo.toml: [lib] crate-type = ["cdylib","rlib"]; rune(default-features, + webgl if you need WebGL2);
// [target.'cfg(target_arch = "wasm32")'.dependencies] wasm-bindgen = "0.2"

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let mut stage = el().key("stage").w_full().h_full().fill(Color::BLACK)
        .on_wheel(|s: &mut State, e: WheelEvent, tx| {           // pan/zoom; takes the gesture
            if e.touch { s.pan(e.dx, e.dy) } else { s.zoom_by(e.dy) }
            tx.live_only(); true
        })
        .on_magnify(|s: &mut State, e: MagnifyEvent, tx| {        // pinch on touch + Ctrl+wheel
            s.zoom_at(1.0 + e.delta, [e.x, e.y]); tx.live_only(); true
        })
        .on_double_press(|s: &mut State| s.toggle_zoom())         // double-click / double-tap
        .on_drag(|s: &mut State, d: &mut Drag, tx| {              // pull-down-to-dismiss
            if d.phase == Phase::Up { s.dismiss_if_far(d) } else { s.track_pull(d) }
            tx.live_only();
        });
    stage = stage.child(el().key("slide").pixels(s.images[s.i].pixels()).absolute(0.0, s.pull_y));
    // modal layer: focus trap + Escape
    if s.open { stage = stage.child(overlay(s).modal(true, |s: &mut State| s.open = false)); }
    stage
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen(start))]
pub fn start() { rune::App::new(AppSpec::new("Lightbox", (390.0, 760.0), State::default, view))
    .canvas_id("rune-lightbox").full_viewport().try_run().ok(); }   // page: <canvas id="rune-lightbox">
```

Build with `scripts/web-build.sh <your-pkg>`, serve `target/web` (plus your `assets/`) over HTTPS or `localhost`, and locate the canvas in tests via `canvas[data-rune-canvas]`.