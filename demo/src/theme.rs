//! Light/dark tokens (UI-600, 604, 605, 607, 613, 614, 617, 618, 620, 626). Owner: **D-DATA**.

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

/// Tokens for the light (`dark = false`) or dark scheme.
pub fn tokens(dark: bool) -> Tokens {
    let _ = dark;
    todo!("D-DATA")
}

#[cfg(test)]
mod tests {
    #[allow(unused_imports)]
    use super::*;

    #[test]
    #[ignore = "W0 stub: D-DATA replaces this with real tests"]
    fn placeholder() {}
}
