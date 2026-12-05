//! `LightboxState`: the app-owned state (one per lightbox) that owns the core and the Live channels.
//!
//! W0 wrote the shell (`new`, `view`, `for_test`, `is_mounted`, pass registry storage); **I-BIND** implements
//! `poll` (input-before-rAF rule, PLAN §3.2 + ICR W0-SPIKES-1), Live publishing (`Live::snap`), pass-registry
//! sync into `Measurements`, effects (`tx.focus` / `tx.scroll_to_instant`; haptics follow desktop Chrome =
//! none, docs/DECISIONS.md), the event queue and the environment.
//!
//! Time: `poll` receives the Rune frame clock in **seconds** (`AppSpec::poll`'s `now`); core gets
//! `now_ms = now_s * 1000.0`. Handlers use `tx.clock()` (the same clock, SPIKES S3) and map
//! `tx.input_time()` through [`InputClock`].
//!
//! # Frame model
//!
//! - Every `poll` round first syncs the last published build pass (items, triggers, environment,
//!   `Measurements`) and applies actions queued without a `Tx` (handle calls, part tests).
//! - The core `frame(now)` runs **once per clock value**. When input is waiting in the first poll round it is
//!   deferred to the follow-up round (`deferred_at` guard), so input handlers run before the rAF work, as in
//!   Chromium (SPIKES S3).
//! - Input handlers (`drag`, `wheel`, `magnify`, `key_preview`, `key`, `on_app_key`, `dispatch`,
//!   `push_input`) feed the core synchronously with the event time, execute the resulting effects with their
//!   `Tx` and publish the Live channels. They are not `live_only`, so Rune re-runs the view and polls again.
//! - `poll` returns true when the view must rebuild: the published `ViewState` changed outside the Live
//!   channels, or a morph flight is running (its radius is committed per frame, SPIKES S5).

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use ramka_core::{
    Action, Effect, Environment, FocusTarget, ImageState, Input, ItemMeasure, ItemSpec, Key,
    LightboxConfig, LightboxCore, LightboxEvent, Measurements, Point, PointerKind, Rect, Size,
    SlideBox, SlidesMeasure, StripMeasure, ThumbBox, TriggerMeasure, TriggerSpec, ViewState,
};
use rune::{Drag, KeyEvent, MagnifyEvent, Phase, Tx, WheelEvent};

use crate::clock::InputClock;
use crate::ctx::PassRegistry;
use crate::handle::Handle;
use crate::input::InputAdapter;
use crate::keys;
use crate::live::Lives;

#[cfg(target_arch = "wasm32")]
#[path = "state_web.rs"]
mod web;

/// One step of a timed synthetic input script (doc-hidden; headless snapshot scenes and harnesses use it for
/// input Rune's `--script` cannot express, e.g. touches).
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq)]
pub enum ScriptStep {
    Action(Action),
    /// One finger (pointer id 1, `touch` kind) at a window point: pointer + touch events, Chromium order.
    Finger {
        phase: ramka_core::PointerPhase,
        x: f64,
        y: f64,
    },
}

pub struct LightboxState {
    /// Diagnostics (L-COMPARE trace): the last pointer/wheel input's `(kind, event time, clock when handled)`
    /// in lightbox ms.
    pub input_probe: Option<(&'static str, f64, f64)>,
    /// The raw wheel path has taken a wheel (wasm): Rune's later copies are skipped.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    raw_wheel_path: bool,
    waker: Option<rune::Waker>,
    pub(crate) cfg: LightboxConfig,
    /// `None` only in `for_test`.
    pub(crate) core: Option<LightboxCore>,
    /// View used when there is no core (tests).
    pub(crate) fallback_view: ViewState,
    /// Registry being filled by the current build pass.
    pub(crate) pass: RefCell<PassRegistry>,
    /// Last finished build pass.
    pub(crate) published: RefCell<PassRegistry>,
    /// Actions queued by handlers that ran without a core, or by the imperative handle; drained (applied) at
    /// the start of every `poll` round (ICR B-CHROME-2).
    pub(crate) pending_actions: Vec<Action>,
    pub(crate) events: Vec<LightboxEvent>,
    /// Live channels (ICR B-OVERLAY-1, B-SLIDES-1, B-THUMBS-1, B-TRIGGER-3).
    pub(crate) lives: Lives,
    /// Page scroll `(offset, max)` mirrored from the page viewport's `on_scroll_offset` (ICR W0-SPIKES-3).
    pub(crate) page_scroll: Rc<Cell<([f32; 2], [f32; 2])>>,
    clock: InputClock,
    adapter: InputAdapter,
    /// Clock (s) of the poll round that deferred the core frame (ICR W0-SPIKES-1).
    deferred_at: Option<f64>,
    /// Lightbox ms of the last core frame (the frame runs once per frame time).
    framed_at: Option<f64>,
    /// The last `poll` ran the core frame.
    framed_now: bool,
    /// Lightbox time (ms) of the last poll.
    now_ms: f64,
    /// Clock (s) of the Rune frame in which the core frame waited for the freshly mounted overlay's layout.
    mount_waited: Option<f64>,
    /// The focus the effects of the current poll asked Rune for (`Some(None)`: blur); Rune moves it at this
    /// frame's commit, after the poll (web trace: the presented focus).
    focus_asked: Option<Option<String>>,
    sent_items: Option<Vec<ItemSpec>>,
    sent_triggers: Option<Vec<TriggerSpec>>,
    sent_env: Option<Environment>,
    /// Forced platform profile (AT-E42); `None` = the real probes.
    device_profile: Option<crate::env::DeviceProfile>,
    pub(crate) sent_measurements: Option<Measurements>,
    /// The view with every Live-published field neutralised, as last returned to Rune.
    built: Option<ViewState>,
    /// The last view in which the overlay was mounted (the "old root" a close morph fades out, MOR-051).
    frozen: Option<ViewState>,
    /// While a close View Transition runs after the overlay unmounted: the frozen overlay composed with the live
    /// morph and triggers. Parts render it (the overlay stays on screen at `1 − r`, MOR-051 close).
    ghost: Option<ViewState>,
    /// Timed synthetic steps `(lightbox ms, step)`, replayed by `poll` when due.
    script: Vec<(f64, ScriptStep)>,
    /// Raw DOM taps and the frame clock on the web (I-RAWINPUT, SPIKES S9).
    #[cfg(target_arch = "wasm32")]
    web: web::WebClock,
}

impl LightboxState {
    /// A closed lightbox with `cfg`. Cheap; does not touch Rune.
    pub fn new(cfg: LightboxConfig) -> Self {
        let mut core = LightboxCore::new(cfg.clone());
        // ramka.dev's open: React's render and the capture paint hold its main thread after the capture frame;
        // its modal first animated frame is 3 frames after the capture for a click, 2 for a tap (DEVIATIONS
        // "L-COMPARE latency (open morph)").
        core.set_open_start_frames(3, 2);
        // ramka.dev's touch double tap: touchend handled after the frame's rAF, then a long frame (DEVIATIONS
        // FID-pan-coast-pixel / GES-V8-double-tap-pixel).
        core.set_touch_double_tap_delay_frames(2);
        core.set_pull_touch_cadence(true);
        // ramka.dev's plain (reduced-motion) open: the overlay's first frame commits ~33 ms late, so the CSS
        // transitions it creates start two frames on (DEVIATIONS "OPN-020 plain open start").
        core.set_plain_open_start_frames(2);
        let mut s = LightboxState {
            cfg,
            core: Some(core),
            fallback_view: ViewState::default(),
            input_probe: None,
            raw_wheel_path: false,
            waker: None,
            pass: RefCell::new(PassRegistry::default()),
            published: RefCell::new(PassRegistry::default()),
            pending_actions: Vec::new(),
            events: Vec::new(),
            lives: Lives::new(),
            page_scroll: Rc::new(Cell::new(([0.0, 0.0], [0.0, 0.0]))),
            clock: InputClock::default(),
            adapter: InputAdapter::new(),
            deferred_at: None,
            framed_at: None,
            framed_now: false,
            now_ms: 0.0,
            mount_waited: None,
            focus_asked: None,
            sent_items: None,
            sent_triggers: None,
            sent_env: None,
            device_profile: None,
            sent_measurements: None,
            built: None,
            frozen: None,
            ghost: None,
            script: Vec::new(),
            #[cfg(target_arch = "wasm32")]
            web: web::WebClock::default(),
        };
        let view = s.view().clone();
        s.lives.publish(&view);
        s
    }

    pub fn config(&self) -> &LightboxConfig {
        &self.cfg
    }

    pub fn set_config(&mut self, cfg: LightboxConfig) {
        if let Some(core) = self.core.as_mut() {
            core.set_config(cfg.clone(), self.now_ms);
        }
        self.cfg = cfg;
    }

    /// Forward from `AppSpec::poll` (`now_s` = frame clock seconds). True when the view must rebuild.
    ///
    /// Web: the core runs on the frame time (`document.timeline`), not Rune's poll time, and a poll inside a
    /// discrete input task between frames runs no core frame (its result shows in the next frame).
    pub fn poll(&mut self, now_s: f64, tx: &mut Tx) -> bool {
        #[cfg(target_arch = "wasm32")]
        let (now, in_frame) = self.web_frame(now_s * 1000.0);
        #[cfg(not(target_arch = "wasm32"))]
        let (now, in_frame) = (now_s * 1000.0, !crate::clock::replay_hold_frame());
        self.now_ms = now;
        self.framed_now = false;
        self.focus_asked = None;
        #[cfg(target_arch = "wasm32")]
        match crate::raw_web::perf_now().and_then(|p| self.web_ms(p)) {
            Some(t) => self.clock.anchor(t),
            None => self.clock.anchor(now),
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.clock.anchor(now);
        if self.core.is_none() {
            return false;
        }
        self.sync(now);
        #[cfg(target_arch = "wasm32")]
        {
            self.web_take_wheels();
            self.web_take_moves();
            self.web_deliver(tx);
        }
        self.replay_script(now, tx);
        let actions = std::mem::take(&mut self.pending_actions);
        if !actions.is_empty() {
            tx.wake_after(Duration::ZERO);
        }
        if let Some(core) = self.core.as_mut() {
            for a in actions {
                core.action(a, now);
            }
        }
        // Input-before-rAF (PLAN §3.2, SPIKES S3): defer the frame to the follow-up round once per clock.
        let defer = tx.input_waiting() && self.deferred_at != Some(now_s);
        // The overlay was mounted by this frame's input and has not been built/laid out yet: ramka decides
        // the open (OPN-020…024) on the laid-out prepared overlay, so the core frame waits for the build that
        // measures it (next frame; DEVIATIONS OPN-020).
        let mounted = self.view().mounted;
        let unmeasured = mounted
            && self.mount_waited.is_none_or(|at| at == now_s)
            && self
                .sent_measurements
                .as_ref()
                .is_none_or(|m| m.content.is_none());
        if !mounted {
            self.mount_waited = None;
        } else if self.mount_waited.is_none()
            && self
                .sent_measurements
                .as_ref()
                .is_some_and(|m| m.content.is_some())
        {
            // Measured before its first frame (laid out by the input's own commit): the mount needs no wait,
            // and a later unmeasured Content (the close ghost) must not start one.
            self.mount_waited = Some(now_s);
        }
        if defer {
            self.deferred_at = Some(now_s);
            tx.request_poll();
        } else if !in_frame {
            // Between frames (web): the next frame's poll runs the core frame.
            tx.wake_after(Duration::ZERO);
        } else if unmeasured {
            // Once only: a lightbox without a Content part must not stall.
            self.mount_waited = Some(now_s);
            tx.wake_after(Duration::ZERO);
        } else if self.framed_at != Some(now) {
            self.framed_at = Some(now);
            self.framed_now = true;
            #[cfg(target_arch = "wasm32")]
            {
                self.web.framed_prev = self.web.framed;
                self.web.framed = Some(now);
            }
            let out = self.core.as_mut().map(|c| c.frame(now)).unwrap_or_default();
            if out.animating {
                tx.wake_after(Duration::ZERO);
            }
            if let Some(due) = out.deadline {
                tx.wake_at(due / 1000.0);
            }
        }
        self.flush(tx);
        #[cfg(target_arch = "wasm32")]
        if js_sys::Reflect::get(&js_sys::global(), &"__ramkaDebug".into())
            .ok()
            .is_some_and(|v| v.is_truthy())
        {
            let v = self.view();
            web_sys::console::log_1(
                &format!(
                    "poll perf {:.2} now {now:.2} in_frame {in_frame} framed {} raf {:?} mounted {} open {} morph {:?} flight {:?} focused {:?} asked {:?}",
                    crate::raw_web::perf_now().unwrap_or(0.0),
                    self.framed_now,
                    self.web.raf,
                    v.mounted,
                    v.open,
                    v.morph.phase,
                    v.morph.flight.map(|f| f.clip.left),
                    tx.focused(),
                    self.focus_asked
                )
                .into(),
            );
        }
        self.rebuild_needed()
    }

    /// Lightbox time (ms) of the last poll: the core's frame time.
    pub fn now_ms(&self) -> f64 {
        self.now_ms
    }

    /// The last `poll` ran the core frame: the browser's style recalc for this frame. State an input changed
    /// in a later poll round (its handler ran after the frame, the headless lane's input rounds and the web's
    /// discrete input tasks) is first rendered, and its CSS transitions start, at the next frame. True without
    /// a core (part tests).
    pub fn framed_now(&self) -> bool {
        self.framed_now || self.core.is_none()
    }

    /// Web: `(frame time on the performance clock, the last poll ran inside a frame)`; native: `(None, true)`.
    #[doc(hidden)]
    pub fn frame_stamp(&self) -> (Option<f64>, bool) {
        #[cfg(target_arch = "wasm32")]
        return (self.web.raf, self.web.in_frame);
        #[cfg(not(target_arch = "wasm32"))]
        (None, true)
    }

    /// The time an input handled now takes effect on the lightbox clock, for app state animated alongside the
    /// lightbox (the demo skin): native, the handler's clock; web, the frame the input's time reaches (the next
    /// frame for an input that arrived after the last one; web input timing).
    pub fn input_now(&self, tx: &Tx) -> f64 {
        #[cfg(target_arch = "wasm32")]
        return self.web_input_now(tx);
        #[cfg(not(target_arch = "wasm32"))]
        {
            tx.clock() * 1000.0
        }
    }

    /// The lightbox time an input handler runs at (native: the Rune clock; web: the frame time).
    fn handler_now(&self, tx: &Tx) -> f64 {
        #[cfg(target_arch = "wasm32")]
        return self.web_handler_now(tx);
        #[cfg(not(target_arch = "wasm32"))]
        {
            tx.clock() * 1000.0
        }
    }

    /// The focus this poll's effects asked for (`Some(None)`: blur), applied by Rune at this frame's commit.
    #[doc(hidden)]
    pub fn focus_asked(&self) -> Option<Option<&str>> {
        self.focus_asked.as_ref().map(|k| k.as_deref())
    }

    /// Focus was returned by a rAF callback of the current frame (`LightboxCore::focus_returned_in_raf`).
    pub fn focus_returned_in_raf(&self) -> bool {
        self.core
            .as_ref()
            .is_some_and(|c| c.focus_returned_in_raf())
    }

    /// The last published view state.
    pub fn view(&self) -> &ViewState {
        if let Some(ghost) = &self.ghost {
            return ghost;
        }
        match &self.core {
            Some(core) => core.view(),
            None => &self.fallback_view,
        }
    }

    /// True while the closed overlay is still shown for a close morph (MOR-051; parts render the frozen view).
    pub fn is_closing_ghost(&self) -> bool {
        self.ghost.is_some()
    }

    /// Track the frozen overlay and compose the close-morph ghost from the core's current view.
    fn refresh_ghost(&mut self) {
        let Some(core) = self.core.as_ref() else {
            return;
        };
        let live = core.view();
        if live.mounted {
            self.frozen = Some(live.clone());
            self.ghost = None;
            return;
        }
        let closing = live.morph.phase == ramka_core::MorphPhase::Closing;
        match (&self.frozen, closing) {
            (Some(frozen), true) => {
                let mut g = frozen.clone();
                g.mounted = true;
                g.preparing = false;
                g.open = false;
                g.morph = live.morph;
                g.triggers = live.triggers.clone();
                g.input_block = live.input_block;
                // The flight carries the active item: the frozen overlay shows it lifted out (MOR-031).
                for img in live
                    .morph
                    .flight
                    .iter()
                    .flat_map(|f| [f.old, f.new])
                    .flatten()
                {
                    if let ramka_core::FlightSource::Item(i) = img.source
                        && let Some(item) = g.items.iter_mut().find(|it| it.index == i)
                    {
                        item.hidden_for_morph = true;
                    }
                }
                self.ghost = Some(g);
            }
            _ => {
                self.ghost = None;
                self.frozen = None;
            }
        }
    }

    /// Content present (open or animating closed): mount the Layer part iff true.
    pub fn is_mounted(&self) -> bool {
        self.view().mounted
    }

    /// Imperative handle (UI-802).
    pub fn handle(&mut self) -> Handle<'_> {
        Handle { st: self }
    }

    /// Drain consumer callbacks (`onOpenChange`, `onValueChange`, …) as data.
    pub fn take_events(&mut self) -> Vec<LightboxEvent> {
        std::mem::take(&mut self.events)
    }

    /// Non-draining read of the consumer callbacks queued so far, in emit order.
    pub fn events(&self) -> &[LightboxEvent] {
        &self.events
    }

    /// Force a device profile for the platform probes (`navigator.deviceMemory` /
    /// `hardwareConcurrency`, H-01/AT-E42), or `None` for the real probes. The next poll sends it to the
    /// core's [`Environment`].
    pub fn set_device_profile(&mut self, profile: Option<crate::env::DeviceProfile>) {
        self.device_profile = profile;
        self.sent_env = None;
    }

    /// The forced device profile, if any.
    pub fn device_profile(&self) -> Option<crate::env::DeviceProfile> {
        self.device_profile
    }

    /// Dispatch several `Action`s inside one task (INT-003 row 6: `handle.close(); handle.open()` in a
    /// single event): the microtasks they queue run once, after the last action.
    pub fn actions(&mut self, actions: &[Action], tx: &mut Tx) {
        let now = self.handler_now(tx);
        match self.core.as_mut() {
            Some(core) => {
                core.actions(actions, now);
                self.flush(tx);
                tx.wake_after(Duration::ZERO);
            }
            None => self.pending_actions.extend_from_slice(actions),
        }
    }

    /// Resolve the in-flight `onBeforeOpen` (OPN-022) with the consumer's synchronous outcome.
    pub fn resolve_before_open(&mut self, result: ramka_core::BeforeOpenResult, tx: &mut Tx) {
        let now = self.handler_now(tx);
        let Some(core) = self.core.as_mut() else {
            return;
        };
        core.resolve_before_open(result, now);
        self.flush(tx);
        tx.wake_after(Duration::ZERO);
    }

    /// Parts tests without a core: render from a fixed `ViewState`.
    #[doc(hidden)]
    pub fn for_test(view: ViewState) -> Self {
        let mut s = LightboxState::new(LightboxConfig::default());
        s.core = None;
        s.lives.publish(&view);
        s.fallback_view = view;
        s
    }

    /// The published pass registry (tests and I-BIND).
    #[doc(hidden)]
    pub fn published_pass(&self) -> std::cell::Ref<'_, PassRegistry> {
        self.published.borrow()
    }

    /// Queue timed synthetic steps (lightbox-clock ms; doc-hidden harness/scene hook).
    #[doc(hidden)]
    pub fn queue_script(&mut self, steps: Vec<(f64, ScriptStep)>) {
        self.script.extend(steps);
        self.script.sort_by(|a, b| a.0.total_cmp(&b.0));
    }

    fn replay_script(&mut self, now: f64, tx: &mut Tx) {
        while self.script.first().is_some_and(|(t, _)| *t <= now) {
            let (t, step) = self.script.remove(0);
            tx.wake_after(Duration::ZERO);
            let Some(core) = self.core.as_mut() else {
                continue;
            };
            match step {
                ScriptStep::Action(a) => core.action(a, now),
                ScriptStep::Finger { phase, x, y } => {
                    let p = Point::new(x, y);
                    let target = core.hit_target(p);
                    let _ = core.input(
                        Input::Pointer(ramka_core::PointerInput {
                            phase,
                            id: 1,
                            kind: PointerKind::Touch,
                            is_primary: true,
                            button: if phase == ramka_core::PointerPhase::Move {
                                -1
                            } else {
                                0
                            },
                            x,
                            y,
                            t,
                            target,
                        }),
                        now,
                    );
                    let (tphase, touches) = match phase {
                        ramka_core::PointerPhase::Down => (ramka_core::TouchPhase::Start, 1),
                        ramka_core::PointerPhase::Move => (ramka_core::TouchPhase::Move, 1),
                        ramka_core::PointerPhase::Up => (ramka_core::TouchPhase::End, 0),
                        ramka_core::PointerPhase::Cancel => (ramka_core::TouchPhase::Cancel, 0),
                    };
                    let _ = core.input(
                        Input::Touch(ramka_core::TouchInput {
                            phase: tphase,
                            touches,
                            cancelable: true,
                            x,
                            y,
                            t,
                            target,
                        }),
                        now,
                    );
                }
            }
        }
        if !self.script.is_empty() {
            tx.wake_after(Duration::ZERO);
        }
    }

    /// The core hit test at a window point (harness/tests).
    #[doc(hidden)]
    pub fn hit_target(&self, p: Point) -> ramka_core::HitTarget {
        self.core
            .as_ref()
            .map(|c| c.hit_target(p))
            .unwrap_or_default()
    }

    /// The `Measurements` the last poll sent to core (harness/tests).
    #[doc(hidden)]
    pub fn measurements(&self) -> Option<&Measurements> {
        self.sent_measurements.as_ref()
    }

    // ── semantic activations and raw input (ICR B-CHROME-2 / B-TRIGGER-1, B-OVERLAY-3, B-THUMBS-2) ─────

    /// `LightboxCore::touch_dispatch_window` (0 without a core): ramka.dev's every-other-frame touch dispatch
    /// during a pull, always on in the binding.
    pub fn touch_dispatch_window(&self) -> f64 {
        self.core
            .as_ref()
            .map_or(0.0, |c| c.touch_dispatch_window())
    }

    /// Touch input held for the pull's next paired dispatch (not yet handled by the page; harness/tests).
    pub fn touch_input_pending(&self) -> bool {
        self.core.as_ref().is_some_and(|c| c.touch_input_pending())
    }

    /// The trigger activation about to be dispatched came from a touch tap (open morph timing).
    pub fn note_activation_touch(&mut self, touch: bool) {
        if let Some(core) = self.core.as_mut() {
            core.set_activation_touch(touch);
        }
    }

    /// Apply a part's semantic activation at the handler's clock and run its effects, or queue it when there is
    /// no core (part tests). Web: applied after the core frame that reaches its event time (web input timing).
    pub fn dispatch(&mut self, action: Action, tx: &mut Tx) {
        #[cfg(target_arch = "wasm32")]
        if self.core.is_some() && self.web_dispatch(action.clone(), tx) {
            return;
        }
        let now = self.handler_now(tx);

        match self.core.as_mut() {
            Some(core) => {
                core.action(action, now);
                self.flush(tx);
                tx.wake_after(Duration::ZERO);
            }
            None => self.pending_actions.push(action),
        }
    }

    /// Queue an action without a `Tx` (the imperative handle): applied at the start of the next `poll` round
    /// (a handler calling the handle is non-live, so that round runs in the same frame at the same clock).
    pub(crate) fn apply(&mut self, action: Action) {
        self.pending_actions.push(action);
    }

    /// Forward one DOM-shaped input now (ICR B-THUMBS-2). Returns the core's consumption flags.
    pub fn push_input(&mut self, ev: Input, tx: &mut Tx) -> ramka_core::Consumed {
        let now = self.handler_now(tx);
        let Some(core) = self.core.as_mut() else {
            return ramka_core::Consumed::default();
        };
        let c = core.input(ev, now);
        self.flush(tx);
        tx.wake_after(Duration::ZERO);
        c
    }

    fn input_all(&mut self, inputs: Vec<Input>, tx: &mut Tx) -> ramka_core::Consumed {
        let now = self.handler_now(tx);

        let mut out = ramka_core::Consumed::default();
        let Some(core) = self.core.as_mut() else {
            return out;
        };
        for ev in inputs {
            let c = core.input(ev, now);
            out.prevent_default |= c.prevent_default;
            out.stop_propagation |= c.stop_propagation;
        }
        self.flush(tx);
        // An input may start an animation after this clock's frame already ran: ask for the next frame.
        tx.wake_after(Duration::ZERO);
        out
    }

    fn hit_fn(&self) -> impl Fn(Point) -> ramka_core::HitTarget + '_ {
        move |p| self.hit_target(p)
    }

    /// Window origin of the Content element (wheel/magnify points are element-local).
    fn content_origin(&self) -> [f32; 2] {
        self.sent_measurements
            .as_ref()
            .and_then(|m| m.content)
            .map_or([0.0, 0.0], |r| [r.left as f32, r.top as f32])
    }

    /// Content's `on_drag` (PLAN §3.4): pointer (+ touch) inputs. Web: every coalesced DOM sample of the
    /// routed pointer with its own time (web input timing).
    pub fn drag(&mut self, d: &mut Drag, tx: &mut Tx) {
        if self.core.is_none() {
            return;
        }
        #[cfg(target_arch = "wasm32")]
        if self.web_drag(d, tx) {
            return;
        }
        // SPIKES S1: `tx.hovered()` is None exactly for touch; the adapter latches the kind on Down.
        let kind = if d.phase == Phase::Down {
            crate::input::pointer_kind(tx)
        } else {
            PointerKind::Mouse
        };
        let t = self.clock.map(tx.input_time(), self.handler_now(tx));
        self.input_probe = Some(("drag", t, self.handler_now(tx)));
        let mut adapter = std::mem::take(&mut self.adapter);
        let inputs = adapter.on_drag(d, kind, t, &self.hit_fn());
        self.adapter = adapter;
        self.input_all(inputs, tx);
    }

    /// The host waker (web: the raw wheel listener wakes the host so the wheel is taken in Chrome's dispatch
    /// frame). Native: unused.
    pub fn set_waker(&mut self, waker: rune::Waker) {
        #[cfg(target_arch = "wasm32")]
        if let Some(raw) = &self.web.raw {
            raw.borrow_mut().waker = Some(waker.clone());
        }
        self.waker = Some(waker);
    }

    /// Content's `on_wheel`.
    pub fn wheel(&mut self, e: WheelEvent, tx: &mut Tx) -> bool {
        if self.core.is_none() {
            return false;
        }
        // Taken by the raw wheel path already (same DOM event, delivered late by Rune).
        #[cfg(target_arch = "wasm32")]
        if self.raw_wheel_path && self.view().mounted && !e.mods.ctrl && !e.mods.shift {
            return true;
        }
        let t = self.clock.map(tx.input_time(), self.handler_now(tx));
        #[cfg(target_arch = "wasm32")]
        let t = self
            .web
            .raw
            .as_ref()
            .and_then(|raw| raw.borrow().wheel)
            .and_then(|ts| self.web_ms(ts))
            .map_or(t, |w| w.min(self.handler_now(tx)));
        self.input_probe = Some(("wheel", t, self.handler_now(tx)));
        let origin = self.content_origin();
        let mut adapter = std::mem::take(&mut self.adapter);
        let inputs = adapter.on_wheel(&e, origin, t, &self.hit_fn());
        self.adapter = adapter;
        self.input_all(inputs, tx);
        // Content is the scroll containment boundary (UI-405): the wheel never reaches the page.
        self.view().mounted
    }

    /// Content's `on_magnify`.
    pub fn magnify(&mut self, e: MagnifyEvent, tx: &mut Tx) -> bool {
        if self.core.is_none() {
            return false;
        }
        // Web: a Ctrl+wheel magnify is Rune's copy of a DOM wheel the raw wheel path feeds the core as is.
        #[cfg(target_arch = "wasm32")]
        if e.wheel && self.web.raw.is_some() && self.view().mounted {
            return true;
        }
        let t = self.clock.map(tx.input_time(), self.handler_now(tx));
        let origin = self.content_origin();
        let mut adapter = std::mem::take(&mut self.adapter);
        let inputs = adapter.on_magnify(&e, origin, t, &self.hit_fn());
        self.adapter = adapter;
        self.input_all(inputs, tx);
        // Declining would stop the rest of the pinch (SPIKES S2).
        self.view().mounted
    }

    fn key_input(&mut self, e: &KeyEvent, down: bool, tx: &mut Tx) -> bool {
        if self.core.is_none() {
            return false;
        }
        let focus = keys::focus_target_of(tx.focused());
        let t = self.clock.map(tx.input_time(), self.handler_now(tx));
        let mut ev = match self.adapter.on_key(e, down, focus, false, t) {
            Some(ev) => ev,
            None => return false,
        };
        ev.repeat = tx.key_repeat();
        let input = if down {
            Input::KeyDown(ev)
        } else {
            Input::KeyUp(ev)
        };
        #[cfg(target_arch = "wasm32")]
        if let Some(c) = self.web_key(input, tx) {
            return c.prevent_default;
        }
        let c = self.input_all(vec![input], tx);
        c.prevent_default
    }

    /// Layer's `on_key_preview` (capture phase): every key goes to the core's Content keyboard path first
    /// (UI-100…112). Returns true when the core handled it (`preventDefault`), which also stops Rune's modal
    /// dismiss for an Escape the core consumed.
    pub fn key_preview(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool {
        self.key_input(e, true, tx)
    }

    /// Layer's `on_key` (bubble phase): keys the preview path already offered are not re-sent.
    pub fn key(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool {
        let _ = (e, tx);
        false
    }

    /// ramka's focus guards for Tab inside Content where they differ from Rune's modal wrap: with the slides
    /// scroller the only Tab stop (`Slides::only_tab_stop`), Tab from Content focuses the scroller and Tab past
    /// it, like Shift+Tab, lands on Content (`tabbables[0] ?? Content`; AT-F05 live: scroller, Content,
    /// scroller, … then Content ×3). True when it moved focus.
    pub fn tab_guard(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool {
        if e.key != rune::Key::Tab || e.mods.ctrl || e.mods.alt || e.mods.cmd || e.mods.logo {
            return false;
        }
        if !self.published.borrow().only_tab_stop {
            return false;
        }
        let focused = tx.focused().map(str::to_owned);
        let on_content = focused.as_deref() == Some(keys::content());
        let on_slides = focused.as_deref() == Some(keys::slides_focus());
        if !(on_content || on_slides) {
            return false;
        }
        if !e.mods.shift && on_content {
            tx.focus(keys::slides_focus(), true);
        } else {
            tx.focus(keys::content(), true);
        }
        true
    }

    /// `AppSpec::on_key` forwarding (ICR W0-SPIKES-2): physical Control (`Key::Modifier`) → `KeyDown/KeyUp
    /// (Control)` (GES-630). Requires `App::modifier_keys()`.
    pub fn on_app_key(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool {
        if let rune::Key::Modifier { modifier, pressed } = &e.key
            && matches!(
                modifier,
                rune::Modifier::ControlLeft | rune::Modifier::ControlRight
            )
        {
            let t = self.clock.map(tx.input_time(), self.handler_now(tx));
            let ev = ramka_core::KeyInput {
                key: Key::Control,
                shift: e.mods.shift,
                ctrl: *pressed,
                meta: e.mods.logo,
                alt: e.mods.alt,
                repeat: false,
                t,
                focus: keys::focus_target_of(tx.focused()),
                focus_in_stage: false,
                handled: false,
            };
            let input = if *pressed {
                Input::KeyDown(ev)
            } else {
                Input::KeyUp(ev)
            };
            #[cfg(target_arch = "wasm32")]
            if self.web_key(input, tx).is_some() {
                return false;
            }
            self.input_all(vec![input], tx);
        }
        false
    }

    /// The page's `on_wheel` guard (ICR B-OVERLAY-4): swallow page wheels while the overlay is mounted but not
    /// yet revealed (the modal, which swallows them afterwards, is attached at reveal).
    pub fn page_wheel_guard(&self) -> bool {
        let v = self.view();
        v.mounted && !v.open
    }

    // ── poll internals ──────────────────────────────────────────────────────────────────────────────

    /// Registry, environment and measurements of the last published pass → core.
    fn sync(&mut self, now: f64) {
        let mut pass = self.published.borrow().clone();
        let mut m = self.assemble(&pass);
        if self.ghost.is_some() {
            // The ghost overlay is not the lightbox's Content (core: unmounted): no items, no overlay geometry.
            pass.items.clear();
            m.content = None;
            m.stage = None;
            m.slides = None;
            m.items.clear();
            m.strip = None;
            m.controls.clear();
            m.slides_rect = None;
            m.strip_rect = None;
        }
        let Some(core) = self.core.as_mut() else {
            return;
        };
        let env = crate::env::environment(&pass.env);
        let env = match self.device_profile {
            // AT-E42/H-01: the forced profile overrides the platform probes (`isLowEndDevice`).
            Some(profile) => Environment {
                low_end: profile.is_low_end(),
                ..env
            },
            None => env,
        };
        if self.sent_env != Some(env) {
            core.set_environment(env);
            self.sent_env = Some(env);
        }
        if self.sent_items.as_ref() != Some(&pass.items) {
            core.set_items(&pass.items);
            self.sent_items = Some(pass.items.clone());
        }
        // GES-750: per-slide Zoom props (the core ignores an unchanged set).
        core.set_zoom_parts(&pass.zoom_props);
        // Trigger registration reads the measured attachment (Root::set_triggers): measure first, and
        // re-register when a trigger's element attaches or detaches (ramka's registration effects re-run).
        let attached = |m: &Measurements| -> Vec<(ramka_core::TriggerId, bool)> {
            m.triggers.iter().map(|t| (t.id, t.attached)).collect()
        };
        let attachment_changed = self
            .sent_measurements
            .as_ref()
            .is_none_or(|old| attached(old) != attached(&m));
        if self.sent_measurements.as_ref() != Some(&m) {
            core.measure(m.clone(), now);
            self.sent_measurements = Some(m);
        }
        if self.sent_triggers.as_ref() != Some(&pass.triggers) || attachment_changed {
            core.set_triggers(&pass.triggers);
            self.sent_triggers = Some(pass.triggers.clone());
        }
    }

    /// `Measurements` from the pass layouts (`cx.layout`: unscrolled, untransformed, SPIKES S6) and the page
    /// scroll mirror (S11).
    fn assemble(&self, pass: &PassRegistry) -> Measurements {
        let layout = |key: &str| -> Option<Rect> {
            pass.layouts
                .iter()
                .find(|(k, _)| k == key)
                .and_then(|(_, r)| *r)
                .map(Rect::from_xywh)
        };
        let (offset, max) = self.page_scroll.get();
        let page_scroll = Point::new(f64::from(offset[0]), f64::from(offset[1]));
        let content = layout(keys::content());
        let viewport = layout(keys::page())
            .or(content)
            .map(|r| r.size())
            .unwrap_or_default();

        let slides_rect = layout(keys::slides());
        let slides = slides_rect.map(|port| {
            let track = layout(keys::track()).unwrap_or(port);
            let mut boxes: Vec<SlideBox> = pass
                .measure_keys
                .iter()
                .filter_map(|k| {
                    let i = k.strip_prefix("ramka/slide-")?.parse::<usize>().ok()?;
                    let r = layout(k)?;
                    // `slide.offsetLeft` (SG:26-39): from the scrollport's padding edge at scroll 0, not from
                    // the track's own box (right-aligned in an RTL scrollport, so its left is −scrollWidth +
                    // clientWidth there; core mirrors the offsets around the client width itself, DIR:54-61).
                    Some(SlideBox {
                        index: i,
                        left: r.left - port.left,
                        width: r.width,
                    })
                })
                .collect();
            boxes.sort_by_key(|b| b.index);
            SlidesMeasure {
                client_width: port.width,
                client_height: port.height,
                scroll_width: track.width.max(port.width),
                slides: boxes,
            }
        });

        let mut items: Vec<ItemMeasure> = Vec::new();
        for spec in &pass.items {
            let i = spec.index;
            if layout(&keys::item(i)).is_none() {
                continue;
            }
            let visual = pass.item_visuals.iter().find(|v| v.index == i);
            let media = layout(&keys::media(i));
            let (image_natural, image) = image_facts(visual.and_then(|v| v.image.as_ref()));
            items.push(ItemMeasure {
                index: i,
                zoom_host: layout(&keys::zoom_host(i)),
                media,
                image_natural,
                image,
                morph_target: media,
                morph_radii: visual.map_or([0.0; 4], |v| v.radii),
            });
        }

        let triggers = pass
            .triggers
            .iter()
            .map(|spec| {
                let r = layout(&keys::trigger(spec.id));
                let visual = pass.trigger_visuals.iter().find(|v| v.id == spec.id);
                let geometry = pass.trigger_geometry.iter().find(|g| g.id == spec.id);
                let (image_natural, image) = image_facts(visual.and_then(|v| v.image.as_ref()));
                TriggerMeasure {
                    id: spec.id,
                    attached: r.is_some(),
                    // The tiles live in the page scroll viewport: rendered = layout − scroll.
                    morph_rect: r.map(|r| {
                        Rect::new(
                            r.left - page_scroll.x,
                            r.top - page_scroll.y,
                            r.width,
                            r.height,
                        )
                    }),
                    morph_size: r.map(|r| r.size()),
                    morph_radii: geometry.map_or([0.0; 4], |g| g.radii),
                    scroll_margin: geometry.map(|g| g.scroll_margin).unwrap_or_default(),
                    image_natural,
                    image,
                }
            })
            .collect();

        let strip_rect = layout(keys::strip_root());
        let strip = strip_rect.map(|root| {
            let track = layout(keys::strip_track()).unwrap_or(root);
            let mut thumbs: Vec<ThumbBox> = pass
                .thumbs
                .iter()
                .filter_map(|&i| {
                    let r = layout(&keys::thumb(i))?;
                    Some(ThumbBox {
                        index: i,
                        left: r.left - track.left,
                        width: r.width,
                    })
                })
                .collect();
            thumbs.sort_by_key(|t| t.index);
            StripMeasure {
                root_client_width: root.width,
                thumbs,
            }
        });

        let controls = pass
            .controls
            .iter()
            .filter_map(|&c| layout(&keys::control(c)).map(|r| (c, r)))
            .collect();

        Measurements {
            viewport,
            page_scroll,
            page_scroll_max: Point::new(f64::from(max[0]), f64::from(max[1])),
            page_scroll_padding: pass.page_scroll_padding,
            content,
            stage: if pass.has_stage {
                layout(keys::stage())
            } else {
                None
            },
            slides,
            items,
            triggers,
            strip,
            controls,
            slides_rect,
            strip_rect,
        }
    }

    /// Run the core's effects with `tx`, collect its events, publish the Live channels.
    fn flush(&mut self, tx: &mut Tx) {
        let Some(core) = self.core.as_mut() else {
            return;
        };
        let effects = core.take_effects();
        let events = core.take_events();
        self.events.extend(events);
        self.refresh_ghost();
        let view = self.view().clone();
        for effect in effects {
            match effect {
                Effect::ScrollPageTo { x, y } => {
                    // Chrome keeps the document's scroll offset in whole CSS px (no fractional scroll
                    // offsets): ramka.dev's nearest-edge reveal of a tile 11.25 px below the fold lands on 11.
                    tx.scroll_to_instant(keys::page(), x.round() as f32, y.round() as f32);
                }
                Effect::Focus { target, visible } => {
                    let ring = visible.unwrap_or_else(|| tx.focus_visible());
                    match keys::focus_key(target) {
                        Some(key) => {
                            self.focus_asked = Some(Some(key.clone()));
                            tx.focus(key, ring);
                        }
                        None if target == FocusTarget::None => {
                            self.focus_asked = Some(None);
                            tx.blur();
                        }
                        None => {}
                    }
                }
                // Desktop Chrome parity: no haptics (docs/DECISIONS.md, Q3).
                Effect::Haptic(_) => {}
            }
        }
        self.lives.publish(&view);
    }

    /// True when the view must re-run: the published view changed outside the Live channels, or a flight is
    /// on screen (its corner radius is a per-frame commit, SPIKES S5).
    fn rebuild_needed(&mut self) -> bool {
        let view = self.view();
        let flight = view.morph.flight.is_some();
        let masked = mask_live(view);
        let changed = self.built.as_ref() != Some(&masked);
        if changed {
            self.built = Some(masked);
        }
        changed || flight
    }
}

/// `(natural size, decode state)` of a registered image.
fn image_facts(image: Option<&(rune::Pixels, Size)>) -> (Option<Size>, ImageState) {
    match image {
        Some((pixels, size)) => {
            let (w, h) = pixels.size();
            let state = if w > 0 && h > 0 {
                ImageState::Decoded
            } else {
                ImageState::Pending
            };
            (Some(*size), state)
        }
        None => (None, ImageState::Pending),
    }
}

/// The view with every field the Live channels carry set to a constant, so comparing two masked views tells
/// whether the element structure / static styling changed.
fn mask_live(view: &ViewState) -> ViewState {
    let mut v = view.clone();
    v.slides.track_translate_x = 0.0;
    v.slides.inline_position = 0.0;
    v.strip.track_x = 0.0;
    v.morph.layer_opacity = 1.0;
    v.morph.flight = None;
    v.skin.content_opacity = 0.0;
    v.skin.backdrop_opacity = 0.0;
    for item in &mut v.items {
        if let Some(z) = item.zoom.as_mut() {
            z.visual = ramka_core::Pose::IDENTITY;
        }
        if let Some(p) = item.pull.as_mut() {
            *p = ramka_core::PullTransformView::default();
        }
    }
    for t in &mut v.triggers {
        t.opacity = 1.0;
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_defaults_closed() {
        let s = LightboxState::new(LightboxConfig::default());
        assert!(!s.is_mounted());
        assert_eq!(
            s.view(),
            &LightboxCore::new(LightboxConfig::default()).view().clone()
        );
    }

    #[test]
    fn for_test_renders_given_view() {
        let v = ViewState {
            mounted: true,
            open: true,
            item_count: 3,
            ..ViewState::default()
        };
        let s = LightboxState::for_test(v.clone());
        assert!(s.is_mounted());
        assert_eq!(s.view(), &v);
    }

    mod bind {
        use ramka_core::{ItemId, LightboxConfig, TriggerId};
        use rune::{Cx, El, Env, Runtime, ScrollSpec, col, el};

        use crate::parts::{content, item, layer, media, slide, slides, trigger, zoom};
        use crate::{Lb, LightboxState, keys};

        pub struct App {
            pub lb: LightboxState,
        }

        fn view(s: &App, cx: &mut Cx<App>) -> El {
            let lb = Lb::begin(&s.lb, |s: &mut App| &mut s.lb, cx);
            let tile = trigger(&lb, TriggerId(0), ItemId::new("a"))
                .radius(8.0)
                .label("open")
                .child(el().size(200.0, 150.0))
                .build(cx);
            let page = col()
                .key(keys::page())
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .on_scroll_offset(lb.page_scroll_watch())
                .child(el().pt(100.0).pl(100.0).child(tile));
            let mut root = col().key("root").w_full().h_full().child(page);
            if s.lb.is_mounted() {
                let lbr = &lb;
                let track = slides(lbr)
                    .gap(20.0)
                    .slide(move |i, _| {
                        slide(lbr, i)
                            .width(800.0)
                            .child(
                                item(lbr, i)
                                    .id(ItemId::new(["a", "b"][i]))
                                    .child(
                                        zoom(lbr, i)
                                            .child(
                                                media(lbr, i).size(400.0, 300.0).radius(4.0).el(),
                                            )
                                            .el(),
                                    )
                                    .el(),
                            )
                            .el()
                    })
                    .build(cx);
                let c = content(&lb).label("Viewer").child(track).build(cx);
                root = root.child(layer(&lb).child(c).build(cx));
            }
            lb.finish(cx);
            root
        }

        pub fn rt() -> Runtime<App> {
            let mut cfg = LightboxConfig::default();
            cfg.root.item_ids = Some(vec![ItemId::new("a"), ItemId::new("b")]);
            let mut rt = Runtime::new(
                App {
                    lb: LightboxState::new(cfg),
                },
                view,
                (800.0, 600.0),
                Env::new(false, 1.0),
            );
            rt.poll = Some(|s, now, tx| s.lb.poll(now, tx));
            rt.check_live_only(false);
            rt.frame(0.0);
            rt.frame(0.0);
            rt
        }

        pub fn run(rt: &mut Runtime<App>, secs: f64) {
            for _ in 0..(secs * 120.0).round() as usize {
                rt.frame(1.0 / 120.0);
            }
        }

        #[test]
        fn trigger_click_opens_measures_and_handle_closes() {
            let mut rt = rt();
            let m = rt.state.lb.measurements().expect("measured").clone();
            let t = m.triggers[0];
            assert!(t.attached);
            assert_eq!(
                t.morph_rect.unwrap().to_xywh(),
                [100.0, 100.0, 200.0, 150.0]
            );
            assert_eq!(t.morph_radii, [8.0; 4]);
            assert_eq!(m.viewport.width, 800.0);
            rt.pointer_down(200.0, 175.0);
            rt.pointer_up(200.0, 175.0);
            run(&mut rt, 1.5);
            let v = rt.state.lb.view();
            assert!(v.mounted && v.open, "{v:?}");
            assert!(v.morph.flight.is_none());
            let m = rt.state.lb.measurements().unwrap();
            assert!(m.slides.is_some() && m.content.is_some());
            let media = m.items.iter().find(|i| i.index == 0).unwrap();
            assert_eq!(media.morph_radii, [4.0; 4]);
            // Fit 400×300 into 800×600: the media box fills the slide.
            assert_eq!(media.media.unwrap().to_xywh(), [0.0, 0.0, 800.0, 600.0]);
            assert_eq!(rt.presented_focus_key(), Some(keys::content()));
            let ev = rt.state.lb.take_events();
            assert!(
                ev.contains(&ramka_core::LightboxEvent::OpenChange(true)),
                "{ev:?}"
            );
            rt.update(|s, _| s.lb.handle().close());
            run(&mut rt, 1.5);
            assert!(!rt.state.lb.is_mounted());
            assert!(rt.find(keys::layer()).is_none());
        }

        #[test]
        fn open_morph_flies_from_the_tile_to_the_media() {
            let mut rt = rt();
            rt.pointer_down(200.0, 175.0);
            rt.pointer_up(200.0, 175.0);
            let mut clips = Vec::new();
            for _ in 0..90 {
                rt.frame(1.0 / 120.0);
                if let Some((r, _)) = rt.presented(keys::flight()) {
                    clips.push(r);
                }
            }
            assert!(clips.len() > 10, "{clips:?}");
            let first = clips[0];
            let last = *clips.last().unwrap();
            // Starts near the tile [100, 100, 200, 150], ends near the media [0, 0, 800, 600].
            assert!(
                (first[0] - 100.0).abs() < 30.0 && (first[2] - 200.0).abs() < 60.0,
                "{first:?}"
            );
            assert!(last[2] > 700.0, "{last:?}");
            // Monotone growth in width.
            assert!(
                clips.windows(2).all(|w| w[1][2] >= w[0][2] - 0.01),
                "{clips:?}"
            );
            run(&mut rt, 1.0);
            assert!(rt.presented(keys::flight()).is_none());
            assert!(rt.state.lb.view().open);
        }

        fn key(rt: &mut Runtime<App>, k: rune::Key) {
            rt.key(rune::KeyEvent {
                key: k,
                mods: rune::Mods::default(),
            });
            rt.frame(1.0 / 120.0);
        }

        #[test]
        fn keys_navigate_and_escape_closes_returning_focus() {
            let mut rt = rt();
            rt.pointer_down(200.0, 175.0);
            rt.pointer_up(200.0, 175.0);
            run(&mut rt, 1.5);
            assert!(rt.state.lb.view().open);
            key(&mut rt, rune::Key::Right);
            assert_eq!(rt.state.lb.view().active_index, 1);
            // UI-108: an arrow jump is instant — the track is at slide 1 in the same frame.
            let slide1 = rt.presented(&keys::slide(1)).unwrap().0;
            assert!(slide1[0].abs() < 0.5, "{slide1:?}");
            key(&mut rt, rune::Key::Left);
            assert_eq!(rt.state.lb.view().active_index, 0);
            key(&mut rt, rune::Key::Escape);
            run(&mut rt, 1.5);
            assert!(!rt.state.lb.is_mounted());
            assert_eq!(
                rt.presented_focus_key(),
                Some(keys::trigger(TriggerId(0)).as_str())
            );
        }

        #[test]
        fn mouse_drag_neither_swipes_nor_closes() {
            let mut rt = rt();
            rt.pointer_down(200.0, 175.0);
            rt.pointer_up(200.0, 175.0);
            run(&mut rt, 1.5);
            // Chrome has no mouse drag-to-scroll and pull is touch-only (`use-pull-to-dismiss.ts:449`).
            rt.pointer_move(400.0, 300.0);
            rt.pointer_down(400.0, 300.0);
            for i in 1..=10 {
                rt.pointer_move(400.0 - 30.0 * i as f32, 300.0);
                rt.frame(1.0 / 120.0);
            }
            rt.pointer_up(100.0, 300.0);
            run(&mut rt, 1.0);
            let v = rt.state.lb.view();
            assert!(v.open, "a mouse drag does not close");
            assert_eq!(v.active_index, 0);
        }
    }

    #[test]
    fn mask_ignores_live_channels_only() {
        let mut a = ViewState::default();
        let mut b = a.clone();
        b.slides.track_translate_x = -300.0;
        b.skin.content_opacity = 0.4;
        assert_eq!(mask_live(&a), mask_live(&b));
        a.active_index = 1;
        assert_ne!(mask_live(&a), mask_live(&b));
    }
}
