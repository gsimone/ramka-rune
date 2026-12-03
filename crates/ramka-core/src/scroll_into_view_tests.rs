//! Tests for `scroll_into_view`: ramka's `L/scroll-trigger.test.ts` (CLS-020) plus the CSSOM vectors of
//! STI-001, STI-010..012, UI-627, UI-713 and EMU-006/007 (PLAN §1.1 rule 9).

use std::cell::RefCell;

use super::*;

const REL: f64 = 1e-9;

fn close(actual: f64, expected: f64) {
    let tol = if expected.abs() > 1.0 {
        expected.abs() * REL
    } else {
        REL
    };
    assert!(
        (actual - expected).abs() <= tol,
        "expected {expected} +/- {tol}, got {actual}"
    );
}

fn close_point(actual: Point, expected: Point) {
    close(actual.x, expected.x);
    close(actual.y, expected.y);
}

fn zero_insets() -> Insets {
    Insets {
        top: 0.0,
        right: 0.0,
        bottom: 0.0,
        left: 0.0,
    }
}

fn page() -> ScrollIntoViewInput {
    ScrollIntoViewInput {
        element: Rect::new(100.0, 100.0, 100.0, 100.0),
        margin: zero_insets(),
        scrollport: Rect::new(0.0, 0.0, 1280.0, 720.0),
        padding: zero_insets(),
        scroll: Point::new(0.0, 0.0),
        scroll_max: Point::new(4000.0, 4000.0),
        dir: Dir::Ltr,
    }
}

// --- CLS-020 / L/scroll-trigger.test.ts -------------------------------------------------------------------

struct HasTrigger {
    set: Vec<usize>,
    calls: RefCell<Vec<usize>>,
}

impl HasTrigger {
    fn new(indexes: &[usize]) -> Self {
        HasTrigger {
            set: indexes.to_vec(),
            calls: RefCell::new(Vec::new()),
        }
    }
    fn has(&self, index: usize) -> bool {
        self.calls.borrow_mut().push(index);
        self.set.contains(&index)
    }
    fn call_count(&self) -> usize {
        self.calls.borrow().len()
    }
}

// L/scroll-trigger.test.ts:10 — 'lands on the active item under morphTo="active", trigger or not'
#[test]
fn cls020_lands_on_the_active_item_under_morph_to_active() {
    let has = HasTrigger::new(&[]);
    assert_eq!(
        resolve_trigger_index(4, MorphTo::Active, Some(0), &|i| has.has(i), 10),
        4
    );
}

// L/scroll-trigger.test.ts:14 — 'lands on the opening item under morphTo="origin"'
#[test]
fn cls020_lands_on_the_opening_item_under_morph_to_origin() {
    let has = HasTrigger::new(&[4]);
    assert_eq!(
        resolve_trigger_index(4, MorphTo::Origin, Some(1), &|i| has.has(i), 10),
        1
    );
    // The TS returns `openingIndex` blindly, even when it is the `-1` "no opening trigger" value: the port
    // keeps that distinct from every real index (ICR C-STI-1).
    let has = HasTrigger::new(&[4]);
    assert_eq!(
        resolve_trigger_index(4, MorphTo::Origin, None, &|i| has.has(i), 10),
        NO_TRIGGER_INDEX
    );
    assert_ne!(NO_TRIGGER_INDEX, 0);
}

// L/scroll-trigger.test.ts:18 — 'prefers the active item under morphTo="closest" when it has a trigger'
#[test]
fn cls020_prefers_the_active_item_under_morph_to_closest() {
    let has = HasTrigger::new(&[3, 4, 5]);
    assert_eq!(
        resolve_trigger_index(4, MorphTo::Closest, Some(0), &|i| has.has(i), 10),
        4
    );
}

// L/scroll-trigger.test.ts:22 — 'breaks a closest tie toward the earlier item'
#[test]
fn cls020_breaks_a_closest_tie_toward_the_earlier_item() {
    let has = HasTrigger::new(&[2, 6]);
    assert_eq!(
        resolve_trigger_index(4, MorphTo::Closest, Some(0), &|i| has.has(i), 10),
        2
    );
}

// L/scroll-trigger.test.ts:26 — 'finds the nearest trigger far from the active item, on either side'
#[test]
fn cls020_finds_the_nearest_trigger_far_from_the_active_item() {
    let has = HasTrigger::new(&[3]);
    assert_eq!(
        resolve_trigger_index(950, MorphTo::Closest, Some(0), &|i| has.has(i), 1000),
        3
    );
    let has = HasTrigger::new(&[997]);
    assert_eq!(
        resolve_trigger_index(2, MorphTo::Closest, Some(0), &|i| has.has(i), 1000),
        997
    );
}

// L/scroll-trigger.test.ts:33 — 'stops at the first trigger instead of scanning the gallery'
#[test]
fn cls020_stops_at_the_first_trigger_instead_of_scanning() {
    let has = HasTrigger::new(&[5, 900]);
    assert_eq!(
        resolve_trigger_index(4, MorphTo::Closest, Some(0), &|i| has.has(i), 1000),
        5
    );
    // Active (4), then 3 and 5.
    assert_eq!(has.call_count(), 3);
    assert_eq!(*has.calls.borrow(), vec![4, 3, 5]);
}

// L/scroll-trigger.test.ts:39 — 'falls back to the active item when no item has a trigger'
#[test]
fn cls020_falls_back_to_the_active_item_when_no_item_has_a_trigger() {
    let has = HasTrigger::new(&[]);
    assert_eq!(
        resolve_trigger_index(4, MorphTo::Closest, Some(0), &|i| has.has(i), 10),
        4
    );
    // The search ends at the gallery's edges (the TS bound: `<= 2 * itemCount + 1` calls).
    assert!(has.call_count() <= 2 * 10 + 1);
    // Every index quoted to the predicate is a real index (the TS also asks about -1 / itemCount, where its
    // own `Boolean(triggerAt(index))` predicate answers false — ICR C-STI-2).
    assert!(has.calls.borrow().iter().all(|&i| i < 10));
}

// --- STI-010: nearest -------------------------------------------------------------------------------------

#[test]
fn sti010_nearest_leaves_a_fully_visible_element_alone() {
    let mut input = page();
    input.element = Rect::new(100.0, 100.0, 100.0, 100.0);
    close_point(
        scroll_into_view_target(&input, ScrollAlign::Nearest, ScrollAlign::Nearest),
        Point::new(0.0, 0.0),
    );
}

#[test]
fn sti010_nearest_scrolls_to_the_scrollport_start_when_the_element_is_above() {
    let mut input = page();
    input.scroll = Point::new(0.0, 200.0);
    // margin-inflated box -50..0 sits 50 px above the padded top edge.
    input.element = Rect::new(100.0, -50.0, 100.0, 50.0);
    close_point(
        scroll_into_view_target(&input, ScrollAlign::Nearest, ScrollAlign::Nearest),
        Point::new(0.0, 150.0),
    );
}

#[test]
fn sti010_nearest_scrolls_to_the_scrollport_end_when_the_element_is_below() {
    let mut input = page();
    input.element = Rect::new(100.0, 900.0, 100.0, 50.0);
    // b = 950 > B = 720 and |E| < |P| -> align b with B: 950 - 720.
    close_point(
        scroll_into_view_target(&input, ScrollAlign::Nearest, ScrollAlign::Nearest),
        Point::new(0.0, 230.0),
    );
}

#[test]
fn sti010_nearest_does_not_scroll_a_taller_element_covering_the_scrollport() {
    let mut input = page();
    // a < A and b > B: no scroll on this axis.
    input.element = Rect::new(100.0, -100.0, 100.0, 1000.0);
    close_point(
        scroll_into_view_target(&input, ScrollAlign::Nearest, ScrollAlign::Nearest),
        Point::new(0.0, 0.0),
    );
}

#[test]
fn sti010_nearest_aligns_the_end_of_a_taller_element_that_starts_above() {
    let mut input = page();
    input.scroll = Point::new(0.0, 500.0);
    // b = 900 is inside, a = -100 is above: |E| > |P| -> align b with B.
    input.element = Rect::new(100.0, -600.0, 100.0, 1000.0);
    close_point(
        scroll_into_view_target(&input, ScrollAlign::Nearest, ScrollAlign::Nearest),
        Point::new(0.0, 180.0),
    );
}

#[test]
fn sti010_nearest_aligns_the_start_of_a_taller_element_that_ends_below() {
    let mut input = page();
    input.element = Rect::new(100.0, 100.0, 100.0, 1000.0);
    close_point(
        scroll_into_view_target(&input, ScrollAlign::Nearest, ScrollAlign::Nearest),
        Point::new(0.0, 100.0),
    );
}

#[test]
fn sti010_nearest_does_not_scroll_when_the_element_size_equals_the_scrollport() {
    let mut input = page();
    // |E| == |P| matches none of the four rules (strict comparisons).
    input.element = Rect::new(0.0, -10.0, 1280.0, 720.0);
    close_point(
        scroll_into_view_target(&input, ScrollAlign::Nearest, ScrollAlign::Nearest),
        Point::new(0.0, 0.0),
    );
}

#[test]
fn sti010_nearest_measures_from_the_scrollport_origin() {
    // A nested scroller at client (100, 200): content coordinates start at its own padding edge, so
    // the client rect has the scrollport origin removed before the scroll offset is added (CSSOM).
    let mut input = page();
    input.scrollport = Rect::new(100.0, 200.0, 800.0, 600.0);
    input.scroll = Point::new(300.0, 300.0);
    input.element = Rect::new(-100.0, -100.0, 100.0, 50.0);
    // horizontal: a = -100 - 100 + 300 = 100, A = 300, |E| < |P| -> align a (100)
    // vertical:   a = -100 - 200 + 300 = 0,   A = 300, |E| < |P| -> align a but clamped to 0
    close_point(
        scroll_into_view_target(&input, ScrollAlign::Nearest, ScrollAlign::Nearest),
        Point::new(100.0, 0.0),
    );
}

#[test]
fn sti010_nearest_does_not_reset_the_other_axis() {
    let mut input = page();
    input.scroll = Point::new(37.0, 200.0);
    input.element = Rect::new(100.0, -50.0, 100.0, 50.0);
    let target = scroll_into_view_target(&input, ScrollAlign::Nearest, ScrollAlign::Nearest);
    close(target.x, 37.0);
    close(target.y, 150.0);
}

// --- STI-010: start / center / end ------------------------------------------------------------------------

#[test]
fn sti010_start_center_end_align_the_requested_edge() {
    let mut input = page();
    input.element = Rect::new(100.0, 1000.0, 100.0, 100.0);
    close(
        scroll_into_view_target(&input, ScrollAlign::Start, ScrollAlign::Nearest).y,
        1000.0,
    );
    close(
        scroll_into_view_target(&input, ScrollAlign::Center, ScrollAlign::Nearest).y,
        690.0,
    );
    close(
        scroll_into_view_target(&input, ScrollAlign::End, ScrollAlign::Nearest).y,
        380.0,
    );
}

#[test]
fn sti010_start_center_end_honour_padding() {
    let mut input = page();
    input.padding = Insets {
        top: 30.0,
        right: 0.0,
        bottom: 40.0,
        left: 0.0,
    };
    input.element = Rect::new(100.0, 1000.0, 100.0, 100.0);
    close(
        scroll_into_view_target(&input, ScrollAlign::Start, ScrollAlign::Nearest).y,
        970.0,
    );
    close(
        scroll_into_view_target(&input, ScrollAlign::Center, ScrollAlign::Nearest).y,
        695.0,
    );
    close(
        scroll_into_view_target(&input, ScrollAlign::End, ScrollAlign::Nearest).y,
        420.0,
    );
}

#[test]
fn sti010_clamps_to_the_scroll_range() {
    let mut input = page();
    input.scroll_max = Point::new(4000.0, 2000.0);
    input.element = Rect::new(100.0, 5000.0, 100.0, 100.0);
    close(
        scroll_into_view_target(&input, ScrollAlign::Nearest, ScrollAlign::Nearest).y,
        2000.0,
    );
    let mut input = page();
    input.element = Rect::new(100.0, -100.0, 100.0, 50.0);
    close(
        scroll_into_view_target(&input, ScrollAlign::Nearest, ScrollAlign::Nearest).y,
        0.0,
    );
}

// UI-627 / UI-713 / STI-012 / EMU-006: the homepage repositions the page while the overlay covers it, so the
// close morph lands on a tile that is on screen with the tile's 48 px `scroll-margin` honoured.
#[test]
fn ui627_ui713_nearest_honours_scroll_margin_and_scroll_padding() {
    let mut input = page();
    input.margin = Insets {
        top: 48.0,
        right: 48.0,
        bottom: 48.0,
        left: 48.0,
    };
    // < md: document `scroll-padding-block-start: 56px`.
    input.padding = Insets {
        top: 56.0,
        right: 0.0,
        bottom: 0.0,
        left: 0.0,
    };
    input.scroll = Point::new(0.0, 300.0);
    input.element = Rect::new(100.0, 30.0, 100.0, 100.0);
    // a = 30 - 48 + 300 = 282, A = 300 + 56 = 356 -> align a with A: 282 - 56.
    close_point(
        scroll_into_view_target(&input, ScrollAlign::Nearest, ScrollAlign::Nearest),
        Point::new(0.0, 226.0),
    );
}

#[test]
fn sti012_instant_reposition_puts_the_close_target_on_screen_with_48px_clearance() {
    // AT-H14's geometry: tile #11 (235 x 161.563 at x 741, UI-630) far below the fold at 1280 x 720.
    let mut input = page();
    input.margin = Insets {
        top: 48.0,
        right: 48.0,
        bottom: 48.0,
        left: 48.0,
    };
    input.element = Rect::new(741.0, 1400.0, 235.0, 161.563);
    let target = scroll_into_view_target(&input, ScrollAlign::Nearest, ScrollAlign::Nearest);
    close(target.x, 0.0);
    close(target.y, 889.563);
    // Re-run with the page at the computed offset and the tile's new client rect: it is fully visible, 48 px
    // clear on both sides, so another run changes nothing.
    input.scroll = target;
    input.element = Rect::new(741.0, 1400.0 - target.y, 235.0, 161.563);
    let again = scroll_into_view_target(&input, ScrollAlign::Nearest, ScrollAlign::Nearest);
    close_point(again, target);
    let top = 1400.0 - target.y;
    close(top, 510.437);
    close(top - 48.0, 462.437);
    assert!(top >= 48.0);
    assert!(top + 161.563 <= 720.0 - 48.0 + 1e-9);
}

// --- STI-010: RTL inline axis (logical alignment, mirrored) -----------------------------------------------

#[test]
fn sti010_rtl_inline_start_aligns_the_right_edges() {
    let mut input = page();
    input.dir = Dir::Rtl;
    input.element = Rect::new(100.0, 100.0, 100.0, 100.0);
    close(
        scroll_into_view_target(&input, ScrollAlign::Nearest, ScrollAlign::Start).x,
        1080.0,
    );
}

#[test]
fn sti010_rtl_inline_end_aligns_the_left_edges() {
    let mut input = page();
    input.dir = Dir::Rtl;
    input.scroll = Point::new(500.0, 0.0);
    input.element = Rect::new(100.0, 100.0, 100.0, 100.0);
    close(
        scroll_into_view_target(&input, ScrollAlign::Nearest, ScrollAlign::End).x,
        400.0,
    );
}

#[test]
fn sti010_rtl_inline_nearest_mirrors_the_edges() {
    // Cut off beyond the inline end (the left edge under RTL) -> align with B.
    let mut input = page();
    input.dir = Dir::Rtl;
    input.scroll = Point::new(300.0, 0.0);
    input.element = Rect::new(-50.0, 100.0, 100.0, 100.0);
    close(
        scroll_into_view_target(&input, ScrollAlign::Nearest, ScrollAlign::Nearest).x,
        350.0,
    );
    // Cut off beyond the inline start (the right edge under RTL) -> align with A.
    let mut input = page();
    input.dir = Dir::Rtl;
    input.scroll = Point::new(300.0, 0.0);
    input.element = Rect::new(1240.0, 100.0, 100.0, 100.0);
    close(
        scroll_into_view_target(&input, ScrollAlign::Nearest, ScrollAlign::Nearest).x,
        240.0,
    );
    // The LTR mirror of the first case aligns the other edge: 1240..1340 -> 360.
    let mut input = page();
    input.scroll = Point::new(300.0, 0.0);
    input.element = Rect::new(1240.0, 100.0, 100.0, 100.0);
    close(
        scroll_into_view_target(&input, ScrollAlign::Nearest, ScrollAlign::Nearest).x,
        360.0,
    );
}

#[test]
fn sti010_rtl_does_not_mirror_the_block_axis() {
    let mut ltr = page();
    ltr.element = Rect::new(100.0, 900.0, 100.0, 50.0);
    let mut rtl = ltr;
    rtl.dir = Dir::Rtl;
    close(
        scroll_into_view_target(&ltr, ScrollAlign::Nearest, ScrollAlign::Nearest).y,
        scroll_into_view_target(&rtl, ScrollAlign::Nearest, ScrollAlign::Nearest).y,
    );
}

#[test]
fn sti010_rtl_inline_padding_is_mirrored() {
    let mut input = page();
    input.dir = Dir::Rtl;
    input.padding = Insets {
        top: 0.0,
        right: 24.0,
        bottom: 0.0,
        left: 12.0,
    };
    input.element = Rect::new(100.0, 100.0, 100.0, 100.0);
    // inline-start padding is the right inset: 1080 - 24.
    close(
        scroll_into_view_target(&input, ScrollAlign::Nearest, ScrollAlign::Start).x,
        1056.0,
    );
    let mut input = page();
    input.padding = Insets {
        top: 0.0,
        right: 24.0,
        bottom: 0.0,
        left: 12.0,
    };
    input.element = Rect::new(100.0, 100.0, 100.0, 100.0);
    // LTR inline-start padding is the left inset: 100 - 12.
    close(
        scroll_into_view_target(&input, ScrollAlign::Nearest, ScrollAlign::Start).x,
        88.0,
    );
}

// --- STI-001: option resolution ---------------------------------------------------------------------------

fn option(moment: ScrollMoment) -> ScrollOption {
    ScrollOption {
        moment,
        behavior: None,
        block: None,
        inline: None,
        reveal: false,
    }
}

#[test]
fn sti001_resolves_the_first_option_for_the_moment_with_the_defaults() {
    let config = [
        option(ScrollMoment::OnChange),
        ScrollOption {
            moment: ScrollMoment::OnOpenComplete,
            behavior: Some(ScrollBehavior::Instant),
            block: Some(ScrollAlign::Center),
            inline: Some(ScrollAlign::Start),
            reveal: true,
        },
        ScrollOption {
            moment: ScrollMoment::OnChange,
            behavior: Some(ScrollBehavior::Instant),
            block: Some(ScrollAlign::End),
            inline: Some(ScrollAlign::End),
            reveal: true,
        },
    ];
    assert_eq!(
        resolve_scroll_trigger_option(&config, ScrollMoment::OnChange),
        Some(ResolvedScrollTrigger {
            behavior: ScrollBehavior::Smooth,
            block: ScrollAlign::Nearest,
            inline: ScrollAlign::Nearest,
            reveal: false,
        })
    );
    assert_eq!(
        resolve_scroll_trigger_option(&config, ScrollMoment::OnOpenComplete),
        Some(ResolvedScrollTrigger {
            behavior: ScrollBehavior::Instant,
            block: ScrollAlign::Center,
            inline: ScrollAlign::Start,
            reveal: true,
        })
    );
    assert_eq!(
        resolve_scroll_trigger_option(&config, ScrollMoment::OnClose),
        None
    );
}

#[test]
fn sti001_empty_config_disables_every_moment() {
    for moment in [
        ScrollMoment::OnChange,
        ScrollMoment::OnOpenComplete,
        ScrollMoment::OnClose,
    ] {
        assert_eq!(resolve_scroll_trigger_option(&[], moment), None);
    }
}

#[test]
fn sti001_partial_options_keep_per_field_defaults() {
    let config = [ScrollOption {
        moment: ScrollMoment::OnClose,
        behavior: Some(ScrollBehavior::Instant),
        block: None,
        inline: Some(ScrollAlign::Center),
        reveal: false,
    }];
    assert_eq!(
        resolve_scroll_trigger_option(&config, ScrollMoment::OnClose),
        Some(ResolvedScrollTrigger {
            behavior: ScrollBehavior::Instant,
            block: ScrollAlign::Nearest,
            inline: ScrollAlign::Center,
            reveal: false,
        })
    );
}

// --- STI-011 / EMU-007: Chromium programmatic smooth scroll ------------------------------------------------

#[test]
fn sti011_duration_is_sqrt_of_the_largest_axis_distance_over_60() {
    let scroll = SmoothScroll::new(Point::new(0.0, 0.0), Point::new(300.0, 400.0), 1000.0);
    // |delta| = 400 -> sqrt = 20 -> 20 / 60 s.
    close(scroll.duration_ms, 20.0 / 60.0 * 1000.0);
    close(scroll.duration_ms, 333.333_333_333_333_3);
    // A short move: 9 px -> 3 / 60 s = 50 ms.
    let scroll = SmoothScroll::new(Point::new(10.0, 10.0), Point::new(19.0, 10.0), 0.0);
    close(scroll.duration_ms, 50.0);
}

#[test]
fn sti011_duration_is_capped_at_42_over_60_seconds() {
    // 3000 px -> sqrt = 54.77 > 42 -> 42 / 60 s = 700 ms.
    let scroll = SmoothScroll::new(Point::new(0.0, 0.0), Point::new(3000.0, 0.0), 0.0);
    close(scroll.duration_ms, 700.0);
    // Exactly at the cap.
    let scroll = SmoothScroll::new(Point::new(0.0, 0.0), Point::new(42.0 * 42.0, 0.0), 0.0);
    close(scroll.duration_ms, 700.0);
}

#[test]
fn sti011_sample_follows_ease_in_out_and_ends_on_the_target() {
    let from = Point::new(10.0, 20.0);
    let to = Point::new(410.0, 820.0);
    let scroll = SmoothScroll::new(from, to, 500.0);
    let duration = scroll.duration_ms;
    // Before the start.
    assert_eq!(scroll.sample(0.0), (from, false));
    assert_eq!(scroll.sample(500.0), (from, false));
    // p = 0.5 -> ease-in-out(0.5) = 0.5 -> the linear midpoint.
    let (mid, done) = scroll.sample(500.0 + duration / 2.0);
    assert!(!done);
    close_point(mid, Point::new(210.0, 420.0));
    // p = 0.25 -> cubic-bezier(0.42, 0, 0.58, 1) ~ 0.12917 (slow start).
    let (quarter, done) = scroll.sample(500.0 + duration / 4.0);
    assert!(!done);
    // cubic-bezier(0.42, 0, 0.58, 1) solved for x = 0.25 gives y ~ 0.129162 (UI-702 solver tolerance).
    assert!((quarter.x - (10.0 + 400.0 * 0.12916193)).abs() < 5e-4);
    assert!(quarter.x < 10.0 + 400.0 * 0.25);
    // The end value is the target itself, exactly.
    assert_eq!(scroll.sample(500.0 + duration), (to, true));
    assert_eq!(scroll.sample(500.0 + duration * 10.0), (to, true));
}

#[test]
fn sti011_a_zero_length_scroll_is_instantly_done() {
    let from = Point::new(12.0, 34.0);
    let scroll = SmoothScroll::new(from, from, 0.0);
    close(scroll.duration_ms, 0.0);
    assert_eq!(scroll.sample(0.0), (from, true));
    assert_eq!(scroll.sample(-5.0), (from, true));
}

#[test]
fn sti011_positions_advance_monotonically() {
    let scroll = SmoothScroll::new(Point::new(0.0, 0.0), Point::new(0.0, 900.0), 0.0);
    let mut previous = -1.0;
    let mut t = 0.0;
    while t < scroll.duration_ms {
        let (p, done) = scroll.sample(t);
        assert!(!done || t >= scroll.duration_ms);
        assert!(p.y > previous);
        previous = p.y;
        t += scroll.duration_ms / 16.0;
    }
    assert!(previous > 0.0);
}
