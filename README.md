# ramka-rune

A Rust port of [ramka](https://github.com/arturbien/ramka) (the React lightbox behind https://ramka.dev) onto
the [Rune](https://github.com/anomalyco/rune) UI framework, aiming for interaction parity: same carousel,
zoom, pinch, pull-to-dismiss, morph, keyboard and focus behaviour, on native and the web.

Status: **wave 0 skeleton** — interfaces are frozen, most module bodies are `todo!()`. See `docs/PLAN.md`.

## Layout

| Path | Crate | What |
|---|---|---|
| `crates/ramka-core` | `ramka-core` | Framework-free core: line-for-line ports in `f64` with JS numeric semantics, browser emulations. Zero deps. |
| `crates/ramka` | `ramka` | Rune binding: parts, `LightboxState`, input adapter, morph flight. Re-exports the core as `ramka::core`. |
| `demo` | `ramka-demo` | The ramka.dev homepage (native window + web cdylib). |
| `tests/acceptance` | `ramka-acceptance` | Headless harness + acceptance suites (`cargo test -p ramka-acceptance --test at`). |
| `spikes` | `ramka-spikes` | Wave-0 Rune risk spikes. |
| `tools/oracle`, `tools/live` | — | Golden vectors from the TS reference; ramka.dev recorder/comparator. |
| `docs` | — | Specs, plan, Rune notes, ICRs. |

## Commands

```sh
cargo test -p ramka-core          # fast: no Rune
cargo run -p ramka-demo           # native window
scripts/check.sh                  # fmt, clippy, core tests, wasm32 checks
scripts/web.sh                    # web build into target/web (needs wasm-bindgen-cli 0.2.129)
```

Toolchain: Rust 1.99.1 (`rust-toolchain.toml`), Rune pinned at `cbe95190fa10cd69a309ffa26fa9ed92f47721e7`.
The reference TypeScript checkout lives in `reference/ramka` (gitignored).

## License

MIT, Copyright (c) 2026 Gianmarco Simone. Ported portions Copyright (c) 2026 Artur Bień (MIT); see
`NOTICE.md`.
