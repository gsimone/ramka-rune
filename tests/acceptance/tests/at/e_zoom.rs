//! AT-E08…E13. Owner: **T-ZOOM**. Setup → Input → Expected per SPEC-ui §12 (tolerances §12.1).
//!
//! Ported from `reference/ramka/e2e/zoom.spec.ts:20-113` (setup: F-PHOTOS, desktop 1280 × 720, open
//! trigger 0, settle — `E/zoom.spec.ts:15-18`). Every transform read goes through [`H::zoom_settled`]
//! (H-04 = `zoomSettled`), exactly as the reference does: the engine animates on rAF, so a bare poll can
//! catch a frame partway to the target (GES-404, `:4-13`).
//!
//! `zoomTransform` reads `DOMMatrix(getComputedStyle(el).transform)` off the zoom host's child and returns
//! `{scale: m.a, x: m.e, y: m.f}`; the harness equivalent is [`H::zoom_screen`] (screen x = zoom·offset).

use ramka_acceptance::{Device, H};
use ramka_demo::FixtureKind;

/// `toBeCloseTo(x, digits)` in Playwright: `|actual − x| < 0.5 · 10^−digits`.
fn close_to(actual: f64, expected: f64, digits: i32) -> bool {
    (actual - expected).abs() < 0.5 * 10f64.powi(-digits)
}

/// F-PHOTOS desktop, open trigger 0, settled (`E/zoom.spec.ts:15-18`, H-09).
fn open_photos() -> H {
    let mut h = H::new(FixtureKind::Photos, Device::Desktop1280);
    h.open_at(0);
    h
}

/// AT-E08 — `E/zoom.spec.ts:20-25`: at rest zoom-out is disabled, zoom-in is not, the active zoom host
/// carries no `data-zoom`, and the transform's scale is 1 (`toBeCloseTo(1, 2)`).
#[test]
fn at_e08_zoom_bounded_at_rest() {
    let h = open_photos();

    assert!(
        h.zoom_out_disabled(),
        "zoom-out must be disabled at rest (data-ramka-zoom-out[disabled])"
    );
    assert!(!h.zoom_in_disabled(), "zoom-in must be enabled at rest");

    assert!(
        !h.zoomed_attr(),
        "the active zoom host must not carry data-zoom at rest"
    );

    let transform = h.zoom_screen();
    assert!(
        close_to(transform[0], 1.0, 2),
        "scale at rest must be 1 ± 0.005, got {}",
        transform[0]
    );
}

/// AT-E09 — `E/zoom.spec.ts:27-39`: activating Zoom in marks `data-zoom` on the active zoom host and
/// `data-zoomed` on Content, enables Zoom out, settles at scale 2 (step ×2, `maxZoom 6`), and hands the
/// pointer to the zoom surface (`touch-action: none` while `zoom > minZoom`, GES-201).
#[test]
fn at_e09_zoom_in_marks_state() {
    let mut h = open_photos();

    h.click("ramka/zoom-in");
    assert!(
        h.wait_for(240, |h| h.zoomed_attr()),
        "data-zoom must land on the active zoom host after Zoom in"
    );

    assert!(
        h.zoomed(),
        "content.zoomed must be set after Zoom in (data-ramka-content[data-zoomed])"
    );
    // The buttons' disabled state lands a frame after the step's first frame (ramka.dev, AT-F09).
    assert!(
        h.wait_for(40, |h| !h.zoom_out_disabled()),
        "Zoom out must be enabled once zoomed"
    );

    let settled = h.zoom_settled();
    assert!(
        settled.zoom > 1.5,
        "settled scale must be > 1.5, got {}",
        settled.zoom
    );
    assert!(
        close_to(settled.zoom, 2.0, 2),
        "one Zoom in step is ×2 (zoomStep 2, maxZoom 6): expected 2 ± 0.005, got {}",
        settled.zoom
    );

    // `touch-action: none` while zoomed: the zoom surface owns the drag, so the carousel never sees it
    // (`L/lightbox-zoom.tsx:395`, GES-201; emulated by the input arbiter, `crates/ramka-core/src/arbiter.rs:168`).
    let zoom = h.zoom_view().expect("active item has a Zoom part");
    assert!(
        !zoom.touch_pan_allowed,
        "above minZoom the zoom host must turn touch-action off"
    );
}

/// AT-E10 — `E/zoom.spec.ts:41-61`: a mouse drag over the zoomed image translates it by the dragged
/// distance without changing the scale (`after.x < before.x − 20`, ideal ≈ −140 within pan bounds;
/// `toBeCloseTo(before.scale, 1)`).
#[test]
fn at_e10_drag_pans_zoomed_image() {
    let mut h = open_photos();

    h.click("ramka/zoom-in");
    let before = h.zoom_settled();
    assert!(
        before.zoom > 1.5,
        "precondition: zoomed in, got scale {}",
        before.zoom
    );

    let from = h.centre_of(&ramka::keys::zoom_host(0));
    h.drag_by(from, [-140.0, 0.0]);

    let after = h.zoom_settled();
    let x = after.zoom * after.offset_x;
    assert!(
        x < before.zoom * before.offset_x - 20.0,
        "a −140 px drag must pan the image left: before.x = {}, after.x = {}",
        before.zoom * before.offset_x,
        x
    );

    assert!(
        close_to(after.zoom, before.zoom, 1),
        "panning must not change the scale: before {}, after {}",
        before.zoom,
        after.zoom
    );
}

/// AT-E11 — `E/zoom.spec.ts:63-77`: ArrowRight pans the zoomed image instead of navigating
/// (`|Δx| > 10`; ideal −100 = `keyboardPanDistance 50 × zoom 2`, UI-105/106) and the slide is unchanged.
#[test]
fn at_e11_arrows_pan_while_zoomed() {
    let mut h = open_photos();

    h.click("ramka/zoom-in");
    let before = h.zoom_settled();
    assert!(
        before.zoom > 1.5,
        "precondition: zoomed in, got scale {}",
        before.zoom
    );

    h.key_str("ArrowRight");
    let after = h.zoom_settled();

    let dx = after.zoom * after.offset_x - before.zoom * before.offset_x;
    assert!(
        dx.abs() > 10.0,
        "ArrowRight must pan the zoomed image (ideal −100 at 2×), got Δx = {dx}"
    );
    assert!(
        dx < 0.0,
        "ArrowRight subtracts keyboardPanDistance from offsetX, so the image moves left (UI-105, \
         physical — never RTL-mirrored); got Δx = {dx}"
    );

    assert_eq!(
        h.active_index(),
        0,
        "the arrow must pan the image, not move the carousel (slides[data-active-index])"
    );
}

/// AT-E12 — `E/zoom.spec.ts:79-95`: End navigates (Home/End are not swallowed while zoomed, UI-107), and
/// the new slide is unzoomed: `data-zoomed` cleared, Zoom out disabled, scale back to 1 ± 0.05.
#[test]
fn at_e12_navigating_resets_zoom() {
    let mut h = open_photos();

    h.click("ramka/zoom-in");
    assert!(
        h.wait_for(240, |h| h.zoomed_attr()),
        "precondition: data-zoom present after Zoom in"
    );

    h.key_str("End");

    assert_eq!(
        h.active_index(),
        47,
        "End must reach the last slide (slides[data-active-index], UI-107)"
    );
    assert!(
        !h.zoomed(),
        "the new slide must not carry data-zoomed on Content"
    );
    assert!(
        h.zoom_out_disabled(),
        "Zoom out must be disabled again at rest"
    );

    let settled = h.zoom_settled();
    assert!(
        close_to(settled.zoom, 1.0, 1),
        "the new slide must settle at scale 1 ± 0.05, got {}",
        settled.zoom
    );
}

/// AT-E13 — `E/zoom.spec.ts:97-113`: Ctrl+wheel zooms toward the pointer. The point is off-centre on
/// purpose (25 % of the zoom host's width): a focal zoom keeps the point under the cursor put, so
/// anchoring left of centre pushes the image right (`x > 0`). One −400 wheel event is
/// `min(1 + 400/100, 2) = 2` (`L/gesture-math.ts:285-288`, GES-631 step 4).
#[test]
fn at_e13_ctrl_wheel_zooms_toward_pointer() {
    let mut h = open_photos();

    let box_ = h.rect(&ramka::keys::zoom_host(0));
    let point = [box_[0] + box_[2] * 0.25, box_[1] + box_[3] * 0.5];

    h.hover(point);
    h.control(true);
    h.wheel(point, 0.0, -400.0, true);
    h.control(false);

    let after = h.zoom_settled();
    assert!(
        after.zoom > 1.1,
        "ctrl+wheel must zoom (> 1.1), got scale {}",
        after.zoom
    );
    assert!(
        close_to(after.zoom, 2.0, 1),
        "one −400 wheel event is min(1 + 400/100, 2) = 2 ± 0.05, got {}",
        after.zoom
    );
    assert!(
        after.zoom * after.offset_x > 0.0,
        "anchoring left of centre must push the image right (x > 0), got x = {}",
        after.zoom * after.offset_x
    );
}
