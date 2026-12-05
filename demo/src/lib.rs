//! ramka-demo: the ramka.dev homepage on Rune (native + web). Demo code, not library (UI §8, UI-804).
//! Ported from ramka's docs app (MIT, © 2026 Artur Bień); see `NOTICE.md`.
//!
//! **This file is frozen (W0-SKEL).** Module owners: photos/theme/icons → D-DATA, page → D-PAGE,
//! gallery::chrome → D-CHROME, gallery::viewer → D-VIEWER, gallery::skin → D-SKIN, fixtures → D-FIXTURES,
//! trace → L-COMPARE; app/gallery mod → W0.

pub mod app;
pub mod fixtures;
pub mod gallery;
pub mod glass;
pub mod icons;
pub mod landing;
pub mod page;
pub mod photos;
pub mod theme;
pub mod trace;

pub use app::{DemoApp, Images, init, poll, view};
pub use fixtures::{Fixture, FixtureKind, MiniSpec};

/// Native `main` / wasm start: the homepage (`FixtureKind::Home`), full-window canvas.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen(start))]
pub fn start() {
    app::run(FixtureKind::Home);
}
