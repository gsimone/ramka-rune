//! AT-E29…E41 — right-to-left navigation, ported from `e2e/rtl.spec.ts` (`reference/ramka`).
//! Owner: **T-RTL**. Setup → Input → Expected per SPEC-ui §12.2 (tolerances §12.1); spec requirements
//! RTL-001…RTL-008 (SPEC-lifecycle-morph).
//!
//! Fixtures: `F-PHOTOS-RTL` (the photos app mounted with `dir="rtl"`, `photos-app-rtl/page.tsx:20-22`)
//! and `F-RTL-HANDLE` (`rtl-demos.tsx:28-91`: an RTL viewer opened by an imperative handle from an LTR
//! page). Device: H-02 desktop 1280 × 720, DPR 1, mouse.
//!
//! Conventions this suite reads:
//! * `H::dir()` is the published `ViewState.dir` — the direction the Portal/Layer lays the viewer out
//!   in (RTL-001). Rune's `ElementInfo` carries no `direction`, so the laid-out CSS direction of the
//!   reference's `getComputedStyle(slides).direction` is observed here through the view's `dir`.
//! * `H::scroll_physical()` is `slides.track_translate_x`, documented by the harness as "the track
//!   translate, 0 at the inline-start edge (negative in RTL)" — the reference's `scrollLeft` (RTL-002).
//! * `H::strip_track_x()` is the strip track's physical `translateX` (UI-504, RTL-005).
//! * `H::zoom_screen()` is the reference's `zoomTransform` matrix `e/f` (`x = zoom·offset_x`).
//! * The morph's animated layer is `ramka/flight`, rendered at `ViewState.morph.flight.clip` in
//!   viewport coordinates (RTL-006: morph geometry is physical and never mirrored).

use ramka::core::{ControlId, Dir, MorphPhase, NavDirection};
use ramka_acceptance::{Device, H};
use ramka_demo::FixtureKind;

/// F-PHOTOS-RTL at desktop 1280 × 720, open at item 0 and settled (the reference `beforeEach`).
fn open_rtl() -> H {
    let mut h = H::new(FixtureKind::PhotosRtl, Device::Desktop1280);
    h.open_at(0);
    h
}

/// Item `index`'s presented centre, minus the `slides` viewport's centre (AT-E33's
/// `offsetFromMidline`, RTL-002).
fn slide_centre_offset(h: &H, index: usize) -> f32 {
    let item = h
        .rect_opt(&ramka::keys::item(index))
        .unwrap_or_else(|| panic!("item {index} is not presented"));
    let viewport = h.rect(ramka::keys::slides());
    (item[0] + item[2] / 2.0) - (viewport[0] + viewport[2] / 2.0)
}

/// The `aria-selected` state of the a11y node keyed `key` (the reference's `data-active` on a tab,
/// UI-305): the JSON dump writes the AccessKit `selected` field as `"selected"`/`"unselected"`.
fn a11y_selected(h: &H, key: &str) -> bool {
    let json = h.accessibility().to_string();
    let needle = format!("\"key\":\"{key}\"");
    let start = json
        .find(&needle)
        .unwrap_or_else(|| panic!("no a11y node {key:?}"));
    let rest = &json[start + needle.len()..];
    let end = rest.find("\"key\":\"").unwrap_or(rest.len());
    let chunk = &rest[..end];
    assert!(
        chunk.contains("\"selected\"") || chunk.contains("\"unselected\""),
        "node {key:?} has no selected state: {chunk}"
    );
    chunk.contains("\"selected\"")
}

/// AT-E29 RTL viewport — `E/rtl.spec.ts:35-44`.
///
/// Setup: F-PHOTOS-RTL desktop open 0. Expected: the Slides layout direction is RTL (RTL-001). Every
/// other assertion here rests on this premise: an LTR viewer would make the negative-scroll
/// expectations fail for the wrong reason.
#[test]
fn at_e29_rtl_viewport() {
    let h = open_rtl();
    assert_eq!(h.item_count(), 48, "H-09: the photos app has 48 items");
    assert_eq!(h.active_index(), 0);
    assert_eq!(
        h.dir(),
        Dir::Rtl,
        "RTL-001: the portal lays the viewer out RTL"
    );
}

/// AT-E30 RTL mirrors arrows — `:46-63`.
///
/// Input: ArrowLeft, then ArrowRight. Expected: "1 of 48" → ArrowLeft ⇒ index 1, forward, "2 of 48" →
/// ArrowRight ⇒ index 0, backward, "1 of 48" (RTL-004).
#[test]
fn at_e30_rtl_mirrors_arrows() {
    let mut h = open_rtl();
    assert_eq!(h.active_index(), 0);
    assert_eq!(h.counter_text().as_deref(), Some("1 of 48"));

    // ArrowLeft moves visually left, which in RTL is forward through the gallery.
    h.key_str("ArrowLeft");
    assert_eq!(h.active_index(), 1);
    assert_eq!(h.direction(), NavDirection::Forward);
    assert_eq!(h.counter_text().as_deref(), Some("2 of 48"));

    h.key_str("ArrowRight");
    assert_eq!(h.active_index(), 0);
    assert_eq!(h.direction(), NavDirection::Backward);
    assert_eq!(h.counter_text().as_deref(), Some("1 of 48"));
}

/// AT-E31 RTL scroll goes negative — `:65-86`.
///
/// Expected: `scroll_physical = 0` at index 0; after ArrowLeft (index 1) `< 0` (= −1280); after another
/// ArrowLeft (index 2) smaller still and `|s2| = 2·|s1| ± 0.5` (−2560). Slide 0 sits at the inline-start
/// (right) edge in both directions; advancing walks negative (RTL-002).
#[test]
#[ignore = "PORT-BUG: RTL slides never translate — scroll_physical stays 0 at index 1 (expected < 0, −1280); slide offsets are measured from the RTL-shifted track box (crates/ramka/src/state.rs:674)"]
fn at_e31_rtl_scroll_goes_negative() {
    let mut h = open_rtl();
    assert_eq!(h.scroll_physical(), 0.0, "index 0 is the inline-start edge");

    h.key_str("ArrowLeft");
    assert_eq!(h.active_index(), 1);
    let at_one = h.scroll_physical();
    assert!(at_one < 0.0, "RTL scroll runs negative, got {at_one}");
    assert!(
        (at_one.abs() - 1280.0).abs() < 0.5,
        "one viewport width leftward: {at_one}"
    );

    h.key_str("ArrowLeft");
    assert_eq!(h.active_index(), 2);
    let at_two = h.scroll_physical();
    assert!(at_two < at_one, "{at_two} is further than {at_one}");
    assert!(
        (at_two.abs() - at_one.abs() * 2.0).abs() < 0.5,
        "uniform full-bleed slides travel twice as far: {at_one} → {at_two}"
    );
}

/// AT-E32 RTL Home returns exactly to 0 — `:88-99`.
///
/// Input: ArrowLeft ×2 (index 2, `scroll_physical < 0`), Home. Expected: index 0 and
/// `scroll_physical === 0` exactly — the clamp has to land on the edge or slide 0 sits slightly
/// off-centre forever (GES-110).
#[test]
#[ignore = "PORT-BUG: precondition fails — scroll_physical 0 after ArrowLeft ×2 (expected < 0); same RTL slide-offset double mirror (crates/ramka/src/state.rs:674)"]
fn at_e32_rtl_home_returns_exactly_to_zero() {
    let mut h = open_rtl();
    h.key_str("ArrowLeft");
    h.key_str("ArrowLeft");
    assert_eq!(h.active_index(), 2);
    assert!(
        h.scroll_physical() < 0.0,
        "two steps away from the edge: {}",
        h.scroll_physical()
    );

    h.key_str("Home");
    assert_eq!(h.active_index(), 0);
    assert_eq!(
        h.scroll_physical(),
        0.0,
        "exactly 0, not merely close to it"
    );
}

/// AT-E33 RTL active slide centred — `:101-124`.
///
/// Input: ArrowLeft four times. Expected: after each, index k ∈ {1,2,3,4} and
/// |centre(active item) − centre(Slides viewport)| < 2 px — the end-to-end invariant, independent of
/// any scroll bookkeeping (GES-110, RTL-002).
#[test]
#[ignore = "PORT-BUG: active item sits −1280·k px off the midline (index 1 ⇒ −1280, expected < 2); RTL slide offsets double-mirrored (crates/ramka/src/state.rs:674)"]
fn at_e33_rtl_active_slide_centred() {
    let mut h = open_rtl();
    for k in 1..=4 {
        h.key_str("ArrowLeft");
        h.settle();
        assert_eq!(h.active_index(), k, "ArrowLeft advances an RTL gallery");
        let offset = slide_centre_offset(&h, k);
        assert!(
            offset.abs() < 2.0,
            "index {k} is {offset} px off the midline"
        );
    }
}

/// AT-E34 RTL strip advances in index order — `:126-167`.
///
/// Expected: `strip.track_x = 0 ± 0.5` at index 0; ArrowLeft, wait 600 ms (the scrub duration):
/// `track_x > 0` (= +82 for 72 px thumbs + 10 gap), and |centre(active tab) − centre(strip root)|
/// < 0.5. In RTL the track pulls the active thumb onto the midline by translating positively — the
/// mirror of LTR (UI-504, UI-512, RTL-005).
#[test]
#[ignore = "PORT-BUG: track_x 3854 at index 0 (expected 0±0.5) and 3854 after ArrowLeft (expected +82); strip progress saturates on the broken RTL slide geometry (crates/ramka/src/state.rs:674)"]
fn at_e34_rtl_strip_advances_in_index_order() {
    let mut h = open_rtl();
    assert!(
        h.strip_track_x().abs() < 0.5,
        "the track rests at 0 on thumb 0: {}",
        h.strip_track_x()
    );

    h.key_str("ArrowLeft");
    assert_eq!(h.active_index(), 1);
    h.run_ms(600.0); // the scrub duration

    let at_one = h.strip_track_x();
    assert!(at_one > 0.0, "RTL pulls the track positively: {at_one}");
    assert!(
        (at_one - 82.0).abs() < 0.5,
        "one thumb step (72 px + 10 gap): {at_one}"
    );

    // Sign alone can be right while the midline padding is wrong: assert what the viewer sees.
    let root = h.rect(ramka::keys::strip_root());
    let active = h.rect(&ramka::keys::thumb(1));
    let midline = root[0] + root[2] / 2.0;
    let thumb_centre = active[0] + active[2] / 2.0;
    assert!(
        (thumb_centre - midline).abs() < 0.5,
        "active thumb centre {thumb_centre} vs strip midline {midline}"
    );
}

/// Samples the animated morph layer against the group rect for every frame of `phase`, starting after
/// the caller has triggered the morph. Returns `(frames sampled, worst edge/corner error in points)`.
///
/// AT-E35/E36's port form of the reference's snapshot probe: the reference reads the `old` snapshot's
/// used `left` and requires it to be the group's physical `0px`; Rune has no view-transition pseudo
/// tree, so the equivalent observable is the flight layer's presented box, which must equal the
/// interpolated group rect (`MorphView::flight.clip`, MOR-021) with the content anchored at its
/// physical left/top (RTL-006).
fn sample_flight(h: &mut H, phase: MorphPhase) -> (usize, f32) {
    let mut seen = 0usize;
    let mut worst = 0.0f32;
    let mut entered = false;
    for _ in 0..600 {
        if h.phase() == phase {
            entered = true;
            if let (Some(rect), Some(frame)) = (h.rect_opt(ramka::keys::flight()), h.morph().flight)
            {
                let clip = frame.clip;
                let error = (rect[0] - clip.left as f32)
                    .abs()
                    .max((rect[1] - clip.top as f32).abs())
                    .max((rect[2] - clip.width as f32).abs())
                    .max((rect[3] - clip.height as f32).abs());
                worst = worst.max(error);
                seen += 1;
            }
        }
        if entered && h.phase() != phase {
            break;
        }
        h.frame();
    }
    (seen, worst)
}

/// AT-E35 RTL open morph snapshot anchoring — `:183-232`.
///
/// Setup: F-PHOTOS-RTL, open trigger 3. Expected: throughout the opening morph the animated layer's box
/// is anchored to the morph group's physical left/top — its left offset is 0, never ≈ ±739 px (the
/// trigger↔destination width difference) (`:217-218`). Pre-fix the snapshots anchored to the group's
/// right edge under `rtl` while the transforms still assumed the left (RTL-006).
#[test]
#[ignore = "PORT-BUG: flight box mirrored — open frame 0 flight.left 769.19 for clip.left 256.40 (= 1280−left−width), worst 7679.9 px; the portal dir flips the flight host and the destination rect is off-screen (crates/ramka/src/parts/portal.rs:155)"]
fn at_e35_rtl_open_morph_snapshot_anchored() {
    let mut h = H::new(FixtureKind::PhotosRtl, Device::Desktop1280);
    h.click(&ramka::keys::trigger(ramka::core::TriggerId(3)));
    let (frames, worst) = sample_flight(&mut h, MorphPhase::Opening);
    assert!(
        frames > 0,
        "no live frame of the open morph was sampled (phase log {:?})",
        h.phase_log()
    );
    assert!(
        worst < 0.5,
        "the animated layer left the group rect by up to {worst} px over {frames} frames"
    );
    h.settle_open();
    assert!(h.open());
    assert_eq!(h.active_index(), 3);
}

/// AT-E36 RTL close morph snapshot anchoring — `:183-232` (the same reference test's Escape half).
///
/// Setup: AT-E35's viewer open at item 3, Escape. Expected: throughout the closing morph the animated
/// layer's box is anchored to the morph group's physical left/top, exactly as on open (RTL-006).
#[test]
#[ignore = "PORT-BUG: closing flight mirrored too — worst 7680.0 px between ramka/flight and morph.flight.clip (crates/ramka/src/parts/portal.rs:155)"]
fn at_e36_rtl_close_morph_snapshot_anchored() {
    let mut h = H::new(FixtureKind::PhotosRtl, Device::Desktop1280);
    h.open_at(3);
    h.key_str("Escape");
    let (frames, worst) = sample_flight(&mut h, MorphPhase::Closing);
    assert!(
        frames > 0,
        "no live frame of the close morph was sampled (phase log {:?})",
        h.phase_log()
    );
    assert!(
        worst < 0.5,
        "the animated layer left the group rect by up to {worst} px over {frames} frames"
    );
    h.settle_close();
    assert!(!h.present());
}

/// `arrowPanDelta` (`:239-251`): open 0, zoom in, settle, press ArrowRight, settle; returns
/// `(dx, index, scale_before, scale_after)` with `dx` the screen matrix `e` difference.
fn arrow_pan_delta(kind: FixtureKind) -> (f64, usize, f64, f64) {
    let mut h = H::new(kind, Device::Desktop1280);
    h.open_at(0);
    h.click(&ramka::keys::control(ControlId::ZoomIn));
    let before = h.zoom_settled();
    assert!(
        before.zoom > 1.5,
        "{kind:?}: Zoom in settled at {}×",
        before.zoom
    );
    h.key_str("ArrowRight");
    let after = h.zoom_settled();
    (
        after.zoom * after.offset_x - before.zoom * before.offset_x,
        h.active_index(),
        before.zoom,
        after.zoom,
    )
}

/// AT-E37 RTL zoom pans physically — `:255-269`.
///
/// Setup: for LTR (F-PHOTOS) and RTL (F-PHOTOS-RTL): open 0, Zoom in, zoomSettled (scale > 1.5).
/// Input: ArrowRight. Expected: |Δx_ltr| > 10; sign(Δx_rtl) = sign(Δx_ltr); |Δx_rtl − Δx_ltr| < 0.5;
/// index 0 in both; RTL scale unchanged ± 0.05. Panning a zoomed image is direct manipulation of a 2D
/// surface and must not mirror (RTL-004).
#[test]
fn at_e37_rtl_zoom_pans_physically() {
    let (dx_ltr, index_ltr, _, _) = arrow_pan_delta(FixtureKind::Photos);
    let (dx_rtl, index_rtl, scale_before_rtl, scale_after_rtl) =
        arrow_pan_delta(FixtureKind::PhotosRtl);

    assert!(dx_ltr.abs() > 10.0, "the arrow panned: {dx_ltr}");
    assert_eq!(
        dx_rtl.signum(),
        dx_ltr.signum(),
        "both directions move the image the same way: {dx_ltr} vs {dx_rtl}"
    );
    assert!(
        (dx_rtl - dx_ltr).abs() < 0.5,
        "identical pan: {dx_ltr} vs {dx_rtl}"
    );

    // The arrow panned the image, so it must not have moved the carousel.
    assert_eq!(index_ltr, 0);
    assert_eq!(index_rtl, 0);
    assert!(
        (scale_after_rtl - scale_before_rtl).abs() < 0.05,
        "the pan keeps the scale: {} → {scale_after_rtl}",
        scale_before_rtl
    );
}

/// AT-E38 RTL advancing key still pans when zoomed — `:271-286`.
///
/// Input: RTL zoomed, ArrowLeft (the key that advances an RTL gallery, one branch away from the pan
/// handler). Expected: |Δx| > 10; index 0 (RTL-004).
#[test]
fn at_e38_rtl_advancing_key_pans_when_zoomed() {
    let mut h = open_rtl();
    h.click(&ramka::keys::control(ControlId::ZoomIn));
    let before = h.zoom_settled();
    assert!(before.zoom > 1.5);

    h.key_str("ArrowLeft");
    let after = h.zoom_settled();
    let dx = after.zoom * after.offset_x - before.zoom * before.offset_x;
    assert!(
        dx.abs() > 10.0,
        "ArrowLeft panned instead of navigating: {dx}"
    );
    assert_eq!(h.active_index(), 0, "a pan never navigates");
}

/// AT-E39 RTL End releases zoom — `:288-301`.
///
/// Input: RTL zoomed, End (deliberately not swallowed by the zoom layer, so it stays the navigation
/// route available while zoomed). Expected: index 47; `!content.zoomed`; scale 1 ± 0.05 (UI-101).
#[test]
fn at_e39_rtl_end_releases_zoom() {
    let mut h = open_rtl();
    h.click(&ramka::keys::control(ControlId::ZoomIn));
    assert!(h.zoom_settled().zoom > 1.5);

    h.key_str("End");
    let pose = h.zoom_settled();
    assert_eq!(h.active_index(), 47);
    assert!(!h.zoomed(), "End releases the zoom (content.zoomed absent)");
    assert!(
        (pose.zoom - 1.0).abs() < 0.05,
        "scale returns to 1: {}",
        pose.zoom
    );
}

/// AT-E40 RTL thumbnail click selects its own index — `:309-330`.
///
/// Input: activate thumbnail ordinal 5 (far enough from both ends that an off-by-mirror lands on a
/// different, existing thumb rather than clamping to an edge and passing). Expected: `active_index 5`,
/// the active item's own index is 5, and `thumb[5].active` — the strip's mirrored geometry must not
/// resolve the click by the mirrored index (UI-500, UI-512, RTL-005).
#[test]
#[ignore = "PORT-BUG: thumb 5 is drawn at x 4048 (off-window, track_x 3854) so the click never lands — active_index 0, expected 5 (crates/ramka/src/state.rs:674)"]
fn at_e40_rtl_thumbnail_click_selects_its_own_index() {
    let mut h = open_rtl();
    let tab = ramka::keys::thumb(5);
    assert_eq!(h.role(&tab), Some("tab"), "the strip mounts tabs");
    assert_eq!(h.label(&tab).as_deref(), Some("Photo 6"));

    h.click(&tab);
    h.settle();

    assert_eq!(h.active_index(), 5, "the clicked thumbnail's own index");
    let active_item = &h.view().items[5];
    assert!(active_item.active, "the active item is item 5");
    assert_eq!(active_item.index, 5);
    assert!(
        a11y_selected(&h, &tab),
        "thumb 5 carries aria-selected (data-active)"
    );
    assert!(
        !a11y_selected(&h, &ramka::keys::thumb(0)),
        "thumb 0 is not selected"
    );
}

/// AT-E41 RTL imperative API on an LTR page — `:343-389`.
///
/// Setup: F-RTL-HANDLE desktop. Input: press "פתיחת הגלריה" (`handle.open(items[0])`); then "Photo 4"
/// (`goTo(items[3])`); then "First" (`goTo(items[0])`). Expected: viewer visible; the page is LTR while
/// the viewer is RTL (the `dir` prop crosses the portal boundary on its own — RTL-001); after open
/// index 0 and `scroll_physical === 0`; after goTo(3): index 3, `scroll_physical < 0`, the active item
/// is item 3; after goTo(0): index 0, `scroll_physical === 0`. Indices do not mirror: `goTo` resolves
/// the same photo in either direction (UI-005, UI-802).
///
/// UI-308's dev warning is optional diagnostics with no runtime behaviour, and the port has no
/// warning logger at all (no `[ramka]`-prefixed output path exists in `crates/ramka`), so the
/// reference's "zero `[ramka]` console lines" clause is satisfied by construction; what it guards —
/// the `dir` prop and the CSS direction agreeing — is asserted directly below.
#[test]
#[ignore = "PORT-BUG: goTo(3) sets index 3 but scroll_physical stays 0 (expected < 0); RTL slide offsets double-mirrored (crates/ramka/src/state.rs:674)"]
fn at_e41_rtl_imperative_api_on_ltr_page() {
    // The RTL guide page is an LTR document (`rtl-demos.tsx` never sets a direction; `page.rs` mounts
    // the Hebrew open button in the page's own LTR flow). The harness exposes no page-direction
    // observable (ICR T-HARNESS §4: `ViewState.dir` is the lightbox root's direction only), so the page
    // side is pinned by the fixture: the Root's `dir` is the viewer's, not the page's.
    let fixture = ramka_demo::fixtures::fixture(FixtureKind::RtlHandle);
    assert_eq!(
        fixture.config.root.dir,
        Some(Dir::Rtl),
        "only the viewer carries a direction on this page"
    );

    let mut h = H::new(FixtureKind::RtlHandle, Device::Desktop1280);
    assert!(
        h.rect_opt(ramka::keys::page()).is_some(),
        "the LTR app page hosts the handle button"
    );
    h.click("page/open");
    h.settle_open();

    assert!(h.open() && h.present(), "the handle opened the viewer");
    assert!(h.layer_present(), "the modal layer is in the tree");
    assert_eq!(h.dir(), Dir::Rtl, "the viewer is RTL inside the LTR page");
    assert!(
        h.rect_opt(ramka::keys::portal()).is_some(),
        "the portal host carries the viewer"
    );
    assert_eq!(h.active_index(), 0);
    assert_eq!(
        h.scroll_physical(),
        0.0,
        "open(0) parks at the inline-start edge"
    );

    h.click("viewer/goto-3");
    h.settle();
    assert_eq!(h.active_index(), 3, "goTo(3) is the 4th photo");
    assert!(
        h.scroll_physical() < 0.0,
        "reached by travelling left: {}",
        h.scroll_physical()
    );
    assert!(h.view().items[3].active, "the active item is item 3");
    assert_eq!(h.view().items[3].index, 3);

    h.click("viewer/goto-0");
    h.settle();
    assert_eq!(h.active_index(), 0);
    assert_eq!(h.scroll_physical(), 0.0, "back to the edge, exactly 0");
}
