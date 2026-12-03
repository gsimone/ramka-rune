//! Viewer top chrome (UI-612…617, 705, 706, 626): top row (inline-end 12, top 12, gap 8), glass button token
//! (blur σ=40 + saturate approximation, shadows, hover/press/focus/disabled), 74×36 zoom capsule with divider,
//! layout toggle with icons, tooltips (600 ms delay, warm window, 150 ms enter/exit). Owner: **D-CHROME**.

use ramka::Lb;
use rune::{Cx, El};

use crate::app::DemoApp;

/// Top row: layout toggle (≥md), zoom capsule (≥md), Close. W0 stub returns an empty element.
pub fn top_chrome<'a>(s: &DemoApp, lb: &'a Lb<'a, DemoApp>, cx: &mut Cx<DemoApp>) -> El {
    let _ = (s, lb, cx);
    rune::el()
}

#[cfg(test)]
mod tests {
    #[allow(unused_imports)]
    use super::*;

    #[test]
    #[ignore = "W0 stub: D-CHROME replaces this with real tests"]
    fn placeholder() {}
}
