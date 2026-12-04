//! AT-E14, E17…E20, E22, E23, E42, E43. Owner: **T-MORPH**. Setup → Input → Expected per SPEC-ui §12 (tolerances §12.1).
//!
//! Ported from `e2e/morph.spec.ts`, `e2e/mobile/morph.spec.ts` and `e2e/low-end-device.spec.ts`. AT-E15/E16/E21
//! are the S-05 replacements: the port has ONE morph backend, so there is no composited-vs-stock or
//! platform-per-engine path to observe — the replacement asserts that single backend produces the E14 phases
//! and leaves no transient state behind (E15/E16), and E21 has nothing platform-specific left to test.

use ramka::core::{MorphPhase, TriggerId};
use ramka_acceptance::{Device, H};
use ramka_demo::FixtureKind;

const PHOTOS: FixtureKind = FixtureKind::Photos;

/// `[data-ramka-trigger]` ordinal `index`.
fn trigger(index: u64) -> String {
    ramka::keys::trigger(TriggerId(index))
}

/// The reference `openLightbox` for a mouse device: click the trigger, then H-03 settle.
fn open_mouse(h: &mut H, index: u64) {
    h.click(&trigger(index));
    h.settle_open();
}

/// The same with a real touch sequence (Playwright `tap`).
fn open_tap(h: &mut H, index: u64) {
    h.tap(&trigger(index));
    h.settle_open();
}

/// The accessibility node authored with `key`, anywhere in the tree.
fn a11y_node<'a>(node: &'a serde_json::Value, key: &str) -> Option<&'a serde_json::Value> {
    if node.get("key").and_then(|k| k.as_str()) == Some(key) {
        return Some(node);
    }
    node.get("children")
        .and_then(|c| c.as_array())
        .into_iter()
        .flatten()
        .find_map(|child| a11y_node(child, key))
}

/// The modal dialog: `role=dialog` plus `aria-modal="true"` (E14/E20).
fn assert_modal_dialog(h: &H) {
    let layer = ramka::keys::layer();
    assert_eq!(h.role(layer), Some("dialog"), "the layer is a dialog");
    let tree = h.accessibility();
    let node = a11y_node(&tree, layer).unwrap_or_else(|| panic!("no a11y node for {layer}"));
    let states = node
        .get("states")
        .and_then(|s| s.as_array())
        .cloned()
        .unwrap_or_default();
    assert!(
        states.iter().any(|s| s.as_str() == Some("modal")),
        "aria-modal: the dialog is modal, states {states:?}"
    );
}

/// "The morph leaves no group name behind" / "no leaked morph/timing state": after a settle the
/// published morph view is neutral and no morph-only element is in the tree (MOR-032, MOR-061).
fn assert_no_morph_leak(h: &H) {
    let morph = h.morph();
    assert_eq!(
        morph.phase,
        MorphPhase::None,
        "phase is none after a settle"
    );
    assert!(
        morph.flight.is_none(),
        "no flight frame after a settle: {morph:?}"
    );
    assert!(!morph.crossfade, "no crossfade flag after a settle");
    assert!(
        (morph.layer_opacity - 1.0).abs() < 1e-9,
        "layer opacity is back to 1: {}",
        morph.layer_opacity
    );
    for key in [
        ramka::keys::flight(),
        ramka::keys::flight_old(),
        ramka::keys::flight_new(),
    ] {
        assert!(
            h.rt.find(key).is_none(),
            "leaked morph element {key:?} is still mounted"
        );
    }
}

/// The closed, fully-torn-down viewer: no Content, no layer/portal, no morph state.
fn assert_closed_and_clean(h: &H) {
    assert!(!h.present(), "Content is removed");
    assert!(!h.layer_present(), "the viewer layer is gone");
    assert!(
        h.rt.find(ramka::keys::portal()).is_none(),
        "no portal host is left behind"
    );
    assert_no_morph_leak(h);
}

/// AT-E14 — open morph runs and settles (`E/morph.spec.ts:25-49`).
#[test]
fn at_e14_open_morph_runs_and_settles() {
    let mut h = H::new(PHOTOS, Device::Desktop1280);
    assert!(!h.present(), "a fresh fixture is closed");

    open_mouse(&mut h, 0);

    let phases: Vec<_> = h.phase_log();
    assert_eq!(
        phases,
        vec![MorphPhase::Opening, MorphPhase::None],
        "exactly one opening phase, then none"
    );
    let opening = h
        .phase_duration(MorphPhase::Opening)
        .expect("the opening phase completed");
    assert!(
        opening > 80.0,
        "the morph actually animated (ideal 360 ± 1 frame): {opening} ms"
    );

    assert!(h.open(), "content.open");
    assert_modal_dialog(&h);
    assert_no_morph_leak(&h);
    assert!(h.scroll_locked(), "page.scroll_locked while open");
}

/// AT-E15 — the single morph backend produces the E14 phases and no transient state (S-05 replacement for
/// the composited-vs-stock discrimination, `:51-87`).
#[test]
fn at_e15_single_morph_backend_matches_the_e14_phases() {
    let mut h = H::new(PHOTOS, Device::Desktop1280);
    open_mouse(&mut h, 0);

    assert_eq!(
        h.phase_log(),
        vec![MorphPhase::Opening, MorphPhase::None],
        "the one backend still runs a real opening phase"
    );
    assert!(
        h.phase_duration(MorphPhase::Opening)
            .is_some_and(|d| d > 80.0),
        "and it animates rather than snapping"
    );
    assert_no_morph_leak(&h);
    assert!(h.open());
    assert!(h.scroll_locked());
}

/// AT-E16 — no composited upgrade is observable anywhere: there is no second path, and the morph state is
/// fully cleared once settled (S-05 replacement, `:51-87`).
#[test]
fn at_e16_no_second_morph_path_is_observable() {
    let mut h = H::new(PHOTOS, Device::Desktop1280);

    // The morph view is neutral before and after the open: no path marker, no crossfade, no flight.
    assert_eq!(h.morph(), &ramka::core::MorphView::default());
    open_mouse(&mut h, 0);
    assert_eq!(h.morph(), &ramka::core::MorphView::default());
    assert_no_morph_leak(&h);

    // A plain (non-composited) close path would have to differ elsewhere; this one cleans up the same.
    h.key_str("Escape");
    h.settle_close();
    assert_eq!(h.morph(), &ramka::core::MorphView::default());
    assert_closed_and_clean(&h);
}

/// AT-E17 — Escape reverses the morph and cleans up (`:89-116`).
#[test]
fn at_e17_escape_reverses_morph_and_cleans_up() {
    let mut h = H::new(PHOTOS, Device::Desktop1280);
    open_mouse(&mut h, 0);

    h.key_str("Escape");
    h.settle_close();
    assert!(!h.present(), "wait until Content is not present");
    h.settle();

    assert_eq!(
        h.phase_log(),
        vec![
            MorphPhase::Opening,
            MorphPhase::None,
            MorphPhase::Closing,
            MorphPhase::None
        ],
        "opening and closing, each returning to none"
    );
    let closing = h
        .phase_duration(MorphPhase::Closing)
        .expect("the closing phase completed");
    assert!(
        closing > 80.0,
        "the closing morph animated (ideal 360 ± 1 frame): {closing} ms"
    );

    assert!(!h.scroll_locked(), "the scroll lock is released");
    assert_closed_and_clean(&h);

    // Focus goes back to the tile that opened it, with the keyboard ring (UI-207).
    assert_eq!(
        h.focus_key().as_deref(),
        Some(trigger(0).as_str()),
        "focus.key is the opening trigger"
    );
    assert!(h.focus_visible(), "focus.visible after an Escape close");
}

/// AT-E18 — reduced motion: no morph, still opens (`:118-133`).
#[test]
fn at_e18_reduced_motion_opens_without_a_morph() {
    let mut h = H::new(PHOTOS, Device::Desktop1280);
    h.set_reduced_motion(true);

    h.click(&trigger(0));
    h.settle_open();
    assert!(h.open(), "content.open without a morph");
    assert!(
        h.phase_log().is_empty(),
        "no phase is ever published: {:?}",
        h.phase_log()
    );

    h.key_str("Escape");
    h.settle_close();
    assert!(!h.present(), "after Escape the Content is removed");
    assert!(
        h.phase_log().is_empty(),
        "the close is plain too: {:?}",
        h.phase_log()
    );
    assert!(!h.scroll_locked());
}

/// AT-E19 — a second open from another trigger morphs again (`:135-148`).
#[test]
fn at_e19_second_open_from_another_trigger_morphs_again() {
    let mut h = H::new(PHOTOS, Device::Desktop1280);
    open_mouse(&mut h, 0);

    h.key_str("Escape");
    h.settle_close();
    assert!(!h.present(), "Content is gone before the second open");
    assert!(h.settle(), "and everything settled");

    open_mouse(&mut h, 3);

    assert_eq!(
        h.phase_log(),
        vec![
            MorphPhase::Opening,
            MorphPhase::None,
            MorphPhase::Closing,
            MorphPhase::None,
            MorphPhase::Opening,
            MorphPhase::None
        ],
        "no leaked morph state truncates the second open"
    );
    assert!(h.open());
    assert_eq!(h.active_index(), 3, "the second trigger's item is active");
    assert_no_morph_leak(&h);
    assert!(h.scroll_locked());
}

/// AT-E20 — tap morph on mobile, Pixel 7 and iPhone 15 (`E/mobile/morph.spec.ts:39-56`).
#[test]
fn at_e20_tap_morph_on_mobile() {
    for device in [Device::Pixel7, Device::IPhone15] {
        let mut h = H::new(PHOTOS, device);
        open_tap(&mut h, 0);

        assert_eq!(
            h.phase_log(),
            vec![MorphPhase::Opening, MorphPhase::None],
            "{}: phases after a tap open",
            device.name()
        );
        let opening = h
            .phase_duration(MorphPhase::Opening)
            .expect("the opening phase completed");
        assert!(
            opening > 80.0,
            "{}: the tap morph animated: {opening} ms",
            device.name()
        );
        assert!(h.open(), "{}: content.open", device.name());
        assert_modal_dialog(&h);
        assert_no_morph_leak(&h);
    }
}

/// AT-E21 — platform composited path: replaced per S-05. `E/mobile/morph.spec.ts:58-71` asserts the
/// per-engine path split (WAAPI on Chromium, generated CSS on WebKit); the port has one morph backend, so
/// the replacement is that the same backend runs — and cleans up identically — on every device profile.
#[test]
fn at_e21_one_morph_path_for_every_platform() {
    for device in [Device::Desktop1280, Device::Pixel7, Device::IPhone15] {
        let mut h = H::new(PHOTOS, device);
        if device.touch() {
            open_tap(&mut h, 0);
        } else {
            open_mouse(&mut h, 0);
        }

        assert_eq!(
            h.phase_log(),
            vec![MorphPhase::Opening, MorphPhase::None],
            "{}: the one backend runs the documented phases",
            device.name()
        );
        // No path marker survives, on any platform.
        assert_eq!(
            h.morph(),
            &ramka::core::MorphView::default(),
            "{}: no per-platform morph state is published",
            device.name()
        );
        assert_no_morph_leak(&h);
    }
}

/// AT-E22 — tap Close reverses the morph and cleans up, mobile (`E/mobile/morph.spec.ts:73-93`).
#[test]
fn at_e22_tap_close_reverses_morph_and_cleans_up() {
    for device in [Device::Pixel7, Device::IPhone15] {
        let mut h = H::new(PHOTOS, device);
        open_tap(&mut h, 0);
        assert_eq!(h.phase_log()[..2], [MorphPhase::Opening, MorphPhase::None]);

        // The Close button: at these viewports there is no keyboard and no room for the strip.
        let close = ramka::keys::control(ramka::core::ControlId::Close);
        assert!(
            h.element(&close).is_some(),
            "{}: a Close button",
            device.name()
        );
        h.tap(&close);
        h.settle_close();
        assert!(!h.present(), "{}: Content detached", device.name());
        h.settle();

        assert_eq!(
            h.phase_log(),
            vec![
                MorphPhase::Opening,
                MorphPhase::None,
                MorphPhase::Closing,
                MorphPhase::None
            ],
            "{}: the close reverses the morph",
            device.name()
        );
        let closing = h
            .phase_duration(MorphPhase::Closing)
            .expect("the closing phase completed");
        assert!(
            closing > 80.0,
            "{}: the closing morph animated: {closing} ms",
            device.name()
        );
        assert!(
            !h.scroll_locked(),
            "{}: scroll lock released",
            device.name()
        );
        assert_closed_and_clean(&h);
    }
}

/// AT-E23 — reduced motion on a tap (`E/mobile/morph.spec.ts:95-103`).
#[test]
fn at_e23_reduced_motion_tap_opens_without_a_morph() {
    for device in [Device::Pixel7, Device::IPhone15] {
        let mut h = H::new(PHOTOS, device);
        h.set_reduced_motion(true);
        open_tap(&mut h, 0);

        assert!(h.open(), "{}: content.open", device.name());
        assert!(
            h.phase_log().is_empty(),
            "{}: no phase under reduced motion: {:?}",
            device.name(),
            h.phase_log()
        );
    }
}

/// AT-E42 — low-end device: no morph (`E/low-end-device.spec.ts:19-37`).
///
/// Blocked on the setup: the hints are the only input to the gate (`L/vt-constants.ts:26-49`), and the
/// harness cannot set them headless — see [`low_end_photos`].
#[test]
#[ignore = "BLOCKED: cannot force navigator.hardwareConcurrency/deviceMemory headless (ramka::env::is_low_end_device is hard-coded false on native, no LightboxState environment override)"]
fn at_e42_low_end_device_skips_the_morph() {
    let mut h = low_end_photos();

    h.click(&trigger(0));
    h.settle_open();
    assert!(h.open(), "content.open on the plain path");
    assert!(
        h.phase_log().is_empty(),
        "no View Transition is started: {:?}",
        h.phase_log()
    );

    h.key_str("Escape");
    h.settle_close();
    assert!(!h.present(), "after Escape the Content is removed");
    assert!(
        h.phase_log().is_empty(),
        "the close is plain too: {:?}",
        h.phase_log()
    );
    assert!(!h.scroll_locked(), "the scroll lock is released");
}

/// AT-E42 setup: a web target reporting `hardwareConcurrency = 2`, `deviceMemory = 1`.
///
/// The only missing piece: `LightboxState` has no device-profile/environment override (docs/icr/T-HARNESS.md
/// §2), and `ramka::env::is_low_end_device()` returns `false` on native. Requested there:
/// `LightboxState::set_environment_override(Option<ramka_core::Environment>)` (or a device-profile setter);
/// this function then becomes `H::new(Photos, Desktop1280)` with `low_end = true`.
fn low_end_photos() -> H {
    panic!(
        "BLOCKED: cannot force a low-end device profile headless — see docs/icr/T-HARNESS.md §2 \
         (LightboxState environment override)"
    );
}

/// AT-E43 — capable device: morph (`E/low-end-device.spec.ts:43-55`). Hints 8/8 are the native default
/// (H-01: `is_low_end_device()` false on native), and the log must reach `[opening, none]` inside 5000 ms.
#[test]
fn at_e43_capable_device_morphs() {
    let mut h = H::new(PHOTOS, Device::Desktop1280);

    h.click(&trigger(0));
    // H-03's own budget is 3000 ms; the spec allows 5000, and H-03 returns as soon as the phase settles.
    h.settle_open();

    assert_eq!(
        h.phase_log(),
        vec![MorphPhase::Opening, MorphPhase::None],
        "a capable device (8 cores, 8 GiB) morphs"
    );
    assert!(
        h.phase_duration(MorphPhase::Opening)
            .is_some_and(|d| d > 80.0),
        "and the opening actually animates"
    );
    assert!(h.open());
    assert_no_morph_leak(&h);
}
