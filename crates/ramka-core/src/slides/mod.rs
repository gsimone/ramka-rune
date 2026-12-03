//! Slides carousel: [`controller`] (L/lightbox-slides.tsx behaviour, C-SLIDES), [`scroller`] + [`profile`]
//! (browser scroll-snap emulation, C-SCROLLER), [`virtual_slides`] (L/lightbox-virtual-slides.tsx, C-VIRTUAL;
//! file `slides/virtual.rs` — `virtual` is a reserved word). **Module layout frozen (W0-SKEL).**

pub mod controller;
pub mod profile;
pub mod scroller;
#[path = "virtual.rs"]
pub mod virtual_slides;

pub use controller::{SlidesController, SlidesCtx, SlidesEffect};
pub use scroller::Scroller;
