//! Port of `L/lightbox-placeholder.ts` (`resolveObjectPosition`, draw-rect maths) and the placeholder
//! lifecycle of `L/lightbox-item.tsx:257-452` as a machine (painted = load → decode → 2 frames;
//! open-settled gate).
//!
//! Covers PLH-001…006 and PLH-010/011 as pure maths + one machine; PLH-007…009 do not exist in the
//! spec. The canvas/background layer itself is rendered by B-SLIDES (UI-611); PLH-006's fallback uses
//! the same [`placeholder_draw_rect`] with the image's own box.
//!
//! Spec: PLH-001…011, UI-611. Owner: **C-MEDIA**. Frames: driven from `LightboxCore::frame` step (c).

use crate::js::{js_max, js_min};
use crate::media::js_parse_float;
use crate::types::{FrameClock, Point, Rect, Size};

/// Object fit of the destination image (PLH-003).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ObjectFit {
    Contain,
    #[default]
    Cover,
}

/// L/lightbox-placeholder.ts:28-49 (CSS `object-position` string kept for fidelity). PLH-005.
///
/// ```ts
/// const parts = (objectPosition || '').trim().split(/\s+/);
/// return { x: freeX * axisFraction(parts[0], 'x'),
///          y: freeY * axisFraction(parts[1] ?? 'center', 'y') };
/// ```
/// Tokens are matched case-sensitively and by exact string: `left`/`top`/`right`/`bottom` only on
/// their own axis (a swapped keyword falls back to centred), lengths fall back to centred, and a
/// `N%` token is `N/100` when `Number.isFinite(parseFloat(token))`, else centred.
pub fn resolve_object_position(object_position: &str, free_x: f64, free_y: f64) -> Point {
    let parts = js_split_ws(object_position);
    Point::new(
        free_x * axis_fraction(parts.first().copied(), Axis::X),
        // `parts[1] ?? 'center'`
        free_y * axis_fraction(Some(parts.get(1).copied().unwrap_or("center")), Axis::Y),
    )
}

/// PLH-004 draw rect of the source image inside the box (box-local coords): `scale = cover ? max : min`
/// of `box/natural`, offset from `resolve_object_position`.
///
/// `L/lightbox-placeholder.ts:105-109` (canvas path) and `L/lightbox-item.tsx:373-375` (CSS fallback)
/// share this maths; the returned `left`/`top` is the draw offset, `width`/`height` the drawn size.
pub fn placeholder_draw_rect(
    natural: Size,
    box_size: Size,
    fit: ObjectFit,
    object_position: &str,
) -> Rect {
    let scale = match fit {
        ObjectFit::Cover => js_max(
            box_size.width / natural.width,
            box_size.height / natural.height,
        ),
        ObjectFit::Contain => js_min(
            box_size.width / natural.width,
            box_size.height / natural.height,
        ),
    };
    let draw_w = natural.width * scale;
    let draw_h = natural.height * scale;
    let origin = resolve_object_position(
        object_position,
        box_size.width - draw_w,
        box_size.height - draw_h,
    );
    Rect::new(origin.x, origin.y, draw_w, draw_h)
}

#[derive(Clone, Copy)]
enum Axis {
    X,
    Y,
}

/// One `object-position` token → fraction of the free space (PH:33-42).
fn axis_fraction(token: Option<&str>, axis: Axis) -> f64 {
    let Some(token) = token else {
        return 0.5;
    };
    if token.is_empty() {
        // `if (!token)` — the empty token from `''.split(/\s+/)` is falsy.
        return 0.5;
    }
    if token == "center" {
        return 0.5;
    }
    let start = match axis {
        Axis::X => "left",
        Axis::Y => "top",
    };
    let end = match axis {
        Axis::X => "right",
        Axis::Y => "bottom",
    };
    if token == start {
        return 0.0;
    }
    if token == end {
        return 1.0;
    }
    if let Some(number) = token.strip_suffix('%') {
        let pct = js_parse_float(number);
        return if pct.is_finite() { pct / 100.0 } else { 0.5 };
    }
    0.5
}

/// JS `\s` (WhiteSpace + LineTerminator): includes `\u{FEFF}`, excludes `\u{0085}`.
fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\u{0009}'..='\u{000D}'
            | '\u{0020}'
            | '\u{00A0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200A}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202F}'
            | '\u{205F}'
            | '\u{3000}'
            | '\u{FEFF}'
    )
}

/// `str.trim().split(/\s+/)`: `''` yields `['']` (one empty token), not an empty list.
fn js_split_ws(s: &str) -> Vec<&str> {
    let trimmed = s.trim_matches(is_js_space);
    if trimmed.is_empty() {
        return vec![""];
    }
    trimmed
        .split(is_js_space)
        .filter(|part| !part.is_empty())
        .collect()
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

/// `RAFS_AFTER_DECODE`: `load` → `decode()` → two `requestAnimationFrame`s before the destination
/// image counts as painted (ITM:409-423).
const RAFS_AFTER_DECODE: u64 = 2;

impl Placeholder {
    /// PLH-001/002 decision at the moment the item becomes visible: `dest_decoded` ⇒ none; `has_source` =
    /// the resolved trigger source has a non-empty `currentSrc` (PLH-002 — decoding it is the canvas
    /// path's own precondition, so an undecoded source still gets the CSS-background fallback);
    /// `open_pending` = an open transition is pending.
    ///
    /// `L/lightbox-item.tsx:270-308`: no `imageRef` node or an already decoded destination paints
    /// nothing; no source (or an empty `currentSrc`) paints nothing as well (dev warning only).
    pub fn on_visible(dest_decoded: bool, has_source: bool, open_pending: bool) -> Self {
        if dest_decoded || !has_source {
            return Self::default();
        }
        Self {
            showing: true,
            loaded: false,
            decode_settled: false,
            painted_from_frame: None,
            painted: false,
            // `let openSettled = !openTransitionPendingRef.current;` at effect mount (ITM:392).
            open_settled: !open_pending,
        }
    }

    /// One lifecycle event.
    ///
    /// `DecodeSettled` is only honoured after `Loaded`: ramka calls `img.decode()` from inside the
    /// image's `load` handler (ITM:425-431), so a settle implies the load, and an image that never
    /// fires `load` (a broken destination, PLH-011) never starts the countdown. A rejected
    /// `decode()` resolves through the same path (`then(scheduleRestore, scheduleRestore)`).
    ///
    /// `OpenSettled` runs `tryRestore` immediately; `Hidden` cancels a pending countdown and
    /// restores at once (ITM:441-449).
    pub fn on_event(&mut self, ev: PlaceholderEvent, fc: FrameClock) {
        match ev {
            PlaceholderEvent::Loaded => {
                if !self.showing {
                    return; // `if (cleared) return` in onLoad
                }
                self.loaded = true;
            }
            PlaceholderEvent::DecodeSettled => {
                if !self.showing || !self.loaded {
                    return;
                }
                self.decode_settled = true;
                // scheduleRestore: rAF A, then rAF B inside it. A second settle must not restart the
                // countdown (the first chain's second frame still fires; the earliest wins).
                if self.painted_from_frame.is_none() {
                    self.painted_from_frame = Some(fc.frame);
                }
            }
            PlaceholderEvent::OpenSettled => {
                if !self.showing {
                    return;
                }
                self.open_settled = true;
                self.try_restore();
            }
            PlaceholderEvent::Hidden => {
                // DOM effect cleanup: listeners off, pending frames cancelled, restore at once.
                self.showing = false;
                self.loaded = false;
                self.decode_settled = false;
                self.painted_from_frame = None;
                self.painted = false;
            }
        }
    }

    /// Advance the 2-frame countdown; returns true in the frame the placeholder is removed.
    ///
    /// `rafA = requestAnimationFrame(() => { rafB = requestAnimationFrame(markPainted); })`: a countdown
    /// started in frame `f` paints in frame `f + 2` (frames, not ms — EMU-013).
    pub fn on_frame(&mut self, fc: FrameClock) -> bool {
        if !self.showing {
            return false;
        }
        let Some(start) = self.painted_from_frame else {
            return false;
        };
        if !self.painted && fc.frame >= start.saturating_add(RAFS_AFTER_DECODE) {
            self.painted = true;
        }
        self.try_restore()
    }

    /// `tryRestore`: both conditions, whichever lands last removes the placeholder exactly once.
    fn try_restore(&mut self) -> bool {
        if !self.showing || !self.painted || !self.open_settled {
            return false;
        }
        // `cleared = true; restore();` — the removal is observable as `showing == false`.
        self.showing = false;
        true
    }

    pub fn wants_frame(&self) -> bool {
        self.showing && self.painted_from_frame.is_some() && !self.painted
    }
}

#[cfg(test)]
#[path = "placeholder_tests.rs"]
mod tests;
