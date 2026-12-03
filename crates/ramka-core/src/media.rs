//! Port of `L/lightbox-media.tsx` sizing: intrinsic dims (MED-001) and the fit box inside the Zoom host
//! (MED-002), plus image readiness helpers (MED-010).
//!
//! Spec: MED-001…011, UI-611. Owner: **C-MEDIA**. Units: CSS px.

use crate::types::{Rect, Size};

/// MED-001: `width = prop ?? auto.width`, `height = prop ?? auto.height`; both must be > 0.
pub fn intrinsic_dims(
    prop_width: Option<f64>,
    prop_height: Option<f64>,
    auto: Option<Size>,
) -> Option<Size> {
    let _ = (prop_width, prop_height, auto);
    todo!("C-MEDIA")
}

/// `dimsFromImg` (L/lightbox-media.tsx:52-57): HTML width/height attr (non-zero) else natural size.
pub fn dims_from_img(attr: Option<Size>, natural: Option<Size>) -> Option<Size> {
    let _ = (attr, natural);
    todo!("C-MEDIA")
}

/// MED-002 fit box: `mediaW = min(W, H·ratio)`, `mediaH = mediaW / ratio`, centred in the host content box
/// `host` (client coords). Returns the media rect.
pub fn fit_box(host: Rect, dims: Size) -> Rect {
    let _ = (host, dims);
    todo!("C-MEDIA")
}

#[cfg(test)]
#[path = "media_tests.rs"]
mod tests;
