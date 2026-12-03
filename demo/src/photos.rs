//! The homepage item table (UI-602, UI-603; `D/_components/landing-demo.tsx:57-191`; sizes verified with
//! `sips` on `D/_assets/photos/`). Assets in `demo/assets/ramka-{a…n}.jpg`. Owner: **D-DATA**.

/// One homepage item. Index in [`PHOTOS`] = viewer order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Photo {
    /// `itemId`.
    pub id: &'static str,
    /// File name under `demo/assets/`.
    pub file: &'static str,
    /// Intrinsic size (px) — layout comes from these, never from decode.
    pub width: u32,
    pub height: u32,
    /// Tile aspect (w/h) below md / at ≥md.
    pub aspect_sm: f64,
    pub aspect_md: f64,
    pub caption: &'static str,
    pub alt: &'static str,
    /// Forced column break before this tile (<md, ≥md), UI-603.
    pub break_before_sm: bool,
    pub break_before_md: bool,
    /// Has its own trigger tile (items 12–13 are behind "+2", UI-628).
    pub has_trigger: bool,
}

/// The 14 items. W0 stub: empty (D-DATA fills it).
pub const PHOTOS: &[Photo] = &[];

#[cfg(test)]
mod tests {
    #[allow(unused_imports)]
    use super::*;

    #[test]
    #[ignore = "W0 stub: D-DATA replaces this with real tests"]
    fn placeholder() {}
}
