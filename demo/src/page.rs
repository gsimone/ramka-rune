//! Homepage section + grid (UI-600…605, 627, 630): section padding/max-width, hint text, explicit
//! column-major columns with forced breaks at the 768 px breakpoint, tiles as `ramka::parts::trigger` (radius,
//! hairline, background, "+2" scrim/text decor, focus ring 2 px `#2b7fff` offset 2, scroll margin 48).
//! Owner: **D-PAGE**.

use ramka::Lb;
use rune::{Cx, El};

use crate::app::DemoApp;

/// The page (key `"page"`). W0 stub returns an empty element so the demo boots blank.
pub fn page<'a>(s: &DemoApp, lb: &'a Lb<'a, DemoApp>, cx: &mut Cx<DemoApp>) -> El {
    let _ = (s, lb, cx);
    rune::el().key("page")
}

#[cfg(test)]
mod tests {
    #[allow(unused_imports)]
    use super::*;

    #[test]
    #[ignore = "W0 stub: D-PAGE replaces this with real tests"]
    fn placeholder() {}
}
