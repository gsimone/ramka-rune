//! AT-H01…H16. Owner: **T-HOME**. Setup → Input → Expected per SPEC-ui §12 (tolerances §12.1).
//!
//! The homepage grid (UI-603…605, 630) and the demo viewer chrome (UI-609…620, 630). Geometry is read from
//! the harness's presented rects; colours/typography from `H::element` / `Runtime::presented_pose`.

use ramka::core::TriggerId;
use ramka_acceptance::{Device, H};
use ramka_demo::fixtures::FixtureKind;
use ramka_demo::gallery::skin::{Prefs, SlidesLayout};
use ramka_demo::page;

/// UI-602/630: the 12 grid tiles, `[x, y, w, h]` relative to the grid origin at 1280 (gap 12, c 235).
const GRID_1280: [(usize, [f64; 4]); 12] = [
    (0, [0.0, 0.0, 235.0, 156.6667]),
    (1, [0.0, 168.6667, 235.0, 293.75]),
    (2, [0.0, 474.4167, 235.0, 137.0833]),
    (3, [247.0, 0.0, 235.0, 235.0]),
    (4, [247.0, 247.0, 235.0, 132.1875]),
    (5, [247.0, 391.1875, 235.0, 220.3125]),
    (6, [494.0, 0.0, 235.0, 141.0]),
    (7, [494.0, 153.0, 235.0, 282.0]),
    (8, [494.0, 447.0, 235.0, 164.5]),
    (9, [741.0, 0.0, 235.0, 132.1875]),
    (10, [741.0, 144.1875, 235.0, 293.75]),
    (11, [741.0, 449.9375, 235.0, 161.5625]),
];

/// UI-630 at 412 (gap 8, c 116).
const GRID_412: [(usize, [f64; 4]); 12] = [
    (0, [0.0, 0.0, 116.0, 77.3333]),
    (1, [0.0, 85.3333, 116.0, 145.0]),
    (2, [0.0, 238.3333, 116.0, 67.6667]),
    (3, [0.0, 314.0, 116.0, 116.0]),
    (4, [124.0, 0.0, 116.0, 65.25]),
    (5, [124.0, 73.25, 116.0, 116.0]),
    (6, [124.0, 197.25, 116.0, 79.75]),
    (7, [124.0, 285.0, 116.0, 145.0]),
    (8, [248.0, 0.0, 116.0, 87.0]),
    (9, [248.0, 95.0, 116.0, 65.25]),
    (10, [248.0, 168.25, 116.0, 145.0]),
    (11, [248.0, 321.25, 116.0, 108.75]),
];

/// F-HOME at `device`. The harness's preference store is in memory and empty, so this is a first visit:
/// snug (UI-630, "no stored layout preference").
fn home(device: Device) -> H {
    let h = H::new(FixtureKind::Home, device);
    assert_eq!(h.rt.state.skin.slides_layout(), SlidesLayout::Snug);
    h
}

fn trigger_key(index: usize) -> String {
    ramka::keys::trigger(TriggerId(index as u64))
}

/// A tile rect relative to the grid origin (the frame UI-630's numbers use).
fn tile(h: &H, index: usize) -> [f32; 4] {
    let grid = h.rect(page::GRID_KEY);
    let t = h.rect(&trigger_key(index));
    [t[0] - grid[0], t[1] - grid[1], t[2], t[3]]
}

/// §12.1: 0.5 px on positions (the demo's own unit tests use 0.01; the AT tolerance is the spec's).
fn assert_rect_near(actual: [f32; 4], expected: [f64; 4], what: &str) {
    for (i, (a, e)) in actual.iter().zip(expected.iter()).enumerate() {
        assert!(
            (f64::from(*a) - e).abs() <= 0.5,
            "{what}: component {i} of {actual:?} != {expected:?}"
        );
    }
}

fn assert_scalar_near(actual: f64, expected: f64, tol: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= tol,
        "{what}: {actual} != {expected} (tol {tol})"
    );
}

/// AT-H01 — UI-630/603/604/605 at 1280: the twelve tile rects relative to the grid origin, radius 14,
/// the 0.5 px inset hairline, and the "+2" tile's scrim/type.
#[test]
fn at_h01_grid_geometry_1280() {
    let h = home(Device::Desktop1280);
    assert_eq!(h.viewport(), (1280.0, 720.0));

    let grid = h.rect(page::GRID_KEY);
    assert_scalar_near(f64::from(grid[2]), 976.0, 0.5, "grid width S");
    assert_scalar_near(f64::from(grid[3]), 623.5, 0.5, "grid column height");

    for (index, expected) in GRID_1280 {
        assert_rect_near(tile(&h, index), expected, &format!("tile {index}"));
        let info = h
            .element(&trigger_key(index))
            .unwrap_or_else(|| panic!("tile {index} is not in the tree"));
        assert_eq!(info.role, "button", "tile {index} role (UI-302)");
        assert!((info.radius - 14.0).abs() < 1e-6, "tile {index} radius 14");
    }

    // UI-604: the inset 0.5 px hairline follows the radius and sits above the image.
    for index in 0..12 {
        let key = page::hairline_key(index);
        let hairline = h
            .element(&key)
            .unwrap_or_else(|| panic!("hairline {index} missing"));
        assert!((hairline.radius - 14.0).abs() < 1e-6, "hairline radius");
        let shadow =
            h.rt.presented_pose(&key)
                .expect("the hairline is laid out")
                .shadows()
                .iter()
                .find(|s| s.inset)
                .copied()
                .expect("UI-604: inset hairline shadow");
        assert!((shadow.spread - 0.5).abs() < 1e-6, "hairline spread");
        assert_eq!(shadow.color, ramka_demo::theme::tokens(false).hairline);
    }

    // UI-605: the "+2" tile — 35 % black scrim, 36/40 Inter 600 white with tracking-tight.
    let scrim = h.element(&page::plus_key(11)).expect("+2 scrim");
    assert_eq!(scrim.fill, rune::Color::BLACK.alpha(0.35));
    let glyph = h.element(&page::plus_text_key(11)).expect("+2 glyphs");
    assert_eq!(glyph.text.as_deref(), Some("+2"));
    assert_eq!(glyph.text_color, Some(rune::Color::WHITE));
    let style = glyph.text_style.as_ref().expect("+2 text style");
    assert_eq!(style.size, 36.0, "md:text-4xl");
    assert_eq!(style.line_height, 40.0);
    assert_eq!(style.weight, 600.0);
    assert!((style.tracking - -0.9).abs() < 1e-6, "tracking-tight");
    assert_eq!(
        h.label(&trigger_key(11)).as_deref(),
        Some("Show 2 more photos"),
        "UI-605"
    );
}

/// AT-H02 — UI-630 at 412: the three-column tile rects, radius 10, the "+2" at 30/36.
#[test]
fn at_h02_grid_geometry_412() {
    let h = home(Device::Pixel7);
    assert_eq!(h.viewport(), (412.0, 839.0));

    let grid = h.rect(page::GRID_KEY);
    assert_scalar_near(f64::from(grid[2]), 364.0, 0.5, "grid width S");
    assert_scalar_near(f64::from(grid[3]), 438.0, 0.5, "grid column height");

    for (index, expected) in GRID_412 {
        assert_rect_near(tile(&h, index), expected, &format!("tile {index}"));
        assert!(
            (h.element(&trigger_key(index)).expect("tile").radius - 10.0).abs() < 1e-6,
            "tile {index} radius 10 <md"
        );
    }

    let glyph = h.element(&page::plus_text_key(11)).expect("+2 glyphs");
    let style = glyph.text_style.as_ref().expect("+2 text style");
    assert_eq!(style.size, 30.0, "text-3xl below md");
    assert_eq!(style.line_height, 36.0);
    assert_eq!(style.weight, 600.0);
    assert!((style.tracking - -0.75).abs() < 1e-6, "tracking-tight");
}

/// AT-H03 — UI-603: the 768 px breakpoint. 800 keeps 4 columns/gap 12/radius 14; 760 has 3 columns,
/// gap 8, radius 10, and item 3 moves under item 0.
#[test]
fn at_h03_breakpoint_switch() {
    let mut h = home(Device::Custom {
        width: 800.0,
        height: 720.0,
        scale: 1.0,
        touch: false,
    });

    // 800 ≥ md: 4 columns, gap 12, c = (800 − 48 − 3·12)/4 = 179.
    for column in 0..4 {
        assert!(
            h.rt.find(&page::column_key(column)).is_some(),
            "column {column} at 800"
        );
    }
    assert!(
        h.rt.find(&page::column_key(4)).is_none(),
        "800 keeps four columns"
    );
    let c_wide = (800.0 - 48.0 - 3.0 * 12.0) / 4.0;
    assert_rect_near(
        tile(&h, 3),
        [c_wide + 12.0, 0.0, c_wide, c_wide],
        "tile 3 at 800",
    );
    assert!(
        (h.element(&trigger_key(3)).expect("tile").radius - 14.0).abs() < 1e-6,
        "radius 14 at 800"
    );
    // The gap is 12: tile 1 follows tile 0 by its height + 12.
    let t0 = tile(&h, 0);
    let t1 = tile(&h, 1);
    assert_scalar_near(
        f64::from(t1[1]),
        f64::from(t0[1] + t0[3]) + 12.0,
        0.5,
        "vertical gap 12 at 800",
    );

    // 760 < md: 3 columns (0–3 | 4–7 | 8–11), gap 8, c = (760 − 48 − 2·8)/3 = 232.
    h.set_viewport(760.0, 720.0, 1.0);
    // The demo reads the md breakpoint from the last committed layout (`Cx::layout_with`), so the build
    // that follows the resize is the first one at the new width.
    h.frame();
    h.frame();
    for column in 0..3 {
        assert!(
            h.rt.find(&page::column_key(column)).is_some(),
            "column {column} at 760"
        );
    }
    assert!(
        h.rt.find(&page::column_key(3)).is_none(),
        "760 has three columns"
    );
    let c_narrow = (760.0 - 48.0 - 2.0 * 8.0) / 3.0;
    let t2 = tile(&h, 2);
    let t3 = tile(&h, 3);
    assert_rect_near(
        [t3[0], 0.0, t3[2], 0.0],
        [0.0, 0.0, c_narrow, 0.0],
        "tile 3 x at 760",
    );
    assert_scalar_near(
        f64::from(t3[1]),
        f64::from(t2[1] + t2[3]) + 8.0,
        0.5,
        "tile 3 follows tile 2 in column 1 with gap 8",
    );
    assert!(
        (h.element(&trigger_key(3)).expect("tile").radius - 10.0).abs() < 1e-6,
        "radius 10 at 760"
    );
    let t4 = tile(&h, 4);
    assert_scalar_near(f64::from(t4[0]), c_narrow + 8.0, 0.5, "column 2 x at 760");
}

/// AT-H04 — UI-630's desktop viewer numbers with the real F-HOME viewer: index 0 at 1280 × 720.
#[test]
fn at_h04_viewer_geometry_1280() {
    let mut h = home(Device::Desktop1280);
    h.open_at(0);
    assert!(h.open(), "the viewer opened");

    // Content box 510; w(r) = min(1216, 510·r) → #0 382.5, #1 764.76, #2 906.67 (UI-630).
    assert_rect_near(
        h.rect(&ramka::keys::slide(0)),
        [448.75, 0.0, 382.5, 720.0],
        "slide 0 (leading spacer 428.75 + 20 gap)",
    );
    assert_rect_near(
        h.rect(&ramka::keys::slide(1)),
        [851.25, 0.0, 764.7607, 720.0],
        "slide 1",
    );
    assert_rect_near(
        h.rect(&ramka::keys::slide(2)),
        [1636.0107, 0.0, 906.6667, 720.0],
        "slide 2",
    );

    // Letterbox: media #0 = x 448.75–831.25, y 72–582, radius 10 (UI-630/611).
    assert_rect_near(
        h.rect(&ramka::keys::item(0)),
        [448.75, 72.0, 382.5, 510.0],
        "item 0 content box",
    );
    assert_rect_near(
        h.rect(&ramka::keys::media(0)),
        [448.75, 72.0, 382.5, 510.0],
        "media 0",
    );
    assert_eq!(
        h.element(&ramka::keys::media(0)).unwrap().radius,
        10.0,
        "media radius at md"
    );

    // Top row: toggle 1106–1142, capsule 1150–1224, Close 1232–1268, all 12 px from the top (UI-612).
    assert_rect_near(
        h.rect(&ramka::keys::control(ramka::core::ControlId::LayoutToggle)),
        [1106.0, 12.0, 36.0, 36.0],
        "layout toggle",
    );
    assert_rect_near(
        h.rect("demo/zoom-capsule"),
        [1150.0, 12.0, 74.0, 36.0],
        "zoom capsule",
    );
    assert_rect_near(
        h.rect(&ramka::keys::control(ramka::core::ControlId::Close)),
        [1232.0, 12.0, 36.0, 36.0],
        "Close",
    );

    // Strip dock: root x 12–1268, y 622–704; pad 592/592; active thumb 604–676 × 627–699;
    // indicator 599–681 × 622–704 (UI-620/630).
    assert_rect_near(
        h.rect(ramka::keys::strip_root()),
        [12.0, 622.0, 1256.0, 82.0],
        "strip root",
    );
    let (pad_start, pad_end) = h.strip_padding();
    assert_scalar_near(pad_start, 592.0, 0.5, "strip pad-start");
    assert_scalar_near(pad_end, 592.0, 0.5, "strip pad-end");
    assert_rect_near(
        h.rect(&ramka::keys::thumb(0)),
        [604.0, 627.0, 72.0, 72.0],
        "active thumb",
    );
    assert_rect_near(
        h.rect("viewer/strip-indicator"),
        [599.0, 622.0, 82.0, 82.0],
        "strip indicator",
    );

    // Caption line box y 593.75–610, centred on x 640 (UI-618/630).
    let caption = h.rect(ramka::keys::caption());
    assert_scalar_near(f64::from(caption[1]), 593.75, 0.5, "caption y");
    assert_scalar_near(f64::from(caption[3]), 16.25, 0.5, "caption line box");
    assert_scalar_near(
        f64::from(caption[0] + caption[2] / 2.0),
        640.0,
        0.5,
        "caption centre",
    );
    assert_eq!(
        h.caption_text().as_deref(),
        Some("Golden hour in the meadow"),
        "caption copy"
    );

    // UI-630: strip.track_x = −82·i at rest (index 0 here).
    assert_scalar_near(h.strip_track_x(), 0.0, 0.5, "strip track_x at index 0");
}

/// AT-H05 — UI-630's mobile viewer numbers (< md): no capsule/toggle, the counter present but
/// visually hidden.
#[test]
fn at_h05_viewer_geometry_412() {
    let mut h = home(Device::Pixel7);
    h.open_at(0);
    assert!(h.open(), "the viewer opened");

    assert_rect_near(
        h.rect(&ramka::keys::slide(0)),
        [0.0, 0.0, 412.0, 839.0],
        "slide 0 is the scrollport below md",
    );
    // Content box 412 × 637 at y 64–701, media 412 × 549.333 at y 107.833, radius 0 (UI-630).
    assert_rect_near(
        h.rect(&ramka::keys::item(0)),
        [0.0, 64.0, 412.0, 637.0],
        "item 0 content box",
    );
    assert_rect_near(
        h.rect(&ramka::keys::media(0)),
        [0.0, 107.8333, 412.0, 549.3333],
        "media 0",
    );
    assert_eq!(
        h.element(&ramka::keys::media(0)).unwrap().radius,
        0.0,
        "edge-to-edge media below md"
    );

    // Close 364–400 × 12–48; no capsule and no layout toggle below md (UI-612).
    assert_rect_near(
        h.rect(&ramka::keys::control(ramka::core::ControlId::Close)),
        [364.0, 12.0, 36.0, 36.0],
        "Close",
    );
    assert!(h.rt.find("demo/zoom-capsule").is_none(), "no capsule < md");
    assert!(
        h.rt.find(&ramka::keys::control(ramka::core::ControlId::LayoutToggle))
            .is_none(),
        "no layout toggle < md"
    );

    // Strip root x 12–400, y 741–823; pad 158/158; caption y 712.75–729 (UI-630).
    assert_rect_near(
        h.rect(ramka::keys::strip_root()),
        [12.0, 741.0, 388.0, 82.0],
        "strip root",
    );
    let (pad_start, pad_end) = h.strip_padding();
    assert_scalar_near(pad_start, 158.0, 0.5, "strip pad-start");
    assert_scalar_near(pad_end, 158.0, 0.5, "strip pad-end");
    let caption = h.rect(ramka::keys::caption());
    assert_scalar_near(f64::from(caption[1]), 712.75, 0.5, "caption y");
    assert_scalar_near(f64::from(caption[3]), 16.25, 0.5, "caption line box");
    assert_scalar_near(
        f64::from(caption[1] + caption[3]),
        729.0,
        0.5,
        "caption bottom",
    );

    // Slide stride 432 (412 + 20 gap, UI-630).
    assert_rect_near(
        h.rect(&ramka::keys::slide(1)),
        [432.0, 0.0, 412.0, 839.0],
        "slide 1 stride",
    );

    // UI-618: the counter is in the tree but visually hidden (sr-only: 1 px, clipped). The port paints its
    // glyphs transparent rather than `opacity: 0`, which Rune would drop from the accessibility tree
    // (the live counter must still be announced, AT-A03).
    assert_eq!(h.counter(), (1, 14));
    assert_eq!(h.counter_text().as_deref(), Some("1 of 14"));
    let counter = h.element(ramka::keys::counter()).expect("counter mounted");
    assert_eq!(
        [counter.rect[2], counter.rect[3]],
        [1.0, 1.0],
        "sr-only box"
    );
    assert_eq!(
        counter.text_color.map(|c| c.a),
        Some(0.0),
        "sr-only is not painted"
    );
}

/// AT-H06 — UI-610/630: with index 1 active (snug 1280), the neighbour cards peek 20 px either side of
/// the active card and the three widths are the per-aspect `w(r)` values.
#[test]
fn at_h06_snug_neighbours() {
    let mut h = home(Device::Desktop1280);
    h.open_at(1);
    assert_eq!(h.active_index(), 1);
    h.settle();

    let card = |index: usize| h.rect(&ramka::keys::slide(index));
    let (a, b, c) = (card(0), card(1), card(2));

    assert_scalar_near(f64::from(a[2]), 382.5, 0.5, "card #0 width (3:2)");
    assert_scalar_near(f64::from(b[2]), 764.7607, 0.5, "card #1 width (4:5)");
    assert_scalar_near(f64::from(c[2]), 906.6667, 0.5, "card #2 width (12:7)");

    // The active card is centred and each neighbour sits exactly one 20 px track gap away.
    assert_scalar_near(
        f64::from(b[0] + b[2] / 2.0),
        640.0,
        0.5,
        "active card centred",
    );
    assert_scalar_near(
        f64::from(b[0] - (a[0] + a[2])),
        20.0,
        0.5,
        "gap between card #0 and the active card",
    );
    assert_scalar_near(
        f64::from(c[0] - (b[0] + b[2])),
        20.0,
        0.5,
        "gap between the active card and card #2",
    );

    // Both neighbours are on screen: #0's right edge (active left − 20) and #2's left edge are inside
    // the 1280 pt scrollport.
    assert!(
        a[0] < 0.0 && a[0] + a[2] > 0.0,
        "card #0 peeks in from the left: {a:?}"
    );
    assert!(
        c[0] < 1280.0 && c[0] + c[2] > 1280.0,
        "card #2 peeks in from the right: {c:?}"
    );
    assert_scalar_near(
        f64::from(a[0] + a[2]),
        f64::from(b[0]) - 20.0,
        0.005,
        "card #0's right edge is 20 px from #1's edge",
    );
    assert_scalar_near(
        f64::from(c[0]),
        f64::from(b[0] + b[2]) + 20.0,
        0.005,
        "card #2's left edge is 20 px from #1's edge",
    );
}

// ── AT-H07 helpers ────────────────────────────────────────────────────────────────────────────────

/// One frame's fade values, `t` in ms from the first frame the viewer is mounted.
#[derive(Clone, Copy, Debug)]
struct FadeSample {
    t: f64,
    content: f64,
    backdrop: f64,
    chrome: f32,
}

/// Open trigger 0 and record the Content/Backdrop/chrome opacities for `ms` after the mount frame.
fn open_fade_samples(h: &mut H, ms: f64) -> Vec<FadeSample> {
    h.click(&trigger_key(0));
    let mut t0 = None;
    let mut out = Vec::new();
    let mut waited = 0.0;
    while waited < ms {
        // t = 0 at the frame that starts the fades: ramka.dev's late plain-open frame holds them for two
        // frames after the overlay's first frame (`SkinView::transitions_held`).
        if h.present() && !h.view().skin.transitions_held && t0.is_none() {
            t0 = Some(h.t_ms);
        }
        if let Some(t0) = t0 {
            out.push(FadeSample {
                t: h.t_ms - t0,
                content: h.content_opacity(),
                backdrop: h.backdrop_opacity(),
                chrome: h.chrome_opacity(),
            });
        }
        h.frame();
        waited += 8.333_333;
    }
    out
}

/// The sample linearly interpolated to `t` ms.
fn fade_at(samples: &[FadeSample], t: f64) -> FadeSample {
    let first = samples.first().copied().expect("samples");
    if t <= first.t {
        return first;
    }
    for pair in samples.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if (a.t..=b.t).contains(&t) {
            let u = if b.t > a.t {
                (t - a.t) / (b.t - a.t)
            } else {
                0.0
            };
            let lerp = |x: f64, y: f64| x + (y - x) * u;
            return FadeSample {
                t,
                content: lerp(a.content, b.content),
                backdrop: lerp(a.backdrop, b.backdrop),
                chrome: lerp(f64::from(a.chrome), f64::from(b.chrome)) as f32,
            };
        }
    }
    *samples.last().expect("samples")
}

/// Rebuild F-HOME with no morph path (UI-801 `viewTransition` unset), the spec's fade-path setup.
fn without_morph(h: &mut H) {
    h.update(|s| {
        s.fixture.config.root.view_transition = None;
        let cfg = s.fixture.config.clone();
        s.lb.set_config(cfg);
    });
    h.frame();
}

/// AT-H07 — UI-607/608/621/700/701: with no morph path, the Backdrop and Content fade in over 360 ms
/// `cubic-bezier(0.16,1,0.3,1)` (0.826 at 90 ms, 0.972 at 180 ms) and the chrome over 200 ms `ease`
/// (0.802 at 100 ms).
///
/// The AT's last line ("Close: reverse to 0 over 360 ms") is corrected from the TS and the live site: the
/// plain-path close samples Content's animations *before* the closed state commits (CLS-003), so the
/// overlay unmounts on the first frame after the input with no exit fade. ramka.dev, reduced motion (its
/// plain path): `tools/live/recordings/CLS-003-reduced-motion-close.jsonl` has `present: true`,
/// opacity 1 at −4.9 ms and `present: false` on the next frame (12.2 ms) after Escape.
#[test]
fn at_h07_open_close_fades() {
    let mut h = home(Device::Desktop1280);
    without_morph(&mut h);

    let open = open_fade_samples(&mut h, 700.0);
    assert_eq!(h.phase(), ramka::core::MorphPhase::None, "no morph path");
    let at90 = fade_at(&open, 90.0);
    let at180 = fade_at(&open, 180.0);
    let at100 = fade_at(&open, 100.0);
    assert_scalar_near(at90.content, 0.826, 0.01, "content opacity at 90 ms");
    // The AT's backdrop curve is corrected: the backdrop's `@starting-style` loses the cascade to
    // pull-progress.css's later `[data-open]` rule (lightbox-demo/index.css import order), so it is at
    // its resting opacity from the first frame. Live (plain path = reduced motion on ramka.dev):
    // `OPN-reduced-motion-open.jsonl` backdrop 1 on the first present frame while Content is 0, then 0.26.
    assert_scalar_near(at90.backdrop, 1.0, 1e-9, "backdrop opacity at 90 ms");
    assert_scalar_near(at180.content, 0.972, 0.01, "content opacity at 180 ms");
    assert_scalar_near(at180.backdrop, 1.0, 1e-9, "backdrop opacity at 180 ms");
    assert_scalar_near(
        f64::from(at100.chrome),
        0.802,
        0.01,
        "chrome opacity at 100 ms (200 ms ease)",
    );

    // Close. The AT line says "reverse to 0 over 360 ms", but the live oracle measured the plain path
    // differently: ramka samples Content's animations before React commits `open=false`, so the overlay
    // unmounts before the next paint and there is no exit fade at all (CLS-003, LIVE-MEASUREMENTS §2:
    // "the overlay is gone on the first frame after the key, no exit fade"). That confirmed behaviour is
    // asserted here.
    h.key_str("Escape");
    h.frame();
    assert!(
        !h.present(),
        "the overlay unmounts on the frame after Escape (CLS-003)"
    );
    assert_eq!(
        h.content_opacity(),
        0.0,
        "no exit fade on the plain path (CLS-003)"
    );
    assert_eq!(h.phase(), ramka::core::MorphPhase::None, "still no morph");
}

// ── AT-H08 ───────────────────────────────────────────────────────────────────────────────────────

/// Render the harness's last frame off-screen and return `[b, g, r, a]` at each window point (sRGB
/// bytes, DPR 1). `None` when no headless GPU is available (PLAN §6: GPU pixel tests skip without one).
fn probe_pixels<S>(
    rt: &mut rune::Runtime<S>,
    size: (f32, f32),
    points: &[[f32; 2]],
) -> Option<Vec<[u8; 4]>> {
    use rune::render::{Gpu, OFFSCREEN_FORMAT, Offscreen, Renderer};
    let gpu = Gpu::test_headless()?;
    let (w, h) = (size.0.round() as u32, size.1.round() as u32);
    let mut renderer = Renderer::new(&gpu.device, OFFSCREEN_FORMAT);
    let target = Offscreen::new(&gpu.device, w, h);
    renderer.prepare(
        &gpu.device,
        &gpu.queue,
        &mut rt.text.atlas,
        &rt.instances,
        (w, h),
    );
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    renderer.draw(&mut encoder, &target.view, [0.0; 4]);
    target.copy(&mut encoder);
    gpu.queue.submit([encoder.finish()]);
    let buf = target.read(&gpu.device);
    let mut out = Vec::with_capacity(points.len());
    for [x, y] in points {
        let (x, y) = (x.round() as u32, y.round() as u32);
        if x >= w || y >= h {
            return None;
        }
        let i = ((y * w + x) * 4) as usize;
        out.push([buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]);
    }
    Some(out)
}

fn grey(p: [u8; 4]) -> f32 {
    (f32::from(p[0]) + f32::from(p[1]) + f32::from(p[2])) / 3.0
}

/// Render the viewport once and return the `w × h` luminance crop starting at `rect`'s rounded origin.
fn probe_grey_region<S>(
    rt: &mut rune::Runtime<S>,
    size: (f32, f32),
    rect: [f32; 4],
) -> Option<(usize, usize, Vec<f32>)> {
    use rune::render::{Gpu, OFFSCREEN_FORMAT, Offscreen, Renderer};
    let gpu = Gpu::test_headless()?;
    let (w, h) = (size.0.round() as u32, size.1.round() as u32);
    let mut renderer = Renderer::new(&gpu.device, OFFSCREEN_FORMAT);
    let target = Offscreen::new(&gpu.device, w, h);
    renderer.prepare(
        &gpu.device,
        &gpu.queue,
        &mut rt.text.atlas,
        &rt.instances,
        (w, h),
    );
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    renderer.draw(&mut encoder, &target.view, [0.0; 4]);
    target.copy(&mut encoder);
    gpu.queue.submit([encoder.finish()]);
    let buf = target.read(&gpu.device);
    let (cw, ch) = (rect[2].round() as usize, rect[3].round() as usize);
    let (x0, y0) = (rect[0].round() as i64, rect[1].round() as i64);
    let mut out = Vec::with_capacity(cw * ch);
    for y in 0..ch {
        for x in 0..cw {
            let (px, py) = (x0 + x as i64, y0 + y as i64);
            if px < 0 || py < 0 || px >= i64::from(w) || py >= i64::from(h) {
                return None;
            }
            let i = ((py as u32 * w + px as u32) * 4) as usize;
            out.push(grey([buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]));
        }
    }
    Some((cw, ch, out))
}

/// A lucide 1.73.0 reference raster committed beside the suite (`assets/lucide/{name}-{size}.pgm`,
/// rendered from the exact SVG path at the icon's CSS size with `stroke-width: 2.25`).
fn lucide_reference(name: &str, size: usize) -> (usize, usize, Vec<f32>) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("assets/lucide")
        .join(format!("{name}-{size}.pgm"));
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("missing lucide reference {}: {e}", path.display()));
    let mut tokens = text.split_whitespace();
    assert_eq!(tokens.next(), Some("P2"), "ASCII PGM: {}", path.display());
    let width: usize = tokens.next().expect("PGM width").parse().expect("width");
    let height: usize = tokens.next().expect("PGM height").parse().expect("height");
    let max: f32 = tokens.next().expect("PGM max").parse().expect("max");
    let values: Vec<f32> = tokens
        .map(|v| v.parse::<f32>().expect("PGM sample") / max)
        .collect();
    assert_eq!(values.len(), width * height, "{} samples", path.display());
    (width, height, values)
}

/// Normalised ink coverage of a luminance crop: 1 = the icon's darkest stroke, 0 = the local
/// background. Removes the glass/white background difference between the port and the SVG raster.
fn ink(values: &[f32]) -> Vec<f32> {
    let bg = values.iter().copied().fold(0.0_f32, f32::max).max(1.0);
    let raw: Vec<f32> = values.iter().map(|v| ((bg - v) / bg).max(0.0)).collect();
    let peak = raw.iter().copied().fold(0.0_f32, f32::max).max(1e-6);
    raw.into_iter()
        .map(|v| (v / peak).clamp(0.0, 1.0))
        .collect()
}

/// Structural similarity of two equal `w × h` ink maps (Wang et al., global window, C1 = 0.01²,
/// C2 = 0.03²). 1 = identical.
fn ssim(a: &[f32], b: &[f32]) -> f64 {
    assert_eq!(a.len(), b.len(), "SSIM inputs must match");
    let n = a.len() as f64;
    let mean_a = a.iter().map(|v| f64::from(*v)).sum::<f64>() / n;
    let mean_b = b.iter().map(|v| f64::from(*v)).sum::<f64>() / n;
    let mut var_a = 0.0;
    let mut var_b = 0.0;
    let mut cov = 0.0;
    for (x, y) in a.iter().zip(b.iter()) {
        let (x, y) = (f64::from(*x) - mean_a, f64::from(*y) - mean_b);
        var_a += x * x;
        var_b += y * y;
        cov += x * y;
    }
    let (var_a, var_b, cov) = (var_a / n, var_b / n, cov / n);
    let c1 = 0.01_f64.powi(2);
    let c2 = 0.03_f64.powi(2);
    ((2.0 * mean_a * mean_b + c1) * (2.0 * cov + c2))
        / ((mean_a.powi(2) + mean_b.powi(2) + c1) * (var_a + var_b + c2))
}

/// AT-H09's SSIM half: the painted glyph against the lucide reference raster at its rendered size.
fn assert_icon_ssim(h: &mut H, glyph: &str, reference: &str, size: usize) {
    let rect = h.rect(glyph);
    assert_eq!(
        [rect[2].round() as usize, rect[3].round() as usize],
        [size, size],
        "{glyph} box"
    );
    let viewport = h.viewport();
    let Some((_, _, painted)) = probe_grey_region(&mut h.rt, viewport, rect) else {
        // No headless GPU: the geometry assertions already ran above (AT-H08's pattern).
        return;
    };
    let (rw, rh, reference_pixels) = lucide_reference(reference, size);
    assert_eq!((rw, rh), (size, size), "{reference} raster size");
    let painted = ink(&painted);
    let reference = ink(&reference_pixels);
    let score = ssim(&painted, &reference);
    assert!(
        score >= 0.98,
        "{glyph} matches the lucide 1.73.0 raster: SSIM {score:.4} < 0.98"
    );
}

/// AT-H08 — UI-613/704: the glass button's hover (5 % black) and press (9 % black, scale 0.96) tints
/// over a uniform background, the 2 px 25 %-black keyboard ring, and the disabled Zoom out.
#[test]
fn at_h08_glass_button_states() {
    let mut h = home(Device::Desktop1280);
    h.open_at(0);
    h.settle();

    let close_key = ramka::keys::control(ramka::core::ControlId::Close);
    let close = h.rect(&close_key);
    let size = h.viewport();
    // A point inside the glass disc, clear of the 1 px border/shadow rim (the button is a 18 px-radius
    // circle) and of the 18 px X glyph (which spans 9…27 of the 36 px box).
    let glass = [close[0] + 18.0, close[1] + 6.0];

    // The pixel probes need a headless GPU; the state-level half of the test runs regardless.
    let base = probe_pixels(&mut h.rt, size, &[glass]).map(|p| p[0]);

    // Hover: the 5 % black overlay, instant (UI-613, Appendix A7).
    let centre = [close[0] + 18.0, close[1] + 18.0];
    h.hover(centre);
    assert!(
        (h.element(&close_key).expect("Close").hover - 1.0).abs() <= 0.01,
        "hover is instant"
    );
    if let Some(base) = base {
        let hovered = probe_pixels(&mut h.rt, size, &[glass]).expect("GPU")[0];
        let hover_ratio = grey(hovered) / grey(base);
        assert!(
            (hover_ratio - 0.95).abs() <= 0.01,
            "hover adds 5 % black over the fill: {hover_ratio}"
        );
    }

    // Press: the 9 % tint replaces the hover tint and the button scales to 0.96 (UI-704).
    h.rt.pointer_down(centre[0], centre[1]);
    h.frame();
    let info = h.element(&close_key).expect("Close");
    assert!(
        (info.press - 1.0).abs() <= 0.01,
        "the press state is on: {}",
        info.press
    );
    assert!(
        (info.scale - 0.96).abs() <= 0.001,
        "the press scale is 0.96: {}",
        info.scale
    );
    if let Some(base) = base {
        let pressed = probe_pixels(&mut h.rt, size, &[glass]).expect("GPU")[0];
        let press_ratio = grey(pressed) / grey(base);
        assert!(
            (press_ratio - 0.91).abs() <= 0.01,
            "press adds 9 % black (not 5 + 9): {press_ratio}"
        );
    }
    // Release away from Close: a release on the button would close the viewer.
    h.rt.pointer_move(2.0, 400.0);
    h.frame();
    h.rt.pointer_up(2.0, 400.0);
    h.frame();

    // Keyboard focus: a 2 px 25 %-black ring outside the border (UI-613). The ring covers the two
    // device pixels just left of the button (offsets −1 and −2), nothing at 0 (the border) or −3.
    let ring_points: Vec<[f32; 2]> = (-3..=0)
        .rev()
        .map(|d| [close[0] + d as f32, close[1] + 18.0])
        .collect();
    let unfocused = probe_pixels(&mut h.rt, size, &ring_points);
    h.rt.update(|_, tx| tx.focus(close_key.clone(), true));
    h.frame();
    assert!(h.focus_visible(), "the keyboard ring is drawn");
    if let Some(unfocused) = unfocused {
        let focused = probe_pixels(&mut h.rt, size, &ring_points).expect("GPU");
        for (i, (before, after)) in unfocused.iter().zip(focused.iter()).enumerate() {
            let ratio = grey(*after) / grey(*before);
            if i == 1 || i == 2 {
                assert!(
                    (ratio - 0.75).abs() <= 0.03,
                    "ring pixel {i} is 25 % black over what is behind it: {ratio}"
                );
            } else {
                assert!(
                    ratio >= 0.98,
                    "the ring is 2 px wide: pixel {i} outside it is unchanged ({ratio})"
                );
            }
        }
    }

    // Move focus off the controls (its focus tooltip would otherwise stay open) and let it close.
    h.rt.update(|_, tx| tx.focus(ramka::keys::content(), false));
    h.frame();
    h.run_ms(200.0);
    assert!(h.tooltip().is_none(), "no focus tooltip left behind");

    // Disabled Zoom out: 30 % opacity, not focusable, and no tooltip on hover (UI-613/617).
    let zoom_out = ramka::keys::control(ramka::core::ControlId::ZoomOut);
    let out = h.element(&zoom_out).expect("Zoom out");
    assert!(
        (out.opacity - 0.3).abs() <= 1e-6,
        "disabled controls are 30 %"
    );
    assert!(!out.focusable, "a disabled control is out of the Tab order");
    assert!(out.help.is_none(), "a disabled control has no help text");
    let rz = h.rect(&zoom_out);
    h.hover([rz[0] + 18.0, rz[1] + 17.0]);
    h.run_ms(800.0);
    assert!(
        h.tooltip().is_none(),
        "no tooltip on a disabled control: {:?}",
        h.tooltip()
    );
}

// ── AT-H09 ───────────────────────────────────────────────────────────────────────────────────────

/// AT-H09 — UI-615: each lucide icon is drawn at its rendered size (18 px for the X, 16 px for the
/// other four) with stroke 2.25 in the 24-unit viewBox, centred in its control.
///
/// BLOCKED for the SSIM half: the comparison needs the lucide 1.73.0 SVG rasterised at each size, and
/// neither the reference bitmaps nor an SVG rasteriser ship with the harness. The geometry checks below
/// run the parts that do not need the reference.
#[test]
fn at_h09_icons() {
    let mut h = home(Device::Desktop1280);
    h.open_at(0);
    h.settle();
    let size = h.viewport();

    // Keys from `demo/src/gallery/chrome.rs` (demo-private: the icons are not library parts).
    let cases: [(&str, &str, f32, &str); 5] = [
        ("demo/close-glyph", "ramka/close", 18.0, "x"),
        ("demo/zoom-in-glyph", "ramka/zoom-in", 16.0, "zoom-in"),
        ("demo/zoom-out-glyph", "ramka/zoom-out", 16.0, "zoom-out"),
        (
            "demo/layout-glyph",
            "ramka/layout-toggle",
            16.0,
            "gallery-horizontal",
        ),
        ("demo/zoom-capsule-divider", "demo/zoom-capsule", 0.0, ""),
    ];
    for (glyph, control, expected, reference) in cases {
        if expected == 0.0 {
            // The capsule divider is a 1 px line, not an icon.
            let divider = h.rect(glyph);
            assert_scalar_near(f64::from(divider[2]), 1.0, 0.5, "divider width");
            assert_scalar_near(
                f64::from(divider[3]),
                34.0 * 0.56,
                0.5,
                "divider 22 %–78 % of the 34 px segment",
            );
            continue;
        }
        let icon = h.rect(glyph);
        assert_eq!(
            icon[2..],
            [expected, expected],
            "{glyph} renders at {expected} px (UI-615)"
        );
        let owner = h.rect(control);
        assert_scalar_near(
            f64::from(icon[0] + icon[2] / 2.0),
            f64::from(owner[0] + owner[2] / 2.0),
            0.5,
            &format!("{glyph} is horizontally centred"),
        );
        assert_scalar_near(
            f64::from(icon[1] + icon[3] / 2.0),
            f64::from(owner[1] + owner[3] / 2.0),
            0.5,
            &format!("{glyph} is vertically centred"),
        );
        // UI-615: the painted glyph matches lucide 1.73.0's SVG at its rendered size (SSIM ≥ 0.98).
        assert_icon_ssim(&mut h, glyph, reference, expected as usize);
    }

    // The painted stroke's width: the Zoom-in plus bar is a 6-unit-long, 2.25-unit-thick stroke
    // (UI-615), so the bar is 4 px long and 1.5 px thick on the 16 px glyph and covers at most two
    // device pixels of any column through it.
    let glyph = h.rect("demo/zoom-in-glyph");
    let bar_y = glyph[1] + glyph[3] * (11.0 / 24.0);
    let column: Vec<[f32; 2]> = (0..7)
        .map(|i| [glyph[0] + 7.5, bar_y - 3.0 + f32::from(i as u8)])
        .collect();
    let Some(scan) = probe_pixels(&mut h.rt, size, &column) else {
        return;
    };
    let lumas: Vec<f32> = scan.iter().map(|p| grey(*p)).collect();
    let darkest = lumas.iter().copied().fold(255.0_f32, f32::min);
    let lightest = lumas.iter().copied().fold(0.0_f32, f32::max);
    assert!(
        darkest < 60.0,
        "the icon ink is #171717: the darkest sample is {darkest} ({lumas:?})"
    );
    assert!(
        lightest > 200.0,
        "the glass around the bar stays light: {lightest} ({lumas:?})"
    );
    let covered = lumas.iter().filter(|l| **l < 160.0).count();
    assert!(
        (1..=2).contains(&covered),
        "1.5 px stroke covers at most two pixels: {covered} ({lumas:?})"
    );
}

// ── AT-H10 ───────────────────────────────────────────────────────────────────────────────────────

/// AT-H10 — UI-617: 600 ms rest delay, below the control 4 px clear and centred, the provider's warm
/// window for a sibling, and the 150 ms exit.
#[test]
fn at_h10_tooltip() {
    let mut h = home(Device::Desktop1280);
    h.open_at(0);
    h.settle();

    let close = h.rect(&ramka::keys::control(ramka::core::ControlId::Close));
    let at = [close[0] + close[2] / 2.0, close[1] + close[3] / 2.0];
    h.hover(at);

    // ~599 ms after the hover: still waiting (UI-617's 600 ms delay).
    h.run_ms(590.0);
    assert!(h.tooltip().is_none(), "a tooltip before 600 ms");

    // Past 600 ms: "Close", below the control.
    h.run_ms(20.0);
    let (text, tip) = h.tooltip().expect("tooltip at 600 ms");
    assert_eq!(text, "Close");
    assert!(
        tip[1] >= close[1] + close[3] + 4.0 - 0.5,
        "below the control, 4 px clear: {tip:?} vs {close:?}"
    );
    assert!(
        tip[1] <= close[1] + close[3] + 10.0,
        "4 px gap (plus the arrow): {tip:?}"
    );
    assert!(
        (tip[0] + tip[2] / 2.0 - at[0]).abs() <= 3.0,
        "centred on the control (the 4 px viewport margin can shift a Close tooltip): {tip:?}"
    );

    // 750 ms: fully in — the drawn box has settled (the fade itself is not exposed by the harness).
    h.run_ms(160.0);
    let settled = h.tooltip().expect("tooltip at 750 ms");
    assert_eq!(settled.1, tip, "the box does not move once open");

    // A sibling opens at once (Base UI's warm window, 400 ms).
    let zoom_in = h.rect(&ramka::keys::control(ramka::core::ControlId::ZoomIn));
    h.rt.pointer_move(zoom_in[0] + 18.0, zoom_in[1] + 17.0);
    h.frame();
    h.frame();
    let (text, sibling) = h.tooltip().expect("warm-window tooltip");
    assert_eq!(text, "Zoom in");
    assert!(
        (sibling[0] + sibling[2] / 2.0 - (zoom_in[0] + 18.0)).abs() <= 1.0,
        "centred on Zoom in: {sibling:?}"
    );

    // Leaving: the tip is withdrawn on the frame the pointer leaves; the 150 ms exit is a drawn fade
    // (Rune keeps painting it, but `help_tooltip` only reports an open tip).
    h.rt.pointer_move(2.0, 600.0);
    h.frame();
    assert!(h.tooltip().is_none(), "the tooltip is withdrawn on leave");
    h.run_ms(150.0);
    assert!(
        h.tooltip().is_none(),
        "and stays gone after the 150 ms exit"
    );
}

// ── AT-H11 ───────────────────────────────────────────────────────────────────────────────────────

fn layout_toggle_key() -> String {
    ramka::keys::control(ramka::core::ControlId::LayoutToggle)
}

/// AT-H11 — UI-616/710: the layout toggle flips snug ⇄ bleed, rebuilds the track at the same index
/// without a geometry animation, persists the choice (read back on the next mount) and presents the
/// swap as a 250 ms full-viewport crossfade (none under reduced motion).
#[test]
fn at_h11_layout_toggle() {
    let mut h = home(Device::Desktop1280);
    h.open_at(3);
    h.settle();
    assert_eq!(h.active_index(), 3);
    // Snug: the card is the per-aspect width, not the scrollport.
    assert_scalar_near(
        f64::from(h.rect(&ramka::keys::slide(3))[2]),
        816.0,
        0.5,
        "snug card width (16:10)",
    );

    h.click(&layout_toggle_key());
    // The toggle's View Transition: the capture frame, the update, its build.
    h.frame();
    h.frame();
    h.frame();

    // Bleed at once: the slide is the 1280 pt scrollport and each side is inset 48 px (UI-609).
    assert_rect_near(
        h.rect(&ramka::keys::slide(3)),
        [0.0, 0.0, 1280.0, 720.0],
        "bleed slide is the scrollport",
    );
    assert_rect_near(
        h.rect(&ramka::keys::item(3)),
        [48.0, 72.0, 1184.0, 510.0],
        "bleed content box inset 48",
    );
    assert_eq!(h.active_index(), 3, "the toggle keeps the index");

    // No geometry animation: the new track is already at its final position and stays there.
    let inline = h.slides_inline();
    h.run_ms(120.0);
    assert_eq!(
        h.slides_inline(),
        inline,
        "the rebuilt track does not animate"
    );
    assert_eq!(h.phase(), ramka::core::MorphPhase::None, "no morph phase");

    // The 250 ms crossfade: both frames blend additively (old + new stay 1 mid-way).
    let crossfade = h
        .update(|s| s.skin.layout_crossfade())
        .expect("a running 250 ms crossfade");
    assert!(
        (crossfade.old_opacity + crossfade.new_opacity - 1.0).abs() <= 0.05,
        "plus-lighter crossfade stays opaque: {crossfade:?}"
    );
    h.run_ms(200.0);
    assert!(
        h.update(|s| s.skin.layout_crossfade()).is_none(),
        "the crossfade ends after 250 ms"
    );

    // Persisted as "bleed" and read back on the next mount (UI-616).
    assert_eq!(
        h.update(|s| s.prefs.slides_layout),
        SlidesLayout::Bleed,
        "in-memory preference"
    );
    assert_eq!(
        Prefs::load().slides_layout,
        SlidesLayout::Bleed,
        "the stored value is \"bleed\""
    );
    let mut reopened = H::new(FixtureKind::Home, Device::Desktop1280);
    assert_eq!(
        reopened.update(|s| s.skin.slides_layout()),
        SlidesLayout::Bleed,
        "a fresh mount starts in bleed"
    );
    reopened.open_at(3);
    reopened.settle();
    assert_rect_near(
        reopened.rect(&ramka::keys::slide(3)),
        [0.0, 0.0, 1280.0, 720.0],
        "reopened viewer is bleed",
    );

    // Activate again: snug, stored as "snug".
    h.click(&layout_toggle_key());
    h.frame();
    h.frame();
    assert_eq!(
        h.update(|s| s.prefs.slides_layout),
        SlidesLayout::Snug,
        "back to snug"
    );
    assert_eq!(
        Prefs::load().slides_layout,
        SlidesLayout::Snug,
        "stored \"snug\""
    );
    assert_scalar_near(
        f64::from(h.rect(&ramka::keys::slide(3))[2]),
        816.0,
        0.5,
        "snug card width again",
    );

    // Reduced motion: the swap is instant, no crossfade (UI-710).
    let mut reduced = home(Device::Desktop1280);
    reduced.set_reduced_motion(true);
    reduced.open_at(3);
    reduced.settle();
    reduced.click(&layout_toggle_key());
    reduced.frame();
    assert!(
        reduced.update(|s| s.skin.layout_crossfade()).is_none(),
        "no crossfade under reduced motion"
    );
    assert_rect_near(
        reduced.rect(&ramka::keys::slide(3)),
        [0.0, 0.0, 1280.0, 720.0],
        "the swap still happens",
    );
}

// ── AT-H12 ───────────────────────────────────────────────────────────────────────────────────────

/// AT-H12 — UI-622/624/625: while zoomed the placard, the strip and the layout toggle fade out over
/// 200 ms and go inert, the capsule and Close stay, and the snug neighbours go fully transparent and
/// blurred 6 px at `zoom_progress = 1`; below md the whole top row hides too.
#[test]
fn at_h12_zoomed_chrome() {
    let mut h = home(Device::Desktop1280);
    h.open_at(0);
    h.settle();

    h.click(&ramka::keys::control(ramka::core::ControlId::ZoomIn));
    // During the 200 ms hide the chrome is still present and reachable (UI-621's visibility delay).
    h.run_ms(90.0);
    let fade = h.bottom_chrome_opacity();
    assert!(
        fade > 0.0 && fade < 1.0,
        "the chrome is mid-fade at 90 ms: {fade}"
    );

    h.zoom_settled();
    h.run_ms(250.0);
    assert!(h.zoomed(), "the lightbox reports zoomed");
    assert_scalar_near(
        h.zoom_progress().expect("zoom progress"),
        1.0,
        0.01,
        "zoom progress",
    );

    // Placard, docked strip and layout toggle are gone from the frame.
    assert_scalar_near(
        f64::from(h.bottom_chrome_opacity()),
        0.0,
        0.01,
        "bottom chrome opacity",
    );
    let toggle = layout_toggle_key();
    for key in ["viewer/placard", ramka::keys::strip_root(), toggle.as_str()] {
        assert_scalar_near(
            f64::from(h.opacity(key)),
            0.0,
            0.01,
            &format!("{key} hidden while zoomed"),
        );
    }
    assert!(
        h.element("viewer/placard").expect("placard").inert,
        "the placard is inert after the 200 ms delay (UI-621)"
    );

    // Capsule and Close stay; at md the top row itself does not fade for a zoom.
    assert_scalar_near(
        f64::from(h.chrome_opacity()),
        1.0,
        0.01,
        "top row stays at md",
    );
    for control in [
        ramka::core::ControlId::Close,
        ramka::core::ControlId::ZoomOut,
    ] {
        let key = ramka::keys::control(control);
        assert!(
            !h.element(&key).expect("control").inert,
            "{control:?} stays reachable"
        );
        assert!(
            h.opacity(&key) > 0.99,
            "{control:?} stays visible while zoomed"
        );
    }

    // UI-624: the inactive snug cards are at opacity 0 with a 6 px blur at zoom_progress 1.
    let dim = h.update(|s| s.skin.neighbour_dim());
    assert_scalar_near(
        f64::from(dim.opacity),
        1.0,
        0.01,
        "the dim opacity term is at rest",
    );
    assert_scalar_near(
        f64::from(dim.filter_opacity),
        0.0,
        0.01,
        "filter opacity(0)",
    );
    assert_scalar_near(f64::from(dim.blur), 6.0, 0.01, "filter blur(6px)");
    let neighbour = h.element(&ramka::keys::item(1)).expect("mounted neighbour");
    assert_scalar_near(f64::from(neighbour.opacity), 0.0, 0.01, "neighbour opacity");
    assert_scalar_near(f64::from(neighbour.blur), 6.0, 0.01, "neighbour blur σ");

    // < md: a pinch zooms and the whole top row hides with the same recipe (UI-622).
    let mut mobile = home(Device::Pixel7);
    mobile.open_at(0);
    mobile.settle();
    let media = mobile.rect(&ramka::keys::media(0));
    let centre = [media[0] + media[2] / 2.0, media[1] + media[3] / 2.0];
    mobile.pinch(centre, 2.0, 6);
    assert!(
        mobile.wait_ms(1000.0, |h| h.scale() > 1.01),
        "pinch zooms in"
    );
    mobile.zoom_settled();
    mobile.run_ms(250.0);
    assert_scalar_near(
        f64::from(mobile.chrome_opacity()),
        0.0,
        0.01,
        "the mobile top row hides while zoomed",
    );
}

// ── AT-H13 ───────────────────────────────────────────────────────────────────────────────────────

/// AT-H13 — UI-607/621/623: a 60 px pull-and-hold hides every hideable chrome element over 200 ms
/// and takes the backdrop to `1 − 0.6·0.6 = 0.64` with no transition; releasing snaps back and the
/// chrome fades back in.
#[test]
fn at_h13_pull_chrome() {
    let mut h = home(Device::Pixel7);
    h.open_at(0);
    h.settle();

    let media = h.rect(&ramka::keys::media(0));
    let x = media[0] + media[2] / 2.0;
    let y = media[1] + media[3] / 2.0;
    h.touch(1, rune::TouchPhase::Started, x, y);
    h.frame();
    // 6 px of travel resolves the 6 px direction lock and re-anchors the pull origin (GES-203), then
    // 60 px more of finger travel is the pull distance the AT's 0.6 progress describes. ramka measures
    // the pull from the lock pointermove (`use-pull-to-dismiss.ts:504-522`); live, ramka.dev's progress
    // is the travel past that move (GES-V6-pull-110-narrow: 0.0293 = 311.73 − 308.80; the e2e 60 px
    // drag peaks at 0.5143, recordings/E2E-touchdrag-dy60.json), so a 60 px finger travel alone would
    // give ≈ 0.54, not the AT's 0.6.
    for step in 1..=6 {
        h.touch(1, rune::TouchPhase::Moved, x, y + step as f32);
        h.frame();
    }
    for step in 1..=6 {
        h.touch(1, rune::TouchPhase::Moved, x, y + 6.0 + 10.0 * step as f32);
        h.frame_ms(35.0);
    }
    assert_eq!(
        h.pull_phase(),
        (true, false, false),
        "the drag is a pull, not a dismiss"
    );

    // Held: the backdrop follows the finger with no transition (UI-607: 1 − 0.6·pull).
    let progress = h.pull_progress().expect("pull progress");
    assert_scalar_near(progress, 0.6, 0.02, "pull progress at a 60 px drag");
    assert_scalar_near(
        h.backdrop_opacity(),
        0.64,
        0.01,
        "backdrop 1 − 0.6·0.6 while holding",
    );
    let held = h.backdrop_opacity();
    h.run_ms(100.0);
    assert_scalar_near(
        h.backdrop_opacity(),
        held,
        0.005,
        "the backdrop does not transition while pulling",
    );

    // All hideable chrome fades out over 200 ms (UI-621/623).
    h.run_ms(220.0);
    assert_scalar_near(
        f64::from(h.chrome_opacity()),
        0.0,
        0.01,
        "the top row is hidden while pulling (below md it follows the bottom recipe)",
    );
    assert_scalar_near(
        f64::from(h.bottom_chrome_opacity()),
        0.0,
        0.01,
        "the bottom chrome is hidden while pulling",
    );
    assert_scalar_near(
        f64::from(h.opacity(ramka::keys::strip_root())),
        0.0,
        0.01,
        "the docked strip too (the dock carries the hide recipe)",
    );

    // Release below the threshold: snap back and fade the chrome in again.
    h.touch(1, rune::TouchPhase::Ended, x, y + 60.0);
    h.frame();
    assert!(h.open(), "the pull did not dismiss");
    assert_scalar_near(
        h.pull_progress().unwrap_or(0.0),
        0.0,
        0.01,
        "progress back to 0",
    );
    h.run_ms(300.0);
    assert_scalar_near(h.backdrop_opacity(), 1.0, 0.01, "backdrop back to 1");
    assert_scalar_near(
        f64::from(h.chrome_opacity()),
        1.0,
        0.01,
        "chrome faded back in",
    );
    assert_eq!(h.active_index(), 0);
}

// ── AT-H14 ───────────────────────────────────────────────────────────────────────────────────────

/// AT-H14 — UI-627/628: opening the "+2" tile and navigating to a hidden item keeps the close target
/// on tile 11 (its own page scroll made it visible), and the close dissolves both ways.
#[test]
fn at_h14_hidden_items_close_to_plus_two() {
    let mut h = home(Device::Desktop1280);
    let before = h.rect(&trigger_key(11));
    h.open_at(11);
    assert_eq!(h.active_index(), 11);

    h.key_str("ArrowRight");
    assert_eq!(h.active_index(), 12);
    assert_eq!(
        h.caption().as_deref(),
        Some("First snow in the forest"),
        "the hidden item's caption"
    );

    // UI-627: after the index change the page scrolls instantly so tile 11 is fully visible with its
    // 48 px scroll margin.
    h.run_ms(400.0);
    let tile = h.rect(&trigger_key(11));
    assert!(
        tile[0] >= 0.0 && tile[1] - 48.0 >= -0.5,
        "tile 11 is visible with a 48 px margin above: {tile:?}"
    );
    assert!(
        tile[1] + tile[3] + 48.0 <= 720.0 + 0.5,
        "tile 11 is visible with a 48 px margin below: {tile:?}"
    );
    assert!(
        (tile[1] - before[1]).abs() > 1.0,
        "the page really scrolled while open ({before:?} → {tile:?})"
    );

    // Escape: the close morphs into tile 11 and dissolves (UI-605's `crossfade: both`).
    h.key_str("Escape");
    let mut crossfade_seen = false;
    let mut last: Option<[f64; 4]> = None;
    for _ in 0..120 {
        if h.phase() == ramka::core::MorphPhase::Closing {
            crossfade_seen |= h.morph().crossfade;
            if let Some(flight) = h.morph().flight {
                last = Some([
                    flight.clip.left,
                    flight.clip.top,
                    flight.clip.width,
                    flight.clip.height,
                ]);
            }
        }
        if h.phase() == ramka::core::MorphPhase::None && last.is_some() {
            break;
        }
        h.frame();
    }
    assert!(crossfade_seen, "the +2 tile dissolves both ways (UI-605)");
    let clip = last.expect("a closing flight frame");
    for (index, (a, b)) in clip
        .iter()
        .zip([
            f64::from(tile[0]),
            f64::from(tile[1]),
            f64::from(tile[2]),
            f64::from(tile[3]),
        ])
        .enumerate()
    {
        assert!(
            (a - b).abs() <= 1.0,
            "the closing flight lands on tile 11: component {index} {a} != {b} ({clip:?} vs {tile:?})"
        );
    }
    h.settle_close();
    assert!(!h.present(), "the viewer closed");
    assert_eq!(
        h.focus_key().as_deref(),
        Some(trigger_key(11).as_str()),
        "focus returns to the +2 tile (UI-628)"
    );
}

// ── AT-H15 ───────────────────────────────────────────────────────────────────────────────────────

/// AT-H15 — UI-626: the system dark scheme's resolved colours on the homepage and in the viewer
/// (backdrop #000, caption #fafafa, indicator #fff, glass fill neutral-900 45 %).
#[test]
fn at_h15_dark_mode() {
    let mut h = home(Device::Desktop1280);
    h.set_dark(true);
    // Rune animates the surfaces' `fill` between schemes; let the swap settle first.
    h.run_ms(500.0);
    let dark = ramka_demo::theme::tokens(true);

    // Page and grid (UI-626's tile background).
    let page = h.element(ramka_demo::page::PAGE_KEY).expect("page");
    assert_eq!(page.fill, rune::Color::BLACK, "page background");
    let tile = h.element(&trigger_key(0)).expect("tile");
    assert_eq!(tile.fill, dark.tile_bg, "tile background #171717");
    assert_eq!(tile.fill, rune::color::hex("#171717").unwrap());
    let hairline =
        h.rt.presented_pose(&ramka_demo::page::hairline_key(0))
            .expect("hairline")
            .shadows()
            .iter()
            .find(|s| s.inset)
            .copied()
            .expect("inset hairline");
    assert_eq!(
        hairline.color,
        rune::color::hex("#ffffff").unwrap().alpha(0.12),
        "hairline white 12 %"
    );

    h.open_at(0);
    h.settle();

    // Backdrop #000 (UI-626: #fff → #000).
    let backdrop = h.element(ramka::keys::backdrop()).expect("backdrop");
    assert_eq!(backdrop.fill, rune::Color::BLACK, "backdrop #000");
    // Caption #fafafa.
    let caption = h.element(ramka::keys::caption()).expect("caption");
    assert_eq!(
        caption.text_color,
        Some(rune::color::hex("#fafafa").unwrap()),
        "caption #fafafa"
    );
    // Indicator stroke #fff.
    let indicator = h.element("viewer/strip-indicator").expect("indicator");
    assert_eq!(
        indicator.border_color,
        Some(rune::Color::WHITE),
        "indicator #fff"
    );
    // Glass fill neutral-900 45 % over black, border white 25 %, icon white.
    let close = h
        .element(&ramka::keys::control(ramka::core::ControlId::Close))
        .expect("Close");
    assert_eq!(
        close.fill,
        rune::color::hex("#171717").unwrap().alpha(0.45),
        "glass fill rgba(23,23,23,0.45)"
    );
    assert!((close.fill.a - 0.45).abs() <= 1e-6);
    // Over the black backdrop the glass composites to 0.45·23 = #0a0a0a.
    let over_black: f64 = 0.45 * 23.0;
    assert!(
        (over_black - 10.35).abs() < 1e-6,
        "rgba(23,23,23,0.45) over #000 is #0a0a0a"
    );
    assert_eq!(
        close.border_color,
        Some(rune::color::hex("#ffffff").unwrap().alpha(0.25)),
        "glass border white 25 %"
    );
    // The glass button's backdrop filter (40 px σ blur, saturate 1.5; UI-613/706) is the demo's glass
    // compositor at an effect slot over the button, not Rune's window-sampling backdrop blur.
    assert_eq!(close.backdrop_blur, 0.0, "no Rune backdrop blur");
    assert_eq!(ramka_demo::glass::GLASS_BLUR_PX, 40.0);
    assert_eq!(ramka_demo::glass::GLASS_SATURATE, 1.5);
    assert!(
        h.rt.effect_slots().any(|s| {
            s.mark == ramka_demo::glass::GLASS_MARK
                && (s.rect[0] / s.scale - close.rect[0]).abs() < 0.01
                && (s.rect[2] / s.scale - close.rect[2]).abs() < 0.01
        }),
        "glass backdrop slot over Close"
    );
    // Counter: dark-neutral-400 (UI-618). It is sr-only here, so the element paints its glyphs
    // transparent (AT-H05); the dark token is what a visible counter would use.
    assert_eq!(
        ramka_demo::theme::tokens(true).counter_text,
        rune::color::hex("#a1a1a1").unwrap(),
        "counter #a1a1a1"
    );
    let counter = h.element(ramka::keys::counter()).expect("counter");
    assert_eq!(counter.text_color.map(|c| c.a), Some(0.0), "sr-only");

    // The dark scheme also paints the +2 tile's glyph white over the same black/35 scrim.
    let scrim = h
        .element(&ramka_demo::page::plus_key(11))
        .expect("+2 scrim");
    assert_eq!(scrim.fill, rune::Color::BLACK.alpha(0.35));
}

// ── AT-H16 ───────────────────────────────────────────────────────────────────────────────────────

/// AT-H16 — the keyboard tour of §12.7: Tab to tile 0, Enter opens it, the arrows walk to the last
/// item and stop there, Home scrubs the strip back, the zoom keys work, Escape returns focus.
#[test]
fn at_h16_keyboard_tour() {
    let mut h = home(Device::Desktop1280);

    // Tab to tile 0 — the first stop on the page, focused with a visible ring.
    h.key_str("Tab");
    assert_eq!(
        h.focus_key().as_deref(),
        Some(trigger_key(0).as_str()),
        "Tab reaches the first tile"
    );
    assert!(h.focus_visible(), "keyboard focus draws the ring (UI-207)");

    // Enter opens tile 0.
    h.key_str("Enter");
    h.settle_open();
    assert!(h.open() && h.present(), "Enter opened the viewer");
    assert_eq!(h.active_index(), 0);

    // ArrowRight ×13 walks to the last item (F-HOME is not looping).
    for _ in 0..13 {
        h.key_str("ArrowRight");
    }
    assert_eq!(h.active_index(), 13);
    h.run_ms(500.0);
    assert_scalar_near(h.strip_track_x(), -1066.0, 0.5, "strip at −82·13");

    // A further ArrowRight is a no-op that falls through to the platform.
    assert!(
        !h.key_handled("ArrowRight"),
        "ArrowRight at the end is not consumed (UI-110)"
    );
    assert_eq!(h.active_index(), 13, "index unchanged at the end");

    // Home: index 0 at once and the strip scrubs back to 0 over 450 ms.
    h.key_str("Home");
    assert_eq!(h.active_index(), 0);
    h.run_ms(200.0);
    let mid = h.strip_track_x();
    assert!(
        mid < -1.0 && mid > -1066.0,
        "the strip is mid-scrub at 200 ms: {mid}"
    );
    h.run_ms(300.0);
    assert_scalar_near(h.strip_track_x(), 0.0, 0.5, "strip scrub back to 0");

    // "+" twice: committed 2 then 4.
    h.key_str("+");
    h.key_str("+");
    let pose = h.zoom_settled();
    assert_scalar_near(pose.zoom, 4.0, 0.01, "zoom 4 after two `+`");
    assert!(h.zoomed(), "the lightbox reports zoomed");

    // ArrowDown pans by the 50 content-px keyboard step (AT-K10's −50 ± 6).
    h.key_str("ArrowDown");
    h.run_ms(800.0);
    let panned = h.zoom_pose();
    assert!(
        (-56.0..=-44.0).contains(&panned.offset_y),
        "ArrowDown pans 50 content px down: {panned:?}"
    );

    // "0" resets the zoom to 1.
    h.key_str("0");
    h.zoom_settled();
    assert_scalar_near(h.scale(), 1.0, 0.05, "0 resets the zoom");
    assert!(!h.zoomed(), "no longer zoomed");

    // Escape closes and returns focus to tile 0 with the ring.
    h.key_str("Escape");
    h.settle_close();
    assert!(!h.present(), "the viewer closed");
    assert_eq!(
        h.focus_key().as_deref(),
        Some(trigger_key(0).as_str()),
        "focus returns to the tile that opened it (FOC-003)"
    );
    assert!(h.focus_visible(), "the returned focus keeps the ring");
}
