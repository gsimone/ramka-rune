//! Tests for `root::lifecycle`: the lifecycle blocks of `L/lightbox.test.tsx` ("open / close state",
//! "active index and navigation", "return focus visibility on close", "createHandle API", "lifecycle
//! callbacks", "edge cases", "scroll lock", "view transitions", "scrollTriggerIntoView onChange /
//! onOpenComplete") expressed as machine-level scenarios, plus the spec rows of SPEC-lifecycle-morph
//! (INT-003 table, OPN-028 / CLS-012 callback orders, CLS-021 frame counts, MOR-022 anchor, TRG-020…023).
//!
//! The harness plays the binding: Items register while the overlay is mounted (they live inside
//! Portal > Content), Triggers are always registered, a 16 ms frame clock drives `on_frame`, and every
//! "task" (input/action dispatch) flushes its microtasks afterwards.
use super::*;
use crate::easing::CubicBezier;
use crate::scroll_into_view::{ScrollAlign, ScrollBehavior, ScrollMoment, ScrollOption};
use crate::types::{Crossfade, ImageState, Insets, Point, Rect, Size};
use crate::view::{ItemMeasure, TriggerMeasure};

const FRAME_MS: f64 = 16.0;

fn id(name: &str) -> ItemId {
    ItemId::new(name)
}

fn plain() -> RootConfig {
    RootConfig {
        view_transition: None,
        ..RootConfig::default()
    }
}

fn vt() -> RootConfig {
    RootConfig::default()
}

fn item_measure(index: usize) -> ItemMeasure {
    let media = Rect::new(240.0, 60.0, 800.0, 600.0);
    ItemMeasure {
        index,
        zoom_host: Some(Rect::new(0.0, 0.0, 1280.0, 720.0)),
        media: Some(media),
        image_natural: Some(Size::new(800.0, 600.0)),
        image: ImageState::Decoded,
        morph_target: Some(media),
        morph_radii: [0.0; 4],
    }
}

fn trigger_measure(n: u64) -> TriggerMeasure {
    let rect = Rect::new(100.0 + 210.0 * n as f64, 200.0, 200.0, 150.0);
    TriggerMeasure {
        id: TriggerId(n),
        attached: true,
        morph_rect: Some(rect),
        morph_size: Some(rect.size()),
        morph_radii: [0.0; 4],
        scroll_margin: Insets::default(),
        image_natural: Some(Size::new(200.0, 150.0)),
        image: ImageState::Decoded,
    }
}

struct H {
    root: Root,
    m: Measurements,
    item_specs: Vec<ItemSpec>,
    item_measures: Vec<ItemMeasure>,
    trigger_specs: Vec<TriggerSpec>,
    items_registered: bool,
    frame: u64,
    now: f64,
    reduced_motion: bool,
    low_end: bool,
    content_animating: bool,
    nav_locked: bool,
    outs: Vec<RootOut>,
}

impl H {
    /// `items` Items "0".."n-1"; one Trigger per entry of `triggers` (Trigger n opens item "n").
    fn new(cfg: RootConfig, items: usize, triggers: &[u64]) -> H {
        let item_specs = (0..items)
            .map(|i| ItemSpec {
                index: i,
                id: ItemId::from(i.to_string()),
                caption: None,
            })
            .collect();
        let item_measures = (0..items).map(item_measure).collect();
        let trigger_specs: Vec<TriggerSpec> = triggers
            .iter()
            .map(|n| TriggerSpec {
                id: TriggerId(*n),
                item: ItemId::from(n.to_string()),
                overflow: Vec::new(),
                crossfade: None,
            })
            .collect();
        let m = Measurements {
            viewport: Size::new(1280.0, 720.0),
            page_scroll: Point::new(0.0, 500.0),
            page_scroll_max: Point::new(0.0, 5000.0),
            triggers: triggers.iter().map(|n| trigger_measure(*n)).collect(),
            ..Measurements::default()
        };
        let mut h = H {
            root: Root::new(cfg),
            m,
            item_specs,
            item_measures,
            trigger_specs,
            items_registered: false,
            frame: 0,
            now: 1000.0,
            reduced_motion: false,
            low_end: false,
            content_animating: false,
            nav_locked: false,
            outs: Vec::new(),
        };
        h.outs.extend(h.root.take_out());
        h.set_triggers();
        h.sync();
        h
    }

    fn call<R>(&mut self, op: impl FnOnce(&mut Root, &RootFacts, FrameClock) -> R) -> R {
        let f = RootFacts {
            m: &self.m,
            reduced_motion: self.reduced_motion,
            low_end: self.low_end,
            content_animating: self.content_animating,
            nav_locked: self.nav_locked,
            active_visual: None,
        };
        let fc = FrameClock {
            frame: self.frame,
            now: self.now,
        };
        let r = op(&mut self.root, &f, fc);
        let out = self.root.take_out();
        self.outs.extend(out);
        r
    }

    /// The binding's build pass: Items exist (and register) only while the overlay is mounted.
    fn sync(&mut self) {
        let mounted = self.root.view().mounted;
        if mounted {
            self.m.items = self.item_measures.clone();
            self.m.content = Some(Rect::new(0.0, 0.0, 1280.0, 720.0));
        } else {
            self.m.items.clear();
            self.m.content = None;
        }
        if mounted != self.items_registered {
            self.items_registered = mounted;
            let specs = if mounted {
                self.item_specs.clone()
            } else {
                Vec::new()
            };
            self.call(|r, f, _| r.set_items(&specs, f));
        }
    }

    fn set_triggers(&mut self) {
        let specs = self.trigger_specs.clone();
        self.call(|r, f, _| r.set_triggers(&specs, f));
    }

    /// One input/action dispatch: the call, the commit (build pass), then the task's microtasks.
    fn task(&mut self, op: impl FnOnce(&mut Root, &RootFacts, FrameClock)) {
        self.call(op);
        self.sync();
        self.call(|r, f, _| r.flush_microtasks(f));
        self.sync();
    }

    fn frame(&mut self) {
        self.frame += 1;
        self.now += FRAME_MS;
        self.sync();
        self.call(|r, f, fc| r.on_frame(fc, f));
        self.sync();
    }

    fn frames(&mut self, n: usize) {
        for _ in 0..n {
            self.frame();
        }
    }

    /// Advance the clock without a frame (timers fire before the next input).
    fn advance(&mut self, ms: f64) {
        self.now += ms;
        let now = self.now;
        self.call(|r, f, _| r.on_timers(now, f));
        self.sync();
    }

    /// Trigger activation (LIF-020): `openFromTrigger(reg)`.
    fn click(&mut self, trigger: u64) {
        let item = ItemId::from(trigger.to_string());
        self.task(|r, f, fc| r.perform_open(Some(item), Some(TriggerId(trigger)), f, fc));
    }

    fn close(&mut self, focus_visible: Option<bool>) {
        self.task(|r, f, fc| r.set_open(false, focus_visible, f, fc));
    }

    fn set_cfg(&mut self, cfg: RootConfig) {
        self.task(|r, f, fc| r.set_config(cfg, f, fc));
    }

    fn take(&mut self) -> Vec<RootOut> {
        std::mem::take(&mut self.outs)
    }

    fn events(&mut self) -> Vec<LightboxEvent> {
        self.take()
            .into_iter()
            .filter_map(|out| match out {
                RootOut::Event(ev) => Some(ev),
                _ => None,
            })
            .collect()
    }

    fn view(&self) -> RootView {
        self.root.view()
    }

    /// Open through Trigger 0 and let the open finish (both paths).
    fn open_settled(&mut self, trigger: u64) {
        self.click(trigger);
        self.frames(30);
        self.take();
    }
}

fn value_change(item: &str, index: usize, source: NavSource) -> LightboxEvent {
    LightboxEvent::ValueChange {
        item: id(item),
        index,
        source,
    }
}

fn focus_trigger(n: u64, visible: Option<bool>) -> RootOut {
    RootOut::Effect(Effect::Focus {
        target: FocusTarget::Trigger(TriggerId(n)),
        visible,
    })
}

fn has_event(outs: &[RootOut], ev: &LightboxEvent) -> bool {
    outs.iter()
        .any(|out| matches!(out, RootOut::Event(e) if e == ev))
}

fn close_to(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * b.abs().max(1.0)
}

// ── open / close state (L/lightbox.test.tsx:652-842) ─────────────────────────────────────────

#[test]
fn lif_020_clicking_a_trigger_opens_and_sets_the_active_index() {
    let mut h = H::new(plain(), 3, &[0, 1, 2]);
    assert!(!h.view().mounted);
    h.click(2);
    let v = h.view();
    assert!(v.mounted && v.open && !v.preparing);
    assert_eq!(v.active_index, 2);
    // Items mount with the open: `"2"` resolves when its Item registers (IDX-002), so `onValueChange`
    // follows `onOpenChange(true)` here (the ref `activeItemId` of the opening render is undefined).
    assert_eq!(
        h.events(),
        vec![
            LightboxEvent::OpenChange(true),
            value_change("2", 2, NavSource::Trigger)
        ]
    );
}

#[test]
fn opn_010_on_open_change_true_fires_on_open_and_false_on_close() {
    let mut h = H::new(plain(), 3, &[0, 1, 2]);
    h.click(0);
    assert!(has_event(&h.take(), &LightboxEvent::OpenChange(true)));
    h.frames(2);
    h.take();
    h.close(None);
    let outs = h.take();
    assert!(has_event(&outs, &LightboxEvent::OpenChange(false)));
    assert!(!h.view().mounted, "content is removed after close");
}

#[test]
fn cls_002_plain_close_order_unmounts_in_the_microtask() {
    let cfg = RootConfig {
        default_open: true,
        ..plain()
    };
    let mut h = H::new(cfg, 3, &[0, 1, 2]);
    h.take();
    h.close(Some(true));
    let outs = h.take();
    let events: Vec<LightboxEvent> = outs
        .iter()
        .filter_map(|o| match o {
            RootOut::Event(e) => Some(e.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        events,
        vec![
            LightboxEvent::BeforeClose,
            LightboxEvent::OpenChange(false),
            LightboxEvent::OpenChangeComplete(false)
        ]
    );
    assert!(outs.contains(&RootOut::CloseStart));
    assert!(outs.contains(&RootOut::Unmounted));
    let v = h.view();
    assert!(!v.mounted && !v.open && !v.scroll_locked);
    // CLS-002: focus returns on the next frame, after `onOpenChangeComplete(false)`.
    assert!(!outs.contains(&focus_trigger(0, Some(true))));
    h.frame();
    assert_eq!(h.take(), vec![focus_trigger(0, Some(true))]);
}

#[test]
fn foc_004_escape_close_requests_a_visible_focus_ring() {
    let mut h = H::new(plain(), 3, &[0, 1, 2]);
    h.open_settled(0);
    h.close(Some(true));
    h.frame();
    assert!(h.take().contains(&focus_trigger(0, Some(true))));
}

#[test]
fn foc_004_pointer_close_suppresses_the_focus_ring() {
    let mut h = H::new(plain(), 3, &[0, 1, 2]);
    h.open_settled(0);
    h.close(Some(false));
    h.frame();
    assert!(h.take().contains(&focus_trigger(0, Some(false))));
}

#[test]
fn foc_003_handle_close_leaves_the_hint_to_the_platform() {
    let mut h = H::new(plain(), 3, &[0, 1, 2]);
    h.open_settled(1);
    h.close(None);
    h.frame();
    assert!(h.take().contains(&focus_trigger(1, None)));
}

#[test]
fn foc_003_focus_falls_back_to_a_remounted_registration_of_the_closing_item() {
    let mut h = H::new(plain(), 3, &[0, 1, 2]);
    h.open_settled(0);
    h.close(None);
    // Trigger 0's row remounts as a new registration before the focus frame.
    h.m.triggers[0].attached = false;
    h.trigger_specs.push(TriggerSpec {
        id: TriggerId(7),
        item: id("0"),
        overflow: Vec::new(),
        crossfade: None,
    });
    h.m.triggers.push(trigger_measure(7));
    h.set_triggers();
    h.frame();
    assert!(h.take().contains(&focus_trigger(7, None)));
}

#[test]
fn ext_001_external_state_flipping_controlled_open_mounts_and_unmounts() {
    let cfg = RootConfig {
        open: Some(false),
        ..plain()
    };
    let mut h = H::new(cfg.clone(), 3, &[0, 1, 2]);
    assert!(!h.view().mounted);
    h.set_cfg(RootConfig {
        open: Some(true),
        ..cfg.clone()
    });
    let v = h.view();
    assert!(v.mounted && v.open && v.scroll_locked);
    assert!(h.events().is_empty(), "no callbacks on an external open");
    h.set_cfg(RootConfig {
        open: Some(false),
        ..cfg
    });
    assert_eq!(h.events(), vec![LightboxEvent::BeforeClose]);
    // Sampled after the closed state commits: Content stays until its exit animations settle.
    assert!(h.view().mounted);
    h.frame();
    let outs = h.take();
    let v = h.view();
    assert!(!v.mounted && !v.scroll_locked);
    assert!(
        !outs
            .iter()
            .any(|o| matches!(o, RootOut::Event(_)) || matches!(o, RootOut::Effect(_))),
        "no callbacks, no focus return: {outs:?}"
    );
}

#[test]
fn ext_001_external_close_lets_the_exit_transition_play() {
    let cfg = RootConfig {
        open: Some(true),
        ..plain()
    };
    let mut h = H::new(cfg.clone(), 3, &[0, 1, 2]);
    h.set_cfg(RootConfig {
        open: Some(false),
        ..cfg
    });
    h.content_animating = true;
    h.frames(5);
    assert!(h.view().mounted);
    h.content_animating = false;
    h.frame();
    assert!(!h.view().mounted);
}

#[test]
fn lif_002_controlled_open_prop_controls_visibility() {
    let cfg = RootConfig {
        open: Some(false),
        ..plain()
    };
    let mut h = H::new(cfg.clone(), 3, &[0, 1, 2]);
    h.click(0);
    assert!(has_event(&h.take(), &LightboxEvent::OpenChange(true)));
    let v = h.view();
    assert!(v.mounted, "the open commits the mount");
    assert!(!v.open, "controlled: `open` follows the prop");
    // The consumer's `onOpenChange` setter: already claimed internally (EXT-001 does not re-handle).
    h.set_cfg(RootConfig {
        open: Some(true),
        ..cfg
    });
    assert!(h.view().open);
    assert!(h.events().is_empty());
}

#[test]
fn lif_003_controlled_open_true_on_initial_mount_renders_immediately() {
    let cfg = RootConfig {
        open: Some(true),
        ..plain()
    };
    let h = H::new(cfg, 3, &[0]);
    let v = h.view();
    assert!(v.mounted && v.open && !v.preparing && v.scroll_locked);
}

#[test]
fn ext_002_default_open_locks_once_and_focuses_content() {
    let cfg = RootConfig {
        default_open: true,
        ..plain()
    };
    let mut h = H::new(cfg, 3, &[0]);
    assert!(h.view().scroll_locked);
    assert!(h.take().contains(&RootOut::Effect(Effect::Focus {
        target: FocusTarget::Content,
        visible: None
    })));
}

// ── active index and navigation (L/lightbox.test.tsx:845-1117) ───────────────────────────────

#[test]
fn lif_004_default_value_sets_the_initial_active_item() {
    let cfg = RootConfig {
        default_open: true,
        default_value: Some(id("2")),
        ..plain()
    };
    let mut h = H::new(cfg, 3, &[0, 1, 2]);
    assert_eq!(h.view().active_index, 2);
    assert!(
        h.events().is_empty(),
        "IDX-002 adoption fires no onValueChange"
    );
}

#[test]
fn lif_005_controlled_value_drives_the_active_index() {
    let cfg = RootConfig {
        default_open: true,
        value: Some(id("0")),
        ..plain()
    };
    let mut h = H::new(cfg.clone(), 3, &[0, 1, 2]);
    assert_eq!(h.view().active_index, 0);
    h.set_cfg(RootConfig {
        value: Some(id("2")),
        ..cfg
    });
    let v = h.view();
    assert_eq!(v.active_index, 2);
    assert_eq!(v.direction, NavDirection::Forward);
}

#[test]
fn lif_013_on_value_change_fires_with_index_and_source() {
    let cfg = RootConfig {
        default_open: true,
        ..plain()
    };
    let mut h = H::new(cfg, 3, &[0, 1, 2]);
    h.take();
    assert!(h.call(|r, f, _| r.set_active_index(1, NavSource::Button, f)));
    let outs = h.take();
    assert!(has_event(&outs, &value_change("1", 1, NavSource::Button)));
    assert!(outs.contains(&RootOut::IndexCommitted {
        prev: 0,
        next: 1,
        source: NavSource::Button
    }));
    assert_eq!(h.view().direction, NavDirection::Forward);
    h.call(|r, f, _| r.set_active_index(0, NavSource::Keyboard, f));
    assert_eq!(h.view().active_index, 0);
    assert_eq!(h.view().direction, NavDirection::Backward);
}

#[test]
fn lif_013_navigation_lock_drops_discrete_sources_only() {
    let cfg = RootConfig {
        default_open: true,
        ..plain()
    };
    let mut h = H::new(cfg, 4, &[0]);
    h.nav_locked = true;
    for source in [NavSource::Keyboard, NavSource::Thumbnail, NavSource::Button] {
        assert!(!h.call(|r, f, _| r.set_active_index(1, source, f)));
        assert_eq!(h.view().active_index, 0);
    }
    assert!(h.call(|r, f, _| r.set_active_index(1, NavSource::Scroll, f)));
    assert!(h.call(|r, f, _| r.set_active_index(2, NavSource::Trigger, f)));
    assert!(h.call(|r, f, _| r.set_active_index(3, NavSource::Imperative, f)));
    assert_eq!(h.view().active_index, 3);
}

#[test]
fn lif_013_unchanged_item_fires_no_value_change() {
    let cfg = RootConfig {
        default_open: true,
        ..plain()
    };
    let mut h = H::new(cfg, 3, &[0]);
    h.take();
    h.call(|r, f, _| r.set_active_index(0, NavSource::Button, f));
    assert!(h.events().is_empty());
}

#[test]
fn lif_014_go_to_navigates_and_ignores_unknown_ids() {
    let cfg = RootConfig {
        default_open: true,
        ..plain()
    };
    let mut h = H::new(cfg, 3, &[0]);
    h.take();
    h.call(|r, f, _| r.go_to(&id("2"), f));
    assert_eq!(h.view().active_index, 2);
    assert_eq!(
        h.events(),
        vec![value_change("2", 2, NavSource::Imperative)]
    );
    h.call(|r, f, _| r.go_to(&id("nope"), f));
    assert_eq!(h.view().active_index, 2);
    assert!(h.events().is_empty());
}

// ── createHandle API (L/lightbox.test.tsx:1786-1928) ─────────────────────────────────────────

#[test]
fn lif_021_handle_open_close_go_to() {
    let mut h = H::new(plain(), 2, &[]);
    assert!(!h.view().open);
    h.task(|r, f, fc| r.perform_open(Some(id("1")), None, f, fc));
    assert!(h.view().open);
    assert_eq!(h.view().active_index, 1);
    h.task(|r, f, _| r.go_to(&id("0"), f));
    assert_eq!(h.view().active_index, 0);
    h.close(None);
    assert!(!h.view().open);
}

#[test]
fn idx_006_two_triggers_sharing_an_item_the_clicked_one_is_the_opener() {
    let mut h = H::new(plain(), 1, &[]);
    h.trigger_specs = vec![
        TriggerSpec {
            id: TriggerId(10),
            item: id("0"),
            overflow: Vec::new(),
            crossfade: None,
        },
        TriggerSpec {
            id: TriggerId(11),
            item: id("0"),
            overflow: Vec::new(),
            crossfade: None,
        },
    ];
    h.m.triggers = vec![trigger_measure(10), trigger_measure(11)];
    h.set_triggers();
    h.task(|r, f, fc| r.perform_open(Some(id("0")), Some(TriggerId(11)), f, fc));
    let views = h.root.trigger_views();
    let b = views.iter().find(|t| t.id == TriggerId(11)).unwrap();
    let a = views.iter().find(|t| t.id == TriggerId(10)).unwrap();
    assert!(b.expanded && b.popup_open && b.active);
    assert!(!a.expanded && !a.popup_open);
    assert_eq!(h.view().opening_trigger, Some(TriggerId(11)));
}

#[test]
fn lif_023_handle_open_marks_the_items_trigger_active_and_opening() {
    let mut h = H::new(plain(), 2, &[1]);
    h.task(|r, f, fc| r.perform_open(Some(id("1")), None, f, fc));
    assert_eq!(h.view().active_index, 1);
    // No origin: morph from that item's mounted trigger, as a click on it would.
    assert_eq!(h.view().opening_trigger, Some(TriggerId(1)));
    let t = &h.root.trigger_views()[0];
    assert!(t.active && t.popup_open);
}

#[test]
fn idx_008_adopts_the_remounted_opening_trigger_while_open() {
    let mut h = H::new(plain(), 3, &[0, 1]);
    h.open_settled(0);
    h.m.triggers[0].attached = false;
    h.trigger_specs.push(TriggerSpec {
        id: TriggerId(5),
        item: id("0"),
        overflow: Vec::new(),
        crossfade: None,
    });
    h.m.triggers.push(trigger_measure(5));
    h.set_triggers();
    assert_eq!(h.view().opening_trigger, Some(TriggerId(5)));
}

// ── lifecycle callbacks (L/lightbox.test.tsx:1931-1984) ──────────────────────────────────────

#[test]
fn opn_011_on_open_change_complete_true_fires_after_one_frame() {
    let mut h = H::new(plain(), 3, &[0, 1, 2]);
    h.click(0);
    h.take();
    assert!(!h.view().open_settled);
    h.frame();
    assert_eq!(h.events(), vec![LightboxEvent::OpenChangeComplete(true)]);
    assert!(h.view().open_settled);
}

#[test]
fn opn_011_plain_open_complete_waits_for_content_animations() {
    let mut h = H::new(plain(), 3, &[0, 1, 2]);
    h.content_animating = true;
    h.click(0);
    h.take();
    h.frames(3);
    assert!(h.events().is_empty());
    h.content_animating = false;
    h.frame();
    assert_eq!(h.events(), vec![LightboxEvent::OpenChangeComplete(true)]);
}

#[test]
fn cls_002_close_interrupted_by_reopen_never_completes() {
    let cfg = RootConfig {
        default_open: true,
        ..plain()
    };
    let mut h = H::new(cfg, 1, &[]);
    h.take();
    // `act(() => handle.close()); act(() => handle.open());` — one task, no microtask in between.
    h.call(|r, f, fc| r.set_open(false, None, f, fc));
    h.call(|r, f, fc| r.perform_open(None, None, f, fc));
    h.sync();
    h.call(|r, f, _| r.flush_microtasks(f));
    h.frames(4);
    let outs = h.take();
    assert!(!has_event(&outs, &LightboxEvent::OpenChangeComplete(false)));
    assert!(has_event(&outs, &LightboxEvent::OpenChangeComplete(true)));
    assert!(h.view().mounted);
}

#[test]
fn gen_001_rapid_open_close_does_not_leave_stale_state() {
    let mut h = H::new(plain(), 1, &[]);
    h.call(|r, f, fc| r.perform_open(None, None, f, fc));
    h.call(|r, f, fc| r.set_open(false, None, f, fc));
    h.call(|r, f, fc| r.perform_open(None, None, f, fc));
    h.call(|r, f, fc| r.set_open(false, None, f, fc));
    h.call(|r, f, _| r.flush_microtasks(f));
    h.sync();
    assert!(!h.view().mounted);
    h.frames(3);
    assert!(!h.view().mounted);
    let completes = h
        .take()
        .iter()
        .filter(|o| matches!(o, RootOut::Event(LightboxEvent::OpenChangeComplete(_))))
        .count();
    assert_eq!(completes, 1, "only the last close completes");
}

#[test]
fn lif_025_close_while_closed_still_runs_the_plain_close() {
    let mut h = H::new(plain(), 3, &[0]);
    h.close(None);
    assert_eq!(
        h.events(),
        vec![
            LightboxEvent::BeforeClose,
            LightboxEvent::OpenChange(false),
            LightboxEvent::OpenChangeComplete(false)
        ]
    );
}

#[test]
fn edge_opening_with_no_items_does_not_crash() {
    let cfg = RootConfig {
        default_open: true,
        ..plain()
    };
    let mut h = H::new(cfg, 0, &[]);
    h.frames(2);
    assert_eq!(h.view().item_count, 0);
    h.close(None);
    assert!(!h.view().mounted);
}

// ── scroll lock (L/lightbox.test.tsx:2071-2165) ──────────────────────────────────────────────

#[test]
fn lck_001_plain_open_locks_and_close_restores() {
    let mut h = H::new(plain(), 3, &[0]);
    h.click(0);
    assert!(h.view().scroll_locked);
    h.close(None);
    assert!(!h.view().scroll_locked);
}

// ── view transitions (L/lightbox.test.tsx:2168-3570) ─────────────────────────────────────────

#[test]
fn opn_020_morph_open_prepares_hidden_then_reveals_on_the_next_frame() {
    let mut h = H::new(vt(), 3, &[0, 1, 2]);
    h.click(0);
    let v = h.view();
    assert!(v.mounted && v.preparing && !v.open);
    assert!(!v.scroll_locked, "the lock is taken at reveal");
    assert!(v.input_block.touch_pan, "guard held from the activation");
    assert!(!h.events().contains(&LightboxEvent::OpenChange(true)));
    h.frame();
    let v = h.view();
    assert!(
        v.preparing && !v.open,
        "the capture frame still shows the old state"
    );
    assert!(v.morph.flight.is_none());
    assert!(!h.events().contains(&LightboxEvent::OpenChange(true)));
    h.frame();
    let outs = h.take();
    assert!(has_event(&outs, &LightboxEvent::OpenChange(true)));
    assert!(outs.contains(&RootOut::MorphStarted));
    assert!(outs.contains(&RootOut::OpenEdge));
    assert!(outs.contains(&RootOut::Effect(Effect::Focus {
        target: FocusTarget::Content,
        visible: None
    })));
    let v = h.view();
    assert!(v.mounted && !v.preparing && v.open && v.scroll_locked);
    assert_eq!(v.morph.phase, MorphPhase::Opening);
    assert_eq!(v.morph.preset, MorphPreset::Default);
    assert!(!v.morph.crossfade);
    assert!(v.morph.flight.is_some());
    assert_eq!(v.morph.layer_opacity, 0.0);
    assert!(v.input_block.pointer);
    assert!(h.root.skip_fade(0), "STY-014 skip-fade at reveal");
}

#[test]
fn opn_027_morph_open_finishes_at_t_ge_d_and_cleans_up() {
    let mut h = H::new(vt(), 3, &[0, 1, 2]);
    h.click(0);
    h.frame();
    // Chrome's capture frame: the old state is still on screen; the flight starts at the next frame.
    h.frame();
    h.take();
    h.frames(11);
    // Root crossfade r = cubic-bezier(0.16,1,0.3,1)(t / D), t = 176 ms.
    let r = crate::easing::ROOT_FADE.eval(176.0 / 360.0);
    assert!(close_to(h.view().morph.layer_opacity, r));
    h.frames(11);
    assert!(h.events().is_empty(), "t = 352 < 360");
    assert_eq!(h.view().morph.phase, MorphPhase::Opening);
    h.frame();
    assert_eq!(h.events(), vec![LightboxEvent::OpenChangeComplete(true)]);
    let v = h.view();
    assert_eq!(v.morph.phase, MorphPhase::None);
    assert!(v.morph.flight.is_none());
    assert_eq!(v.morph.layer_opacity, 1.0);
    assert!(!v.input_block.pointer && !v.input_block.touch_pan);
    assert!(v.open_settled);
}

#[test]
fn opn_028_callback_order_morph_open() {
    let cfg = RootConfig {
        default_open: false,
        ..vt()
    };
    let mut h = H::new(cfg, 3, &[0, 1, 2]);
    // Items already mounted (e.g. a previous open): `onValueChange` precedes `onOpenChange(true)`.
    h.open_settled(0);
    h.close(None);
    h.frames(1);
    h.task(|r, f, fc| r.perform_open(Some(id("2")), Some(TriggerId(2)), f, fc));
    h.frames(30);
    let events = h.events();
    let order: Vec<&LightboxEvent> = events
        .iter()
        .filter(|e| {
            matches!(
                e,
                LightboxEvent::ValueChange { .. }
                    | LightboxEvent::OpenChange(true)
                    | LightboxEvent::OpenChangeComplete(true)
            )
        })
        .collect();
    assert_eq!(
        order,
        vec![
            &value_change("2", 2, NavSource::Trigger),
            &LightboxEvent::OpenChange(true),
            &LightboxEvent::OpenChangeComplete(true)
        ]
    );
}

#[test]
fn mor_022_open_flight_starts_at_the_trigger_box() {
    let mut h = H::new(vt(), 1, &[0]);
    // FROM 200×150 at (100, 200), TO 800×600 at (0, 0) (vt-composited-morph.test.ts:27-28).
    let to = Rect::new(0.0, 0.0, 800.0, 600.0);
    h.item_measures[0].media = Some(to);
    h.item_measures[0].morph_target = Some(to);
    h.click(0);
    h.frame();
    // Chrome's capture frame: the old state is still on screen; the flight starts at the next frame.
    h.frame();
    let flight = h.view().morph.flight.expect("morph frame");
    assert_eq!(flight.clip, Rect::new(100.0, 200.0, 200.0, 150.0));
    let old = flight.old.unwrap();
    let new = flight.new.unwrap();
    assert_eq!(old.source, FlightSource::Trigger(TriggerId(0)));
    assert_eq!(new.source, FlightSource::Item(0));
    assert_eq!(old.rect, flight.clip);
    assert_eq!(new.rect, flight.clip);
    assert_eq!(new.opacity, 1.0, "MOR-033 hard cut: new opaque on open");
}

#[test]
fn sty_030_vt_tokens_follow_the_preset() {
    let h = H::new(
        RootConfig {
            view_transition: Some(MorphPreset::Spring),
            ..vt()
        },
        1,
        &[0],
    );
    let v = h.view();
    assert_eq!(v.vt_duration_ms, 450.0);
    assert_eq!(
        v.vt_easing,
        Easing::Bezier(CubicBezier::new(0.22, 1.0, 0.36, 1.0))
    );
    assert_eq!(H::new(vt(), 1, &[0]).view().vt_duration_ms, 360.0);
    assert_eq!(H::new(plain(), 1, &[0]).view().vt_duration_ms, 360.0);
}

#[test]
fn mor_060_spring_preset_is_published_during_the_morph() {
    let mut h = H::new(
        RootConfig {
            view_transition: Some(MorphPreset::Spring),
            ..vt()
        },
        1,
        &[0],
    );
    h.click(0);
    h.frame();
    // Chrome's capture frame: the old state is still on screen; the flight starts at the next frame.
    h.frame();
    assert_eq!(h.view().morph.preset, MorphPreset::Spring);
    h.frames(28);
    assert!(
        !h.events()
            .contains(&LightboxEvent::OpenChangeComplete(true)),
        "t = 448 < 450"
    );
    h.frame();
    assert!(
        h.events()
            .contains(&LightboxEvent::OpenChangeComplete(true))
    );
    assert_eq!(h.view().morph.phase, MorphPhase::None);
}

#[test]
fn opn_001_view_transition_false_reduced_motion_and_low_end_take_the_plain_path() {
    for case in 0..3 {
        let cfg = if case == 0 { plain() } else { vt() };
        let mut h = H::new(cfg, 3, &[0]);
        h.reduced_motion = case == 1;
        h.low_end = case == 2;
        h.click(0);
        let v = h.view();
        assert!(v.mounted && !v.preparing && v.open, "case {case}");
        assert!(has_event(&h.take(), &LightboxEvent::OpenChange(true)));
        h.frame();
        assert_eq!(h.view().morph.phase, MorphPhase::None);
    }
}

#[test]
fn cls_010_morph_close_order_lock_and_focus() {
    let mut h = H::new(vt(), 3, &[0, 1, 2]);
    h.open_settled(0);
    assert!(h.view().scroll_locked);
    h.close(Some(true));
    let outs = h.take();
    assert_eq!(
        outs.iter()
            .filter(|o| matches!(o, RootOut::Event(_)))
            .collect::<Vec<_>>(),
        vec![&RootOut::Event(LightboxEvent::BeforeClose)]
    );
    let v = h.view();
    assert_eq!(v.morph.phase, MorphPhase::Closing);
    assert!(v.mounted, "unmount happens inside the transition update");
    assert!(v.input_block.pointer);
    h.frame();
    assert!(
        h.view().mounted,
        "the capture frame still shows the open overlay"
    );
    h.frame();
    let outs = h.take();
    assert!(has_event(&outs, &LightboxEvent::OpenChange(false)));
    assert!(outs.contains(&RootOut::Unmounted));
    assert!(outs.contains(&RootOut::MorphStarted));
    let v = h.view();
    assert!(!v.mounted && !v.open);
    assert!(v.scroll_locked, "CLS-011: locked for the whole close morph");
    assert_eq!(v.morph.layer_opacity, 1.0);
    h.frames(22);
    assert!(h.events().is_empty());
    assert!(h.view().scroll_locked);
    h.frame();
    let outs = h.take();
    let tail: Vec<&RootOut> = outs
        .iter()
        .filter(|o| matches!(o, RootOut::Event(_) | RootOut::Effect(_)))
        .collect();
    // CLS-012: … → focus return → onOpenChangeComplete(false).
    assert_eq!(
        tail,
        vec![
            &focus_trigger(0, Some(true)),
            &RootOut::Event(LightboxEvent::OpenChangeComplete(false))
        ]
    );
    let v = h.view();
    assert!(!v.scroll_locked);
    assert_eq!(v.morph.phase, MorphPhase::None);
}

#[test]
fn cls_010_close_flight_runs_from_the_item_to_the_trigger() {
    let mut h = H::new(vt(), 3, &[0, 1, 2]);
    h.open_settled(1);
    h.close(None);
    h.frame();
    // Chrome's capture frame: the old state is still on screen; the flight starts at the next frame.
    h.frame();
    let flight = h.view().morph.flight.expect("close morph");
    assert_eq!(flight.clip, Rect::new(240.0, 60.0, 800.0, 600.0));
    assert_eq!(flight.old.unwrap().source, FlightSource::Item(1));
    let new = flight.new.unwrap();
    assert_eq!(new.source, FlightSource::Trigger(TriggerId(1)));
    assert_eq!(
        new.opacity, 0.0,
        "MOR-033 hard cut: new transparent on close"
    );
}

#[test]
fn cls_023_close_without_a_trigger_falls_back_to_root_crossfade() {
    let cfg = RootConfig {
        default_open: true,
        decode_max_wait_ms: 0.0,
        ..vt()
    };
    let mut h = H::new(cfg, 1, &[]);
    h.close(None);
    let v = h.view();
    assert_eq!(v.morph.phase, MorphPhase::Closing);
    assert!(v.morph.crossfade, "no trigger end → crossfade forced");
    h.frame();
    assert!(h.view().morph.flight.is_none());
    assert_eq!(h.view().morph.layer_opacity, 1.0);
}

fn crossfade_lightbox(mode: Option<Crossfade>) -> H {
    let cfg = RootConfig {
        decode_max_wait_ms: 0.0,
        ..vt()
    };
    let mut h = H::new(cfg, 1, &[0]);
    h.trigger_specs[0].crossfade = mode;
    h.set_triggers();
    h
}

#[test]
fn trg_030_crossfade_direction() {
    for (mode, open_xf, close_xf) in [
        (None, false, false),
        (Some(Crossfade::Close), false, true),
        (Some(Crossfade::Open), true, false),
        (Some(Crossfade::Both), true, true),
    ] {
        let mut h = crossfade_lightbox(mode);
        h.click(0);
        h.frame();
        assert_eq!(h.view().morph.phase, MorphPhase::Opening);
        assert_eq!(h.view().morph.crossfade, open_xf, "open {mode:?}");
        h.frames(30);
        h.close(None);
        assert_eq!(h.view().morph.phase, MorphPhase::Closing);
        assert_eq!(h.view().morph.crossfade, close_xf, "close {mode:?}");
    }
}

#[test]
fn trg_030_stand_in_trigger_always_crossfades_on_close() {
    let cfg = RootConfig {
        morph_to: MorphTo::Closest,
        ..vt()
    };
    let mut h = H::new(cfg, 3, &[0]);
    // Trigger 0 stands in for items "1" and "2" (a "+2" tile).
    h.trigger_specs[0].overflow = vec![id("1"), id("2")];
    h.set_triggers();
    h.open_settled(0);
    h.call(|r, f, _| r.set_active_index(2, NavSource::Button, f));
    h.close(None);
    assert!(h.view().morph.crossfade);
}

#[test]
fn opn_021_skips_the_decode_wait_when_await_image_decode_is_false() {
    let cfg = RootConfig {
        decode_max_wait_ms: 0.0,
        ..vt()
    };
    let mut h = H::new(cfg, 1, &[0]);
    h.item_measures[0].image = ImageState::Pending;
    h.click(0);
    h.frame();
    // Chrome's capture frame: the old state is still on screen; the flight starts at the next frame.
    h.frame();
    assert!(h.root.skip_fade(0));
    assert!(h.view().open);
}

#[test]
fn opn_021_awaits_the_destination_image_decode_by_default() {
    let mut h = H::new(vt(), 1, &[0]);
    h.item_measures[0].image = ImageState::Pending;
    let t0 = h.now;
    h.click(0);
    h.frames(2);
    assert!(!h.root.skip_fade(0));
    assert!(h.view().preparing && !h.view().open);
    assert_eq!(h.root.next_deadline(), Some(t0 + 200.0));
    h.item_measures[0].image = ImageState::Decoded;
    h.frame();
    // Chrome's capture frame: the old state is still on screen; the flight starts at the next frame.
    h.frame();
    assert!(h.root.skip_fade(0));
    assert!(h.events().contains(&LightboxEvent::OpenChange(true)));
}

#[test]
fn opn_021_bounds_the_wait_by_the_numeric_timeout() {
    let cfg = RootConfig {
        decode_max_wait_ms: 50.0,
        ..vt()
    };
    let mut h = H::new(cfg, 1, &[0]);
    h.item_measures[0].image = ImageState::Pending;
    let t0 = h.now;
    h.click(0);
    h.frame();
    assert!(!h.root.skip_fade(0));
    h.advance(t0 + 49.0 - h.now);
    assert!(
        !h.view().input_block.pointer,
        "still waiting before the cap"
    );
    h.advance(1.0);
    // The timeout bounded the wait; the transition is started and captures at the next frame.
    assert!(h.view().input_block.pointer);
    h.frame();
    // Chrome's capture frame: the old state is still on screen; the flight starts at the next frame.
    h.frame();
    assert!(h.root.skip_fade(0));
    assert!(h.view().open);
}

#[test]
fn opn_021_a_failed_destination_image_does_not_hold_the_open() {
    let mut h = H::new(vt(), 1, &[0]);
    h.item_measures[0].image = ImageState::Failed;
    h.click(0);
    h.frame();
    // Chrome's capture frame: the old state is still on screen; the flight starts at the next frame.
    h.frame();
    assert!(h.view().open);
}

#[test]
fn opn_024_zero_size_destination_falls_back_to_a_plain_crossfade() {
    let cfg = RootConfig {
        decode_max_wait_ms: 0.0,
        ..vt()
    };
    let mut h = H::new(cfg, 1, &[0]);
    h.item_measures[0].morph_target = Some(Rect::new(640.0, 360.0, 0.0, 0.0));
    h.click(0);
    h.frame();
    // Chrome's capture frame: the old state is still on screen; the flight starts at the next frame.
    h.frame();
    let v = h.view();
    assert_eq!(v.morph.phase, MorphPhase::Opening);
    assert!(v.morph.crossfade);
    assert!(v.morph.flight.is_none());
    assert!(h.root.skip_fade(0), "the item is still marked ready");
}

#[test]
fn opn_024_reserved_box_morphs_even_if_the_image_has_not_loaded() {
    let cfg = RootConfig {
        decode_max_wait_ms: 0.0,
        ..vt()
    };
    let mut h = H::new(cfg, 1, &[0]);
    h.item_measures[0].image = ImageState::Pending;
    h.click(0);
    h.frame();
    // Chrome's capture frame: the old state is still on screen; the flight starts at the next frame.
    h.frame();
    let v = h.view();
    assert!(!v.morph.crossfade);
    assert!(v.morph.flight.is_some());
}

// ── data-morph-target (TRG-020…023) ──────────────────────────────────────────────────────────

#[test]
fn trg_020_plain_open_fades_the_morph_target_over_200ms() {
    let mut h = H::new(plain(), 3, &[0, 1, 2]);
    assert!(!h.root.trigger_views()[0].morph_target);
    h.click(0);
    let t = &h.root.trigger_views()[0];
    assert!(t.morph_target);
    assert_eq!(t.opacity, 1.0);
    // A transition from a task starts at the first rendered frame (UI-006-arrow-right: opacity 1 on the
    // frame after the key, 0.57 one frame later).
    h.frames(6);
    let expected = 1.0 - crate::easing::ROOT_FADE.eval(80.0 / 200.0);
    assert!(close_to(h.root.trigger_views()[0].opacity, expected));
    assert!(close_to(h.view().trigger_opacity[0].1, expected));
    h.frames(8);
    assert_eq!(h.root.trigger_views()[0].opacity, 0.0);
}

#[test]
fn trg_023_navigation_moves_the_hidden_tile() {
    let mut h = H::new(plain(), 3, &[0, 1, 2]);
    h.open_settled(0);
    assert_eq!(h.root.trigger_views()[0].opacity, 0.0);
    h.call(|r, f, _| r.set_active_index(1, NavSource::Button, f));
    let views = h.root.trigger_views();
    assert!(!views[0].morph_target && views[1].morph_target);
    assert_eq!(views[0].opacity, 1.0, "TRG-022: snaps back");
    assert_eq!(views[1].opacity, 1.0, "starts fading out");
    h.frames(14);
    assert_eq!(h.root.trigger_views()[1].opacity, 0.0);
}

#[test]
fn trg_022_close_restores_the_trigger_instantly() {
    let mut h = H::new(plain(), 3, &[0]);
    h.open_settled(0);
    h.close(None);
    let t = &h.root.trigger_views()[0];
    assert!(!t.morph_target);
    assert_eq!(t.opacity, 1.0);
}

#[test]
fn trg_021_morph_reveal_hides_the_trigger_instantly() {
    let mut h = H::new(vt(), 3, &[0]);
    h.click(0);
    h.frame();
    // Chrome's capture frame: the old state is still on screen; the flight starts at the next frame.
    h.frame();
    let t = &h.root.trigger_views()[0];
    assert!(t.morph_target && t.popup_open && t.active);
    assert_eq!(t.opacity, 0.0);
}

#[test]
fn trg_002_morph_target_follows_morph_to_origin() {
    let cfg = RootConfig {
        morph_to: MorphTo::Origin,
        ..plain()
    };
    let mut h = H::new(cfg, 3, &[0, 1, 2]);
    h.open_settled(1);
    h.call(|r, f, _| r.set_active_index(2, NavSource::Button, f));
    let views = h.root.trigger_views();
    assert!(views[1].morph_target && !views[2].morph_target);
    assert!(views[2].active && !views[1].active);
    assert_eq!(h.root.close_target(), 1);
}

// ── scrollTriggerIntoView (L/lightbox.test.tsx:8218-8603) ───────────────────────────────────

fn on(moment: ScrollMoment, behavior: ScrollBehavior) -> ScrollOption {
    ScrollOption {
        moment,
        behavior: Some(behavior),
        block: None,
        inline: None,
        reveal: false,
    }
}

fn scrolls(outs: &[RootOut]) -> Vec<Point> {
    outs.iter()
        .filter_map(|o| match o {
            RootOut::Effect(Effect::ScrollPageTo { x, y }) => Some(Point::new(*x, *y)),
            _ => None,
        })
        .collect()
}

/// Every trigger reads as "not fully visible" (top -50, height 100) under a page scrolled to 500.
fn offscreen(h: &mut H) {
    for t in h.m.triggers.iter_mut() {
        let left = t.morph_rect.unwrap().left;
        t.morph_rect = Some(Rect::new(left, -50.0, 200.0, 100.0));
    }
}

#[test]
fn sti_003_on_change_scrolls_after_120ms_and_never_on_open() {
    let cfg = RootConfig {
        scroll_trigger_into_view: vec![on(ScrollMoment::OnChange, ScrollBehavior::Instant)],
        ..plain()
    };
    let mut h = H::new(cfg, 3, &[0, 1, 2]);
    offscreen(&mut h);
    h.click(0);
    h.frames(2);
    assert!(
        scrolls(&h.take()).is_empty(),
        "opening must NOT scroll the origin trigger"
    );
    h.task(|r, f, _| {
        r.set_active_index(1, NavSource::Button, f);
    });
    h.advance(119.0);
    assert!(scrolls(&h.take()).is_empty());
    h.advance(1.0);
    // nearest: a = -50 + 500 = 450 < A = 500 and |E| < |P| → align a with A.
    assert_eq!(scrolls(&h.take()), vec![Point::new(0.0, 450.0)]);
}

#[test]
fn sti_003_debounce_restarts_on_each_index_change() {
    let cfg = RootConfig {
        scroll_trigger_into_view: vec![on(ScrollMoment::OnChange, ScrollBehavior::Instant)],
        ..plain()
    };
    let mut h = H::new(cfg, 3, &[0, 1, 2]);
    offscreen(&mut h);
    h.open_settled(0);
    h.task(|r, f, _| {
        r.set_active_index(1, NavSource::Button, f);
    });
    h.advance(60.0);
    h.task(|r, f, _| {
        r.set_active_index(2, NavSource::Button, f);
    });
    h.advance(119.0);
    assert!(scrolls(&h.take()).is_empty());
    h.advance(1.0);
    assert_eq!(scrolls(&h.take()).len(), 1);
}

#[test]
fn sti_003_survives_a_config_rerender_during_the_debounce() {
    let cfg = RootConfig {
        scroll_trigger_into_view: vec![on(ScrollMoment::OnChange, ScrollBehavior::Instant)],
        ..plain()
    };
    let mut h = H::new(cfg.clone(), 3, &[0, 1, 2]);
    offscreen(&mut h);
    h.open_settled(0);
    h.task(|r, f, _| {
        r.set_active_index(1, NavSource::Button, f);
    });
    h.advance(10.0);
    h.set_cfg(cfg);
    h.advance(110.0);
    assert_eq!(scrolls(&h.take()), vec![Point::new(0.0, 450.0)]);
}

#[test]
fn sti_003_forwards_block_and_inline_alignment() {
    let cfg = RootConfig {
        scroll_trigger_into_view: vec![ScrollOption {
            moment: ScrollMoment::OnChange,
            behavior: Some(ScrollBehavior::Instant),
            block: Some(ScrollAlign::Center),
            inline: Some(ScrollAlign::Center),
            reveal: false,
        }],
        ..plain()
    };
    let mut h = H::new(cfg, 2, &[0, 1]);
    h.m.page_scroll_max = Point::new(5000.0, 5000.0);
    h.open_settled(0);
    h.task(|r, f, _| {
        r.set_active_index(1, NavSource::Button, f);
    });
    h.advance(120.0);
    // Trigger 1 at (310, 200, 200, 150): centre (410, 275) → scroll (410 − 640, 500 + 275 − 360).
    assert_eq!(scrolls(&h.take()), vec![Point::new(0.0, 415.0)]);
}

#[test]
fn sti_003_closest_scrolls_the_nearest_registered_trigger() {
    let cfg = RootConfig {
        morph_to: MorphTo::Closest,
        scroll_trigger_into_view: vec![on(ScrollMoment::OnChange, ScrollBehavior::Instant)],
        ..plain()
    };
    let mut h = H::new(cfg, 3, &[0, 1]);
    offscreen(&mut h);
    h.open_settled(0);
    h.task(|r, f, _| {
        r.set_active_index(1, NavSource::Button, f);
    });
    h.advance(120.0);
    assert_eq!(h.root.close_target(), 1);
    assert_eq!(scrolls(&h.take()), vec![Point::new(0.0, 450.0)]);
    h.task(|r, f, _| {
        r.set_active_index(2, NavSource::Button, f);
    });
    h.advance(120.0);
    // Index 2 has no trigger — closest registered trigger is 1.
    assert_eq!(h.root.close_target(), 1);
    assert_eq!(scrolls(&h.take()), vec![Point::new(0.0, 450.0)]);
}

#[test]
fn sti_002_on_open_complete_scrolls_once_the_morph_finishes() {
    let cfg = RootConfig {
        scroll_trigger_into_view: vec![on(ScrollMoment::OnOpenComplete, ScrollBehavior::Instant)],
        ..vt()
    };
    let mut h = H::new(cfg, 3, &[0, 1, 2]);
    offscreen(&mut h);
    h.click(1);
    h.frames(24);
    assert!(scrolls(&h.take()).is_empty(), "open in flight");
    h.frame();
    let outs = h.take();
    assert_eq!(scrolls(&outs), vec![Point::new(0.0, 450.0)]);
    // STI-004: before onOpenChangeComplete(true).
    let scroll_at = outs
        .iter()
        .position(|o| matches!(o, RootOut::Effect(Effect::ScrollPageTo { .. })))
        .unwrap();
    let complete_at = outs
        .iter()
        .position(|o| *o == RootOut::Event(LightboxEvent::OpenChangeComplete(true)))
        .unwrap();
    assert!(scroll_at < complete_at);
}

#[test]
fn sti_004_plain_close_scrolls_before_open_flips() {
    let cfg = RootConfig {
        scroll_trigger_into_view: vec![on(ScrollMoment::OnClose, ScrollBehavior::Instant)],
        ..plain()
    };
    let mut h = H::new(cfg, 3, &[0, 1, 2]);
    offscreen(&mut h);
    h.open_settled(2);
    h.close(None);
    let outs = h.take();
    let scroll_at = outs
        .iter()
        .position(|o| matches!(o, RootOut::Effect(Effect::ScrollPageTo { .. })))
        .unwrap();
    let change_at = outs
        .iter()
        .position(|o| *o == RootOut::Event(LightboxEvent::OpenChange(false)))
        .unwrap();
    assert!(scroll_at < change_at);
}

#[test]
fn sti_011_smooth_scroll_animates_with_the_chromium_curve() {
    let cfg = RootConfig {
        scroll_trigger_into_view: vec![on(ScrollMoment::OnChange, ScrollBehavior::Smooth)],
        ..plain()
    };
    let mut h = H::new(cfg, 3, &[0, 1, 2]);
    offscreen(&mut h);
    h.open_settled(0);
    h.task(|r, f, _| {
        r.set_active_index(1, NavSource::Button, f);
    });
    h.advance(120.0);
    h.take();
    // |Δ| = 50 → duration = min(√50, 42) / 60 s.
    let duration = 50f64.sqrt() / 60.0 * 1000.0;
    let mut last = Point::new(0.0, 500.0);
    for _ in 0..12 {
        h.frame();
        if let Some(p) = scrolls(&h.take()).last() {
            last = *p;
        }
    }
    assert_eq!(last, Point::new(0.0, 450.0));
    assert!(duration < 12.0 * FRAME_MS + 4.0);
}

// ── INT-003 interruption table ──────────────────────────────────────────────────────────────

#[test]
fn int_003_close_during_decode_wait_bails_the_open() {
    let mut h = H::new(vt(), 1, &[0]);
    h.item_measures[0].image = ImageState::Pending;
    h.click(0);
    h.frame();
    h.take();
    h.close(None);
    h.item_measures[0].image = ImageState::Decoded;
    h.frames(40);
    let outs = h.take();
    assert!(!has_event(&outs, &LightboxEvent::OpenChange(true)));
    assert!(!has_event(&outs, &LightboxEvent::OpenChangeComplete(true)));
    assert!(has_event(&outs, &LightboxEvent::OpenChange(false)));
    assert!(
        !h.view().mounted,
        "the prepared overlay is removed by the close"
    );
    assert!(!h.view().input_block.touch_pan, "both guard holds released");
}

#[test]
fn int_003_escape_during_open_morph_after_reveal() {
    let mut h = H::new(vt(), 3, &[0]);
    h.click(0);
    h.frames(6);
    h.take();
    h.close(Some(true));
    assert_eq!(h.view().morph.phase, MorphPhase::Closing);
    assert!(
        h.view().morph.flight.is_none(),
        "the open morph jumped to its end"
    );
    h.frames(30);
    let outs = h.take();
    assert!(!has_event(&outs, &LightboxEvent::OpenChangeComplete(true)));
    assert!(has_event(&outs, &LightboxEvent::OpenChangeComplete(false)));
    assert!(outs.contains(&focus_trigger(0, Some(true))));
    assert!(!h.view().scroll_locked);
}

#[test]
fn int_003_close_during_plain_open() {
    let mut h = H::new(plain(), 3, &[0]);
    h.click(0);
    h.close(None);
    h.frames(3);
    let outs = h.take();
    assert!(!has_event(&outs, &LightboxEvent::OpenChangeComplete(true)));
    assert!(has_event(&outs, &LightboxEvent::OpenChangeComplete(false)));
}

#[test]
fn int_003_open_during_morph_close_is_stale_for_the_close() {
    let mut h = H::new(vt(), 3, &[0]);
    h.open_settled(0);
    h.close(None);
    h.frames(3);
    h.take();
    h.task(|r, f, fc| r.perform_open(Some(id("0")), None, f, fc));
    assert!(
        h.view().mounted && h.view().preparing,
        "the new open re-prepares"
    );
    h.frames(40);
    let outs = h.take();
    assert!(!has_event(&outs, &LightboxEvent::OpenChangeComplete(false)));
    assert!(!outs.iter().any(|o| matches!(
        o,
        RootOut::Effect(Effect::Focus {
            target: FocusTarget::Trigger(_),
            ..
        })
    )));
    assert!(has_event(&outs, &LightboxEvent::OpenChangeComplete(true)));
    assert!(h.view().scroll_locked, "the lock is never released");
    assert!(h.view().open);
}

#[test]
fn int_003_open_during_plain_close_settle() {
    let cfg = RootConfig {
        default_open: true,
        ..plain()
    };
    let mut h = H::new(cfg, 1, &[0]);
    h.content_animating = true;
    h.close(None);
    assert!(h.view().mounted, "waits for the running Content animation");
    h.task(|r, f, fc| r.perform_open(None, None, f, fc));
    h.content_animating = false;
    h.frames(3);
    let outs = h.take();
    assert!(!has_event(&outs, &LightboxEvent::OpenChangeComplete(false)));
    assert!(has_event(&outs, &LightboxEvent::OpenChangeComplete(true)));
    assert!(h.view().mounted && h.view().scroll_locked);
}

#[test]
fn int_003_open_while_open_runs_a_full_new_open() {
    let mut h = H::new(vt(), 3, &[0, 1]);
    h.open_settled(0);
    h.click(1);
    assert_eq!(h.events(), vec![value_change("1", 1, NavSource::Trigger)]);
    assert!(h.view().preparing, "prepare hides the overlay");
    h.frame();
    // Chrome's capture frame: the old state is still on screen; the flight starts at the next frame.
    h.frame();
    assert!(h.events().contains(&LightboxEvent::OpenChange(true)));
    let flight = h.view().morph.flight.unwrap();
    assert_eq!(
        flight.old.unwrap().source,
        FlightSource::Trigger(TriggerId(1))
    );
}

#[test]
fn int_004_open_settle_is_released_at_close_start() {
    let mut h = H::new(vt(), 1, &[0]);
    h.click(0);
    h.frames(3);
    assert!(!h.view().open_settled);
    h.close(None);
    assert!(h.view().open_settled);
}

// ── CLS-021 reveal wait (LIF-024) ───────────────────────────────────────────────────────────

fn reveal_lightbox() -> H {
    let cfg = RootConfig {
        scroll_trigger_into_view: vec![ScrollOption {
            moment: ScrollMoment::OnClose,
            behavior: Some(ScrollBehavior::Instant),
            block: None,
            inline: None,
            reveal: true,
        }],
        ..vt()
    };
    let mut h = H::new(cfg, 2, &[0]);
    h.open_settled(0);
    // The close target's row is virtualised away.
    h.m.triggers[0].attached = false;
    h.set_triggers();
    h
}

#[test]
fn cls_021_reveal_wait_gives_up_after_8_frames_and_joins_repeat_closes() {
    let mut h = reveal_lightbox();
    h.close(None);
    h.close(None);
    assert!(h.events().is_empty(), "the close waits on reveal");
    assert!(h.view().open, "CLS-022: the viewer stays open");
    h.frames(7);
    assert!(h.events().is_empty());
    h.frame();
    // The close started at the 8th frame; its update callback (OpenChange(false)) runs after the capture frame.
    h.frame();
    let events = h.events();
    assert_eq!(
        events
            .iter()
            .filter(|e| **e == LightboxEvent::BeforeClose)
            .count(),
        1
    );
    assert!(events.contains(&LightboxEvent::OpenChange(false)));
}

#[test]
fn cls_021_reveal_wait_settles_after_two_stable_frames() {
    let mut h = reveal_lightbox();
    h.close(None);
    h.frames(2);
    h.m.triggers[0].attached = true;
    h.set_triggers();
    h.frames(2);
    assert!(h.events().is_empty());
    h.frame();
    assert!(h.events().contains(&LightboxEvent::BeforeClose));
    // The trigger is back: the close morphs onto it.
    assert!(!h.view().morph.crossfade);
}

#[test]
fn cls_022_open_aborts_a_pending_reveal_wait() {
    let mut h = reveal_lightbox();
    h.close(None);
    h.task(|r, f, fc| r.perform_open(Some(id("1")), None, f, fc));
    h.frames(12);
    assert!(!h.events().contains(&LightboxEvent::BeforeClose));
    assert!(h.view().open);
}

#[test]
fn lif_024_plain_path_closes_without_a_reveal_wait() {
    let mut h = reveal_lightbox();
    h.reduced_motion = true;
    h.close(None);
    assert!(h.events().contains(&LightboxEvent::BeforeClose));
}

// ── input guard (OPN-040/041) ───────────────────────────────────────────────────────────────

#[test]
fn opn_040_guard_spans_prepare_through_the_morph() {
    let mut h = H::new(vt(), 1, &[0]);
    h.click(0);
    let v = h.view();
    assert!(v.input_block.touch_pan && v.input_block.wheel && !v.input_block.pointer);
    h.frame();
    assert!(h.view().input_block.pointer);
    h.frames(24);
    let v = h.view();
    assert!(!v.input_block.touch_pan && !v.input_block.pointer);
    assert!(!h.root.input_guard().is_attached());
}
