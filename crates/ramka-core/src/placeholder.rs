//! Port of `L/lightbox-placeholder.ts` (`resolveObjectPosition`, draw-rect maths) and the placeholder
//! lifecycle of `L/lightbox-item.tsx:257-452` as a machine (painted = load → decode → 2 frames; open-settled
//! gate).
//!
//! Spec: PLH-001…011, UI-611. Owner: **C-MEDIA**. Frames: driven from `LightboxCore::frame` step (c).

use crate::types::{FrameClock, Point, Rect, Size};

/// Object fit of the destination image (PLH-003).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ObjectFit {
    Contain,
    #[default]
    Cover,
}

/// L/lightbox-placeholder.ts:28-49 (CSS `object-position` string kept for fidelity). PLH-005.
pub fn resolve_object_position(object_position: &str, free_x: f64, free_y: f64) -> Point {
    let _ = (object_position, free_x, free_y);
    todo!("C-MEDIA")
}

/// PLH-004 draw rect of the source image inside the box (box-local coords): `scale = cover ? max : min`
/// of `box/natural`, offset from `resolve_object_position`.
pub fn placeholder_draw_rect(
    natural: Size,
    box_size: Size,
    fit: ObjectFit,
    object_position: &str,
) -> Rect {
    let _ = (natural, box_size, fit, object_position);
    todo!("C-MEDIA")
}

/// Inputs that change a placeholder's lifecycle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceholderEvent {
    /// Destination image fired `load`.
    Loaded,
    /// `decode()` settled (resolved or rejected).
    DecodeSettled,
    /// Root open settle signal (open complete or close start, INT-004).
    OpenSettled,
    /// Item left visibility / destroyed.
    Hidden,
}

/// One item's placeholder (PLH-010/011).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Placeholder {
    pub showing: bool,
    pub loaded: bool,
    pub decode_settled: bool,
    /// Frame in which the 2-frame countdown started.
    pub painted_from_frame: Option<u64>,
    pub painted: bool,
    pub open_settled: bool,
}

impl Placeholder {
    /// PLH-001/002 decision at the moment the item becomes visible: `dest_decoded` ⇒ none; `has_source` =
    /// a decoded trigger source image exists; `open_pending` = an open transition is pending.
    pub fn on_visible(dest_decoded: bool, has_source: bool, open_pending: bool) -> Self {
        let _ = (dest_decoded, has_source, open_pending);
        todo!("C-MEDIA")
    }
    pub fn on_event(&mut self, ev: PlaceholderEvent, fc: FrameClock) {
        let _ = (ev, fc);
        todo!("C-MEDIA")
    }
    /// Advance the 2-frame countdown; returns true in the frame the placeholder is removed.
    pub fn on_frame(&mut self, fc: FrameClock) -> bool {
        let _ = fc;
        todo!("C-MEDIA")
    }
    pub fn wants_frame(&self) -> bool {
        self.showing && self.painted_from_frame.is_some() && !self.painted
    }
}

#[cfg(test)]
#[path = "placeholder_tests.rs"]
mod tests;
