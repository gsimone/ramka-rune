//! Tests for `lightbox`: end-to-end core scenarios driven purely through `Input` events, `Action`s and
//! virtual time, with a harness that plays the binding (build pass → `set_items` / `measure` after every
//! task and frame). Geometry: a 1280×720 window, full-window Content and Slides scrollport, bleed slides
//! (one 1280 px slide per index, no gap), an 800×600 media box centred in each slide, and a page of trigger
//! tiles behind the lightbox.
use super::*;
use crate::css::TransitionSpec;
use crate::easing::{Easing, ROOT_FADE};
use crate::input::{
    Action, Activation, FocusTarget, HandleCall, Input, Key, KeyInput, PointerInput, PointerPhase,
    ScrollPhase, TouchInput, TouchPhase, WheelInput,
};
use crate::root::{ItemSpec, TriggerSpec};
use crate::types::{ImageState, Insets, ItemId, MorphPreset, PointerKind, Rect, Size, TriggerId};
use crate::view::{
    ItemMeasure, LightboxEvent, Measurements, MorphPhase, SlideBox, SlidesMeasure, TriggerMeasure,
};

const W: f64 = 1280.0;
const H: f64 = 720.0;
const FRAME_MS: f64 = 16.0;
const CENTER: (f64, f64) = (640.0, 360.0);

fn skin() -> SkinTransitions {
    let fade = TransitionSpec {
        duration_ms: 360.0,
        easing: Easing::Bezier(ROOT_FADE),
        delay_ms: 0.0,
        starting_style: Some(0.0),
    };
    SkinTransitions {
        content: Some(fade.clone()),
        backdrop: Some(fade),
        backdrop_target: |p| 1.0 - 0.6 * p,
    }
}

fn cfg(view_transition: Option<MorphPreset>) -> LightboxConfig {
    let mut cfg = LightboxConfig {
        skin: skin(),
        ..LightboxConfig::default()
    };
    cfg.root.view_transition = view_transition;
    cfg.zoom.max_zoom = Some(4.0);
    cfg
}

fn plain() -> LightboxConfig {
    cfg(None)
}

fn morph() -> LightboxConfig {
    cfg(Some(MorphPreset::Default))
}

fn media_rect(i: usize) -> Rect {
    Rect::new(i as f64 * W + 240.0, 60.0, 800.0, 600.0)
}

fn trigger_rect(i: u64) -> Rect {
    Rect::new(
        100.0 + 210.0 * (i % 5) as f64,
        100.0 + 160.0 * (i / 5) as f64,
        200.0,
        150.0,
    )
}

/// The binding: rebuilds after every task/frame and reports what is mounted.
struct Harness {
    core: LightboxCore,
    now: f64,
    n: usize,
    events: Vec<LightboxEvent>,
    effects: Vec<Effect>,
    frames: Vec<FrameOut>,
}

impl Harness {
    fn new(cfg: LightboxConfig, n: usize) -> Harness {
        let mut h = Harness {
            core: LightboxCore::new(cfg),
            now: 1000.0,
            n,
            events: Vec::new(),
            effects: Vec::new(),
            frames: Vec::new(),
        };
        let triggers: Vec<TriggerSpec> = (0..n as u64)
            .map(|i| TriggerSpec {
                id: TriggerId(i),
                item: ItemId::from(i.to_string()),
                overflow: Vec::new(),
                crossfade: None,
            })
            .collect();
        h.sync();
        h.core.set_triggers(&triggers);
        h.sync();
        h.collect();
        h
    }

    fn page(&self) -> Measurements {
        Measurements {
            viewport: Size::new(W, H),
            page_scroll_max: Point::new(0.0, 2000.0),
            triggers: (0..self.n as u64)
                .map(|i| TriggerMeasure {
                    id: TriggerId(i),
                    attached: true,
                    morph_rect: Some(trigger_rect(i)),
                    morph_size: Some(trigger_rect(i).size()),
                    morph_radii: [8.0; 4],
                    scroll_margin: Insets::default(),
                    image_natural: Some(Size::new(1600.0, 1200.0)),
                    image: ImageState::Decoded,
                })
                .collect(),
            ..Measurements::default()
        }
    }

    /// One build pass: Items register (and measure) only while the overlay is mounted (ICR C-ROOT-2).
    fn sync(&mut self) {
        let mounted = self.core.view().mounted;
        let specs: Vec<ItemSpec> = if mounted {
            (0..self.n)
                .map(|i| ItemSpec {
                    index: i,
                    id: ItemId::from(i.to_string()),
                    caption: Some(format!("Caption {i}").as_str().into()),
                })
                .collect()
        } else {
            Vec::new()
        };
        self.core.set_items(&specs);
        let mut m = self.page();
        if mounted {
            let visible: Vec<usize> = self
                .core
                .view()
                .items
                .iter()
                .filter(|i| i.visible)
                .map(|i| i.index)
                .collect();
            m.content = Some(Rect::new(0.0, 0.0, W, H));
            m.slides_rect = Some(Rect::new(0.0, 0.0, W, H));
            m.slides = Some(SlidesMeasure {
                client_width: W,
                client_height: H,
                scroll_width: self.n as f64 * W,
                slides: (0..self.n)
                    .map(|i| SlideBox {
                        index: i,
                        left: i as f64 * W,
                        width: W,
                    })
                    .collect(),
            });
            m.items = visible
                .into_iter()
                .map(|i| ItemMeasure {
                    index: i,
                    zoom_host: Some(Rect::new(i as f64 * W, 0.0, W, H)),
                    media: Some(media_rect(i)),
                    image_natural: Some(Size::new(1600.0, 1200.0)),
                    image: ImageState::Decoded,
                    morph_target: Some(media_rect(i)),
                    morph_radii: [0.0; 4],
                })
                .collect();
        }
        self.core.measure(m, self.now);
    }

    fn collect(&mut self) {
        self.events.extend(self.core.take_events());
        self.effects.extend(self.core.take_effects());
    }

    fn take_events(&mut self) -> Vec<LightboxEvent> {
        self.collect();
        std::mem::take(&mut self.events)
    }

    fn frame_after(&mut self, dt: f64) -> FrameOut {
        self.now += dt;
        let out = self.core.frame(self.now);
        self.frames.push(out);
        self.sync();
        self.collect();
        out
    }

    fn frame(&mut self) -> FrameOut {
        self.frame_after(FRAME_MS)
    }

    fn frames(&mut self, k: usize) {
        for _ in 0..k {
            self.frame();
        }
    }

    /// Frames until nothing animates (bounded).
    fn settle(&mut self) {
        for _ in 0..400 {
            let out = self.frame();
            if !out.animating && out.deadline.is_none() {
                break;
            }
        }
        self.frame();
    }

    fn act(&mut self, a: Action) {
        self.core.action(a, self.now);
        self.sync();
        self.collect();
    }

    fn input(&mut self, ev: Input) -> Consumed {
        let c = self.core.input(ev, self.now);
        self.sync();
        self.collect();
        c
    }

    fn pointer(&mut self, phase: PointerPhase, kind: PointerKind, id: u32, x: f64, y: f64) {
        let target = self.core.hit_target(Point::new(x, y));
        self.input(Input::Pointer(PointerInput {
            phase,
            id,
            kind,
            is_primary: id == 1,
            button: if phase == PointerPhase::Move { -1 } else { 0 },
            x,
            y,
            t: self.now,
            target,
        }));
    }

    fn touch(&mut self, phase: TouchPhase, touches: u32, x: f64, y: f64) -> Consumed {
        let target = self.core.hit_target(Point::new(x, y));
        self.input(Input::Touch(TouchInput {
            phase,
            touches,
            cancelable: true,
            x,
            y,
            t: self.now,
            target,
        }))
    }

    fn finger_down(&mut self, x: f64, y: f64) {
        self.pointer(PointerPhase::Down, PointerKind::Touch, 1, x, y);
        self.touch(TouchPhase::Start, 1, x, y);
    }

    fn finger_move(&mut self, x: f64, y: f64) -> Consumed {
        self.pointer(PointerPhase::Move, PointerKind::Touch, 1, x, y);
        self.touch(TouchPhase::Move, 1, x, y)
    }

    fn finger_up(&mut self, x: f64, y: f64) {
        self.pointer(PointerPhase::Up, PointerKind::Touch, 1, x, y);
        self.touch(TouchPhase::End, 0, x, y);
    }

    fn click(&mut self, x: f64, y: f64) {
        self.pointer(PointerPhase::Down, PointerKind::Mouse, 1, x, y);
        self.pointer(PointerPhase::Up, PointerKind::Mouse, 1, x, y);
    }

    fn key(&mut self, key: Key, focus: FocusTarget) -> Consumed {
        self.input(Input::KeyDown(KeyInput {
            key,
            shift: false,
            ctrl: false,
            meta: false,
            alt: false,
            repeat: false,
            t: self.now,
            focus,
            focus_in_stage: false,
            handled: false,
        }))
    }

    fn wheel(&mut self, dx: f64, dy: f64, ctrl: bool) -> Consumed {
        let (x, y) = CENTER;
        let target = self.core.hit_target(Point::new(x, y));
        self.input(Input::Wheel(WheelInput {
            delta_x: dx,
            delta_y: dy,
            delta_mode: 0,
            ctrl,
            meta: false,
            phase: ScrollPhase::Unknown,
            precise: true,
            x,
            y,
            t: self.now,
            target,
        }))
    }

    fn view(&self) -> &ViewState {
        self.core.view()
    }

    fn open_trigger(&mut self, i: u64) {
        self.act(Action::ActivateTrigger {
            trigger: TriggerId(i),
            how: Activation::Pointer,
        });
    }

    fn open_settled(&mut self, i: u64) {
        self.open_trigger(i);
        self.settle();
        self.take_events();
        self.effects.clear();
    }

    fn active_zoom(&self) -> crate::view::ZoomView {
        let v = self.view();
        v.items[v.active_index].zoom.expect("active zoom engine")
    }
}

fn close_to(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

fn has(events: &[LightboxEvent], ev: &LightboxEvent) -> bool {
    events.iter().any(|e| e == ev)
}

fn index_of(events: &[LightboxEvent], ev: &LightboxEvent) -> Option<usize> {
    events.iter().position(|e| e == ev)
}

// ── open ─────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn opn_010_plain_open_via_trigger_mounts_jumps_and_fades_the_skin() {
    let mut h = Harness::new(plain(), 5);
    assert!(!h.view().mounted);
    h.open_trigger(2);
    let v = h.view().clone();
    assert!(v.mounted && v.open && !v.preparing);
    assert_eq!(v.active_index, 2);
    // GES-110: the Slides `activeIndex` layout effect pinned the track to slide 2 before paint.
    assert_eq!(v.slides.inline_position, 2.0 * W);
    assert_eq!(v.slides.track_translate_x, -2.0 * W);
    assert_eq!(v.counter, (3, 5));
    assert_eq!(v.caption.as_deref(), Some("Caption 2"));
    assert!(v.captions_registered);
    // `@starting-style`: the first sample of the open fade is 0 (UI-701).
    assert_eq!(v.skin.content_opacity, 0.0);
    assert!(v.scroll_locked);
    let events = h.take_events();
    assert!(has(&events, &LightboxEvent::OpenChange(true)));
    assert!(has(
        &events,
        &LightboxEvent::ValueChange {
            item: ItemId::from("2"),
            index: 2,
            source: NavSource::Trigger
        }
    ));
    // AT-H07: ROOT_FADE over 360 ms ≈ 0.826 at 90 ms.
    h.frame_after(90.0);
    assert!(
        close_to(h.view().skin.content_opacity, 0.826, 0.002),
        "{:?}",
        h.view().skin
    );
    assert!(close_to(h.view().skin.backdrop_opacity, 0.826, 0.002));
    // OPN-011: onOpenChangeComplete(true) waits for Content's fade.
    h.frame_after(200.0);
    assert!(!has(
        &h.take_events(),
        &LightboxEvent::OpenChangeComplete(true)
    ));
    h.frame_after(100.0);
    assert!(has(
        &h.take_events(),
        &LightboxEvent::OpenChangeComplete(true)
    ));
    assert_eq!(h.view().skin.content_opacity, 1.0);
}

#[test]
fn opn_020_morph_open_prepares_reveals_flies_and_completes() {
    let mut h = Harness::new(morph(), 5);
    h.open_trigger(1);
    let v = h.view().clone();
    assert!(
        v.mounted && v.preparing && !v.open,
        "OPN-020: preparing until the frame boundary"
    );
    // The prepared overlay is laid out before the next frame: its slide is already pinned.
    assert_eq!(v.slides.inline_position, W);
    // Chrome's View Transition capture frame: the old state (overlay still prepared) is on screen.
    h.frame();
    let v = h.view().clone();
    assert!(v.preparing && !v.open && v.morph.flight.is_none());
    let out = h.frame();
    assert!(out.structural && out.animating);
    let v = h.view().clone();
    assert!(v.open && !v.preparing);
    assert_eq!(v.morph.phase, MorphPhase::Opening);
    let flight = v.morph.flight.expect("flight frame");
    // p = 0 on the reveal frame: the clip is the trigger rect.
    let tr = trigger_rect(1);
    assert!(
        close_to(flight.clip.left, tr.left, 1e-6) && close_to(flight.clip.width, tr.width, 1e-6)
    );
    assert!(
        v.input_block.pointer,
        "OPN-040: pointer input hits the root during the VT"
    );
    assert!(
        v.items[1].hidden_for_morph,
        "MOR-031: the destination is lifted out"
    );
    assert!(has(&h.take_events(), &LightboxEvent::OpenChange(true)));
    // Mid-flight the clip moves toward the media box.
    h.frames(10);
    let mid = h.view().morph.flight.expect("still flying").clip;
    assert!(mid.width > tr.width && mid.width < 800.0);
    h.frames(20);
    let v = h.view().clone();
    assert_eq!(v.morph.phase, MorphPhase::None);
    assert!(v.morph.flight.is_none());
    assert!(!v.input_block.pointer);
    assert!(!v.items[1].hidden_for_morph);
    assert!(has(
        &h.take_events(),
        &LightboxEvent::OpenChangeComplete(true)
    ));
    // FOC-001: Content takes focus at reveal.
    assert!(h.effects.iter().any(|e| matches!(
        e,
        Effect::Focus {
            target: FocusTarget::Content,
            ..
        }
    )));
}

// ── carousel ─────────────────────────────────────────────────────────────────────────────────────

#[test]
fn ges_151_touch_swipe_to_next_slide_snaps() {
    let mut h = Harness::new(morph(), 5);
    h.open_settled(0);
    assert_eq!(h.view().slides.inline_position, 0.0);
    let (x0, y0) = CENTER;
    h.finger_down(x0, y0);
    let mut x = x0;
    for _ in 0..12 {
        h.frame();
        x -= 35.0;
        h.finger_move(x, y0 + 1.0);
    }
    assert!(
        h.view().nav_locked,
        "GES-123/120: the swipe locks navigation"
    );
    assert!(
        !h.view().content.pulling,
        "a horizontal drag never pulls (GES-203)"
    );
    let mid = h.view().slides.inline_position;
    assert!(
        mid > 300.0,
        "the track follows the finger after the slop: {mid}"
    );
    h.frame();
    h.finger_up(x, y0 + 1.0);
    h.settle();
    let v = h.view().clone();
    assert_eq!(v.active_index, 1);
    assert_eq!(
        v.slides.inline_position, W,
        "GES-150: rests exactly on a snap"
    );
    assert!(!v.nav_locked);
    assert!(has(
        &h.take_events(),
        &LightboxEvent::ValueChange {
            item: ItemId::from("1"),
            index: 1,
            source: NavSource::Scroll
        }
    ));
    // GES-130c: the new active slide's zoom is at rest.
    assert_eq!(h.active_zoom().committed.zoom, 1.0);
}

#[test]
fn ges_156_trackpad_wheel_scrolls_and_snaps() {
    let mut h = Harness::new(plain(), 4);
    h.open_settled(0);
    for _ in 0..12 {
        let c = h.wheel(60.0, 2.0, false);
        assert!(c.prevent_default, "the scrollport consumed the delta");
        h.frame();
    }
    h.settle();
    assert_eq!(h.view().active_index, 1);
    assert_eq!(h.view().slides.inline_position, W);
}

#[test]
fn ui_107_arrow_key_and_next_button_navigate_with_an_instant_jump() {
    let mut h = Harness::new(plain(), 4);
    h.open_settled(0);
    let c = h.key(Key::ArrowRight, FocusTarget::Content);
    assert!(c.prevent_default);
    assert_eq!(h.view().active_index, 1);
    assert_eq!(
        h.view().slides.inline_position,
        W,
        "UI-006: instant, no smooth scroll"
    );
    assert!(has(
        &h.take_events(),
        &LightboxEvent::ValueChange {
            item: ItemId::from("1"),
            index: 1,
            source: NavSource::Keyboard
        }
    ));
    h.frames(3);
    h.act(Action::Next);
    assert_eq!(h.view().active_index, 2);
    assert_eq!(h.view().slides.inline_position, 2.0 * W);
    h.frames(3);
    h.act(Action::Previous);
    assert_eq!(h.view().active_index, 1);
    // Boundary: Previous is disabled at 0 without loop.
    h.act(Action::Previous);
    h.frames(3);
    h.act(Action::Previous);
    assert_eq!(h.view().active_index, 0);
    assert!(h.view().controls.prev_disabled);
}

// ── zoom ─────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn ges_621_double_click_zooms_then_drag_pans() {
    let mut h = Harness::new(plain(), 3);
    h.open_settled(0);
    let (x, y) = CENTER;
    h.click(x, y);
    h.frames(5);
    h.click(x, y);
    assert!(
        h.view().content.zooming,
        "GES-600: data-zooming while the double-tap zoom runs"
    );
    h.settle();
    let z = h.active_zoom();
    assert_eq!(z.committed.zoom, 2.0, "zoomStep 2 from 1×");
    assert_eq!(z.visual.zoom, 2.0);
    assert!(z.data_zoom);
    assert!(h.view().content.zoomed, "GES-752 chrome: data-zoomed");
    assert!(!h.view().controls.zoom_out_disabled);
    assert!(has(
        &h.take_events(),
        &LightboxEvent::ZoomChange {
            index: 0,
            zoom: 2.0
        }
    ));
    // Mouse pan at 2×: stops propagation, moves the offsets (GES-610).
    let before = h.active_zoom().visual;
    h.pointer(PointerPhase::Down, PointerKind::Mouse, 1, x, y);
    for k in 1..=6 {
        h.frame();
        h.pointer(
            PointerPhase::Move,
            PointerKind::Mouse,
            1,
            x + 10.0 * k as f64,
            y + 5.0 * k as f64,
        );
    }
    let during = h.active_zoom().visual;
    assert!(during.offset_x > before.offset_x, "{before:?} → {during:?}");
    assert_eq!(h.active_zoom().cursor, crate::view::ZoomCursor::Grabbing);
    h.pointer(PointerPhase::Up, PointerKind::Mouse, 1, x + 60.0, y + 30.0);
    h.settle();
    let after = h.active_zoom();
    assert_eq!(after.committed.zoom, 2.0);
    assert!(after.visual.offset_x > 0.0);
    assert!(!h.view().content.pulling);
}

#[test]
fn ges_130_navigation_resets_zoom_and_keys_zoom_in_then_pan() {
    let mut h = Harness::new(plain(), 3);
    h.open_settled(0);
    // `+` zooms the active slide through the bridge.
    let c = h.key(Key::Char('+'), FocusTarget::Content);
    assert!(c.prevent_default);
    h.settle();
    assert_eq!(h.active_zoom().committed.zoom, 2.0);
    // Arrows pan while zoomed (UI-105) instead of navigating.
    h.key(Key::ArrowRight, FocusTarget::Content);
    h.settle();
    assert_eq!(h.view().active_index, 0);
    assert!(h.active_zoom().visual.offset_x != 0.0);
    // Next button navigates anyway, and every engine resets (GES-130c/d).
    h.act(Action::Next);
    assert_eq!(h.view().active_index, 1);
    h.frame();
    assert!(
        h.view()
            .items
            .iter()
            .filter_map(|i| i.zoom)
            .all(|z| z.committed.zoom == 1.0)
    );
    h.frame();
    assert!(
        !h.view().content.zoomed,
        "chrome follows the reset (GES-752)"
    );
    assert_eq!(h.view().content.zoom_progress, None);
}

#[test]
fn ges_750_each_zoom_part_uses_its_own_props() {
    use crate::zoom::ZoomProps;
    let mut h = Harness::new(plain(), 3);
    // Slide 0: maxZoom 1.5 and zoomStep 3; slide 1: no props of its own (LightboxConfig.zoom).
    h.core.set_zoom_parts(&[
        (
            0,
            Some(ZoomProps {
                max_zoom: Some(1.5),
                zoom_step: 3.0,
                ..ZoomProps::default()
            }),
        ),
        (1, None),
        (2, None),
    ]);
    h.open_settled(0);
    assert!(!h.view().controls.zoom_in_disabled);
    h.key(Key::Char('+'), FocusTarget::Content);
    h.settle();
    assert_eq!(
        h.active_zoom().committed.zoom,
        1.5,
        "the step is clamped to slide 0's maxZoom"
    );
    assert!(h.view().controls.zoom_in_disabled, "canZoomIn = zoom < 1.5");
    h.act(Action::Next);
    h.settle();
    assert_eq!(h.view().active_index, 1);
    h.key(Key::Char('+'), FocusTarget::Content);
    h.settle();
    assert_eq!(
        h.active_zoom().committed.zoom,
        2.0,
        "slide 1 keeps the config's zoomStep 2"
    );
    // Props change on a mounted part: its engine takes them at once (a new minZoom resets it).
    h.core.set_zoom_parts(&[
        (0, None),
        (
            1,
            Some(ZoomProps {
                max_zoom: Some(8.0),
                zoom_step: 4.0,
                ..ZoomProps::default()
            }),
        ),
        (2, None),
    ]);
    h.key(Key::Char('+'), FocusTarget::Content);
    h.settle();
    assert_eq!(h.active_zoom().committed.zoom, 8.0, "2 × 4, maxZoom 8");
}

#[test]
fn ges_750_a_mounted_zoom_without_an_engine_rests_enabled() {
    // L/lightbox-zoom.tsx:274-281: before the engine publishes, zoom = minZoom and maxZoom = prop ?? 4, so
    // Zoom in is enabled for the active slide while its engine is not measured yet.
    let mut h = Harness::new(plain(), 3);
    h.open_settled(0);
    // The hosts are not laid out (yet): no engine.
    let mut m = h.page();
    m.content = Some(Rect::new(0.0, 0.0, W, H));
    m.items = (0..3)
        .map(|i| ItemMeasure {
            index: i,
            zoom_host: None,
            media: Some(media_rect(i)),
            image_natural: Some(Size::new(1600.0, 1200.0)),
            image: ImageState::Decoded,
            morph_target: Some(media_rect(i)),
            morph_radii: [0.0; 4],
        })
        .collect();
    h.core.set_zoom_parts(&[]);
    h.core.measure(m, h.now);
    assert!(
        h.view().items[0].zoom.is_none(),
        "no engine without a host box"
    );
    assert!(
        h.view().controls.zoom_in_disabled,
        "no Zoom part: ZoomIn has no context and stays disabled"
    );
    h.core.set_zoom_parts(&[(0, None), (1, None), (2, None)]);
    assert!(!h.view().controls.zoom_in_disabled);
    assert!(h.view().controls.zoom_out_disabled);
}

#[test]
fn c_session_1_an_input_animation_samples_t0_in_the_following_frame() {
    let mut h = Harness::new(plain(), 2);
    h.open_settled(0);
    let now = h.now + FRAME_MS;
    h.now = now;
    h.core.action(Action::ZoomIn, now);
    h.core.frame(now);
    // Option B: the discrete zoom created at `now` is at its start in the frame at `now`.
    assert_eq!(h.active_zoom().visual.zoom, 1.0);
    assert_eq!(
        h.active_zoom().committed.zoom,
        2.0,
        "a discrete step commits at its start"
    );
    h.sync();
    h.frame_after(150.0);
    let z = h.active_zoom().visual.zoom;
    assert!(z > 1.0 && z < 2.0, "{z}");
    h.frame_after(160.0);
    assert_eq!(h.active_zoom().visual.zoom, 2.0);
}

// ── pull ─────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn ges_808_pull_down_dismisses_and_returns_focus() {
    let mut h = Harness::new(morph(), 3);
    h.open_settled(1);
    let (x, y0) = CENTER;
    h.finger_down(x, y0);
    let mut y = y0;
    let mut prevented = false;
    for _ in 0..8 {
        h.frame();
        y += 22.0;
        prevented |= h.finger_move(x, y).prevent_default;
    }
    assert!(prevented, "GES-806: the vertical lock cancels touchmoves");
    let v = h.view().clone();
    assert!(v.content.pulling);
    let t = v.items[1].pull.expect("drag target transform");
    assert!(t.y > 50.0 && t.scale < 1.0, "{t:?}");
    assert!(v.content.pull_progress.unwrap() > 0.9);
    // UI-607: no backdrop transition while pulling — it tracks 1 − 0.6·progress.
    let p = v.content.pull_progress.unwrap();
    assert!(close_to(v.skin.backdrop_opacity, 1.0 - 0.6 * p, 1e-9));
    assert_eq!(
        v.slides.inline_position, W,
        "the carousel never claimed the vertical drag"
    );
    h.frame();
    h.finger_up(x, y);
    assert!(
        h.view().content.pull_dismissing,
        "GES-808: pulling → dismissing handoff"
    );
    h.frame();
    h.frame();
    assert_eq!(h.view().morph.phase, MorphPhase::Closing);
    assert!(has(&h.take_events(), &LightboxEvent::OpenChange(false)));
    h.settle();
    let v = h.view().clone();
    assert!(!v.mounted);
    let events = h.take_events();
    assert!(has(&events, &LightboxEvent::OpenChangeComplete(false)));
    // FOC-003 / UI-207: a pull close returns focus to the trigger without a ring.
    assert!(h.effects.contains(&Effect::Focus {
        target: FocusTarget::Trigger(TriggerId(1)),
        visible: Some(false)
    }));
}

#[test]
fn ges_808_dismiss_flight_starts_where_the_pull_left_the_image() {
    // A View Transition captures the old element as painted: the close flight of a pull dismiss starts from
    // the pulled (translated, scaled) media box, not its resting layout box (GES-850-wheel-pull-dismiss).
    let mut h = Harness::new(morph(), 3);
    h.open_settled(1);
    let (x, y0) = CENTER;
    h.finger_down(x, y0);
    let mut y = y0;
    for _ in 0..8 {
        h.frame();
        y += 22.0;
        h.finger_move(x, y);
    }
    h.frame();
    let t = h.view().items[1].pull.expect("drag target transform");
    // The layout box shifted by the slides track (index 1 sits one stride in).
    let mut m = media_rect(1);
    m.left -= W;
    let (cx, cy) = (m.left + m.width / 2.0, m.top + m.height / 2.0);
    let pulled = Rect::new(
        cx + t.scale * (m.left - cx) + t.x,
        cy + t.scale * (m.top - cy) + t.y,
        m.width * t.scale,
        m.height * t.scale,
    );
    h.finger_up(x, y);
    let mut first = None;
    for _ in 0..6 {
        h.frame();
        if let Some(f) = h.view().morph.flight {
            first = Some(f.clip);
            break;
        }
    }
    let clip = first.expect("close flight");
    assert!(
        close_to(clip.left, pulled.left, 1e-3)
            && close_to(clip.top, pulled.top, 1e-3)
            && close_to(clip.width, pulled.width, 1e-3)
            && (clip.top - media_rect(1).top).abs() > 20.0,
        "{clip:?} vs {pulled:?}"
    );
}

#[test]
fn ges_805_short_pull_snaps_back() {
    let mut h = Harness::new(plain(), 2);
    h.open_settled(0);
    let (x, y0) = CENTER;
    h.finger_down(x, y0);
    h.frame();
    h.finger_move(x, y0 + 10.0);
    h.frame_after(200.0);
    h.finger_move(x, y0 + 30.0);
    h.frame_after(200.0);
    h.finger_up(x, y0 + 30.0);
    let v = h.view().clone();
    assert!(
        v.open && v.content.pull_snapping,
        "slow short pull: snap back"
    );
    assert!(v.content.pull_snap.is_some());
    h.settle();
    let v = h.view().clone();
    assert!(v.open && !v.content.pull_snapping && !v.content.pulling);
    assert!(v.items[0].pull.is_none_or(|t| t.y == 0.0 && t.scale == 1.0));
    assert_eq!(v.skin.backdrop_opacity, 1.0);
}

// ── close ────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn ui_101_escape_closes_with_a_visible_focus_return() {
    let mut h = Harness::new(morph(), 3);
    h.open_settled(2);
    let c = h.key(Key::Escape, FocusTarget::Content);
    assert!(c.prevent_default);
    // The close commits inside the View Transition's update callback, after Chrome's capture frame (which
    // still shows the open overlay).
    assert!(h.view().open);
    h.frame();
    assert!(h.view().open && h.view().mounted);
    h.frame();
    let v = h.view().clone();
    assert!(
        !v.open && !v.mounted,
        "commitClose unmounts inside the update (ICR C-ROOT-7)"
    );
    assert_eq!(v.morph.phase, MorphPhase::Closing);
    assert!(v.morph.flight.is_some());
    assert!(has(&h.take_events(), &LightboxEvent::OpenChange(false)));
    h.settle();
    assert!(!h.view().mounted);
    assert!(!h.view().scroll_locked);
    assert!(h.effects.contains(&Effect::Focus {
        target: FocusTarget::Trigger(TriggerId(2)),
        visible: Some(true)
    }));
    // Trigger hide released (TRG-022).
    assert!(
        h.view()
            .triggers
            .iter()
            .all(|t| t.opacity == 1.0 && !t.expanded)
    );
}

#[test]
fn cls_003_plain_escape_unmounts_without_an_exit_fade() {
    let mut h = Harness::new(plain(), 2);
    h.open_settled(0);
    h.key(Key::Escape, FocusTarget::Content);
    // Content's animations were sampled before the closed state committed: none ⇒ microtask unmount.
    assert!(!h.view().mounted);
    let events = h.take_events();
    let close = index_of(&events, &LightboxEvent::OpenChange(false)).unwrap();
    let complete = index_of(&events, &LightboxEvent::OpenChangeComplete(false)).unwrap();
    assert!(close < complete);
}

#[test]
fn cls_003_plain_close_during_the_open_fade_unmounts_next_frame() {
    let mut h = Harness::new(plain(), 2);
    h.open_trigger(0);
    h.frame();
    h.frame();
    assert!(h.view().skin.content_opacity < 1.0);
    h.key(Key::Escape, FocusTarget::Content);
    assert!(
        h.view().mounted,
        "the running open fade is awaited (sampled before the commit)"
    );
    h.frame();
    h.frame();
    assert!(
        !h.view().mounted,
        "the replaced fade counts as settled (ICR C-ROOT-6)"
    );
    let events = h.take_events();
    assert!(!has(&events, &LightboxEvent::OpenChangeComplete(true)));
    assert!(has(&events, &LightboxEvent::OpenChangeComplete(false)));
}

#[test]
fn int_003_close_during_the_open_morph() {
    let mut h = Harness::new(morph(), 3);
    h.open_trigger(0);
    h.frame();
    h.frames(4);
    assert_eq!(h.view().morph.phase, MorphPhase::Opening);
    h.key(Key::Escape, FocusTarget::Content);
    h.frame();
    assert_eq!(h.view().morph.phase, MorphPhase::Closing);
    h.settle();
    let v = h.view().clone();
    assert!(!v.mounted && !v.open);
    let events = h.take_events();
    let open = index_of(&events, &LightboxEvent::OpenChange(true)).unwrap();
    let close = index_of(&events, &LightboxEvent::OpenChange(false)).unwrap();
    assert!(open < close);
    assert!(!has(&events, &LightboxEvent::OpenChangeComplete(true)));
    assert!(has(&events, &LightboxEvent::OpenChangeComplete(false)));
    assert!(!v.input_block.pointer && !v.input_block.wheel);
}

#[test]
fn close_button_backdrop_and_handle() {
    let mut h = Harness::new(plain(), 2);
    h.open_settled(0);
    h.act(Action::CloseButton {
        how: Activation::Pointer,
    });
    h.settle();
    assert!(!h.view().mounted);
    assert!(h.effects.contains(&Effect::Focus {
        target: FocusTarget::Trigger(TriggerId(0)),
        visible: Some(false)
    }));
    h.act(Action::Handle(HandleCall::Open {
        item: Some(ItemId::from("1")),
    }));
    assert!(h.view().open);
    assert_eq!(h.view().active_index, 1);
    h.settle();
    h.act(Action::BackdropClick);
    h.settle();
    assert!(!h.view().mounted);
}

// ── arbiter integration ──────────────────────────────────────────────────────────────────────────

#[test]
fn hit_target_uses_rendered_geometry() {
    let mut h = Harness::new(plain(), 3);
    let none = h.core.hit_target(Point::new(10.0, 10.0));
    assert_eq!(none, HitTarget::default(), "nothing is hit while unmounted");
    h.open_settled(1);
    let hit = h.core.hit_target(Point::new(CENTER.0, CENTER.1));
    assert!(hit.in_content && hit.slides);
    assert_eq!(
        hit.zoom_wrapper,
        Some(1),
        "slide 1's layout box shifted by the track translate"
    );
    assert_eq!(hit.zoom_host, Some(1));
}

#[test]
fn scrim_click_on_content_itself_closes() {
    // A layout where Content shows around a smaller scrollport (UI-404).
    let mut h = Harness::new(plain(), 2);
    h.open_settled(0);
    let mut m = h.page();
    m.content = Some(Rect::new(0.0, 0.0, W, H));
    m.slides_rect = Some(Rect::new(0.0, 100.0, W, 500.0));
    m.slides = h.core.core.raw.slides.clone();
    m.items = h.core.core.raw.items.clone();
    h.core.measure(m, h.now);
    let hit = h.core.hit_target(Point::new(10.0, 20.0));
    assert!(hit.content_self);
    let t = h.now;
    for phase in [PointerPhase::Down, PointerPhase::Up] {
        h.core.input(
            Input::Pointer(PointerInput {
                phase,
                id: 1,
                kind: PointerKind::Mouse,
                is_primary: true,
                button: 0,
                x: 10.0,
                y: 20.0,
                t,
                target: hit,
            }),
            t,
        );
    }
    assert!(!h.core.view().open);
}

#[test]
fn frame_out_reports_idle_and_deadlines() {
    let mut h = Harness::new(plain(), 2);
    let out = h.frame();
    assert!(!out.animating);
    h.open_settled(0);
    let out = h.frame();
    assert!(!out.animating, "an open, settled lightbox is idle");
    assert!(!out.structural);
    h.act(Action::Next);
    let out = h.frame();
    assert!(out.structural, "the active index changed");
}
