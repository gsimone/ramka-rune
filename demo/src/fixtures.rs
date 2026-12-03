//! Fixtures (H-09, UI-804): F-HOME, F-PHOTOS (48 items, 5-col grid, loop, bleed, desktop strip, scrim backdrop
//! 0.9), F-PHOTOS-RTL, F-RTL-HANDLE (Hebrew open button, First/Photo 4/Last overlay buttons), Mini(n, loop,
//! stage, text field) for AT-K/AT-B library cases. Owner: **D-FIXTURES**.

use ramka::core::{Dir, LightboxConfig};

/// Library-level mini fixture for keyboard/button tests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MiniSpec {
    pub items: usize,
    pub loop_: bool,
    pub stage: bool,
    pub text_field: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FixtureKind {
    Home,
    Photos,
    PhotosRtl,
    RtlHandle,
    Mini(MiniSpec),
}

/// `thumbnails` option of `LightboxGallery`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Thumbnails {
    Desktop,
    #[default]
    Always,
    Never,
}

/// `backdrop` option.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BackdropKind {
    Scrim,
    #[default]
    Solid,
}

/// `LightboxGallery` props (UI-804).
#[derive(Clone, Debug, PartialEq)]
pub struct GalleryOptions {
    pub aria_label: String,
    pub preload: usize,
    pub max_zoom: f64,
    pub thumbnails: Thumbnails,
    pub zoom_controls: bool,
    pub pull_to_close: bool,
    pub backdrop: BackdropKind,
    pub layout_toggle: bool,
    pub dir: Dir,
}

/// A fully specified fixture.
#[derive(Clone, Debug, PartialEq)]
pub struct Fixture {
    pub kind: FixtureKind,
    /// Number of items (≥ `PHOTOS.len()` for synthetic fixtures).
    pub item_count: usize,
    pub config: LightboxConfig,
    pub gallery: GalleryOptions,
}

/// Build a fixture. W0 stub: library defaults with the homepage gallery options (UI-606) so the demo boots.
pub fn fixture(kind: FixtureKind) -> Fixture {
    Fixture {
        kind,
        item_count: 0,
        config: LightboxConfig::default(),
        gallery: GalleryOptions {
            aria_label: "ramka demo gallery".to_string(),
            preload: 3,
            max_zoom: 6.0,
            thumbnails: Thumbnails::Always,
            zoom_controls: true,
            pull_to_close: true,
            backdrop: BackdropKind::Solid,
            layout_toggle: true,
            dir: Dir::Ltr,
        },
    }
}

#[cfg(test)]
mod tests {
    #[allow(unused_imports)]
    use super::*;

    #[test]
    #[ignore = "W0 stub: D-FIXTURES replaces this with real tests"]
    fn placeholder() {}
}
