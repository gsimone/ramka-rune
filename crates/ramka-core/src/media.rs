//! Port of `L/lightbox-media.tsx` sizing: intrinsic dims (MED-001) and the fit box inside the Zoom host
//! (MED-002), plus image discovery/readiness helpers (MED-010) and the pure item-visibility bits
//! (ITM-001/002, assigned to this package by PLAN Appendix A).
//!
//! Spec: MED-001…011, ITM-001/002, UI-611. Owner: **C-MEDIA**. Units: CSS px.
//!
//! Scope: the pure parts — MED-001 (dims), MED-002 (fit box), the MED-005 discovery *inputs*
//! ([`dims_from_img`] for the discovered `<img>`; the managed video poster clears autoDims) and
//! MED-010 readiness. Rendering stays in B-SLIDES: MED-003 (no fit box without dims), MED-004 (direct
//! child fill rules), MED-005 (DOM discovery/wiring), MED-006 (`placeholder`/`width`/`height` state),
//! UI-611 (radius + inset hairline).

use crate::js::{js_max, js_min, js_or, js_round};
use crate::types::{Rect, Size};

/// MED-001: `width = prop ?? auto.width`, `height = prop ?? auto.height`; both must be > 0.
///
/// `L/lightbox-media.tsx:140-142`:
/// ```ts
/// const width = widthProp ?? autoDims?.width;
/// const height = heightProp ?? autoDims?.height;
/// const hasFitBox = !!(width && height && width > 0 && height > 0);
/// ```
/// `??` is "None only" — an explicit `0` prop does NOT fall back to the auto dims (unlike
/// `dimsFromImg`'s `||`). `hasFitBox` also rejects NaN/negative through `> 0`.
pub fn intrinsic_dims(
    prop_width: Option<f64>,
    prop_height: Option<f64>,
    auto: Option<Size>,
) -> Option<Size> {
    let width = prop_width.or(auto.map(|a| a.width));
    let height = prop_height.or(auto.map(|a| a.height));
    let positive = |v: Option<f64>| matches!(v, Some(v) if v > 0.0);
    if positive(width) && positive(height) {
        // `positive` already proved both are Some.
        Some(Size::new(
            width.unwrap_or_default(),
            height.unwrap_or_default(),
        ))
    } else {
        None
    }
}

/// `dimsFromImg` (`L/lightbox-media.tsx:52-57`): HTML width/height attr (non-zero) else natural size.
///
/// ```ts
/// const w = Number(img.getAttribute('width')) || img.naturalWidth;
/// const h = Number(img.getAttribute('height')) || img.naturalHeight;
/// if (!(w > 0 && h > 0)) return null;
/// ```
/// `||` is per axis: a missing/zero/NaN attribute value falls back to the natural size on that axis
/// only. `attr` is the parsed `Number(getAttribute(...))` pair (`Some` = the attributes resolved to a
/// number; a missing attribute is 0). `natural` is `None` before the image decodes (natural size 0).
pub fn dims_from_img(attr: Option<Size>, natural: Option<Size>) -> Option<Size> {
    let attr = attr.unwrap_or_default();
    let natural = natural.unwrap_or_default();
    let w = js_or(attr.width, natural.width);
    let h = js_or(attr.height, natural.height);
    if !(w > 0.0 && h > 0.0) {
        return None;
    }
    Some(Size::new(w, h))
}

/// `dimsFromImg` with the raw DOM attribute strings — the form `MED:52-57` actually reads.
///
/// `img.getAttribute('width')` returns `None` when the attribute is absent (`null`), and
/// `Number(null) === 0`; other strings go through JS `Number` (`"800px"` → NaN, `"0x10"` → 16,
/// `" 800 "` → 800, `""` → 0). This is the exact-input port; the frozen numeric
/// [`dims_from_img`] is the same function with the `Number` step applied by the caller.
///
/// Addition to the frozen stub API (docs/icr/C-MEDIA.md).
pub fn dims_from_img_attrs(
    attr_width: Option<&str>,
    attr_height: Option<&str>,
    natural: Option<Size>,
) -> Option<Size> {
    dims_from_img(
        Some(Size::new(
            js_number_string(attr_width),
            js_number_string(attr_height),
        )),
        natural,
    )
}

/// MED-002 fit box: `mediaW = min(W, H·ratio)`, `mediaH = mediaW / ratio`, centred in the host content
/// box `host` (client coords). Returns the media rect.
///
/// `L/lightbox-media.tsx:59-68` (CSS `min(100cqw, calc(100cqh * ratio))` + `aspect-ratio`) resolves to
/// the rect form in `ZM:389-398, 359-376`: the Zoom inner wrapper is a `100%×100%` flex box with centre
/// alignment, so the box is centred on both axes.
pub fn fit_box(host: Rect, dims: Size) -> Rect {
    let ratio = dims.width / dims.height;
    let media_w = js_min(host.width, host.height * ratio);
    // The spec's operation order: height derives from the resolved width, not a second `min`.
    let media_h = media_w / ratio;
    Rect::new(
        host.left + (host.width - media_w) / 2.0,
        host.top + (host.height - media_h) / 2.0,
        media_w,
        media_h,
    )
}

/// ITM-002: `d = |index − activeIndex|`; `distance = (loop && itemCount > 0) ? min(d, itemCount − d) : d`
/// (`L/lightbox-item.tsx:156-162`).
///
/// Returned as `i64` because ramka subtracts in JS numbers: `itemCount − d` may go negative for an
/// index outside `0..count`, and the negative value then wins `Math.min` (a real quirk, ported as-is).
pub fn item_distance(index: usize, active_index: usize, item_count: usize, loop_: bool) -> i64 {
    let linear = (index as i64 - active_index as i64).abs();
    if loop_ && item_count > 0 {
        // `Math.min(linearDist, state.itemCount - linearDist)` in JS numbers.
        linear.min(item_count as i64 - linear)
    } else {
        linear
    }
}

/// ITM-002 `isVisible = !resolvingOpen && distance <= preload`; `preload` is `∞` outside any Slides
/// (`SL:89-93`) and **1** by default inside one (`SL:185`). `resolving_open` is applied by the caller.
pub fn item_visible(distance: i64, preload: f64) -> bool {
    distance as f64 <= preload
}

/// PLH-004 box: `boxW = img.clientWidth || host.clientWidth`, likewise height (`L/lightbox-placeholder.ts:77-78`).
///
/// Addition to the frozen stub API (the binding's canvas path needs it; the CSS fallback path uses
/// the image's own box instead). See docs/icr/C-MEDIA.md.
pub fn placeholder_box_size(img: Size, host: Size) -> Size {
    Size::new(js_or(img.width, host.width), js_or(img.height, host.height))
}

/// PLH-004 raster resolution: `max(1, round(box · min(DPR, 3)))` per axis, with
/// `DPR = devicePixelRatio || 1` (`L/lightbox-placeholder.ts:91-93`).
///
/// Addition to the frozen stub API. See docs/icr/C-MEDIA.md.
pub fn canvas_raster_size(box_size: Size, device_pixel_ratio: f64) -> Size {
    let dpr = js_min(js_or(device_pixel_ratio, 1.0), 3.0);
    Size::new(
        js_max(1.0, js_round(box_size.width * dpr)),
        js_max(1.0, js_round(box_size.height * dpr)),
    )
}

// ---------------------------------------------------------------------------------------------
// JS string primitives (private): String.prototype.trim, Number(string), Number.parseFloat.
// ---------------------------------------------------------------------------------------------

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

fn trim_js_ws(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

/// Radix digit string → number; empty or partially invalid is NaN. Overflow multiplies/adds in f64
/// like ES's MV rounding (→ Infinity).
fn parse_radix(digits: &str, radix: f64) -> f64 {
    if digits.is_empty() {
        return f64::NAN;
    }
    let mut acc = 0.0f64;
    for c in digits.chars() {
        let Some(d) = c.to_digit(radix as u32) else {
            return f64::NAN;
        };
        acc = acc * radix + f64::from(d);
    }
    acc
}

/// Full `StringNumericLiteral` decimal body (no sign, no radix prefix) → number, else None.
fn parse_decimal_literal(s: &str) -> Option<f64> {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    let int_start = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    let int_digits = i - int_start;
    let mut frac_digits = 0usize;
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        let frac_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        frac_digits = i - frac_start;
    }
    if int_digits == 0 && frac_digits == 0 {
        return None;
    }
    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        i += 1;
        if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
            i += 1;
        }
        let exp_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == exp_start {
            return None; // an exponent needs at least one digit
        }
    }
    if i != bytes.len() {
        return None; // trailing junk: Number('1px') is NaN
    }
    // Normalise the shapes Rust's parser may reject ("5", "5.", ".5", "5.e2").
    let mut normalised = String::with_capacity(s.len() + 3);
    if int_digits == 0 {
        normalised.push('0');
    }
    normalised.push_str(s);
    if frac_digits == 0 && bytes.contains(&b'.') {
        let dot = normalised.find('.').unwrap_or(normalised.len());
        normalised.insert(dot + 1, '0');
    }
    normalised.parse::<f64>().ok()
}

/// ECMAScript `Number(string)` (`StringToNumber`). `None` = JS `null` → 0.
///
/// Addition to the frozen stub API: `dimsFromImg` reads `Number(img.getAttribute(...))` and the frozen
/// numeric [`dims_from_img`] has no slot for the raw attribute string. See docs/icr/C-MEDIA.md.
pub fn js_number_string(s: Option<&str>) -> f64 {
    let Some(s) = s else {
        return 0.0; // Number(null) === 0
    };
    let t = trim_js_ws(s);
    if t.is_empty() {
        return 0.0; // Number('') === 0, Number('   ') === 0
    }
    // Radix prefixes take no sign in the StringNumericLiteral grammar: Number('-0x10') is NaN.
    if let Some(rest) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        return parse_radix(rest, 16.0);
    }
    if let Some(rest) = t.strip_prefix("0o").or_else(|| t.strip_prefix("0O")) {
        return parse_radix(rest, 8.0);
    }
    if let Some(rest) = t.strip_prefix("0b").or_else(|| t.strip_prefix("0B")) {
        return parse_radix(rest, 2.0);
    }
    let (negative, body) = match t.as_bytes()[0] {
        b'+' => (false, &t[1..]),
        b'-' => (true, &t[1..]),
        _ => (false, t),
    };
    if body == "Infinity" {
        return if negative {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
    }
    let Some(value) = parse_decimal_literal(body) else {
        return f64::NAN;
    };
    if negative { -value } else { value }
}

/// ECMAScript `Number.parseFloat(string)`: the longest decimal prefix, leading whitespace skipped,
/// trailing junk ignored; NaN when there are no mantissa digits.
///
/// Addition to the frozen stub API (PLH-005's `N%` tokens parse with the source's
/// `Number.parseFloat(token)`).
pub fn js_parse_float(s: &str) -> f64 {
    let t = s.trim_start_matches(is_js_space);
    let bytes = t.as_bytes();
    let mut i = 0usize;
    let mut negative = false;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        negative = bytes[i] == b'-';
        i += 1;
    }
    if t[i..].starts_with("Infinity") {
        return if negative {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
    }
    let start = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    let int_digits = i - start;
    let mut frac_digits = 0usize;
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        let frac_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        frac_digits = i - frac_start;
    }
    if int_digits == 0 && frac_digits == 0 {
        return f64::NAN;
    }
    // An exponent is consumed only when complete (parseFloat('1e') === 1).
    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        let mut j = i + 1;
        if j < bytes.len() && (bytes[j] == b'+' || bytes[j] == b'-') {
            j += 1;
        }
        let exp_start = j;
        while j < bytes.len() && bytes[j].is_ascii_digit() {
            j += 1;
        }
        if j > exp_start {
            i = j;
        }
    }
    let Some(value) = parse_decimal_literal(&t[start..i]) else {
        return f64::NAN;
    };
    if negative { -value } else { value }
}

#[cfg(test)]
#[path = "media_tests.rs"]
mod tests;
