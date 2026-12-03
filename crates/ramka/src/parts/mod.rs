//! Rune parts (UI-800). Every builder takes `&'a Lb<'a, S>`, collects props with chained setters, and
//! renders with `.build(cx) -> El`. Builders keep nothing between builds; persistent state lives in
//! `LightboxState`. Handlers capture `lb.lens()` and forward to `LightboxState` methods (I-BIND) — parts
//! contain no gesture logic. Keys come only from [`crate::keys`]. Styling hooks: `.with_state(|&PartView| El)`
//! adds a child computed from the relevant `ViewState` slice (UI-803).
//!
//! **This file is frozen (W0-SKEL).** Owners: trigger → B-TRIGGER; portal/backdrop/content → B-OVERLAY;
//! stage/slides/slide/item/media/zoom → B-SLIDES; buttons/counter/caption → B-CHROME; thumbnails → B-THUMBS;
//! virtual_slides → C-VIRTUAL.

use rune::El;

/// Styling hook: restyle a part's element from its state slice (UI-803).
pub type StyleFn<'a, V> = Box<dyn Fn(El, &V) -> El + 'a>;

pub mod backdrop;
pub mod buttons;
pub mod caption;
pub mod content;
pub mod counter;
pub mod item;
pub mod media;
pub mod portal;
pub mod slide;
pub mod slides;
pub mod stage;
pub mod thumbnails;
pub mod trigger;
pub mod virtual_slides;
pub mod zoom;

pub use backdrop::{Backdrop, backdrop};
pub use buttons::{Button, ButtonState, close, next, previous, zoom_in, zoom_out};
pub use caption::{Caption, caption};
pub use content::{Content, content};
pub use counter::{Counter, counter};
pub use item::{Item, item};
pub use media::{Media, media};
pub use portal::{Layer, layer};
pub use slide::{Slide, slide};
pub use slides::{Slides, slides};
pub use stage::{Stage, stage};
pub use thumbnails::{
    Thumbnail, ThumbnailGroup, ThumbnailStrip, ThumbnailStripTrack, thumbnail, thumbnail_group,
    thumbnail_strip, thumbnail_strip_track,
};
pub use trigger::{Trigger, trigger};
pub use virtual_slides::{VirtualSlides, virtual_slides};
pub use zoom::{Zoom, zoom};
