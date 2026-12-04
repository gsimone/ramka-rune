//! AT-E01…E07. Owner: **T-CAROUSEL**. Ported from `e2e/carousel.spec.ts`; Setup → Input → Expected per
//! SPEC-ui §12.2 with the §12.1 tolerances (one frame on event times, 0.5 px on positions).
//!
//! Every test boots F-PHOTOS (H-09) at the desktop profile (H-02) unless it says otherwise, opens the
//! trigger Playwright's `openLightbox` opens, and settles it (H-03).

use ramka::core::NavDirection;
use ramka_acceptance::{Device, FRAME_MS, H};
use ramka_demo::FixtureKind;

/// A wheel/fling is in flight after the scroll; wait for the snap to land (H-03's settle).
fn settle_and_index(h: &mut H) -> usize {
    assert!(h.settle(), "the carousel never came to rest within 5 s");
    h.active_index()
}

/// Count the `[data-ramka-slide]` boxes currently presented (all of them exist at all times).
fn slide_count(h: &H) -> usize {
    h.rt.elements()
        .into_iter()
        .filter(|e| !e.exiting)
        .filter(|e| {
            e.key
                .as_deref()
                .is_some_and(|k| k.starts_with("ramka/slide-"))
        })
        .count()
}

/// AT-E01: arrow keys move and report position (UI-002, UI-006, UI-107).
#[test]
fn at_e01_arrow_keys_move_and_report_position() {
    let mut h = H::new(FixtureKind::Photos, Device::Desktop1280);
    h.open_at(0);

    // Initial: index 0, forward, "1 of 48".
    assert_eq!(h.active_index(), 0);
    assert_eq!(h.direction(), NavDirection::Forward);
    assert_eq!(h.counter_text().as_deref(), Some("1 of 48"));

    // ArrowRight: one step forward, counter in the same frame as the commit (UI-006).
    h.key_str("ArrowRight");
    assert_eq!(h.active_index(), 1, "ArrowRight must commit index 1");
    assert_eq!(h.direction(), NavDirection::Forward);
    assert_eq!(h.counter_text().as_deref(), Some("2 of 48"));

    // ArrowLeft: back to 0, backward.
    h.key_str("ArrowLeft");
    assert_eq!(h.active_index(), 0, "ArrowLeft must commit index 0");
    assert_eq!(h.direction(), NavDirection::Backward);
    assert_eq!(h.counter_text().as_deref(), Some("1 of 48"));
}

/// AT-E02: one horizontal trackpad scroll advances one slide (UI-006, the carousel scroll→index map).
#[test]
fn at_e02_horizontal_trackpad_scroll_advances() {
    let mut h = H::new(FixtureKind::Photos, Device::Desktop1280);
    h.open_at(0);

    // centreOf(activeZoom) = (640, 327): the bleed content box is x 48–1232, y 72–582.
    let centre = h.centre_of(&h.keys().zoom_host(0));
    assert!(
        (centre[0] - 640.0).abs() <= 0.5 && (centre[1] - 327.0).abs() <= 0.5,
        "centreOf(activeZoom) = ({}, {}), expected (640, 327) ± 0.5",
        centre[0],
        centre[1]
    );

    // One pixel-precise horizontal wheel, Δx = +1000 (playwright `mouse.wheel(1_000, 0)`).
    h.wheel(centre, 1_000.0, 0.0, false);

    // Exactly one step: slide stride 1280, midpoint 640, so +1000 is past the snap midpoint.
    assert_eq!(settle_and_index(&mut h), 1);
    assert_eq!(h.counter_text().as_deref(), Some("2 of 48"));
}

/// AT-E03: F-PHOTOS sets `loop`, so going back from 0 lands on the last slide (UI-107).
#[test]
fn at_e03_loop_backward_past_first_slide() {
    let mut h = H::new(FixtureKind::Photos, Device::Desktop1280);
    h.open_at(0);

    h.key_str("ArrowLeft");
    assert_eq!(h.active_index(), 47);
    assert_eq!(h.counter_text().as_deref(), Some("48 of 48"));
}

/// AT-E04: every slide box exists, only a window of items is mounted (UI-001, the preload window).
#[test]
fn at_e04_all_slide_boxes_windowed_items() {
    let mut h = H::new(FixtureKind::Photos, Device::Desktop1280);
    h.open_at(0);

    // The scroller needs all 48 boxes or the scroll length (and so the snap positions) would be wrong.
    assert_eq!(slide_count(&h), 48, "all slide boxes must exist");

    // The expensive part is windowed: preload 3 around index 0 under `loop` ⇒ 45, 46, 47, 0, 1, 2, 3.
    let mounted: Vec<usize> = (0..h.item_count()).filter(|&i| h.item_visible(i)).collect();
    assert!(
        (0..h.item_count()).any(|i| h.item_visible(i)),
        "some item must be mounted"
    );
    assert!(
        mounted.len() < 48,
        "items must be windowed, got {mounted:?}"
    );
    assert_eq!(mounted, vec![0, 1, 2, 3, 45, 46, 47], "preload-3 window");

    // Exactly one active item, and it is the one the slides report.
    let active: Vec<usize> = h
        .view()
        .items
        .iter()
        .filter(|item| item.active)
        .map(|item| item.index)
        .collect();
    assert_eq!(active, vec![h.active_index()]);
    assert_eq!(h.active_index(), 0);
}

/// AT-E05: mounted non-active slides are inert; the active one is not (UI-304, "+ inert").
#[test]
fn at_e05_inactive_slides_inert() {
    let mut h = H::new(FixtureKind::Photos, Device::Desktop1280);
    h.open_at(0);

    let inactive = (0..h.item_count())
        .find(|&i| i != h.active_index() && h.item_visible(i))
        .expect("a non-active item must be mounted");
    assert!(h.item_visible(inactive));

    let inactive_key = h.keys().item(inactive);
    assert!(
        h.is_inert(&inactive_key),
        "mounted inactive item {inactive} is not inert"
    );
    assert!(
        !h.is_focusable(&inactive_key),
        "mounted inactive item {inactive} is focusable"
    );
    assert!(!h.is_inert(&h.keys().item(0)), "the active item is inert");

    // Not hittable either: its box is off the presented surface.
    let rect = h.rect(&inactive_key);
    assert!(
        rect[0] > 1280.0 || rect[0] + rect[2] < 0.0,
        "inactive item {inactive} is presented inside the viewport at {rect:?}"
    );

    // Hidden from AT: the active item is in the accessibility tree, the inactive one is not.
    let tree = h.accessibility().to_string();
    assert!(
        !tree.contains(&format!("\"{inactive_key}\"")),
        "inactive item {inactive} is exposed to AT"
    );
    assert!(
        tree.contains(&format!("\"{}\"", h.keys().item(0))),
        "the active item is missing from the accessibility tree"
    );

    // Exactly one active item; the run loop above already proved it is index 0.
    let active: Vec<usize> = h
        .view()
        .items
        .iter()
        .filter(|item| item.active)
        .map(|item| item.index)
        .collect();
    assert_eq!(active, vec![0]);
}

/// Open trigger `index` the way Playwright's `trigger.click()` does: scroll the tile into view first
/// (the F-PHOTOS grid is taller than the viewport), then activate it and settle (H-03).
fn open_at_scrolled(h: &mut H, index: usize) {
    let key = h.keys().trigger(index as u64);
    let rect = h.rect(&key);
    let (_, viewport_h) = h.viewport();
    let centre_y = rect[1] + rect[3] / 2.0;
    if centre_y < 0.0 || centre_y > viewport_h {
        // Fresh page: the current page scroll is 0, so the drawn y is the layout y.
        let target = (centre_y - viewport_h / 2.0).max(0.0);
        h.rt.update(|_, tx| {
            tx.scroll_to_instant(ramka::keys::page(), 0.0, target);
        });
        h.frame();
        let scrolled = h.rect(&key);
        assert!(
            scrolled[1] + scrolled[3] / 2.0 > 0.0 && scrolled[1] + scrolled[3] / 2.0 < viewport_h,
            "trigger {index} is not in view after scrolling the page: {scrolled:?}"
        );
    }
    h.open_at(index);
}

/// Record one frame: whether `active_index` was written, i.e. observed a change (E06/E07's
/// MutationObserver on `data-active-index`).
fn observe_frame(h: &mut H, last: &mut usize, writes: &mut Vec<usize>) {
    h.frame();
    let now = h.active_index();
    if now != *last {
        writes.push(now);
        *last = now;
    }
}

/// AT-E06/E07's scripted resize: one window size, then 150 ms of frames with every index write
/// recorded. Returns the sizes as given in `e2e/carousel.spec.ts:130-139`.
const RESIZES: [(f32, f32); 5] = [
    (1180.0, 800.0),
    (1060.0, 700.0),
    (940.0, 600.0),
    (1060.0, 700.0),
    (1280.0, 800.0),
];

/// Apply one resize and sample `active_index` on the resize frame and every frame for 150 ms.
fn resize_and_record(h: &mut H, size: (f32, f32), last: &mut usize, writes: &mut Vec<usize>) {
    h.set_viewport(size.0, size.1, 1.0);
    let now = h.active_index();
    if now != *last {
        writes.push(now);
        *last = now;
    }
    // 150 ms at the harness's 1/120 s frame = 18 frames.
    for _ in 0..(150.0 / FRAME_MS).round() as usize {
        observe_frame(h, last, writes);
    }
}

/// AT-E06: a real window resize keeps the active full-width (bleed) slide and never transits
/// another index (UI-001's "MUST change only on real index commits").
#[test]
fn at_e06_resize_keeps_active_slide_full_width() {
    let mut h = H::new(FixtureKind::Photos, Device::Desktop1280);
    // The reference resizes a real window to 1280 × 800 before opening.
    h.set_viewport(1280.0, 800.0, 1.0);
    open_at_scrolled(&mut h, 20);
    assert_eq!(h.active_index(), 20);

    let mut last = h.active_index();
    let mut writes: Vec<usize> = Vec::new();
    for size in RESIZES {
        resize_and_record(&mut h, size, &mut last, &mut writes);
    }

    assert_eq!(h.active_index(), 20, "final index must stay 20");
    assert_eq!(
        writes,
        Vec::<usize>::new(),
        "active_index must never be written during the resize"
    );
}

/// AT-E07: same, for the aspect-fit (snug) homepage layout, opened on trigger 9.
#[test]
fn at_e07_resize_keeps_active_slide_aspect_fit() {
    let mut h = H::new(FixtureKind::Home, Device::Desktop1280);
    h.set_viewport(1280.0, 800.0, 1.0);
    open_at_scrolled(&mut h, 9);
    assert_eq!(h.active_index(), 9);

    let mut last = h.active_index();
    let mut writes: Vec<usize> = Vec::new();
    for size in RESIZES {
        resize_and_record(&mut h, size, &mut last, &mut writes);
    }

    assert_eq!(h.active_index(), 9, "final index must stay 9");
    assert_eq!(
        writes,
        Vec::<usize>::new(),
        "active_index must never be written during the resize"
    );
}
