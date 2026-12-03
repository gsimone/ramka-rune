//! Tests for `placeholder`: PLH-005 `resolveObjectPosition` vectors, PLH-004/006 draw-rect maths, and
//! the PLH-001/002/010/011 lifecycle cases from `L/lightbox-placeholder.test.tsx` expressed as machine
//! inputs.
use super::*;

fn approx(a: f64, b: f64) -> bool {
    if a == b {
        return true;
    }
    let d = (a - b).abs();
    d <= 1e-9 || d <= 1e-9 * a.abs().max(b.abs())
}

fn point(x: f64, y: f64) -> Point {
    Point { x, y }
}

fn fc(frame: u64) -> FrameClock {
    FrameClock {
        frame,
        now: frame as f64 * (1000.0 / 60.0),
    }
}

// ---------------------------------------------------------------------------------------------
// PLH-005 — resolveObjectPosition
// ---------------------------------------------------------------------------------------------

#[test]
fn plh_005_keywords_and_defaults() {
    // y defaults to center when a single token is given.
    assert_eq!(
        resolve_object_position("center", 100.0, 50.0),
        point(50.0, 25.0)
    );
    assert_eq!(resolve_object_position("", 100.0, 50.0), point(50.0, 25.0));
    assert_eq!(
        resolve_object_position("left", 100.0, 50.0),
        point(0.0, 25.0)
    );
    // A single token is always the x axis; y then defaults to center (CSS would reject 'top').
    assert_eq!(
        resolve_object_position("top", 100.0, 50.0),
        point(50.0, 25.0)
    );
    assert_eq!(
        resolve_object_position("bottom", 100.0, 50.0),
        point(50.0, 25.0)
    );
    assert_eq!(
        resolve_object_position("right", 100.0, 50.0),
        point(100.0, 25.0)
    );
    assert_eq!(
        resolve_object_position("left top", 100.0, 50.0),
        point(0.0, 0.0)
    );
    assert_eq!(
        resolve_object_position("right bottom", 100.0, 50.0),
        point(100.0, 50.0)
    );
    assert_eq!(
        resolve_object_position("center center", 100.0, 50.0),
        point(50.0, 25.0)
    );
    assert_eq!(
        resolve_object_position("left center", 100.0, 50.0),
        point(0.0, 25.0)
    );
}

#[test]
fn plh_005_swapped_keywords_and_lengths_fall_back_to_centre() {
    // A keyword is only honoured on its own axis; anything else centres.
    assert_eq!(
        resolve_object_position("top left", 100.0, 50.0),
        point(50.0, 25.0)
    );
    assert_eq!(
        resolve_object_position("bottom right", 100.0, 50.0),
        point(50.0, 25.0)
    );
    assert_eq!(
        resolve_object_position("center left", 100.0, 50.0),
        point(50.0, 25.0)
    );
    assert_eq!(
        resolve_object_position("10px 20px", 100.0, 50.0),
        point(50.0, 25.0)
    );
    assert_eq!(
        resolve_object_position("10px 20%", 100.0, 50.0),
        point(50.0, 10.0)
    );
    // Matching is case-sensitive ('LEFT' is a length fallback for CSS token parsing purposes).
    assert_eq!(
        resolve_object_position("LEFT TOP", 100.0, 50.0),
        point(50.0, 25.0)
    );
    // Whitespace-only input is the single empty token (falsy) -> centred on both axes.
    assert_eq!(
        resolve_object_position("   ", 100.0, 50.0),
        point(50.0, 25.0)
    );
}

#[test]
fn plh_005_percentages() {
    assert_eq!(
        resolve_object_position("50%", 100.0, 50.0),
        point(50.0, 25.0)
    );
    assert_eq!(
        resolve_object_position("0% 0%", 100.0, 50.0),
        point(0.0, 0.0)
    );
    assert_eq!(
        resolve_object_position("100% 100%", 100.0, 50.0),
        point(100.0, 50.0)
    );
    assert_eq!(
        resolve_object_position("70% 30%", 100.0, 50.0),
        point(70.0, 15.0)
    );
    // Negative free space stays negative (the drawn image is larger than the box).
    assert_eq!(
        resolve_object_position("-50% -25%", 100.0, 50.0),
        point(-50.0, -12.5)
    );
    // Number.parseFloat semantics: exponent forms, junk suffixes, NaN -> centre.
    assert_eq!(
        resolve_object_position("1e2% 2e1%", 100.0, 50.0),
        point(100.0, 10.0)
    );
    assert_eq!(
        resolve_object_position(".5% 12.5%", 100.0, 50.0),
        point(0.5, 6.25)
    );
    assert_eq!(
        resolve_object_position("50px% 25%", 100.0, 50.0),
        point(50.0, 12.5)
    );
    assert_eq!(
        resolve_object_position("abc% 50%", 100.0, 50.0),
        point(50.0, 25.0)
    );
    assert_eq!(
        resolve_object_position("% 50%", 100.0, 50.0),
        point(50.0, 25.0)
    );
    // Trim + split on runs of whitespace (tabs and newlines are whitespace too).
    assert_eq!(
        resolve_object_position("  left   top  ", 100.0, 50.0),
        point(0.0, 0.0)
    );
    assert_eq!(
        resolve_object_position("\tright\nbottom", 100.0, 50.0),
        point(100.0, 50.0)
    );
    // A third token is ignored.
    assert_eq!(
        resolve_object_position("left top 40px", 100.0, 50.0),
        point(0.0, 0.0)
    );
}

// ---------------------------------------------------------------------------------------------
// PLH-004 / PLH-006 — draw rect (canvas path and CSS-background fallback share this maths)
// ---------------------------------------------------------------------------------------------

fn natural() -> Size {
    Size {
        width: 200.0,
        height: 200.0,
    }
}

fn media_box() -> Size {
    Size {
        width: 400.0,
        height: 300.0,
    }
}

#[test]
fn plh_004_cover_scales_to_fill_and_crops() {
    let r = placeholder_draw_rect(natural(), media_box(), ObjectFit::Cover, "center");
    // scale = max(400/200, 300/200) = 2 -> 400x400; free = (0, -100) -> centred y = -50.
    assert!(approx(r.left, 0.0) && approx(r.top, -50.0), "{r:?}");
    assert!(approx(r.width, 400.0) && approx(r.height, 400.0), "{r:?}");
    assert!(approx(r.right(), 400.0) && approx(r.bottom(), 350.0));
}

#[test]
fn plh_004_contain_scales_to_fit_and_letterboxes() {
    let r = placeholder_draw_rect(natural(), media_box(), ObjectFit::Contain, "center");
    // scale = min(2, 1.5) = 1.5 -> 300x300; free = (100, 0) -> centred x = 50.
    assert!(approx(r.left, 50.0) && approx(r.top, 0.0), "{r:?}");
    assert!(approx(r.width, 300.0) && approx(r.height, 300.0), "{r:?}");
}

#[test]
fn plh_004_object_position_places_the_letterbox_rect() {
    // 'left top' anchors the overflow at the top-left corner: offset 0 on both axes.
    let cover_left_top =
        placeholder_draw_rect(natural(), media_box(), ObjectFit::Cover, "left top");
    assert!(
        approx(cover_left_top.left, 0.0) && approx(cover_left_top.top, 0.0),
        "{cover_left_top:?}"
    );
    let contain_right_bottom =
        placeholder_draw_rect(natural(), media_box(), ObjectFit::Contain, "right bottom");
    assert!(
        approx(contain_right_bottom.left, 100.0) && approx(contain_right_bottom.top, 0.0),
        "{contain_right_bottom:?}"
    );
    let cover_25_75 = placeholder_draw_rect(natural(), media_box(), ObjectFit::Cover, "25% 75%");
    assert!(
        approx(cover_25_75.left, 0.0) && approx(cover_25_75.top, -75.0),
        "{cover_25_75:?}"
    );
}

#[test]
fn plh_004_cover_of_matching_ratio_is_identity() {
    let r = placeholder_draw_rect(
        Size {
            width: 1600.0,
            height: 900.0,
        },
        Size {
            width: 1280.0,
            height: 720.0,
        },
        ObjectFit::Cover,
        "center",
    );
    assert!(approx(r.left, 0.0) && approx(r.top, 0.0), "{r:?}");
    assert!(approx(r.width, 1280.0) && approx(r.height, 720.0), "{r:?}");
}

#[test]
fn plh_004_contain_uses_the_natural_ratio() {
    // natural 400x300 in a 200x200 box: scale = 0.5 -> 200x150, centred vertically at 25.
    let r = placeholder_draw_rect(
        Size {
            width: 400.0,
            height: 300.0,
        },
        Size {
            width: 200.0,
            height: 200.0,
        },
        ObjectFit::Contain,
        "center",
    );
    assert!(approx(r.left, 0.0) && approx(r.top, 25.0), "{r:?}");
    assert!(approx(r.width, 200.0) && approx(r.height, 150.0), "{r:?}");
}

#[test]
fn plh_004_fractional_scale_keeps_the_formula_order() {
    let nat = Size {
        width: 3.0,
        height: 7.0,
    };
    let bx = Size {
        width: 100.0,
        height: 50.0,
    };
    let scale = js_min(bx.width / nat.width, bx.height / nat.height);
    let r = placeholder_draw_rect(nat, bx, ObjectFit::Contain, "center");
    assert_eq!(r.width, nat.width * scale);
    assert_eq!(r.height, nat.height * scale);
    assert!(approx(r.width, 21.428571428571427), "{r:?}");
    assert!(approx(r.height, 50.0), "{r:?}");
    assert!(approx(r.left, (100.0 - r.width) / 2.0), "{r:?}");
    assert!(approx(r.top, 0.0), "{r:?}");
}

// ---------------------------------------------------------------------------------------------
// PLH-001 / PLH-002 — the decision at "item became visible"
//   (lightbox-placeholder.test.tsx: "does nothing when the destination image is already loaded",
//    "warns in dev when a Trigger has no imageRef")
// ---------------------------------------------------------------------------------------------

#[test]
fn plh_001_decoded_destination_paints_nothing() {
    let p = Placeholder::on_visible(true, true, false);
    assert!(!p.showing, "cache hit: no placeholder");
    assert!(!p.wants_frame());
    // Even with an open transition pending, an already decoded image needs no bridge.
    assert!(!Placeholder::on_visible(true, true, true).showing);
}

#[test]
fn plh_001_no_destination_image_paints_nothing() {
    let p = Placeholder::on_visible(false, false, false);
    assert!(!p.showing);
    assert!(!p.wants_frame());
}

#[test]
fn plh_002_source_present_arms_the_placeholder() {
    let p = Placeholder::on_visible(false, true, false);
    assert!(p.showing);
    assert!(p.open_settled, "no open transition was pending");
    assert!(!p.loaded && !p.decode_settled && !p.painted);
    assert_eq!(p.painted_from_frame, None);
    assert!(!p.wants_frame(), "nothing to wait for before load");
}

// ---------------------------------------------------------------------------------------------
// PLH-010 — removal needs (a) painted and (b) open settled, whichever lands last
//   (lightbox-placeholder.test.tsx: "defers clearing the placeholder until after the image
//    paints (Safari flash fix)", "holds the placeholder until the open transition finishes")
// ---------------------------------------------------------------------------------------------

#[test]
fn plh_010_loaded_alone_keeps_the_placeholder() {
    let mut p = Placeholder::on_visible(false, true, false);
    p.on_event(PlaceholderEvent::Loaded, fc(10));
    assert!(p.showing, "load only means the bytes arrived");
    for f in 10..20 {
        assert!(!p.on_frame(fc(f)));
    }
    assert!(p.showing);
    assert!(!p.wants_frame());
}

#[test]
fn plh_010_two_frames_after_decode_remove_the_placeholder() {
    let mut p = Placeholder::on_visible(false, true, false);
    p.on_event(PlaceholderEvent::Loaded, fc(10));
    p.on_event(PlaceholderEvent::DecodeSettled, fc(10));
    assert!(p.wants_frame());
    assert!(!p.on_frame(fc(10)), "same frame is too early");
    assert!(!p.on_frame(fc(11)), "one frame is too early");
    assert!(!p.painted);
    assert!(p.on_frame(fc(12)), "removed exactly two frames later");
    assert!(p.painted);
    assert!(!p.showing);
    assert!(!p.wants_frame());
    assert!(!p.on_frame(fc(13)));
}

#[test]
fn plh_010_open_gate_holds_after_the_image_painted() {
    let mut p = Placeholder::on_visible(false, true, true);
    assert!(!p.open_settled);
    p.on_event(PlaceholderEvent::Loaded, fc(5));
    p.on_event(PlaceholderEvent::DecodeSettled, fc(5));
    for f in 6..=12 {
        assert!(!p.on_frame(fc(f)), "the open morph is still running");
    }
    assert!(p.painted && p.showing);
    assert!(
        !p.wants_frame(),
        "painted: only the settle signal is missing"
    );
    // What completes last removes the placeholder once; the settle fires from an event.
    p.on_event(PlaceholderEvent::OpenSettled, fc(12));
    assert!(!p.showing);
    assert!(!p.on_frame(fc(13)));
}

#[test]
fn plh_010_open_settled_before_paint_waits_for_the_frames() {
    let mut p = Placeholder::on_visible(false, true, true);
    p.on_event(PlaceholderEvent::OpenSettled, fc(1));
    assert!(p.showing, "settled but nothing painted yet");
    p.on_event(PlaceholderEvent::Loaded, fc(2));
    p.on_event(PlaceholderEvent::DecodeSettled, fc(2));
    assert!(!p.on_frame(fc(3)));
    assert!(p.showing && !p.painted);
    assert!(
        p.on_frame(fc(4)),
        "removal is driven by the frame that paints"
    );
    assert!(!p.showing);
}

#[test]
fn plh_010_removal_happens_once_and_late_events_are_ignored() {
    let mut p = Placeholder::on_visible(false, true, false);
    p.on_event(PlaceholderEvent::Loaded, fc(0));
    p.on_event(PlaceholderEvent::DecodeSettled, fc(0));
    assert!(p.on_frame(fc(2)));
    assert!(!p.showing);
    p.on_event(PlaceholderEvent::Loaded, fc(3));
    p.on_event(PlaceholderEvent::DecodeSettled, fc(3));
    p.on_event(PlaceholderEvent::OpenSettled, fc(3));
    p.on_event(PlaceholderEvent::Hidden, fc(3));
    assert!(!p.showing);
    assert!(!p.on_frame(fc(4)));
}

#[test]
fn plh_010_frame_counts_are_frames_not_milliseconds() {
    // The same 2-frame countdown at 120 Hz (EMU-013).
    let mut p = Placeholder::on_visible(false, true, false);
    p.on_event(PlaceholderEvent::Loaded, fc(100));
    p.on_event(PlaceholderEvent::DecodeSettled, fc(100));
    assert!(!p.on_frame(fc(101)));
    assert!(p.on_frame(fc(102)));
}

// ---------------------------------------------------------------------------------------------
// PLH-011 — edge cases
// ---------------------------------------------------------------------------------------------

#[test]
fn plh_011_decode_before_load_is_not_a_paint() {
    // ramka only calls decode() from the load handler: a settle without load cannot paint, so a
    // broken destination (error, never load) keeps the placeholder.
    let mut p = Placeholder::on_visible(false, true, false);
    p.on_event(PlaceholderEvent::DecodeSettled, fc(1));
    assert_eq!(p.painted_from_frame, None);
    for f in 2..12 {
        assert!(!p.on_frame(fc(f)));
    }
    assert!(p.showing);
    // A later load + settle does schedule removal normally.
    p.on_event(PlaceholderEvent::Loaded, fc(12));
    p.on_event(PlaceholderEvent::DecodeSettled, fc(12));
    assert!(p.on_frame(fc(14)));
    assert!(!p.showing);
}

#[test]
fn plh_011_broken_image_keeps_the_placeholder_until_the_item_leaves() {
    let mut p = Placeholder::on_visible(false, true, false);
    for f in 0..60 {
        assert!(!p.on_frame(fc(f)));
    }
    assert!(
        p.showing,
        "an image that never loads never clears the bridge"
    );
    p.on_event(PlaceholderEvent::Hidden, fc(60));
    assert!(!p.showing);
}

#[test]
fn plh_011_decode_rejection_still_removes_the_placeholder() {
    // In ramka the rejection handler is the resolve handler (the same scheduleRestore fn).
    let mut p = Placeholder::on_visible(false, true, false);
    p.on_event(PlaceholderEvent::Loaded, fc(0));
    p.on_event(PlaceholderEvent::DecodeSettled, fc(0));
    assert!(p.on_frame(fc(2)));
    assert!(!p.showing);
}

#[test]
fn plh_011_neighbours_after_the_open_wait_only_for_the_paint() {
    let opening = Placeholder::on_visible(false, true, true);
    let neighbour = Placeholder::on_visible(false, true, false);
    assert!(!opening.open_settled);
    assert!(
        neighbour.open_settled,
        "items visible after the open are not gated"
    );
}

#[test]
fn plh_010_hidden_cancels_a_pending_countdown() {
    let mut p = Placeholder::on_visible(false, true, false);
    p.on_event(PlaceholderEvent::Loaded, fc(10));
    p.on_event(PlaceholderEvent::DecodeSettled, fc(10));
    assert!(p.wants_frame());
    p.on_event(PlaceholderEvent::Hidden, fc(11));
    assert!(!p.showing);
    assert!(!p.painted);
    assert_eq!(p.painted_from_frame, None, "pending frames are cancelled");
    assert!(!p.on_frame(fc(12)));
}

#[test]
fn plh_002_a_new_visibility_starts_from_scratch() {
    // Navigating past the preload window: the item leaves visibility (state destroyed), then the
    // new destination image arms a fresh placeholder with the new source.
    let mut first = Placeholder::on_visible(false, true, false);
    first.on_event(PlaceholderEvent::Loaded, fc(0));
    first.on_event(PlaceholderEvent::DecodeSettled, fc(0));
    first.on_event(PlaceholderEvent::Hidden, fc(1));
    assert!(!first.showing);
    let second = Placeholder::on_visible(false, true, false);
    assert!(second.showing && !second.loaded && !second.decode_settled);
    assert_eq!(
        Placeholder::on_visible(true, true, false),
        Placeholder::default(),
        "a cache hit after navigation paints nothing"
    );
}
