//! # ramka-core
//!
//! Framework-free core of **ramka-rune**: a line-for-line Rust port of the logic of
//! [ramka](https://github.com/arturbien/ramka) (MIT, © 2026 Artur Bień), the React lightbox, plus
//! emulations of the browser behaviour ramka relies on (scroll snap, CSS transitions, scrollIntoView, the
//! composited View-Transition morph). See `NOTICE.md`.
//!
//! - Pure Rust, zero dependencies, no Rune. `f64` everywhere, JavaScript numeric semantics via [`js`].
//! - Time is milliseconds on the lightbox clock ([`Ms`]); core never reads a clock.
//! - Deterministic: same inputs → same [`ViewState`].
//!
//! Layout and ownership: docs/PLAN.md §2, §4, §6. **This file is frozen (W0-SKEL).**

pub mod easing;
pub mod input;
pub mod js;
pub mod timers;
pub mod types;
pub mod view;

pub mod css;
pub mod direction;
pub mod focus;
pub mod gesture_math;
pub mod input_guard;
pub mod keyboard;
pub mod media;
pub mod placeholder;
pub mod pull_math;
pub mod reveal_wait;
pub mod scroll_into_view;
pub mod slides_geometry;
pub mod strip_geometry;

pub mod morph;
pub mod pose;
pub mod pull;
pub mod root;
pub mod slides;
pub mod strip;
pub mod zoom;

pub mod arbiter;
pub mod lightbox;

pub use easing::{CubicBezier, Easing, LinearStops};
pub use input::*;
pub use lightbox::{Environment, LightboxConfig, LightboxCore};
pub use root::{BeforeOpenResult, ItemSpec, RootConfig, TriggerSpec};
pub use timers::{FrameRequest, Timer};
pub use types::*;
pub use view::*;
pub use zoom::ZoomProps;
