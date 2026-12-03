# Rune images: display, decode, fit, quality, memory, web

Everything lives in `crates/rune-image` (re-exported as `rune::image`, `rune::Image`, `rune::ImageCache`, `rune::Pixels`, `rune::SurfaceFit`, `rune::ImageFilter`, `rune::PixelsWrap`, `rune::Align`, `rune::ImageLimits` — `crates/rune/src/lib.rs:233-239`, `:397`). `rune` re-exports only what an app needs; the crate docs say so at `crates/rune-image/src/lib.rs:1-5`.

## 1. Sources — the whole `ImageCache` surface

One cache per app, constructed **once** with the `AppSpec::setup` waker (`AppSpec.setup: Option<fn(&mut S, Waker)>`, "Called once with a waker other threads use when new data arrives", `crates/rune/src/tooling.rs:32`; `Waker = Arc<dyn Fn() + Send + Sync>`, `crates/rune-core/src/lib.rs:55`).

```rust
use rune::{ImageCache, Waker};
// examples/web-hello/src/image_proof.rs:65-70
spec.setup = Some(|s: &mut State, waker: Waker| {
    let cache = s.cache.insert(ImageCache::new(waker));
    s.images = vec![
        ("jpeg", cache.load(&include_bytes!("../assets/proof.jpg")[..])),
        ("png",  cache.load(PNG)),
    ];
});
```

Signatures (all return `Image`, a cheap `Arc` handle, `crates/rune-image/src/image.rs:22-38`):

| call | signature | notes |
|---|---|---|
| `ImageCache::new` | `fn new(waker: Waker) -> ImageCache` | `cache.rs:38` (native), `:34` (wasm) |
| `load` | `fn load(&self, bytes: impl Into<Arc<[u8]>>) -> Image` | content-addressed by bytes (`cache.rs:59`) |
| `load_with_limits` | `fn load_with_limits(&self, bytes: impl Into<Arc<[u8]>>, limits: ImageLimits) -> Image` | `cache.rs:76` |
| `load_scaled` | `fn load_scaled(&self, bytes: impl Into<Arc<[u8]>>, size_pt: f32, scale: f32) -> Image` | keyed by `(bytes, max_px)`; `cache.rs:116` |
| `load_scaled_with_limits` | `... (bytes, size_pt, scale, limits)` | `cache.rs:128` |
| `svg` | `fn svg(&self, bytes: impl Into<Arc<[u8]>>, size_pt: f32, scale: f32) -> Image` | `cache.rs:152` |
| `load_mime` | `fn load_mime(&self, bytes, mime: &str, size_pt, scale) -> Image` | `image/svg+xml` → `svg`, else `load`; `cache.rs:164` |
| `file` | `fn file(&self, path: impl AsRef<Path>, size_pt: f32, scale: f32) -> Image` | read on worker; **on web the path is a URL relative to the page**; `cache.rs:174` |
| `url` | `fn url(&self, url: &str, size_pt: f32, scale: f32) -> Image` | `from_url.rs:55` |
| `url_set` | `fn url_set(&self, sources: &[(&str, u32)], size_pt, scale) -> Image` | HTML `srcset` selection; `from_url.rs:71` |
| `rgba` | `fn rgba(&self, width: u32, height: u32, bytes: impl Into<Arc<[u8]>>) -> Image` | straight-alpha sRGB RGBA8; `cache.rs:190` |
| `rgba_into` | `fn rgba_into(&self, target: &Pixels, w, h, bytes)` | mips into an existing `Pixels`, latest-wins; `cache.rs:225` |
| `app_icon` / `app_icon_scaled` | `(path, size_pt)` / `(path, size_pt, scale)` | `app_icon.rs:12`, `:28` |
| `themed_icon` | `(names: &[&str], theme: Option<&str>, size_pt, scale)` | Linux only; `freedesktop.rs:91` |

Notes that bite:

- `impl Into<Arc<[u8]>>` with `&[u8]` **copies** the bytes into a new `Arc`, then blake3-hashes them on every call. Calling `cache.load(include_bytes!(...))` inside `view` re-copies + re-hashes each frame. Keep handles in state, not calls in the build fn.
- Native has **no HTTP client**: `cache.url` accepts only a path or `file:` URL and otherwise errors "only web fetches URLs; on native fetch the bytes and call ImageCache::load" (`from_url.rs:422`, `:413-435`). Fetch yourself (`ureq`/`reqwest` on a `Latest` worker — see `examples/fetch/src/lib.rs:83-90`) then `cache.load(bytes)`.
- `ImageCache::new(Arc::new(|| {}))` is the no-op-waker form used by unit/doc tests (`crates/rune-image/src/image.rs:62`).

## 2. Async model, completion, placeholders

Decode/ICC/mip generation never run on the frame thread: a process-wide queue of up to 4 decoder tasks drains it (`crates/rune-image/src/decode.rs:39-42`, `:58-61`), shared by every `ImageCache` (each cache has its own entries map). The handle is published immediately; `Pixels` is filled before `decoded` is set, so a woken frame sees pixels *and* `size()` (`image.rs:149-162`).

Inspection API (`crates/rune-image/src/image.rs`):

```rust
pub fn pixels(&self) -> &Pixels                      // :39
pub fn id(&self) -> ImageId                          // :40  [u8;32] content hash
pub fn size(&self) -> Option<[u32; 2]>               // :41  mip 0 device px; None while pending/failed
pub fn intrinsic_size(&self) -> Option<[f32; 2]>     // :69  CSS-px dims (SVG document size; raster = mip 0)
pub fn decoded_bytes(&self) -> usize                 // :93  all mips + kept frames
pub fn is_animated(&self) -> bool                    // :102
pub fn is_ready(&self) -> bool                       // :105
pub fn error(&self) -> Option<&ImageError>           // :106
pub fn is_not_found(&self) -> bool                   // :124 distinct from corrupt
pub fn wait(&self) -> Result<[u32; 2], &ImageError>  // :132 fixture-only; on web returns Err if not decoded
pub fn to_rgba(&self) -> Option<(u32, u32, Vec<u8>)> // readback.rs:73
```

Placeholders — the mechanism is that **a pending image draws nothing** (`image.rs:21`), and the element keeps its box. Practical recipe for a lightbox slide:

```rust
// state holds the handle forever; no rebuild needed when it lands
let ready = slide.image.is_ready();
col().w_full().h_full().fill(tok::theme(dark).card)      // skeleton colour stands in
    .clip_rounded(12.0)
    .child(el().w_full().h_full().pixels_fit(slide.image.pixels(), SurfaceFit::Fit))
```

Because the cache's waker calls `AppHandle::wake` (`crates/rune/src/window/host.rs:792-797`) the window repaints and re-runs `poll` (`AppSpec.poll` is called at the start of every frame, `tooling.rs:38-50`); the already-built `El::pixels` starts drawing by itself. If you need a *different tree* before/after decode (`if img.is_ready()`), `poll` must return `true` once it flips, since only a rebuild re-evaluates the view. `rune-kit`'s Markdown does exactly this branch on `is_ready() && error().is_none()` and falls back to a broken-image glyph (`crates/rune-kit/src/markdown/image.rs:68-90`).

Reading one side from the image during layout uses `pixels.size()`, so an image element with only `w()` set has **height 0 until decode** and then settles without animating (`crates/rune/src/runtime/commit/flatten.rs:44-48`; README `:3158-3163`). For a lightbox always give both sides or `.aspect_ratio(r)`, so nothing jumps.

## 3. Drawing and object-fit

`crates/rune/src/el/visuals/image.rs`:

```rust
pub fn pixels(&self /*El*/, pixels: &Pixels) -> El                       // :11 stretches into the rect
pub fn pixels_fit(&self, pixels: &Pixels, fit: SurfaceFit) -> El         // :22
pub fn pixels_wrap(&self, pixels: &Pixels, rect: [f32;4], wrap: PixelsWrap) -> El // :53
pub fn pixels_tile(&self, pixels: &Pixels, tile: [f32;2]) -> El          // :82
pub fn pixels_tint(&self, color: Color) -> El                            // :105 alpha-mask tint
pub fn image_filter(&self, filter: ImageFilter) -> El                    // :123
pub fn surface_anchor(&self, horizontal: Align, vertical: Align) -> El   // :148
pub fn surface_unscaled(&self, on: bool) -> El                           // :168
```

- `SurfaceFit::Fit` = `object-fit: contain` (letterbox, centred on whole device pixels), `SurfaceFit::Fill` = `object-fit: cover` (crops the overflow) — `place.rs:13-17`, README `:3134-3139`. The crop is a UV window, not a copy: `pixels::fit_in` returns `(rect, window)` where window is `[x0,y0,x1,y1]` fractions (`crates/rune-image/src/pixels.rs:473-540`), fed to the shader as `uv` (`crates/rune/src/runtime/paint/content/shape.rs:120-139`). SwiftUI equivalence: `.aspectRatio(contentMode: .fit/.fill)` + `.clipped()`.
- `El::pixels` (no fit, `fit.is_none()`) **stretches** and ignores aspect ratio (`pixels.rs:481-483`).
- `surface_anchor(Align::Start, Align::Start)` chooses which edge `Fill` keeps / `Fit` pads (`image.rs:148-151`, `place.rs:83-89`). This is the only built-in "crop from the top" control.
- `surface_unscaled(true)` draws **one texel per device pixel**, ignoring fit: the box crops or leaves empty space (`image.rs:153-171`, `pixels.rs:509-517`). This is your crisp 1:1 / "100%" mode in a lightbox.
- `pixels_wrap(..., PixelsWrap::Extend|Repeat|Mirror)` places the image in an element-local rect and fills the rest (Skia tile modes) — useful for a blurred backdrop, not for cropping (`place.rs:53-64`).
- No `object-position` percentage: only `Align::{Start,Center,End}`.

## 4. Radius, clipping, cropping

The image instance inherits the node's paint radii (`el().radius(r)`): `rect`/`radii` are pushed with the image instance in `shape.rs:126-139`, and for `pixels_fit` the radius is clamped to the *letterboxed image's* half-min-side ("a letterboxed image rounds its own corners", `shape.rs:128-130`). So `el().size(300.0, 200.0).radius(16.0).pixels_fit(p, SurfaceFit::Fill)` gives a 16 pt rounded, cover-cropped thumbnail — the exact thumbnail-strip primitive.

For a viewport that crops a positioned image (custom crop rectangle, zoom pan), clip the **parent**, never the scaled child:

```rust
// crates/rune-kit/src/image_zoom/mod.rs:410-415 (adapted)
el().key("viewport").absolute(x, y).size(w, h).clip_rounded(12.0)   // or clip_corners([tl,tr,br,bl])
    .child(el().absolute(off_x, off_y).size(iw, ih).pixels_fit(img, SurfaceFit::Fill));
```

`El::clip_rounded(r)` clips element + descendants to the presented rounded rect (follows `corners`/`continuous_corners`); `El::clip_corners([f32;4])` sets per-corner radii; `El::clip_soft(fade)` / `clip_fade_linear(l,t,r,b)` are soft gradients, e.g. a zoomed image fading at the viewport edge (`crates/rune/src/el/visuals/paint.rs:379-407`, `:464-472`). Hit testing uses the **rectangular** clip bounds, not the rounded shape (`paint.rs:396-406`) — relevant for swipe/drag hit areas at corners.

`El::scale(k)`/`live_scale` also scale the element's own radius and clip, so for pinch-zoom prefer resizing the image element (as both kit zoom widgets do: `image_zoom/mod.rs:410`, `image_zoom/stage.rs:328`) and keep the clip on an unscaled parent.

## 5. Intrinsic size

- Raster: `Image::size()` = mip 0 dims in **device pixels**; `intrinsic_size()` = same as `[f32;2]`.
- SVG/SVGZ: `size()` is the raster (default 2× document size, capped 4096 px), `intrinsic_size()` is the document's CSS-px `width`/`height`/`viewBox` — HTML `naturalWidth`/`naturalHeight` (`image.rs:44-72`). Pass `intrinsic_size()` to your zoom math so 100% means 1 CSS px per image px.
- **Gotcha:** after `load_scaled`/`cache.svg`, `size()`/`intrinsic_size()` report the *downsampled* size (doc example: 16×8 SVG at 32 pt ×2 → `wait() == [64,32]`, `intrinsic_size() == [16.0,8.0]` because the SVG document size is preserved, `cache.rs:102-115`). For a raster thumbnail there is no preserved original: `load_scaled("photo.jpg", 200.0, 2.0)` reports 400 px, not the file's 6000 px. **Keep the source dimensions from your own metadata** (or `load` the full image) if the lightbox shows "fit %" of natural size — the kit widgets take `natural: [f32;2]` from the app for exactly this (`image_zoom/mod.rs:398-405`).
- During decode `size()` is `None` and layout ratio is 0; `el().aspect_ratio(w/h)` sets a ratio on any element and overrides the image's (`crates/rune/src/el/layout.rs:48`), `aspect_fit(ratio)` sizes the element to the largest box of that ratio in its parent (`layout.rs:66`, README `:3167-3177`).

## 6. Quality: mips, filtering, atlas

Static decodes build a full **area-filtered, linear-light, premultiplied-alpha mip chain down to 1×1** on the decoder workers (`crates/rune-image/src/mips.rs:219-281`, `:157-217`; sampling contract `lib.rs:101-102`). Per draw, `ImageAtlas` picks the smallest mip level whose dims still cover the drawn **device-pixel** size, and uploads only that level into a 1024² page (or an exact-size page for big images) — `crates/rune-image/src/pixels.rs:688-705`; README `:3063-3080`, `:3098-3101`. Consequences:

- Downscaling is high quality (box/area in linear light) and cheap at draw time; 4K photos in a 300 pt cell look right.
- **Upscaling past 100% is plain bilinear from mip 0** — a 4× pinch is soft. There is no mip *above* 0, no Lanczos, no anisotropy, no runtime re-decode at a bigger size. Workarounds: decode bigger (`cache.load` instead of `load_scaled`, or `url_set`/`srcset` picking a larger source), and use `surface_unscaled(true)` at exactly 1:1 for the crisp "100%" step.
- `ImageFilter::Nearest` forces mip 0 + point sampling (CSS `image-rendering: pixelated`) — wrong for photos, right for pixel art (`place.rs:30-39`, `image.rs:110-127`).
- Alpha is premultiplied in linear light; `El::pixels_tint` masks by alpha and writes `color` RGB, multiplying `color.a` with image alpha (`image.rs:86-108`).

## 7. Formats and feature flags

Native (`crates/rune-image/Cargo.toml`): `image` with `png, jpeg, gif, webp, bmp, ico` always linked; **AVIF stills only with the `avif` feature** (rav1d, off by default; animated AVIF rejected); SVG/SVGZ via resvg (default `svg` feature); PNG-backed ICNS; embedded RGB ICC (PNG `iCCP`, JPEG `APP2`, WebP `ICCP`, GIF, AVIF `colr`) converted to sRGB relative-colorimetric; EXIF orientation applied, so `size()` is upright (`cache.rs:42-58`, `decode.rs:337-350`). The `rune` crate exposes `png`, `svg`, `avif` features that forward (`crates/rune/Cargo.toml:77-84`; default = `png + svg`, **no avif**).

Not supported anywhere: TIFF, HEIC/HEIF, JPEG 2000, JPEG XL on native (web only via the browser), legacy ICNS codecs (pass your own RGBA), SVG text needing fonts (convert text to paths).

Web: the browser decodes PNG (APNG animates), JPEG, GIF, WebP, BMP, ICO, AVIF stills/sequences first frame, JPEG XL — i.e. Chrome's list, enforced identically in every browser by Rune's own header validation (`WEB.md:225-258`; `crates/rune-image/src/header.rs:1-10`). With the `png` feature on, PNG/APNG/ICNS still decode in Rust. Animated GIF/WebP/APNG use WebCodecs `ImageDecoder` where available, else first frame.

## 8. Web target

- `ImageCache::url` / `file` fetch via `fetch(new URL(url, document.baseURI))`, then the browser decodes off the main thread and the straight RGBA lands in the same mip path (`from_url.js:1-27`, `from_url.rs:200-265`). Mips are built in main-thread slices of ~32 K pixels with a task yield between slices, so no frame is blocked (`from_url.rs:120-194`).
- Cross-origin images without `Access-Control-Allow-Origin` fail (`Image::error`). Opt-in fallback: `El::web_image(url)` / `El::web_image_fit(url, SurfaceFit)` render an ordinary DOM `<img>` layer synchronised each frame (`web_image.rs:84-131`, `WEB.md:260-268`). Limits: that layer sits **above the canvas**, so no canvas-drawn overlays/popovers/tints composite over it, `pointer-events: none`, and it ignores `crossOrigin`.
- Web-only differences: `Image::wait()` cannot block (returns `Err`, `image.rs:133-140`); `app_icon`/`themed_icon` return errors (`image.rs:243-244`); `Pixels::with_rgba` returns `None` for mip-backed images; `--html` export writes URL/file-backed pixels as real `<img>` (`WEB.md:220-222`, `Pixels::source_url`, `crates/rune-image/src/pixels.rs:194`).
- Browser HTTP cache applies to the `fetch`; there is no Rune-level disk cache on either target.

## 9. Large images, memory, caching

Hard ceilings: `MAX_SIDE = 8192`, `MAX_PIXELS = 8192²`, `MAX_ALLOC = 256 MiB` decoded raster (`crates/rune-image/src/lib.rs:83-89`). An image with a side > 8192 is **refused, not downscaled** (`header.rs` on web; `image::Limits::max_image_width` + `budget.fits` natively, `decode.rs:333-346`). A 12000×9000 phone panorama simply errors. Workaround: pre-downscale before handoff, or serve a resized asset. `ImageLimits` can only tighten, never raise (`limits.rs:36-53`).

`load_scaled` does **not** decode at target size: it decodes the full raster, applies ICC/EXIF, then area-downsamples (`decode.rs:326-380`, `:258-270`). Peak memory during the decode is still the full source frame (a 40 MP JPEG ≈ 160 MB) × up to 4 concurrent decoders; only the retained mips are small. Thumbnail strips of huge originals therefore trade peak RAM for retained RAM — and `load_scaled` reports the downsampled `size()`, so the strip's handle is cheap (small mips) while the encoded bytes are dropped after decode (retained only for streamed animations).

Caching semantics (all verified in `crates/rune-image/src/cache.rs:296-330`):

- Content-addressed by blake3 over `(tag, bytes[, limits][, max_px])`; `(bytes, max_px)` for `load_scaled`, `(path, px)` for `file`, `(url, px)` for `url`.
- The entries map is `HashMap<ImageId, Weak<State>>`: results are shared **only while some clone of the `Image`/`Pixels` lives**; dead entries are pruned on the next request. There is **no eviction policy, no entry cap, no `clear()`** — dropping your handles is the eviction. `rune::Pixels` clones keep the decode alive.
- Same bytes loaded by two different `ImageCache`s decode twice (only the worker threads are shared).
- The GPU atlas independently bounds *unshown* cached slots to 16 pages / 64 MiB / 4096 slots, LRU (`pixels.rs:12-18`, README `:3075-3080`). Everything drawn this frame stays resident; big images get exact-size standalone pages.
- `Pixels` (streaming path) is a latest-wins slot; `set`/`replace` coalesce, same-size updates reuse the atlas slot with a row copy and **no mips**, so a downscaled streaming image aliases (`cache.rs:208-224`, README `:3059-3072`). Use `rgba_into` if a streaming producer needs prefiltered levels.

## 10. What Rune can't do (and the workaround)

1. **No HTTP on native.** `cache.url("https://…")` errors. Use `Latest` + your own client, then `cache.load(bytes)` (`from_url.rs:422`).
2. **No native AVIF by default.** Enable `rune/avif` (pulls rav1d); otherwise `Image::error`. Animated AVIF is first-frame only, everywhere.
3. **No source-dimension memory after `load_scaled`.** Keep natural size in app metadata (`natural` passed to `ImageZoom`/`Stage`, `crates/rune-kit/src/image_zoom/mod.rs:398`).
4. **Nothing above 8192 px per side, ever.** Pre-resize assets. No progressive/tiled/striped decode for giant images — a 100 MP file cannot be shown.
5. **No zoom-quality beyond mip 0.** No re-decode at higher density, no supersampled or tiled pyramid, no anisotropic filtering. Mitigate: pick the largest `srcset` source up front (`url_set`), keep a full-resolution `Image` for the lightbox (`load`, not `load_scaled`), and use `surface_unscaled(true)` for crisp 1:1.
6. **No `object-position` percentages, no focal point, no arbitrary source-rect crop.** Only `Align::{Start,Center,End}` (`surface_anchor`) for `Fill`, plus a clipping parent with an absolutely positioned oversized child for custom crops.
7. **`clip_rounded` hit testing is rectangular**; corner areas still take presses (`paint.rs:396-406`). Gate corner hit targets yourself if it matters.
8. **No image-level placeholder/blurhash/dominant-colour API.** Draw the parent's `fill` (a skeleton colour) or a tiny `load_scaled` thumbnail behind, and swap on `is_ready()`; a pending image contributes no pixels.
9. **Per-frame `cache.load` is expensive** (byte copy + blake3). Resolve handles in `setup`/`poll`/`on_ready` and stash them in state.
10. **`Image::wait` is not an app API** (fixtures only; always `Err` before decode on web). Drive UI from `is_ready`/`error` + `poll`.