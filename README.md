# ramka-rune

A Rust port of [ramka](https://github.com/arturbien/ramka), the React lightbox by **Artur Bień** (MIT) that runs
https://ramka.dev, onto the [Rune](https://github.com/anomalyco/rune) GPU UI framework. The goal is that every
interaction behaves exactly as ramka does in desktop Chrome: the open/close morph, carousel swipe, fling and wheel
snapping, zoom (double click/tap, Ctrl+wheel, pinch, buttons, keys), pan, pull to dismiss, thumbnails, keyboard
and focus. It runs natively and in the browser (WebGPU).

## Status

The demo is the ramka.dev homepage gallery, laid out at ramka.dev's page coordinates. It is measured against
recordings of ramka.dev driven by the same scripted input (`tools/live/`):

- **Comparator, strict gate** (55 scenarios; per-frame position, opacity and discrete-event tolerances; 3 runs per
  scenario on the web): headless 46 / 55, web 44 / 55 and 45 / 55 in two full runs (2026-12-05); 0 of 330 web runs redone, one row (Ctrl+wheel pinch) varies between them.
- **Acceptance suite**: 139 passed, 1 ignored (the specs' acceptance tests, several derived from ramka's e2e suite, on a headless harness).
- **Pixel gates** (24 asserted states, SSIM per region): chrome buttons, glyphs and focus rings 0.97–1.00 in
  both schemes; tooltip 0.95; caption 0.85–0.88 (glyph antialiasing); photos 0.70–0.89 (ramka.dev serves
  re-encoded photos).

[`docs/FIDELITY-REPORT.md`](docs/FIDELITY-REPORT.md) has every number and the exact list of what still differs
and why; [`docs/DEVIATIONS.md`](docs/DEVIATIONS.md) lists every accepted deviation.

## Run it

```sh
cargo run -p ramka-demo                       # native window (the ramka.dev homepage gallery)
scripts/web.sh                                # web build into target/web (needs wasm-bindgen-cli 0.2.129)
python3 -m http.server 8000 -d target/web     # open http://localhost:8000 in Chrome (WebGPU)
cargo run -p ramka --example minimal          # the example below
scripts/check.sh                              # fmt, clippy, all tests, native + wasm32 checks
```

Live comparison against ramka.dev (Playwright Chromium; see `tools/live/README.md`):

```sh
cd tools/live && npm install && npx playwright install chromium
node run-rune-web.mjs --set --repeat 3        # web lane: the Rune web build, same CDP input as the recordings
node compare.mjs --all --headless             # + headless lane; report in tools/live/report/
node pixels.mjs                               # pixel gates → tools/live/report/pixels/
```

## Use the library

Add `ramka` (this repository's `crates/ramka`) and `rune` to your app. The app owns a `LightboxState`, forwards
`poll`, and builds ramka's parts in its view; all behaviour lives in `ramka::core`. This is
`crates/ramka/examples/minimal.rs` (its test opens and closes the lightbox headless):

```rust,no_run
//! The smallest ramka lightbox: three tiles that open a carousel with ramka's morph, swipe/wheel/keyboard
//! navigation, zoom, pull-to-close and a Close button. `cargo run -p ramka --example minimal`
//!
//! The README's "Use the library" section shows this file up to its tests, verbatim (the `readme` test checks).
use ramka::core::{ItemId, LightboxConfig, RootConfig, Size, TriggerId};
use ramka::{Lb, LightboxState, parts};
use rune::{Color, Cx, El, Pixels, Tx, Waker};

const PHOTOS: usize = 3;

struct App {
    lb: LightboxState,
    photos: Vec<Pixels>,
}

fn id(i: usize) -> ItemId {
    ItemId::from(format!("photo-{i}"))
}

fn init() -> App {
    let cfg = LightboxConfig {
        root: RootConfig {
            item_ids: Some((0..PHOTOS).map(id).collect()),
            ..RootConfig::default()
        },
        ..LightboxConfig::default()
    };
    // Solid 4 × 3 placeholders; a real app loads images (e.g. `rune::ImageCache`).
    let photos = (0..PHOTOS)
        .map(|i| {
            let p = Pixels::new();
            p.set(4, 3, [80 * i as u8, 120, 200, 255].repeat(12));
            p
        })
        .collect();
    App {
        lb: LightboxState::new(cfg),
        photos,
    }
}

fn setup(s: &mut App, waker: Waker) {
    s.lb.set_waker(waker);
}

fn poll(s: &mut App, now: f64, tx: &mut Tx) -> bool {
    s.lb.poll(now, tx)
}

fn view(s: &App, cx: &mut Cx<App>) -> El {
    let lb = Lb::begin(&s.lb, |s: &mut App| &mut s.lb, cx);
    let mut tiles = rune::row().gap(8.0).pl(24.0).pt(24.0);
    for (i, photo) in s.photos.iter().enumerate() {
        tiles = tiles.child(
            parts::trigger(&lb, TriggerId(i as u64), id(i))
                .image(photo, Size::new(400.0, 300.0))
                .label(format!("Photo {}", i + 1))
                .build(cx)
                .size(160.0, 120.0),
        );
    }
    let mut root = rune::col().key("root").w_full().h_full().child(tiles);
    // The overlay exists only while the lightbox is mounted (open, or closing).
    if s.lb.is_mounted() {
        let slides = parts::slides(&lb)
            .slide(|i, _| {
                let media = parts::media(&lb, i).size(400.0, 300.0).image(&s.photos[i]);
                let zoom = parts::zoom(&lb, i).child(media.el());
                let item = parts::item(&lb, i).child(zoom.el());
                parts::slide(&lb, i).child(item.el()).el()
            })
            .build(cx)
            .absolute(0.0, 0.0)
            .w_full()
            .h_full();
        let close = parts::close(&lb)
            .child(rune::text("Close").color(Color::WHITE))
            .build(cx)
            .absolute(16.0, 16.0);
        let content = parts::content(&lb)
            .label("Photos")
            .child(slides)
            .child(close)
            .build(cx);
        let backdrop = parts::backdrop(&lb).fill(Color::BLACK).build(cx);
        root = root.child(parts::layer(&lb).child(backdrop).child(content).build(cx));
    }
    lb.finish(cx);
    root
}

fn main() {
    let spec = rune::AppSpec {
        setup: Some(setup),
        poll: Some(poll),
        ..rune::AppSpec::new("ramka minimal", (900.0, 600.0), init, view)
    };
    rune::App::new(spec).run();
}
```

The demo (`demo/src/gallery/`) shows the full skin: glass chrome, zoom capsule, thumbnail strip, caption, layout
toggle and dark mode.

## Layout

| Path | Crate | What |
|---|---|---|
| `crates/ramka-core` | `ramka-core` | Framework-free behaviour: line-for-line ports of ramka's TypeScript in `f64` with JS numeric semantics, plus Chrome's scroll, fling and input-timing emulations. No dependencies. |
| `crates/ramka` | `ramka` | Rune binding: parts, `LightboxState`, input adapters (native, web), morph flight. Re-exports the core as `ramka::core`. |
| `demo` | `ramka-demo` | The ramka.dev homepage (native window + web cdylib), its skin and the comparator's trace hook. |
| `tests/acceptance` | `ramka-acceptance` | Headless harness and acceptance suites. |
| `tools/live` | — | ramka.dev recorder, comparator (web + headless lanes), pixel gates, recordings. |
| `docs` | — | Specs, measurements, deviations, fidelity report. |

Toolchain: Rust 1.99.1 (`rust-toolchain.toml`); Rune pinned at `cbe95190fa10cd69a309ffa26fa9ed92f47721e7`. The
reference TypeScript checkout (`reference/ramka`, ramka commit `de54cacf`) is not part of the repository.

## License and attribution

MIT, Copyright (c) 2026 Gianmarco Simone (`LICENSE`). ramka-rune is a port of **ramka** by Artur Bień
(https://github.com/arturbien/ramka, MIT, Copyright (c) 2026 Artur Bień): `ramka-core` and `ramka` port its
TypeScript line for line, and the demo ports the ramka.dev homepage and ships its photographs. Icons are Lucide
(ISC). Full notices: [`NOTICE.md`](NOTICE.md).
