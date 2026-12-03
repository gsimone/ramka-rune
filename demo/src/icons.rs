//! lucide 1.73.0 icons as Rune vector paths: 24×24 viewBox, no fill, stroke `currentColor`, stroke-width 2.25,
//! round caps/joins (UI-615). Owner: **D-DATA**.

use rune::{Color, El};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconKind {
    X,
    ZoomIn,
    ZoomOut,
    GalleryHorizontal,
    RectangleHorizontal,
}

/// An icon element of `size` px in `color`.
pub fn icon(kind: IconKind, size: f32, color: Color) -> El {
    let _ = (kind, size, color);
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
