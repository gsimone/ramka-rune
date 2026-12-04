//! Fixtures (H-09, UI-804): F-HOME, F-PHOTOS, F-PHOTOS-RTL, F-RTL-HANDLE, Mini. Owner: **D-FIXTURES**.
//!
//! A fixture is the complete input of one demo surface: the item table ([`item_metas`]), the lightbox
//! configuration ([`Fixture::config`]: Root/Zoom/Slides/Content/Skin props from the page's
//! `Lightbox.Root`/`Lightbox.Zoom`), and the `LightboxGallery` demo-component props ([`Fixture::gallery`],
//! UI-804, `D/_components/lightbox-chrome.tsx:267-340`).
//!
//! # Sources (one page per fixture)
//!
//! - **F-HOME** — `D/_components/landing-demo.tsx:205-296`: `morphTo="closest"`,
//!   `awaitImageDecode={false}`, instant `scrollTriggerIntoView` on change and on open-complete, the 14
//!   gallery items (`visibleImages` + `hiddenImages`), and gallery `ariaLabel="ramka demo gallery"`,
//!   `backdrop="solid"`, `slidesLayout="snug"`, `layoutToggle`, `thumbnails="always"` (everything else is
//!   the UI-804 default: preload 3, maxZoom 6, zoom controls, pull-to-close).
//! - **F-PHOTOS / F-PHOTOS-RTL** — `D/(docs)/examples/lightbox/photos-app/photos-app-view.tsx:86-249`:
//!   `loop`, `dir={dir}` (`ltr`/`rtl`), the same two instant STI options, `awaitImageDecode={false}`, 48
//!   `photo-{i}` items (H-09/UI-484: alt `Photo {i+1}`, caption `July {(i mod 28)+1}, 2024`, intrinsic
//!   sizes cycling with period 6), gallery `ariaLabel="Library photos"`, `backdrop="solid"`,
//!   `thumbnails="desktop"`, the bleed layout (the `slidesLayout` default), `preload 3`, `maxZoom 6`.
//!   The demo's page renders the 48 square triggers in a 5-column grid (D-PAGE); the RTL route also sets
//!   the document direction, which `page.rs` mirrors.
//! - **F-RTL-HANDLE** — `D/(docs)/docs/lightbox/rtl-demos.tsx:28-91`: an LTR page whose Root is RTL and
//!   bound to an imperative handle; the 6 items of `D/_data/lightbox-images.ts:14-43` (`photo-1…photo-6`);
//!   gallery `ariaLabel="גלריית תמונות בגודל מלא"`, everything else default (scrim backdrop, desktop strip,
//!   bleed). The Hebrew open button lives in `page.rs`; the in-viewer "First"/"Photo 4"/"Last" overlay
//!   buttons are the viewer's (see `docs/icr/D-FIXTURES.md`).
//! - **Mini** — the library-level fixture of ramka's own suite (`L/lightbox.test.tsx:900-1030`): open by
//!   default, `n` synthetic items, optional `loop`, optional Stage, optional focusable text field inside
//!   Content. Used by the AT-K/AT-B library cases (AT-K05 Stage scoping, AT-K07 typing surface, AT-B05
//!   scrim click). It uses library-level defaults (preload 1) and no thumbnail strip, so Content keeps an
//!   empty area.
//!
//! # Item metadata (D-VIEWER-3)
//!
//! [`Fixture`]'s shape is frozen (PLAN §9.6: `{ kind, item_count, config, gallery }`), so the item table is
//! published as free functions ([`item_meta`], [`item_metas`], [`item_ids`]) instead of a field. The
//! viewer must consult [`item_meta`] with the fixture's kind: the kind-blind synthesis currently in
//! `gallery/viewer.rs` returns homepage metadata for the first 14 items of every synthetic fixture, whose
//! ids then disagree with the triggers' `item_ids`. See `docs/icr/D-FIXTURES.md`.
//!
//! # Known deviations (recorded, not approximated)
//!
//! - The reference's photos-app images (48 files) and RTL demo images (`lb1…lb6.jpg`, all 1200 × 800) are
//!   not shipped with the port: the page draws the 14 homepage assets cycled (`PHOTOS[i]`, D-PAGE's
//!   `photo_source`). F-PHOTOS keeps H-09's six-size cycle in its item table (the spec's intrinsic sizes);
//!   F-RTL-HANDLE and Mini report the intrinsic size of the asset the tile actually draws, so the morph's
//!   source and destination describe the same file.
//! - UI-804's parenthetical calls the photos-app scrim `rgba(…, 0.9)`, and the package card repeats
//!   "scrim 0.9", but the reference page passes `backdrop="solid"` (and H-09/UI-484 say solid). The
//!   reference wins here: F-PHOTOS uses the solid backdrop; F-RTL-HANDLE, which passes no `backdrop`, uses
//!   the scrim default.

use ramka::core::scroll_into_view::{ScrollBehavior, ScrollMoment, ScrollOption};
use ramka::core::{Dir, ItemId, LightboxConfig, MorphPreset, MorphTo, RootConfig, ZoomProps};

use crate::gallery::skin::skin_transitions;
use crate::photos::PHOTOS;

/// F-PHOTOS / F-PHOTOS-RTL item count (H-09: `photo-0…photo-47`).
pub const PHOTOS_ITEMS: usize = 48;
/// F-RTL-HANDLE item count (H-09: the six `lightboxImages`).
pub const RTL_HANDLE_ITEMS: usize = 6;
/// UI-804 `maxZoom` default; F-PHOTOS' explicit `<Lightbox.Zoom maxZoom={6}>`.
const MAX_ZOOM: f64 = 6.0;
/// UI-804 `preload` default (homepage, photos app, RTL demo).
const GALLERY_PRELOAD: usize = 3;
/// Library `preload` default (PLAN §9.4 `LightboxConfig::default`), used by the Mini fixture.
const LIBRARY_PRELOAD: usize = 1;
/// UI-801 `awaitImageDecode` cap (ms) when the prop is not `false`.
const DECODE_MAX_WAIT_MS: f64 = 200.0;

/// The six intrinsic sizes of the F-PHOTOS items, period 6 (H-09/UI-484), in the reference's order.
const SYNTHETIC_SIZES: [(u32, u32); 6] = [
    (1600, 1067),
    (1067, 1600),
    (1600, 1600),
    (1600, 900),
    (1200, 1600),
    (1600, 1200),
];

/// F-RTL-HANDLE copy: `alt`, `caption` of `lightboxImages` (`D/_data/lightbox-images.ts:14-39`), in order.
const RTL_HANDLE_COPY: [(&str, &str); RTL_HANDLE_ITEMS] = [
    (
        "Mountain landscape at sunrise",
        "Mountain landscape at sunrise — Dolomites, Italy",
    ),
    (
        "Ocean waves crashing on rocks",
        "Ocean waves crashing on coastal rocks — Big Sur, California",
    ),
    (
        "Forest path in autumn",
        "Autumn forest path — Black Forest, Germany",
    ),
    (
        "City skyline at night",
        "City skyline at night — Tokyo, Japan",
    ),
    (
        "Desert sand dunes",
        "Sand dunes at golden hour — Sahara Desert",
    ),
    (
        "Northern lights over a lake",
        "Aurora borealis — Lofoten, Norway",
    ),
];

/// One item of a fixture: the `ItemId`, copy and intrinsic size the viewer needs (UI-602/610,
/// D-VIEWER-3). `id` is the registry identity shared by the trigger and the Item part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemMeta {
    pub id: String,
    pub alt: String,
    pub caption: String,
    pub width: u32,
    pub height: u32,
}

/// Library-level mini fixture for keyboard/button tests.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct MiniSpec {
    pub items: usize,
    pub loop_: bool,
    pub stage: bool,
    pub text_field: bool,
    /// Inset the Slides area inside Content (AT-B05): Content keeps an empty scrim band around the
    /// scrollport so a press outside the media/Slides closes.
    pub inset: bool,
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

/// Item count of a fixture (H-09). `Home` is the 14-item gallery of `landing-demo.tsx`.
pub fn item_count(kind: FixtureKind) -> usize {
    match kind {
        FixtureKind::Home => PHOTOS.len(),
        FixtureKind::Photos | FixtureKind::PhotosRtl => PHOTOS_ITEMS,
        FixtureKind::RtlHandle => RTL_HANDLE_ITEMS,
        FixtureKind::Mini(spec) => spec.items,
    }
}

/// The `ItemId` list of a fixture, in viewer order (also `RootConfig::item_ids`, the identity API).
///
/// - Home: the `photos::PHOTOS` ids (`meadow`…`pisa`).
/// - Photos/PhotosRtl: H-09's `photo-0…photo-47`.
/// - RtlHandle: `photo-1…photo-6` (`lightboxImages` is one-indexed).
/// - Mini: `photo-0…photo-{n-1}` (the same synthetic rule as the photos app).
pub fn item_ids(kind: FixtureKind) -> Vec<ItemId> {
    match kind {
        FixtureKind::Home => PHOTOS.iter().map(|photo| ItemId::from(photo.id)).collect(),
        FixtureKind::RtlHandle => (1..=RTL_HANDLE_ITEMS)
            .map(|index| ItemId::from(format!("photo-{index}")))
            .collect(),
        FixtureKind::Photos | FixtureKind::PhotosRtl | FixtureKind::Mini(_) => {
            (0..item_count(kind))
                .map(|index| ItemId::from(format!("photo-{index}")))
                .collect()
        }
    }
}

/// Metadata of item `index` (D-VIEWER-3).
///
/// `index` is taken modulo the fixture's table, so the function is total; callers pass
/// `0..item_count(kind)`.
pub fn item_meta(kind: FixtureKind, index: usize) -> ItemMeta {
    match kind {
        FixtureKind::Home => {
            let photo = &PHOTOS[index % PHOTOS.len()];
            ItemMeta {
                id: photo.id.to_string(),
                alt: photo.alt.to_string(),
                caption: photo.caption.to_string(),
                width: photo.width,
                height: photo.height,
            }
        }
        FixtureKind::Photos | FixtureKind::PhotosRtl => {
            let (width, height) = SYNTHETIC_SIZES[index % SYNTHETIC_SIZES.len()];
            ItemMeta {
                id: format!("photo-{index}"),
                alt: format!("Photo {}", index + 1),
                caption: format!("July {}, 2024", index % 28 + 1),
                width,
                height,
            }
        }
        // Mini mirrors ramka's library test fixture with a caption-less active item and a fallback
        // consumer (`TestLightbox` + `<LightboxCaption fallback="X"/>`, AT-C03): item 0 registers no
        // caption, later items register one, so the registry is non-empty while the active item has
        // none.
        FixtureKind::Mini(_) => {
            let (width, height) = SYNTHETIC_SIZES[index % SYNTHETIC_SIZES.len()];
            ItemMeta {
                id: format!("photo-{index}"),
                alt: format!("Photo {}", index + 1),
                caption: if index == 0 {
                    String::new()
                } else {
                    format!("July {}, 2024", index % 28 + 1)
                },
                width,
                height,
            }
        }
        FixtureKind::RtlHandle => {
            let item = index % RTL_HANDLE_ITEMS;
            let (alt, caption) = RTL_HANDLE_COPY[item];
            // The reference assets (lb1…lb6, 1200 × 800) are not shipped: the demo's tile draws
            // `PHOTOS[item]`, so the metadata reports that file's intrinsic size (see module doc).
            let photo = &PHOTOS[item % PHOTOS.len()];
            ItemMeta {
                id: format!("photo-{}", item + 1),
                alt: alt.to_string(),
                caption: caption.to_string(),
                width: photo.width,
                height: photo.height,
            }
        }
    }
}

/// The full item table of a fixture, in viewer order.
pub fn item_metas(kind: FixtureKind) -> Vec<ItemMeta> {
    (0..item_count(kind))
        .map(|index| item_meta(kind, index))
        .collect()
}

/// The homepage's and photos app's `scrollTriggerIntoView` (`landing-demo.tsx:216-219`,
/// `photos-app-view.tsx:115-118`): instant on change and on open-complete, nearest/nearest otherwise.
fn instant_scroll_triggers() -> Vec<ScrollOption> {
    [ScrollMoment::OnChange, ScrollMoment::OnOpenComplete]
        .into_iter()
        .map(|moment| ScrollOption {
            moment,
            behavior: Some(ScrollBehavior::Instant),
            block: None,
            inline: None,
            reveal: false,
        })
        .collect()
}

/// Lightbox configuration shared by every fixture: `viewTransition` default (true), maxZoom 6,
/// pull-to-close, and the demo chrome's Content/Backdrop fades declared to core (PLAN §4.10).
#[allow(clippy::too_many_arguments)]
fn config(
    kind: FixtureKind,
    dir: Option<Dir>,
    loop_: bool,
    default_open: bool,
    decode_max_wait_ms: f64,
    morph_to: MorphTo,
    scroll_trigger_into_view: Vec<ScrollOption>,
    preload: usize,
    has_stage: bool,
) -> LightboxConfig {
    LightboxConfig {
        root: RootConfig {
            default_open,
            loop_,
            view_transition: Some(MorphPreset::Default),
            scroll_trigger_into_view,
            morph_to,
            decode_max_wait_ms,
            dir,
            item_ids: Some(item_ids(kind)),
            ..RootConfig::default()
        },
        zoom: ZoomProps {
            max_zoom: Some(MAX_ZOOM),
            ..ZoomProps::default()
        },
        preload,
        pull_to_close: true,
        has_stage,
        // UI-607/608, PLAN §4.10: the skin's 360 ms Content/Backdrop fades and `1 − 0.6·pull`.
        skin: skin_transitions(),
        ..LightboxConfig::default()
    }
}

/// `LightboxGallery` props shared by every fixture (UI-804): maxZoom 6, zoom controls and pull-to-close
/// on; the fixture supplies the rest.
fn gallery(
    aria_label: &str,
    preload: usize,
    thumbnails: Thumbnails,
    backdrop: BackdropKind,
    layout_toggle: bool,
    dir: Dir,
) -> GalleryOptions {
    GalleryOptions {
        aria_label: aria_label.to_string(),
        preload,
        max_zoom: MAX_ZOOM,
        thumbnails,
        zoom_controls: true,
        pull_to_close: true,
        backdrop,
        layout_toggle,
        dir,
    }
}

/// Build a fixture (H-09, UI-804).
pub fn fixture(kind: FixtureKind) -> Fixture {
    let (config, gallery) = match kind {
        // `landing-demo.tsx:205-296`. No `dir` prop, so the root carries no direction and the page is LTR.
        FixtureKind::Home => (
            config(
                kind,
                None,
                false,
                false,
                0.0,
                MorphTo::Closest,
                instant_scroll_triggers(),
                GALLERY_PRELOAD,
                false,
            ),
            gallery(
                "ramka demo gallery",
                GALLERY_PRELOAD,
                Thumbnails::Always,
                BackdropKind::Solid,
                true,
                Dir::Ltr,
            ),
        ),
        // `photos-app-view.tsx:86-249` (LTR route).
        FixtureKind::Photos => (
            config(
                kind,
                Some(Dir::Ltr),
                true,
                false,
                0.0,
                MorphTo::Active,
                instant_scroll_triggers(),
                GALLERY_PRELOAD,
                false,
            ),
            gallery(
                "Library photos",
                GALLERY_PRELOAD,
                Thumbnails::Desktop,
                BackdropKind::Solid,
                false,
                Dir::Ltr,
            ),
        ),
        // `photos-app-view.tsx` mounted with `dir="rtl"` (`photos-app-rtl/page.tsx:20-22`).
        FixtureKind::PhotosRtl => (
            config(
                kind,
                Some(Dir::Rtl),
                true,
                false,
                0.0,
                MorphTo::Active,
                instant_scroll_triggers(),
                GALLERY_PRELOAD,
                false,
            ),
            gallery(
                "Library photos",
                GALLERY_PRELOAD,
                Thumbnails::Desktop,
                BackdropKind::Solid,
                false,
                Dir::Rtl,
            ),
        ),
        // `rtl-demos.tsx:28-91`: handle-bound, RTL root on an LTR page; no loop, no STI, default decode.
        FixtureKind::RtlHandle => (
            config(
                kind,
                Some(Dir::Rtl),
                false,
                false,
                DECODE_MAX_WAIT_MS,
                MorphTo::Active,
                Vec::new(),
                GALLERY_PRELOAD,
                false,
            ),
            gallery(
                "גלריית תמונות בגודל מלא",
                GALLERY_PRELOAD,
                Thumbnails::Desktop,
                BackdropKind::Scrim,
                false,
                Dir::Rtl,
            ),
        ),
        // `lightbox.test.tsx:900-1030`: mounted open, library-level paths only.
        FixtureKind::Mini(spec) => (
            config(
                kind,
                None,
                spec.loop_,
                true,
                DECODE_MAX_WAIT_MS,
                MorphTo::Active,
                Vec::new(),
                LIBRARY_PRELOAD,
                spec.stage,
            ),
            gallery(
                "ramka demo gallery",
                LIBRARY_PRELOAD,
                Thumbnails::Never,
                BackdropKind::Scrim,
                false,
                Dir::Ltr,
            ),
        ),
    };
    Fixture {
        kind,
        item_count: item_count(kind),
        config,
        gallery,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::float_cmp)]

    use super::*;

    /// The option surface every fixture shares (UI-804): maxZoom 6, zoom controls, pull-to-close, the
    /// demo chrome's skin fades, and a config whose preload matches the gallery prop.
    fn assert_common(fixture: &Fixture) {
        let config = &fixture.config;
        let gallery = &fixture.gallery;

        assert_eq!(config.zoom.max_zoom, Some(MAX_ZOOM));
        assert_eq!(gallery.max_zoom, MAX_ZOOM);
        assert_eq!(config.zoom.min_zoom, 1.0);
        assert_eq!(config.zoom.zoom_step, 2.0);
        assert!(!config.zoom.scroll_to_zoom);
        assert!(gallery.zoom_controls);
        assert!(gallery.pull_to_close);
        assert!(config.pull_to_close);
        assert!(
            config.scrub_on_select,
            "ThumbnailStrip scrubOnSelect default"
        );
        assert_eq!(config.preload, gallery.preload, "Slides preload prop");
        assert_eq!(config.root.view_transition, Some(MorphPreset::Default));
        assert_eq!(
            config.skin,
            skin_transitions(),
            "UI-607/608 Content/Backdrop fades are declared to core"
        );

        // The gallery's item list and the root's identity list are the same, in the same order.
        let ids = config
            .root
            .item_ids
            .as_ref()
            .expect("every fixture publishes RootConfig::item_ids");
        assert_eq!(ids.len(), fixture.item_count);
        assert_eq!(ids, &item_ids(fixture.kind));
        assert_eq!(item_metas(fixture.kind).len(), fixture.item_count);
    }

    /// F-HOME: `landing-demo.tsx:205-296`.
    #[test]
    fn f_home_matches_the_landing_demo() {
        let f = fixture(FixtureKind::Home);
        assert_common(&f);

        assert_eq!(f.item_count, 14);
        assert_eq!(f.item_count, PHOTOS.len());

        let root = &f.config.root;
        assert!(!root.default_open);
        assert!(!root.loop_);
        assert_eq!(root.morph_to, MorphTo::Closest);
        assert_eq!(root.decode_max_wait_ms, 0.0, "awaitImageDecode={{false}}");
        assert_eq!(root.dir, None, "no dir prop");
        assert_eq!(root.open, None);
        assert_eq!(root.value, None);
        assert_eq!(root.default_value, None);

        let sti = &root.scroll_trigger_into_view;
        assert_eq!(*sti, instant_scroll_triggers());
        assert_eq!(sti.len(), 2);
        assert_eq!(sti[0].moment, ScrollMoment::OnChange);
        assert_eq!(sti[1].moment, ScrollMoment::OnOpenComplete);
        for option in sti {
            assert_eq!(option.behavior, Some(ScrollBehavior::Instant));
            assert_eq!(option.block, None, "block defaults to nearest");
            assert_eq!(option.inline, None, "inline defaults to nearest");
            assert!(!option.reveal);
        }

        let gallery = &f.gallery;
        assert_eq!(gallery.aria_label, "ramka demo gallery");
        assert_eq!(gallery.thumbnails, Thumbnails::Always);
        assert_eq!(gallery.backdrop, BackdropKind::Solid);
        assert!(gallery.layout_toggle, "the Peek/Theater toggle");
        assert_eq!(gallery.preload, 3);
        assert_eq!(gallery.max_zoom, 6.0);
        assert_eq!(gallery.dir, Dir::Ltr);
        assert!(!f.config.has_stage);

        // Item order and copy are the homepage table (UI-602); the viewer shows all 14, the grid 12.
        let metas = item_metas(FixtureKind::Home);
        assert_eq!(metas.len(), 14);
        for (index, meta) in metas.iter().enumerate() {
            let photo = &PHOTOS[index];
            assert_eq!(meta.id, photo.id);
            assert_eq!(meta.alt, photo.alt);
            assert_eq!(meta.caption, photo.caption);
            assert_eq!((meta.width, meta.height), (photo.width, photo.height));
        }
        assert_eq!(metas[0].caption, "Golden hour in the meadow");
        assert_eq!(metas[13].caption, "The leaning arches of Pisa");
    }

    /// F-PHOTOS: `photos-app-view.tsx:86-249`, H-09/UI-484.
    #[test]
    fn f_photos_matches_the_photos_app() {
        let f = fixture(FixtureKind::Photos);
        assert_common(&f);

        assert_eq!(f.item_count, 48);

        let root = &f.config.root;
        assert!(!root.default_open, "a trigger opens it");
        assert!(root.loop_, "Root loop");
        assert_eq!(root.morph_to, MorphTo::Active);
        assert_eq!(root.decode_max_wait_ms, 0.0, "awaitImageDecode={{false}}");
        assert_eq!(root.dir, Some(Dir::Ltr), "dir={{dir}} with dir = 'ltr'");
        assert_eq!(root.scroll_trigger_into_view, instant_scroll_triggers());

        let gallery = &f.gallery;
        assert_eq!(gallery.aria_label, "Library photos");
        assert_eq!(gallery.thumbnails, Thumbnails::Desktop, "strip at md+ only");
        assert_eq!(gallery.backdrop, BackdropKind::Solid);
        assert!(!gallery.layout_toggle);
        assert_eq!(gallery.preload, 3);
        assert_eq!(gallery.dir, Dir::Ltr);
        assert!(!f.config.has_stage);

        let ids = item_ids(FixtureKind::Photos);
        assert_eq!(ids[0].as_str(), "photo-0");
        assert_eq!(ids[47].as_str(), "photo-47");
        assert_eq!(ids.len(), PHOTOS_ITEMS);
    }

    /// F-PHOTOS item table (H-09/UI-484): ids `photo-{i}`, alt `Photo {i+1}`, the July caption and the
    /// six intrinsic sizes cycled with period 6.
    #[test]
    fn f_photos_item_table_is_h09() {
        let sizes = [
            (1600, 1067),
            (1067, 1600),
            (1600, 1600),
            (1600, 900),
            (1200, 1600),
            (1600, 1200),
        ];
        for index in 0..PHOTOS_ITEMS {
            let meta = item_meta(FixtureKind::Photos, index);
            assert_eq!(meta.id, format!("photo-{index}"));
            assert_eq!(meta.alt, format!("Photo {}", index + 1));
            assert_eq!(meta.caption, format!("July {}, 2024", index % 28 + 1));
            assert_eq!(
                (meta.width, meta.height),
                sizes[index % 6],
                "intrinsic size of item {index}"
            );
        }
        // Spot-check the cycle's joins.
        assert_eq!(item_meta(FixtureKind::Photos, 5).caption, "July 6, 2024");
        assert_eq!(
            (
                item_meta(FixtureKind::Photos, 6).width,
                item_meta(FixtureKind::Photos, 6).height
            ),
            (1600, 1067)
        );
        assert_eq!(item_meta(FixtureKind::Photos, 27).caption, "July 28, 2024");
        assert_eq!(item_meta(FixtureKind::Photos, 28).caption, "July 1, 2024");
    }

    /// F-PHOTOS-RTL: the same composition with `dir="rtl"` on Root and on the page.
    #[test]
    fn f_photos_rtl_mirrors_the_same_fixture() {
        let ltr = fixture(FixtureKind::Photos);
        let rtl = fixture(FixtureKind::PhotosRtl);
        assert_common(&rtl);

        assert_eq!(rtl.item_count, 48);
        assert_eq!(rtl.config.root.loop_, ltr.config.root.loop_);
        assert_eq!(
            rtl.config.root.scroll_trigger_into_view,
            ltr.config.root.scroll_trigger_into_view
        );
        assert_eq!(
            rtl.config.root.decode_max_wait_ms,
            ltr.config.root.decode_max_wait_ms
        );
        assert_eq!(rtl.config.root.dir, Some(Dir::Rtl));
        assert_eq!(rtl.gallery.dir, Dir::Rtl);
        assert_eq!(rtl.gallery.thumbnails, Thumbnails::Desktop);
        assert_eq!(rtl.gallery.backdrop, BackdropKind::Solid);
        assert_eq!(
            item_metas(FixtureKind::PhotosRtl),
            item_metas(FixtureKind::Photos),
            "only the direction mirrors; the items do not"
        );
        assert_eq!(rtl.config.root.item_ids, ltr.config.root.item_ids);
    }

    /// F-RTL-HANDLE: `rtl-demos.tsx:28-91`, six `lightboxImages`, handle-bound RTL root on an LTR page.
    #[test]
    fn f_rtl_handle_matches_the_rtl_demo() {
        let f = fixture(FixtureKind::RtlHandle);
        assert_common(&f);

        assert_eq!(f.item_count, 6);
        let root = &f.config.root;
        assert!(!root.default_open, "the handle opens it");
        assert!(!root.loop_);
        assert_eq!(root.morph_to, MorphTo::Active);
        assert_eq!(root.decode_max_wait_ms, DECODE_MAX_WAIT_MS);
        assert_eq!(root.dir, Some(Dir::Rtl));
        assert_eq!(root.open, None, "uncontrolled: the handle drives it");
        assert!(root.scroll_trigger_into_view.is_empty(), "no STI prop");
        assert_eq!(
            root.item_ids
                .as_ref()
                .map(|ids| ids.iter().map(ItemId::as_str).collect::<Vec<_>>()),
            Some(vec![
                "photo-1", "photo-2", "photo-3", "photo-4", "photo-5", "photo-6"
            ])
        );

        let gallery = &f.gallery;
        assert_eq!(gallery.aria_label, "גלריית תמונות בגודל מלא");
        assert_eq!(
            gallery.backdrop,
            BackdropKind::Scrim,
            "backdrop prop default"
        );
        assert_eq!(gallery.thumbnails, Thumbnails::Desktop);
        assert!(!gallery.layout_toggle);
        assert_eq!(gallery.preload, 3);
        assert_eq!(gallery.dir, Dir::Rtl);
        assert!(!f.config.has_stage);

        // The six items' copy is `lightboxImages` (the reference's ids are one-indexed).
        let metas = item_metas(FixtureKind::RtlHandle);
        assert_eq!(metas[0].id, "photo-1");
        assert_eq!(metas[5].id, "photo-6");
        assert_eq!(metas[0].alt, "Mountain landscape at sunrise");
        assert_eq!(
            metas[0].caption,
            "Mountain landscape at sunrise — Dolomites, Italy"
        );
        assert_eq!(metas[3].alt, "City skyline at night");
        assert_eq!(metas[5].caption, "Aurora borealis — Lofoten, Norway");
        // The asset the demo draws (the reference lb*.jpg files are not shipped).
        assert_eq!(
            (metas[0].width, metas[0].height),
            (PHOTOS[0].width, PHOTOS[0].height)
        );
    }

    /// Mini: the library-level fixture of AT-K05/K07 and AT-B05.
    #[test]
    fn mini_is_a_library_fixture() {
        for (items, loop_, stage) in [(3, false, false), (3, true, true), (7, false, true)] {
            let kind = FixtureKind::Mini(MiniSpec {
                items,
                loop_,
                stage,
                text_field: false,
                ..MiniSpec::default()
            });
            let f = fixture(kind);
            assert_common(&f);

            assert_eq!(f.item_count, items);
            assert!(f.config.root.default_open, "library tests mount it open");
            assert_eq!(f.config.root.loop_, loop_, "loop follows the spec");
            assert_eq!(f.config.root.dir, None);
            assert_eq!(f.config.root.morph_to, MorphTo::Active);
            assert_eq!(f.config.root.decode_max_wait_ms, DECODE_MAX_WAIT_MS);
            assert!(f.config.root.scroll_trigger_into_view.is_empty());
            assert_eq!(f.config.has_stage, stage, "Stage around the slides");
            assert_eq!(f.config.preload, 1, "library preload default");
            assert_eq!(f.gallery.preload, 1);
            assert_eq!(
                f.gallery.thumbnails,
                Thumbnails::Never,
                "empty Content area"
            );
            assert_eq!(
                f.gallery.backdrop,
                BackdropKind::Scrim,
                "Backdrop clickable"
            );
            assert!(!f.gallery.layout_toggle);
            assert_eq!(f.gallery.dir, Dir::Ltr);
            assert_eq!(f.gallery.aria_label, "ramka demo gallery");

            let ids = item_ids(kind);
            assert_eq!(ids.len(), items);
            for (index, id) in ids.iter().enumerate() {
                assert_eq!(id.as_str(), format!("photo-{index}"));
            }
            assert_eq!(item_metas(kind).len(), items);
        }
    }

    /// The `text_field` flag describes the demo Content, not core configuration: the config and the
    /// gallery props are identical with or without it (the viewer renders the field; see the ICR).
    #[test]
    fn mini_text_field_is_presentation_only() {
        let with = fixture(FixtureKind::Mini(MiniSpec {
            items: 3,
            loop_: false,
            stage: false,
            text_field: true,
            ..MiniSpec::default()
        }));
        let without = fixture(FixtureKind::Mini(MiniSpec {
            items: 3,
            loop_: false,
            stage: false,
            text_field: false,
            ..MiniSpec::default()
        }));
        assert_eq!(with.config, without.config);
        assert_eq!(with.gallery, without.gallery);
        assert_eq!(with.item_count, without.item_count);
    }

    /// H-09's fixture identities must not drift: the id lists are stable and unique, and the synthetic
    /// tables are the documented sizes.
    #[test]
    fn fixture_identities_are_stable_and_unique() {
        for kind in [
            FixtureKind::Home,
            FixtureKind::Photos,
            FixtureKind::PhotosRtl,
            FixtureKind::RtlHandle,
        ] {
            let ids = item_ids(kind);
            let mut unique = ids.clone();
            unique.sort_by(|a, b| a.as_str().cmp(b.as_str()));
            unique.dedup();
            assert_eq!(unique.len(), ids.len(), "duplicate item ids in {kind:?}");
            assert_eq!(
                fixture(kind).config.root.item_ids.as_deref(),
                Some(ids.as_slice())
            );
        }

        // F-HOME's ids are the homepage slugs in viewer order.
        assert_eq!(
            item_ids(FixtureKind::Home)[0].as_str(),
            "meadow",
            "first viewer item"
        );
        assert_eq!(item_ids(FixtureKind::Home)[11].as_str(), "hoodoos");
        assert_eq!(item_ids(FixtureKind::Home)[13].as_str(), "pisa");

        // Synthetic metadata is total beyond the table, too.
        let meta = item_meta(FixtureKind::Photos, 48);
        assert_eq!(meta.id, "photo-48");
        assert_eq!(item_meta(FixtureKind::Home, 14).id, "meadow");
    }
}
