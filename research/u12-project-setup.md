# Rune project setup for an external crate (`ramka` + demo, native + wasm)

All paths below are under `/Users/gsimone/Projects/00.Anomaly/rune` (the checkout referenced as `reference/rune`; that path does not exist on this machine — Rune `dev` lives here and `git rev-parse HEAD` in `reference/rune` fails).

## 1. The pin

```
$ git -C /Users/gsimone/Projects/00.Anomaly/rune rev-parse HEAD
cbe95190fa10cd69a309ffa26fa9ed92f47721e7      # branch dev, 2026-12-01
```

Use the full 40-char sha as `rev` everywhere (`README.md:53-66`, `crates/rune/README.md:4131-4150`). `dev` is fast-forward-only, so a rev never disappears — but **every** Rune line (the `rune` dep, any other Rune crate such as `rune-kit`, and every `[patch.crates-io]` entry) must carry the same URL *and* the same `rev`; Cargo treats a differing URL/rev as a second copy of Rune whose types don't unify (`crates/rune/README.md:4165-4170`). Cargo does **not** inherit `[patch.crates-io]` from a dependency, so the patch table must be in *your* workspace root.

**Patch list at this rev (9 entries, from `Cargo.toml:116-203`)** — note this is one more than the docs: `crates/rune/README.md:4137-4150` and `README.md:51-64` list 8 and omit `accesskit_unix`, which *is* patched at `Cargo.toml:183`. `rune check` compares against the actual manifest and will fail you for a missing entry (`crates/rune-cli/src/pins.rs:157-176`), so trust the manifest / the CLI, not the doc snippet.

`wgpu-hal`, `naga`, `winit`, `sctk-adwaita`, `parley_engine`, `accesskit_windows`, `accesskit_atspi_common`, `accesskit_unix`, `accesskit_macos`.

Why they exist: vendored forks of winit/sctk-adwaita/wgpu-hal/naga/parley/accesskit with fixes Rune's code calls into (e.g. Rune's winit calls `AdwaitaFrame::content_corner_radius`, so patching `winit` **without** `sctk-adwaita` does not compile — `crates/rune/README.md:4152-4158`). Patch entries in Rune's manifest are `path = "vendor/…"`; for consumers they become `{ git, rev }` — this is exactly what `rune new` emits (`crates/rune-cli/src/new.rs:186-201`).

## 2. Toolchain

`rust-toolchain.toml:1-3`:

```toml
[toolchain]
channel = "1.99.1"
components = ["clippy", "rustfmt"]
targets = ["wasm32-unknown-unknown"]
```

Mirror this file at your workspace root (1.99.1 is installed here; `rustc 1.99.1`). Floor is Rust ≥ 1.88: Rune is edition 2024 (`Cargo.toml:205`) and uses let-chains (`crates/rune-cli/src/dev/mirror.rs:304`). No MSRV field is declared anywhere in Rune, so pin the channel.

`.cargo/config.toml` in Rune is **repo-local**: `RUNE_PAINT_KEEP_STRICT=1` explicitly "does not apply … to downstream apps" (`.cargo/config.toml:21-24`); the `rust-lld` Windows linker settings and `cargo lint*` aliases don't come along either. You only need `[net] git-fetch-with-cli = true` if you fetch through a mirror (`crates/rune/README.md:4175-4184`).

## 3. Workspace root `Cargo.toml` (exact)

```toml
# /Users/gsimone/Projects/ramka-rune/Cargo.toml
[workspace]
resolver = "3"
members = ["ramka", "demo"]

[workspace.package]
version = "0.1.0"
edition = "2024"
license = "MIT"

[workspace.dependencies]
rune = { git = "https://github.com/anomalyco/rune", rev = "cbe95190fa10cd69a309ffa26fa9ed92f47721e7" }
# Only if you use components/icons from rune-kit; same URL and rev:
# rune-kit = { git = "https://github.com/anomalyco/rune", rev = "cbe95190fa10cd69a309ffa26fa9ed92f47721e7" }

# Required: Cargo does not inherit [patch.crates-io] from a dependency. Same URL + rev as `rune`.
[patch.crates-io]
wgpu-hal               = { git = "https://github.com/anomalyco/rune", rev = "cbe95190fa10cd69a309ffa26fa9ed92f47721e7" }
naga                   = { git = "https://github.com/anomalyco/rune", rev = "cbe95190fa10cd69a309ffa26fa9ed92f47721e7" }
winit                  = { git = "https://github.com/anomalyco/rune", rev = "cbe95190fa10cd69a309ffa26fa9ed92f47721e7" }
sctk-adwaita           = { git = "https://github.com/anomalyco/rune", rev = "cbe95190fa10cd69a309ffa26fa9ed92f47721e7" }
parley_engine          = { git = "https://github.com/anomalyco/rune", rev = "cbe95190fa10cd69a309ffa26fa9ed92f47721e7" }
accesskit_windows      = { git = "https://github.com/anomalyco/rune", rev = "cbe95190fa10cd69a309ffa26fa9ed92f47721e7" }
accesskit_atspi_common = { git = "https://github.com/anomalyco/rune", rev = "cbe95190fa10cd69a309ffa26fa9ed92f47721e7" }
accesskit_unix         = { git = "https://github.com/anomalyco/rune", rev = "cbe95190fa10cd69a309ffa26fa9ed92f47721e7" }
accesskit_macos        = { git = "https://github.com/anomalyco/rune", rev = "cbe95190fa10cd69a309ffa26fa9ed92f47721e7" }

# Must live in the workspace-root manifest: `rune dev` looks for it there,
# not in the member (`crates/rune-cli/src/config.rs:199-204`).
[profile.rune-hot]
inherits = "dev"
debug = 0
incremental = true

[profile.rune-hot.package.png]
opt-level = 3

[profile.rune-hot.package.fdeflate]
opt-level = 3
```

`resolver = "3"` is the edition-2024 resolver. Profiles are only honoured in the root manifest, and the `rune-hot` profile exists because `dx --profile rune-hot` is what hot mode builds with (`crates/rune-cli/src/dev/hot.rs:23-30`); if it is missing the CLI injects it with `cargo --config`, but keeping it matches `rune new` (`crates/rune-cli/src/new.rs:215-217`).

## 4. Member manifests

`ramka/Cargo.toml` (pure library; no binary, no wasm-bindgen):

```toml
[package]
name = "ramka"
version.workspace = true
edition.workspace = true

[dependencies]
rune.workspace = true
```

Feature unification is per-crate-version across the whole build, so the demo can enable `rune/hot`, `keys-overlay`, etc. without `ramka` restating them. If you want minimum deps, put `default-features = false` on the `[workspace.dependencies] rune` line and have `demo` re-add what it needs — but the lightbox wants image decode, and the defaults supply it (`png`, `svg`, `embedded-fonts`, `accessibility` — `crates/rune/Cargo.toml:10`).

`demo/Cargo.toml` (native window + wasm cdylib, one view defined once):

```toml
[package]
name = "ramka-demo"
version.workspace = true
edition.workspace = true

[features]
hot = ["rune/hot"]           # read from the *app* manifest by `rune dev` (config.rs:193-197)

[dependencies]
rune.workspace = true
ramka = { path = "../ramka" }

[lib]
crate-type = ["cdylib", "rlib"]  # WEB.md:74-76; required by scripts/web-build.sh

[target.'cfg(target_arch = "wasm32")'.dependencies]
wasm-bindgen = "0.2"
```

`demo/src/lib.rs` (the wasm entry, and the single place the view lives — same shape as `examples/web-hello/src/lib.rs:96-97` + `main.rs:3`):

```rust
use rune::{AppSpec, Cx, El};

struct State { /* ... */ }

fn view(s: &State, _: &mut Cx<State>) -> El { /* ramka::lightbox(...) */ }

#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen(start))]
pub fn start() {
    rune::run(AppSpec::new("Ramka", (1100.0, 760.0), State::default, view));
}
```

`demo/src/main.rs`:

```rust
fn main() { ramka_demo::start(); }
```

`rune::run` is `pub fn run<S: 'static>(spec: AppSpec<S>)` (`crates/rune/src/tooling.rs:289`, re-exported `crates/rune/src/lib.rs:502`); `AppSpec::new(title: &'static str, size: (f32, f32), init: fn() -> S, view: fn(&S, &mut Cx<S>) -> El)` (`crates/rune/src/tooling.rs:62`), with `scenes`, `fonts`, `poll`, `on_key`, `setup`, `min_size` set via struct literal + `..AppSpec::new(..)` (`examples/hello/src/main.rs:27-30`). Use `rune::App::new(spec).run()` instead of `rune::run` when you need hooks such as `.on_frame_drawn` (`crates/rune/src/app/run.rs:49`).

Headless test inside the library crate, using only `rune` (adapted from the `rune new` template, `crates/rune-cli/src/new.rs:247-278`):

```rust
#[test]
fn opening_morphs_from_the_thumbnail() {
    let env = rune::Env { system_dark: true, scale: 2.0 };
    let mut rt = rune::Runtime::new(State::default(), view, (1100.0, 760.0), env);
    rt.frame(0.0);
    let (x, y) = rt.find("thumb-0").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    for _ in 0..6 { rt.frame(1.0 / 60.0); }
    let (rect, _) = rt.presented("lightbox").unwrap();
    assert!(rect[2] > 0.0);
}
```

`Runtime::new(state: S, view: fn(&S, &mut Cx<S>) -> El, viewport: (f32, f32), env: Env)` at `crates/rune/src/runtime.rs:481`; `Env { system_dark, scale }` at `crates/rune/src/runtime/cx.rs:5`; `find`/`presented` at `crates/rune/src/runtime/api/elements.rs:17,20`; `frame(dt)` at `crates/rune/src/runtime/api/frame.rs:11`.

## 5. `rune` crate features (`crates/rune/Cargo.toml:9-126`)

Defaults (`:10`): `accessibility`, `dbus`, `embedded-fonts`, `hunspell`, `metal-backend`, `ogg-audio`, `png`, `svg`, `wayland-csd-title`, plus `rune-gpu/default`, `rune-image/default`, `rune-media/default`, `rune-text/default`.

| Feature | Line | What it enables / when you need it |
|---|---|---|
| `embedded-fonts` | 14 | Bundles Inter (≈1.25 MB native) as fallback; off if `AppSpec::fonts` supplies faces. Lightbox captions/counter can rely on it. |
| `webgl` | 16 | wasm only: fall back to WebGL2 when WebGPU is missing. Add for a web demo with broader reach. |
| `tooling` | 25 | Release builds get `--snap/--tree/--script/--trace/--video/--desktop`; debug builds always have them. Needed only for *release* headless runs. |
| `keys-overlay` | 29 | `--keys`/`--pointer` overlays (second runtime, ≈1.46 MB); implies `tooling`. Useful for demo videos. |
| `segmenter-dictionaries` | 35 | Windows: link ICU4X word dictionaries instead of `icu.dll` (Server Core). |
| `frame-profile` | 37 | Headless perf instrumentation; implies `tooling`. |
| `alloc-sites` | 39 | procwatch heap dumps incl. GPU allocations. |
| `native-file-dialog` | 41 | rfd (mac/Windows) / XDG portal (Linux). **Disable on wasm** (`WEB.md:93`). |
| `hot` | 42 | `subsecond` + `dioxus-devtools` live patching. Only enable through your app's `hot = ["rune/hot"]`. |
| `macos-background-cursor` | 48 | Private WindowServer cursor API for non-key overlays; App Store risk. |
| `windows-system-material` | 54 | Win11 `El::system_material` backdrop blur; opt-in. |
| `ogg-audio` | 70 | Ogg/Opus/WebM audio decoding on macOS. |
| `png` | 77 | wasm: decode PNG/APNG/ICNS in Rust instead of `createImageBitmap`. Native codecs always link. Relevant: lightbox thumbnails. |
| `svg` | 80 | SVG via resvg (icons, scalable art). |
| `avif` | 84 | AVIF stills via rav1d. |
| `hunspell` | 91 | Linux/web spellcheck; no effect on macOS/Windows. |
| `wayland-csd-title` | 99 | Wayland CSD headerbar title; drop for custom titlebars/minimal Linux. |
| `dbus` | 108 | Linux theme, tray, global shortcuts, Secret Service, FileChooser portal. |
| `metal-backend` | 115 | Apple: native Metal backend (default). |
| `accessibility` | 120 | AccessKit adapters per platform; needed for focus trap + VoiceOver/Narrator to see the dialog role. |
| `baseline-taffy` | 122 | Benchmark-only A/B against upstream taffy. |
| `test-gpu-counters` / `test-gpu-noop` | 124/126 | Rune-internal GPU tests. |

For the lightbox: keep defaults; add `tooling` for release screenshots, `webgl` for the web demo, and never ship `hot` or `native-file-dialog` to wasm.

## 6. Dev loop

Install the CLI (binary is `rune`; package `rune-cli`, `crates/rune-cli/Cargo.toml:8-10`) **at the same rev**, because its baked-in `RUNE_DEFAULT_PATCHES`/`RUNE_DEFAULT_REV` come from `build.rs` and are what `rune check` compares against when you don't pass `--rune-manifest` (`crates/rune-cli/src/pins.rs:327-337`):

```sh
cargo install --git https://github.com/anomalyco/rune --rev cbe95190fa10cd69a309ffa26fa9ed92f47721e7 rune-cli
cargo install dioxus-cli --version 0.7.10 --locked     # only for live fn-body hot patching
```

Run `rune dev` **from the app crate directory**, not the workspace root: the CLI requires `[package]` in the manifest it finds (`crates/rune-cli/src/config.rs:158-163`), so a virtual root manifest fails.

```sh
cd demo
rune dev                       # auto: hot if `hot` feature + dx 0.7.10, else watch-and-restart
rune dev --mode restart        # always cargo run + rebuild/relaunch on edits
rune dev --mode hot -p ramka-demo --bin ramka-demo -F some-feature -- --snap x.png
rune dev --manifest-path demo/Cargo.toml --patch 'src/**/*.rs' --patch '../ramka/src/**/*.rs'
```

Hot mode passes `--features hot` itself (`crates/rune-cli/src/dev/hot.rs:204-211`), so the *app* crate must declare `hot = ["rune/hot"]`; otherwise you get "live hot patching requires `hot = ["rune/hot"]`" (`crates/rune-cli/src/dev/mod.rs:40-44`) and auto mode silently falls back to restart. Windows never hot-patches unless you opt in (`RUNE_DX`/`RUNE_DX_UNPINNED=1`, or `mode = "hot"`). `rune dev` reloads config on restart, so `Cargo.toml`/`rune.toml` changes take effect without re-running.

`rune.toml` (read from the crate dir first, else workspace root — `config.rs:223-233`):

```toml
[dev]
patch = ["src/view.rs", "src/ui/**/*.rs", "src/main.rs"]
features = []
bin = "ramka-demo"
```

Precedence: defaults < `Cargo.toml [package.metadata.rune.dev]` < `rune.toml` < CLI flags (`crates/rune-cli/README.md:37`). Keys: `patch`, `features`, `bin`, `package`, `port`, `mode`, `interactive` (`crates/rune-cli/src/args.rs:448-450`).

Pin verification / health:

```sh
git -C /Users/gsimone/Projects/00.Anomaly/rune show cbe9519: Cargo.toml  # (no space) → rune-Cargo.toml
python3 check_rune_pins.py --rune-manifest rune-Cargo.toml --wasm-bindgen-cli 0.2.129
rune check --pins-only          # URL/rev/patch-list/Cargo.lock, no build
rune check                      # ditto + cargo check
rune doctor                     # rustc/cargo, dx 0.7.10, Linux libs, project config
```

`check_rune_pins.py` is the CI-safe one: no network, catches "one URL and rev on every Rune line", exact patch-set match (missing *and* extra), one locked Rune commit, and the wasm-bindgen CLI pin (`scripts/check_rune_pins.py:1-19,80-176`).

Native headless check (debug builds always accept tooling flags; release needs `features = ["tooling"]` — `crates/rune/README.md:4252-4257`):

```sh
cargo run -p ramka-demo -- --snap out/closed.png --scene open --settle --size 1100x760 --scale 2
cargo run -p ramka-demo -- --tree out/tree.json --settle
cargo run -p ramka-demo -- --list-scenes
```

Web loop (Rune's own script; it must be run against your workspace, and your package must be a workspace member or it exits "package is not a workspace member" — `scripts/web-build.sh:52-56`):

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.129 --locked   # must equal the wasm-bindgen in *your* Cargo.lock
/Users/gsimone/Projects/00.Anomaly/rune/scripts/web-build.sh ramka-demo --dev --watch --out target/web
python3 -m http.server 8000 -d target/web    # http://localhost:8000
```

The script builds `--lib` (cdylib) by default, picks release (`-s` opt, thin LTO, codegen-units 1) unless `--dev`, uses its own `web-dev` profile for fast rebuilds, and refuses a wasm-bindgen CLI version that doesn't match `Cargo.lock` (`scripts/web-build.sh:62-71,96-105`; `WEB.md:9-60,70-95`). Watch mode is a full page reload with **state reset** (`WEB.md:55-60`).

Linux build deps (only if you build there): `libxkbcommon-dev libwayland-dev` (+ `libxkbcommon-x11-0`, `mesa-vulkan-drivers` to run) — `crates/rune/README.md:4228-4250`.

## 7. What is missing / awkward for this project

1. **Hot patching cannot reach the `ramka` library.** `classify_change` only patches files whose mirror key starts with the *app* crate's directory (`crates/rune-cli/src/dev/hot.rs:105-110`); everything else — the library, Rune, manifests — is a `Restart` that rebuilds and relaunches with **state reset** (`hot.rs:450-467`). So `--patch '../ramka/src/**/*.rs'` is silently useless. Workaround: keep the lightbox *composition* (open/close state, which keys, animation timing) in `demo` and hot-patch that; expect a relaunch for library-internal edits. `--mode restart` is the honest mode for library work.
2. **Doc drift on the patch list** (8 vs 9 entries, above). Always copy the list from `git show <rev>:Cargo.toml` and let `rune check` arbitrate.
3. **No crates.io release you can just add.** `rune` is git-only at this rev (staged `rune-ui` snapshots are maintainer-only, `README.md:70-72`); every bump is a 9-line + `rev` edit followed by a `cargo check` scanning for ``Patch `…` was not used in the crate graph`` (`crates/rune/README.md:4205-4213`).
4. **Git-source rebuild cost / CI.** Rune builds ~12 crates from git; Cargo fingerprints by checkout path under `CARGO_HOME`, so keep one stable `CARGO_HOME` or you refetch and rebuild everything (`crates/rune/README.md:4198-4203`). For offline/mirror CI use `git-fetch-with-cli` + `insteadOf`, or `cargo vendor`.
5. **Web dev is reload, not hot patch**, and wasm-bindgen CLI versions are a hard gate — pin `wasm-bindgen` in `Cargo.lock` deliberately (Rune's own lock is 0.2.129).
6. **`rune dev` needs a `[package]`**; scripting from the workspace root requires `--manifest-path demo/Cargo.toml`. And `dx` must be Dioxus CLI exactly `0.7.10` — a Deno `dx` on PATH is detected and rejected (`crates/rune-cli/src/lib.rs:30-31,44-50`).