# ramka-rune

A Rust port of [ramka](https://github.com/arturbien/ramka) by **Artur Bień** (MIT) — the React lightbox behind
https://ramka.dev — onto the [Rune](https://github.com/anomalyco/rune) GPU UI framework. The goal is interaction
parity with ramka on desktop Chrome: same carousel, zoom, pinch, pull-to-dismiss, morph, keyboard and focus
behaviour, on native and on the web.

## Status

The lightbox runs end to end in the demo (the ramka.dev homepage gallery), natively and in the browser (WebGPU).

What works:

- **Open / close morph** (View Transition emulation: composited flight, root crossfade, close ghost), reduced-motion
  fade path, focus return with the right ring.
- **Carousel**: touch swipe/flick with Chrome's fling + snap-fling curves, wheel and trackpad scrolling with
  scroll-snap emulation, arrow keys, thumbnail strip with scroll coupling and scrub glide.
- **Zoom**: double click / double tap, Ctrl+wheel (Chrome's trackpad-pinch path) about the cursor, touch pinch
  (synthesised from Rune's magnify events), pan with release coast, zoom buttons and `+`/`-` keys.
- **Pull to dismiss**: touch pull with rubber-band, snap-back spring and velocity dismiss; wheel pull.
- **Chrome**: glass buttons, zoom capsule, layout toggle (snug ⇄ bleed with the 250 ms crossfade), tooltips,
  focus rings, caption placard, dark mode.
- **Keyboard and focus**: ramka's Tab order and wrap, Escape, Enter/Space activation, focus restore.

How close it is (2026-12-05): the strict comparator gate passes 45 / 55 and 43 / 55 scenarios on the web lane in two
full runs (median of 3 runs per scenario; 2 rows change verdict between them, one of them bimodal on ramka.dev itself)
and 46 / 55 headless; web and headless give the same verdict on 52 / 55 rows. The 139 acceptance tests run
with the shipped Chrome input-queue emulations. The demo page has ramka.dev's layout around the gallery, so tiles, page
scroll and morph flights are compared at the same coordinates (flights raw, each run's page geometry checked), and
inputs follow Chrome's timing (discrete input before the frame, ramka's JS touch/wheel paths after it, ramka.dev's
touch dispatch during pulls and double taps, one wheel dispatch cut-off for every wheel, the late first frame of a
plain open). `docs/FIDELITY-REPORT.md` has the per-scenario error table from the
live comparator (the port driven with the same scripted input as the recordings of ramka.dev), the pixel-similarity
scores and the exact list of what still fails and why. Every known difference is
listed in [`docs/DEVIATIONS.md`](docs/DEVIATIONS.md).

## Run it

```sh
cargo run -p ramka-demo                           # native window
scripts/web.sh                                    # web build into target/web (needs wasm-bindgen-cli 0.2.129)
python3 -m http.server 8000 -d target/web         # then open http://localhost:8000 (WebGPU: Chrome)
```

Tests and gates:

```sh
cargo test -p ramka-core                          # fast: no Rune (unit vectors + golden oracle)
cargo test -p ramka -p ramka-demo                 # binding + headless end-to-end tests of the demo
scripts/check.sh                                  # fmt, clippy, core tests, native + wasm32 checks
```

Live comparison against ramka.dev (`tools/live/README.md`):

```sh
cd tools/live && npm install && npx playwright install chromium
node run-rune-web.mjs --set                       # the Rune web build, same CDP input as the recordings
node compare.mjs --all --headless                 # + headless lane; report in tools/live/report/index.html
node pixels.mjs                                   # pixel gates → tools/live/report/pixels/
```

## Layout

| Path | Crate | What |
|---|---|---|
| `crates/ramka-core` | `ramka-core` | Framework-free core: line-for-line ports in `f64` with JS numeric semantics, browser emulations. Zero deps. |
| `crates/ramka` | `ramka` | Rune binding: parts, `LightboxState`, input adapter, morph flight. Re-exports the core as `ramka::core`. |
| `demo` | `ramka-demo` | The ramka.dev homepage gallery (native window + web cdylib); `demo/src/trace.rs` is the comparator's trace hook. |
| `tests/acceptance` | `ramka-acceptance` | Headless harness + acceptance suites (`cargo test -p ramka-acceptance --test at`). |
| `spikes` | `ramka-spikes` | Wave-0 Rune risk spikes. |
| `tools/oracle`, `tools/live` | — | Golden vectors from the TS reference; ramka.dev recorder, comparator and pixel gates. |
| `docs` | — | Specs, plan, Rune notes, measurements, deviations, fidelity report. |

Toolchain: Rust 1.99.1 (`rust-toolchain.toml`), Rune pinned at `cbe95190fa10cd69a309ffa26fa9ed92f47721e7`.
The reference TypeScript checkout lives in `reference/ramka` (gitignored; ramka commit `de54cacf`).

## License and attribution

MIT, Copyright (c) 2026 Gianmarco Simone. This is a port of **ramka** by Artur Bień
(https://github.com/arturbien/ramka, MIT, Copyright (c) 2026 Artur Bień): the core and binding crates port its
TypeScript line for line and the demo ports the ramka.dev homepage and its photographs. See `NOTICE.md`.
