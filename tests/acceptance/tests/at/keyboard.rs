//! AT-K01…K17. Owner: **T-KEYS**. Setup → Input → Expected per SPEC-ui §12.3 (tolerances §12.1).
//!
//! Ported from `L/use-content-keyboard.ts` + the source tests of `L/lightbox.test.tsx:915…6230` and
//! `L/lightbox-thumbnail-group.tsx:63-118`.
//!
//! Fixtures. §12.3's default is "a 3-item gallery (n = 3), no Stage, Content focused, index 0, no loop,
//! Zoom on each item with maxZoom 6" — `FixtureKind::Mini(MiniSpec { items: 3, .. })`, which is mounted
//! open at index 0 (`demo/src/fixtures.rs` Mini) with library defaults (no strip, scrim) and the same
//! zoom props (minZoom 1, step 2, maxZoom 6) as every other fixture.
//!
//! The keyboard-pan cases (K10…K12) are the reference's standalone `Zoom` render, which mocks a
//! 400 × 400 media box inside a 400 × 400 viewport (`L/lightbox.test.tsx:4981-5011`): its numbers only
//! reproduce with that geometry, and a library fixture cannot set it. The port's demo measures the real
//! media box (inset by the skin chrome: 590 × 590 at 800 × 800, 400 × 225 for a 16:9 item at 400 × 400),
//! so those three cases open the F-PHOTOS item whose *measured* box gives the spec's numbers:
//! item 2 (synthetic 1600 × 1600) at 800 × 800 → pan range ±95 on both axes; item 3 (1600 × 900) at
//! 400 × 400 → a 400 px-wide box, pan range ±100 (K11's exact setup).

use ramka::core::{Dir, LightboxEvent, NavSource, Pose};
use ramka_acceptance::{Device, H};
use ramka_demo::FixtureKind;
use ramka_demo::fixtures::MiniSpec;

/// §12.3 default: 3 items, no loop, no Stage, no text field.
fn mini3() -> FixtureKind {
    FixtureKind::Mini(MiniSpec {
        items: 3,
        loop_: false,
        stage: false,
        text_field: false,
    })
}

/// §12.3 default with `loop`.
fn mini3_loop() -> FixtureKind {
    FixtureKind::Mini(MiniSpec {
        items: 3,
        loop_: true,
        stage: false,
        text_field: false,
    })
}

/// A custom desktop viewport (mouse input, DPR 1).
fn viewport(width: f32, height: f32) -> Device {
    Device::Custom {
        width,
        height,
        scale: 1.0,
        touch: false,
    }
}

/// Committed zoom target of the active slide (`PoseController.getPose()` during a discrete tween).
fn committed_zoom(h: &H) -> f64 {
    h.zoom_view().map_or(1.0, |z| z.committed.zoom)
}

/// Run frames until the active pose holds still for four frames (the pan glide ended); returns the
/// elapsed virtual ms and the resting pose. The tail quiet frames are included in the elapsed time, so
/// the figure overshoots the animation's own duration by up to ~33 ms.
fn pan_to_rest(h: &mut H) -> (f64, Pose) {
    let mut elapsed = 0.0;
    let mut last = h.zoom_pose();
    let mut quiet = 0;
    for _ in 0..400 {
        h.frame();
        elapsed += ramka_acceptance::FRAME_MS;
        let pose = h.zoom_pose();
        if (pose.zoom - last.zoom).abs() < 1e-12
            && (pose.offset_x - last.offset_x).abs() < 1e-12
            && (pose.offset_y - last.offset_y).abs() < 1e-12
        {
            quiet += 1;
        } else {
            quiet = 0;
        }
        last = pose;
        if quiet >= 4 {
            break;
        }
    }
    (elapsed, last)
}

/// The `ValueChange` events queued in the lightbox (drains them), with their `source`.
fn value_change_sources(h: &mut H) -> Vec<NavSource> {
    h.update(|s| s.lb.take_events())
        .into_iter()
        .filter_map(|e| match e {
            LightboxEvent::ValueChange { source, .. } => Some(source),
            _ => None,
        })
        .collect()
}

/// AT-K01 — Home/End (`L/lightbox.test.tsx:915-919`). End → index 2 (handled); Home → index 0.
#[test]
fn at_k01_home_end() {
    let mut h = H::new(mini3(), Device::Desktop1280);
    h.settle_open();
    assert_eq!(h.active_index(), 0);

    assert!(h.key_handled("End"), "End is handled by Content");
    assert_eq!(h.active_index(), 2, "End → last item");

    assert!(h.key_handled("Home"), "Home is handled by Content");
    assert_eq!(h.active_index(), 0, "Home → first item");
}

/// AT-K02 — Boundary without loop (`:921-925`). ArrowLeft at 0 and ArrowRight at 2 keep the index and
/// fall through to the platform/app `on_key`.
#[test]
fn at_k02_boundary_without_loop() {
    let mut h = H::new(mini3(), Device::Desktop1280);
    h.settle_open();

    assert!(
        !h.key_handled("ArrowLeft"),
        "a no-op boundary key is not consumed"
    );
    assert_eq!(h.active_index(), 0);
    assert!(
        !h.app_keys().is_empty(),
        "the key reached the app hook (UI-107 fall-through)"
    );

    h.key_str("End");
    h.settle();
    assert_eq!(h.active_index(), 2);

    assert!(
        !h.key_handled("ArrowRight"),
        "the last item does not advance"
    );
    assert_eq!(h.active_index(), 2);
    assert!(!h.app_keys().is_empty());
}

/// AT-K03 — Loop wrap. `loop=true`: ArrowLeft at 0 → 2, ArrowRight at 2 → 0; Home/End never wrap
/// beyond the ends.
#[test]
fn at_k03_loop_wrap() {
    let mut h = H::new(mini3_loop(), Device::Desktop1280);
    h.settle_open();

    assert!(h.key_handled("ArrowLeft"));
    assert_eq!(h.active_index(), 2, "ArrowLeft at 0 wraps to 2");
    assert!(h.key_handled("ArrowRight"));
    assert_eq!(h.active_index(), 0, "ArrowRight at 2 wraps to 0");

    h.key_str("End");
    assert_eq!(h.active_index(), 2);
    assert!(h.key_handled("Home"));
    assert_eq!(h.active_index(), 0, "Home at 2 → 0 (never wrapped beyond)");

    h.key_str("Home");
    assert_eq!(h.active_index(), 0);
    assert!(h.key_handled("End"));
    assert_eq!(h.active_index(), 2, "End at 0 → 2 (never wrapped beyond)");
}

/// AT-K04 — Vertical arrows follow index order in LTR and RTL: ArrowDown → 1, ArrowUp → 0.
#[test]
fn at_k04_vertical_arrows() {
    let mut ltr = H::new(mini3(), Device::Desktop1280);
    ltr.settle_open();
    assert!(ltr.key_handled("ArrowDown"));
    assert_eq!(ltr.active_index(), 1, "LTR ArrowDown advances by index");
    assert!(ltr.key_handled("ArrowUp"));
    assert_eq!(ltr.active_index(), 0, "LTR ArrowUp goes back by index");

    // RTL: a 3-item RTL gallery is not expressible as a Mini (MiniSpec carries no `dir`), so the RTL
    // half uses the library's RTL fixture (48 items, loop) — the clause under test is that vertical
    // arrows are index-ordered and never mirrored.
    let mut rtl = H::new(FixtureKind::PhotosRtl, Device::Desktop1280);
    rtl.open_at(0);
    assert_eq!(rtl.dir(), Dir::Rtl);
    assert!(rtl.key_handled("ArrowDown"));
    assert_eq!(rtl.active_index(), 1, "RTL ArrowDown advances by index");
    // And the track follows the index: slide 1 is one viewport to the left (scrollLeft −1280, RTL-002).
    assert!(
        (rtl.scroll_physical() + 1280.0).abs() < 0.5,
        "RTL index 1 is at scrollLeft −1280, got {}",
        rtl.scroll_physical()
    );
    assert!(rtl.key_handled("ArrowUp"));
    assert_eq!(rtl.active_index(), 0, "RTL ArrowUp goes back by index");
    assert_eq!(rtl.scroll_physical(), 0.0, "back on the inline-start edge");
    // Sanity: horizontal arrows *are* mirrored in RTL (UI-107/RTL-004), so ArrowLeft advances.
    assert!(rtl.key_handled("ArrowLeft"));
    assert_eq!(rtl.active_index(), 1);
    assert!((rtl.scroll_physical() + 1280.0).abs() < 0.5);
}

/// AT-K05 — Stage scoping (`:980-1006`). Focus on a sidebar outside the Stage (inside Content): arrows
/// are not handled, `+` is swallowed without zooming, Escape still closes; with focus on Content itself
/// ArrowRight navigates.
#[test]
#[ignore = "BLOCKED: Mini's stage/sidebar and the text-field are not rendered — the demo viewer never \
            mounts parts::stage and has no focusable sidebar (`demo/src/gallery/viewer.rs`; requested in \
            docs/icr/D-FIXTURES-3 / T-HARNESS §3). There is no element to focus outside the Stage, so \
            FocusTarget::Other-inside-Content cannot be produced."]
fn at_k05_stage_scoping() {
    let mut h = H::new(
        FixtureKind::Mini(MiniSpec {
            items: 3,
            loop_: false,
            stage: true,
            text_field: false,
        }),
        Device::Desktop1280,
    );
    h.settle_open();
    assert!(
        h.element(ramka::keys::stage()).is_some(),
        "the Stage part is mounted"
    );
    let sidebar =
        h.rt.elements()
            .into_iter()
            .find(|e| e.focusable && e.key.as_deref() != Some(ramka::keys::content()))
            .and_then(|e| e.key)
            .expect("a focusable sidebar outside the Stage");

    h.rt.update(|_, tx| tx.focus(&sidebar, false));
    h.frame();
    assert_eq!(h.focus_key().as_deref(), Some(sidebar.as_str()));

    assert!(
        !h.key_handled("ArrowRight"),
        "nav keys outside the Stage are left to the page"
    );
    assert_eq!(h.active_index(), 0, "sidebar ArrowRight never navigates");

    assert!(
        h.key_handled("+"),
        "`+` is consumed even outside the Stage (GES-901)"
    );
    assert_eq!(committed_zoom(&h), 1.0, "but it does not zoom");

    assert!(h.key_handled("Escape"), "Escape stays dialog-scoped");
    h.settle_close();
    assert!(!h.present(), "Escape from the sidebar closes");

    // With focus on Content itself, ArrowRight navigates (the reference's `:929-951`).
    let mut h = H::new(
        FixtureKind::Mini(MiniSpec {
            items: 3,
            loop_: false,
            stage: true,
            text_field: false,
        }),
        Device::Desktop1280,
    );
    h.settle_open();
    assert_eq!(h.focus_key().as_deref(), Some(ramka::keys::content()));
    assert!(h.key_handled("ArrowRight"));
    assert_eq!(h.active_index(), 1);
}

/// AT-K06 — Modifiers are ignored: ⌘/Ctrl/Alt shortcuts neither zoom nor navigate and are not handled;
/// Shift+`=` (the `+` character) zooms in.
#[test]
fn at_k06_modifiers_ignored() {
    let mut h = H::new(mini3(), Device::Desktop1280);
    h.settle_open();

    for key in ["Cmd++", "Ctrl+0", "Alt+ArrowRight", "Cmd+ArrowRight"] {
        assert!(!h.key_handled(key), "{key} belongs to the browser/OS");
        assert_eq!(h.active_index(), 0, "{key} does not navigate");
        assert_eq!(committed_zoom(&h), 1.0, "{key} does not zoom");
    }

    assert!(h.key_handled("Shift+="), "Shift+= is the `+` key and zooms");
    assert_eq!(committed_zoom(&h), 2.0);
    h.zoom_settled();
    assert!((h.scale() - 2.0).abs() < 1e-6, "{}", h.scale());
}

/// AT-K07 — Typing surface (UI-112). A focused text field inside Content owns `+`, ArrowRight and `0`
/// (the field gets the characters / moves the caret); Escape closes with the focus-ring hint set.
#[test]
#[ignore = "BLOCKED: MiniSpec.text_field renders nothing — no text field exists in the demo tree and \
            keys.rs::focus_target_of has no key that maps to FocusTarget::TextField (requested in \
            docs/icr/D-FIXTURES-3 / T-HARNESS §3), so the typing-surface guard is unreachable."]
fn at_k07_typing_surface() {
    let mut h = H::new(
        FixtureKind::Mini(MiniSpec {
            items: 3,
            loop_: false,
            stage: false,
            text_field: true,
        }),
        Device::Desktop1280,
    );
    h.settle_open();
    let field =
        h.rt.elements()
            .into_iter()
            .find(|e| e.focusable && e.key.as_deref() != Some(ramka::keys::content()))
            .and_then(|e| e.key)
            .expect("a focusable text field inside Content");
    h.rt.update(|_, tx| tx.focus(&field, false));
    h.frame();

    // Every key but Escape reaches the field: the characters stay in it and nothing is consumed.
    for key in ["+", "ArrowRight", "0"] {
        assert!(!h.key_handled(key), "{key} is left to the typing surface");
        assert_eq!(h.active_index(), 0, "{key} does not navigate");
        assert_eq!(committed_zoom(&h), 1.0, "{key} does not zoom");
    }

    assert!(
        h.key_handled("Escape"),
        "Escape still closes (UI-101 step 4)"
    );
    h.settle_close();
    assert!(!h.present());
    assert!(
        h.focus_visible(),
        "keyboard close restores the focus ring (UI-207)"
    );
}

/// AT-K08 — Zoom key chain. `+` ×4 within 100 ms → committed 2, 4, 6, 6 (clamped) and Zoom in disabled;
/// `-` ×3 → 3, 1.5, 1; `=` → 2; `0` → 1, animated 300 ms ease-in-out about the centre. Under reduced
/// motion each step applies on the next frame with no animation.
#[test]
fn at_k08_zoom_key_chain() {
    let mut h = H::new(mini3(), Device::Desktop1280);
    h.settle_open();

    let start = h.t_ms;
    let mut targets = Vec::new();
    for _ in 0..4 {
        assert!(h.key_handled("+"));
        targets.push(committed_zoom(&h));
    }
    assert!(
        h.t_ms - start < 100.0,
        "four presses inside 100 ms: {} ms",
        h.t_ms - start
    );
    assert_eq!(
        targets,
        vec![2.0, 4.0, 6.0, 6.0],
        "2, 4, 6, 6 (the fourth is clamped)"
    );
    h.zoom_settled();
    assert!(h.zoom_in_disabled(), "Zoom in is disabled at maxZoom 6");

    for expect in [3.0, 1.5, 1.0] {
        assert!(h.key_handled("-"));
        assert_eq!(committed_zoom(&h), expect);
    }
    h.zoom_settled();
    assert!(
        (h.scale() - 1.0).abs() < 1e-6,
        "`-` bottoms out at 1×, not below"
    );
    assert!(h.zoom_out_disabled());

    assert!(h.key_handled("="), "bare `=` counts as zoom-in");
    assert_eq!(committed_zoom(&h), 2.0);
    h.zoom_settled();
    assert!((h.scale() - 2.0).abs() < 1e-6);

    // `0` → 1: a discrete 300 ms `ease-in-out` tween about the centre (offsets stay 0).
    assert!(h.key_handled("0"));
    assert_eq!(
        committed_zoom(&h),
        1.0,
        "the target commits on the key frame"
    );
    assert!(
        h.scale() > 1.9,
        "the visual pose has not jumped yet: {}",
        h.scale()
    );
    h.run_ms(150.0);
    assert!(
        (h.scale() - 1.5).abs() < 0.02,
        "ease-in-out midpoint of 2→1 at 150 ms: {}",
        h.scale()
    );
    assert_eq!(h.zoom_pose().offset_x, 0.0, "centre-focal");
    assert_eq!(h.zoom_pose().offset_y, 0.0);
    h.run_ms(160.0);
    assert!(
        h.scale() - 1.0 < 1e-3,
        "back to 1× by 310 ms: {}",
        h.scale()
    );

    // Reduced motion: each step lands on the next frame, no tween. The flag is sampled when a Zoom
    // engine is created, so the gallery is closed and reopened after turning it on.
    let mut h = H::new(mini3(), Device::Desktop1280);
    h.settle_open();
    h.update(|s| s.lb.handle().close());
    h.settle_close();
    h.set_reduced_motion(true);
    h.update(|s| s.lb.handle().open(None));
    h.settle_open();
    let mut expect: f64 = 1.0;
    for _ in 0..3 {
        expect = (expect * 2.0).min(6.0);
        assert!(h.key_handled("+"));
        h.frame();
        assert_eq!(committed_zoom(&h), expect);
        assert!(
            (h.scale() - expect).abs() < 1e-6,
            "reduced motion applies {expect}× on the next frame, got {}",
            h.scale()
        );
    }
}

/// AT-K09 — Zoom/nav keys and the Zoom-in button during a slide fling (navigation locked): `+` is
/// handled but does not zoom, ArrowRight/End are dropped, the button click is ignored, and the index is
/// unchanged when the fling ends.
#[test]
fn at_k09_zoom_keys_during_fling() {
    let mut h = H::new(FixtureKind::Home, Device::Desktop1280);
    h.open_at(0);
    assert_eq!(h.active_index(), 0);

    // A wheel over the slides starts a fling: the swipe owns the position and navigation is locked.
    let slides = h.rect(ramka::keys::slides());
    h.wheel(
        [slides[0] + slides[2] / 2.0, slides[1] + slides[3] / 2.0],
        200.0,
        0.0,
        false,
    );
    assert!(
        h.nav_locked(),
        "the fling locks discrete navigation (UI-003)"
    );

    assert!(h.key_handled("+"), "`+` is still consumed");
    assert_eq!(
        committed_zoom(&h),
        1.0,
        "but it does not zoom during the fling"
    );

    assert!(h.key_handled("ArrowRight"), "the nav key is consumed");
    assert_eq!(h.active_index(), 0, "but dropped while scrolling");
    assert!(h.key_handled("End"));
    assert_eq!(h.active_index(), 0, "End is dropped too");

    let zi = h.centre_of(&h.keys().control(ramka::core::ControlId::ZoomIn));
    h.click_at(zi[0], zi[1]);
    assert_eq!(committed_zoom(&h), 1.0, "the Zoom-in click is ignored");

    h.settle();
    assert!(!h.nav_locked(), "the fling ended");
    assert_eq!(
        h.active_index(),
        0,
        "the fling itself did not move the index per item"
    );
    assert!(!h.zoomed());
}

/// AT-K10 — Keyboard pan (`:6150-6188`). At 2× ArrowRight glides one content-space step: offsetX ∈
/// (−56, −44) (ideal −50), offsetY = 0, screen x ideal −100, glide 350…750 ms (ideal 617); ArrowDown
/// pans y the same way; at 4× the step stays −44…−56 content px.
#[test]
fn at_k10_keyboard_pan() {
    // 800 × 800, F-PHOTOS item 2: the measured media box is 590 × 590, i.e. at 2× it overflows both
    // axes (pan range ±95), matching the reference's mocked 400 × 400 media in a 400 × 400 viewport.
    let mut h = H::new(FixtureKind::Photos, viewport(800.0, 800.0));
    h.open_at(2);
    let media = h.rect(&h.keys().media(2));
    assert!(
        (media[2] - media[3]).abs() < 0.5,
        "square media box: {media:?}"
    );

    assert!(h.key_handled("+"));
    let pose = h.zoom_settled();
    assert!((pose.zoom - 2.0).abs() < 1e-6);
    assert_eq!(pose.offset_x, 0.0);

    let (duration, rest) = pan_to_rest_pressing(&mut h, "ArrowRight");
    assert!(
        rest.offset_x > -56.0 && rest.offset_x < -44.0,
        "offsetX {:.3}",
        rest.offset_x
    );
    assert_eq!(rest.offset_y, 0.0, "a horizontal step never moves y");
    assert!(
        (rest.zoom * rest.offset_x + 100.0).abs() < 10.0,
        "screen x ideal −100: {}",
        rest.zoom * rest.offset_x
    );
    assert!(
        duration > 350.0 && duration < 750.0,
        "glide between a too-crisp stop and a floaty coast: {duration} ms (ideal 617)"
    );

    h.key_str("ArrowDown");
    h.settle();
    let down = h.zoom_pose();
    assert!(
        down.offset_y > -56.0 && down.offset_y < -44.0,
        "ArrowDown offsetY {:.3}",
        down.offset_y
    );
    assert!(
        (down.offset_x - rest.offset_x).abs() < 1e-6,
        "the second press only moves y"
    );

    // At 4× the step is still one content-space step (the screen travel doubles).
    h.key_str("+");
    h.zoom_settled();
    assert!((h.scale() - 4.0).abs() < 1e-6);
    let before = h.zoom_pose();
    h.key_str("ArrowDown");
    h.settle();
    let step = h.zoom_pose().offset_y - before.offset_y;
    assert!(
        step > -56.0 && step < -44.0,
        "constant content-px step at 4×: {step:.3}"
    );
    assert_eq!(h.active_index(), 2, "panning never navigates");
}

/// AT-K11 — Pan into the edge (`:6190-6205`). A 400 px-wide content at 2× in a 400 px viewport (pan
/// range ±100) parked at offsetX −100: ArrowRight overshoots into the rubber band and springs back to
/// −100 ± 1e-5; the index is unchanged.
#[test]
fn at_k11_pan_into_edge() {
    let mut h = H::new(FixtureKind::Photos, viewport(400.0, 400.0));
    h.open_at(3);
    let media = h.rect(&h.keys().media(3));
    assert!(
        (media[2] - 400.0).abs() < 0.5,
        "content 400 px wide: {media:?}"
    );
    assert!((media[3] - 225.0).abs() < 0.5, "16:9 box: {media:?}");

    assert!(h.key_handled("+"));
    h.zoom_settled();
    assert!((h.scale() - 2.0).abs() < 1e-6);

    // Park exactly on the right edge (a 200 screen-px wheel pans 100 content px at 2×, hard-clamped).
    let centre = h.centre_of(&h.keys().zoom_host(3));
    h.wheel(centre, 200.0, 0.0, false);
    h.run_ms(100.0);
    let parked = h.zoom_pose();
    assert!(
        (parked.offset_x + 100.0).abs() < 1e-6,
        "parked at the bound: {parked:?}"
    );

    assert!(h.key_handled("ArrowRight"), "the press is handled");
    let mut min_x = parked.offset_x;
    let mut pose = parked;
    for _ in 0..240 {
        h.frame();
        pose = h.zoom_pose();
        min_x = min_x.min(pose.offset_x);
    }
    assert!(
        min_x < -100.0 + 1e-3,
        "the glide overshoots into the rubber band: {min_x:.4}"
    );
    assert!(
        (pose.offset_x + 100.0).abs() < 1e-5,
        "springs back to the bound: {:.9}",
        pose.offset_x
    );
    assert_eq!(pose.offset_y, 0.0);
    assert_eq!(h.active_index(), 3, "the index is unchanged");
}

/// AT-K12 — Pan under reduced motion (`:6207-6230`): the offsets change by exactly −50 (clamped) on the
/// next frame, with no animation.
#[test]
fn at_k12_pan_reduced_motion() {
    // Same 800 × 800 geometry as K10 (pan range ±95), reduced motion on before the Zoom part mounts.
    let mut h = H::new(FixtureKind::Photos, viewport(800.0, 800.0));
    h.set_reduced_motion(true);
    h.open_at(2);
    assert!(h.key_handled("+"));
    h.zoom_settled();
    assert!((h.scale() - 2.0).abs() < 1e-6);

    assert!(h.key_handled("ArrowRight"));
    assert_eq!(
        h.zoom_pose().offset_x,
        -50.0,
        "instant hard-clamped step, no tween"
    );
    h.frame();
    assert_eq!(h.zoom_pose().offset_x, -50.0, "and it stays put");

    assert!(h.key_handled("ArrowDown"));
    assert_eq!(
        h.zoom_pose().offset_y,
        -50.0,
        "the y step is the same instant −50"
    );
    h.run_ms(400.0);
    let rest = h.zoom_pose();
    assert_eq!(
        (rest.offset_x, rest.offset_y),
        (-50.0, -50.0),
        "no animation ran"
    );
    assert_eq!(h.active_index(), 2);
}

/// AT-K13 — Zoomed Home/End navigate: from index 1 at 2×, Home → 0, the previous slide's zoom resets
/// instantly and `content.zoomed` is false.
#[test]
fn at_k13_zoomed_home_navigates() {
    let mut h = H::new(mini3(), Device::Desktop1280);
    h.settle_open();
    h.key_str("ArrowRight");
    h.settle();
    assert_eq!(h.active_index(), 1);

    assert!(h.key_handled("+"));
    h.zoom_settled();
    assert!(h.zoomed() && (h.scale() - 2.0).abs() < 1e-6);

    assert!(h.key_handled("Home"));
    assert_eq!(h.active_index(), 0, "Home navigates instead of panning");
    assert!(!h.zoomed(), "content.zoomed is false");
    assert!((h.scale() - 1.0).abs() < 1e-6, "the new slide is at 1×");
    let previous = h
        .view()
        .items
        .get(1)
        .and_then(|item| item.zoom)
        .map(|z| z.committed.zoom);
    assert_eq!(
        previous,
        Some(1.0),
        "the previous slide's zoom reset instantly"
    );
}

/// AT-K14 — Arrows during a discrete zoom. (a) `+` then ArrowRight 50 ms later: handled, no pan (the
/// tween owns the pose), no navigation. (b) from 2×, `-` then ArrowRight 50 ms later: the committed
/// zoom is 1, so the arrow navigates while the zoom-out is still animating.
#[test]
fn at_k14_arrows_during_zoom_animation() {
    // (a) zoom-in in flight.
    let mut h = H::new(mini3(), Device::Desktop1280);
    h.settle_open();
    assert!(h.key_handled("+"));
    h.run_ms(50.0);
    let mid = h.scale();
    assert!(
        mid > 1.0 && mid < 2.0,
        "the discrete zoom-in is in flight: {mid}"
    );
    assert!(h.key_handled("ArrowRight"), "the arrow is handled");
    assert_eq!(h.active_index(), 0, "but it does not navigate");
    assert_eq!(h.zoom_pose().offset_x, 0.0, "and it does not pan");
    h.settle();
    assert_eq!(h.active_index(), 0);
    assert_eq!(h.zoom_pose().offset_x, 0.0);
    assert!((h.scale() - 2.0).abs() < 1e-6, "the zoom completed");

    // (b) zoom-out in flight: the committed target is 1, so nav is allowed.
    let mut h = H::new(mini3(), Device::Desktop1280);
    h.settle_open();
    assert!(h.key_handled("+"));
    h.zoom_settled();
    assert!((h.scale() - 2.0).abs() < 1e-6);

    assert!(h.key_handled("-"));
    assert_eq!(committed_zoom(&h), 1.0, "the committed target is already 1");
    h.run_ms(50.0);
    assert!(
        h.scale() > 1.0,
        "the zoom-out is still animating: {}",
        h.scale()
    );
    assert!(h.key_handled("ArrowRight"));
    assert_eq!(
        h.active_index(),
        1,
        "the arrow navigates mid zoom-out (UI-104/105)"
    );
}

/// AT-K15 — Tablist keys (`L/lightbox-thumbnail-group.tsx:63-118`). With focus on thumb 0: ArrowRight →
/// index 1 + focus thumb 1 (source `thumbnail`, strip scrub); End → index 2 + focus thumb 2; ArrowRight
/// at the end is handled with nothing changing; Home → index 0 + focus thumb 0; Escape closes and `+`
/// zooms.
///
/// The Mini has no strip (`Thumbnails::Never`), so the smallest strip fixture is used: F-HOME, 14
/// thumbs. The tablist's rules are item-count independent; `End` lands on the last thumb (13) and the
/// scrub step is the fixture's 82 px thumb travel (−82 at index 1, the number §12.6 / AT-T02 fixes).
#[test]
fn at_k15_tablist_keys() {
    let mut h = H::new(FixtureKind::Home, Device::Desktop1280);
    h.open_at(0);
    assert_eq!(h.role("ramka/thumb-0"), Some("tab"));
    h.rt.update(|_, tx| tx.focus("ramka/thumb-0", false));
    h.frame();
    assert_eq!(h.focus_key().as_deref(), Some("ramka/thumb-0"));
    h.update(|s| s.lb.take_events());

    assert!(h.key_handled("ArrowRight"), "the tablist owns ArrowRight");
    assert_eq!(
        h.active_index(),
        1,
        "the active index follows the roving focus"
    );
    assert_eq!(h.focus_key().as_deref(), Some("ramka/thumb-1"));
    assert_eq!(
        value_change_sources(&mut h),
        vec![NavSource::Thumbnail],
        "the source is `thumbnail`, not `keyboard`"
    );
    h.run_ms(500.0);
    assert!(
        (h.strip_track_x() + 82.0).abs() < 0.5,
        "strip scrub: {}",
        h.strip_track_x()
    );
    assert!(!h.scrubbing(), "the 450 ms scrub finished");

    assert!(h.key_handled("End"));
    assert_eq!(h.active_index(), 13);
    assert_eq!(h.focus_key().as_deref(), Some("ramka/thumb-13"));
    h.run_ms(500.0);

    assert!(
        h.key_handled("ArrowRight"),
        "no fall-through at the last tab"
    );
    assert_eq!(h.active_index(), 13, "nothing changes");
    assert_eq!(h.focus_key().as_deref(), Some("ramka/thumb-13"));

    assert!(h.key_handled("Home"));
    assert_eq!(h.active_index(), 0);
    assert_eq!(h.focus_key().as_deref(), Some("ramka/thumb-0"));
    h.run_ms(500.0);

    // `+` bubbles from the tablist to Content and zooms.
    assert!(h.key_handled("+"));
    assert_eq!(committed_zoom(&h), 2.0);
    h.key_str("0");
    h.zoom_settled();

    // Escape from a thumb closes the dialog.
    h.rt.update(|_, tx| tx.focus("ramka/thumb-0", false));
    h.frame();
    assert!(h.key_handled("Escape"));
    assert!(!h.open(), "Escape from a thumb closes");
    h.settle_close();
    assert!(!h.present());
}

/// AT-K16 — Tablist during a lock: with a fling in flight and focus on thumb 0, ArrowRight is handled
/// but neither navigates nor moves the focus.
#[test]
fn at_k16_tablist_during_lock() {
    let mut h = H::new(FixtureKind::Home, Device::Desktop1280);
    h.open_at(0);
    h.rt.update(|_, tx| tx.focus("ramka/thumb-0", false));
    h.frame();
    assert_eq!(h.focus_key().as_deref(), Some("ramka/thumb-0"));

    let slides = h.rect(ramka::keys::slides());
    h.wheel(
        [slides[0] + slides[2] / 2.0, slides[1] + slides[3] / 2.0],
        200.0,
        0.0,
        false,
    );
    h.frame();
    assert!(h.nav_locked(), "the fling locks navigation (UI-003/UI-109)");

    assert!(
        h.key_handled("ArrowRight"),
        "the tablist still consumes the key"
    );
    assert_eq!(h.active_index(), 0, "no navigation while locked");
    assert_eq!(
        h.focus_key().as_deref(),
        Some("ramka/thumb-0"),
        "the focus rove is skipped"
    );

    h.settle();
    assert_eq!(h.focus_key().as_deref(), Some("ramka/thumb-0"));
    assert_eq!(h.active_index(), 0);
}

/// AT-K17 — Key repeat. F-HOME desktop at index 0: ArrowRight key-down + 5 auto-repeats 33 ms apart →
/// index 6, each step an instant slide cut, the strip scrub restarts from its live x on every repeat and
/// lands at track_x −492 450 ms after the last repeat.
#[test]
fn at_k17_key_repeat() {
    let mut h = H::new(FixtureKind::Home, Device::Desktop1280);
    h.open_at(0);
    assert_eq!(h.active_index(), 0);
    assert_eq!(h.strip_track_x(), 0.0);

    // The six ArrowRight events (1 down + 5 auto-repeats) 33 ms apart.
    h.key_repeat("ArrowRight", 6, 33.0);
    assert_eq!(h.active_index(), 6, "one step per key event");

    // The last step was an instant slide cut: the active slide is already centred in the viewport.
    let viewport = h.rect(ramka::keys::slides());
    let viewport_centre = viewport[0] + viewport[2] / 2.0;
    let active = h.rect(&h.keys().slide(6));
    assert!(
        (active[0] + active[2] / 2.0 - viewport_centre).abs() < 2.0,
        "slide 6 cut into place: {active:?}"
    );

    // The scrub is still running from its live x and lands one thumb travel per item: −82 × 6.
    assert!(
        h.scrubbing(),
        "the strip scrubs during discrete keyboard nav"
    );
    h.run_ms(450.0);
    assert!(
        !h.scrubbing(),
        "the scrub is over 450 ms after the last repeat"
    );
    assert!(
        (h.strip_track_x() + 492.0).abs() < 0.5,
        "track_x = −492, got {:.2}",
        h.strip_track_x()
    );

    // Each repeat restarted the scrub from the live x rather than from a fixed origin: re-run one event
    // at a time and watch each cut land immediately while the track moves a decreasing amount.
    let mut g = H::new(FixtureKind::Home, Device::Desktop1280);
    g.open_at(0);
    let mut positions = Vec::new();
    for step in 1..=6 {
        g.key_repeat("ArrowRight", 1, 33.0);
        assert_eq!(g.active_index(), step, "one step per repeat");
        let viewport = g.rect(ramka::keys::slides());
        let slide = g.rect(&g.keys().slide(step));
        assert!(
            (slide[0] + slide[2] / 2.0 - (viewport[0] + viewport[2] / 2.0)).abs() < 2.0,
            "step {step} is an instant cut: {slide:?}"
        );
        positions.push(g.strip_track_x());
    }
    assert_eq!(g.active_index(), 6);
    assert!(positions[0] > -20.0 && positions[0] < 0.0, "{positions:?}");
    assert!(
        positions.windows(2).all(|w| w[1] < w[0]),
        "the scrub advances every event: {positions:?}"
    );
    g.run_ms(450.0);
    assert!((g.strip_track_x() + 492.0).abs() < 0.5);
}

/// Press `key` and run the pan glide to rest (K10's duration probe).
fn pan_to_rest_pressing(h: &mut H, key: &str) -> (f64, Pose) {
    assert!(h.key_handled(key), "{key} is handled");
    pan_to_rest(h)
}
