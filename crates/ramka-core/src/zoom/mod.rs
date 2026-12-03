//! Zoom: [`session`] (L/zoom-session.ts, C-SESSION), [`gestures`] (L/use-zoom-gestures.ts, C-ZGEST),
//! [`engine`] (per-slide runtime + chrome: L/lightbox-zoom-runtime.tsx, L/lightbox-zoom.tsx,
//! L/zoom-chrome.ts, C-ZENGINE). **Module layout frozen (W0-SKEL).**

pub mod engine;
pub mod gestures;
pub mod session;

pub use engine::{ZoomEngine, ZoomProps};
pub use gestures::{GestureCtx, ZoomGestures};
pub use session::{ZoomSession, ZoomSessionDeps};
