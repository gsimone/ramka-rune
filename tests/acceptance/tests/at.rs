//! The single acceptance test binary (PLAN §6.2 T-*): one module per suite under `tests/at/`. Run one suite with
//! `cargo test -p ramka-acceptance --test at <module>`. **Module list frozen (W0-SKEL).**
//! Tests are named `at_<id>_<slug>` and are expected to fail until wave 5.

#[path = "at/aria_buttons.rs"]
mod aria_buttons;
#[path = "at/e_carousel.rs"]
mod e_carousel;
#[path = "at/e_morph.rs"]
mod e_morph;
#[path = "at/e_rtl.rs"]
mod e_rtl;
#[path = "at/e_touch.rs"]
mod e_touch;
#[path = "at/e_zoom.rs"]
mod e_zoom;
#[path = "at/focus.rs"]
mod focus;
#[path = "at/gestures.rs"]
mod gestures;
#[path = "at/homepage.rs"]
mod homepage;
#[path = "at/keyboard.rs"]
mod keyboard;
#[path = "at/lifecycle.rs"]
mod lifecycle;
#[path = "at/strip.rs"]
mod strip;
