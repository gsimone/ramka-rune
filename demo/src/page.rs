//! Homepage section, hint, column-major grid and tiles (UI-600…605, 627, 630), plus the page surfaces of
//! the other demo fixtures (H-09). Owner: **D-PAGE**.
//!
//! Source: `D/page.tsx:78-81` (section + hint), `D/_components/landing-demo.tsx:44-56, 233-279`
//! (multicol grid, forced column breaks, tile + "+2" stack), `D/globals.css` (radius/colour tokens),
//! `D/(docs)/examples/lightbox/photos-app/photos-app-view.tsx` (F-PHOTOS grid) and
//! `D/(docs)/docs/lightbox/rtl-demos.tsx` (F-RTL-HANDLE page button).
//!
//! # Structure (UI-600, UI-603, UI-630)
//!
//! `page` (key `page`) is the vertical scroll viewport (SPIKES S11: the page is a `col().scroll(..)`
//! whose key `Effect::ScrollPageTo` targets). Its single child is a centred row holding the section:
//!
//! ```text
//! page (scroll, page_bg)                       UI-600 page background
//! └─ row                                       centres the max-width section
//!    └─ section  max-w 1024, px 24, pt 64/96, pb 96
//!       ├─ hint 14/20 centred, mb 24            UI-600
//!       └─ grid row, gap 8 (<md) / 12 (>=md)    UI-603
//!          └─ column (grow 1)                   explicit columns, column-major
//!             └─ tile = parts::trigger           UI-604/605
//! ```
//!
//! The grid is **not** a row-major grid nor a balancing algorithm (UI-603): the column split comes from
//! each photo's `break_before_sm`/`break_before_md` flags (`break-before-column` /
//! `md:break-before-column` in the reference), so <md the columns are 0-3 | 4-7 | 8-11 and >=md
//! 0-2 | 3-5 | 6-8 | 9-11. Columns share the free space evenly (`.grow(1)`, i.e. `flex: 1 1 0` over the
//! inner width minus the gaps), which yields exactly `c = (S - (n-1)*g)/n` of UI-630 without a layout
//! read: at 1280 `S = 976`, `c = 235`; at 412 `S = 364`, `c = 116`. Tiles are `w_full x w_full/aspect`
//! with a bottom margin equal to the gap (UI-603 keeps that margin after the last tile too), so each
//! column is `3.5c + 4*8` / `2.5c + 3*12` tall.
//!
//! # Tiles (UI-604, UI-605)
//!
//! Each tile is `parts::trigger` (B-TRIGGER) — a button that registers the item, its image and decor for
//! the flight/placeholders and reports its morph rect. The page supplies the tile's own box: radius
//! 10 (<md) / 14 (>=md), `neutral-100`/`neutral-900` background, aspect, bottom margin, the 48 px block
//! scroll margin (UI-627), the 2 px `#2b7fff` focus ring at offset 2 (UI-209) and its accessible name
//! (the image alt; the "+2" stack overrides it with "Show 2 more photos").
//!
//! Inside, in paint order: the image (centre `object-fit: cover`), the "+2" scrim with its centred 30/36
//! (<md) or 36/40 (>=md) semibold text and text-shadow, then the 0.5 px inset hairline (UI-604) — a
//! non-interactive overlay, so a press anywhere on the tile reaches the trigger.
//!
//! The "+2" overlay is also the trigger's `decor`, so the morph flight can re-render it at content scale
//! `k` (PLAN §3.3); `DecorFn` is a `fn` pointer, so the breakpoint picks between two functions.
//!
//! # Other fixtures (H-09)
//!
//! `FixtureKind::Photos`/`PhotosRtl` render the photos-app surface: 48 (or `item_count`) square tiles in
//! a 5-column row-major grid with a 2 px gap and no radius. `RtlHandle` (6 items, plus a page button that
//! opens item 0 through the imperative handle) and `Mini` use a 3-column library grid. Synthetic
//! fixtures take their item ids from `RootConfig::item_ids` (D-FIXTURES owns that list); without one the
//! page falls back to H-09's `photo-{i}`.
//!
//! Element keys the page defines (T-HOME reads the grid rect to make UI-630 relative): `page`,
//! `page/section`, `page/hint`, `page/grid`, `page/col-{j}`, `page/img-{i}`, `page/plus-{i}`,
//! `page/plus-text-{i}`, `page/hairline-{i}`; tiles use `keys::trigger(i)`.

use ramka::Lb;
use ramka::core::{Crossfade, ItemId, Size, TriggerId};
use ramka::parts::trigger;
use rune::{
    Align, Color, Cx, Direction, El, ScrollSpec, Shadow, SurfaceFit, TextStyle, col, el, row, text,
};

use crate::app::DemoApp;
use crate::fixtures::FixtureKind;
use crate::landing;
use crate::photos::{PHOTOS, Photo};
use crate::theme::{self, Tokens};

/// The scrolling page viewport (`Effect::ScrollPageTo` targets this key).
pub const PAGE_KEY: &str = ramka::keys::page();
/// The max-width section box (UI-600).
pub const SECTION_KEY: &str = "page/section";
/// The hint line (UI-600).
pub const HINT_KEY: &str = "page/hint";
/// The grid container (origin for UI-630's relative rects).
pub const GRID_KEY: &str = "page/grid";

/// `md` breakpoint (Tailwind default, UI-603 / AT-H03).
const MD: f32 = 768.0;
/// `max-w-5xl` (UI-600).
const MAX_WIDTH: f32 = 1024.0;
/// `px-6` (UI-600).
const GUTTER: f32 = 24.0;
/// `pb-24` (UI-600).
const SECTION_BOTTOM: f32 = 96.0;
/// `scroll-my-12` (UI-604, UI-627).
const SCROLL_MARGIN: f32 = 48.0;
/// The stack tile (UI-605).
const STACK_INDEX: usize = 11;
/// The stack tile's `aria-label` (`hiddenImages.length` = 2, UI-605/AT-A02).
const STACK_LABEL: &str = "Show 2 more photos";
/// `D/page.tsx:79` copy.
const HINT_TEXT: &str = "Click any image. Swipe, pinch to zoom, pull to dismiss.";
/// CSS `text-shadow: 0 1px 12px rgba(0,0,0,0.45)`: `El::blur` takes the Gaussian sigma, and a CSS
/// shadow's blur radius is `2*sigma`.
const TEXT_SHADOW_BLUR: f32 = 6.0;

pub fn column_key(index: usize) -> String {
    format!("page/col-{index}")
}
pub fn image_key(index: usize) -> String {
    format!("page/img-{index}")
}
pub fn plus_key(index: usize) -> String {
    format!("page/plus-{index}")
}
pub fn plus_text_key(index: usize) -> String {
    format!("page/plus-text-{index}")
}
pub fn hairline_key(index: usize) -> String {
    format!("page/hairline-{index}")
}

/// The page (key [`PAGE_KEY`]): a full-width vertical scroll viewport over the fixture's page surface.
pub fn page<'a>(s: &DemoApp, lb: &'a Lb<'a, DemoApp>, cx: &mut Cx<DemoApp>) -> El {
    // Tracked read: the view re-runs only when the window crosses the breakpoint (UI-603/AT-H03).
    let md = cx.layout_with("root", |r| r[2] >= MD).unwrap_or(false);
    let tokens = theme::tokens(cx.system_dark());

    let (body, rtl) = match s.fixture.kind {
        FixtureKind::Home => (home_body(s, lb, &tokens, md, cx), false),
        FixtureKind::Photos => (photos_body(s, lb, &tokens, cx), false),
        FixtureKind::PhotosRtl => (photos_body(s, lb, &tokens, cx), true),
        FixtureKind::RtlHandle => (library_body(s, lb, &tokens, cx, true), false),
        FixtureKind::Mini(_) => (library_body(s, lb, &tokens, cx, false), false),
    };

    let mut page = col()
        .key(PAGE_KEY)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .fill(tokens.page_bg)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        // ICR W0-SPIKES-3 / S11: mirror the page scroll offset into the binding (STI-010).
        .on_scroll_offset(lb.page_scroll_watch())
        // ICR B-OVERLAY-4: while the overlay is mounted but not yet revealed (no modal yet) the page must not
        // scroll from a wheel (OPN-040).
        .on_wheel(
            |s: &mut DemoApp, _e: rune::WheelEvent, _tx: &mut rune::Tx| s.lb.page_wheel_guard(),
        )
        .child(body);
    // UI-627: the document's `scroll-padding-top` (56 px below md, 0 from md).
    lb.set_page_scroll_padding(ramka::core::Insets {
        top: if md { 0.0 } else { 56.0 },
        ..ramka::core::Insets::default()
    });
    if rtl {
        page = page.dir(Direction::Rtl);
    }
    page
}

// ---------------------------------------------------------------------------------------------------
// F-HOME: the homepage gallery section (UI-600…605, 630)
// ---------------------------------------------------------------------------------------------------

fn home_body<'a>(
    s: &DemoApp,
    lb: &'a Lb<'a, DemoApp>,
    tokens: &Tokens,
    md: bool,
    cx: &mut Cx<DemoApp>,
) -> El {
    let dark = cx.system_dark();
    let section = col()
        .key(SECTION_KEY)
        .w_full()
        .max_w(MAX_WIDTH)
        .px(GUTTER)
        .pt(if md { 96.0 } else { 64.0 })
        .pb(SECTION_BOTTOM)
        .child(hint(tokens))
        .child(home_grid(s, lb, tokens, md, cx))
        .child(landing::trusted_by(md, dark));
    // `mx-auto` (UI-600): centre the max-width section in the page's full width; the header and hero above it
    // and the sections below it put the tiles at ramka.dev's page coordinates.
    col()
        .w_full()
        .child(landing::header(tokens, md, dark))
        .child(landing::hero(md, dark))
        .child(row().w_full().justify_center().child(section))
        .child(landing::below(md, dark))
}

fn hint(tokens: &Tokens) -> El {
    text(HINT_TEXT)
        .key(HINT_KEY)
        .w_full()
        .font(TextStyle::new(14.0, 400.0).lh(20.0))
        .color(tokens.hint_text)
        .align(Align::Center)
        .mb(24.0)
}

/// The forced column split (UI-603): `break-before-column` starts a new column.
fn home_columns(md: bool) -> Vec<Vec<usize>> {
    let mut columns: Vec<Vec<usize>> = Vec::new();
    for (index, photo) in PHOTOS.iter().enumerate().take(STACK_INDEX + 1) {
        let before = if md {
            photo.break_before_md
        } else {
            photo.break_before_sm
        };
        if before || columns.is_empty() {
            columns.push(Vec::new());
        }
        columns
            .last_mut()
            .expect("a column was just pushed")
            .push(index);
    }
    columns
}

fn home_grid<'a>(
    s: &DemoApp,
    lb: &'a Lb<'a, DemoApp>,
    tokens: &Tokens,
    md: bool,
    cx: &mut Cx<DemoApp>,
) -> El {
    let gap = if md { 12.0 } else { 8.0 };
    let mut grid = row().key(GRID_KEY).w_full().gap(gap);
    for (column, tiles) in home_columns(md).into_iter().enumerate() {
        let mut stack = col().key(column_key(column)).grow(1.0).min_w(0.0);
        for index in tiles {
            stack = stack.child(home_tile(s, lb, tokens, md, index, cx));
        }
        grid = grid.child(stack);
    }
    grid
}

fn home_tile<'a>(
    s: &DemoApp,
    lb: &'a Lb<'a, DemoApp>,
    tokens: &Tokens,
    md: bool,
    index: usize,
    cx: &mut Cx<DemoApp>,
) -> El {
    let photo = &PHOTOS[index];
    let gap = if md { 12.0 } else { 8.0 };
    let radius = if md { 14.0 } else { 10.0 };
    let aspect = if md { photo.aspect_md } else { photo.aspect_sm };
    let stack = index == STACK_INDEX;

    let mut builder = trigger(lb, TriggerId(index as u64), ItemId::new(photo.id))
        .radius(radius)
        .scroll_margin([SCROLL_MARGIN, 0.0, SCROLL_MARGIN, 0.0])
        .focus_ring(2.0, 2.0, tokens.trigger_ring)
        .label(if stack { STACK_LABEL } else { photo.alt });
    if stack {
        // UI-605: the "+2" tile dissolves both ways (its content is not the clean slide).
        builder = builder.crossfade(Crossfade::Both);
        builder = builder.decor(if md { plus_decor_md } else { plus_decor_sm });
    }
    if let Some(image) = s.images.photos.get(index) {
        builder = builder.image(
            image.pixels(),
            Size::new(photo.width as f64, photo.height as f64),
        );
        builder = builder.child(
            el().key(image_key(index))
                .w_full()
                .h_full()
                .a11y_hidden()
                .pixels_fit(image.pixels(), SurfaceFit::Fill),
        );
    }
    if stack {
        builder = builder.child(plus_overlay(
            Some(index),
            1.0,
            1.0,
            if md { 36.0 } else { 30.0 },
            if md { 40.0 } else { 36.0 },
        ));
    }
    builder = builder.child(hairline(index, radius, tokens.hairline));

    builder
        .build(cx)
        .w_full()
        .aspect_ratio(aspect as f32)
        .mb(gap)
        .fill(tokens.tile_bg)
}

/// The 0.5 px inset hairline above the image and scrim (UI-604, UI-611): CSS
/// `box-shadow: inset 0 0 0 0.5px`, which is why it is a spread inset shadow and not `.border` (a border
/// snaps up to a whole device pixel).
fn hairline(index: usize, radius: f32, color: Color) -> El {
    el().key(hairline_key(index))
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .radius(radius)
        .box_shadow(Shadow {
            spread: 0.5,
            color,
            inset: true,
            ..Shadow::default()
        })
        .a11y_hidden()
}

/// `bg-black/35` — the same in both schemes (UI-605/UI-626).
fn plus_scrim() -> Color {
    Color::BLACK.alpha(0.35)
}

/// `text-shadow: 0 1px 12px rgba(0,0,0,0.45)`.
fn plus_shadow() -> Color {
    Color::BLACK.alpha(0.45)
}

/// The "+2" overlay (UI-605): full-tile 35 % black scrim, centred `+2` in 600 weight white at
/// `size`/`line` with `tracking-tight` and the text-shadow under it. `scale` is the morph content scale
/// `k` (1 for the live tile) and `opacity` the flight's fade.
fn plus_overlay(key: Option<usize>, scale: f32, opacity: f32, size: f32, line: f32) -> El {
    // `tracking-tight` = -0.025em.
    let font = TextStyle::new(size, 600.0).lh(line).tracking(-0.025 * size);
    let glyphs = el()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .scale(scale)
        // Shadow first, 1 px down and blurred; the white glyphs paint over it.
        .child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .offset(0.0, 1.0)
                .blur(TEXT_SHADOW_BLUR)
                .center()
                .a11y_hidden()
                .child(text("+2").font(font).color(plus_shadow())),
        )
        .child({
            let mut glyph = text("+2").font(font).color(Color::WHITE);
            if let Some(index) = key {
                glyph = glyph.key(plus_text_key(index));
            }
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .center()
                .child(glyph)
        });

    let mut scrim = el()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(plus_scrim())
        .opacity(opacity)
        .a11y_hidden()
        .child(glyphs);
    if let Some(index) = key {
        scrim = scrim.key(plus_key(index));
    }
    scrim
}

/// `<md` decor (`text-3xl`, 30/36).
fn plus_decor_sm(k: f32, opacity: f32) -> El {
    plus_overlay(None, k, opacity, 30.0, 36.0)
}

/// `>=md` decor (`md:text-4xl`, 36/40).
fn plus_decor_md(k: f32, opacity: f32) -> El {
    plus_overlay(None, k, opacity, 36.0, 40.0)
}

// ---------------------------------------------------------------------------------------------------
// F-PHOTOS / F-PHOTOS-RTL (H-09)
// ---------------------------------------------------------------------------------------------------

/// The item ids of a synthetic fixture: `RootConfig::item_ids` when D-FIXTURES publishes one (the
/// identity API), else H-09's `photo-{i}`.
fn fixture_item_ids(s: &DemoApp) -> Vec<ItemId> {
    if let Some(ids) = s.fixture.config.root.item_ids.as_ref()
        && !ids.is_empty()
    {
        return ids.clone();
    }
    (0..s.fixture.item_count.max(1))
        .map(|index| ItemId::from(format!("photo-{index}")))
        .collect()
}

/// The photos-app grid (H-09): `item_count` square tiles, 5 columns, 2 px gaps, no radius/background.
fn photos_body<'a>(
    s: &DemoApp,
    lb: &'a Lb<'a, DemoApp>,
    tokens: &Tokens,
    cx: &mut Cx<DemoApp>,
) -> El {
    let ids = fixture_item_ids(s);
    let columns = 5usize;
    let gap = 2.0;
    let mut grid = row().key(GRID_KEY).w_full().gap(gap);
    for column in 0..columns {
        let mut stack = col().key(column_key(column)).grow(1.0).min_w(0.0);
        for index in (column..ids.len()).step_by(columns) {
            stack = stack.child(photo_tile(s, lb, index, &ids[index], gap, tokens, cx));
        }
        grid = grid.child(stack);
    }
    grid
}

fn photo_tile<'a>(
    s: &DemoApp,
    lb: &'a Lb<'a, DemoApp>,
    index: usize,
    item: &ItemId,
    gap: f32,
    tokens: &Tokens,
    cx: &mut Cx<DemoApp>,
) -> El {
    let photo = photo_source(index);
    let pixel_index = index % PHOTOS.len();
    let mut builder = trigger(lb, TriggerId(index as u64), item.clone())
        .scroll_margin([SCROLL_MARGIN, 0.0, SCROLL_MARGIN, 0.0])
        .focus_ring(2.0, 2.0, tokens.trigger_ring)
        .label(format!("Photo {}", index + 1));
    if let Some(image) = s.images.photos.get(pixel_index) {
        builder = builder.image(
            image.pixels(),
            Size::new(photo.width as f64, photo.height as f64),
        );
        builder = builder.child(
            el().key(image_key(index))
                .w_full()
                .h_full()
                .a11y_hidden()
                .pixels_fit(image.pixels(), SurfaceFit::Fill),
        );
    }
    builder.build(cx).w_full().aspect_ratio(1.0).mb(gap)
}

/// One photo of the synthetic fixtures, cycled from the homepage assets.
fn photo_source(index: usize) -> &'static Photo {
    &PHOTOS[index % PHOTOS.len()]
}

// ---------------------------------------------------------------------------------------------------
// F-RTL-HANDLE / Mini
// ---------------------------------------------------------------------------------------------------

/// A small library page: a 3-column grid of square tiles, plus (for F-RTL-HANDLE) the Hebrew page button
/// that opens item 0 through the imperative handle (`rtl-demos.tsx:28-91`, H-09).
fn library_body<'a>(
    s: &DemoApp,
    lb: &'a Lb<'a, DemoApp>,
    tokens: &Tokens,
    cx: &mut Cx<DemoApp>,
    open_button: bool,
) -> El {
    let ids = fixture_item_ids(s);
    let gap = 12.0;
    let mut surface = col()
        .key(SECTION_KEY)
        .w_full()
        .max_w(448.0)
        .px(16.0)
        .pt(16.0)
        .pb(SECTION_BOTTOM);
    if open_button {
        surface = surface.child(open_gallery_button(ids.first(), tokens));
    }
    let columns = 3usize;
    let mut grid = row().key(GRID_KEY).w_full().gap(gap);
    for column in 0..columns {
        let mut stack = col().key(column_key(column)).grow(1.0).min_w(0.0);
        for index in (column..ids.len()).step_by(columns) {
            stack = stack.child(library_tile(s, lb, index, &ids[index], gap, tokens, cx));
        }
        grid = grid.child(stack);
    }
    row().w_full().justify_center().child(surface.child(grid))
}

fn library_tile<'a>(
    s: &DemoApp,
    lb: &'a Lb<'a, DemoApp>,
    index: usize,
    item: &ItemId,
    gap: f32,
    tokens: &Tokens,
    cx: &mut Cx<DemoApp>,
) -> El {
    let photo = photo_source(index);
    let pixel_index = index % PHOTOS.len();
    let mut builder = trigger(lb, TriggerId(index as u64), item.clone())
        .radius(16.0)
        .scroll_margin([SCROLL_MARGIN, 0.0, SCROLL_MARGIN, 0.0])
        .focus_ring(2.0, 2.0, tokens.trigger_ring)
        .label(format!("Photo {}", index + 1));
    if let Some(image) = s.images.photos.get(pixel_index) {
        builder = builder.image(
            image.pixels(),
            Size::new(photo.width as f64, photo.height as f64),
        );
        builder = builder.child(
            el().key(image_key(index))
                .w_full()
                .h_full()
                .a11y_hidden()
                .pixels_fit(image.pixels(), SurfaceFit::Fill),
        );
    }
    builder
        .build(cx)
        .w_full()
        .aspect_ratio(1.0)
        .mb(gap)
        .fill(tokens.tile_bg)
}

/// The F-RTL-HANDLE page button: `handle.open(items[0])` (H-09, UI-802).
fn open_gallery_button(item: Option<&ItemId>, tokens: &Tokens) -> El {
    let item = item.cloned();
    el().key("page/open")
        .role("button")
        .focusable(true)
        .mb(16.0)
        .w_fit()
        .px(12.0)
        .py(6.0)
        .radius(6.0)
        .clip_rounded(6.0)
        .fill(tokens.page_bg)
        .border(1.0, tokens.hairline)
        .focus_ring(2.0, 2.0, tokens.trigger_ring)
        .label("פתיחת הגלריה")
        .on_press_tx(move |s: &mut DemoApp, _tx: &mut rune::Tx| {
            // UI-802: the imperative handle opens the gallery at item 0.
            s.lb.handle().open(item.clone());
        })
        .child(
            text("פתיחת הגלריה")
                .font(TextStyle::new(14.0, 500.0).lh(20.0))
                .color(tokens.caption_text),
        )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::float_cmp)]

    use super::*;
    use crate::fixtures::FixtureKind;
    use ramka::core::Crossfade;
    use rune::{Env, Runtime};

    fn app(kind: FixtureKind) -> DemoApp {
        crate::app::init(kind)
    }

    fn runtime_in(app: DemoApp, width: f32, height: f32, dark: bool) -> Runtime<DemoApp> {
        let mut rt = Runtime::new(app, crate::app::view, (width, height), Env::new(dark, 1.0));
        rt.frame(0.0);
        rt
    }

    fn runtime(app: DemoApp, width: f32, height: f32) -> Runtime<DemoApp> {
        runtime_in(app, width, height, false)
    }

    fn rect(rt: &Runtime<DemoApp>, key: &str) -> [f32; 4] {
        rt.presented(key)
            .unwrap_or_else(|| {
                let keys: Vec<_> = rt.elements().into_iter().filter_map(|e| e.key).collect();
                panic!("no element {key}; have {keys:?}")
            })
            .0
    }

    /// A tile rect relative to the grid origin (the frame UI-630's numbers use).
    fn tile(rt: &Runtime<DemoApp>, index: usize) -> [f32; 4] {
        let grid = rect(rt, GRID_KEY);
        let t = rect(rt, &ramka::keys::trigger(TriggerId(index as u64)));
        [t[0] - grid[0], t[1] - grid[1], t[2], t[3]]
    }

    fn assert_near(actual: [f32; 4], expected: [f32; 4]) {
        for (a, e) in actual.iter().zip(expected.iter()) {
            assert!(
                (a - e).abs() < 0.01,
                "expected {expected:?}, got {actual:?}"
            );
        }
    }

    fn info(rt: &Runtime<DemoApp>, key: &str) -> rune::ElementInfo {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("no element {key}"))
    }

    fn trigger_info(rt: &Runtime<DemoApp>, index: usize) -> rune::ElementInfo {
        info(rt, &ramka::keys::trigger(TriggerId(index as u64)))
    }

    /// UI-630, 1280 wide: `S = 976`, `c = 235`, gap 12, column x 0/247/494/741.
    #[test]
    fn grid_geometry_1280() {
        let rt = runtime(app(FixtureKind::Home), 1280.0, 720.0);
        let expected = [
            (0usize, [0.0, 0.0, 235.0, 156.6667]),
            (1, [0.0, 168.6667, 235.0, 293.75]),
            (2, [0.0, 474.4167, 235.0, 137.0833]),
            (3, [247.0, 0.0, 235.0, 235.0]),
            (4, [247.0, 247.0, 235.0, 132.1875]),
            (5, [247.0, 391.1875, 235.0, 220.3125]),
            (6, [494.0, 0.0, 235.0, 141.0]),
            (7, [494.0, 153.0, 235.0, 282.0]),
            (8, [494.0, 447.0, 235.0, 164.5]),
            (9, [741.0, 0.0, 235.0, 132.1875]),
            (10, [741.0, 144.1875, 235.0, 293.75]),
            (11, [741.0, 449.9375, 235.0, 161.5625]),
        ];
        for (index, want) in expected {
            assert_near(tile(&rt, index), want);
        }

        // Section: 1024 wide, centred at x 128 at 1280 (UI-600 mx-auto); the grid starts after
        // pt 96 + hint 20 + mb 24.
        let section = rect(&rt, SECTION_KEY);
        assert!((section[0] - 128.0).abs() < 0.01, "{section:?}");
        assert!((section[2] - 1024.0).abs() < 0.01, "{section:?}");
        assert!(
            (section[3] - (96.0 + 20.0 + 24.0 + 623.5 + 80.0 + 25.0 + 96.0)).abs() < 0.01,
            "UI-600 padding + UI-630 column height + trusted-by: {section:?}"
        );
        let grid = rect(&rt, GRID_KEY);
        assert!(
            (grid[1] - section[1] - 140.0).abs() < 0.01,
            "{grid:?} {section:?}"
        );
        assert_near([grid[2], grid[3], 0.0, 0.0], [976.0, 623.5, 0.0, 0.0]);
    }

    /// UI-630, 412 wide: `S = 364`, `c = 116`, gap 8, column x 0/124/248.
    #[test]
    fn grid_geometry_412() {
        let rt = runtime(app(FixtureKind::Home), 412.0, 839.0);
        let expected = [
            (0usize, [0.0, 0.0, 116.0, 77.3333]),
            (1, [0.0, 85.3333, 116.0, 145.0]),
            (2, [0.0, 238.3333, 116.0, 67.6667]),
            (3, [0.0, 314.0, 116.0, 116.0]),
            (4, [124.0, 0.0, 116.0, 65.25]),
            (5, [124.0, 73.25, 116.0, 116.0]),
            (6, [124.0, 197.25, 116.0, 79.75]),
            (7, [124.0, 285.0, 116.0, 145.0]),
            (8, [248.0, 0.0, 116.0, 87.0]),
            (9, [248.0, 95.0, 116.0, 65.25]),
            (10, [248.0, 168.25, 116.0, 145.0]),
            (11, [248.0, 321.25, 116.0, 108.75]),
        ];
        for (index, want) in expected {
            assert_near(tile(&rt, index), want);
        }
        let grid = rect(&rt, GRID_KEY);
        assert_near([grid[2], grid[3], 0.0, 0.0], [364.0, 438.0, 0.0, 0.0]);
        let section = rect(&rt, SECTION_KEY);
        assert!(
            (section[0] - 0.0).abs() < 0.01,
            "full width below 1024: {section:?}"
        );
        assert!((section[2] - 412.0).abs() < 0.01, "{section:?}");
        // <md: 64 px top padding (UI-600), then the 20 px hint + 24 px margin (one line at 364),
        // and radius 10 (UI-604).
        assert!(
            (grid[1] - section[1] - 108.0).abs() < 0.01,
            "pt-16 below md: {grid:?} {section:?}"
        );
        assert_eq!(trigger_info(&rt, 0).radius, 10.0);
    }

    /// UI-600: header + hero above the section and the sections below it put the grid and the document
    /// end where ramka.dev has them (measured: grid top 721.5 / 613, document 4204 / 4992).
    #[test]
    fn page_geometry_matches_ramka_dev() {
        for (w, h, grid_top, section_top, doc) in [
            (1280.0, 720.0, 721.5, 581.5, 4204.0),
            (412.0, 839.0, 613.0, 505.0, 4991.563),
        ] {
            let rt = runtime(app(FixtureKind::Home), w, h);
            let grid = rect(&rt, GRID_KEY);
            assert!((grid[1] - grid_top).abs() < 0.01, "{w}: grid {grid:?}");
            let section = rect(&rt, SECTION_KEY);
            assert!(
                (section[1] - section_top).abs() < 0.01,
                "{w}: section {section:?}"
            );
            let below = rect(&rt, landing::BELOW_KEY);
            assert!(
                (below[1] + below[3] - doc).abs() < 0.01,
                "{w}: document end {below:?}"
            );
        }
    }

    /// AT-H03: the breakpoint is 768 px — 800 keeps 4 columns (gap 12, radius 14), 760 falls to 3
    /// (gap 8, radius 10) and tile 3 moves under tile 0 (UI-603).
    #[test]
    fn breakpoint_switches_at_768() {
        let wide = runtime(app(FixtureKind::Home), 800.0, 720.0);
        let c = (800.0 - 48.0 - 36.0) / 4.0;
        assert_near(tile(&wide, 3), [c + 12.0, 0.0, c, c]);
        assert_eq!(trigger_info(&wide, 3).radius, 14.0);

        let narrow = runtime(app(FixtureKind::Home), 760.0, 720.0);
        let c = (760.0 - 48.0 - 16.0) / 3.0;
        let t2 = tile(&narrow, 2);
        let t3 = tile(&narrow, 3);
        assert_near([t3[0], t3[2], 0.0, 0.0], [0.0, c, 0.0, 0.0]);
        assert!(
            (t3[1] - (t2[1] + t2[3] + 8.0)).abs() < 0.01,
            "tile 3 follows tile 2 in column 1: {t2:?} {t3:?}"
        );
        assert_eq!(trigger_info(&narrow, 3).radius, 10.0);
    }

    /// UI-600: the page is the scroll viewport with the page background; the hint is the exact copy
    /// at 14/20, centred, 24 px above the grid.
    #[test]
    fn page_scrolls_and_hint_matches_the_reference() {
        let rt = runtime(app(FixtureKind::Home), 1280.0, 720.0);
        let page = info(&rt, PAGE_KEY);
        assert_eq!(
            page.scroll_axes,
            [false, true],
            "S11: page is a vertical scroll viewport"
        );
        assert!(page.clips, "a scroll viewport clips its content");
        assert_eq!(page.fill, crate::theme::tokens(false).page_bg);
        assert_near(page.rect, [0.0, 0.0, 1280.0, 720.0]);
        // UI-600 content is taller than the window, so the page really scrolls (S11).
        assert!(
            rect(&rt, SECTION_KEY)[3] > page.rect[3],
            "the section overflows the 720 pt viewport"
        );

        let hint = info(&rt, HINT_KEY);
        assert_eq!(hint.text.as_deref(), Some(HINT_TEXT), "UI-600 copy");
        let style = hint.text_style.as_ref().expect("text style");
        assert_eq!(style.size, 14.0);
        assert_eq!(style.line_height, 20.0);
        assert_eq!(hint.text_color, Some(crate::theme::tokens(false).hint_text));
        let section = rect(&rt, SECTION_KEY);
        assert!(
            (hint.rect[1] - section[1] - 96.0).abs() < 0.01,
            "pt-24 at md: {hint:?} {section:?}"
        );
        let grid = rect(&rt, GRID_KEY);
        assert!(
            (grid[1] - (hint.rect[1] + hint.rect[3] + 24.0)).abs() < 0.01,
            "mb-6 between hint and grid: {grid:?}"
        );
    }

    /// UI-604/605 + UI-302: tiles are trigger buttons with the tile radius, clipped, the image alt as
    /// name (the stack tile overrides it), and the "+2" overlay in its md type size.
    #[test]
    fn tiles_are_trigger_buttons_with_the_spec_skin() {
        let rt = runtime(app(FixtureKind::Home), 1280.0, 720.0);
        let first = trigger_info(&rt, 0);
        assert_eq!(first.role, "button", "UI-302");
        assert!(first.focusable, "a tile is a Tab stop");
        assert!(first.clips, "overflow: hidden (UI-604)");
        assert_eq!(first.radius, 14.0);
        assert_eq!(first.fill, crate::theme::tokens(false).tile_bg);
        assert_eq!(
            first.label.as_deref(),
            Some(PHOTOS[0].alt),
            "the image alt names the tile"
        );

        let stack = trigger_info(&rt, 11);
        assert_eq!(stack.label.as_deref(), Some(STACK_LABEL), "UI-605");
        assert_near(tile(&rt, 11), [741.0, 449.9375, 235.0, 161.5625]);

        let scrim = info(&rt, &plus_key(11));
        assert_eq!(scrim.fill, Color::BLACK.alpha(0.35), "bg-black/35 (UI-605)");
        let glyph = info(&rt, &plus_text_key(11));
        assert_eq!(glyph.text.as_deref(), Some("+2"));
        let style = glyph.text_style.as_ref().expect("text style");
        assert_eq!(style.size, 36.0, "md:text-4xl");
        assert_eq!(style.line_height, 40.0);
        assert_eq!(style.weight, 600.0);
        assert!((style.tracking - -0.9).abs() < 1e-6, "tracking-tight");
        assert_eq!(
            glyph.text_color,
            Some(Color::WHITE),
            "white glyphs (UI-605)"
        );

        let hairline = info(&rt, &hairline_key(0));
        assert_eq!(
            hairline.radius, 14.0,
            "the hairline follows the tile radius"
        );
        let pose = rt
            .presented_pose(&hairline_key(0))
            .expect("the hairline overlay is laid out");
        let hairline_shadow = pose
            .shadows()
            .iter()
            .find(|s| s.inset)
            .expect("UI-604: inset 0 0 0 0.5px hairline");
        assert_eq!(hairline_shadow.spread, 0.5);
        assert_eq!(hairline_shadow.color, crate::theme::tokens(false).hairline);
    }

    /// UI-604/605 under `md`: the "+2" text is `text-3xl` (30/36).
    #[test]
    fn stack_tile_text_is_30px_below_md() {
        let rt = runtime(app(FixtureKind::Home), 412.0, 839.0);
        let glyph = info(&rt, &plus_text_key(11));
        let style = glyph.text_style.expect("text style");
        assert_eq!(style.size, 30.0);
        assert_eq!(style.line_height, 36.0);
        assert!((style.tracking - -0.75).abs() < 1e-6);
    }

    /// IDX-005/UI-605: 12 triggers in item order; the stack tile dissolves both ways; no overflow
    /// stand-ins (the demo relies on `morphTo: closest`, UI-606).
    #[test]
    fn the_grid_registers_the_eleven_visible_items_plus_the_stack() {
        let rt = runtime(app(FixtureKind::Home), 1280.0, 720.0);
        let pass = rt.state.lb.published_pass();
        let ids: Vec<&str> = pass.triggers.iter().map(|t| t.item.as_str()).collect();
        let expected: Vec<&str> = PHOTOS[..12].iter().map(|p| p.id).collect();
        assert_eq!(ids, expected, "UI-602 order");
        assert_eq!(pass.triggers[11].crossfade, Some(Crossfade::Both));
        assert!(pass.triggers[11].overflow.is_empty());
        assert!(pass.triggers[..11].iter().all(|t| t.crossfade.is_none()));
        for index in 0..12 {
            let key = ramka::keys::trigger(TriggerId(index as u64));
            assert!(
                pass.measure_keys.contains(&key),
                "morph rect measured: {key}"
            );
        }
        assert!(
            pass.trigger_visuals
                .iter()
                .any(|v| v.id == TriggerId(11) && v.decor.is_some()),
            "the flight re-renders the +2 decor"
        );
    }

    /// UI-601/UI-626: the page follows the system scheme.
    #[test]
    fn dark_mode_uses_the_dark_tokens() {
        let rt = runtime_in(app(FixtureKind::Home), 1280.0, 720.0, true);
        let dark = crate::theme::tokens(true);
        assert_eq!(info(&rt, PAGE_KEY).fill, dark.page_bg);
        assert_eq!(trigger_info(&rt, 0).fill, dark.tile_bg);
    }

    /// H-09: F-PHOTOS is a 5-column, square, 2 px-gap grid with no tile radius, item `photo-{i}`
    /// (ids from `RootConfig::item_ids` when D-FIXTURES supplies them).
    #[test]
    fn photos_fixture_is_a_five_column_square_grid() {
        let mut state = app(FixtureKind::Photos);
        state.fixture.item_count = 48;
        let rt = runtime(state, 1280.0, 720.0);
        assert_eq!(rt.state.lb.published_pass().triggers.len(), 48);
        let c = (1280.0 - 4.0 * 2.0) / 5.0;
        assert_near(tile(&rt, 0), [0.0, 0.0, c, c]);
        // Row-major visual order: item 1 is the next column, item 5 starts the second row.
        assert_near(
            [tile(&rt, 1)[0], tile(&rt, 1)[1], 0.0, 0.0],
            [c + 2.0, 0.0, 0.0, 0.0],
        );
        assert_near(
            [tile(&rt, 5)[0], tile(&rt, 5)[1], 0.0, 0.0],
            [0.0, c + 2.0, 0.0, 0.0],
        );
        assert_eq!(trigger_info(&rt, 0).radius, 0.0);
        assert_eq!(
            rt.state.lb.published_pass().triggers[0].item.as_str(),
            "photo-0"
        );
    }

    /// H-09: F-RTL-HANDLE is an LTR page with its Hebrew open button; F-PHOTOS-RTL mirrors the page.
    #[test]
    fn rtl_and_library_fixtures() {
        let mut handle = app(FixtureKind::RtlHandle);
        handle.fixture.item_count = 6;
        let rt = runtime(handle, 1280.0, 720.0);
        let open = info(&rt, "page/open");
        assert_eq!(open.role, "button");
        assert_eq!(open.label.as_deref(), Some("פתיחת הגלריה"));
        assert_eq!(rt.state.lb.published_pass().triggers.len(), 6);

        let mut rtl = app(FixtureKind::PhotosRtl);
        rtl.fixture.item_count = 48;
        let rt = runtime(rtl, 1280.0, 720.0);
        // RTL: the first column is at the inline start, i.e. the physical right.
        let first = tile(&rt, 0);
        let last = tile(&rt, 4);
        assert!(
            first[0] > last[0],
            "RTL-001: columns mirror (first {first:?}, last {last:?})"
        );
    }

    /// UI-604: the tile's image is the full tile (centre `object-fit: cover`, no inset), so the
    /// element that draws it has exactly the tile's box.
    #[test]
    fn tile_image_fills_the_tile() {
        let mut state = app(FixtureKind::Home);
        let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/ramka-a.jpg"))
            .expect("the homepage asset ships with the demo");
        let cache = rune::ImageCache::new(std::sync::Arc::new(|| {}));
        state.images.photos = vec![cache.load(bytes)];
        state.images.cache = Some(cache);
        let rt = runtime(state, 1280.0, 720.0);

        let tile = rect(&rt, &ramka::keys::trigger(TriggerId(0)));
        assert_near(rect(&rt, &image_key(0)), tile);
        assert!(
            rt.presented(&image_key(1)).is_none(),
            "items without a loaded image draw the tile background (the LQIP stand-in)"
        );
    }

    /// The pure column split of UI-603.
    #[test]
    fn forced_column_breaks() {
        assert_eq!(
            home_columns(false),
            vec![vec![0, 1, 2, 3], vec![4, 5, 6, 7], vec![8, 9, 10, 11]]
        );
        assert_eq!(
            home_columns(true),
            vec![vec![0, 1, 2], vec![3, 4, 5], vec![6, 7, 8], vec![9, 10, 11]]
        );
    }
}
