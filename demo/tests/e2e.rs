//! End-to-end headless tests of the real demo app (F-HOME): Rune `Runtime` with the app's `view`/`poll`/`on_key`,
//! scripted input and virtual time (RUNE-NOTES §11). Geometry is UI-630's worked numbers.

use ramka::core::{ControlId, TriggerId};
use ramka::keys;
use ramka_demo::{DemoApp, FixtureKind};
use rune::{Env, Key, KeyEvent, MagnifyEvent, Mods, Runtime, TouchPhase};

const DT: f64 = 1.0 / 120.0;

fn rt(w: f32, h: f32) -> Runtime<DemoApp> {
    ramka_demo::gallery::skin::isolate_prefs();
    let mut rt = Runtime::new(
        ramka_demo::init(FixtureKind::Home),
        ramka_demo::view,
        (w, h),
        Env::new(false, 1.0),
    );
    rt.poll = Some(ramka_demo::poll);
    rt.on_key = Some(ramka_demo::app::on_key);
    rt.check_live_only(false);
    rt.frame(0.0);
    rt.frame(0.0);
    rt
}

fn run(rt: &mut Runtime<DemoApp>, secs: f64) {
    for _ in 0..(secs / DT).round() as usize {
        rt.frame(DT);
    }
}

fn rect(rt: &Runtime<DemoApp>, key: &str) -> [f32; 4] {
    rt.presented(key)
        .unwrap_or_else(|| panic!("{key} not presented"))
        .0
}

fn near(a: [f32; 4], b: [f32; 4], tol: f32) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() <= tol)
}

fn click(rt: &mut Runtime<DemoApp>, x: f32, y: f32) {
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(DT);
}

fn key(rt: &mut Runtime<DemoApp>, k: Key) {
    rt.key(KeyEvent {
        key: k,
        mods: Mods::default(),
    });
    rt.frame(DT);
}

/// Playwright's actionability scroll: centre an off-screen tile in the viewport (instant).
fn scroll_into_view(rt: &mut Runtime<DemoApp>, tile: u64) {
    let key = keys::trigger(TriggerId(tile));
    let Some((r, _)) = rt.presented(&key) else {
        return;
    };
    let vh = rt
        .state
        .lb
        .measurements()
        .map_or(720.0, |m| m.viewport.height) as f32;
    if r[1] >= 0.0 && r[1] + r[3] <= vh {
        return;
    }
    let scroll = rt.state.lb.measurements().map_or(0.0, |m| m.page_scroll.y) as f32;
    let target = (scroll + r[1] + r[3] / 2.0 - vh / 2.0).max(0.0);
    rt.update(move |_, tx| tx.scroll_to_instant(keys::page(), 0.0, target));
    rt.frame(DT);
}

fn open(rt: &mut Runtime<DemoApp>, tile: u64) {
    scroll_into_view(rt, tile);
    let (x, y) = rt
        .find(&keys::trigger(TriggerId(tile)))
        .expect("tile on screen");
    click(rt, x, y);
    run(rt, 1.5);
    let v = rt.state.lb.view();
    assert!(v.mounted && v.open, "opened: {:?}", v.morph);
}

fn zoom(rt: &Runtime<DemoApp>, i: usize) -> f64 {
    rt.state.lb.view().items[i]
        .zoom
        .map_or(1.0, |z| z.committed.zoom)
}

#[test]
fn ui_630_click_tile_opens_with_the_spec_geometry_1280() {
    let mut rt = rt(1280.0, 720.0);
    scroll_into_view(&mut rt, 0);
    let (x, y) = rt.find(&keys::trigger(TriggerId(0))).unwrap();
    click(&mut rt, x, y);
    // The morph runs: a flight exists mid-open and the tile is hidden under it.
    let mut flew = false;
    for _ in 0..30 {
        rt.frame(DT);
        flew |= rt.presented(keys::flight()).is_some();
    }
    assert!(flew, "MOR-021: the open morph flew");
    assert!(
        rt.presented(&keys::trigger(TriggerId(0))).unwrap().1 < 1e-3,
        "TRG-021: the source tile is hidden while open"
    );
    run(&mut rt, 1.5);
    let v = rt.state.lb.view();
    assert!(v.open && v.morph.flight.is_none());
    assert!(
        near(
            rect(&rt, &keys::media(0)),
            [448.75, 72.0, 382.5, 510.0],
            0.5
        ),
        "{:?}",
        rect(&rt, &keys::media(0))
    );
    assert!(near(
        rect(&rt, &keys::control(ControlId::Close)),
        [1232.0, 12.0, 36.0, 36.0],
        0.5
    ));
    assert!(
        near(
            rect(&rt, keys::strip_root()),
            [12.0, 622.0, 1256.0, 82.0],
            0.5
        ),
        "{:?}",
        rect(&rt, keys::strip_root())
    );
    assert!(
        near(rect(&rt, &keys::thumb(0)), [604.0, 627.0, 72.0, 72.0], 0.5),
        "{:?}",
        rect(&rt, &keys::thumb(0))
    );
    assert_eq!(rt.presented_focus_key(), Some(keys::content()));
    // Chrome and backdrop at rest.
    assert!((rt.presented(keys::backdrop()).unwrap().1 - 1.0).abs() < 1e-3);
}

#[test]
fn ui_630_open_412() {
    let mut rt = rt(412.0, 839.0);
    open(&mut rt, 0);
    assert!(
        near(
            rect(&rt, &keys::media(0)),
            [0.0, 107.833, 412.0, 549.333],
            0.5
        ),
        "{:?}",
        rect(&rt, &keys::media(0))
    );
    assert!(near(
        rect(&rt, &keys::control(ControlId::Close)),
        [364.0, 12.0, 36.0, 36.0],
        0.5
    ));
    assert!(near(
        rect(&rt, keys::strip_root()),
        [12.0, 741.0, 388.0, 82.0],
        0.5
    ));
}

#[test]
fn ui_108_arrow_keys_navigate_and_move_the_track() {
    let mut rt = rt(1280.0, 720.0);
    open(&mut rt, 0);
    key(&mut rt, Key::Right);
    assert_eq!(rt.state.lb.view().active_index, 1);
    run(&mut rt, 0.5);
    // Card #1 (764.76 wide) centred.
    let m = rect(&rt, &keys::media(1));
    assert!((m[0] - (1280.0 - 764.76) / 2.0).abs() < 0.5, "{m:?}");
    // UI-630: the strip follows, track_x = −82·i.
    assert!((rt.state.lb.view().strip.track_x + 82.0).abs() < 0.5);
    key(&mut rt, Key::Left);
    run(&mut rt, 0.5);
    assert_eq!(rt.state.lb.view().active_index, 0);
}

#[test]
fn ges_151_touch_swipe_snaps_to_the_next_slide() {
    let mut rt = rt(1280.0, 720.0);
    open(&mut rt, 0);
    let mut t = 10.0;
    let (x0, y) = (900.0, 330.0);
    rt.touch(1, TouchPhase::Started, x0, y, t);
    rt.frame(DT);
    for i in 1..=12 {
        t += DT;
        rt.touch(1, TouchPhase::Moved, x0 - 30.0 * i as f32, y, t);
        rt.frame(DT);
    }
    rt.touch(1, TouchPhase::Ended, x0 - 360.0, y, t);
    run(&mut rt, 1.5);
    let v = rt.state.lb.view();
    assert_eq!(v.active_index, 1, "{:?}", v.slides);
    let m = rect(&rt, &keys::media(1));
    assert!((m[0] - (1280.0 - 764.76) / 2.0).abs() < 0.5, "{m:?}");
}

#[test]
fn ges_621_double_click_zooms_and_escape_closes_even_when_zoomed() {
    let mut rt = rt(1280.0, 720.0);
    open(&mut rt, 0);
    let (x, y) = rt.find(&keys::media(0)).unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(DT);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    run(&mut rt, 1.0);
    let z = zoom(&rt, 0);
    assert!(z > 1.5, "zoomed to {z}");
    let scale = rt.presented_pose(&keys::zoom_wrapper(0)).unwrap().scale();
    assert!((f64::from(scale) - z).abs() < 1e-3, "{scale} vs {z}");
    assert!(rt.state.lb.view().content.zoomed);
    // UI-101 step 4: Escape closes whatever the zoom.
    key(&mut rt, Key::Escape);
    run(&mut rt, 1.5);
    assert!(!rt.state.lb.is_mounted());
}

#[test]
fn ges_630_ctrl_wheel_and_zoom_buttons_and_keys() {
    let mut rt = rt(1280.0, 720.0);
    open(&mut rt, 0);
    let (x, y) = rt.find(&keys::media(0)).unwrap();
    rt.pointer_move(x, y);
    for _ in 0..6 {
        rt.magnify_event(MagnifyEvent::new(0.1).at(x, y).wheel(true));
        rt.frame(DT);
    }
    run(&mut rt, 1.0);
    assert!(zoom(&rt, 0) > 1.2, "ctrl+wheel zoom {}", zoom(&rt, 0));
    key(&mut rt, Key::Text("0".into()));
    run(&mut rt, 1.0);
    assert!((zoom(&rt, 0) - 1.0).abs() < 1e-6, "'0' resets");
    // Zoom-in button, then '-' key.
    let (bx, by) = rt.find(&keys::control(ControlId::ZoomIn)).unwrap();
    click(&mut rt, bx, by);
    run(&mut rt, 1.0);
    let after_button = zoom(&rt, 0);
    assert!(after_button > 1.5, "button zoom {after_button}");
    key(&mut rt, Key::Text("+".into()));
    run(&mut rt, 1.0);
    assert!(zoom(&rt, 0) > after_button, "'+' zooms further");
    key(&mut rt, Key::Text("-".into()));
    run(&mut rt, 1.0);
    assert!((zoom(&rt, 0) - after_button).abs() < 1e-3, "'-' steps back");
}

#[test]
fn ges_700_zoomed_drag_pans() {
    let mut rt = rt(1280.0, 720.0);
    open(&mut rt, 0);
    let (bx, by) = rt.find(&keys::control(ControlId::ZoomIn)).unwrap();
    click(&mut rt, bx, by);
    run(&mut rt, 1.0);
    let before = rt.state.lb.view().items[0].zoom.unwrap().committed;
    let (x, y) = (640.0, 330.0);
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    for i in 1..=10 {
        rt.pointer_move(x + 5.0 * i as f32, y + 4.0 * i as f32);
        rt.frame(DT);
    }
    rt.pointer_up(x + 50.0, y + 40.0);
    run(&mut rt, 1.0);
    let after = rt.state.lb.view().items[0].zoom.unwrap().committed;
    assert!(
        (after.offset_x - before.offset_x).abs() > 1.0
            || (after.offset_y - before.offset_y).abs() > 1.0,
        "{before:?} → {after:?}"
    );
    assert!(rt.state.lb.view().open);
}

#[test]
fn ges_808_pull_down_dismisses_and_returns_focus() {
    let mut rt = rt(1280.0, 720.0);
    open(&mut rt, 0);
    let mut t = 10.0;
    let (x, y0) = (640.0, 300.0);
    rt.touch(1, TouchPhase::Started, x, y0, t);
    rt.frame(DT);
    let mut pulled = false;
    for i in 1..=10 {
        t += DT;
        rt.touch(1, TouchPhase::Moved, x, y0 + 25.0 * i as f32, t);
        rt.frame(DT);
        pulled |= rt.state.lb.view().content.pulling;
    }
    assert!(pulled, "GES-800: a downward touch drag pulls");
    let item = rect(&rt, &keys::item(0));
    assert!(item[1] > 100.0, "the item follows the finger: {item:?}");
    rt.touch(1, TouchPhase::Ended, x, y0 + 250.0, t);
    run(&mut rt, 2.0);
    assert!(!rt.state.lb.is_mounted(), "dismissed");
    assert_eq!(
        rt.presented_focus_key(),
        Some(keys::trigger(TriggerId(0)).as_str())
    );
}

#[test]
fn ui_101_escape_closes_with_the_morph_back_and_returns_focus() {
    let mut rt = rt(1280.0, 720.0);
    open(&mut rt, 0);
    key(&mut rt, Key::Escape);
    let mut flew = false;
    for _ in 0..30 {
        rt.frame(DT);
        flew |= rt.presented(keys::flight()).is_some();
    }
    assert!(flew, "the close morph flew back");
    run(&mut rt, 1.5);
    assert!(!rt.state.lb.is_mounted());
    assert!(rt.find(keys::layer()).is_none());
    assert_eq!(
        rt.presented_focus_key(),
        Some(keys::trigger(TriggerId(0)).as_str())
    );
    let tile = rt.presented(&keys::trigger(TriggerId(0))).unwrap();
    assert!((tile.1 - 1.0).abs() < 1e-3, "tile visible again: {tile:?}");
}

#[test]
fn ui_500_thumbnail_and_buttons_navigate_and_close_button_closes() {
    let mut rt = rt(1280.0, 720.0);
    open(&mut rt, 0);
    let (x, y) = rt.find(&keys::thumb(2)).unwrap();
    click(&mut rt, x, y);
    run(&mut rt, 1.0);
    assert_eq!(rt.state.lb.view().active_index, 2);
    let (cx, cy) = rt.find(&keys::control(ControlId::Close)).unwrap();
    click(&mut rt, cx, cy);
    run(&mut rt, 1.5);
    assert!(!rt.state.lb.is_mounted());
}

#[test]
fn ui_404_a_click_on_the_letterbox_does_not_close() {
    // The homepage Slides fill the viewport, so the empty letterbox belongs to Slides (UI-404): no close.
    let mut rt = rt(1280.0, 720.0);
    open(&mut rt, 0);
    click(&mut rt, 100.0, 40.0);
    run(&mut rt, 1.0);
    assert!(rt.state.lb.view().open);
}

#[test]
fn ui_802_rtl_handle_overlay_buttons_go_to() {
    ramka_demo::gallery::skin::isolate_prefs();
    let mut rt = Runtime::new(
        ramka_demo::init(FixtureKind::RtlHandle),
        ramka_demo::view,
        (1280.0, 720.0),
        Env::new(false, 1.0),
    );
    rt.poll = Some(ramka_demo::poll);
    rt.check_live_only(false);
    rt.frame(0.0);
    let first = ramka_demo::fixtures::item_ids(FixtureKind::RtlHandle)[0].clone();
    rt.update(move |s, _| s.lb.handle().open(Some(first)));
    run(&mut rt, 1.5);
    assert!(rt.state.lb.view().open);
    let (x, y) = rt.find("viewer/goto-3").expect("overlay row");
    click(&mut rt, x, y);
    run(&mut rt, 1.0);
    assert_eq!(rt.state.lb.view().active_index, 3);
    // RTL: slide k is k viewports to the left, so the track moves right by k·1280 (RTL-002).
    let translate = rt.state.lb.view().slides.track_translate_x;
    assert!((translate - 3.0 * 1280.0).abs() < 0.5, "{translate}");
    let (x, y) = rt.find("viewer/goto-5").unwrap();
    click(&mut rt, x, y);
    run(&mut rt, 1.0);
    assert_eq!(rt.state.lb.view().active_index, 5);
    let translate = rt.state.lb.view().slides.track_translate_x;
    assert!((translate - 5.0 * 1280.0).abs() < 0.5, "{translate}");
}

/// UI-710 (L-COMPARE `UI-710-layout-toggle`): the layout toggle crossfades for 250 ms — the outgoing frame's
/// media boxes (`demo/layout-ghost`) fade out over the new layout — and the remounted strip dock fades in again.
#[test]
fn ui_710_layout_toggle_crossfades_the_old_frame() {
    let mut rt = rt(1280.0, 720.0);
    open(&mut rt, 0);
    let (x, y) = rt
        .find(&keys::control(ControlId::LayoutToggle))
        .expect("layout toggle");
    click(&mut rt, x, y);
    // The toggle's View Transition: the capture frame, the update (crossfade p = 0), then a faded frame.
    rt.frame(DT);
    rt.frame(DT);
    rt.frame(DT);
    let ghost = rt
        .presented("demo/layout-ghost")
        .expect("ghost frame during the crossfade");
    assert!(
        ghost.1 > 0.05 && ghost.1 < 0.999,
        "old frame fading: {}",
        ghost.1
    );
    assert!(
        rt.state.skin.dock_opacity() < 0.5,
        "the dock re-fades from 0"
    );
    run(&mut rt, 0.4);
    assert!(
        rt.presented("demo/layout-ghost").is_none_or(|g| g.1 < 1e-3),
        "crossfade over after 250 ms"
    );
    assert!((rt.state.skin.dock_opacity() - 1.0).abs() < 1e-6);
}
