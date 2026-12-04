//! # ramka
//!
//! A Rune port of [ramka](https://github.com/arturbien/ramka) (MIT, © 2026 Artur Bień), the React lightbox:
//! composable parts (Trigger, Layer/Portal, Backdrop, Content, Stage, Slides, Slide, Item, Media, Zoom, Close,
//! Previous, Next, ZoomIn, ZoomOut, Counter, Caption, Thumbnail*), an app-owned [`LightboxState`] in the
//! rune-kit idiom (HRTB lens + forwarded `poll`), and the owned morph flight. All behaviour lives in
//! [`core`] (`ramka-core`); this crate measures, adapts input, executes effects and publishes `Live` values.
//! See `NOTICE.md`.
//!
//! ## Usage shape
//! ```ignore
//! struct App { lb: ramka::LightboxState }
//! fn poll(s: &mut App, now: f64, tx: &mut rune::Tx) -> bool { s.lb.poll(now, tx) }
//! fn view(s: &App, cx: &mut rune::Cx<App>) -> rune::El {
//!     let lb = ramka::Lb::begin(&s.lb, |s: &mut App| &mut s.lb, cx);
//!     let page = /* … ramka::parts::trigger(&lb, id, item).build(cx) … */;
//!     let layer = ramka::parts::layer(&lb).child(/* content… */).build(cx);
//!     lb.finish(cx);
//!     rune::col().key("root").w_full().h_full().child(page).child(layer)
//! }
//! ```
//!
//! **This file is frozen (W0-SKEL).**

pub use ramka_core as core;

pub mod clock;
pub mod ctx;
pub mod env;
pub mod flight;
pub mod handle;
pub mod input;
pub mod keys;
pub mod live;
pub mod parts;
pub mod state;

#[cfg(target_os = "macos")]
pub mod raw_macos;
#[cfg(target_arch = "wasm32")]
pub mod raw_web;

pub use ctx::{Lb, Lens, PassRegistry};
pub use env::DeviceProfile;
pub use handle::Handle;
pub use state::{LightboxState, ScriptStep};
