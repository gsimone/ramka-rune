//! Viewer layout (UI-606…611, 618…620, 625, 630): Portal/Backdrop/Content assembly, letterbox insets,
//! snug/bleed slide geometry (leading/trailing spacers, 20 px gaps), media radius/hairline, placard
//! (caption ellipsis, sr-only counter), the strip dock (bottom aligned, zero net inline size) and the strip
//! cosmetics (72×72 thumbs, gap 10, 40 px edge mask, 82×82 indicator), plus stacking (UI-625). Owner:
//! **D-VIEWER**.
//!
//! Ported from the demo's consumer chrome, which is demo code rather than library API:
//! `D/_components/lightbox-chrome.tsx:267-617` (`LightboxGallery`, `GalleryThumbnailStrip`, `StripDock`,
//! `ChromeBottom`), `D/lightbox-demo/chrome-insets.css`, `D/lightbox-demo/snug-slides.css`,
//! `D/lightbox-demo/thumbnail-strip-scroll-link.css`. The library parts it composes are B-OVERLAY
//! (`layer`, `backdrop`, `content`) and B-SLIDES/B-THUMBS/B-CHROME, which own everything inside them.
//!
//! # Layout numbers (UI-609/610/618/619/620/630)
//!
//! * Letterbox insets per slide: top 64/72 (`<md`/`≥md`) + safe-top, bottom 138 with a strip (UI-609's
//!   `thumbnails="always"` row), 72 `≥md` without one, 64 `<md`; inline 0 `<md`, 48 (bleed) or 32 (snug,
//!   the width cap only — snug slides carry no inline padding).
//! * Bleed (and snug `<md`): the slide is one scrollport wide; snug `≥md`: `w(r) = min(Vw − 2·32,
//!   (Vh − T − Bt)·r)` with a leading spacer `(Vw − w(r_first))/2 − 20` and a trailing spacer
//!   `(Vw − w(r_last))/2 − 20`, both separated from their slide by the track's 20 px gap (CSS flex gap
//!   sits between a pseudo-element and its neighbour), so slide 0 and the last slide centre exactly.
//! * Track gap: 20 px snug at all widths; bleed 20 px `<md`, 0 `≥md`.
//!
//! # Mounting notes
//!
//! * The strip dock is a **Content child** pinned to the bottom rather than a child of `ramka/slides`.
//!   It is geometrically inside the slides area (full width, bottom aligned, zero net inline size — it is
//!   out of flow, so slide geometry and snap offsets are untouched) and it never claims input of its own
//!   (only the thumbs inside have handlers; a wheel over it reaches Content's `on_wheel` exactly as it
//!   would inside the scrollport). Rune has no `position: sticky`, and `Slides::overlay` cannot order its
//!   wrapper among the scrollport's children, while UI-622/625 require the dock at z 0 (below the raised
//!   zoomed slides) — see docs/icr/D-VIEWER.md, D-VIEWER-2. The strip is also mounted (hidden,
//!   zero-height, inert) while `thumbnails="desktop"` is below the breakpoint, so the tablist stays in the
//!   tree as the reference's `hidden md:block` element is (Items stay tabpanels, UI-304/305).
//! * Stacking (UI-625): slides z auto, 10 while zoomed; dock 2, 0 while zoomed; placard 30, 0 while
//!   zoomed; top row 30. Paint order is applied here on the demo-owned boxes.
//! * The 200 ms chrome hide recipe, the `@starting-style` first frame, the strip's 200 ms fade-in and the
//!   layout toggle live in **D-SKIN**; this module renders the resting values (the target opacity of the
//!   recipe is 0 while pulling/dismissing or zoomed, 1 otherwise) and the strip's `positioned` gate.
//!   D-SKIN needs per-frame accessors on `Skin` (docs/icr/D-VIEWER.md, D-VIEWER-1).
//! * Skin transitions for Backdrop/Content are published by the core (`ViewState.skin`) and rendered by
//!   B-OVERLAY's parts.

use ramka::core::{Dir, ItemId, StripView, ZoomProps};
use ramka::parts;
use ramka::{Lb, keys};
use rune::{Align, Color, Cx, El, Pixels, TextStyle};

use crate::app::DemoApp;
use crate::fixtures::{BackdropKind, Thumbnails};
use crate::gallery::skin::{ChromeVisibility, GhostMedia, ItemDim, SlidesLayout};
use crate::photos::PHOTOS;
use crate::theme::{self, Tokens};

/// Tailwind `md` breakpoint (UI-609/610).
const BREAKPOINT_MD: f32 = 768.0;
/// Snug track gap (UI-609: 20 px at all widths).
const GAP_SNUG: f32 = 20.0;
/// Bleed track gap `<md` (UI-609); 0 at `≥md`.
const GAP_BLEED_SM: f32 = 20.0;
/// Snug desktop inline gutter used only by the width formula (UI-609: 32 px ≥md).
const SNUG_INLINE: f32 = 32.0;
/// Bleed inline padding `≥md` (UI-609: 48 px).
const BLEED_INLINE_MD: f32 = 48.0;
/// Bottom letterbox band with a strip (UI-609: 138 px, 8.625rem).
const INSET_BOTTOM_STRIP: f32 = 138.0;
/// Bottom band without a strip `≥md` (the solo rule, UI-609: 72 px = 4.5rem).
const INSET_BOTTOM_SOLO_MD: f32 = 72.0;
/// Symmetric mobile band (UI-609: 64 px = 4rem).
const INSET_BOTTOM_SM: f32 = 64.0;
/// Media radius `≥md` (UI-611: rounded-lg = 10 px); 0 below `md`.
const MEDIA_RADIUS_MD: f32 = 10.0;
/// Media hairline (UI-611: inset 0.5 px).
const MEDIA_HAIRLINE: f32 = 0.5;
/// Placard bottom padding while the strip is docked (UI-618: 110 px = 6.875rem).
const PLACARD_PAD_BOTTOM: f32 = 110.0;
/// Placard bottom padding when there is no dock row to reserve (UI-618: 16 px = 1rem).
const PLACARD_PAD_BOTTOM_SM: f32 = 16.0;
/// Placard horizontal padding (UI-618: 12 px = px-3).
const PLACARD_PAD_INLINE: f32 = 12.0;
/// RTL placard gap between the caption and the strip (UI-619: 12 px = gap-3).
const PLACARD_GAP: f32 = 12.0;
/// Dock horizontal padding (UI-619: 12 px).
const DOCK_PAD_INLINE: f32 = 12.0;
/// Dock bottom padding (UI-619: 16 px + safe-bottom).
const DOCK_PAD_BOTTOM: f32 = 16.0;
/// Thumbnail size (UI-620: 72 × 72 = 4.5rem).
const THUMB_SIZE: f32 = 72.0;
/// Thumbnail gap (UI-620: 10 px = 0.625rem).
const THUMB_GAP: f32 = 10.0;
/// Thumbnail radius (UI-620: 8 px = 0.5rem).
const THUMB_RADIUS: f32 = 8.0;
/// Strip root padding-block (UI-620: 5 px = 0.3125rem; total height 82).
const STRIP_PAD_BLOCK: f32 = 5.0;
/// Strip edge mask width (UI-620: 40 px fade on both inline ends).
const STRIP_MASK: f32 = 40.0;
/// Midline indicator box (UI-620: 82 × 82 border-box = thumb + 10).
const INDICATOR_SIZE: f32 = 82.0;
/// Indicator radius (UI-620: 11 px = 0.5rem + 3px).
const INDICATOR_RADIUS: f32 = 11.0;
/// Indicator stroke (UI-620: 2 px).
const INDICATOR_STROKE: f32 = 2.0;

/// Demo-private element keys for the boxes this module owns (they are not library parts, so they are not
/// in `ramka::keys`; the demo already keys `root`/`page` the same way).
mod ids {
    pub const DOCK: &str = "viewer/slides-dock";
    pub const PLACARD: &str = "viewer/placard";
    pub const CAPTION_BLOCK: &str = "viewer/caption-block";
    pub const SPACER_START: &str = "viewer/spacer-start";
    pub const SPACER_END: &str = "viewer/spacer-end";
    pub const INDICATOR: &str = "viewer/strip-indicator";

    pub fn media_outline(index: usize) -> String {
        format!("viewer/media-outline-{index}")
    }
}

/// Resolved geometry for one build (window space, px).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Geometry {
    vw: f32,
    vh: f32,
    md: bool,
    snug: bool,
    top: f32,
    bottom: f32,
    inline: f32,
    gap: f32,
    media_radius: f32,
    show_strip: bool,
    strip_docked: bool,
}

/// One item's display metadata, from the fixture's item table (ICR D-VIEWER-3 / D-FIXTURES-1).
#[derive(Clone, Debug, PartialEq)]
struct ItemMeta {
    id: String,
    width: f64,
    height: f64,
    caption: String,
    alt: String,
}

fn item_meta(kind: crate::fixtures::FixtureKind, index: usize) -> ItemMeta {
    let m = crate::fixtures::item_meta(kind, index);
    ItemMeta {
        id: m.id,
        width: f64::from(m.width),
        height: f64::from(m.height),
        caption: m.caption,
        alt: m.alt,
    }
}

/// The live slides layout (UI-616): the skin merges the stored preference with the toggle (ICR D-VIEWER-1).
fn slides_layout(s: &DemoApp) -> SlidesLayout {
    s.skin.slides_layout()
}

/// The letterbox bottom band (UI-609): 138 with a mounted strip, 72 ≥md without one, 64 <md.
fn bottom_inset(md: bool, show_strip: bool, thumbnails: Thumbnails) -> f32 {
    if show_strip && thumbnails == Thumbnails::Always {
        INSET_BOTTOM_STRIP
    } else if md {
        if show_strip {
            INSET_BOTTOM_STRIP
        } else {
            INSET_BOTTOM_SOLO_MD
        }
    } else {
        INSET_BOTTOM_SM
    }
}

/// The slides scrollport (= viewport, UI-608/610). `cx.layout_size("root")` settles inside the commit;
/// the measured Content box covers the runs before that (the demo root is the frozen "root" key, S6).
fn viewport<S: 'static>(lb: &Lb<'_, S>, cx: &Cx<S>) -> (f32, f32) {
    if let Some([w, h]) = cx.layout_size("root")
        && w > 0.0
        && h > 0.0
    {
        return (w, h);
    }
    if let Some(rect) = lb.layout(keys::content()) {
        return (rect[2], rect[3]);
    }
    (0.0, 0.0)
}

/// UI-610 slide width: the scrollport for bleed (and snug <md), otherwise the snug aspect width.
fn slide_width(geometry: &Geometry, meta: &ItemMeta) -> f32 {
    if geometry.snug && geometry.md {
        let ratio = if meta.height > 0.0 {
            meta.width / meta.height
        } else {
            16.0 / 9.0
        };
        let content_height = (geometry.vh - geometry.top - geometry.bottom).max(0.0);
        let by_aspect = f64::from(content_height) * ratio;
        let cap = f64::from((geometry.vw - 2.0 * SNUG_INLINE).max(0.0));
        by_aspect.min(cap) as f32
    } else {
        geometry.vw.max(0.0)
    }
}

fn backdrop_fill(kind: BackdropKind, tokens: Tokens) -> Color {
    match kind {
        BackdropKind::Solid => tokens.backdrop,
        // UI-607's scrim (lightbox-demo-backdrop-light): rgba(255,255,255,.9) / rgba(0,0,0,.9).
        BackdropKind::Scrim => tokens.page_bg.alpha(0.9),
    }
}

/// Thumbnail pixels for item `index` (the same file as the viewer media, UI-620).
fn pixels_at(s: &DemoApp, index: usize) -> Option<Pixels> {
    // AT-L16/PLH-010: the destination media is still loading while the trigger thumbnail exists.
    if s.images
        .pending_destination
        .is_some_and(|(pending, _)| pending == index)
    {
        return None;
    }
    photo_pixels_at(s, index)
}

/// The loaded asset itself, ignoring the PLH pending-destination hook (the trigger thumbnail source).
fn photo_pixels_at(s: &DemoApp, index: usize) -> Option<Pixels> {
    s.images
        .photos
        .get(index)
        .map(|image| image.pixels().clone())
}

/// PLH source: items without a trigger (12–13) use the "+2" tile's image; others their own trigger
/// thumbnail (UI-611: "others use the trigger thumbnail as placeholder").
fn placeholder_at(s: &DemoApp, index: usize) -> Option<Pixels> {
    match PHOTOS.get(index) {
        Some(photo) if !photo.has_trigger => photo_pixels_at(s, 11),
        _ => photo_pixels_at(s, index),
    }
}

struct Slider<'a> {
    lb: &'a Lb<'a, DemoApp>,
    geometry: Geometry,
    widths: Vec<f32>,
    metas: Vec<ItemMeta>,
    images: Vec<Option<Pixels>>,
    placeholders: Vec<Option<Pixels>>,
    zoom_props: ZoomProps,
    tokens: Tokens,
    spacers: Option<(f32, f32)>,
    count: usize,
    show_strip: bool,
    zoomed: bool,
    /// UI-624 snug neighbour dim (inactive items, snug md only).
    dim: Option<ItemDim>,
}

impl Slider<'_> {
    fn slide(&self, index: usize, item_view: &ramka::core::ItemView) -> El {
        let lb = self.lb;
        let geometry = &self.geometry;
        let meta = &self.metas[index];
        let width = self.widths[index];

        let mut media = parts::media(lb, index)
            .size(meta.width as f32, meta.height as f32)
            .alt(meta.alt.clone())
            .radius(geometry.media_radius);
        if let Some(pixels) = &self.images[index] {
            media = media.image(pixels);
        }
        if let Some(pixels) = &self.placeholders[index] {
            media = media.placeholder(pixels);
        }
        if geometry.media_radius > 0.0 {
            // UI-611: inset 0.5 px hairline following the radius, above the image.
            media = media.child(
                rune::el()
                    .key(ids::media_outline(index))
                    .absolute(0.0, 0.0)
                    .w_full()
                    .h_full()
                    .radius(geometry.media_radius)
                    .border(MEDIA_HAIRLINE, self.tokens.hairline)
                    .a11y_hidden(),
            );
        }

        let mut item = parts::item(lb, index)
            .id(ItemId::new(&meta.id))
            .role_description("slide")
            .child(
                parts::zoom(lb, index)
                    .props(self.zoom_props)
                    .child(media.el())
                    .el(),
            );
        // AT-C03: an item with no caption registers none (the library fixture's first item), unlike
        // `caption=""` (a registered empty caption, which suppresses the consumer fallback).
        if !meta.caption.is_empty() {
            item = item.caption(meta.caption.clone());
        }
        if !self.show_strip {
            // UI-304: with a tablist the thumbnail names the tabpanel; without one the item names itself.
            item = item.label(format!("{} of {}", index + 1, self.count));
        }
        if let Some(dim) = self.dim {
            // UI-624: inactive snug cards dim (transitioned opacity × untransitioned filter opacity, blur).
            item = item.with_state(move |el, view: &ramka::core::ItemView| {
                if view.active {
                    el
                } else {
                    let el = el.opacity(dim.opacity * dim.filter_opacity);
                    if dim.blur > 0.0 {
                        el.blur(dim.blur)
                    } else {
                        el
                    }
                }
            });
        }

        let mut slide = parts::slide(lb, index)
            .width(width)
            .child(item.el())
            .el()
            .pt(geometry.top)
            .pb(geometry.bottom);
        // UI-609: bleed pads each slide inline; snug uses the width formula only.
        if geometry.inline > 0.0 {
            slide = slide.pl(geometry.inline).pr(geometry.inline);
        }

        // UI-622/625: while zoomed, the snug active card (and its zoomed media) is raised above the
        // neighbours. The track child is the slide itself, or its spacer wrapper.
        let raised = self.geometry.snug && self.geometry.md && self.zoomed && item_view.active;

        // UI-610: snug desktop end spacers are track children, and the 20 px flex gap sits between a
        // spacer and its slide, so the pair is wrapped in one gap-carrying row.
        match self.spacers {
            Some((start, end)) if index == 0 || index + 1 == self.count => {
                let mut row = rune::row().gap(geometry.gap).h_full();
                if index == 0 {
                    row = row.child(rune::el().key(ids::SPACER_START).w(start).h_full());
                }
                row = row.child(slide);
                if index + 1 == self.count {
                    row = row.child(rune::el().key(ids::SPACER_END).w(end).h_full());
                }
                row.paint_order(if raised { 1 } else { 0 })
            }
            _ => slide.paint_order(if raised { 1 } else { 0 }),
        }
    }
}

/// Strip dock contents or RTL placard strip (UI-619), 72 × 72 thumbs, gap 10, 40 px mask, 82 × 82
/// indicator (UI-620). The strip is mounted whenever the gallery has one (`show_strip`), even below the
/// breakpoint with `thumbnails="desktop"`: there it is hidden, takes no space and is inert, keeping Items
/// tabpanels.
struct ThumbStrip<'a> {
    lb: &'a Lb<'a, DemoApp>,
    count: usize,
    metas: &'a [ItemMeta],
    images: &'a [Option<Pixels>],
    visible: bool,
    tokens: Tokens,
    /// UI-620: the skin's strip fade (0 until positioned, then 200 ms ease-out).
    opacity: f32,
}

impl ThumbStrip<'_> {
    fn build(self, cx: &mut Cx<DemoApp>) -> El {
        let mut strip = parts::thumbnail_strip(self.lb);
        let mut track = parts::thumbnail_strip_track(self.lb)
            .gap(THUMB_GAP)
            .label("Photo thumbnails");
        for index in 0..self.count {
            let mut thumb = parts::thumbnail(self.lb, index)
                .size(THUMB_SIZE, THUMB_SIZE)
                .radius(THUMB_RADIUS)
                .label(self.metas[index].alt.clone());
            if let Some(pixels) = &self.images[index] {
                thumb = thumb.image(pixels);
            }
            track = track.child(thumb.build(cx));
        }
        strip = strip.child(track.build(cx));
        // UI-620: the stationary midline square, above the thumbs, non-interactive.
        strip = strip.child(
            rune::el()
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .center()
                .a11y_hidden()
                .child(
                    rune::el()
                        .key(ids::INDICATOR)
                        .size(INDICATOR_SIZE, INDICATOR_SIZE)
                        .radius(INDICATOR_RADIUS)
                        .border(INDICATOR_STROKE, self.tokens.indicator),
                ),
        );

        let strip_opacity = self.opacity;
        let mut root = strip
            .with_state(move |el, strip: &StripView| {
                // UI-620: padding-block 5 (82 total) and the 40 px smoothstep mask on both inline ends.
                // CSS -webkit-mask-image stops 0/.156/.5/.844/1 at 0/25/50/75/100 % of the fade are
                // exactly smoothstep, which clip_fade evaluates.
                let el = el
                    .py(STRIP_PAD_BLOCK)
                    .clip_fade(STRIP_MASK, 0.0, STRIP_MASK, 0.0);
                // UI-620/STY: hidden until the track has been positioned, then the skin's 200 ms fade-in.
                if strip.positioned {
                    el.opacity(strip_opacity)
                } else {
                    el.opacity(0.0)
                }
            })
            .build(cx);

        if !self.visible {
            // UI-609/619: hidden md:block — out of flow, no space, no paint, no focus, no a11y.
            root = root
                .absolute(0.0, 0.0)
                .py(0.0)
                .h(0.0)
                .opacity(0.0)
                .inert()
                .a11y_hidden();
        }
        root
    }
}

/// UI-619: full-width dock pinned to the scrollport's bottom, padding inline 12 and bottom 16 + safe;
/// z 2 within Slides (UI-622/625: 0 while zoomed so the raised media paints over the fading strip).
fn dock(strip: El, zoomed: bool, safe_bottom: f32, vis: ChromeVisibility) -> El {
    let el = rune::el()
        .key(ids::DOCK)
        .pin(
            Some(0.0),
            None,
            Some(0.0),
            Some(DOCK_PAD_BOTTOM + safe_bottom),
        )
        .w_full()
        .px(DOCK_PAD_INLINE)
        .h_fit()
        .paint_order(if zoomed { 0 } else { 2 })
        .opacity(vis.opacity)
        .child(strip);
    if vis.visible { el } else { el.inert() }
}

#[allow(clippy::too_many_arguments)]
fn placard<'a>(
    lb: &'a Lb<'a, DemoApp>,
    cx: &mut Cx<DemoApp>,
    geometry: &Geometry,
    tokens: Tokens,
    safe_bottom: f32,
    thumbnails: Thumbnails,
    strip: Option<El>,
    counter_sr_only: bool,
    library_counter: bool,
    caption_fallback: Option<&'static str>,
    zoomed: bool,
    vis: ChromeVisibility,
) -> El {
    let count = lb.view().item_count;
    let max_width = (geometry.vw - 2.0 * PLACARD_PAD_INLINE).max(0.0);

    let mut block = rune::col()
        .key(ids::CAPTION_BLOCK)
        .items_center()
        .max_w(max_width);
    let mut caption = parts::caption(lb);
    if let Some(fallback) = caption_fallback {
        caption = caption.fallback(fallback);
    }
    block = block.child(
        caption
            .style(move |el| {
                el.font(TextStyle::new(13.0, 500.0).lh(16.25))
                    .color(tokens.caption_text)
                    .align(Align::Center)
                    .truncate()
                    .max_w(max_width)
            })
            .build(cx),
    );
    // The library fixture mounts `<Lightbox.Counter/>` without a formatter (AT-C01: "1 / 12", "1 / 0");
    // the galleries use the demo's `{current} of {total}` copy (UI-618).
    if count > 1 || library_counter {
        let mut counter = parts::counter(lb);
        if !library_counter {
            counter = counter.format(|current, total| format!("{current} of {total}"));
        }
        block = block.child(
            counter
                .style(move |el| {
                    let el = el
                        .font(TextStyle::new(11.0, 400.0).lh(13.75).features("'tnum' 1"))
                        .color(tokens.counter_text);
                    if counter_sr_only {
                        // UI-618: present for AT, visually hidden the way ramka's `sr-only` is (1 px,
                        // clipped, out of flow). Not `opacity: 0`: Rune drops fully transparent nodes
                        // from the accessibility tree, and the counter is a live region; the glyphs
                        // are painted transparent instead (CSS `clip: rect(0 0 0 0)` paints nothing).
                        el.absolute(0.0, 0.0)
                            .size(1.0, 1.0)
                            .clip_soft(0.0)
                            .color(rune::Color::TRANSPARENT)
                    } else {
                        el
                    }
                })
                .build(cx),
        );
    }

    let mut placard = rune::col()
        .key(ids::PLACARD)
        .pin(Some(0.0), None, Some(0.0), Some(0.0))
        .items_center()
        .px(PLACARD_PAD_INLINE)
        .paint_order(if zoomed { 0 } else { 30 })
        .opacity(vis.opacity);
    if !vis.visible {
        placard = placard.inert();
    }

    if !geometry.show_strip {
        // UI-618 solo: the placard centres itself in the (symmetric) bottom band.
        let band = bottom_inset(geometry.md, false, thumbnails) + safe_bottom;
        placard = placard
            .h(band)
            .justify_center()
            .pb(safe_bottom)
            .child(block);
    } else if geometry.strip_docked {
        // UI-618: reserve the docked strip row above the caption.
        let pad = if thumbnails == Thumbnails::Always || geometry.md {
            PLACARD_PAD_BOTTOM
        } else {
            PLACARD_PAD_BOTTOM_SM
        };
        placard = placard.pb(pad + safe_bottom).child(block);
    } else {
        // UI-619 RTL: the strip follows the caption inside the placard, 12 px below it.
        placard = placard
            .pb(PLACARD_PAD_BOTTOM_SM + safe_bottom)
            .gap(PLACARD_GAP);
        placard = placard.child(block);
        if let Some(strip) = strip {
            placard = placard.child(strip);
        }
    }
    placard
}

/// The library fixture's Previous/Next buttons (`L/lightbox.test.tsx:202-203`: `<LightboxPrevious>` and
/// `<LightboxNext>` as Content children). AT-B01 drives their activation and disabled states.
fn mini_nav(lb: &Lb<'_, DemoApp>, cx: &mut Cx<DemoApp>, tokens: Tokens) -> El {
    let style = move |el: El, state: &parts::ButtonState| {
        let mut el = el.size(36.0, 36.0).radius(18.0).fill(tokens.page_bg);
        if state.disabled {
            el = el.opacity(0.3);
        }
        el
    };
    rune::row()
        .key("viewer/mini-nav")
        .pin(Some(12.0), None, None, Some(12.0))
        .gap(8.0)
        .paint_order(31)
        .child(parts::previous(lb).label("Previous").style(style).build(cx))
        .child(parts::next(lb).label("Next").style(style).build(cx))
}

/// The library fixture's focusable sidebar (AT-K05): inside Content, outside the Stage. Keys on it are
/// page keys (`FocusTarget::Other`), so arrows do not navigate and `+` is swallowed without zooming.
fn mini_sidebar(tokens: Tokens) -> El {
    rune::el()
        // A consumer control inside Content: the core knows it is inside the dialog, and (with the
        // Stage mounted) outside the Stage, exactly like ramka's React-tree containment.
        .key(keys::control(ramka::core::ControlId::Custom(9)))
        .label("Mini sidebar")
        .focusable(true)
        .absolute(12.0, 64.0)
        .size(120.0, 32.0)
        .radius(8.0)
        .fill(tokens.page_bg)
        .paint_order(31)
        .child(rune::text("Sidebar").color(tokens.caption_text))
}

/// The library fixture's focusable text field (AT-K07): mapped to `FocusTarget::TextField` by
/// [`keys::text_field`], so every key but Escape is left to the typing surface.
fn mini_text_field(tokens: Tokens) -> El {
    rune::el()
        .key(keys::text_field())
        .label("Mini text field")
        .role("textbox")
        .focusable(true)
        .absolute(12.0, 104.0)
        .size(200.0, 32.0)
        .radius(8.0)
        .fill(tokens.page_bg)
        .paint_order(31)
        .child(rune::text("Type here").color(tokens.caption_text))
}

/// F-RTL-HANDLE's in-viewer overlay (ICR D-FIXTURES-4, `rtl-demos.tsx:64-81`): "First" / "Photo 4" / "Last"
/// call `handle.goTo(items[0|3|5])`; the row is LTR inside the RTL viewer, pinned 12 px from Content's top.
fn rtl_goto_row(tokens: Tokens) -> El {
    let ids = crate::fixtures::item_ids(crate::fixtures::FixtureKind::RtlHandle);
    let mut row = rune::row()
        .key("viewer/goto-row")
        .pin(Some(0.0), Some(12.0), Some(0.0), None)
        .justify_center()
        .gap(8.0)
        .paint_order(40)
        .dir(rune::Direction::Ltr);
    for (index, label) in [(0usize, "First"), (3, "Photo 4"), (5, "Last")] {
        let item = ids[index].clone();
        row = row.child(
            rune::el()
                .key(format!("viewer/goto-{index}"))
                .role("button")
                .label(label)
                .focusable(true)
                .px(12.0)
                .py(6.0)
                .radius(8.0)
                .fill(tokens.page_bg)
                .child(rune::text(label).color(tokens.caption_text))
                .on_press(move |s: &mut DemoApp| s.lb.handle().go_to(item.clone())),
        );
    }
    row
}

/// UI-710: the media boxes of the frame on screen now, for the layout toggle's outgoing crossfade frame
/// (content-relative rects = layout box + track translate; the toggle is hidden while zoomed or pulling, so no
/// zoom/pull transform applies). Opacity is the item's UI-624 dim at this instant.
pub fn ghost_frame(s: &DemoApp) -> Vec<GhostMedia> {
    let view = s.lb.view();
    let pass = s.lb.published_pass();
    let layout = |key: &str| {
        pass.layouts
            .iter()
            .find(|(k, _)| k == key)
            .and_then(|(_, r)| *r)
    };
    let origin = layout(keys::content()).unwrap_or([0.0; 4]);
    let md = origin[2] >= BREAKPOINT_MD;
    let snug = s.skin.slides_layout() == SlidesLayout::Snug;
    let dim = (snug && md).then(|| s.skin.neighbour_dim());
    let track = view.slides.track_translate_x as f32;
    view.items
        .iter()
        .filter(|it| it.visible)
        .filter_map(|it| {
            let r = layout(&keys::media(it.index))?;
            let opacity = match (it.active, dim) {
                (false, Some(d)) => d.opacity * d.filter_opacity,
                _ => 1.0,
            };
            let rect = [r[0] - origin[0] + track, r[1] - origin[1], r[2], r[3]];
            (rect[0] + rect[2] > 0.0 && rect[0] < origin[2]).then_some(GhostMedia {
                index: it.index,
                rect,
                opacity,
                radius: if md { MEDIA_RADIUS_MD } else { 0.0 },
            })
        })
        .collect()
}

/// UI-710: the outgoing frame of the layout crossfade, re-rendered from [`ghost_frame`].
fn layout_ghost(s: &DemoApp, ghost: &[GhostMedia]) -> El {
    let mut el = rune::el()
        .key("demo/layout-ghost")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .a11y_hidden();
    for g in ghost {
        let Some(pixels) = pixels_at(s, g.index) else {
            continue;
        };
        el = el.child(
            rune::el()
                .absolute(g.rect[0], g.rect[1])
                .w(g.rect[2])
                .h(g.rect[3])
                .clip_rounded(g.radius)
                .opacity(g.opacity)
                .child(
                    rune::el()
                        .w_full()
                        .h_full()
                        .pixels_fit(&pixels, rune::SurfaceFit::Fill),
                ),
        );
    }
    el
}

/// The viewer (`Lightbox.Portal` ⊃ Backdrop + Content{top chrome, Slides, placard, dock}). Called only
/// while `LightboxState::is_mounted()` (`gallery::gallery`).
pub fn viewer<'a>(s: &DemoApp, lb: &'a Lb<'a, DemoApp>, cx: &mut Cx<DemoApp>) -> El {
    let view = lb.view();
    let tokens = theme::tokens(cx.system_dark());
    let safe = cx.safe_area();
    let (vw, vh) = viewport(lb, cx);
    let md = vw >= BREAKPOINT_MD;

    let gallery = &s.fixture.gallery;
    let count = view.item_count;
    let is_mini = matches!(s.fixture.kind, crate::fixtures::FixtureKind::Mini(_));
    let has_stage = s.fixture.config.has_stage;
    let show_strip = gallery.thumbnails != Thumbnails::Never && count > 1;
    let strip_visible = show_strip && (gallery.thumbnails == Thumbnails::Always || md);
    let snug = slides_layout(s) == SlidesLayout::Snug;
    let strip_docked = view.dir == Dir::Ltr;
    let zoomed = view.content.zoomed;
    // UI-621…623: the skin's 200 ms hide recipe (ICR D-SKIN-1).
    let top_vis = s.skin.top_chrome(md);
    let bottom_vis = s.skin.bottom_chrome();

    let geometry = Geometry {
        vw,
        vh,
        md,
        snug,
        top: (if md { 72.0 } else { 64.0 }) + safe[0],
        bottom: bottom_inset(md, show_strip, gallery.thumbnails) + safe[2],
        inline: if md {
            if snug { 0.0 } else { BLEED_INLINE_MD }
        } else {
            0.0
        },
        gap: if snug {
            GAP_SNUG
        } else if md {
            0.0
        } else {
            GAP_BLEED_SM
        },
        media_radius: if md { MEDIA_RADIUS_MD } else { 0.0 },
        show_strip,
        strip_docked,
    };

    let metas: Vec<ItemMeta> = (0..count).map(|i| item_meta(s.fixture.kind, i)).collect();
    let images: Vec<Option<Pixels>> = (0..count).map(|i| pixels_at(s, i)).collect();
    let placeholders: Vec<Option<Pixels>> = (0..count).map(|i| placeholder_at(s, i)).collect();
    let widths: Vec<f32> = metas
        .iter()
        .map(|meta| slide_width(&geometry, meta))
        .collect();
    let spacers = if geometry.snug && geometry.md && !widths.is_empty() {
        let start = (geometry.vw - widths[0]) / 2.0 - geometry.gap;
        let end = (geometry.vw - widths[count - 1]) / 2.0 - geometry.gap;
        Some((start.max(0.0), end.max(0.0)))
    } else {
        None
    };

    let slider = Slider {
        lb,
        geometry,
        widths,
        metas: metas.clone(),
        images: images.clone(),
        placeholders,
        zoom_props: ZoomProps {
            max_zoom: Some(gallery.max_zoom),
            ..ZoomProps::default()
        },
        tokens,
        spacers,
        count,
        show_strip,
        zoomed,
        dim: (geometry.snug && geometry.md).then(|| s.skin.neighbour_dim()),
    };

    // On ramka.dev the strip's tabs are inside the slides scrollport; once they hide while zoomed the
    // scroller has no focusable descendant and Chrome makes it a Tab stop after Close (live:
    // `tools/live/probe-f04.mjs`, zoomed Tab cycle Zoom out → Zoom in → Close → "Full-size images").
    let strip_tabbable = show_strip && strip_visible && bottom_vis.visible;
    let slides = parts::slides(lb)
        .gap(geometry.gap)
        .tab_stop(show_strip && zoomed && !strip_tabbable)
        // Zoomed on a phone the top row is hidden too: the scroller is the only stop (AT-F05).
        .only_tab_stop(!top_vis.visible)
        .label("Full-size images")
        .role_description("carousel")
        .slide(move |index, item_view| slider.slide(index, item_view))
        .build(cx)
        .paint_order(if zoomed { 10 } else { 0 });
    // AT-K05: the optional Stage scopes gallery keys/zoom/pull; the slides stay its only child.
    let slides = if has_stage {
        parts::stage(lb).child(slides).build(cx)
    } else {
        slides
    };

    // UI-625: the top row paints above zoomed media (z 30) at every width.
    let mut chrome = crate::gallery::chrome::top_chrome(s, lb, cx)
        .paint_order(30)
        .opacity(top_vis.opacity);
    if !top_vis.visible {
        chrome = chrome.inert();
    }

    let strip = if show_strip {
        Some(
            ThumbStrip {
                lb,
                count,
                metas: &metas,
                images: &images,
                visible: strip_visible,
                tokens,
                opacity: s.skin.strip_opacity(),
            }
            .build(cx),
        )
    } else {
        None
    };

    let mut dock_el: Option<El> = None;
    let mut placard_strip: Option<El> = None;
    match (strip, strip_docked) {
        (Some(strip), true) => {
            let mut vis = bottom_vis;
            vis.opacity *= s.skin.dock_opacity();
            dock_el = Some(dock(strip, zoomed, safe[2], vis));
        }
        (Some(strip), false) => placard_strip = Some(strip),
        (None, _) => {}
    }

    // UI-618: the counter is sr-only wherever the strip shows position (always) and at md+ in every
    // gallery (the reference class list is "sr-only" / "md:sr-only").
    let counter_sr_only = (show_strip && gallery.thumbnails == Thumbnails::Always) || md;
    let placard_el = placard(
        lb,
        cx,
        &geometry,
        tokens,
        safe[2],
        gallery.thumbnails,
        placard_strip,
        counter_sr_only,
        is_mini,
        is_mini.then_some("X"),
        zoomed,
        bottom_vis,
    );

    let mut content = parts::content(lb).label(gallery.aria_label.clone());
    // The library fixture's focusable sidebar lives inside Content but outside the Stage (AT-K05); it
    // comes before the chrome so it is the first non-Content focusable the harness can find.
    if is_mini && has_stage {
        content = content.child(mini_sidebar(tokens));
    }
    if is_mini
        && matches!(
            s.fixture.kind,
            crate::fixtures::FixtureKind::Mini(crate::fixtures::MiniSpec {
                text_field: true,
                ..
            })
        )
    {
        content = content.child(mini_text_field(tokens));
    }
    content = content.child(chrome);
    if s.fixture.kind == crate::fixtures::FixtureKind::RtlHandle {
        content = content.child(rtl_goto_row(tokens));
    }
    // UI-710: the layout toggle's 250 ms crossfade, the browser's default root View Transition (`0.25s ease`,
    // `mix-blend-mode: plus-lighter`): the new slides fade in over the outgoing frame's media boxes, additively
    // (`dissolve`). The wrapper is always present so the slides never reparent.
    let crossfade = s.skin.layout_crossfade();
    // AT-B05: the library fixture can inset the Slides area inside Content, leaving a scrim band.
    let inset = if matches!(
        s.fixture.kind,
        crate::fixtures::FixtureKind::Mini(crate::fixtures::MiniSpec { inset: true, .. })
    ) {
        48.0
    } else {
        0.0
    };
    let mut layout_stage = if inset > 0.0 {
        rune::el()
            .key("demo/layout-stage")
            .absolute(inset, inset)
            .size((vw - 2.0 * inset).max(0.0), (vh - 2.0 * inset).max(0.0))
    } else {
        rune::el()
            .key("demo/layout-stage")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
    }
    .dissolve()
    .paint_order(if zoomed { 10 } else { 0 });
    // A Stage has no intrinsic height (`grow(1)`): give it the layout box it fills.
    let slides = if has_stage {
        rune::col().w_full().h_full().child(slides)
    } else {
        slides
    };
    match crossfade {
        Some(cf) => {
            layout_stage = layout_stage
                .child(slides.opacity(cf.new_opacity))
                .child(layout_ghost(s, s.skin.layout_ghost()).opacity(cf.old_opacity));
        }
        None => layout_stage = layout_stage.child(slides),
    }
    content = content.child(layout_stage);
    if let Some(dock) = dock_el {
        content = content.child(dock);
    }
    content = content.child(placard_el);
    if is_mini {
        // The library test fixture's `<LightboxPrevious>` / `<LightboxNext>` (AT-B01).
        content = content.child(mini_nav(lb, cx, tokens));
    }
    let content = content.build(cx);

    let backdrop = parts::backdrop(lb)
        .fill(backdrop_fill(gallery.backdrop, tokens))
        .build(cx);

    parts::layer(lb)
        .dir(view.dir)
        .label(gallery.aria_label.clone())
        .child(backdrop)
        .child(content)
        .build(cx)
}

#[cfg(test)]
mod tests {
    use ramka::LightboxState;
    use ramka::core::{ContentView, Dir, ItemView, LightboxConfig, StripView, ViewState};
    use rune::{Cx, El, Env, Runtime};

    use super::*;
    use crate::Images;
    use crate::fixtures::{Fixture, FixtureKind, GalleryOptions};
    use crate::gallery::skin::{Prefs, Skin};

    fn fixture(item_count: usize, thumbnails: Thumbnails, layout_toggle: bool) -> Fixture {
        Fixture {
            kind: FixtureKind::Home,
            item_count,
            config: LightboxConfig::default(),
            gallery: GalleryOptions {
                aria_label: "ramka demo gallery".to_string(),
                preload: 3,
                max_zoom: 6.0,
                thumbnails,
                zoom_controls: true,
                pull_to_close: true,
                backdrop: BackdropKind::Solid,
                layout_toggle,
                dir: Dir::Ltr,
            },
        }
    }

    fn app(view: ViewState, fixture: Fixture, layout: SlidesLayout) -> DemoApp {
        let prefs = Prefs {
            slides_layout: layout,
        };
        DemoApp {
            lb: LightboxState::for_test(view),
            skin: Skin::at_rest(&fixture, &prefs),
            fixture,
            images: Images::default(),
            prefs,
        }
    }

    fn view_fn(s: &DemoApp, cx: &mut Cx<DemoApp>) -> El {
        let lb = Lb::begin(&s.lb, |s: &mut DemoApp| &mut s.lb, cx);
        let viewer = viewer(s, &lb, cx);
        lb.finish(cx);
        rune::el().key("root").w_full().h_full().child(viewer)
    }

    /// An open snug homepage view (UI-630) with `count` items; the first three mount content.
    fn open_view(count: usize, dir: Dir, pad: f64) -> ViewState {
        let items = (0..count)
            .map(|index| ItemView {
                index,
                visible: index < 3,
                active: index == 0,
                role_tabpanel: true,
                ..ItemView::default()
            })
            .collect();
        ViewState {
            mounted: true,
            open: true,
            dir,
            active_index: 0,
            item_count: count,
            items,
            caption: Some("Golden hour in the meadow".into()),
            counter: (1, count),
            strip: StripView {
                pad_start: pad,
                pad_end: pad,
                positioned: true,
                ..StripView::default()
            },
            content: ContentView::default(),
            skin: ramka::core::SkinView {
                content_opacity: 1.0,
                backdrop_opacity: 1.0,
                transitions_held: false,
            },
            ..ViewState::default()
        }
    }

    fn runtime(s: DemoApp, size: (f32, f32)) -> Runtime<DemoApp> {
        let mut rt = Runtime::new(s, view_fn, size, Env::new(false, 1.0));
        rt.check_live_only(false);
        // The measure loop settles inside these commits (SPIKES S6); three frames leave margin.
        rt.frame(0.0);
        rt.frame(0.0);
        rt.frame(0.0);
        rt
    }

    fn rect(rt: &Runtime<DemoApp>, key: &str) -> [f32; 4] {
        rt.presented(key)
            .unwrap_or_else(|| panic!("missing key {key}"))
            .0
    }

    fn opacity(rt: &Runtime<DemoApp>, key: &str) -> f32 {
        rt.presented(key)
            .unwrap_or_else(|| panic!("missing key {key}"))
            .1
    }

    fn info(rt: &Runtime<DemoApp>, key: &str) -> rune::ElementInfo {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing key {key}"))
    }

    fn approx(actual: [f32; 4], expected: [f64; 4], tol: f64) {
        for i in 0..4 {
            assert!(
                (f64::from(actual[i]) - expected[i]).abs() <= tol,
                "component {i}: {actual:?} != {expected:?}"
            );
        }
    }

    fn pass_has_strip(rt: &Runtime<DemoApp>) -> bool {
        rt.state.lb.published_pass().has_strip
    }

    /// UI-630: 1280 × 720, snug index 0 — slide widths, leading/trailing spacers, media box, radius,
    /// placard caption, sr-only counter, docked strip cosmetics.
    #[test]
    fn ui_630_snug_desktop_viewer_geometry() {
        let s = app(
            open_view(14, Dir::Ltr, 592.0),
            fixture(14, Thumbnails::Always, true),
            SlidesLayout::Snug,
        );
        let rt = runtime(s, (1280.0, 720.0));

        assert_eq!(rect(&rt, keys::portal()), [0.0, 0.0, 1280.0, 720.0]);
        assert_eq!(rect(&rt, keys::layer()), [0.0, 0.0, 1280.0, 720.0]);
        assert_eq!(rect(&rt, keys::content()), [0.0, 0.0, 1280.0, 720.0]);

        // Content box 510, w(r) = min(1216, 510·r); spacers 428.75 / 365 (UI-630).
        approx(
            rect(&rt, &keys::slide(0)),
            [448.75, 0.0, 382.5, 720.0],
            0.02,
        );
        approx(
            rect(&rt, &keys::slide(1)),
            [851.25, 0.0, 764.761, 720.0],
            0.02,
        );
        approx(
            rect(&rt, &keys::slide(13)),
            [8474.678, 0.0, 510.0, 720.0],
            0.02,
        );
        approx(
            rect(&rt, ids::SPACER_START),
            [0.0, 0.0, 428.75, 720.0],
            0.02,
        );
        approx(rect(&rt, keys::track()), [0.0, 0.0, 9369.678, 720.0], 0.02);

        // Letterbox: media #0 = x 448.75–831.25, y 72–582, radius 10 (UI-630/611).
        approx(
            rect(&rt, &keys::item(0)),
            [448.75, 72.0, 382.5, 510.0],
            0.02,
        );
        approx(
            rect(&rt, &keys::media(0)),
            [448.75, 72.0, 382.5, 510.0],
            0.02,
        );
        assert_eq!(info(&rt, &keys::media(0)).radius, 10.0);
        let outline = info(&rt, &ids::media_outline(0));
        assert_eq!(outline.border_color, Some(theme::tokens(false).hairline));
        approx(
            rect(&rt, &ids::media_outline(0)),
            [448.75, 72.0, 382.5, 510.0],
            0.02,
        );

        // Placard: caption line box y 593.75–610, counter sr-only (UI-618/630).
        assert_eq!(rect(&rt, ids::PLACARD), [0.0, 593.75, 1280.0, 126.25]);
        let caption = info(&rt, keys::caption());
        assert_eq!(caption.rect[1], 593.75);
        assert_eq!(caption.rect[3], 16.25);
        assert_eq!(caption.text.as_deref(), Some("Golden hour in the meadow"));
        assert_eq!(caption.role, "status");
        assert_eq!(caption.text_style.as_ref().unwrap().size, 13.0);
        assert_eq!(caption.text_style.as_ref().unwrap().weight, 500.0);
        assert_eq!(caption.text_style.as_ref().unwrap().line_height, 16.25);
        assert!(caption.truncate, "single-line ellipsis (UI-709)");
        assert!(caption.rect[2] <= 1280.0 - 24.0 + 0.01);
        let counter = info(&rt, keys::counter());
        assert_eq!(counter.text.as_deref(), Some("1 of 14"));
        assert_eq!(counter.role, "status");
        assert_eq!([counter.rect[2], counter.rect[3]], [1.0, 1.0]);

        // Dock + strip: root x 12–1268, y 622–704, pad 592/592, thumb 604–676 / 627–699,
        // indicator 599–681 / 622–704 (UI-630/620).
        approx(rect(&rt, ids::DOCK), [0.0, 622.0, 1280.0, 82.0], 0.02);
        approx(
            rect(&rt, keys::strip_root()),
            [12.0, 622.0, 1256.0, 82.0],
            0.02,
        );
        approx(rect(&rt, &keys::thumb(0)), [604.0, 627.0, 72.0, 72.0], 0.02);
        approx(rect(&rt, ids::INDICATOR), [599.0, 622.0, 82.0, 82.0], 0.02);
        assert!(
            (opacity(&rt, keys::strip_root()) - 1.0).abs() < 1e-6,
            "positioned strip is visible"
        );

        // Roles (UI-300/303/304/305, UI-307).
        let layer = info(&rt, keys::layer());
        assert_eq!(layer.role, "dialog");
        assert_eq!(layer.label.as_deref(), Some("ramka demo gallery"));
        let slides = info(&rt, keys::slides());
        assert_eq!(slides.role, "group");
        assert_eq!(slides.label.as_deref(), Some("Full-size images"));
        assert!(
            rt.accessibility_json().to_string().contains("carousel"),
            "aria-roledescription (UI-303)"
        );
        let item = info(&rt, &keys::item(0));
        assert_eq!(item.role, "tabpanel");
        assert_eq!(
            item.label, None,
            "the thumbnail tab names the tabpanel (UI-304)"
        );
        assert!(pass_has_strip(&rt));
    }

    /// UI-630: 412 × 839, snug index 0 — mobile content box, media, strip and caption numbers.
    #[test]
    fn ui_630_snug_mobile_viewer_geometry() {
        let s = app(
            open_view(14, Dir::Ltr, 158.0),
            fixture(14, Thumbnails::Always, true),
            SlidesLayout::Snug,
        );
        let rt = runtime(s, (412.0, 839.0));

        approx(rect(&rt, &keys::slide(0)), [0.0, 0.0, 412.0, 839.0], 0.02);
        approx(rect(&rt, &keys::item(0)), [0.0, 64.0, 412.0, 637.0], 0.02);
        approx(
            rect(&rt, &keys::media(0)),
            [0.0, 107.833, 412.0, 549.333],
            0.02,
        );
        assert_eq!(
            info(&rt, &keys::media(0)).radius,
            0.0,
            "edge-to-edge below md"
        );
        assert!(
            rt.presented(&ids::media_outline(0)).is_none(),
            "no hairline below md"
        );
        approx(rect(&rt, &keys::slide(1)), [432.0, 0.0, 412.0, 839.0], 0.02);

        approx(
            rect(&rt, keys::strip_root()),
            [12.0, 741.0, 388.0, 82.0],
            0.02,
        );
        approx(rect(&rt, &keys::thumb(0)), [170.0, 746.0, 72.0, 72.0], 0.02);
        approx(rect(&rt, ids::INDICATOR), [165.0, 741.0, 82.0, 82.0], 0.02);

        let caption = info(&rt, keys::caption());
        assert_eq!(caption.rect[1], 712.75);
        assert_eq!(caption.rect[3], 16.25);
        assert_eq!(
            caption.rect[1] + caption.rect[3],
            729.0,
            "UI-630 caption line box"
        );
    }

    /// UI-609/610: bleed — slide = scrollport, inline inset 48 px ≥md, no track gap ≥md; below md the
    /// 20 px gap is back and the desktop-only strip is mounted but hidden (no space, inert).
    #[test]
    fn ui_609_bleed_slide_geometry_and_inline_inset() {
        let desktop = app(
            open_view(14, Dir::Ltr, 592.0),
            fixture(14, Thumbnails::Desktop, false),
            SlidesLayout::Snug, // ignored: the layout toggle is off, so the prop default (bleed) wins
        );
        let rt = runtime(desktop, (1280.0, 720.0));
        approx(rect(&rt, &keys::slide(0)), [0.0, 0.0, 1280.0, 720.0], 0.02);
        approx(rect(&rt, &keys::item(0)), [48.0, 72.0, 1184.0, 510.0], 0.02);
        approx(
            rect(&rt, &keys::media(0)),
            [448.75, 72.0, 382.5, 510.0],
            0.02,
        );
        approx(
            rect(&rt, &keys::slide(1)),
            [1280.0, 0.0, 1280.0, 720.0],
            0.02,
        );
        assert!((opacity(&rt, keys::strip_root()) - 1.0).abs() < 1e-6);

        let mobile = app(
            open_view(14, Dir::Ltr, 158.0),
            fixture(14, Thumbnails::Desktop, false),
            SlidesLayout::Snug,
        );
        let rt = runtime(mobile, (412.0, 839.0));
        approx(rect(&rt, &keys::slide(0)), [0.0, 0.0, 412.0, 839.0], 0.02);
        approx(rect(&rt, &keys::item(0)), [0.0, 64.0, 412.0, 711.0], 0.02);
        approx(rect(&rt, &keys::slide(1)), [432.0, 0.0, 412.0, 839.0], 0.02);
        // `hidden md:block`: mounted (Items stay tabpanels) but zero-height, transparent and inert.
        assert!(pass_has_strip(&rt));
        let strip = info(&rt, keys::strip_root());
        assert!(strip.inert);
        assert_eq!(strip.rect[3], 0.0);
        assert_eq!(opacity(&rt, keys::strip_root()), 0.0);
        assert_eq!(info(&rt, &keys::item(0)).role, "tabpanel");
        // The placard reserves only 16 px below the md strip row; the counter shows below md.
        approx(rect(&rt, ids::PLACARD), [0.0, 793.0, 412.0, 46.0], 0.02);
        assert_eq!(info(&rt, keys::caption()).rect[1], 793.0);
    }

    /// UI-609/618 solo (no strip): symmetric desktop band (72 px), placard centred in it, and the
    /// item is a named group instead of a tabpanel.
    #[test]
    fn ui_609_618_solo_band_and_named_item() {
        let mut view = open_view(2, Dir::Ltr, 0.0);
        view.items[0].role_tabpanel = false;
        view.items[1].role_tabpanel = false;
        view.strip = StripView::default();
        let s = app(
            view,
            fixture(2, Thumbnails::Never, true),
            SlidesLayout::Snug,
        );
        let rt = runtime(s, (1280.0, 720.0));

        approx(rect(&rt, &keys::item(0)), [424.0, 72.0, 432.0, 576.0], 0.02);
        approx(
            rect(&rt, &keys::media(0)),
            [424.0, 72.0, 432.0, 576.0],
            0.02,
        );
        approx(rect(&rt, ids::PLACARD), [0.0, 648.0, 1280.0, 72.0], 0.02);
        // The caption is centred in the solo band; at md+ the counter is sr-only (UI-618).
        let caption = info(&rt, keys::caption());
        assert_eq!(caption.rect[1], 675.875);
        assert_eq!(caption.rect[3], 16.25);
        let counter = info(&rt, keys::counter());
        assert_eq!(counter.text.as_deref(), Some("1 of 2"));
        assert_eq!([counter.rect[2], counter.rect[3]], [1.0, 1.0]);
        assert!(
            rt.presented(keys::strip_root()).is_none(),
            "no strip mounted"
        );
        assert!(!pass_has_strip(&rt));
        let item = info(&rt, &keys::item(0));
        assert_eq!(item.role, "group");
        assert_eq!(item.label.as_deref(), Some("1 of 2"));
    }

    /// UI-619 RTL: the strip is rendered in the placard (12 px under the caption), not the dock.
    #[test]
    fn ui_619_rtl_strip_moves_into_the_placard() {
        let s = app(
            open_view(14, Dir::Rtl, 592.0),
            fixture(14, Thumbnails::Always, true),
            SlidesLayout::Snug,
        );
        let rt = runtime(s, (1280.0, 720.0));
        assert!(rt.presented(ids::DOCK).is_none(), "no sticky dock in RTL");
        approx(
            rect(&rt, keys::strip_root()),
            [12.0, 622.0, 1256.0, 82.0],
            0.02,
        );
        approx(rect(&rt, ids::PLACARD), [0.0, 593.75, 1280.0, 126.25], 0.02);
        let caption = info(&rt, keys::caption());
        assert_eq!(caption.rect[1], 593.75);
        assert_eq!(caption.rect[3], 16.25);
    }

    /// UI-607: the backdrop is the solid page colour, or the 90 % scrim for the photos fixture.
    #[test]
    fn ui_607_backdrop_tone_per_gallery_option() {
        let solid = runtime(
            app(
                open_view(14, Dir::Ltr, 592.0),
                fixture(14, Thumbnails::Always, true),
                SlidesLayout::Snug,
            ),
            (1280.0, 720.0),
        );
        assert_eq!(
            info(&solid, keys::backdrop()).fill,
            theme::tokens(false).backdrop
        );

        let mut photos = fixture(14, Thumbnails::Always, true);
        photos.gallery.backdrop = BackdropKind::Scrim;
        let scrim = runtime(
            app(open_view(14, Dir::Ltr, 592.0), photos, SlidesLayout::Snug),
            (1280.0, 720.0),
        );
        assert_eq!(
            info(&scrim, keys::backdrop()).fill,
            theme::tokens(false).page_bg.alpha(0.9)
        );
    }

    /// UI-620/STY: the strip stays hidden until the track has been positioned.
    #[test]
    fn ui_620_strip_waits_for_positioned() {
        let mut view = open_view(14, Dir::Ltr, 592.0);
        view.strip.positioned = false;
        let s = app(
            view,
            fixture(14, Thumbnails::Always, true),
            SlidesLayout::Snug,
        );
        let rt = runtime(s, (1280.0, 720.0));
        assert_eq!(opacity(&rt, keys::strip_root()), 0.0);
    }
}
