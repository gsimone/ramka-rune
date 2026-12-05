//! The homepage around the gallery section (UI-600): the site header and hero above it, the "Powering
//! galleries at" line inside it, and the sections below it. Owner: **D-PAGE**.
//!
//! Source: `D/page.tsx` (hero copy, section classes), `D/_components/site-header.tsx`,
//! `install-command.tsx`, `trusted-by.tsx`, `features-bento.tsx`, `framed-testimonial.tsx`,
//! `apples-to-apples.tsx`, `site-footer.tsx`.
//!
//! The port renders the page *layout*: every block has the box ramka.dev lays out at the two breakpoints
//! (measured on ramka.dev in Chromium 159 at 1280 × 720 and 412 × 839: header 72 / 56, hero section
//! 509.5 / 449, gallery section 964.5 / 807, features 1246 / 2344.5, testimonial 704 / 524, comparison
//! 623 / 690.06, footer 85 / 121; document 4204 / 4992), so the tiles sit at ramka.dev's page coordinates
//! and every page scroll offset (open, close, scroll-into-view) is the same. Each box's height follows from
//! the reference's Tailwind classes (paddings, line heights × line count at that width); the text is the
//! reference copy but is not a Tab stop and does not navigate (DEVIATIONS UI-600). The sections below the
//! gallery keep their headings and box sizes; their cards, logos, quote and table are not drawn.

use rune::{Align, Color, El, TextStyle, col, el, row, text};

use crate::icons::IconKind;
use crate::theme::Tokens;

/// `max-w-5xl` (header, gallery and lower sections).
const MAX_5XL: f32 = 1024.0;
/// `max-w-3xl` (hero, comparison).
const MAX_3XL: f32 = 768.0;
/// `px-6`.
const GUTTER: f32 = 24.0;

pub const HEADER_KEY: &str = "page/header";
pub const HERO_KEY: &str = "page/hero";
pub const TRUSTED_KEY: &str = "page/trusted";
pub const BELOW_KEY: &str = "page/below";

fn neutral(dark: bool, light_hex: &str, dark_hex: &str) -> Color {
    rune::color::hex(if dark { dark_hex } else { light_hex }).expect("valid hex")
}

/// A `mx-auto w-full max-w-* px-6` box centred in the page width.
fn centred(inner: El, max_w: f32) -> El {
    row()
        .w_full()
        .justify_center()
        .child(inner.w_full().max_w(max_w).px(GUTTER))
}

/// `SiteHeader`: `py-3 md:py-5`, the wordmark and two 32 px buttons (GitHub, theme toggle).
pub fn header(tokens: &Tokens, md: bool, dark: bool) -> El {
    let button = || {
        el().w(32.0)
            .h(32.0)
            .radius(6.0)
            .fill(if dark {
                rune::color::hex("#171717").expect("hex")
            } else {
                Color::WHITE
            })
            .border(1.0, neutral(dark, "#e5e5e5", "#262626"))
            .center()
    };
    let glyph = neutral(dark, "#404040", "#d4d4d4");
    let bar = row()
        .key(HEADER_KEY)
        .h(if md { 72.0 } else { 56.0 })
        .items_center()
        .justify_between()
        .child(
            text("ramka")
                .font(TextStyle::new(14.0, 600.0).lh(20.0).tracking(-0.35))
                .color(neutral(dark, "#171717", "#fafafa")),
        )
        .child(
            row()
                .gap(8.0)
                // `text-neutral-700 dark:text-neutral-300`, `h-4 w-4` glyphs; the toggle shows Sun when dark.
                .child(button().child(crate::icons::github_icon(16.0, glyph)))
                .child(button().child(crate::icons::icon(
                    if dark { IconKind::Sun } else { IconKind::Moon },
                    16.0,
                    glyph,
                ))),
        );
    let _ = tokens;
    centred(bar, MAX_5XL)
}

/// The hero section: `pt-16 md:pt-24`, h1 (`text-5xl md:text-7xl`, line height 1, two lines at both
/// widths), the lead (`text-lg md:text-xl leading-relaxed`: 4 lines × 29.25 / 3 lines × 32.5), the two
/// `h-11` links (`mt-10`) and the `h-11` install command (`mt-5`).
pub fn hero(md: bool, dark: bool) -> El {
    let (h1_size, lead_size, lead_lines) = if md {
        (72.0, 20.0, 3.0)
    } else {
        (48.0, 18.0, 4.0)
    };
    let lead_lh = lead_size * 1.625;
    let ink = neutral(dark, "#0a0a0a", "#fafafa");
    let muted = neutral(dark, "#737373", "#a1a1a1");
    let border = neutral(dark, "#e5e5e5", "#262626");
    let pill = |label: &str, filled: bool| {
        el().h(44.0)
            .px(16.0)
            .radius(22.0)
            .fill(if filled {
                neutral(dark, "#171717", "#fafafa")
            } else {
                Color::TRANSPARENT
            })
            .border(if filled { 0.0 } else { 1.0 }, border)
            .items_center()
            .child(
                text(label)
                    .font(TextStyle::new(14.0, 500.0).lh(20.0))
                    .color(if filled {
                        neutral(dark, "#ffffff", "#171717")
                    } else {
                        neutral(dark, "#171717", "#fafafa")
                    }),
            )
    };
    let section = col()
        .key(HERO_KEY)
        .pt(if md { 96.0 } else { 64.0 })
        .items_center()
        .child(
            text("The lightbox for\u{a0}React.")
                .w_full()
                .h(2.0 * h1_size)
                .font(TextStyle::new(h1_size, 600.0).lh(h1_size).tracking(-0.025 * h1_size))
                .color(ink)
                .align(Align::Center),
        )
        .child(
            text(
                "Unstyled, accessible primitives built on native scrolling and view transitions. Morph, \
                 swipe, zoom, and pull-to-dismiss, all out of the box.",
            )
            .w_full()
            .max_w(576.0)
            .mt(24.0)
            .h(lead_lines * lead_lh)
            .font(TextStyle::new(lead_size, 400.0).lh(lead_lh))
            .color(muted)
            .align(Align::Center),
        )
        .child(
            row()
                .mt(40.0)
                .h(44.0)
                .gap(12.0)
                .justify_center()
                .child(pill("Documentation", true))
                .child(pill("GitHub", false)),
        )
        .child(
            row()
                .mt(20.0)
                .h(44.0)
                .px(16.0)
                .gap(12.0)
                .radius(22.0)
                .items_center()
                .fill(neutral(dark, "#fafafa", "#171717"))
                .border(1.0, border)
                .child(text("$").font(TextStyle::new(14.0, 400.0).lh(20.0).mono()).color(neutral(dark, "#a1a1a1", "#525252")))
                .child(
                    text("pnpm add @ramka/react")
                        .font(TextStyle::new(14.0, 400.0).lh(20.0).mono())
                        .color(neutral(dark, "#525252", "#a1a1a1")),
                ),
        );
    centred(section, MAX_3XL)
}

/// `TrustedBy`, inside the gallery section: its top edge sits 80 px (md) / 64 px (<md) below the grid box,
/// one 25 px row at md, a 101 px wrapped block below md.
pub fn trusted_by(md: bool, dark: bool) -> El {
    col()
        .key(TRUSTED_KEY)
        .w_full()
        .mt(if md { 80.0 } else { 64.0 })
        .h(if md { 25.0 } else { 101.0 })
        .items_center()
        .justify_center()
        .child(
            text("Powering galleries at Mintlify · Whop · Paper · Operate")
                .font(TextStyle::new(14.0, 400.0).lh(20.0))
                .color(neutral(dark, "#a1a1a1", "#525252"))
                .align(Align::Center),
        )
}

/// The sections below the gallery: features (`pb-24 md:pb-32`), testimonial, comparison (`pb-24`) and the
/// footer, each in its measured box.
pub fn below(md: bool, dark: bool) -> El {
    let ink = neutral(dark, "#0a0a0a", "#fafafa");
    let heading = |s: &str, h: f32| {
        text(s)
            .w_full()
            .h(h)
            .font(TextStyle::new(30.0, 600.0).lh(36.0).tracking(-0.75))
            .color(ink)
            .align(Align::Center)
    };
    let (features, testimonial, compare, footer) = if md {
        (1246.0, 704.0, 623.0, 85.0)
    } else {
        (2344.5, 524.0, 690.063, 121.0)
    };
    col()
        .key(BELOW_KEY)
        .w_full()
        .child(centred(
            col().h(features).child(heading(
                "Everything a lightbox should do.",
                if md { 40.0 } else { 72.0 },
            )),
            MAX_5XL,
        ))
        .child(centred(col().h(testimonial), MAX_5XL))
        .child(centred(
            col()
                .h(compare)
                .child(heading("How it compares.", if md { 40.0 } else { 36.0 })),
            MAX_3XL,
        ))
        .child(
            col().w_full().h(footer).child(
                el().w_full()
                    .h(1.0)
                    .fill(neutral(dark, "#e5e5e5", "#262626")),
            ),
        )
}
