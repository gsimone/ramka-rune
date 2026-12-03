//! The `LightboxGallery` demo component (UI-804; `D/_components/lightbox-chrome.tsx:267-340`): viewer layout,
//! chrome and skin. **Implemented by W0; frozen.**

pub mod chrome;
pub mod skin;
pub mod viewer;

use ramka::Lb;
use rune::{Cx, El};

use crate::app::DemoApp;

/// The mounted viewer (`parts::layer` ⊃ backdrop + content). Called only while `s.lb.is_mounted()`.
pub fn gallery<'a>(s: &DemoApp, lb: &'a Lb<'a, DemoApp>, cx: &mut Cx<DemoApp>) -> El {
    viewer::viewer(s, lb, cx)
}
