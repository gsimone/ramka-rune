//! `LightboxCore`: the aggregate that owns every sub-machine by value and emulates the HTML event loop
//! (PLAN §3.2): timers → input dispatch → scroll steps → rAF callbacks (fixed order) → `ViewState`. Applies
//! cross-machine effects, routes `Action`s (`navigate` through the strip, UI-005), runs skin transitions
//! (§4.10).
//!
//! Owner: **I-CORE** (integrator). All times are lightbox-clock ms (`now = tx.clock() * 1000`). Fields private.
//!
//! # What replaces React and the DOM here
//!
//! - **Context and refs** (`useLightboxContext`, `activeZoomRef`, `navigationLockedRef`, …) are reads of the
//!   owning machines at the moment of the call: every recogniser gets a freshly built `*Ctx`.
//! - **Effects / layout effects** are the effect enums the machines return; they are applied synchronously,
//!   in the order the machines produced them, until no machine has output left ([`Core::pump`]). An index
//!   commit (`RootOut::IndexCommitted`) runs the Slides `activeIndex` layout effect (GES-110), the zoom slide
//!   reset of every engine (GES-130c) and detaches the old slide's gesture listeners (GES-130a).
//! - **Mount / unmount**: the Slides scroller + controller, the pull hook, the strip and the per-slide zoom
//!   engines live exactly as long as the parts the binding measures (`Measurements.slides`, `.strip`,
//!   `.items[].zoom_host`) and Content (`RootView.mounted`).
//! - **DOM propagation** is the [`Arbiter`] (`arbiter.rs`), which reaches the machines through
//!   [`ArbiterHost`], implemented here.
//! - **CSS** (skin Content/Backdrop opacity, PLAN §4.10) is run with [`Transition`] from the declared
//!   [`SkinTransitions`]; `data-open` is `RootView.open`, insertion is `RootView.mounted` flipping on.
//!
//! # Event loop (PLAN §3.2)
//!
//! - [`LightboxCore::input`] / [`LightboxCore::action`]: every pose player gets `set_frame_time(now)` first
//!   (ICR C-SESSION-1 option B: an animation an input creates is sampled at t = 0 by the frame that follows
//!   at the same clock), then the timers due at the event time fire, then the event is dispatched, then the
//!   task's microtasks run (`Root::flush_microtasks`).
//! - [`LightboxCore::frame`]: (a) Root timers; (b) scroll steps — the scroller advances and its
//!   `scroll` / `scrollend` events reach the Slides controller; (c) animation-frame callbacks in fixed order:
//!   Root (prepare/reveal/morph start, morph sampling, plain-path waits, focus return, reveal wait), zoom
//!   engines (recogniser timers, session rAF snap, pose finish), Slides (`process`, jump and refit passes),
//!   strip, pull (timers + snap-back), placeholders, skin transitions, zoom chrome; (d) `ViewState`.
//!
//! # Measurement contract (PLAN §9.8)
//!
//! Item rects arrive untranslated (`cx.layout`); [`Core::refresh_geometry`] adds the current track
//! translate so Root (morph endpoints), the zoom engines (focal maths) and hit-testing see rendered rects.

use std::collections::BTreeMap;

use crate::arbiter::{Arbiter, ArbiterHost, WrapperRect, hit_target};
use crate::css::{SkinTransitions, Transition, TransitionSpec};
use crate::input::{
    Action, Activation, Consumed, FocusTarget, HandleCall, HitTarget, Input, Key, KeyInput,
    MagnifyInput, PointerInput, PointerPhase, ScrollPhase, TouchInput, TouchPhase, WheelInput,
};
use crate::input_guard::WheelVerdict;
use crate::keyboard::{
    ContentKeyCtx, KeyAction, TablistKeyCtx, content_key_down, tablist_key_down,
};
use crate::media::{item_distance, item_visible};
use crate::placeholder::{Placeholder, PlaceholderEvent};
use crate::pull::{Pull, PullCtx, PullEffect};
use crate::root::{BeforeOpenResult, ItemSpec, Root, RootConfig, RootFacts, RootOut, TriggerSpec};
use crate::slides::controller::{SlidesController, SlidesCtx, SlidesEffect};
use crate::slides::scroller::{Claim, Scroller, ScrollerEvent, SnapSet};
use crate::slides_geometry::SlidesGeometry;
use crate::strip::{Strip, StripCtx, StripEffect};
use crate::timers::earliest_all;
use crate::types::{Dir, FrameClock, ImageState, Ms, NavSource, Point, Rect, ScrollProfile};
use crate::view::{
    ContentView, ControlsView, Effect, FrameOut, HapticPattern, ItemView, LightboxEvent,
    Measurements, MorphPhase, SkinView, SlidesView, StripView, ViewState,
};
use crate::zoom::engine::{EngineEvent, ZoomMeasure};
use crate::zoom::gestures::{GestureCtx, Propagation};
use crate::zoom::{ZoomEngine, ZoomProps};

/// Everything configurable on one lightbox (Root + Slides + Content + Zoom + Strip props).
#[derive(Clone, Debug, PartialEq)]
pub struct LightboxConfig {
    pub root: RootConfig,
    /// Zoom props applied to every slide's engine (per-slide overrides come from the pass registry).
    pub zoom: ZoomProps,
    /// Slides `preload` (default 1).
    pub preload: usize,
    /// Content `pullToClose` (default true).
    pub pull_to_close: bool,
    pub scroll_profile: ScrollProfile,
    /// ThumbnailStrip `scrubOnSelect` (default true).
    pub scrub_on_select: bool,
    /// A Stage part is mounted.
    pub has_stage: bool,
    pub skin: SkinTransitions,
}

impl Default for LightboxConfig {
    fn default() -> Self {
        LightboxConfig {
            root: RootConfig::default(),
            zoom: ZoomProps::default(),
            preload: 1,
            pull_to_close: true,
            // docs/DECISIONS.md: Chrome desktop is the reference engine.
            scroll_profile: ScrollProfile::Chromium,
            scrub_on_select: true,
            has_stage: false,
            skin: SkinTransitions::default(),
        }
    }
}

/// Platform facts (binding: `cx.is_reduced_motion()`, low-end probe, Safari gesture events).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Environment {
    pub reduced_motion: bool,
    pub low_end: bool,
    pub has_gesture_events: bool,
}

/// Content + Backdrop skin opacities (PLAN §4.10; `D/lightbox-demo/open-close.css`, `pull-progress.css`).
#[derive(Clone, Debug)]
struct Skin {
    /// Content/Backdrop are in the tree (`RootView.mounted`).
    mounted: bool,
    content: Transition,
    backdrop: Transition,
    /// A plain close requested by the lightbox itself is in flight: the Root sampled Content's animations
    /// synchronously, before the closed state committed, so the exit transition the close starts is not
    /// one it waits for, and a sampled open fade it replaces counts as settled (CLS-003, ICR C-ROOT-6).
    internal_close: bool,
    /// The mount fades wait for the frame that starts the plain open's transitions (`Root::transitions_held`).
    held: bool,
}

/// One mounted Item's placeholder bookkeeping (PLH-001…011).
#[derive(Clone, Debug)]
struct ItemPlaceholder {
    machine: Placeholder,
    image: ImageState,
}

/// The machines and state behind [`LightboxCore`] (everything but the arbiter, which dispatches into it).
#[derive(Clone, Debug)]
struct Core {
    cfg: LightboxConfig,
    env: Environment,
    root: Root,
    /// Slides scrollport (`Lightbox.Slides` mounted ⇔ `Some`).
    slides: Option<(SlidesController, Scroller)>,
    /// Index commits the Slides layout effect has not seen yet (it needs a measured geometry, ICR C-SLIDES-1).
    index_commit_pending: bool,
    /// A scroll-derived index waiting for its React commit (the task after the frame that derived it,
    /// [`Root::commit_scroll_index`]).
    scroll_index: Option<usize>,
    /// One engine per mounted `Lightbox.Zoom` (by slide index).
    engines: BTreeMap<usize, ZoomEngine>,
    /// The mounted `Lightbox.Zoom` parts: index → the part's own props (`None` = `LightboxConfig.zoom`).
    zoom_parts: BTreeMap<usize, Option<ZoomProps>>,
    /// Engines whose image detection (`detect()`) runs at the next measure (mount, image load).
    detect_pending: Vec<usize>,
    /// Slide whose recogniser is attached (GES-130a); detached when the active index moves.
    attached_zoom: Option<usize>,
    /// Pull hook (`pullToClose && mounted`).
    pull: Pull,
    /// Last item the pull transform was applied to (kept through the dismiss handoff, GES-808).
    pull_item: Option<usize>,
    strip: Option<Strip>,
    placeholders: BTreeMap<usize, ItemPlaceholder>,
    skin: Skin,
    /// `data-zoomed` / `--lightbox-zoom-progress` on Content (GES-752, written from `ChromeOut`).
    chrome_zoomed: bool,
    chrome_progress: Option<f64>,
    /// `(core frame count, zoom in / zoom out disabled)` published before a Zoom in / Zoom out activation: the
    /// buttons' disabled state of a discrete step lands a frame after the step's first frame (AT-F09 on
    /// ramka.dev: the zoom animation is at p = 0 in the first frame after the activation, `disabled` in the next,
    /// the focus fix-up one later).
    controls_hold: Option<(u64, bool, bool)>,
    /// `GestureCtx::touch_double_tap_delay_frames` (0 unless the host emulates ramka.dev's main thread).
    touch_double_tap_delay_frames: u64,
    items: Vec<ItemSpec>,
    triggers: Vec<TriggerSpec>,
    /// Measurements as the binding sent them.
    raw: Measurements,
    /// Rendered measurements (track translate applied to item rects).
    m: Measurements,
    frame: u64,
    now: Ms,
    /// `set_config` is running (an external `open` change is not an internal close, ICR C-ROOT-6).
    in_set_config: bool,
    effects: Vec<Effect>,
    events: Vec<LightboxEvent>,
    view: ViewState,
    structural_key: Option<StructuralKey>,
}

/// Whatever the binding's element structure reads (FrameOut::structural).
#[derive(Clone, Debug, PartialEq)]
struct StructuralKey {
    mounted: bool,
    preparing: bool,
    open: bool,
    active_index: usize,
    item_count: usize,
    items: Vec<(bool, bool, bool, bool, bool)>,
    triggers: Vec<(bool, bool, bool)>,
    controls: ControlsView,
    caption: Option<std::rc::Rc<str>>,
    captions_registered: bool,
    strip_positioned: bool,
    morph_phase: MorphPhase,
    zoomed: bool,
}

#[derive(Clone, Debug)]
pub struct LightboxCore {
    arbiter: Arbiter,
    core: Core,
    js_touch: JsTouchDispatch,
}

/// ramka.dev's touch dispatch during a pull (emulated when the host enables it): ramka's blocking touch
/// listeners make Chrome hand the page its next touch input only after the previous one was handled, so a
/// stream reaches it in pairs every other frame. Every recorded pull (UI-700-pull-release-100/-reverse-midflight,
/// GES-V6-pull-90/-110-narrow/-flick-30-narrow) updates the item in the first three frames that show the pull,
/// then in every other frame while the finger moves; a release right behind a move waits for the next such
/// frame (UI-700-pull-release-100), one after a still finger shows at once (GES-V6-pull-90). Touch input that
/// would show in the frame right after a dispatch is held and applied at the start of the next frame (moves
/// with their own times; a lift at its dispatch time: the snap-back starts there).
/// How far past the vsync of the frame before the one that shows them a pull's paired touch dispatch still
/// takes moves (ms). Probes `recordings/probes/UI-700-pull-release-100.{0,1,2}` (`pt` = handler entry): the
/// first handler of each pair runs 6.0–7.4 ms after that vsync. The references bound the cut-off (rAF times
/// rounded to 0.1 ms): moves 5.4 ms (UI-700-pull-release-100, 128 ms) and 5.9 ms (GES-V6-pull-90, 136 ms)
/// past the vsync are carried, one 6.0 ms past is not (GES-V6-pull-90, 336 ms).
pub const JS_TOUCH_DISPATCH_MS: Ms = 5.95;

#[derive(Clone, Debug, Default)]
struct JsTouchDispatch {
    enabled: bool,
    /// Core frame number of the first frame that showed the pull.
    engaged: Option<u64>,
    /// The frame the last dispatched touch input showed in.
    last: Option<u64>,
    held: Vec<Input>,
}

fn is_touch_input(ev: &Input) -> bool {
    match ev {
        Input::Touch(_) => true,
        Input::Pointer(p) => p.kind == crate::types::PointerKind::Touch,
        _ => false,
    }
}

impl LightboxCore {
    pub fn new(cfg: LightboxConfig) -> Self {
        let root = Root::new(cfg.root.clone());
        let mut core = Core {
            env: Environment::default(),
            root,
            slides: None,
            index_commit_pending: false,
            scroll_index: None,
            engines: BTreeMap::new(),
            zoom_parts: BTreeMap::new(),
            detect_pending: Vec::new(),
            attached_zoom: None,
            pull: Pull::new(),
            pull_item: None,
            strip: None,
            placeholders: BTreeMap::new(),
            skin: Skin {
                mounted: false,
                content: Transition::new(0.0),
                backdrop: Transition::new(0.0),
                internal_close: false,
                held: false,
            },
            chrome_zoomed: false,
            chrome_progress: None,
            controls_hold: None,
            touch_double_tap_delay_frames: 0,
            items: Vec::new(),
            triggers: Vec::new(),
            raw: Measurements::default(),
            m: Measurements::default(),
            frame: 0,
            now: 0.0,
            in_set_config: false,
            effects: Vec::new(),
            events: Vec::new(),
            view: ViewState::default(),
            structural_key: None,
            cfg,
        };
        core.pump();
        core.build_view();
        LightboxCore {
            arbiter: Arbiter::new(),
            js_touch: JsTouchDispatch::default(),
            core,
        }
    }
    pub fn config(&self) -> &LightboxConfig {
        &self.core.cfg
    }
    pub fn set_config(&mut self, cfg: LightboxConfig, now: Ms) {
        self.core.advance(now);
        self.core.set_config(cfg);
        self.core.build_view();
    }
    pub fn set_environment(&mut self, env: Environment) {
        self.core.env = env;
    }
    /// The Item parts registered this build pass (only those mounted inside Content, ICR C-ROOT-2).
    pub fn set_items(&mut self, items: &[ItemSpec]) {
        self.core.items = items.to_vec();
        self.core.with_root(|root, f, _| root.set_items(items, f));
        self.core.with_root(|root, f, _| root.flush_microtasks(f));
        self.core.pump();
        self.core.build_view();
    }
    /// The mounted Zoom parts and their props (GES-750: each `Lightbox.Zoom` owns `minZoom`, `maxZoom`,
    /// `zoomStep`, `scrollToZoom`, `wheelSensitivity`, `keyboardPanDistance`, `doubleClickDelay`; a part
    /// without props takes `LightboxConfig.zoom`). Engines of changed slides take the new props at once.
    pub fn set_zoom_parts(&mut self, parts: &[(usize, Option<ZoomProps>)]) {
        let next: BTreeMap<usize, Option<ZoomProps>> = parts.iter().copied().collect();
        if next == self.core.zoom_parts {
            return;
        }
        self.core.zoom_parts = next;
        let core = &mut self.core;
        for (index, engine) in core.engines.iter_mut() {
            let props = core
                .zoom_parts
                .get(index)
                .copied()
                .flatten()
                .unwrap_or(core.cfg.zoom);
            if engine.props() != props {
                engine.set_props(props);
            }
        }
        self.core.build_view();
    }

    pub fn set_triggers(&mut self, t: &[TriggerSpec]) {
        self.core.triggers = t.to_vec();
        self.core.with_root(|root, f, _| root.set_triggers(t, f));
        self.core.pump();
        self.core.build_view();
    }
    pub fn measure(&mut self, m: Measurements, now: Ms) {
        self.core.advance(now);
        self.core.measure(m);
        if self.core.raw.content.is_none() {
            self.arbiter.reset();
        }
        self.core.build_view();
    }
    pub fn hit_target(&self, p: Point) -> HitTarget {
        let wrappers = self.core.wrapper_rects();
        hit_target(&self.core.m, &wrappers, self.core.cfg.has_stage, p)
    }
    /// Emulate ramka.dev's every-other-frame touch dispatch during a pull ([`JsTouchDispatch`]).
    pub fn set_pull_touch_cadence(&mut self, on: bool) {
        self.js_touch.enabled = on;
    }

    /// Touch input the page has not handled yet (held for the pull's next paired dispatch): Chrome has not
    /// acked it, so a CDP `Input.dispatchTouchEvent` sender (ramka's e2e `touchDrag`) is still awaiting it.
    pub fn touch_input_pending(&self) -> bool {
        !self.js_touch.held.is_empty()
    }

    /// How far past the last frame's time (ms) touch input still reaches the next frame's dispatch: during a
    /// pull's every-other-frame phase ramka.dev handles each pair of touch events
    /// [`JS_TOUCH_DISPATCH_MS`] after the vsync of the frame before the one that shows them, so it carries the
    /// moves up to then; 0 otherwise (the input waits for the frame after the one its time reaches).
    pub fn touch_dispatch_window(&self) -> Ms {
        let paired = self.js_touch.enabled
            && self
                .js_touch
                .engaged
                .is_some_and(|e| self.core.frame + 1 >= e + 3);
        if paired { JS_TOUCH_DISPATCH_MS } else { 0.0 }
    }

    /// Fires timers with `due <= t` first (PLAN §3.2 step 1), then dispatches synchronously.
    pub fn input(&mut self, ev: Input, now: Ms) -> Consumed {
        if self.js_touch.enabled
            && is_touch_input(&ev)
            && let Some(e) = self.js_touch.engaged
        {
            // The frame this input would first show in.
            let next = self.core.frame + 1;
            let in_flight = self.js_touch.last == Some(self.core.frame);
            if !self.js_touch.held.is_empty() || (next >= e + 3 && in_flight) {
                self.js_touch.held.push(ev);
                return Consumed {
                    prevent_default: true,
                    stop_propagation: false,
                };
            }
        }
        if is_touch_input(&ev) {
            self.js_touch.last = Some(self.core.frame + 1);
        }
        self.input_now(ev, now)
    }

    fn input_now(&mut self, ev: Input, now: Ms) -> Consumed {
        let core = &mut self.core;
        core.advance(now);
        let t = input_time(&ev).unwrap_or(now);
        core.begin_task(now, t);
        let prop = match &ev {
            Input::Pointer(_) | Input::Touch(_) | Input::Wheel(_) | Input::Magnify(_) => {
                self.arbiter.dispatch(&ev, core)
            }
            Input::KeyDown(k) => core.key_down(k, t),
            Input::KeyUp(k) => {
                if k.key == Key::Control {
                    core.for_each_gestures(|g| g.physical_ctrl(false));
                }
                Propagation::default()
            }
            Input::WindowBlur => {
                core.for_each_gestures(|g| g.window_blur());
                Propagation::default()
            }
            Input::FocusChanged(target) => {
                // UI-205: focus stranded on nothing while open → back to Content after the task.
                if crate::focus::should_reclaim_stranded_focus(core.root.view().open, *target) {
                    core.effects.push(Effect::Focus {
                        target: FocusTarget::Content,
                        visible: None,
                    });
                }
                Propagation::default()
            }
        };
        core.end_task();
        if !core.root.view().mounted {
            // Content's listeners and captures go with it.
            self.arbiter.reset();
        }
        core.build_view();
        Consumed {
            prevent_default: prop.prevent_default,
            stop_propagation: prop.stop,
        }
    }
    /// Emulate ramka.dev's open latency: frames from the capture frame to the first animated frame for a mouse /
    /// keyboard and a touch activation (`Root::set_open_start_frames`).
    pub fn set_open_start_frames(&mut self, mouse: u64, touch: u64) {
        self.core.root.set_open_start_frames(mouse, touch);
    }
    /// Emulate ramka.dev's late plain-open frame ([`Root::set_plain_open_start_frames`]).
    pub fn set_plain_open_start_frames(&mut self, frames: u64) {
        self.core.root.set_plain_open_start_frames(frames);
    }
    /// Emulate ramka.dev's touch double tap: its zoom starts `frames` after the frame its touchend reaches.
    pub fn set_touch_double_tap_delay_frames(&mut self, frames: u64) {
        self.core.touch_double_tap_delay_frames = frames;
    }
    /// The pointer of the next trigger activation was a touch (the open morph's start, `Root`).
    pub fn set_activation_touch(&mut self, touch: bool) {
        self.core.root.set_activation_touch(touch);
    }
    pub fn action(&mut self, a: Action, now: Ms) {
        let core = &mut self.core;
        core.advance(now);
        core.begin_task(now, now);
        core.action(a, now);
        core.end_task();
        if !core.root.view().mounted {
            self.arbiter.reset();
        }
        core.build_view();
    }

    /// Dispatch several `Action`s inside **one task** (the reference's `handle.close(); handle.open()`
    /// in a single React event). Microtasks queued by them (`Promise.allSettled([]).then`) run once at
    /// the end, as they do at the end of a browser task (INT-003 row 6).
    pub fn actions(&mut self, actions: &[Action], now: Ms) {
        let core = &mut self.core;
        core.advance(now);
        core.begin_task(now, now);
        for action in actions {
            core.action(action.clone(), now);
        }
        core.end_task();
        if !core.root.view().mounted {
            self.arbiter.reset();
        }
        core.build_view();
    }

    /// `onBeforeOpen` resolved or threw while the prepared overlay waited (OPN-022).
    pub fn resolve_before_open(&mut self, result: BeforeOpenResult, now: Ms) {
        let core = &mut self.core;
        core.advance(now);
        core.begin_task(now, now);
        core.with_root(|root, f, _| root.resolve_before_open(result, f));
        core.end_task();
        if !core.root.view().mounted {
            self.arbiter.reset();
        }
        core.build_view();
    }
    pub fn frame(&mut self, now: Ms) -> FrameOut {
        // Held input is dispatched two frames after the last dispatch showed (one frame skipped).
        if !self.js_touch.held.is_empty()
            && self
                .js_touch
                .last
                .is_none_or(|l| self.core.frame + 1 >= l + 2)
        {
            self.js_touch.last = Some(self.core.frame + 1);
            for mut ev in std::mem::take(&mut self.js_touch.held) {
                match &mut ev {
                    Input::Pointer(p)
                        if matches!(p.phase, PointerPhase::Up | PointerPhase::Cancel) =>
                    {
                        p.t = p.t.max(now);
                    }
                    Input::Touch(t) if matches!(t.phase, TouchPhase::End | TouchPhase::Cancel) => {
                        t.t = t.t.max(now);
                    }
                    _ => {}
                }
                self.input_now(ev, now);
            }
        }
        let core = &mut self.core;
        core.advance(now);
        let mut out = core.frame(now);
        if self.js_touch.enabled {
            if core.pull.view().pulling {
                // The pull engages in this frame's input; its first visible frame is the next one.
                self.js_touch.engaged.get_or_insert(core.frame + 1);
            } else if self.js_touch.held.is_empty() {
                self.js_touch.engaged = None;
            }
            if !self.js_touch.held.is_empty() {
                out.animating = true;
            }
        }
        if !core.root.view().mounted {
            self.arbiter.reset();
        }
        out
    }
    /// See [`Root::focus_returned_in_raf`].
    pub fn focus_returned_in_raf(&self) -> bool {
        self.core.root.focus_returned_in_raf()
    }

    pub fn view(&self) -> &ViewState {
        &self.core.view
    }
    pub fn take_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.core.effects)
    }
    pub fn take_events(&mut self) -> Vec<LightboxEvent> {
        std::mem::take(&mut self.core.events)
    }
}

/// The event timestamp of an input (PLAN §3.2: timers due at or before it fire first).
fn input_time(ev: &Input) -> Option<Ms> {
    match ev {
        Input::Pointer(p) => Some(p.t),
        Input::Touch(t) => Some(t.t),
        Input::Wheel(w) => Some(w.t),
        Input::Magnify(m) => Some(m.t),
        Input::KeyDown(k) | Input::KeyUp(k) => Some(k.t),
        Input::WindowBlur | Input::FocusChanged(_) => None,
    }
}

/// `slideInlinePosition` → physical track translate (`−p` LTR, `+p` RTL, GES-103).
fn track_translate(p: f64, dir: Dir) -> f64 {
    match dir {
        Dir::Ltr => -p,
        Dir::Rtl => p,
    }
}

fn shift_x(r: Option<Rect>, dx: f64) -> Option<Rect> {
    r.map(|r| Rect::new(r.left + dx, r.top, r.width, r.height))
}

impl Core {
    // ── clock / tasks ───────────────────────────────────────────────────────────────────────────

    fn advance(&mut self, now: Ms) {
        if now > self.now {
            self.now = now;
        }
    }

    fn fc(&self) -> FrameClock {
        FrameClock {
            frame: self.frame,
            now: self.now,
        }
    }

    fn dir(&self) -> Dir {
        self.cfg.root.dir.unwrap_or_default()
    }

    /// Start of a task at event time `t` (frame clock `now`): pose players sample at `now` (ICR C-SESSION-1),
    /// then the timers due at `t` fire (PLAN §3.2 step 1).
    fn begin_task(&mut self, now: Ms, t: Ms) {
        for engine in self.engines.values_mut() {
            engine.session_mut().controller_mut().set_frame_time(now);
        }
        let fc = FrameClock {
            frame: self.frame,
            now: t,
        };
        self.with_root(|root, f, _| {
            root.set_clock(fc);
            root.on_timers(t, f);
        });
        self.commit_scroll_index();
        // The Slides 140 ms watchdog is a `setTimeout` too.
        if self
            .slides
            .as_ref()
            .and_then(|(c, _)| c.next_deadline())
            .is_some_and(|due| due <= t)
        {
            let ctx = self.slides_ctx();
            if let Some((controller, scroller)) = self.slides.as_mut() {
                let p = scroller.position();
                let effects = controller.on_frame(fc, &ctx, p);
                self.apply_slides_effects(effects);
            }
        }
        self.pump();
    }

    /// End of a task: the microtasks it queued (`Promise.allSettled([]).then`), then everything they caused.
    fn end_task(&mut self) {
        self.with_root(|root, f, _| root.flush_microtasks(f));
        self.pump();
    }

    /// Call into Root with fresh facts.
    fn with_root<R>(&mut self, op: impl FnOnce(&mut Root, &RootFacts, FrameClock) -> R) -> R {
        let content_animating = self.content_animating();
        let nav_locked = self.nav_locked();
        let fc = self.fc();
        let active_visual = self.item_visual(self.root.active_index());
        let f = RootFacts {
            m: &self.m,
            reduced_motion: self.env.reduced_motion,
            low_end: self.env.low_end,
            content_animating,
            nav_locked,
            active_visual,
        };
        op(&mut self.root, &f, fc)
    }

    // ── facts ──────────────────────────────────────────────────────────────────────────────────

    fn nav_locked(&self) -> bool {
        self.slides.as_ref().is_some_and(|(c, _)| c.locked())
    }

    /// "Animations running on the Content element" (OPN-011, CLS-002/003, EXT-001; ICR C-ROOT-6).
    fn content_animating(&self) -> bool {
        self.skin.mounted && !self.skin.internal_close && self.skin.content.is_running(self.now)
    }

    fn active(&self) -> usize {
        self.root.view().active_index
    }

    /// Slide `index`'s Zoom props: its part's own, else `LightboxConfig.zoom` (GES-750).
    fn zoom_props_of(&self, index: usize) -> ZoomProps {
        self.zoom_parts
            .get(&index)
            .copied()
            .flatten()
            .unwrap_or(self.cfg.zoom)
    }

    fn active_engine(&self) -> Option<&ZoomEngine> {
        self.engines.get(&self.active())
    }

    /// `activeZoomRef.current?.getZoom() ?? 1` (live during a settle, target during a discrete tween).
    fn active_zoom(&self) -> f64 {
        self.active_engine().map_or(1.0, |e| e.session().get_zoom())
    }

    fn slides_ctx(&self) -> SlidesCtx {
        let rv = self.root.view();
        SlidesCtx {
            active_index: rv.active_index,
            item_count: rv.item_count,
            active_zoom: self.active_zoom(),
            dir: rv.dir,
            loop_: self.cfg.root.loop_,
        }
    }

    fn pull_ctx(&self) -> PullCtx {
        let active = self.active();
        let zooming = self.zooming();
        PullCtx {
            enabled: self.cfg.pull_to_close && self.root.view().mounted,
            zoom: self.active_zoom(),
            zooming,
            locked: self.nav_locked(),
            has_stage: self.cfg.has_stage,
            // `destinationMorphElementRef ?? activeItemRef` — the active Item element once mounted.
            drag_target: self
                .raw
                .items
                .iter()
                .any(|item| item.index == active)
                .then_some(active),
            reduced_motion: self.env.reduced_motion,
        }
    }

    /// `data-zooming` on Content (GES-600): the active recogniser's flag.
    fn zooming(&self) -> bool {
        self.active_engine().is_some_and(|e| e.gestures().zooming())
    }

    fn gesture_ctx(&self, index: usize) -> Option<GestureCtx> {
        let engine = self.engines.get(&index)?;
        let props = engine.props();
        let pv = self.pull.view();
        Some(GestureCtx {
            locked: self.nav_locked(),
            pulling: pv.pulling,
            pull_active: pv.dismissing,
            host_rect: self.rendered_host(index).unwrap_or_default(),
            zoom_step: props.zoom_step,
            double_click_delay: props.double_click_delay,
            scroll_to_zoom: props.scroll_to_zoom,
            wheel_sensitivity: props.wheel_sensitivity,
            has_gesture_events: self.env.has_gesture_events,
            touch_double_tap_delay_frames: self.touch_double_tap_delay_frames,
            deps: engine.deps(),
        })
    }

    /// Run `op` on the mounted strip with a fresh [`StripCtx`].
    fn with_strip<R>(
        &mut self,
        t: Ms,
        op: impl FnOnce(&mut Strip, &StripCtx, FrameClock) -> R,
    ) -> Option<R> {
        let rv = self.root.view();
        let locked = self.nav_locked();
        let empty = SlidesGeometry::default();
        let (geometry, p) = match &self.slides {
            Some((controller, scroller)) => (controller.geometry(), scroller.position()),
            None => (&empty, 0.0),
        };
        let ctx = StripCtx {
            locked,
            reduced_motion: self.env.reduced_motion,
            dir: rv.dir,
            active_index: rv.active_index,
            slides_inline: p,
            slides_geometry: geometry,
            zoomed: self.chrome_zoomed,
        };
        let fc = FrameClock {
            frame: self.frame,
            now: t,
        };
        let strip = self.strip.as_mut()?;
        Some(op(strip, &ctx, fc))
    }

    fn for_each_gestures(&mut self, mut f: impl FnMut(&mut crate::zoom::ZoomGestures)) {
        for engine in self.engines.values_mut() {
            f(engine.split().0);
        }
    }

    // ── geometry ───────────────────────────────────────────────────────────────────────────────

    fn track_x(&self) -> f64 {
        let p = self.slides.as_ref().map_or(0.0, |(_, s)| s.position());
        track_translate(p, self.dir())
    }

    /// Rendered measurements: item rects shifted by the current track translate (PLAN §9.8).
    fn refresh_geometry(&mut self) {
        let dx = self.track_x();
        let mut m = self.raw.clone();
        for item in &mut m.items {
            item.zoom_host = shift_x(item.zoom_host, dx);
            item.media = shift_x(item.media, dx);
            item.morph_target = shift_x(item.morph_target, dx);
        }
        self.m = m;
        let detect = std::mem::take(&mut self.detect_pending);
        let viewport = if self.cfg.has_stage {
            self.m.stage.or(self.m.content)
        } else {
            self.m.content
        }
        .unwrap_or_default();
        for item in &self.m.items {
            if let (Some(host), Some(engine)) = (item.zoom_host, self.engines.get_mut(&item.index))
            {
                engine.measure(&ZoomMeasure {
                    host,
                    viewport,
                    content: item.media.map(|r| r.size()).unwrap_or_default(),
                    image_natural: item.image_natural,
                    image_changed: detect.contains(&item.index),
                });
            }
        }
    }

    /// Item `index`'s morph element as painted: the track-shifted rect, scaled and offset by the zoom wrapper
    /// (`scale(z) translate(o)` about the host centre) and moved by the pull (`translate(x, y) scale(s)` about
    /// the element's centre: the pull's drag target is the morph element). `None` when untransformed.
    fn item_visual(&self, index: usize) -> Option<Rect> {
        let item = self.m.items.iter().find(|it| it.index == index)?;
        let mut r = item.morph_target?;
        let mut moved = false;
        if let (Some(host), Some(engine)) = (item.zoom_host, self.engines.get(&index)) {
            let z = engine.view().visual;
            if z.zoom != 1.0 || z.offset_x != 0.0 || z.offset_y != 0.0 {
                let (cx, cy) = (host.left + host.width / 2.0, host.top + host.height / 2.0);
                r = Rect::new(
                    cx + z.zoom * (r.left - cx) + z.zoom * z.offset_x,
                    cy + z.zoom * (r.top - cy) + z.zoom * z.offset_y,
                    r.width * z.zoom,
                    r.height * z.zoom,
                );
                moved = true;
            }
        }
        if let (Some(t), Some(i)) = (self.pull.view().transform, self.pull_item)
            && i == index
            && !self.cfg.has_stage
        {
            let (cx, cy) = (r.left + r.width / 2.0, r.top + r.height / 2.0);
            r = Rect::new(
                cx + t.scale * (r.left - cx) + t.x,
                cy + t.scale * (r.top - cy) + t.y,
                r.width * t.scale,
                r.height * t.scale,
            );
            moved = true;
        }
        moved.then_some(r)
    }

    fn rendered_host(&self, index: usize) -> Option<Rect> {
        self.m
            .items
            .iter()
            .find(|item| item.index == index)
            .and_then(|item| item.zoom_host)
    }

    fn wrapper_rects(&self) -> Vec<WrapperRect> {
        self.engines
            .iter()
            .filter_map(|(index, engine)| {
                let host = self.rendered_host(*index)?;
                let pose = engine.view().visual;
                Some(WrapperRect::from_pose(
                    *index,
                    host,
                    pose.zoom,
                    pose.offset_x,
                    pose.offset_y,
                ))
            })
            .collect()
    }

    // ── config / measurement ───────────────────────────────────────────────────────────────────

    fn set_config(&mut self, cfg: LightboxConfig) {
        let prev = std::mem::replace(&mut self.cfg, cfg);
        if prev.zoom != self.cfg.zoom {
            let props = self.cfg.zoom;
            for (index, engine) in self.engines.iter_mut() {
                if self.zoom_parts.get(index).copied().flatten().is_none() {
                    engine.set_props(props);
                }
            }
        }
        if prev.scrub_on_select != self.cfg.scrub_on_select
            && let Some(strip) = self.strip.as_mut()
        {
            strip.set_scrub_on_select(self.cfg.scrub_on_select);
        }
        if prev.pull_to_close && !self.cfg.pull_to_close {
            // The pull hook unmounts with its effect cleanup.
            self.pull.reset();
            self.apply_pull_effects();
            self.pull = Pull::new();
        }
        let dir = self.dir();
        let profile = self.cfg.scroll_profile;
        if let Some((controller, scroller)) = self.slides.as_mut() {
            if prev.scroll_profile != profile {
                // A new engine profile is a new scroll container behaviour: keep the position.
                let p = scroller.position();
                let mut fresh = Scroller::new(profile, dir);
                fresh.set_wheel_latency(true);
                fresh.set_snaps(snap_set(controller, &self.raw));
                fresh.jump_to(p);
                *scroller = fresh;
            } else {
                scroller.set_dir(dir);
            }
        }
        let root_cfg = self.cfg.root.clone();
        self.in_set_config = true;
        self.with_root(|root, f, fc| root.set_config(root_cfg, f, fc));
        self.pump();
        self.in_set_config = false;
    }

    fn measure(&mut self, m: Measurements) {
        let fc = self.fc();
        self.raw = m;
        // Slides mount / unmount: the scroller and controller are the component's state.
        match (&self.raw.slides, self.slides.is_some()) {
            (Some(_), false) => {
                let mut scroller = Scroller::new(self.cfg.scroll_profile, self.dir());
                // Chrome's wheel → scroll latency (ramka's non-passive wheel listener, LIVE-MEASUREMENTS §1.7).
                scroller.set_wheel_latency(true);
                self.slides = Some((SlidesController::new(self.cfg.preload), scroller));
                // The `activeIndex` layout effect also runs on mount (GES-110).
                self.index_commit_pending = true;
            }
            (None, true) => self.slides = None,
            _ => {}
        }
        if let Some(sm) = self.raw.slides.clone() {
            let ctx = self.slides_ctx();
            if let Some((controller, scroller)) = self.slides.as_mut() {
                let effects = controller.measure(&sm, &ctx, fc);
                scroller.set_snaps(snap_set(controller, &self.raw));
                self.apply_slides_effects(effects);
            }
            self.run_index_commit();
        }
        self.sync_engines();
        self.refresh_geometry();
        self.sync_strip();
        self.sync_placeholders();
        self.pump();
    }

    /// The Slides `activeIndex` layout effect (GES-110), once a geometry is measured (ICR C-SLIDES-1).
    /// The React commit of a scroll-derived index (see `scroll_index`).
    fn commit_scroll_index(&mut self) {
        if let Some(i) = self.scroll_index.take() {
            self.with_root(|root, f, _| root.commit_scroll_index(i, f));
            self.pump();
        }
    }

    fn run_index_commit(&mut self) {
        if !self.index_commit_pending {
            return;
        }
        let ctx = self.slides_ctx();
        let fc = self.fc();
        let Some((controller, scroller)) = self.slides.as_mut() else {
            return;
        };
        if controller.geometry().count == 0 {
            return;
        }
        self.index_commit_pending = false;
        let p = scroller.position();
        let effects = controller.on_index_commit(&ctx, fc, p);
        self.apply_slides_effects(effects);
        self.refresh_geometry();
    }

    /// Zoom engines follow the mounted `Lightbox.Zoom` parts (Item content mounted with a host).
    fn sync_engines(&mut self) {
        let reduced = self.env.reduced_motion;
        let present: Vec<(usize, ImageState)> = self
            .raw
            .items
            .iter()
            .filter(|item| item.zoom_host.is_some())
            .map(|item| (item.index, item.image))
            .collect();
        self.engines
            .retain(|index, _| present.iter().any(|(i, _)| i == index));
        if self
            .attached_zoom
            .is_some_and(|i| !self.engines.contains_key(&i))
        {
            self.attached_zoom = None;
        }
        for (index, image) in present {
            let fresh = !self.engines.contains_key(&index);
            if fresh {
                let props = self.zoom_props_of(index);
                let mut engine = ZoomEngine::new(index, props, reduced);
                engine
                    .session_mut()
                    .controller_mut()
                    .set_frame_time(self.now);
                self.engines.insert(index, engine);
            }
            // `detect()` runs on mount, on an image load and on wrapper mutations (GES-301).
            let loaded = self
                .placeholders
                .get(&index)
                .is_some_and(|p| p.image != image && image == ImageState::Decoded);
            if (fresh || loaded) && !self.detect_pending.contains(&index) {
                self.detect_pending.push(index);
            }
        }
        let active = self.active();
        if self.engines.contains_key(&active) {
            self.attached_zoom = Some(active);
        }
    }

    /// The strip's lifetime follows the measured ThumbnailStrip part (ICR C-STRIP-3).
    fn sync_strip(&mut self) {
        let Some(sm) = self.raw.strip.clone() else {
            if let Some(mut strip) = self.strip.take() {
                strip.unmount();
            }
            return;
        };
        if self.strip.is_none() {
            self.strip = Some(Strip::new(self.cfg.scrub_on_select));
        }
        let now = self.now;
        self.with_strip(now, |strip, ctx, _| strip.measure(&sm, ctx));
    }

    /// PLH-001…011: one placeholder machine per visible (measured) Item.
    fn sync_placeholders(&mut self) {
        let fc = self.fc();
        let rv = self.root.view();
        let open_pending = !rv.open_settled;
        let present: Vec<(usize, ImageState)> =
            self.raw.items.iter().map(|i| (i.index, i.image)).collect();
        self.placeholders
            .retain(|index, _| present.iter().any(|(i, _)| i == index));
        for (index, image) in present {
            if !self.placeholders.contains_key(&index) {
                let has_source = self.placeholder_source(index);
                let machine =
                    Placeholder::on_visible(image == ImageState::Decoded, has_source, open_pending);
                // A destination that is already decoded paints nothing; one still pending waits on load.
                self.placeholders
                    .insert(index, ItemPlaceholder { machine, image });
                continue;
            }
            if let Some(p) = self.placeholders.get_mut(&index) {
                if p.image != image && image == ImageState::Decoded {
                    p.machine.on_event(PlaceholderEvent::Loaded, fc);
                    p.machine.on_event(PlaceholderEvent::DecodeSettled, fc);
                }
                p.image = image;
                if !open_pending {
                    p.machine.on_event(PlaceholderEvent::OpenSettled, fc);
                }
            }
        }
    }

    /// PLH-002: opening trigger's image for the opening index, else the trigger at the index (stand-ins have
    /// no image).
    fn placeholder_source(&self, index: usize) -> bool {
        let has_image = |id| {
            self.raw
                .triggers
                .iter()
                .find(|t| t.id == id)
                .is_some_and(|t| t.image_natural.is_some() && t.image != ImageState::Failed)
        };
        let registry = self.root.registry();
        if self.root.opening_trigger_index() == index
            && let Some(id) = registry.opening_trigger()
            && has_image(id)
        {
            return true;
        }
        match registry.trigger_at(index) {
            Some((id, false)) => has_image(id),
            _ => false,
        }
    }

    // ── effect application ─────────────────────────────────────────────────────────────────────

    /// Apply every machine's pending output until nothing is left, then restyle the skin.
    fn pump(&mut self) {
        // Bounded: every output is a one-shot commit; a cycle would be a machine bug, not a feature.
        for _ in 0..64 {
            let outs = self.root.take_out();
            let pull = self.pull.take_effects();
            if outs.is_empty() && pull.is_empty() {
                break;
            }
            for out in outs {
                self.apply_root_out(out);
            }
            self.apply_pull_list(pull);
        }
        self.sync_skin();
    }

    fn apply_root_out(&mut self, out: RootOut) {
        match out {
            RootOut::Effect(e) => self.effects.push(e),
            RootOut::Event(e) => self.events.push(e),
            RootOut::IndexCommitted { next, .. } => {
                // GES-130a: the recogniser listeners follow the active slide.
                if let Some(old) = self.attached_zoom.take()
                    && old != next
                    && let Some(engine) = self.engines.get_mut(&old)
                {
                    let (g, s) = engine.split();
                    g.detach(s);
                }
                if self.engines.contains_key(&next) {
                    self.attached_zoom = Some(next);
                }
                // GES-130c: every mounted engine resets on any active-index change.
                for engine in self.engines.values_mut() {
                    engine.on_active_index_change(next);
                }
                self.index_commit_pending = true;
                self.run_index_commit();
            }
            RootOut::OpenEdge => {
                self.skin.internal_close = false;
                self.pull.on_open_edge();
            }
            RootOut::CloseStart => {
                if !self.in_set_config {
                    self.skin.internal_close = true;
                }
            }
            RootOut::Unmounted => {
                // Content's subtree is gone: its hooks' state goes with it.
                self.pull = Pull::new();
                self.pull_item = None;
                self.placeholders.clear();
                self.chrome_zoomed = false;
                self.chrome_progress = None;
            }
            RootOut::MorphStarted | RootOut::MorphEnded => {}
        }
    }

    /// Pull's cross-machine writes. Returns true if it captured a pointer (`setPointerCapture`).
    fn apply_pull_effects(&mut self) -> bool {
        let list = self.pull.take_effects();
        self.apply_pull_list(list)
    }

    fn apply_pull_list(&mut self, list: Vec<PullEffect>) -> bool {
        let mut captured = false;
        for effect in list {
            match effect {
                PullEffect::RequestClose => {
                    // `stableSetOpen` = `setOpen(false, { focusVisible: false })` (CNT:244).
                    self.with_root(|root, f, fc| root.set_open(false, Some(false), f, fc));
                }
                PullEffect::SetCarouselScroll(on) => {
                    if let Some((_, scroller)) = self.slides.as_mut() {
                        scroller.set_user_scroll_enabled(on);
                    }
                }
                PullEffect::CapturePointer(_) => captured = true,
                PullEffect::SuppressTouchMove => {}
            }
        }
        captured
    }

    fn apply_slides_effects(&mut self, effects: Vec<SlidesEffect>) {
        for effect in effects {
            match effect {
                SlidesEffect::AdoptIndex(i) => {
                    // `setActiveIndex(derived, 'scroll')` from a rAF / `scrollend`: React renders it in a
                    // later task (non-discrete lane), so the commit lands before the next frame.
                    self.scroll_index = Some(i);
                }
                SlidesEffect::JumpTo(p) => {
                    if let Some((_, scroller)) = self.slides.as_mut() {
                        scroller.jump_to(p);
                    }
                }
                SlidesEffect::StopScroller => {
                    if let Some((_, scroller)) = self.slides.as_mut() {
                        scroller.stop();
                    }
                }
            }
        }
    }

    fn apply_strip_effects(&mut self, effects: Vec<StripEffect>) {
        for StripEffect::Commit { index, source } in effects {
            // `commit()` = `flushSync(applyIndex)`: applied inside the dispatch (ICR C-STRIP-2).
            self.with_root(|root, f, _| root.set_active_index(index, source, f));
            self.pump();
        }
    }

    // ── skin (PLAN §4.10) ──────────────────────────────────────────────────────────────────────

    /// Restyle Content/Backdrop: `data-open`, `@starting-style`, pull progress and snap vars.
    fn sync_skin(&mut self) {
        let now = self.now;
        let rv = self.root.view();
        if !rv.mounted {
            self.skin.mounted = false;
            return;
        }
        let pv = self.pull.view();
        let skin = &self.cfg.skin;
        let content_target = if rv.open { 1.0 } else { 0.0 };
        let backdrop_target = if rv.open {
            (skin.backdrop_target)(pv.progress.unwrap_or(0.0))
        } else {
            0.0
        };
        // `transition: none` while pulling; the snap vars override duration/easing while set (UI-607).
        let backdrop_spec: Option<TransitionSpec> = if pv.pulling {
            None
        } else if let Some((ms, easing)) = &pv.snap_vars {
            Some(TransitionSpec {
                duration_ms: *ms,
                easing: easing.clone(),
                delay_ms: 0.0,
                starting_style: skin.backdrop.as_ref().and_then(|s| s.starting_style),
            })
        } else {
            skin.backdrop.clone()
        };
        if !self.skin.mounted {
            self.skin.mounted = true;
            // `@starting-style` targets `[data-open]`: only an element inserted open starts from it.
            self.skin.content = match (&skin.content, rv.open) {
                (Some(spec), true) => Transition::mount(content_target, spec, now),
                _ => Transition::new(content_target),
            };
            self.skin.backdrop = match (&backdrop_spec, rv.open) {
                (Some(spec), true) => Transition::mount(backdrop_target, spec, now),
                _ => Transition::new(backdrop_target),
            };
            self.skin.held = self.root.transitions_held();
            if self.skin.held {
                if let Some(spec) = &skin.content {
                    self.skin.content.restart_at(f64::INFINITY, spec);
                }
                if let Some(spec) = &backdrop_spec {
                    self.skin.backdrop.restart_at(f64::INFINITY, spec);
                }
            }
            return;
        }
        if self.skin.held && !self.root.transitions_held() {
            // The frame that renders the plain open's commit starts its fades.
            self.skin.held = false;
            if let Some(spec) = &skin.content {
                self.skin.content.restart_at(now, spec);
            }
            if let Some(spec) = &backdrop_spec {
                self.skin.backdrop.restart_at(now, spec);
            }
        }
        if self.skin.content.target() != content_target {
            self.skin
                .content
                .set_target(content_target, skin.content.as_ref(), now);
        }
        if pv.pulling && self.skin.backdrop.is_running(now) {
            // `transition-property: none` cancels the running transition.
            self.skin.backdrop.snap(self.skin.backdrop.target());
        }
        if self.skin.backdrop.target() != backdrop_target {
            self.skin
                .backdrop
                .set_target(backdrop_target, backdrop_spec.as_ref(), now);
        }
    }

    // ── dispatch ───────────────────────────────────────────────────────────────────────────────

    /// UI-005 `navigate(index, source)`: through a mounted ThumbnailStrip, else `setActiveIndex`.
    fn navigate(&mut self, index: usize, source: NavSource, t: Ms) {
        // The strip samples its scrub at the input dispatch time (ICR C-STRIP-2).
        match self.with_strip(t, |strip, ctx, fc| {
            strip.select_index(index, source, ctx, fc)
        }) {
            Some(effects) => self.apply_strip_effects(effects),
            None => {
                self.with_root(|root, f, _| root.set_active_index(index, source, f));
                self.pump();
            }
        }
    }

    fn key_down(&mut self, k: &KeyInput, t: Ms) -> Propagation {
        if k.key == Key::Control {
            self.for_each_gestures(|g| g.physical_ctrl(true));
        }
        let rv = self.root.view();
        let mut ev = *k;
        let mut prop = Propagation::default();
        // The tablist's handler is a descendant of Content: it runs first (UI-109).
        if let FocusTarget::Thumb(_) = ev.focus
            && rv.mounted
        {
            let ctx = TablistKeyCtx {
                nav_locked: self.nav_locked(),
                item_count: rv.item_count,
                active_index: rv.active_index,
                loop_: self.cfg.root.loop_,
                dir: rv.dir,
            };
            let out = tablist_key_down(&ev, &ctx);
            if out.handled {
                ev.handled = true;
                prop.prevent_default = true;
            }
            if let Some(next) = out.select {
                self.navigate(next, NavSource::Thumbnail, t);
                self.effects.push(Effect::Focus {
                    target: FocusTarget::Thumb(next),
                    visible: None,
                });
            }
        }
        let rv = self.root.view();
        let engine = self.active_engine();
        let ctx = ContentKeyCtx {
            mounted: rv.mounted,
            target_in_content: matches!(
                ev.focus,
                FocusTarget::Content
                    | FocusTarget::Thumb(_)
                    | FocusTarget::Control(_)
                    | FocusTarget::TextField
            ),
            has_stage: self.cfg.has_stage,
            nav_locked: self.nav_locked(),
            has_zoom: engine.is_some(),
            committed_zoom: self.active_zoom(),
            keyboard_pan_distance: engine.map_or(50.0, |e| e.props().keyboard_pan_distance),
            item_count: rv.item_count,
            active_index: rv.active_index,
            loop_: self.cfg.root.loop_,
            dir: rv.dir,
        };
        let out = content_key_down(&ev, &ctx);
        if out.handled {
            prop.prevent_default = true;
        }
        match out.action {
            None => {}
            Some(KeyAction::Close) => {
                self.with_root(|root, f, fc| root.set_open(false, Some(true), f, fc));
                self.pump();
            }
            Some(KeyAction::Navigate(i)) => self.navigate(i, NavSource::Keyboard, t),
            Some(KeyAction::ZoomIn) => self.with_active_session(|s, step, d| s.zoom_in(step, d)),
            Some(KeyAction::ZoomOut) => self.with_active_session(|s, step, d| s.zoom_out(step, d)),
            Some(KeyAction::ZoomReset) => self.with_active_session(|s, _, d| s.reset(false, d)),
            Some(KeyAction::Pan { dx, dy }) => {
                self.with_active_session(|s, _, d| s.pan_by(dx, dy, d))
            }
        }
        prop
    }

    /// The active-zoom bridge (GES-753): `zoomIn`/`zoomOut`/`reset`/`panBy` on the active slide's session.
    fn with_active_session(
        &mut self,
        op: impl FnOnce(&mut crate::zoom::ZoomSession, f64, &crate::zoom::ZoomSessionDeps),
    ) {
        let active = self.active();
        if let Some(engine) = self.engines.get_mut(&active) {
            let deps = engine.deps();
            let step = engine.props().zoom_step;
            op(engine.session_mut(), step, &deps);
        }
    }

    fn action(&mut self, a: Action, t: Ms) {
        let rv = self.root.view();
        match a {
            Action::ActivateTrigger { trigger, .. } => {
                // LIF-020 `openFromTrigger(reg)` = `performOpen(reg.itemId, …, { element: reg.element })`.
                let item = self
                    .triggers
                    .iter()
                    .find(|spec| spec.id == trigger)
                    .map(|spec| spec.item.clone());
                if let Some(item) = item {
                    self.with_root(|root, f, fc| {
                        root.perform_open(Some(item), Some(trigger), f, fc)
                    });
                }
            }
            Action::CloseButton { how } => {
                // `focusVisible: event.detail === 0` (CLS:25-31).
                let visible = how == Activation::Keyboard;
                self.with_root(|root, f, fc| root.set_open(false, Some(visible), f, fc));
            }
            Action::BackdropClick | Action::ContentScrimClick => {
                if rv.mounted {
                    self.with_root(|root, f, fc| root.set_open(false, Some(false), f, fc));
                }
            }
            Action::Previous | Action::Next => {
                let n = rv.item_count;
                let i = rv.active_index;
                let loop_ = self.cfg.root.loop_;
                let next = if a == Action::Previous {
                    // L/lightbox-previous.tsx: `disabled = !loop && activeIndex <= 0`.
                    if !loop_ && i == 0 || n == 0 {
                        return;
                    }
                    if loop_ {
                        (i + n - 1) % n
                    } else {
                        i.saturating_sub(1)
                    }
                } else {
                    if !loop_ && i + 1 >= n || n == 0 {
                        return;
                    }
                    if loop_ {
                        (i + 1) % n
                    } else {
                        (i + 1).min(n - 1)
                    }
                };
                self.navigate(next, NavSource::Button, t);
            }
            Action::ZoomIn | Action::ZoomOut => {
                let Some(engine) = self.active_engine() else {
                    return;
                };
                let state = engine.state();
                let enabled = if a == Action::ZoomIn {
                    state.can_zoom_in
                } else {
                    state.can_zoom_out
                };
                // A disabled button receives no click; a click during a swipe is dropped (GES-124).
                if !enabled || self.nav_locked() {
                    return;
                }
                if self.controls_hold.is_none() {
                    let c = &self.view.controls;
                    self.controls_hold =
                        Some((self.frame, c.zoom_in_disabled, c.zoom_out_disabled));
                }
                if a == Action::ZoomIn {
                    self.with_active_session(|s, step, d| s.zoom_in(step, d));
                } else {
                    self.with_active_session(|s, step, d| s.zoom_out(step, d));
                }
            }
            Action::SelectThumb { index, .. } => {
                // `thumbnailStrip ? strip.selectIndex(index) : setActiveIndex(index, 'thumbnail')`.
                self.navigate(index, NavSource::Thumbnail, t);
            }
            Action::Handle(call) => match call {
                HandleCall::Open { item } => {
                    self.with_root(|root, f, fc| root.perform_open(item, None, f, fc));
                }
                HandleCall::Close => {
                    self.with_root(|root, f, fc| root.set_open(false, None, f, fc));
                }
                HandleCall::GoTo(item) => {
                    self.with_root(|root, f, _| root.go_to(&item, f));
                }
            },
        }
        self.pump();
    }

    // ── frame ──────────────────────────────────────────────────────────────────────────────────

    fn frame(&mut self, now: Ms) -> FrameOut {
        self.frame += 1;
        if self.controls_hold.is_some_and(|(f, ..)| self.frame > f + 1) {
            self.controls_hold = None;
        }
        let fc = FrameClock {
            frame: self.frame,
            now,
        };
        // WAAPI `currentTime` base (GES-409).
        for engine in self.engines.values_mut() {
            engine.session_mut().controller_mut().set_frame_time(now);
        }
        // (a) timers.
        self.with_root(|root, f, _| {
            root.set_clock(fc);
            root.on_timers(now, f);
        });
        self.pump();
        self.commit_scroll_index();
        self.run_index_commit();

        // (b) scroll steps.
        let ctx = self.slides_ctx();
        let mut scroll_events = Vec::new();
        if let Some((_, scroller)) = self.slides.as_mut() {
            scroll_events = scroller.on_frame(fc);
        }
        for event in scroll_events {
            let ctx = self.slides_ctx();
            match event {
                ScrollerEvent::Position(p) => {
                    if let Some((controller, _)) = self.slides.as_mut() {
                        controller.on_position(p, &ctx, fc);
                    }
                }
                ScrollerEvent::ScrollEnd => {
                    let effects = match self.slides.as_mut() {
                        Some((controller, _)) => controller.on_scroll_end(&ctx),
                        None => Vec::new(),
                    };
                    self.apply_slides_effects(effects);
                }
            }
        }
        let _ = ctx;
        self.refresh_geometry();

        // (c) animation-frame callbacks.
        self.with_root(|root, f, fc| root.on_frame(fc, f));
        self.pump();

        let indices: Vec<usize> = self.engines.keys().copied().collect();
        for index in indices {
            let Some(gctx) = self.gesture_ctx(index) else {
                continue;
            };
            let events = match self.engines.get_mut(&index) {
                Some(engine) => engine.on_frame(fc, &gctx),
                None => Vec::new(),
            };
            for event in events {
                match event {
                    EngineEvent::ZoomChange(zoom) => {
                        self.events.push(LightboxEvent::ZoomChange { index, zoom })
                    }
                    EngineEvent::Haptic => self.effects.push(Effect::Haptic(HapticPattern::Snap)),
                }
            }
        }

        let ctx = self.slides_ctx();
        let effects = match self.slides.as_mut() {
            Some((controller, scroller)) => {
                let p = scroller.position();
                controller.on_frame(fc, &ctx, p)
            }
            None => Vec::new(),
        };
        self.apply_slides_effects(effects);
        self.refresh_geometry();

        if let Some(effects) = self.with_strip(now, |strip, ctx, fc| strip.on_frame(fc, ctx)) {
            self.apply_strip_effects(effects);
        }

        let pctx = self.pull_ctx();
        self.pull.on_frame(fc, &pctx);
        self.pump();

        self.sync_placeholders();
        for p in self.placeholders.values_mut() {
            p.machine.on_frame(fc);
        }

        self.sync_skin();
        self.skin.content.on_frame(now);
        self.skin.backdrop.on_frame(now);

        // Zoom chrome (GES-752): once per frame for the active engine, unbound for the others.
        let active = self.active();
        for (index, engine) in self.engines.iter_mut() {
            if *index == active {
                engine.set_chrome_read_back(self.chrome_progress);
            }
            let out = engine.chrome(*index == active);
            if *index == active {
                if let Some(zoomed) = out.zoomed {
                    self.chrome_zoomed = zoomed;
                }
                if let Some(progress) = out.progress {
                    self.chrome_progress = progress;
                }
            }
        }
        if !self.engines.contains_key(&active) {
            self.chrome_zoomed = false;
            self.chrome_progress = None;
        }

        // (d) view.
        self.build_view();
        let key = self.structural();
        let structural = self.structural_key.as_ref() != Some(&key);
        self.structural_key = Some(key);
        FrameOut {
            animating: self.wants_frame(),
            structural,
            deadline: self.next_deadline(),
        }
    }

    fn wants_frame(&self) -> bool {
        let now = self.now;
        self.root.wants_frame()
            || self.index_commit_pending
            || self.scroll_index.is_some()
            || self
                .slides
                .as_ref()
                .is_some_and(|(c, s)| c.wants_frame() || s.wants_frame())
            || self.engines.values().any(|e| e.wants_frame())
            || self.pull.wants_frame()
            || self.strip.as_ref().is_some_and(|s| s.wants_frame())
            || self.placeholders.values().any(|p| p.machine.wants_frame())
            || (self.skin.mounted
                && (self.skin.content.is_running(now) || self.skin.backdrop.is_running(now)))
    }

    fn next_deadline(&self) -> Option<Ms> {
        earliest_all(
            [
                self.root.next_deadline(),
                self.slides.as_ref().and_then(|(c, _)| c.next_deadline()),
                self.pull.next_deadline(),
            ]
            .into_iter()
            .chain(self.engines.values().map(|e| e.next_deadline())),
        )
    }

    // ── view ───────────────────────────────────────────────────────────────────────────────────

    fn build_view(&mut self) {
        let now = self.now;
        let rv = self.root.view();
        let zooming = self.zooming();
        let pv = self.pull.view();
        if pv.target.is_some() {
            self.pull_item = pv.target;
        }
        let count = rv.item_count;
        let active = rv.active_index;
        let loop_ = self.cfg.root.loop_;
        let resolving = self.root.resolving_open();
        let has_tablist = self.raw.strip.is_some();
        let flight_items: Vec<usize> = rv
            .morph
            .flight
            .iter()
            .flat_map(|f| [f.old, f.new])
            .flatten()
            .filter_map(|img| match img.source {
                crate::view::FlightSource::Item(i) => Some(i),
                _ => None,
            })
            .collect();
        let registry = self.root.registry();
        let items: Vec<ItemView> = registry
            .items()
            .iter()
            .map(|spec| {
                let index = spec.index;
                let visible = !resolving
                    && item_visible(
                        item_distance(index, active, count, loop_),
                        self.cfg.preload as f64,
                    );
                let is_active = !resolving && index == active;
                let pull = match (pv.transform, self.pull_item) {
                    (Some(t), Some(i)) if i == index && !self.cfg.has_stage => Some(t),
                    _ => None,
                };
                ItemView {
                    index,
                    item_id: Some(spec.id.clone()),
                    visible,
                    active: is_active,
                    inert: !is_active,
                    skip_fade: self.root.skip_fade(index),
                    zoom: self.engines.get(&index).map(|e| e.view()),
                    pull,
                    placeholder: self
                        .placeholders
                        .get(&index)
                        .is_some_and(|p| p.machine.showing),
                    hidden_for_morph: flight_items.contains(&index),
                    role_tabpanel: has_tablist,
                }
            })
            .collect();
        let caption = registry
            .items()
            .iter()
            .find(|spec| spec.index == active)
            .and_then(|spec| spec.caption.clone());
        let captions_registered = registry.items().iter().any(|spec| spec.caption.is_some());
        // GES-750: a mounted Zoom whose engine is not ready yet publishes its resting state (`zoom = minZoom`,
        // `maxZoom = prop ?? 4`, L/lightbox-zoom.tsx:274-281), so Zoom in is enabled from the first frame.
        // A slide that becomes visible in this commit renders its Zoom in the same React commit; the port's part
        // registers in the build after it, so a visible active item of a gallery whose slides carry Zoom parts
        // counts as mounted.
        let zoom_state = self.active_engine().map(|e| e.state()).or_else(|| {
            let active = self.active();
            let visible = items.iter().any(|it| it.index == active && it.visible);
            let mounted =
                self.zoom_parts.contains_key(&active) || (visible && !self.zoom_parts.is_empty());
            mounted.then(|| {
                let p = self.zoom_props_of(active);
                let max_zoom = p.max_zoom.unwrap_or(4.0);
                crate::view::ZoomState {
                    zoom: p.min_zoom,
                    max_zoom,
                    can_zoom_in: p.min_zoom < max_zoom,
                    can_zoom_out: false,
                    ..crate::view::ZoomState::default()
                }
            })
        });
        let (p, user_scroll) = self.slides.as_ref().map_or((0.0, true), |(_, s)| {
            (s.position(), s.user_scroll_enabled())
        });
        self.view = ViewState {
            mounted: rv.mounted,
            preparing: rv.preparing,
            open: rv.open,
            before_open_pending: rv.before_open_pending,
            dir: rv.dir,
            active_index: active,
            direction: rv.direction,
            item_count: count,
            nav_locked: self.nav_locked(),
            slides: SlidesView {
                inline_position: p,
                track_translate_x: track_translate(p, rv.dir),
                user_scroll_enabled: user_scroll,
            },
            items,
            triggers: self.root.trigger_views(),
            content: ContentView {
                zoomed: self.chrome_zoomed,
                zooming,
                pulling: pv.pulling,
                pull_snapping: pv.snapping,
                pull_dismissing: pv.dismissing,
                zoom_progress: self.chrome_progress,
                pull_progress: pv.progress,
                pull_snap: pv.snap_vars.clone(),
            },
            controls: ControlsView {
                prev_disabled: !loop_ && active == 0,
                next_disabled: !loop_ && active + 1 >= count,
                zoom_in_disabled: self
                    .controls_hold
                    .map_or(zoom_state.is_none_or(|s| !s.can_zoom_in), |h| h.1),
                zoom_out_disabled: self
                    .controls_hold
                    .map_or(zoom_state.is_none_or(|s| !s.can_zoom_out), |h| h.2),
            },
            caption,
            captions_registered,
            counter: (active + 1, count),
            strip: self
                .strip
                .as_ref()
                .map_or(StripView::default(), |s| s.view()),
            morph: rv.morph,
            input_block: rv.input_block,
            scroll_locked: rv.scroll_locked,
            vt_duration_ms: rv.vt_duration_ms,
            vt_easing: rv.vt_easing,
            skin: if self.skin.mounted {
                SkinView {
                    content_opacity: self.skin.content.value(now),
                    backdrop_opacity: self.skin.backdrop.value(now),
                    transitions_held: self.root.transitions_held(),
                }
            } else {
                SkinView::default()
            },
        };
    }

    fn structural(&self) -> StructuralKey {
        let v = &self.view;
        StructuralKey {
            mounted: v.mounted,
            preparing: v.preparing,
            open: v.open,
            active_index: v.active_index,
            item_count: v.item_count,
            items: v
                .items
                .iter()
                .map(|i| {
                    (
                        i.visible,
                        i.active,
                        i.placeholder,
                        i.hidden_for_morph,
                        i.zoom.is_some(),
                    )
                })
                .collect(),
            triggers: v
                .triggers
                .iter()
                .map(|t| (t.expanded, t.active, t.morph_target))
                .collect(),
            controls: v.controls,
            caption: v.caption.clone(),
            captions_registered: v.captions_registered,
            strip_positioned: v.strip.positioned,
            morph_phase: v.morph.phase,
            zoomed: v.content.zoomed,
        }
    }
}

/// GES-150: `S_i = clamp(offsets[i], 0, pmax)` for the scroller.
fn snap_set(controller: &SlidesController, m: &Measurements) -> SnapSet {
    let pmax = controller.pmax();
    SnapSet {
        snaps: controller
            .geometry()
            .offsets
            .iter()
            .map(|o| crate::js::clamp(*o, 0.0, pmax))
            .collect(),
        pmax,
        client_width: m.slides.as_ref().map_or(0.0, |s| s.client_width),
    }
}

// ── arbiter host ────────────────────────────────────────────────────────────────────────────────

impl Core {
    fn zoom_call<R: Default>(
        &mut self,
        op: impl FnOnce(&mut crate::zoom::ZoomGestures, &mut crate::zoom::ZoomSession, &GestureCtx) -> R,
    ) -> R {
        let active = self.active();
        let Some(gctx) = self.gesture_ctx(active) else {
            return R::default();
        };
        let r = match self.engines.get_mut(&active) {
            Some(engine) => {
                let (g, s) = engine.split();
                op(g, s, &gctx)
            }
            None => R::default(),
        };
        self.pump();
        r
    }

    fn pull_call(&mut self, op: impl FnOnce(&mut Pull, &PullCtx)) -> bool {
        let ctx = self.pull_ctx();
        op(&mut self.pull, &ctx);
        let captured = self.apply_pull_effects();
        self.pump();
        captured
    }
}

impl ArbiterHost for Core {
    fn zoom_slide(&self) -> Option<usize> {
        let active = self.active();
        self.engines.contains_key(&active).then_some(active)
    }
    fn zoom_blocks_touch_pan(&self) -> bool {
        self.active_engine().is_some_and(|e| {
            let v = e.view();
            !v.touch_pan_allowed
        })
    }
    fn pointer_blocked(&self) -> bool {
        self.root.view().input_block.pointer
    }
    fn vt_covers(&self) -> bool {
        self.root.view().input_block.pointer
    }
    fn dir(&self) -> Dir {
        Core::dir(self)
    }
    fn zoom_pointer_down(&mut self, ev: &PointerInput) -> Propagation {
        self.zoom_call(|g, s, c| g.pointer_down(ev, s, c))
    }
    fn zoom_pointer_move(&mut self, ev: &PointerInput) -> Propagation {
        self.zoom_call(|g, s, c| g.pointer_move(ev, s, c))
    }
    fn zoom_pointer_up(&mut self, ev: &PointerInput) {
        self.zoom_call(|g, s, c| g.pointer_up(ev, s, c));
    }
    fn zoom_wheel(&mut self, ev: &WheelInput) -> Propagation {
        let dispatch = crate::js::js_max(self.now, ev.t);
        self.zoom_call(|g, s, c| g.wheel_at(ev, s, c, dispatch))
    }
    fn zoom_magnify(&mut self, ev: &MagnifyInput) -> Propagation {
        self.zoom_call(|g, s, c| g.magnify(ev, s, c))
    }
    fn pull_pointer_down(&mut self, ev: &PointerInput) {
        self.pull_call(|p, c| p.pointer_down(ev, c));
    }
    fn pull_pointer_move(&mut self, ev: &PointerInput) -> bool {
        self.pull_call(|p, c| p.pointer_move(ev, c))
    }
    fn pull_pointer_up(&mut self, ev: &PointerInput) {
        self.pull_call(|p, c| p.pointer_up(ev, c));
    }
    fn pull_pointer_cancel(&mut self, ev: &PointerInput) {
        self.pull_call(|p, c| p.pointer_cancel(ev, c));
    }
    fn pull_touch_move(&mut self, ev: &TouchInput) -> bool {
        if !(self.cfg.pull_to_close && self.root.view().mounted) {
            return false;
        }
        self.pull.touch_move(ev)
    }
    fn pull_wheel(&mut self, ev: &WheelInput) {
        let dispatch = crate::js::js_max(self.now, ev.t);
        self.pull_call(|p, c| p.wheel_at(ev, c, dispatch));
    }
    fn slides_touch(&mut self, ev: &TouchInput) {
        let ctx = self.slides_ctx();
        let fc = FrameClock {
            frame: self.frame,
            now: ev.t,
        };
        let effects = match self.slides.as_mut() {
            Some((controller, _)) => controller.on_touch(ev, &ctx, fc),
            None => Vec::new(),
        };
        self.apply_slides_effects(effects);
        self.pump();
    }
    fn slides_pinch_interrupt(&mut self, t: Ms) {
        if let Some((controller, _)) = self.slides.as_mut() {
            controller.on_pinch_interrupt(t);
        }
    }
    fn scroller_touch_start(&mut self, id: u32, x: f64, y: f64, t: Ms) {
        if let Some((_, scroller)) = self.slides.as_mut() {
            scroller.touch_start(id, x, y, t);
        }
    }
    fn scroller_touch_move(&mut self, id: u32, x: f64, y: f64, t: Ms, may_claim: bool) -> Claim {
        match self.slides.as_mut() {
            Some((_, scroller)) => scroller.touch_move(id, x, y, t, may_claim),
            None => Claim::Refused,
        }
    }
    fn scroller_touch_end(&mut self, id: u32, t: Ms) {
        if let Some((_, scroller)) = self.slides.as_mut() {
            scroller.touch_end(id, t);
        }
    }
    fn scroller_touch_cancel(&mut self, id: u32) {
        if let Some((_, scroller)) = self.slides.as_mut() {
            scroller.touch_cancel(id);
        }
    }
    fn scroller_wheel(
        &mut self,
        inline_delta: f64,
        phase: ScrollPhase,
        precise: bool,
        t: Ms,
    ) -> bool {
        match self.slides.as_mut() {
            Some((_, scroller)) => scroller.wheel(inline_delta, phase, precise, t),
            None => false,
        }
    }
    fn guard_touch_start(&mut self) {
        self.root.input_guard_mut().on_touch_start();
    }
    fn guard_touch_move(&mut self, cancelable: bool) -> bool {
        self.root.input_guard_mut().on_touch_move(cancelable)
    }
    fn guard_touch_settled(&mut self, touches: u32) {
        self.root.input_guard_mut().on_touch_settled(touches);
    }
    fn guard_wheel(&mut self, t: Ms, targets_root: bool) -> WheelVerdict {
        self.root.input_guard_mut().on_wheel(t, targets_root)
    }
    fn scrim_click(&mut self, _t: Ms) {
        // UI-404: `setOpen(false, { focusVisible: false })` while mounted.
        if self.root.view().mounted {
            self.with_root(|root, f, fc| root.set_open(false, Some(false), f, fc));
            self.pump();
        }
    }
}

#[cfg(test)]
#[path = "lightbox_tests.rs"]
mod tests;
