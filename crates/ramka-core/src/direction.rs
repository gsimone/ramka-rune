//! Port of `L/lightbox-direction.ts`: inline ↔ physical scroll mapping, arrow-key deltas, axis sign.
//! DOM read/write helpers (`readInlineScroll`/`writeInlineScroll`) become pure conversions.
//!
//! Spec: GES-103, RTL-002…005, UI-107 (delta table), SPEC-ui §0 (inline/physical). Owner: **C-GEOM**.

use crate::input::Key;
use crate::js::js_or;
use crate::types::Dir;

/// `readInlineScroll` (L/lightbox-direction.ts:27-30) as a pure map: physical `scrollLeft` → inline
/// position (`rtl ? -scrollLeft : scrollLeft`).
pub fn inline_from_physical_scroll(scroll_left: f64, dir: Dir) -> f64 {
    match dir {
        // `-viewport.scrollLeft || 0`: `|| 0` normalises the `-0` that negating zero yields (RTL-002).
        Dir::Rtl => js_or(-scroll_left, 0.0),
        Dir::Ltr => scroll_left,
    }
}

/// `writeInlineScroll` (L/lightbox-direction.ts:32-52) as a pure map: inline → physical `scrollLeft`.
pub fn physical_scroll_from_inline(inline: f64, dir: Dir) -> f64 {
    match dir {
        // `-inline || 0` (RTL-002: `-0` never leaks into physical space).
        Dir::Rtl => js_or(-inline, 0.0),
        Dir::Ltr => inline,
    }
}

/// L/lightbox-direction.ts:54-66. RTL-003.
pub fn to_inline_offset(left: f64, width: f64, reference_width: f64, dir: Dir) -> f64 {
    match dir {
        Dir::Rtl => reference_width - (left + width),
        Dir::Ltr => left,
    }
}

/// L/lightbox-direction.ts:68-87: ArrowRight = rtl ? −1 : +1, ArrowLeft = rtl ? +1 : −1, ArrowDown = +1,
/// ArrowUp = −1, anything else 0. RTL-004, UI-107.
pub fn arrow_key_index_delta(key: Key, dir: Dir) -> i64 {
    match key {
        Key::ArrowRight => {
            if dir == Dir::Rtl {
                -1
            } else {
                1
            }
        }
        Key::ArrowLeft => {
            if dir == Dir::Rtl {
                1
            } else {
                -1
            }
        }
        Key::ArrowDown => 1,
        Key::ArrowUp => -1,
        _ => 0,
    }
}

/// L/lightbox-direction.ts:89-95: +1 LTR, −1 RTL.
pub fn inline_axis_sign(dir: Dir) -> f64 {
    if dir == Dir::Rtl { -1.0 } else { 1.0 }
}

/// L/lightbox-direction.ts:97-99: `−travel · sign`.
pub fn inline_track_translate_x(travel: f64, dir: Dir) -> f64 {
    -travel * inline_axis_sign(dir)
}

#[cfg(test)]
#[path = "direction_tests.rs"]
mod tests;
