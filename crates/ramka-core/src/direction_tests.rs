//! Tests for `direction`: ramka's direction module has no `*.test.ts` of its own; the vectors below are the
//! tables of SPEC-lifecycle-morph RTL-002…RTL-005, SPEC-ui UI-107 and the measurement cases of B.11.
use super::*;

/// RTL-002: `readInlineScroll` is `−scrollLeft`, with `-0` normalised to `0`.
#[test]
fn rtl_002_inline_from_physical_scroll() {
    // LTR: physical already is inline.
    assert_eq!(inline_from_physical_scroll(0.0, Dir::Ltr), 0.0);
    assert_eq!(inline_from_physical_scroll(1234.0, Dir::Ltr), 1234.0);
    // RTL: scrollLeft runs 0 → −(scrollWidth − clientWidth); inline is its negation.
    assert_eq!(inline_from_physical_scroll(0.0, Dir::Rtl), 0.0);
    assert_eq!(inline_from_physical_scroll(-1234.0, Dir::Rtl), 1234.0);
    // `-0 || 0`: the inline space never carries a negative zero (RTL-002).
    assert!(inline_from_physical_scroll(0.0, Dir::Rtl).is_sign_positive());
    assert!(inline_from_physical_scroll(-0.0, Dir::Rtl).is_sign_positive());
}

/// RTL-002: `writeInlineScroll` maps inline back onto physical `scrollLeft`.
#[test]
fn rtl_002_physical_scroll_from_inline() {
    assert_eq!(physical_scroll_from_inline(0.0, Dir::Ltr), 0.0);
    assert_eq!(physical_scroll_from_inline(1234.0, Dir::Ltr), 1234.0);
    assert_eq!(physical_scroll_from_inline(0.0, Dir::Rtl), 0.0);
    assert_eq!(physical_scroll_from_inline(1234.0, Dir::Rtl), -1234.0);
    // `-inline || 0`.
    assert!(physical_scroll_from_inline(0.0, Dir::Rtl).is_sign_positive());
    assert!(physical_scroll_from_inline(-0.0, Dir::Rtl).is_sign_positive());
}

/// RTL-003: `ref − (left + width)` in RTL, `left` in LTR.
#[test]
fn rtl_003_to_inline_offset() {
    // LTR ignores the reference width.
    assert_eq!(to_inline_offset(0.0, 400.0, 0.0, Dir::Ltr), 0.0);
    assert_eq!(to_inline_offset(420.0, 600.0, 1000.0, Dir::Ltr), 420.0);
    // RTL mirrors around the scrollport *client* width (B.11 snug track, 1000-wide scrollport):
    // slide boxes at offsetLeft 600 / −20 / −340 with widths 400 / 600 / 300.
    assert_eq!(to_inline_offset(600.0, 400.0, 1000.0, Dir::Rtl), 0.0);
    assert_eq!(to_inline_offset(-20.0, 600.0, 1000.0, Dir::Rtl), 420.0);
    assert_eq!(to_inline_offset(-340.0, 300.0, 1000.0, Dir::Rtl), 1040.0);
}

/// RTL-004 / UI-107: horizontal arrows mirror under RTL, vertical arrows follow document order,
/// every other key is `0`.
#[test]
fn rtl_004_ui_107_arrow_key_index_delta() {
    for dir in [Dir::Ltr, Dir::Rtl] {
        assert_eq!(arrow_key_index_delta(Key::ArrowDown, dir), 1);
        assert_eq!(arrow_key_index_delta(Key::ArrowUp, dir), -1);
    }
    assert_eq!(arrow_key_index_delta(Key::ArrowRight, Dir::Ltr), 1);
    assert_eq!(arrow_key_index_delta(Key::ArrowLeft, Dir::Ltr), -1);
    assert_eq!(arrow_key_index_delta(Key::ArrowRight, Dir::Rtl), -1);
    assert_eq!(arrow_key_index_delta(Key::ArrowLeft, Dir::Rtl), 1);

    let others = [
        Key::Escape,
        Key::Home,
        Key::End,
        Key::Tab,
        Key::Enter,
        Key::Space,
        Key::Control,
        Key::Char('+'),
        Key::Other,
    ];
    for key in others {
        for dir in [Dir::Ltr, Dir::Rtl] {
            assert_eq!(arrow_key_index_delta(key, dir), 0, "{key:?} {dir:?}");
        }
    }
}

/// RTL-005: `+1` LTR, `−1` RTL.
#[test]
fn rtl_005_inline_axis_sign() {
    assert_eq!(inline_axis_sign(Dir::Ltr), 1.0);
    assert_eq!(inline_axis_sign(Dir::Rtl), -1.0);
}

/// RTL-005 / UI-503: `−travel · sign`; zero travel keeps `−0` in LTR and `+0` in RTL.
#[test]
fn rtl_005_inline_track_translate_x() {
    assert_eq!(inline_track_translate_x(192.0, Dir::Ltr), -192.0);
    assert_eq!(inline_track_translate_x(192.0, Dir::Rtl), 192.0);
    // A track resting on thumb 0 has no translation; the sign is irrelevant at rest, but the
    // stored value must match the TS arithmetic exactly.
    assert!(inline_track_translate_x(0.0, Dir::Ltr).is_sign_negative());
    assert!(inline_track_translate_x(0.0, Dir::Rtl).is_sign_positive());
}
