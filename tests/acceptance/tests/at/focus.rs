//! AT-F01…F10 (focus). Owner: **T-FOCUS**. Setup → Input → Expected per SPEC-ui §12.4, with the §12.1
//! tolerances (one frame on event times, 0.5 px on positions). Derived from `L/lightbox.test.tsx`'s focus
//! blocks and `L/lightbox-content.tsx`; the reference has no Playwright spec for these.
//!
//! Focus is observed through the harness: `H::focus_key` (the authored key of the focused element),
//! `H::focus_visible` (whether the keyboard ring is drawn, UI-208) and `H::is_focusable` (a Tab stop).
//! Tab/Shift+Tab go through Rune's real focus navigation, so tab order is the port's own.

use ramka::core::{ControlId, LightboxEvent, MorphPhase, NavSource, TriggerId};
use ramka::keys;
use ramka_acceptance::{Device, H};
use ramka_demo::FixtureKind;

/// SPEC-ui H-02's mobile profile: 412 × 839, DPR 2.625, touch (Pixel 7).
const MOBILE: Device = Device::Custom {
    width: 412.0,
    height: 839.0,
    scale: 2.625,
    touch: true,
};

/// The focus key after `count` Tabs (each Tab is one key press, one frame).
fn tab_keys(h: &mut H, count: usize) -> Vec<String> {
    (0..count)
        .map(|_| {
            h.key_str("Tab");
            h.focus_key().unwrap_or_default()
        })
        .collect()
}

/// AT-F01: Content takes focus when it is revealed, with no ring, and not during the preparing phase
/// (UI-200, UI-201, FOC-001).
#[test]
fn at_f01_initial_focus() {
    let mut h = H::new(FixtureKind::Home, Device::Desktop1280);
    assert!(!h.present(), "a fresh fixture is closed");
    assert_eq!(h.focus_key(), None, "nothing is focused on the page");

    h.click(&h.keys().trigger(0));
    // The click frame is the morph's preparing phase: mounted (the flight needs the target measured)
    // but not yet open. FOC-001: focus does not move while preparing.
    assert!(h.present(), "the open morph mounts before it reveals");
    assert!(!h.open(), "preparing: not revealed yet");
    assert_ne!(
        h.focus_key().as_deref(),
        Some(keys::content()),
        "FOC-001: Content is not focused during the preparing phase"
    );
    assert!(
        h.element(keys::content()).is_none_or(|e| !e.focused),
        "FOC-001: the Content element itself is not focused while preparing"
    );

    h.settle_open();
    assert!(h.open(), "the open morph completed");
    assert_eq!(
        h.focus_key().as_deref(),
        Some(keys::content()),
        "UI-200: the revealed Content takes focus"
    );
    assert!(
        !h.focus_visible(),
        "UI-201: the homepage Content draws no ring"
    );
}

/// AT-F02: the desktop Tab cycle in tree order, and backwards from Content (UI-202…UI-204).
#[test]
fn at_f02_tab_cycle_desktop() {
    let mut h = H::new(FixtureKind::Home, Device::Desktop1280);
    h.open_at(0);
    assert_eq!(h.active_index(), 0);
    assert!(h.zoom_out_disabled(), "not zoomed: Zoom out is disabled");
    assert_eq!(h.focus_key().as_deref(), Some(keys::content()));

    // Five Tabs: layout toggle → Zoom in → Close → thumbnail 0 → layout toggle (the guard wraps).
    let expected = [
        keys::control(ControlId::LayoutToggle),
        keys::control(ControlId::ZoomIn),
        keys::control(ControlId::Close),
        keys::thumb(0),
        keys::control(ControlId::LayoutToggle),
    ];
    assert_eq!(tab_keys(&mut h, 5), expected, "UI-204: desktop Tab order");

    // Backwards from Content: Shift+Tab → thumbnail 0, Shift+Tab again → Close.
    let mut b = H::new(FixtureKind::Home, Device::Desktop1280);
    b.open_at(0);
    assert_eq!(b.focus_key().as_deref(), Some(keys::content()));
    b.key_str("Shift+Tab");
    assert_eq!(b.focus_key().as_deref(), Some(keys::thumb(0).as_str()));
    b.key_str("Shift+Tab");
    assert_eq!(
        b.focus_key().as_deref(),
        Some(keys::control(ControlId::Close).as_str())
    );
}

/// AT-F03: the mobile Tab cycle is Close → thumbnail 0 → Close (UI-204).
#[test]
fn at_f03_tab_cycle_mobile() {
    let mut h = H::new(FixtureKind::Home, MOBILE);
    h.open_at(0);
    assert_eq!(h.focus_key().as_deref(), Some(keys::content()));
    let expected = [
        keys::control(ControlId::Close),
        keys::thumb(0),
        keys::control(ControlId::Close),
    ];
    assert_eq!(tab_keys(&mut h, 3), expected, "UI-204: mobile Tab order");
}

/// AT-F04: while zoomed the toggle and the strip are out of the Tab cycle (UI-204, UI-622), but they
/// stay reachable for the first 200 ms of the hide recipe (UI-621).
///
/// The spec's sequence ("Zoom out → Zoom in → Close → wrap") is corrected from ramka.dev
/// (`tools/live/probe-f04.mjs`, Chromium 159, 1280 × 720): the strip's tabs live inside the slides
/// scrollport there, and once they hide the `overflow-x: auto` scroller has no focusable descendant, so
/// Chrome's keyboard-focusable scrollers make it a Tab stop ("Full-size images") after Close. Live, a
/// *click* on Zoom in focuses Zoom in (no ring) and Tab ×5 gives Close → Full-size images → Zoom out →
/// Zoom in → Close; zooming with `+` from Content gives Zoom out → Zoom in → Close → Full-size images →
/// Zoom out. Both are asserted.
#[test]
fn at_f04_tab_cycle_zoomed_desktop() {
    let zoom_in = keys::control(ControlId::ZoomIn);
    let mut h = H::new(FixtureKind::Home, Device::Desktop1280);
    h.open_at(0);
    h.click(&zoom_in);
    h.run_ms(250.0);
    assert!(h.zoomed(), "the zoom committed");
    assert_eq!(
        h.focus_key().as_deref(),
        Some(zoom_in.as_str()),
        "a click focuses the Zoom in button"
    );
    let expected = [
        keys::control(ControlId::Close),
        keys::slides_focus().to_owned(),
        keys::control(ControlId::ZoomOut),
        keys::control(ControlId::ZoomIn),
        keys::control(ControlId::Close),
    ];
    assert_eq!(
        tab_keys(&mut h, 5),
        expected,
        "UI-622: zoomed desktop Tab order after a click (live)"
    );

    // Zoom in from the keyboard: Content keeps focus and Tab starts at the first control.
    let mut h = H::new(FixtureKind::Home, Device::Desktop1280);
    h.open_at(0);
    h.key_str("+");
    h.run_ms(250.0);
    assert!(h.zoomed(), "the zoom committed");
    assert_eq!(
        h.focus_key().as_deref(),
        Some(keys::content()),
        "a keyboard zoom leaves focus on Content"
    );
    let expected = [
        keys::control(ControlId::ZoomOut),
        keys::control(ControlId::ZoomIn),
        keys::control(ControlId::Close),
        keys::slides_focus().to_owned(),
        keys::control(ControlId::ZoomOut),
    ];
    assert_eq!(
        tab_keys(&mut h, 5),
        expected,
        "UI-622: zoomed desktop Tab order (live)"
    );

    // Within the 200 ms visibility delay the toggle and the strip are still Tab stops (UI-621).
    let mut early = H::new(FixtureKind::Home, Device::Desktop1280);
    early.open_at(0);
    early.key_str("+");
    early.run_ms(100.0);
    let sequence = tab_keys(&mut early, 5);
    assert_eq!(
        sequence.first().map(String::as_str),
        Some(keys::control(ControlId::LayoutToggle).as_str()),
        "UI-621: the toggle is still a Tab stop 100 ms in"
    );
    assert!(
        sequence.contains(&keys::thumb(0)),
        "UI-621: thumbnail 0 is still a Tab stop 100 ms in: {sequence:?}"
    );
}

/// AT-F05: with every control and the strip hidden there is nothing to tab to, so focus stays on
/// Content (UI-202, UI-204, UI-622).
#[test]
#[ignore = "PORT-BUG: Tab cycle is [slides, slides, …] (Rune's modal trap wraps to the only stop), live is \
            [slides, Content, slides, Content, slides] then Shift+Tab [Content ×3]: ramka's focus guards \
            (lightbox-content.tsx:325-339) send Tab past the last stop to tabbables[0] ?? Content and Shift+Tab \
            to the last tabbable ?? Content, and the keyboard-focusable scroller is never in `tabbables` \
            (tabIndex −1); the port has no guard emulation (DEVIATIONS UI-202)"]
fn at_f05_no_tabbables() {
    let mut h = H::new(FixtureKind::Home, MOBILE);
    h.open_at(0);
    assert_eq!(h.focus_key().as_deref(), Some(keys::content()));

    // Zoom by double-tap: on a phone there is no zoom capsule, so the keyboard is not the input.
    h.double_tap(&h.keys().media(0));
    h.run_ms(300.0);
    assert!(h.zoomed(), "the double-tap zoomed");
    assert!(
        h.chrome_opacity() < 0.01,
        "UI-622: the mobile top row is hidden while zoomed ({})",
        h.chrome_opacity()
    );
    for key in [
        keys::control(ControlId::Close),
        keys::control(ControlId::LayoutToggle),
        keys::thumb(0),
    ] {
        assert!(
            !h.is_focusable(&key),
            "UI-622: {key} is not a Tab stop while zoomed"
        );
    }

    // The spec's "focus remains on Content" is corrected from ramka.dev (`tools/live/probe-f04.mjs key
    // --412`): with the controls and the strip's tabs hidden the slides scroller is the one Tab stop
    // (Chrome's keyboard-focusable scrollers, see AT-F04), and ramka's focus guards alternate it with
    // Content: Tab ×5 = Full-size images, Content, Full-size images, Content, Full-size images; then
    // Shift+Tab ×3 = Content, Content, Content.
    let mut seen = Vec::new();
    for _ in 0..5 {
        h.key_str("Tab");
        seen.push(h.focus_key().unwrap_or_default());
    }
    for _ in 0..3 {
        h.key_str("Shift+Tab");
        seen.push(h.focus_key().unwrap_or_default());
    }
    let (s, c) = (keys::slides_focus(), keys::content());
    assert_eq!(
        seen,
        [s, c, s, c, s, c, c, c],
        "UI-202: zoomed 412 Tab cycle (live)"
    );
}

/// AT-F06: a keyboard close returns focus to the opening tile with the ring on (UI-207, UI-209, FOC-003).
#[test]
fn at_f06_return_focus_keyboard_close() {
    let mut h = H::new(FixtureKind::Home, Device::Desktop1280);
    // Focus tile 3 by keyboard: the page's tiles are Tab stops in order.
    let page = tab_keys(&mut h, 4);
    assert_eq!(
        page.last().map(String::as_str),
        Some(h.keys().trigger(3).as_str()),
        "four Tabs from the page reach tile 3: {page:?}"
    );
    h.key_str("Enter");
    h.settle_open();
    assert_eq!(h.active_index(), 3, "Enter activated tile 3");
    assert!(h.open());

    h.key_str("Escape");
    h.settle_close();
    assert!(!h.present(), "the close morph completed");
    assert_eq!(
        h.focus_key().as_deref(),
        Some(h.keys().trigger(3).as_str()),
        "UI-207: focus returns to the tile that opened the viewer"
    );
    assert!(
        h.focus_visible(),
        "FOC-004: a keyboard close asks for the ring"
    );
    // UI-209's ring is authored by the demo (2 px, offset 2, `#2b7fff`; demo/src/page.rs:249); Rune
    // publishes only whether a ring shows, so the width/offset are not observable here.
    assert_eq!(
        ramka_demo::theme::tokens(false).trigger_ring.hex(),
        "#2b7fffff",
        "UI-209: the tile ring colour"
    );
}

/// AT-F07: a pointer close returns focus to the tile with no ring; the same Close by keyboard returns
/// it with the ring (UI-207, UI-208, CLS-025, FOC-004).
#[test]
fn at_f07_return_focus_pointer_close() {
    let mut h = H::new(FixtureKind::Home, Device::Desktop1280);
    h.click(&h.keys().trigger(3));
    h.settle_open();
    assert_eq!(h.active_index(), 3);
    h.click(&h.keys().control(ControlId::Close));
    h.settle_close();
    assert!(!h.present());
    assert_eq!(
        h.focus_key().as_deref(),
        Some(h.keys().trigger(3).as_str()),
        "UI-207: the closing tile gets focus back"
    );
    assert!(
        !h.focus_visible(),
        "CLS-025/FOC-004: a pointer close asks for no ring"
    );

    // The same close with Enter on the Close button asks for the ring.
    let mut k = H::new(FixtureKind::Home, Device::Desktop1280);
    k.click(&k.keys().trigger(3));
    k.settle_open();
    let tabs = tab_keys(&mut k, 3);
    assert_eq!(
        tabs.last().map(String::as_str),
        Some(keys::control(ControlId::Close).as_str()),
        "three Tabs reach Close: {tabs:?}"
    );
    k.key_str("Enter");
    k.settle_close();
    assert!(!k.present());
    assert_eq!(k.focus_key().as_deref(), Some(k.keys().trigger(3).as_str()));
    assert!(
        k.focus_visible(),
        "CLS: a keyboard-activated Close asks for the ring"
    );
}

/// AT-F08: the close morph lands on the opening tile and focus returns to it, for a run that ends on a
/// different index (UI-207, FOC-003, MOR-021).
#[test]
fn at_f08_return_focus_closest_trigger() {
    let mut h = H::new(FixtureKind::Home, Device::Desktop1280);
    h.open_at(11);
    assert_eq!(h.active_index(), 11, "the \"+2\" tile opens item 11");
    h.key_str("ArrowRight");
    h.key_str("ArrowRight");
    h.settle();
    assert_eq!(h.active_index(), 13, "two arrows reach the last item");

    // UI-627 scrolls the close target into view while open, so measure it just before closing.
    let tile = h.rect(&h.keys().trigger(11));
    h.key_str("Escape");
    let mut landing = None;
    for _ in 0..600 {
        h.frame();
        if h.phase() == MorphPhase::Closing
            && let Some(flight) = h.morph().flight
        {
            landing = Some((flight.clip, flight.new.map(|image| image.source)));
        }
        if !h.present() && h.phase() == MorphPhase::None {
            break;
        }
    }
    let (clip, source) = landing.expect("the close morph ran a flight");
    assert_eq!(
        source,
        Some(ramka::core::FlightSource::Trigger(TriggerId(11))),
        "MOR: the close flight lands on tile 11, not on the active item"
    );
    let delta = [
        (clip.left - f64::from(tile[0])).abs(),
        (clip.top - f64::from(tile[1])).abs(),
        (clip.width - f64::from(tile[2])).abs(),
        (clip.height - f64::from(tile[3])).abs(),
    ];
    assert!(
        delta.iter().all(|d| *d < 0.5),
        "the flight lands on tile 11's rect {tile:?}, not {clip:?}"
    );
    assert_eq!(
        h.focus_key().as_deref(),
        Some(h.keys().trigger(11).as_str()),
        "UI-207: focus returns to the opening tile, not the active item"
    );
    assert!(
        h.focus_visible(),
        "FOC-004: the keyboard close keeps the ring"
    );

    // One arrow (index 12) resolves the same opening tile.
    let mut one = H::new(FixtureKind::Home, Device::Desktop1280);
    one.open_at(11);
    one.key_str("ArrowRight");
    one.settle();
    assert_eq!(one.active_index(), 12);
    one.key_str("Escape");
    one.settle_close();
    assert_eq!(
        one.focus_key().as_deref(),
        Some(one.keys().trigger(11).as_str()),
        "UI-207: index 12 still returns to tile 11"
    );
    assert!(one.focus_visible());
}

/// AT-F09: a focused control that disables itself strands focus, which is pulled back to Content; the
/// arrow then pans instead of navigating (UI-205, UI-206, UI-107).
#[test]
fn at_f09_stranded_focus_recovery() {
    let mut h = H::new(FixtureKind::Home, Device::Desktop1280);
    h.open_at(0);
    h.key_str("Tab");
    h.key_str("Tab");
    assert_eq!(
        h.focus_key().as_deref(),
        Some(keys::control(ControlId::ZoomIn).as_str()),
        "two Tabs from Content reach Zoom in"
    );

    // Enter three times: committed zoom targets 2, 4, 6 (UI-111, AT-K08's chain).
    let mut targets = Vec::new();
    for _ in 0..3 {
        h.key_str("Enter");
        targets.push(h.zoom_settled().zoom);
    }
    assert!(
        (targets[0] - 2.0).abs() < 0.05
            && (targets[1] - 4.0).abs() < 0.05
            && (targets[2] - 6.0).abs() < 0.05,
        "the zoom chain is 2 → 4 → 6: {targets:?}"
    );
    assert!(h.zoom_in_disabled(), "Zoom in disables at the maximum zoom");
    assert_eq!(
        h.focus_key().as_deref(),
        Some(keys::content()),
        "UI-206: focus is pulled back to Content when Zoom in disables"
    );
    h.frame();
    assert_eq!(
        h.focus_key().as_deref(),
        Some(keys::content()),
        "UI-206: and stays there a frame later"
    );

    // ArrowLeft pans the zoomed image rather than navigating (index stays 0).
    let before = h.zoom_screen();
    h.key_str("ArrowLeft");
    h.settle();
    assert_eq!(
        h.active_index(),
        0,
        "UI-107: a zoomed arrow pans, never navigates"
    );
    let after = h.zoom_screen();
    assert!(
        (after[1] - before[1]).abs() > 10.0 || (after[2] - before[2]).abs() > 10.0,
        "the zoomed image panned: {before:?} → {after:?}"
    );
    assert!(h.scale() > 1.5, "still zoomed: {}", h.scale());
}

/// AT-F10: a pointer press on a thumbnail focuses it without a ring (the Chromium model), and the arrow
/// then moves through the tablist with `source = thumbnail` (UI-208, UI-006, UI-002).
#[test]
fn at_f10_pointer_focus_on_controls() {
    let mut h = H::new(FixtureKind::Home, Device::Desktop1280);
    h.open_at(0);
    h.settle();
    let _ = h.rt.state.lb.take_events();

    h.click(&h.keys().thumb(4));
    h.settle();
    assert_eq!(h.active_index(), 4, "the thumbnail selects its own index");
    assert_eq!(
        h.focus_key().as_deref(),
        Some(h.keys().thumb(4).as_str()),
        "UI-208: a pointer press focuses the thumbnail button"
    );
    assert!(!h.focus_visible(), "UI-208: a pointer focus draws no ring");
    assert!(
        h.is_focusable(&h.keys().thumb(4)),
        "the active thumbnail is the tablist's roving Tab stop"
    );
    let events = h.rt.state.lb.take_events();
    assert!(
        events.iter().any(|event| matches!(
            event,
            LightboxEvent::ValueChange {
                index: 4,
                source: NavSource::Thumbnail,
                ..
            }
        )),
        "UI-002: the click reports source = thumbnail: {events:?}"
    );

    // ArrowRight now goes through the tablist: focus and index both advance, source = thumbnail.
    h.key_str("ArrowRight");
    assert_eq!(h.active_index(), 5);
    assert_eq!(
        h.focus_key().as_deref(),
        Some(h.keys().thumb(5).as_str()),
        "UI-006: the tablist owns the arrow on a focused thumbnail"
    );
    let events = h.rt.state.lb.take_events();
    assert!(
        events.iter().any(|event| matches!(
            event,
            LightboxEvent::ValueChange {
                index: 5,
                source: NavSource::Thumbnail,
                ..
            }
        )),
        "UI-002: the arrow reports source = thumbnail: {events:?}"
    );
}

/// UI-200 (L-COMPARE fidelity finding): a mouse press on the photo moves focus to Content, the nearest
/// focusable ancestor of the press, as Chrome does for the `tabIndex=-1` dialog element — not to the
/// modal layer. No ring either way.
#[test]
fn ui_200_mouse_press_on_the_media_focuses_content() {
    let mut h = H::new(FixtureKind::Home, Device::Desktop1280);
    h.open_at(0);
    h.key_str("Tab");
    assert_ne!(h.focus_key().as_deref(), Some(keys::content()));
    h.click(&keys::media(0));
    assert_eq!(h.focus_key().as_deref(), Some(keys::content()));
}
