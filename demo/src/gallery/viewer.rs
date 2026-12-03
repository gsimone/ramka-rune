//! Viewer layout (UI-606…611, 618…620, 625, 630): Layer/Backdrop/Content assembly, letterbox insets, snug/bleed
//! slide geometry (spacers, 20 px gaps), media radius/hairline, placard (caption ellipsis, sr-only counter),
//! strip dock inside the slides area, strip cosmetics (72×72 thumbs, gap 10, 40 px edge mask, 82×82
//! indicator), stacking. Uses `gallery::chrome::top_chrome` and `gallery::skin` values. Owner: **D-VIEWER**.

use ramka::Lb;
use rune::{Cx, El};

use crate::app::DemoApp;

/// W0 stub returns an empty element so the demo boots blank; D-VIEWER replaces the body.
pub fn viewer<'a>(s: &DemoApp, lb: &'a Lb<'a, DemoApp>, cx: &mut Cx<DemoApp>) -> El {
    let _ = (s, lb, cx);
    rune::el()
}

#[cfg(test)]
mod tests {
    #[allow(unused_imports)]
    use super::*;

    #[test]
    #[ignore = "W0 stub: D-VIEWER replaces this with real tests"]
    fn placeholder() {}
}
