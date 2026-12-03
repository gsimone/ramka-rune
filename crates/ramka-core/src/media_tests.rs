//! Tests for `media`: ported from `L/lightbox-media.test.tsx` / `L/lightbox-placeholder.test.tsx` (the
//! behavioural cases, MED-001/002/010 and PLH-004/005) plus the MED-002 / ITM-002 spec rules.
use super::*;

fn approx(a: f64, b: f64) -> bool {
    if a == b {
        return true;
    }
    let d = (a - b).abs();
    d <= 1e-9 || d <= 1e-9 * a.abs().max(b.abs())
}

fn rect_eq(a: Rect, b: Rect) -> bool {
    approx(a.left, b.left)
        && approx(a.top, b.top)
        && approx(a.width, b.width)
        && approx(a.height, b.height)
}

// ---------------------------------------------------------------------------------------------
// MED-001 — intrinsic dims
// ---------------------------------------------------------------------------------------------

#[test]
fn med_001_props_win_over_auto_dims() {
    // lightbox-placeholder.test.tsx "width/height apply a structural fit-box"
    let dims = intrinsic_dims(Some(1600.0), Some(900.0), None).unwrap();
    assert_eq!(dims, Size::new(1600.0, 900.0));
    // Explicit props beat a discovered image's dims.
    let dims = intrinsic_dims(Some(1600.0), Some(900.0), Some(Size::new(400.0, 400.0))).unwrap();
    assert_eq!(dims, Size::new(1600.0, 900.0));
}

#[test]
fn med_001_auto_dims_fill_omitted_props() {
    // lightbox-placeholder.test.tsx "derives fit-box from child img width/height when Media props are omitted"
    let auto = dims_from_img(Some(Size::new(800.0, 400.0)), Some(Size::new(200.0, 200.0)));
    let dims = intrinsic_dims(None, None, auto).unwrap();
    assert_eq!(dims, Size::new(800.0, 400.0));
}

#[test]
fn med_001_props_resolve_per_axis() {
    let auto = Size::new(800.0, 400.0);
    let dims = intrinsic_dims(Some(300.0), None, Some(auto)).unwrap();
    assert_eq!(dims, Size::new(300.0, 400.0));
    let dims = intrinsic_dims(None, Some(250.0), Some(auto)).unwrap();
    assert_eq!(dims, Size::new(800.0, 250.0));
}

#[test]
fn med_001_rejects_non_positive_and_nan_dims() {
    assert_eq!(intrinsic_dims(None, None, None), None);
    assert_eq!(intrinsic_dims(Some(0.0), Some(100.0), None), None);
    assert_eq!(intrinsic_dims(Some(100.0), Some(0.0), None), None);
    assert_eq!(intrinsic_dims(Some(-100.0), Some(100.0), None), None);
    assert_eq!(intrinsic_dims(Some(f64::NAN), Some(100.0), None), None);
    // '??' is None-only: an explicit 0 does NOT fall back to the auto dims (unlike dimsFromImg's '||').
    assert_eq!(
        intrinsic_dims(Some(0.0), Some(400.0), Some(Size::new(800.0, 400.0))),
        None
    );
    assert_eq!(
        intrinsic_dims(Some(800.0), Some(f64::NAN), Some(Size::new(800.0, 400.0))),
        None
    );
}

// ---------------------------------------------------------------------------------------------
// MED-002 — fit box
// ---------------------------------------------------------------------------------------------

#[test]
fn med_002_matching_aspect_ratio_fills_the_host() {
    // 16:9 dims inside a 16:9 host: no letterbox, centred exactly.
    let fit = fit_box(Rect::new(0.0, 0.0, 1280.0, 720.0), Size::new(1600.0, 900.0));
    assert!(rect_eq(fit, Rect::new(0.0, 0.0, 1280.0, 720.0)), "{fit:?}");
}

#[test]
fn med_002_wide_host_letterboxes_horizontally() {
    // ratio 2 in a 400x400 host: mediaW = min(400, 400*2) = 400, mediaH = 400/2 = 200, centred.
    let host = Rect::new(0.0, 0.0, 400.0, 400.0);
    let fit = fit_box(host, Size::new(800.0, 400.0));
    assert!(rect_eq(fit, Rect::new(0.0, 100.0, 400.0, 200.0)), "{fit:?}");
}

#[test]
fn med_002_tall_media_is_height_limited() {
    // ratio 1/3 in a 1000x600 host: mediaW = min(1000, 600/3) = 200, mediaH = 200/(1/3) = 600.
    let host = Rect::new(0.0, 0.0, 1000.0, 600.0);
    let fit = fit_box(host, Size::new(300.0, 900.0));
    assert!(rect_eq(fit, Rect::new(400.0, 0.0, 200.0, 600.0)), "{fit:?}");
}

#[test]
fn med_002_square_media_in_wide_host() {
    // ratio 1 in a 1280x720 host: mediaW = min(1280, 720) = 720, mediaH = 720.
    let host = Rect::new(0.0, 0.0, 1280.0, 720.0);
    let fit = fit_box(host, Size::new(1200.0, 1200.0));
    assert!(rect_eq(fit, Rect::new(280.0, 0.0, 720.0, 720.0)), "{fit:?}");
}

#[test]
fn med_002_box_is_offset_by_the_host_origin() {
    let host = Rect::new(30.0, 50.0, 400.0, 400.0);
    let fit = fit_box(host, Size::new(800.0, 400.0));
    assert!(
        rect_eq(fit, Rect::new(30.0, 150.0, 400.0, 200.0)),
        "{fit:?}"
    );
}

#[test]
fn med_002_height_derives_from_the_resolved_width() {
    // Operation order is normative: mediaH = mediaW / ratio, not a second min().
    let host = Rect::new(0.0, 0.0, 1000.0, 600.0);
    let dims = Size::new(3.0, 7.0);
    let ratio = dims.width / dims.height;
    let media_w = js_min(host.width, host.height * ratio);
    let fit = fit_box(host, dims);
    assert_eq!(fit.width, media_w);
    assert_eq!(fit.height, media_w / ratio);
    assert!(approx(fit.height, 600.0));
}

// ---------------------------------------------------------------------------------------------
// MED-010 / MED-001 — dimsFromImg
// ---------------------------------------------------------------------------------------------

#[test]
fn med_010_html_attrs_beat_natural_dims() {
    let dims = dims_from_img(Some(Size::new(800.0, 400.0)), Some(Size::new(200.0, 200.0))).unwrap();
    assert_eq!(dims, Size::new(800.0, 400.0));
}

#[test]
fn med_010_zero_or_missing_attr_falls_back_to_natural_per_axis() {
    // Number('0') / Number(null) are falsy, so each axis falls back independently.
    let dims = dims_from_img(Some(Size::new(0.0, 600.0)), Some(Size::new(300.0, 200.0))).unwrap();
    assert_eq!(dims, Size::new(300.0, 600.0));
}

#[test]
fn med_010_no_attr_uses_natural_dims() {
    assert_eq!(
        dims_from_img(None, Some(Size::new(300.0, 200.0))),
        Some(Size::new(300.0, 200.0))
    );
}

#[test]
fn med_010_undecoded_image_has_no_dims() {
    // naturalWidth/naturalHeight are 0 until decode: never a fit box.
    assert_eq!(dims_from_img(Some(Size::new(0.0, 0.0)), None), None);
    assert_eq!(dims_from_img(None, Some(Size::new(0.0, 500.0))), None);
}

#[test]
fn med_010_number_attributes_are_js_numbers() {
    assert_eq!(js_number_string(Some("800")), 800.0);
    assert_eq!(js_number_string(Some(" 600 ")), 600.0);
    assert_eq!(js_number_string(Some("1e3")), 1000.0);
    assert_eq!(js_number_string(Some("1.")), 1.0);
    assert_eq!(js_number_string(Some(".5")), 0.5);
    assert!(js_number_string(Some("800px")).is_nan());
    assert!(js_number_string(Some("1e")).is_nan());
    assert!(js_number_string(Some("0x")).is_nan());
    assert!(js_number_string(Some("1_000")).is_nan());
    assert!(js_number_string(Some("nan")).is_nan());
    // Radix prefixes are Number() syntax but NOT parseFloat syntax.
    assert_eq!(js_number_string(Some("0x10")), 16.0);
    assert_eq!(js_number_string(Some("0b101")), 5.0);
    assert_eq!(js_number_string(Some("0o17")), 15.0);
    assert!(js_number_string(Some("-0x10")).is_nan());
    // '' / null / whitespace are 0; Infinity is legal.
    assert_eq!(js_number_string(None), 0.0);
    assert_eq!(js_number_string(Some("")), 0.0);
    assert_eq!(js_number_string(Some("  ")), 0.0);
    assert_eq!(js_number_string(Some("Infinity")), f64::INFINITY);
    assert_eq!(js_number_string(Some("-Infinity")), f64::NEG_INFINITY);
    assert!(js_number_string(Some("infinity")).is_nan());
    assert_eq!(js_number_string(Some("12")), 12.0);
    let neg_zero = js_number_string(Some("-0"));
    assert!(neg_zero == 0.0 && neg_zero.is_sign_negative());
}

#[test]
fn med_010_dims_from_raw_attribute_strings() {
    assert_eq!(
        dims_from_img_attrs(Some("800"), Some("400"), Some(Size::new(200.0, 200.0))),
        Some(Size::new(800.0, 400.0))
    );
    // An absent attribute is null -> 0 -> natural.
    assert_eq!(
        dims_from_img_attrs(None, None, Some(Size::new(200.0, 100.0))),
        Some(Size::new(200.0, 100.0))
    );
    // '800px' parses to NaN (natural); '0' is falsy (natural).
    assert_eq!(
        dims_from_img_attrs(Some("800px"), Some("0"), Some(Size::new(200.0, 100.0))),
        Some(Size::new(200.0, 100.0))
    );
    assert_eq!(dims_from_img_attrs(Some(""), Some(""), None), None);
}

#[test]
fn plh_005_parse_float_is_prefix_only() {
    assert_eq!(js_parse_float("50"), 50.0);
    assert_eq!(js_parse_float("50%"), 50.0);
    assert_eq!(js_parse_float("  -12.5px"), -12.5);
    assert_eq!(js_parse_float("+.5"), 0.5);
    assert_eq!(js_parse_float("1e2"), 100.0);
    assert_eq!(js_parse_float("1e"), 1.0);
    assert_eq!(js_parse_float("1e+"), 1.0);
    assert_eq!(js_parse_float("Infinity"), f64::INFINITY);
    assert_eq!(js_parse_float("-Infinity"), f64::NEG_INFINITY);
    assert_eq!(js_parse_float("0x10"), 0.0);
    assert!(js_parse_float("abc").is_nan());
    assert!(js_parse_float(".").is_nan());
    assert!(js_parse_float("").is_nan());
}

// ---------------------------------------------------------------------------------------------
// ITM-002 — item visibility distance (assigned to C-MEDIA by PLAN Appendix A)
// ---------------------------------------------------------------------------------------------

#[test]
fn itm_002_distance_without_loop() {
    assert_eq!(item_distance(3, 3, 10, false), 0);
    assert_eq!(item_distance(4, 3, 10, false), 1);
    assert_eq!(item_distance(0, 3, 10, false), 3);
    assert!(item_visible(1, 1.0));
    assert!(!item_visible(2, 1.0));
    // Outside any Slides, preload is Infinity.
    assert!(item_visible(999, f64::INFINITY));
}

#[test]
fn itm_002_distance_wraps_with_loop() {
    // 10 items, active 0: the last item is one step away.
    assert_eq!(item_distance(9, 0, 10, true), 1);
    assert_eq!(item_distance(5, 0, 10, true), 5);
    assert_eq!(item_distance(6, 0, 10, true), 4);
    // itemCount == 0 disables the wrap in ramka.
    assert_eq!(item_distance(0, 0, 0, true), 0);
}

#[test]
fn itm_002_out_of_range_index_keeps_the_negative_min_quirk() {
    // Math.min(linearDist, itemCount - linearDist) can go negative; ramka still renders the item.
    assert_eq!(item_distance(5, 0, 3, true), -2);
    assert!(item_visible(-2, 1.0));
}

// ---------------------------------------------------------------------------------------------
// PLH-004 — canvas box resolution and raster size
// ---------------------------------------------------------------------------------------------

#[test]
fn plh_004_box_falls_back_to_the_host_when_the_image_has_no_box() {
    assert_eq!(
        placeholder_box_size(Size::new(0.0, 0.0), Size::new(400.0, 300.0)),
        Size::new(400.0, 300.0)
    );
    assert_eq!(
        placeholder_box_size(Size::new(200.0, 150.0), Size::new(400.0, 300.0)),
        Size::new(200.0, 150.0)
    );
}

#[test]
fn plh_004_raster_size_is_max_one_round_box_times_min_dpr_three() {
    // Window.devicePixelRatio || 1: 0/NaN fall back to 1.
    assert_eq!(
        canvas_raster_size(Size::new(400.0, 300.0), 2.0),
        Size::new(800.0, 600.0)
    );
    assert_eq!(
        canvas_raster_size(Size::new(0.0, 0.0), 2.0),
        Size::new(1.0, 1.0)
    );
    assert_eq!(
        canvas_raster_size(Size::new(100.0, 100.0), 0.0),
        Size::new(100.0, 100.0)
    );
    assert_eq!(
        canvas_raster_size(Size::new(100.0, 100.0), f64::NAN),
        Size::new(100.0, 100.0)
    );
    // Math.min(DPR, 3).
    assert_eq!(
        canvas_raster_size(Size::new(100.0, 100.0), 4.0),
        Size::new(300.0, 300.0)
    );
    // Math.round: 100.5 -> 101 (half toward +Infinity).
    assert_eq!(
        canvas_raster_size(Size::new(100.5, 100.5), 1.0),
        Size::new(101.0, 101.0)
    );
}
