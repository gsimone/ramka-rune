//! Light/dark tokens (UI-600, 604, 605, 607, 613, 614, 617, 618, 620, 626). Owner: **D-DATA**.
//!
//! Every colour the demo chrome needs, resolved per scheme. Values are the sRGB hexes of the Tailwind v4
//! oklch tokens in `D/globals.css` / the demo component classes (`D/_components/landing-demo.tsx`,
//! `D/_components/lightbox-chrome.tsx`, `D/lightbox-demo/*.css`); UI-626 lists both schemes side by
//! side, source wins where they disagree.

use rune::Color;

/// Every colour the demo uses, resolved for one scheme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tokens {
    pub page_bg: Color,
    pub hint_text: Color,
    pub tile_bg: Color,
    pub hairline: Color,
    pub plus_scrim: Color,
    pub plus_text: Color,
    pub trigger_ring: Color,
    pub backdrop: Color,
    pub glass_fill: Color,
    pub glass_border: Color,
    pub glass_icon: Color,
    pub overlay_hover: Color,
    pub overlay_press: Color,
    pub focus_ring: Color,
    pub divider: Color,
    pub caption_text: Color,
    pub counter_text: Color,
    pub indicator: Color,
    pub tooltip_bg: Color,
    pub tooltip_text: Color,
}

/// `#rrggbb` (sRGB, opaque) — a token literal, so a typo panics in every build.
fn rgb(hex: &str) -> Color {
    rune::color::hex(hex).expect("theme token is a valid hex colour")
}

/// `rgba(..., a)` over the given opaque sRGB colour, keeping CSS's straight alpha.
fn rgba(hex: &str, a: f32) -> Color {
    rgb(hex).alpha(a)
}

/// Tokens for the light (`dark = false`) or dark scheme.
///
/// - `page_bg` / `backdrop`: `bg-background` = white / black (UI-600, UI-607).
/// - `hint_text`: `text-neutral-400 dark:text-neutral-600` (UI-600).
/// - `tile_bg`: `bg-neutral-100 dark:bg-neutral-900` (UI-604).
/// - `hairline`: `inset 0 0 0 0.5px` black 10 % / white 12 % (UI-604, UI-611).
/// - `plus_scrim` / `plus_text`: `bg-black/35` + white, same in both schemes (UI-605).
/// - `trigger_ring`: `outline-blue-500` (UI-209).
/// - Glass: border black 20 % / white 25 %, fill white 55 % / neutral-900 45 %, icon
///   neutral-900 / white (UI-613).
/// - `overlay_hover` / `overlay_press`: black 5 %/9 % vs white 8 %/12 % (UI-613).
/// - `focus_ring`: black 25 % / white 40 % (UI-613); capsule segments use the same pair inset.
/// - `divider`: black 15 % / white 20 % (UI-614).
/// - `caption_text`: `text-neutral-900 dark:text-neutral-50` (UI-618).
/// - `counter_text`: `text-neutral-500 dark:text-neutral-400` (UI-618).
/// - `indicator`: 2 px solid black / white (UI-620).
/// - `tooltip_bg` / `tooltip_text`: `bg-foreground` / `text-background` (UI-617).
pub fn tokens(dark: bool) -> Tokens {
    if dark {
        Tokens {
            page_bg: Color::BLACK,
            hint_text: rgb("#525252"),
            tile_bg: rgb("#171717"),
            hairline: rgba("#ffffff", 0.12),
            plus_scrim: rgba("#000000", 0.35),
            plus_text: Color::WHITE,
            trigger_ring: rgb("#2b7fff"),
            backdrop: Color::BLACK,
            glass_fill: rgba("#171717", 0.45),
            glass_border: rgba("#ffffff", 0.25),
            glass_icon: Color::WHITE,
            overlay_hover: rgba("#ffffff", 0.08),
            overlay_press: rgba("#ffffff", 0.12),
            focus_ring: rgba("#ffffff", 0.40),
            divider: rgba("#ffffff", 0.20),
            caption_text: rgb("#fafafa"),
            counter_text: rgb("#a1a1a1"),
            indicator: Color::WHITE,
            tooltip_bg: rgb("#fafafa"),
            tooltip_text: Color::BLACK,
        }
    } else {
        Tokens {
            page_bg: Color::WHITE,
            hint_text: rgb("#a1a1a1"),
            tile_bg: rgb("#f5f5f5"),
            hairline: rgba("#000000", 0.10),
            plus_scrim: rgba("#000000", 0.35),
            plus_text: Color::WHITE,
            trigger_ring: rgb("#2b7fff"),
            backdrop: Color::WHITE,
            glass_fill: rgba("#ffffff", 0.55),
            glass_border: rgba("#000000", 0.20),
            glass_icon: rgb("#171717"),
            overlay_hover: rgba("#000000", 0.05),
            overlay_press: rgba("#000000", 0.09),
            focus_ring: rgba("#000000", 0.25),
            divider: rgba("#000000", 0.15),
            caption_text: rgb("#171717"),
            counter_text: rgb("#737373"),
            indicator: Color::BLACK,
            tooltip_bg: rgb("#0a0a0a"),
            tooltip_text: Color::WHITE,
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::float_cmp)]

    use super::*;

    fn rgb(hex: &str) -> Color {
        rune::color::hex(hex).unwrap()
    }

    fn rgba(hex: &str, a: f32) -> Color {
        rgb(hex).alpha(a)
    }

    /// UI-600/604/605/607/613/614/617/618/620/626 light column.
    #[test]
    fn light_tokens() {
        let t = tokens(false);
        assert_eq!(t.page_bg, Color::WHITE);
        assert_eq!(t.hint_text, rgb("#a1a1a1"));
        assert_eq!(t.tile_bg, rgb("#f5f5f5"));
        assert_eq!(t.hairline, rgba("#000000", 0.10));
        assert_eq!(t.plus_scrim, rgba("#000000", 0.35));
        assert_eq!(t.plus_text, Color::WHITE);
        assert_eq!(t.trigger_ring, rgb("#2b7fff"));
        assert_eq!(t.backdrop, Color::WHITE);
        assert_eq!(t.glass_fill, rgba("#ffffff", 0.55));
        assert_eq!(t.glass_border, rgba("#000000", 0.20));
        assert_eq!(t.glass_icon, rgb("#171717"));
        assert_eq!(t.overlay_hover, rgba("#000000", 0.05));
        assert_eq!(t.overlay_press, rgba("#000000", 0.09));
        assert_eq!(t.focus_ring, rgba("#000000", 0.25));
        assert_eq!(t.divider, rgba("#000000", 0.15));
        assert_eq!(t.caption_text, rgb("#171717"));
        assert_eq!(t.counter_text, rgb("#737373"));
        assert_eq!(t.indicator, Color::BLACK);
        assert_eq!(t.tooltip_bg, rgb("#0a0a0a"));
        assert_eq!(t.tooltip_text, Color::WHITE);
    }

    /// UI-626 dark column.
    #[test]
    fn dark_tokens() {
        let t = tokens(true);
        assert_eq!(t.page_bg, Color::BLACK);
        assert_eq!(t.hint_text, rgb("#525252"));
        assert_eq!(t.tile_bg, rgb("#171717"));
        assert_eq!(t.hairline, rgba("#ffffff", 0.12));
        // UI-605 keeps the black scrim and white glyph in dark mode.
        assert_eq!(t.plus_scrim, rgba("#000000", 0.35));
        assert_eq!(t.plus_text, Color::WHITE);
        assert_eq!(t.trigger_ring, rgb("#2b7fff"));
        assert_eq!(t.backdrop, Color::BLACK);
        assert_eq!(t.glass_fill, rgba("#171717", 0.45));
        assert_eq!(t.glass_border, rgba("#ffffff", 0.25));
        assert_eq!(t.glass_icon, Color::WHITE);
        assert_eq!(t.overlay_hover, rgba("#ffffff", 0.08));
        assert_eq!(t.overlay_press, rgba("#ffffff", 0.12));
        assert_eq!(t.focus_ring, rgba("#ffffff", 0.40));
        assert_eq!(t.divider, rgba("#ffffff", 0.20));
        assert_eq!(t.caption_text, rgb("#fafafa"));
        assert_eq!(t.counter_text, rgb("#a1a1a1"));
        assert_eq!(t.indicator, Color::WHITE);
        assert_eq!(t.tooltip_bg, rgb("#fafafa"));
        assert_eq!(t.tooltip_text, Color::BLACK);
    }

    /// The exact sRGB the browser paints, including alpha (traces/screenshot diffs compare these).
    #[test]
    fn token_hex_values() {
        let l = tokens(false);
        assert_eq!(l.hint_text.hex(), "#a1a1a1ff");
        assert_eq!(l.tile_bg.hex(), "#f5f5f5ff");
        assert_eq!(l.trigger_ring.hex(), "#2b7fffff");
        assert_eq!(l.counter_text.hex(), "#737373ff");
        assert_eq!(l.tooltip_bg.hex(), "#0a0a0aff");
        assert_eq!(l.glass_fill.hex(), "#ffffff8c");
        assert_eq!(l.hairline.hex(), "#0000001a");
        assert_eq!(l.divider.hex(), "#00000026");
        assert_eq!(l.focus_ring.hex(), "#00000040");

        let d = tokens(true);
        assert_eq!(d.hint_text.hex(), "#525252ff");
        assert_eq!(d.tile_bg.hex(), "#171717ff");
        assert_eq!(d.counter_text.hex(), "#a1a1a1ff");
        assert_eq!(d.caption_text.hex(), "#fafafaff");
        assert_eq!(d.glass_fill.hex(), "#17171773");
        assert_eq!(d.hairline.hex(), "#ffffff1f");
        assert_eq!(d.divider.hex(), "#ffffff33");
        assert_eq!(d.focus_ring.hex(), "#ffffff66");
    }
}
