//! Headless acceptance harness (PLAN §4.9, SPEC-ui §12.1 H-01…H-08): device profiles (H-02), settle (H-03),
//! zoomSettled (H-04), dragBy (H-05), touchDrag (H-06), centreOf (H-07), phase recorder (H-08), scenario
//! replay (`scenario`). Drives the real demo through `rune::Runtime` with a virtual clock. Owner: **T-HARNESS**.
//!
//! Units: Rune points / f32 at this boundary; `t_ms` = elapsed virtual ms since `H::new`.
//!
//! # Shape
//!
//! ```ignore
//! let mut h = H::new(FixtureKind::Home, Device::Desktop1280);   // H-01/H-02
//! h.click("ramka/trigger-0");                                    // Playwright `trigger.click()`
//! h.settle_open();                                               // H-03
//! h.key_str("ArrowRight");
//! assert_eq!(h.active_index(), 1);
//! ```
//!
//! Everything a Playwright suite could observe is exposed either as a harness helper (rects, centres,
//! focus, roles/labels, lightbox state) or by reaching into `h.rt` (the raw `Runtime<DemoApp>`, e.g.
//! `h.rt.accessibility_json()`). Input helpers mirror `e2e/support/lightbox.ts` one for one:
//! [`H::drag_by`] = `dragBy`, [`H::touch_drag`] = `touchDrag`, [`H::zoom_settled`] = `zoomSettled`,
//! [`H::settle_open`] = `openLightbox`'s wait, [`H::centre_of`] = `centreOf`, [`PhaseRecorder`] =
//! `recordMorphPhases`/`phaseDuration`.
//!
//! Time is virtual: every frame advances the Rune clock by `DT` (1/120 s), and every helper that drives
//! input runs the frames a real browser would; no wall clock is read. Durations are therefore exact.

pub mod scenario;

use ramka::core::{MorphPhase, MorphView, Pose, PullTransformView, ViewState, ZoomView};
use ramka_demo::{DemoApp, FixtureKind};

pub use scenario::{Event as ScenarioEvent, Scenario, Trace};

// The helper surface, by group (all on `impl H`):
//
// * **Boot/time** — `H::new(kind, device)`, `H::for_scenario`, `frame`, `run_ms`, `frame_ms`,
//   `set_viewport`, `set_reduced_motion`, `set_dark`, `device`, `viewport`, `update`.
// * **Waiting** — `settle_open` (H-03), `settle_close`, `settle`, `zoom_settled` (H-04),
//   `wait_for`, `wait_ms`.
// * **Input** — `click`, `click_at`, `double_click`, `tap`, `tap_at`, `double_tap`, `key`, `key_mods`,
//   `key_str`, `key_down`, `key_up`, `key_repeat`, `control`, `drag_by` (H-05), `touch_drag` (H-06),
//   `touch`, `hover`, `pointer_move/down/up`, `cancel_pointer`, `wheel`, `pinch`.
// * **Elements** — `rect`, `rect_opt`, `centre_of` (H-07), `opacity`, `opacity_opt`, `element`,
//   `role`, `label`, `help`, `text_of`, `is_inert`, `is_focusable`, `focus_visible`, `focus_key`,
//   `accessibility`, `events`, `take_events`, `app_keys`, `key_handled`, `tooltip`.
// * **Lightbox state** — `view`, `morph`, `phase`, `present`, `open`, `layer_present`, `active_index`,
//   `item_count`, `items_mounted`, `item_visible`, `direction`, `dir`, `scroll_physical`,
//   `slides_inline`, `nav_locked`, `zoom_pose`, `zoom_screen`, `zoom_view`, `scale`, `zoomed`,
//   `zoomed_attr`, `zoom_progress`, `controls`, `zoom_in_disabled`, `zoom_out_disabled`,
//   `prev_disabled`, `next_disabled`, `pull`, `pull_progress`, `pull_phase`, `backdrop_opacity`,
//   `content_opacity`, `strip_track_x`, `strip_padding`, `scrubbing`, `strip_opacity`,
//   `chrome_opacity`, `bottom_chrome_opacity`, `counter`, `counter_text`, `caption`, `caption_text`,
//   `captions_registered`, `scroll_locked`, `trigger_opacity`, `trigger_expanded`,
//   `trigger_popup_open`, `scroll_slides`.
// * **Phases (H-08)** — `phases`, `phase_log`, `phase_duration`.
// * **Scenarios** — `replay` (PLAN §7.4), `setup_step`, `Scenario::parse/load/new/with_*`,
//   `Trace::to_jsonl/from_jsonl/series/number/last`, `scenario::expand`, `parse_key`,
//   `resolve_selector`.

/// The harness frame interval: 1/120 s (finer than ramka's 60 Hz so gesture samples land per frame).
pub const DT: f64 = 1.0 / 120.0;
/// [`DT`] in milliseconds.
pub const FRAME_MS: f64 = 1000.0 / 120.0;

/// Spacing of H-06's touch moves as Chrome delivers them. ramka's `touchDrag` sends a move, then
/// `waitForTimeout(8)`, but its non-passive touch listeners make Chrome ack each blocking `touchmove` only at
/// the next rAF-aligned dispatch: replaying the helper verbatim on ramka.dev at Pixel 7
/// (`tools/live/e2e-touchdrag.mjs`, recordings/E2E-touchdrag.json, 5 runs) the page sees one move per frame
/// (median gap 16.4 ms, 12–13 of the 14 moves delivered). An 8 ms cadence doubles the release velocity
/// (2946 vs ~1400 px/s for AT-E24's 330 px swipe) and makes a fling skip a slide Chrome stops on.
/// The longest a wheel takes to reach the scroll: its dispatch frame, two vsync frames of latency and the
/// one more frame of a wheel dispatched while the carousel scrolls (the scroller steps once per 60 Hz vsync).
pub const WHEEL_WAIT_MS: f64 = 4.0 * 1000.0 / 60.0 + 1.0;
pub const TOUCH_MOVE_MS: f64 = 1000.0 / 60.0;

/// Device profiles (H-02).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Device {
    /// 1280 × 720, DPR 1, mouse (`playwright.config.ts`'s desktop projects).
    Desktop1280,
    /// 412 × 839 (Pixel 7), scale 2.625, touch.
    Pixel7,
    /// 393 × 852 (iPhone 15), DPR 3, touch. (Playwright's iPhone 15 descriptor is 393 × 852;
    /// SPEC-ui H-02 quotes the 659 px inner height, which is the same device minus browser chrome.
    /// The stub's 852 is kept so suites get the full viewport.)
    IPhone15,
    Custom {
        width: f32,
        height: f32,
        scale: f32,
        touch: bool,
    },
}

impl Device {
    /// `[width, height]` in points (H-02).
    pub fn viewport(self) -> (f32, f32) {
        match self {
            Device::Desktop1280 => (1280.0, 720.0),
            Device::Pixel7 => (412.0, 839.0),
            Device::IPhone15 => (393.0, 852.0),
            Device::Custom { width, height, .. } => (width, height),
        }
    }
    /// Device pixel ratio (`Env::scale`).
    pub fn scale(self) -> f32 {
        match self {
            Device::Desktop1280 => 1.0,
            Device::Pixel7 => 2.625,
            Device::IPhone15 => 3.0,
            Device::Custom { scale, .. } => scale,
        }
    }
    /// Whether input arrives as touch (H-02: Pixel 7 / iPhone 15; H-01: desktop is a mouse).
    pub fn touch(self) -> bool {
        match self {
            Device::Desktop1280 => false,
            Device::Pixel7 | Device::IPhone15 => true,
            Device::Custom { touch, .. } => touch,
        }
    }
    /// A scenario's profile: `[width, height]`, `dpr`, `input == "touch"`.
    pub fn from_scenario(scenario: &Scenario) -> Device {
        Device::Custom {
            width: scenario.viewport[0],
            height: scenario.viewport[1],
            scale: if scenario.dpr > 0.0 {
                scenario.dpr
            } else {
                1.0
            },
            touch: scenario.input == "touch",
        }
    }
    /// `"Pixel 7"`-style name, for messages.
    pub fn name(self) -> &'static str {
        match self {
            Device::Desktop1280 => "Desktop 1280x720",
            Device::Pixel7 => "Pixel 7",
            Device::IPhone15 => "iPhone 15",
            Device::Custom { .. } => "custom",
        }
    }
}

/// Records morph phase changes with their virtual times (H-08).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PhaseRecorder {
    /// `(t_ms, phase)` transitions in order.
    pub changes: Vec<(f64, MorphPhase)>,
    /// Times of the frames where a morph flight first appears (its first animated frame, p = 0).
    pub flight_starts: Vec<f64>,
}

impl PhaseRecorder {
    /// The recorded sequence, e.g. `[Opening, None]`.
    pub fn sequence(&self) -> Vec<MorphPhase> {
        self.changes.iter().map(|(_, p)| *p).collect()
    }

    /// The phase in effect now (the last recorded transition, or `None`).
    pub fn current(&self) -> MorphPhase {
        self.changes.last().map_or(MorphPhase::None, |(_, p)| *p)
    }

    /// H-08: time of the first change away from `p` minus the time `p` began. `None` when `p` never ran
    /// or is still running (the reference `phaseDuration`).
    pub fn duration(&self, p: MorphPhase) -> Option<f64> {
        let start = self.changes.iter().position(|(_, q)| *q == p)?;
        let end = self.changes[start + 1..]
            .iter()
            .find(|(_, q)| *q != p)
            .map(|(t, _)| *t)?;
        Some(end - self.changes[start].0)
    }

    /// The animation's own run time inside the first phase `p`: from its first animated frame (the flight
    /// appears, p = 0) to the phase end. The phase itself also spans the frames between Chrome's View
    /// Transition capture and that frame (ramka.dev's main-thread stall on an open, `set_open_start_frames`).
    pub fn animation_duration(&self, p: MorphPhase) -> Option<f64> {
        let start = self.changes.iter().position(|(_, q)| *q == p)?;
        let begin = self.changes[start].0;
        let end = self.changes[start + 1..]
            .iter()
            .find(|(_, q)| *q != p)
            .map(|(t, _)| *t)?;
        let first = self
            .flight_starts
            .iter()
            .copied()
            .find(|t| (begin..end).contains(t))?;
        Some(end - first)
    }
}

thread_local! {
    /// Keys Rune passed to the app hook because no focused control consumed them ("unhandled").
    /// A `fn` pointer cannot capture, so the recorder lives in a thread local; tests run on their
    /// own thread.
    static APP_KEYS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// `AppSpec::on_key` replacement: records the keys that reached the app, then forwards to the demo.
fn record_app_key(s: &mut DemoApp, e: &rune::KeyEvent, tx: &mut rune::Tx) -> bool {
    APP_KEYS.with(|keys| keys.borrow_mut().push(format!("{:?}", e.key)));
    ramka_demo::app::on_key(s, e, tx)
}

/// The harness.
pub struct H {
    pub rt: rune::Runtime<DemoApp>,
    pub t_ms: f64,
    pub phases: PhaseRecorder,
    /// Commit counts per frame (perf assertions).
    pub writes: Vec<usize>,
    device: Device,
    last_phase: MorphPhase,
    last_flying: bool,
    last_commits: usize,
}

impl H {
    /// Boot a fixture (H-09) at a device profile (H-02), with capable-hardware, no-reduced-motion defaults
    /// (H-01). The two zero-time frames commit and lay the page out.
    pub fn new(kind: FixtureKind, device: Device) -> H {
        let (w, h) = device.viewport();
        // Never the developer's real `ramka-docs/prefs.json`: every harness starts on the default layout.
        ramka_demo::gallery::skin::isolate_prefs();
        let mut rt = rune::Runtime::new(
            ramka_demo::init(kind),
            ramka_demo::view,
            (w, h),
            rune::Env::new(false, device.scale()),
        );
        rt.poll = Some(ramka_demo::poll);
        rt.on_key = Some(record_app_key);
        rt.check_live_only(false);
        rt.frame(0.0);
        rt.frame(0.0);
        let last_phase = rt.state.lb.view().morph.phase;
        let last_commits = rt.stats.commits as usize;
        H {
            rt,
            t_ms: 0.0,
            phases: PhaseRecorder::default(),
            writes: Vec::new(),
            device,
            last_phase,
            last_flying: false,
            last_commits,
        }
    }

    /// Boot from a scenario's `viewport`/`dpr`/`input` (PLAN §7.4) at fixture `kind`.
    pub fn for_scenario(scenario: &Scenario, kind: FixtureKind) -> H {
        H::new(kind, Device::from_scenario(scenario))
    }

    /// The device profile.
    pub fn device(&self) -> Device {
        self.device
    }

    /// The viewport in points.
    pub fn viewport(&self) -> (f32, f32) {
        self.device.viewport()
    }

    /// One frame at the harness frame interval (1/120 s).
    pub fn frame(&mut self) {
        self.step(DT);
    }

    /// Advance the virtual clock by `ms` in whole frames (the remainder becomes a short last frame).
    pub fn run_ms(&mut self, ms: f64) {
        let mut left = ms.max(0.0);
        while left > 1e-9 {
            let dt = left.min(FRAME_MS);
            self.step(dt / 1000.0);
            left -= dt;
        }
    }

    /// One frame of `ms` virtual time.
    pub fn frame_ms(&mut self, ms: f64) {
        self.step(ms.max(1e-9) / 1000.0);
    }

    fn step(&mut self, dt: f64) -> bool {
        let animating = self.rt.frame(dt);
        self.t_ms += dt * 1000.0;
        let (phase, flying) = {
            let v = self.rt.state.lb.view();
            (v.morph.phase, v.morph.flight.is_some())
        };
        if phase != self.last_phase {
            self.phases.changes.push((self.t_ms, phase));
            self.last_phase = phase;
        }
        if flying && !self.last_flying {
            self.phases.flight_starts.push(self.t_ms);
        }
        self.last_flying = flying;
        let commits = self.rt.stats.commits as usize;
        self.writes.push(commits.saturating_sub(self.last_commits));
        self.last_commits = commits;
        animating
    }

    /// H-03: wait until Content is present, then until `transition_phase` has been non-none and returned
    /// to none — or 3000 ms elapse with no phase at all (reduced motion, no morph path).
    pub fn settle_open(&mut self) {
        let mut waited = 0.0;
        while !self.present() && waited < 3000.0 {
            self.frame();
            waited += FRAME_MS;
        }
        self.settle_phase(3000.0);
    }

    /// Wait until Content (and the closing morph ghost, MOR-051) is gone, then until no phase runs.
    pub fn settle_close(&mut self) {
        let mut waited = 0.0;
        while self.present() && waited < 5000.0 {
            self.frame();
            waited += FRAME_MS;
        }
        while self.phase() != MorphPhase::None && waited < 10_000.0 {
            self.frame();
            waited += FRAME_MS;
        }
    }

    /// `morphIdle` + `morphSettled`: run until no morph phase runs and every published observable
    /// (slides position, zoom pose, pull, strip, opacities, index, phase, the next wake) has held still
    /// for four frames. Bounded at 5 s; returns whether the lightbox came to rest.
    pub fn settle(&mut self) -> bool {
        let mut last = self.quiet_key();
        let mut quiet = 0;
        let mut waited = 0.0;
        while waited < 5000.0 {
            self.frame();
            waited += FRAME_MS;
            let key = self.quiet_key();
            if key == last {
                quiet += 1;
                if quiet >= 4 && self.phase() == MorphPhase::None {
                    return true;
                }
            } else {
                quiet = 0;
            }
            last = key;
        }
        false
    }

    /// Every observable [`H::settle`] requires to hold still, as bits.
    fn quiet_key(&self) -> Vec<u64> {
        let v = self.view();
        let mut out = Vec::with_capacity(24);
        out.push(u64::from(v.mounted));
        out.push(u64::from(v.open));
        out.push(match v.morph.phase {
            MorphPhase::None => 0,
            MorphPhase::Opening => 1,
            MorphPhase::Closing => 2,
        });
        out.push(v.active_index as u64);
        out.push(v.item_count as u64);
        out.push(v.counter.0 as u64);
        out.push(u64::from(v.strip.scrubbing));
        let mut push = |x: f64| out.push(if x.is_finite() { x.to_bits() } else { u64::MAX });
        push(v.slides.inline_position);
        push(v.slides.track_translate_x);
        push(v.strip.track_x);
        push(v.strip.pad_start);
        if let Some(item) = v.items.get(v.active_index) {
            let pose = item.zoom.map_or(Pose::IDENTITY, |z| z.visual);
            push(pose.zoom);
            push(pose.offset_x);
            push(pose.offset_y);
            let pull = item.pull.unwrap_or_default();
            push(pull.x);
            push(pull.y);
            push(pull.scale);
        }
        push(v.skin.content_opacity);
        push(v.skin.backdrop_opacity);
        push(v.morph.layer_opacity);
        push(v.content.zoom_progress.unwrap_or(f64::NAN));
        push(v.content.pull_progress.unwrap_or(f64::NAN));
        push(self.rt.wake_deadline().unwrap_or(f64::NAN));
        out
    }

    /// The H-03 phase wait: run until a phase ran and returned to none, else for `grace_ms` without one.
    fn settle_phase(&mut self, grace_ms: f64) {
        let mut saw = self.phase() != MorphPhase::None;
        let mut waited = 0.0;
        while waited < grace_ms {
            self.frame();
            waited += FRAME_MS;
            let phase = self.phase();
            if phase != MorphPhase::None {
                saw = true;
            } else if saw {
                return;
            }
        }
        // A morph that started but has not finished within the grace: keep going for its own budget.
        while saw && self.phase() != MorphPhase::None && waited < grace_ms + 5000.0 {
            self.frame();
            waited += FRAME_MS;
        }
    }

    /// H-04: run until the active zoom pose stops changing (60 ms samples, three quiet ones), returning it.
    /// Panics after 5000 ms, as the reference `zoomSettled` throws.
    pub fn zoom_settled(&mut self) -> Pose {
        let mut previous = self.zoom_pose();
        let mut stable = 0;
        let mut waited = 0.0;
        while waited < 5000.0 {
            self.run_ms(60.0);
            waited += 60.0;
            let current = self.zoom_pose();
            let same = (current.zoom - previous.zoom).abs() < 0.001
                && (current.offset_x - previous.offset_x).abs() * current.zoom.max(1.0) < 0.5
                && (current.offset_y - previous.offset_y).abs() * current.zoom.max(1.0) < 0.5;
            stable = if same { stable + 1 } else { 0 };
            previous = current;
            if stable >= 3 {
                return current;
            }
        }
        panic!("zoom transform never settled within 5000 ms");
    }

    /// Playwright's actionability scroll (`scrollIntoViewIfNeeded`, centre alignment): a page element not
    /// fully inside the viewport is scrolled to the viewport's centre (instant, clamped by the page).
    pub fn scroll_into_view(&mut self, key: &str) {
        let Some(r) = self.rect_opt(key) else { return };
        let (_, vh) = self.viewport();
        if r[1] >= 0.0 && r[1] + r[3] <= vh {
            return;
        }
        let Some(scroll) = self.rt.state.lb.measurements().map(|m| m.page_scroll.y) else {
            return;
        };
        let target = (scroll as f32 + r[1] + r[3] / 2.0 - vh / 2.0).max(0.0);
        self.rt
            .update(move |_, tx| tx.scroll_to_instant(ramka::keys::page(), 0.0, target));
        self.frame();
    }

    /// Click the centre of the element keyed `key` (mouse: move, down, up in one frame), scrolled into view
    /// first like Playwright's `click`.
    pub fn click(&mut self, key: &str) {
        self.scroll_into_view(key);
        let at = self.centre_of(key);
        self.click_at(at[0], at[1]);
    }

    /// Click at a window point.
    pub fn click_at(&mut self, x: f32, y: f32) {
        self.rt.pointer_move(x, y);
        self.rt.pointer_down(x, y);
        self.rt.pointer_up(x, y);
        self.frame();
    }

    /// Double-click the centre of `key` (two clicks a frame apart, inside Rune's 500 ms interval).
    pub fn double_click(&mut self, key: &str) {
        self.scroll_into_view(key);
        let at = self.centre_of(key);
        self.click_at(at[0], at[1]);
        self.click_at(at[0], at[1]);
    }

    /// Tap the centre of the element keyed `key` with a real touch sequence (Playwright `tap`).
    pub fn tap(&mut self, key: &str) {
        self.scroll_into_view(key);
        let at = self.centre_of(key);
        self.tap_at(at[0], at[1]);
    }

    /// Tap at a window point: touch down + up in one frame.
    pub fn tap_at(&mut self, x: f32, y: f32) {
        self.touch(1, rune::TouchPhase::Started, x, y);
        self.touch(1, rune::TouchPhase::Ended, x, y);
        self.frame();
    }

    /// Double-tap at the centre of `key` (two taps a frame apart).
    pub fn double_tap(&mut self, key: &str) {
        let at = self.centre_of(key);
        self.tap_at(at[0], at[1]);
        self.tap_at(at[0], at[1]);
    }

    /// Press a key (down + up, then a frame).
    pub fn key(&mut self, k: rune::Key) {
        self.key_mods(k, rune::Mods::default());
    }

    /// Press a key with modifiers (down + up, then a frame).
    pub fn key_mods(&mut self, k: rune::Key, mods: rune::Mods) {
        self.rt.key(rune::KeyEvent {
            key: k.clone(),
            mods,
        });
        self.rt.key_up(rune::KeyEvent { key: k, mods });
        self.frame();
    }

    /// Press a key named as in a scenario (`"ArrowRight"`, `"Shift+Tab"`, `"+"`, `" "`, `"Escape"`).
    pub fn key_str(&mut self, name: &str) {
        let (key, mods) = parse_key(name);
        self.key_mods(key, mods);
    }

    /// Key-down only (physical Control tracking, held buttons).
    pub fn key_down(&mut self, k: rune::Key, mods: rune::Mods) {
        self.rt.key(rune::KeyEvent { key: k, mods });
        self.frame();
    }

    /// Key-up only.
    pub fn key_up(&mut self, k: rune::Key, mods: rune::Mods) {
        self.rt.key_up(rune::KeyEvent { key: k, mods });
        self.frame();
    }

    /// Press `name` `count` times, `interval_ms` apart, flagged as auto-repeat after the first
    /// (UI-110, `tools/live`'s `key_repeat`).
    pub fn key_repeat(&mut self, name: &str, count: usize, interval_ms: f64) {
        let (key, mods) = parse_key(name);
        for i in 0..count.max(1) {
            let event = rune::KeyEvent {
                key: key.clone(),
                mods,
            };
            if i == 0 {
                self.rt.key(event);
            } else {
                self.rt.repeat_key(event);
            }
            self.frame_ms(interval_ms);
        }
        self.rt.key_up(rune::KeyEvent { key, mods });
        self.frame();
    }

    /// Physical Control down/up (GES-630; `keyboard.down('Control')` in the reference suite).
    pub fn control(&mut self, down: bool) {
        self.rt.set_modifier_keys(true);
        self.rt.key(rune::KeyEvent {
            key: rune::Key::Modifier {
                modifier: rune::Modifier::ControlLeft,
                pressed: down,
            },
            mods: rune::Mods::default(),
        });
        self.frame();
    }

    /// H-05 mouse drag: move to `from`, button down, 12 equal moves to `from + d` (one per frame), up.
    pub fn drag_by(&mut self, from: [f32; 2], d: [f32; 2]) {
        self.rt.pointer_move(from[0], from[1]);
        self.rt.pointer_down(from[0], from[1]);
        for i in 1..=12 {
            let u = i as f32 / 12.0;
            self.rt.pointer_move(from[0] + d[0] * u, from[1] + d[1] * u);
            self.frame();
        }
        self.rt.pointer_up(from[0] + d[0], from[1] + d[1]);
        self.frame();
    }

    /// H-06 touch drag: down at `from`; 14 moves to `from + d·k/14`, one per 60 Hz frame
    /// ([`TOUCH_MOVE_MS`]), each awaited until the page handled it ([`H::await_touch_ack`]); up at `from + d`
    /// (pointer type touch).
    pub fn touch_drag(&mut self, from: [f32; 2], d: [f32; 2]) {
        self.touch(1, rune::TouchPhase::Started, from[0], from[1]);
        self.frame();
        for k in 1..=14 {
            let u = k as f32 / 14.0;
            self.touch(
                1,
                rune::TouchPhase::Moved,
                from[0] + d[0] * u,
                from[1] + d[1] * u,
            );
            self.frame_ms(TOUCH_MOVE_MS);
            self.await_touch_ack();
        }
        self.touch(1, rune::TouchPhase::Ended, from[0] + d[0], from[1] + d[1]);
        self.frame();
        self.await_touch_ack();
    }

    /// `touchDrag` awaits every `Input.dispatchTouchEvent`: Chrome acks a touch event only once the page has
    /// handled it, and during a pull ramka.dev handles touch input every other frame (the binding's default
    /// `set_pull_touch_cadence`). Run 60 Hz frames until no touch input is held for that dispatch (≤ 10).
    pub fn await_touch_ack(&mut self) {
        for _ in 0..10 {
            if !self.rt.state.lb.touch_input_pending() {
                return;
            }
            self.frame_ms(TOUCH_MOVE_MS);
        }
    }

    /// One finger event at a window point (`rt.touch` with the harness clock).
    pub fn touch(&mut self, id: u64, phase: rune::TouchPhase, x: f32, y: f32) {
        self.rt.touch(id, phase, x, y, self.t_ms / 1000.0);
    }

    /// Move the pointer to a window point (hover), then a frame.
    pub fn hover(&mut self, at: [f32; 2]) {
        self.rt.pointer_move(at[0], at[1]);
        self.frame();
    }

    /// Pointer move without a frame (the caller frames): part of a hand-written press/drag script.
    pub fn pointer_move(&mut self, at: [f32; 2]) {
        self.rt.pointer_move(at[0], at[1]);
    }

    /// Pointer down without a frame (AT-B05's press, drag onto the scrim, release).
    pub fn pointer_down(&mut self, at: [f32; 2]) {
        self.rt.pointer_down(at[0], at[1]);
    }

    /// Pointer up without a frame.
    pub fn pointer_up(&mut self, at: [f32; 2]) {
        self.rt.pointer_up(at[0], at[1]);
    }

    /// Cancel the current pointer gesture (pointercancel, GES-206).
    pub fn cancel_pointer(&mut self) {
        self.rt.cancel_pointer();
        self.frame();
    }

    /// A mouse-wheel event at `at` with DOM signs (`dx`/`dy` as `page.mouse.wheel`), then a frame.
    /// `ctrl` sets the DOM `ctrlKey` (the zoom engine's ctrl+wheel path, AT-E13).
    /// A precise wheel, then the frames until Chrome shows it: ramka's non-passive listener makes it a
    /// rAF-aligned main-thread event whose scroll lands two frames after its dispatch frame (LIVE-MEASUREMENTS
    /// §1.7; at most [`WHEEL_WAIT_MS`]), plus one frame for a scroll-derived index commit (GES-120).
    pub fn wheel(&mut self, at: [f32; 2], dx: f32, dy: f32, ctrl: bool) {
        self.wheel_only(at, dx, dy, ctrl);
        if dx == 0.0 || ctrl {
            // Pull and pinch wheels are handled by ramka's own listeners in their dispatch frame.
            self.frame();
            return;
        }
        self.wait_wheel_scroll();
        self.frame();
    }

    /// Frames until the slides jump (the wheel reached the scroll, not a snap tail), at most [`WHEEL_WAIT_MS`].
    pub fn wait_wheel_scroll(&mut self) {
        let p0 = self.slides_inline();
        let mut waited = 0.0;
        while waited < WHEEL_WAIT_MS {
            self.frame();
            waited += FRAME_MS;
            if (self.slides_inline() - p0).abs() > 0.5 {
                break;
            }
        }
    }

    /// [`H::wheel`] without the trailing frame (scenario replay's event pump drives frames).
    pub fn wheel_only(&mut self, at: [f32; 2], dx: f32, dy: f32, ctrl: bool) {
        self.rt.wheel_event(
            rune::WheelEvent::new(-dx, -dy)
                .at(at[0], at[1])
                .mods(rune::Mods {
                    ctrl,
                    ..rune::Mods::default()
                })
                .precise(true),
        );
    }

    /// A pinch about `at` scaling by `scale` over `steps` frames.
    ///
    /// Touch devices get two real fingers spreading symmetrically (Rune's two-finger recogniser, which the
    /// binding adapts to a touch pinch); mouse/trackpad devices get a trackpad pinch (Chromium's synthetic
    /// ctrl+wheel, `MagnifyEvent`).
    pub fn pinch(&mut self, at: [f32; 2], scale: f32, steps: u32) {
        let steps = steps.max(1);
        if self.device.touch() {
            let span0 = 100.0_f32;
            let span1 = (span0 * scale.max(0.05)).max(20.0);
            self.touch(1, rune::TouchPhase::Started, at[0] - span0 / 2.0, at[1]);
            self.touch(2, rune::TouchPhase::Started, at[0] + span0 / 2.0, at[1]);
            self.frame();
            for i in 1..=steps {
                let span = span0 + (span1 - span0) * i as f32 / steps as f32;
                self.touch(1, rune::TouchPhase::Moved, at[0] - span / 2.0, at[1]);
                self.touch(2, rune::TouchPhase::Moved, at[0] + span / 2.0, at[1]);
                self.frame_ms(8.0);
            }
            self.touch(2, rune::TouchPhase::Ended, at[0] + span1 / 2.0, at[1]);
            self.touch(1, rune::TouchPhase::Ended, at[0] - span1 / 2.0, at[1]);
            self.frame();
        } else {
            let step = f64::from(scale.max(0.05)).powf(1.0 / f64::from(steps)) - 1.0;
            for i in 0..steps {
                let phase = if i == 0 {
                    rune::GesturePhase::Began
                } else {
                    rune::GesturePhase::Moved
                };
                self.rt.magnify_event(
                    rune::MagnifyEvent::new(step as f32)
                        .at(at[0], at[1])
                        .phase(phase),
                );
                self.frame();
            }
            self.rt.magnify_event(
                rune::MagnifyEvent::new(0.0)
                    .at(at[0], at[1])
                    .phase(rune::GesturePhase::Ended),
            );
            self.frame();
        }
    }

    /// H-07: centre of the element's presented rect.
    pub fn centre_of(&self, key: &str) -> [f32; 2] {
        let rect = self.rect(key);
        [rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0]
    }

    /// Presented rect `[x, y, w, h]` (transforms, slides track translate and scroll included).
    pub fn rect(&self, key: &str) -> [f32; 4] {
        self.rt
            .presented(key)
            .unwrap_or_else(|| panic!("element {key:?} is not presented"))
            .0
    }

    /// Presented rect, or `None` when the element is absent (exiting elements count as absent to `find`;
    /// `presented` still reads them, so this is the "is it on screen" probe).
    pub fn rect_opt(&self, key: &str) -> Option<[f32; 4]> {
        self.rt.presented(key).map(|(rect, _)| rect)
    }

    /// Effective opacity (ancestors included).
    pub fn opacity(&self, key: &str) -> f32 {
        self.rt
            .presented(key)
            .unwrap_or_else(|| panic!("element {key:?} is not presented"))
            .1
    }

    /// Effective opacity, or `None` when absent.
    pub fn opacity_opt(&self, key: &str) -> Option<f32> {
        self.rt.presented(key).map(|(_, opacity)| opacity)
    }

    /// The inspected element keyed `key` (role, label, help, focused, focus_visible, inert, text, radius,
    /// fill …). `None` when absent or exiting.
    pub fn element(&self, key: &str) -> Option<rune::ElementInfo> {
        self.rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
    }

    /// Accessibility role (`"button"`, `"dialog"`, `"tab"`, …).
    pub fn role(&self, key: &str) -> Option<&'static str> {
        self.element(key).map(|e| e.role)
    }

    /// Accessible name.
    pub fn label(&self, key: &str) -> Option<String> {
        self.element(key).and_then(|e| e.label)
    }

    /// Tooltip / accessibility help text.
    pub fn help(&self, key: &str) -> Option<String> {
        self.element(key).and_then(|e| e.help)
    }

    /// Rendered text (text elements only).
    pub fn text_of(&self, key: &str) -> Option<String> {
        self.element(key).and_then(|e| e.text)
    }

    /// Whether the element is inert (inactive slides are).
    pub fn is_inert(&self, key: &str) -> bool {
        self.element(key).is_some_and(|e| e.inert)
    }

    /// Whether the element is focusable.
    pub fn is_focusable(&self, key: &str) -> bool {
        self.element(key).is_some_and(|e| e.focusable)
    }

    /// Whether the focus ring is drawn on the focused element (`focus.visible`, UI-207).
    pub fn focus_visible(&self) -> bool {
        self.focus_key()
            .and_then(|key| self.element(&key))
            .is_some_and(|e| e.focus_visible)
    }

    /// The accessibility tree as JSON (`rt.accessibility_json`, AT-A01).
    pub fn accessibility(&self) -> serde_json::Value {
        self.rt.accessibility_json()
    }

    /// The last published lightbox view (SWE-001 observables).
    pub fn view(&self) -> &ViewState {
        self.rt.state.lb.view()
    }

    /// The morph view (phase, preset, crossfade, layer opacity, flight).
    pub fn morph(&self) -> &MorphView {
        &self.view().morph
    }

    /// Current morph phase (`transition_phase`).
    pub fn phase(&self) -> MorphPhase {
        self.view().morph.phase
    }

    /// Content present (open or animating closed, ghost included).
    pub fn present(&self) -> bool {
        self.view().mounted
    }

    /// Content `open`.
    pub fn open(&self) -> bool {
        self.view().open
    }

    /// Whether the modal layer is in the tree (AT-E22's "no portal host").
    pub fn layer_present(&self) -> bool {
        self.rt.find(ramka::keys::layer()).is_some()
    }

    /// Active slide index.
    pub fn active_index(&self) -> usize {
        self.view().active_index
    }

    /// Registered item count.
    pub fn item_count(&self) -> usize {
        self.view().item_count
    }

    /// Mounted item count (the preload window, AT-E04).
    pub fn items_mounted(&self) -> usize {
        self.view().items.iter().filter(|item| item.visible).count()
    }

    /// `slides.direction` (`forward`/`backward`).
    pub fn direction(&self) -> ramka::core::NavDirection {
        self.view().direction
    }

    /// `slides.scroll_physical`: the physical `scrollLeft` the track translate stands for, `0` at the
    /// inline-start edge, `+p` in LTR and negative in RTL (the track moves by `−scrollLeft`).
    pub fn scroll_physical(&self) -> f64 {
        -self.view().slides.track_translate_x
    }

    /// `slides.inline_position`.
    pub fn slides_inline(&self) -> f64 {
        self.view().slides.inline_position
    }

    /// Whether a user scroll/fling locks navigation (UI-003).
    pub fn nav_locked(&self) -> bool {
        self.view().nav_locked
    }

    /// The active item's zoom wrapper pose as published (`ZoomView::visual`, core `Pose`: `zoom` and
    /// **content** offsets). Screen x/y = `zoom·offset` — see [`H::zoom_screen`].
    pub fn zoom_pose(&self) -> Pose {
        self.zoom_view().map_or(Pose::IDENTITY, |z| z.visual)
    }

    /// The active item's zoom screen transform `[scale, x, y]` as the reference `zoomTransform` reads it
    /// (`matrix(a, e, f)`: `x = zoom·offset_x`, `y = zoom·offset_y`).
    pub fn zoom_screen(&self) -> [f64; 3] {
        let pose = self.zoom_pose();
        [
            pose.zoom,
            pose.zoom * pose.offset_x,
            pose.zoom * pose.offset_y,
        ]
    }

    /// The active item's zoom view (committed state + visual pose), `None` before a Zoom part mounts.
    pub fn zoom_view(&self) -> Option<ZoomView> {
        let index = self.active_index();
        self.view().items.get(index).and_then(|item| item.zoom)
    }

    /// Active slide zoom scale (1 when unzoomed / absent).
    pub fn scale(&self) -> f64 {
        self.zoom_pose().zoom
    }

    /// `content.zoomed`.
    pub fn zoomed(&self) -> bool {
        self.view().content.zoomed
    }

    /// Active slide zoom-in zoomed attribute (`data-zoom`).
    pub fn zoomed_attr(&self) -> bool {
        self.zoom_view().is_some_and(|z| z.data_zoom)
    }

    /// `--lightbox-zoom-progress`.
    pub fn zoom_progress(&self) -> Option<f64> {
        self.view().content.zoom_progress
    }

    /// The active item's pull-to-dismiss transform, `None` when the fixture has no pull.
    pub fn pull(&self) -> Option<PullTransformView> {
        let index = self.active_index();
        self.view().items.get(index).and_then(|item| item.pull)
    }

    /// `--lightbox-pull-progress`.
    pub fn pull_progress(&self) -> Option<f64> {
        self.view().content.pull_progress
    }

    /// `content.pulling`, `content.pull_snapping`, `content.pull_dismissing`.
    pub fn pull_phase(&self) -> (bool, bool, bool) {
        let content = &self.view().content;
        (
            content.pulling,
            content.pull_snapping,
            content.pull_dismissing,
        )
    }

    /// Backdrop opacity (`1 − 0.6·pull` when pulling, UI-607).
    pub fn backdrop_opacity(&self) -> f64 {
        self.view().skin.backdrop_opacity
    }

    /// Content opacity (`Backdrop`/`Content` 360 ms fades, PLAN §4.10).
    pub fn content_opacity(&self) -> f64 {
        self.view().skin.content_opacity
    }

    /// The strip track's physical translateX.
    pub fn strip_track_x(&self) -> f64 {
        self.view().strip.track_x
    }

    /// `strip.scrubbing`.
    pub fn scrubbing(&self) -> bool {
        self.view().strip.scrubbing
    }

    /// `(current, total)` of the counter.
    pub fn counter(&self) -> (usize, usize) {
        self.view().counter
    }

    /// The counter text as the Counter part shows it (e.g. `"1 of 14"`), when the part is mounted.
    pub fn counter_text(&self) -> Option<String> {
        self.text_of(ramka::keys::counter())
    }

    /// The caption text as the Caption part shows it.
    pub fn caption_text(&self) -> Option<String> {
        self.text_of(ramka::keys::caption())
    }

    /// The caption the core publishes for the active item (no ellipsis involved).
    pub fn caption(&self) -> Option<String> {
        self.view().caption.as_ref().map(|c| c.to_string())
    }

    /// The lightbox's `dir` (UI-001 `slides.direction`'s sibling; RTL-001).
    pub fn dir(&self) -> ramka::core::Dir {
        self.view().dir
    }

    /// Control enablement (`zoom_in.disabled`, `prev.disabled`, …, AT-E08/AT-B01).
    pub fn controls(&self) -> ramka::core::ControlsView {
        self.view().controls
    }

    /// `zoom_in.disabled`.
    pub fn zoom_in_disabled(&self) -> bool {
        self.controls().zoom_in_disabled
    }

    /// `zoom_out.disabled`.
    pub fn zoom_out_disabled(&self) -> bool {
        self.controls().zoom_out_disabled
    }

    /// `prev.disabled`.
    pub fn prev_disabled(&self) -> bool {
        self.controls().prev_disabled
    }

    /// `next.disabled`.
    pub fn next_disabled(&self) -> bool {
        self.controls().next_disabled
    }

    /// At least one item registered a caption (`caption.has_caption`, UI-451).
    pub fn captions_registered(&self) -> bool {
        self.view().captions_registered
    }

    /// Strip midline padding `(pad_start, pad_end)` (UI-501, AT-T01).
    pub fn strip_padding(&self) -> (f64, f64) {
        // What the reference reads (`getComputedStyle(track).paddingInline*`): the padding the track is
        // drawn with, from the presented track and end-thumb boxes; core's `StripView` when no thumbs.
        let n = self.item_count();
        let rects = n.checked_sub(1).and_then(|last| {
            Some((
                self.rect_opt(ramka::keys::strip_track())?,
                self.rect_opt(&ramka::keys::thumb(0))?,
                self.rect_opt(&ramka::keys::thumb(last))?,
            ))
        });
        let Some((track, first, last)) = rects else {
            let strip = self.view().strip;
            return (strip.pad_start, strip.pad_end);
        };
        let right = |r: [f32; 4]| f64::from(r[0] + r[2]);
        let left = |r: [f32; 4]| f64::from(r[0]);
        let (start, end) = match self.dir() {
            ramka::core::Dir::Ltr => (left(first) - left(track), right(track) - right(last)),
            ramka::core::Dir::Rtl => (right(track) - right(first), left(last) - left(track)),
        };
        // Layout is in f32 points; the padding is a CSS length, so snap the float noise.
        let snap = |v: f64| (v * 1000.0).round() / 1000.0;
        (snap(start), snap(end))
    }

    /// A registered trigger's `expanded` flag (AT-A02).
    pub fn trigger_expanded(&self, index: usize) -> Option<bool> {
        self.view().triggers.get(index).map(|t| t.expanded)
    }

    /// A registered trigger's `popup_open` flag (AT-A02).
    pub fn trigger_popup_open(&self, index: usize) -> Option<bool> {
        self.view().triggers.get(index).map(|t| t.popup_open)
    }

    /// Whether item `index` is mounted (ITM-002).
    pub fn item_visible(&self, index: usize) -> bool {
        self.view().items.get(index).is_some_and(|i| i.visible)
    }

    /// The visible tooltip `(text, rect)`, if any (`El::help`, AT-H10).
    pub fn tooltip(&self) -> Option<(String, [f32; 4])> {
        self.rt
            .help_tooltip()
            .map(|(text, rect)| (text.to_string(), rect))
    }

    /// Set the Slides inline position to `x` with one pixel-precise wheel of the exact delta (the
    /// desktop trackpad model applies a wheel 1:1 before any snap), then run one frame — AT-T02's
    /// "set the slide scroll to halfway without settling". Direction-aware (`inline_axis_sign`).
    pub fn scroll_slides(&mut self, x: f64) {
        let delta =
            (x - self.slides_inline()) * ramka::core::direction::inline_axis_sign(self.dir());
        let rect = self.rect(ramka::keys::slides());
        let at = [rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0];
        self.hover(at);
        self.wheel_only(at, delta as f32, 0.0, false);
        self.wait_wheel_scroll();
    }

    /// The input markers Rune has logged since the last [`H::take_events`] (`key …`, `page …` for a
    /// key no control consumed, `press …`, `drag …`). Headless native runs log them.
    pub fn events(&self) -> &[String] {
        &self.rt.events
    }

    /// Drain the input markers (`runtime.rs: events`), e.g. to assert a key fell through to the
    /// platform: a `page …` marker means no lightbox control consumed it (AT-K02/AT-K05).
    pub fn take_events(&mut self) -> Vec<String> {
        std::mem::take(&mut self.rt.events)
    }

    /// Keys Rune passed to the app hook because no control consumed them, since the last
    /// [`H::clear_app_keys`] (AT-K02/AT-K05's "not handled"). Physical Control also arrives here.
    pub fn app_keys(&self) -> Vec<String> {
        APP_KEYS.with(|keys| keys.borrow().clone())
    }

    /// Clear [`H::app_keys`] (call before a key to test whether it falls through).
    pub fn clear_app_keys(&mut self) {
        APP_KEYS.with(|keys| keys.borrow_mut().clear());
    }

    /// Press `name` and report whether the lightbox consumed it (`false` = it reached the app hook).
    pub fn key_handled(&mut self, name: &str) -> bool {
        self.clear_app_keys();
        self.key_str(name);
        self.app_keys().is_empty()
    }

    /// `page.scroll_locked`.
    pub fn scroll_locked(&self) -> bool {
        self.view().scroll_locked
    }

    /// A registered trigger's hide opacity (TRG-020…022).
    pub fn trigger_opacity(&self, index: usize) -> Option<f64> {
        self.view().triggers.get(index).map(|t| t.opacity)
    }

    /// The demo skin's top chrome opacity (hideable while zoomed/pulling, UI-621/623).
    pub fn chrome_opacity(&self) -> f32 {
        let md = self.device.viewport().0 >= 768.0;
        self.rt.state.skin.top_chrome(md).opacity
    }

    /// The demo skin's bottom chrome opacity (placard, strip dock, layout toggle).
    pub fn bottom_chrome_opacity(&self) -> f32 {
        self.rt.state.skin.bottom_chrome().opacity
    }

    /// The demo's strip opacity (UI-620).
    pub fn strip_opacity(&self) -> f32 {
        self.rt.state.skin.strip_opacity()
    }

    /// The focused element's authored key (`focus.key`, UI-001).
    pub fn focus_key(&self) -> Option<String> {
        self.rt.presented_focus_key().map(str::to_owned)
    }

    /// H-08: how long phase `p` ran (first change away minus when it began).
    pub fn phase_duration(&self, p: MorphPhase) -> Option<f64> {
        self.phases.duration(p)
    }

    /// [`PhaseRecorder::animation_duration`].
    pub fn animation_duration(&self, p: MorphPhase) -> Option<f64> {
        self.phases.animation_duration(p)
    }

    /// The recorded phase sequence (`[Opening, None]` for a completed open).
    pub fn phase_log(&self) -> Vec<MorphPhase> {
        self.phases.sequence()
    }

    /// Resize the window (AT-E06/E07, AT-H03): sets the viewport and runs one frame.
    pub fn set_viewport(&mut self, width: f32, height: f32, scale: f32) {
        self.device = Device::Custom {
            width,
            height,
            scale,
            touch: self.device.touch(),
        };
        self.rt.set_viewport((width, height), scale);
        self.frame();
    }

    /// Toggle the system reduced-motion preference, then rebuild (`H-01`: off by default).
    pub fn set_reduced_motion(&mut self, on: bool) {
        self.rt.set_system_reduced_motion(on);
        self.rt.invalidate();
        self.frame();
    }

    /// System dark mode (`ui_1515`).
    pub fn set_dark(&mut self, dark: bool) {
        self.rt.set_system_dark(dark);
        self.rt.invalidate();
        self.frame();
    }

    /// Imperative handle call under `rt.update` (F-RTL-HANDLE, UI-005): `f` gets the app state.
    pub fn update<R>(&mut self, f: impl FnOnce(&mut DemoApp) -> R) -> R {
        let mut out = None;
        self.rt.update(|s, _| out = Some(f(s)));
        out.expect("update ran")
    }

    /// Dispatch several semantic actions inside **one task** (INT-003 row 6: `handle.close();
    /// handle.open()` in a single event), then run the frame they caused.
    pub fn actions(&mut self, actions: &[ramka::core::Action]) {
        self.rt.update(|s, tx| s.lb.actions(actions, tx));
        self.frame();
    }

    /// Resolve the in-flight `onBeforeOpen` (OPN-022, AT-L18) with the consumer's synchronous outcome.
    pub fn resolve_before_open(&mut self, result: ramka::core::BeforeOpenResult) {
        self.rt.update(|s, tx| s.lb.resolve_before_open(result, tx));
        self.frame();
    }

    /// Consumer callbacks queued since the last drain, in emit order (non-draining; AT-L orders).
    pub fn lightbox_events(&self) -> &[ramka::core::LightboxEvent] {
        self.rt.state.lb.events()
    }

    /// Drain the consumer callbacks (`onOpenChange`, `onValueChange`, …) in emit order.
    pub fn take_lightbox_events(&mut self) -> Vec<ramka::core::LightboxEvent> {
        self.rt.state.lb.take_events()
    }

    /// Force a device profile (H-01/AT-E42) or `None` for the real platform probes.
    pub fn set_device_profile(&mut self, profile: Option<ramka::DeviceProfile>) {
        self.update(move |s| s.lb.set_device_profile(profile));
        self.frame();
    }

    /// Run frames until `cond` holds, for at most `max_frames`. Returns whether it held.
    pub fn wait_for(&mut self, max_frames: usize, cond: impl Fn(&H) -> bool) -> bool {
        if cond(self) {
            return true;
        }
        for _ in 0..max_frames {
            self.frame();
            if cond(self) {
                return true;
            }
        }
        false
    }

    /// Run virtual time until `cond` holds, for at most `max_ms`. Returns whether it held.
    pub fn wait_ms(&mut self, max_ms: f64, cond: impl Fn(&H) -> bool) -> bool {
        if cond(self) {
            return true;
        }
        let frames = (max_ms / FRAME_MS).ceil().max(1.0) as usize;
        self.wait_for(frames, cond)
    }

    /// Open the fixture's trigger `index` and settle (the reference `openLightbox`): a click on mouse
    /// devices, a tap on touch devices, then H-03.
    pub fn open_at(&mut self, index: usize) {
        let key = ramka::keys::trigger(ramka::core::TriggerId(index as u64));
        if self.device.touch() {
            self.tap(&key);
        } else {
            self.click(&key);
        }
        self.settle_open();
    }

    /// Load `ramka::keys::` helpers for tests that reach into the runtime directly.
    pub fn keys(&self) -> Keys {
        Keys
    }

    /// Replay a scenario (same JSON as `tools/live`, PLAN §7.4) and return the trace.
    ///
    /// Setup steps run first, then one record is emitted per frame with `t` in ms since the first input,
    /// until `duration_ms`. Steps are delivered at frame boundaries whose time has arrived (within one
    /// 1/120 s frame, well inside the 16.7 ms tolerance of PLAN §7.4.4).
    ///
    /// State is not reset: replay each scenario on a fresh harness ([`H::for_scenario`]). The fixture is
    /// the one this harness booted (scenarios may name it in a `"fixture"` field, ignored here).
    pub fn replay(&mut self, scenario: &Scenario) -> Trace {
        if (scenario.viewport[0], scenario.viewport[1]) != self.device.viewport()
            || scenario.dpr != self.device.scale()
        {
            let (w, h) = (scenario.viewport[0], scenario.viewport[1]);
            self.set_viewport(
                w,
                h,
                if scenario.dpr > 0.0 {
                    scenario.dpr
                } else {
                    1.0
                },
            );
        }
        for step in &scenario.setup {
            self.setup_step(step);
        }
        let events = scenario::expand(scenario);
        let mut trace = Trace::default();
        let t0 = self.t_ms;
        let mut i = 0;
        while i < events.len() && events[i].t <= 1e-9 {
            self.dispatch(&events[i].event);
            i += 1;
        }
        while self.t_ms - t0 < scenario.duration_ms {
            self.frame();
            trace.push(self.sample(&scenario.sample, self.t_ms - t0));
            let now = self.t_ms - t0;
            while i < events.len() && events[i].t <= now + 1e-9 {
                self.dispatch(&events[i].event);
                i += 1;
            }
        }
        trace
    }

    /// One `setup` entry (`{open}`, `{wait}`, `{wait_ms}`, `{key}`, `{hover}`, `{click_sel}`,
    /// `{scroll_page}`; `eval`/`goto`/`reload` are no-ops headless).
    pub fn setup_step(&mut self, step: &serde_json::Value) {
        let Some(obj) = step.as_object() else { return };
        if let Some(index) = obj.get("open").and_then(serde_json::Value::as_u64) {
            self.open_at(index as usize);
        } else if let Some(wait) = obj.get("wait").and_then(serde_json::Value::as_str) {
            match wait {
                "settled" | "settle" => {
                    self.settle();
                }
                "open" => self.settle_open(),
                "closed" | "close" => self.settle_close(),
                _ => {
                    self.settle();
                }
            }
        } else if let Some(ms) = obj.get("wait_ms").and_then(serde_json::Value::as_f64) {
            self.run_ms(ms);
        } else if let Some(key) = obj.get("key").and_then(serde_json::Value::as_str) {
            self.key_str(key);
        } else if let Some(hover) = obj.get("hover").and_then(serde_json::Value::as_array) {
            let x = hover
                .first()
                .and_then(serde_json::Value::as_f64)
                .unwrap_or(0.0);
            let y = hover
                .get(1)
                .and_then(serde_json::Value::as_f64)
                .unwrap_or(0.0);
            self.hover([x as f32, y as f32]);
        } else if let Some(sel) = obj.get("click_sel").and_then(serde_json::Value::as_str) {
            if let Some(key) = resolve_selector(sel) {
                if self.device.touch() {
                    self.tap(&key);
                } else {
                    self.click(&key);
                }
                self.frame();
            }
        } else if let Some(y) = obj.get("scroll_page").and_then(serde_json::Value::as_f64) {
            let y = y as f32;
            self.rt
                .update(|_, tx| tx.scroll_to_instant(ramka::keys::page(), 0.0, y));
            self.frame();
        }
    }

    fn dispatch(&mut self, event: &scenario::Event) {
        use scenario::{Event, KeyPhase, MousePhase};
        match event {
            Event::Touch { id, phase, x, y } => {
                self.touch(*id, touch_phase(*phase), *x as f32, *y as f32);
            }
            Event::Mouse {
                phase,
                x,
                y,
                click_count,
            } => match phase {
                MousePhase::Move => self.rt.pointer_move(*x as f32, *y as f32),
                MousePhase::Down => self.rt.pointer_down(*x as f32, *y as f32),
                MousePhase::Up => {
                    if *click_count > 1 {
                        self.rt.pointer_down(*x as f32, *y as f32);
                    }
                    self.rt.pointer_up(*x as f32, *y as f32);
                }
            },
            Event::Wheel { x, y, dx, dy, ctrl } => {
                self.wheel_only([*x as f32, *y as f32], *dx as f32, *dy as f32, *ctrl);
            }
            Event::Key { key, phase, repeat } => {
                let (k, mods) = parse_key(key);
                let ev = rune::KeyEvent { key: k, mods };
                match phase {
                    KeyPhase::Press => {
                        self.rt.key(ev.clone());
                        self.rt.key_up(ev);
                    }
                    KeyPhase::Down => {
                        if *repeat {
                            self.rt.repeat_key(ev);
                        } else {
                            self.rt.key(ev);
                        }
                    }
                    KeyPhase::Up => {
                        self.rt.key_up(ev);
                    }
                }
            }
            Event::Hover { x, y } => self.rt.pointer_move(*x as f32, *y as f32),
            Event::Magnify { x, y, delta, phase } => {
                let phase = match phase {
                    scenario::MagnifyPhase::Begin => rune::GesturePhase::Began,
                    scenario::MagnifyPhase::Move => rune::GesturePhase::Moved,
                    scenario::MagnifyPhase::End => rune::GesturePhase::Ended,
                };
                self.rt.magnify_event(
                    rune::MagnifyEvent::new(*delta as f32)
                        .at(*x as f32, *y as f32)
                        .phase(phase),
                );
            }
            Event::Mark => {}
        }
    }

    /// One trace record for `names` at `t` (PLAN §7.4's observable set).
    fn sample(&self, names: &[String], t: f64) -> serde_json::Map<String, serde_json::Value> {
        use serde_json::json;
        let mut record = serde_json::Map::new();
        record.insert("t".into(), number(t));
        for name in names {
            let value = match name.as_str() {
                "active_index" => json!(self.active_index()),
                "item_count" => json!(self.item_count()),
                "items_mounted" => json!(self.items_mounted()),
                "slides_inline" => number(self.slides_inline()),
                "slides_scroll" | "slides_scroll_physical" => number(self.scroll_physical()),
                "direction" => json!(format!("{:?}", self.direction()).to_lowercase()),
                "zoom" => {
                    let [scale, x, y] = self.zoom_screen();
                    json!({ "scale": number(scale), "x": number(x), "y": number(y) })
                }
                "zoom_scale" => number(self.scale()),
                "zoom_progress" => self.zoom_progress().map_or(serde_json::Value::Null, number),
                "pull" => match self.pull() {
                    Some(p) => json!({
                        "x": number(p.x),
                        "y": number(p.y),
                        "scale": number(p.scale),
                        "progress": self.pull_progress().map_or(serde_json::Value::Null, number),
                    }),
                    None => serde_json::Value::Null,
                },
                "pull_progress" => self.pull_progress().map_or(serde_json::Value::Null, number),
                "backdrop_opacity" => number(self.backdrop_opacity()),
                "content_opacity" => number(self.content_opacity()),
                "morph_group" => match self.morph().flight {
                    Some(flight) => json!([
                        number(flight.clip.left),
                        number(flight.clip.top),
                        number(flight.clip.width),
                        number(flight.clip.height),
                    ]),
                    None => serde_json::Value::Null,
                },
                "phase" => json!(format!("{:?}", self.phase()).to_lowercase()),
                "morph_layer_opacity" => number(self.morph().layer_opacity),
                "strip_track_x" => number(self.strip_track_x()),
                "strip_scrubbing" => json!(self.scrubbing()),
                "focus" => self
                    .focus_key()
                    .map_or(serde_json::Value::Null, |k| json!(k)),
                "focus_visible" => json!(self.focus_visible()),
                "chrome_opacity" => number(f64::from(self.chrome_opacity())),
                "bottom_chrome_opacity" => number(f64::from(self.bottom_chrome_opacity())),
                "strip_opacity" => number(f64::from(self.strip_opacity())),
                "mounted" => json!(self.present()),
                "open" => json!(self.open()),
                "scroll_locked" => json!(self.scroll_locked()),
                "counter" => json!(self.counter().0),
                "caption" => self.caption().map_or(serde_json::Value::Null, |c| json!(c)),
                _ => serde_json::Value::Null,
            };
            record.insert(name.clone(), value);
        }
        record
    }
}

/// `ramka::keys` re-exported for suites (element keys used by assertions).
pub struct Keys;

impl Keys {
    pub fn trigger(&self, index: u64) -> String {
        ramka::keys::trigger(ramka::core::TriggerId(index))
    }
    pub fn item(&self, index: usize) -> String {
        ramka::keys::item(index)
    }
    pub fn media(&self, index: usize) -> String {
        ramka::keys::media(index)
    }
    pub fn thumb(&self, index: usize) -> String {
        ramka::keys::thumb(index)
    }
    pub fn slide(&self, index: usize) -> String {
        ramka::keys::slide(index)
    }
    pub fn zoom_host(&self, index: usize) -> String {
        ramka::keys::zoom_host(index)
    }
    pub fn zoom(&self, index: usize) -> String {
        ramka::keys::zoom_wrapper(index)
    }
    pub fn control(&self, control: ramka::core::ControlId) -> String {
        ramka::keys::control(control)
    }
}

/// Parse a scenario key name (`"ArrowRight"`, `"Shift+Tab"`, `"+"`, `" "`, `"Escape"`, `"Control"`)
/// into a Rune key and its modifiers.
pub fn parse_key(name: &str) -> (rune::Key, rune::Mods) {
    let mut mods = rune::Mods::default();
    let mut rest = name;
    while let Some((head, tail)) = rest.split_once('+') {
        // A bare "+" or a trailing "+" is the character, not a modifier separator.
        if tail.is_empty() {
            break;
        }
        if head.eq_ignore_ascii_case("shift") {
            mods.shift = true;
        } else if head.eq_ignore_ascii_case("control") || head.eq_ignore_ascii_case("ctrl") {
            mods.ctrl = true;
        } else if head.eq_ignore_ascii_case("alt") || head.eq_ignore_ascii_case("option") {
            mods.alt = true;
        } else if head.eq_ignore_ascii_case("meta") || head.eq_ignore_ascii_case("cmd") {
            mods.cmd = true;
            mods.logo = true;
        } else {
            break;
        }
        rest = tail;
    }
    let key = match rest {
        "ArrowLeft" | "Left" => rune::Key::Left,
        "ArrowRight" | "Right" => rune::Key::Right,
        "ArrowUp" | "Up" => rune::Key::Up,
        "ArrowDown" | "Down" => rune::Key::Down,
        "Escape" | "Esc" => rune::Key::Escape,
        "Enter" | "Return" => rune::Key::Enter,
        "Tab" => rune::Key::Tab,
        "Home" => rune::Key::Home,
        "End" => rune::Key::End,
        "Backspace" => rune::Key::Backspace,
        "Delete" => rune::Key::Delete,
        "PageUp" => rune::Key::PageUp,
        "PageDown" => rune::Key::PageDown,
        "Control" | "Ctrl" => rune::Key::Modifier {
            modifier: rune::Modifier::ControlLeft,
            pressed: true,
        },
        _ => rune::Key::Text(rest.to_string()),
    };
    (key, mods)
}

/// Map a scenario touch phase onto Rune's.
pub fn touch_phase(phase: scenario::TouchPhase) -> rune::TouchPhase {
    match phase {
        scenario::TouchPhase::Start => rune::TouchPhase::Started,
        scenario::TouchPhase::Move => rune::TouchPhase::Moved,
        scenario::TouchPhase::End => rune::TouchPhase::Ended,
        scenario::TouchPhase::Cancel => rune::TouchPhase::Cancelled,
    }
}

/// Map a `tools/live` selector to an element key: `[data-ramka-…]` shorthands or a literal key.
pub fn resolve_selector(sel: &str) -> Option<String> {
    let s = sel.trim();
    let literal = s.strip_prefix("key:").unwrap_or(s);
    let mapped = match literal {
        "[data-ramka-close]" | "close" => ramka::keys::control(ramka::core::ControlId::Close),
        "[data-ramka-previous]" | "previous" => {
            ramka::keys::control(ramka::core::ControlId::Previous)
        }
        "[data-ramka-next]" | "next" => ramka::keys::control(ramka::core::ControlId::Next),
        "[data-ramka-zoom-in]" | "zoom-in" => ramka::keys::control(ramka::core::ControlId::ZoomIn),
        "[data-ramka-zoom-out]" | "zoom-out" => {
            ramka::keys::control(ramka::core::ControlId::ZoomOut)
        }
        "[data-ramka-thumbnail-strip]" | "strip" => ramka::keys::strip_root().to_string(),
        "[data-ramka-caption]" | "caption" => ramka::keys::caption().to_string(),
        "[data-ramka-counter]" | "counter" => ramka::keys::counter().to_string(),
        "[data-ramka-content]" | "content" => ramka::keys::content().to_string(),
        _ => {
            if s.starts_with("ramka/") || s == ramka::keys::page() {
                return Some(s.to_string());
            }
            if let Some(rest) = s
                .strip_prefix("[data-ramka-trigger]")
                .and_then(|r| r.trim().strip_prefix(":nth-of-type("))
                .and_then(|r| r.strip_suffix(')'))
                .and_then(|r| r.parse::<u64>().ok())
            {
                return Some(ramka::keys::trigger(ramka::core::TriggerId(rest - 1)));
            }
            literal.to_string()
        }
    };
    Some(mapped)
}

fn number(v: f64) -> serde_json::Value {
    if v.is_finite() {
        serde_json::json!(v)
    } else {
        serde_json::Value::Null
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ramka::core::{ControlId, MorphPhase, NavDirection};
    use ramka::keys;

    /// H-01/H-02/H-03/H-07/H-08: boot F-HOME at 1280 × 720, click tile 0, settle, and read every
    /// observable the ported e2e suites need (rect/centre/opacity/role/label/focus/phase log).
    #[test]
    fn h01_h03_click_a_tile_opens_and_settles() {
        let mut h = H::new(FixtureKind::Home, Device::Desktop1280);
        assert!(!h.present(), "a fresh fixture is closed");
        assert_eq!(h.t_ms, 0.0);
        assert_eq!(h.item_count(), 14);

        // The trigger is a button with the tile's name; the press opens item 0.
        assert_eq!(
            h.role(&keys::trigger(ramka::core::TriggerId(0))),
            Some("button")
        );
        h.click(&keys::trigger(ramka::core::TriggerId(0)));
        h.settle_open();

        assert!(h.present() && h.open(), "H-03: Content present and open");
        assert_eq!(h.active_index(), 0);
        assert_eq!(h.phase(), MorphPhase::None, "settled means no phase");
        assert_eq!(
            h.phase_log(),
            vec![MorphPhase::Opening, MorphPhase::None],
            "AT-E14: one opening phase, then none"
        );
        assert!(
            h.phase_duration(MorphPhase::Opening).unwrap() > 80.0,
            "the morph animated: {:?}",
            h.phase_duration(MorphPhase::Opening)
        );
        assert!(h.scroll_locked(), "LCK-001");

        // Geometry and the presentation probes.
        let media = h.rect(&keys::media(0));
        assert!((media[2] - 382.5).abs() < 0.5, "{media:?}");
        assert_eq!(
            h.centre_of(&keys::media(0)),
            [media[0] + media[2] / 2.0, media[1] + media[3] / 2.0]
        );
        assert!(h.opacity(keys::backdrop()) > 0.99);
        assert!((h.backdrop_opacity() - 1.0).abs() < 1e-6);
        assert!((h.content_opacity() - 1.0).abs() < 1e-6);

        // Roles/labels/focus.
        assert_eq!(h.role(keys::layer()), Some("dialog"));
        assert_eq!(
            h.label(keys::layer()).as_deref(),
            Some("ramka demo gallery")
        );
        assert_eq!(h.focus_key().as_deref(), Some(keys::content()));
        assert!(!h.focus_visible(), "UI-201: no ring on Content");
        assert_eq!(h.counter(), (1, 14));
        assert_eq!(h.counter_text().as_deref(), Some("1 of 14"));
        assert!(
            h.caption_text().is_some() || h.caption().is_some(),
            "the caption part or the core caption is published"
        );

        // Items: a preload window, the active item is hittable, a windowed neighbour is not.
        let mounted = h.items_mounted();
        assert!(mounted > 0 && mounted < h.item_count(), "{mounted} mounted");
        assert!(!h.is_inert(&keys::item(0)));
        assert!(h.is_inert(&keys::item(1)));
        assert!(
            h.accessibility().is_object(),
            "AT-A01: an accessibility tree"
        );
    }

    /// H-03 on a path with no morph (reduced motion, AT-E18): the grace wait returns with an empty log.
    #[test]
    fn h01_reduced_motion_open_has_no_phase() {
        let mut h = H::new(FixtureKind::Home, Device::Desktop1280);
        h.set_reduced_motion(true);
        h.click(&keys::trigger(ramka::core::TriggerId(0)));
        h.settle_open();
        assert!(h.present() && h.open());
        assert!(
            h.phase_log().is_empty(),
            "AT-E18: no morph under reduced motion"
        );
        h.key_str("Escape");
        h.settle_close();
        assert!(!h.present());
        assert!(h.phase_log().is_empty());
    }

    /// Arrow keys: an instant index commit, direction, counter and strip scrub (AT-E01/UI-006).
    #[test]
    fn arrows_navigate_and_report_position() {
        let mut h = H::new(FixtureKind::Home, Device::Desktop1280);
        h.open_at(0);
        h.key_str("ArrowRight");
        assert_eq!(h.active_index(), 1);
        assert_eq!(h.direction(), NavDirection::Forward);
        assert_eq!(h.counter_text().as_deref(), Some("2 of 14"));
        h.settle();
        assert!(
            (h.strip_track_x() + 82.0).abs() < 0.5,
            "UI-504: one thumb step"
        );
        h.key_str("ArrowLeft");
        assert_eq!(h.active_index(), 0);
        assert_eq!(h.direction(), NavDirection::Backward);
    }

    /// H-06 touch swipe on Pixel 7: −330 px past the stride midpoint advances one slide (AT-E24).
    #[test]
    fn touch_swipe_advances_a_slide() {
        let mut h = H::new(FixtureKind::Photos, Device::Pixel7);
        h.open_at(0);
        assert_eq!(h.counter(), (1, 48));
        let centre = h.centre_of(&keys::zoom_host(0));
        h.touch_drag(centre, [-330.0, 0.0]);
        h.settle();
        // Past the stride midpoint one slide is committed; a flick may carry further (the harness
        // delivers the reference's 14 × 8 ms exactly, so its velocity is deterministic).
        assert!(h.active_index() >= 1, "AT-E24: the swipe advanced");
        assert_eq!(h.counter(), (h.active_index() + 1, 48));
        // 8 ms touch frames: 14 moves plus down/up, all inside the 1.6 × 412 px drag.
        assert!(h.t_ms > 100.0);
    }

    /// H-04: a button zoom animates to 2× and `zoom_settled` returns the resting visual pose (AT-E09).
    #[test]
    fn zoom_settled_returns_the_resting_pose() {
        let mut h = H::new(FixtureKind::Home, Device::Desktop1280);
        h.open_at(0);
        h.click(&keys::control(ControlId::ZoomIn));
        let pose = h.zoom_settled();
        assert!(pose.zoom > 1.5, "{pose:?}");
        assert!(h.zoomed() && h.zoomed_attr());
        let [scale, x, y] = h.zoom_screen();
        assert!((scale - pose.zoom).abs() < 1e-6);
        assert!((x - pose.zoom * pose.offset_x).abs() < 1e-6);
        assert!((y - pose.zoom * pose.offset_y).abs() < 1e-6);
        assert!(h.zoom_progress().is_some_and(|p| p > 0.0));
        // The zoomed drag pans (AT-E10): the screen offset moves with the finger.
        // A mouse drag on the zoom surface reaches the pan (H-05): the press is claimed by the zoom
        // wrapper and moves the image. (How far is the zoom engine's business, AT-E10.)
        let before = h.zoom_pose();
        let centre = h.centre_of(&keys::zoom_host(0));
        h.rt.pointer_move(centre[0], centre[1]);
        h.rt.pointer_down(centre[0], centre[1]);
        for i in 1..=12 {
            h.rt.pointer_move(centre[0] - 140.0 * i as f32 / 12.0, centre[1]);
            h.frame();
        }
        h.rt.pointer_up(centre[0] - 140.0, centre[1]);
        h.frame();
        let dragged = h.zoom_pose();
        assert!(
            (dragged.offset_x - before.offset_x).abs() > 1.0,
            "the drag panned: {before:?} → {dragged:?}"
        );
        assert_eq!(h.active_index(), 0, "a pan never navigates");
        let after = h.zoom_settled();
        assert!((after.zoom - 2.0).abs() < 0.05);
    }

    /// H-06 pull to dismiss on Pixel 7 (AT-E26): the pull transform/progress are readable mid-drag
    /// and a 320 px downward drag removes Content.
    #[test]
    fn pull_to_dismiss() {
        let mut h = H::new(FixtureKind::Photos, Device::Pixel7);
        h.open_at(0);
        let centre = h.centre_of(&keys::zoom_host(0));
        h.touch(1, rune::TouchPhase::Started, centre[0], centre[1]);
        h.frame();
        for i in 1..=14 {
            h.touch(
                1,
                rune::TouchPhase::Moved,
                centre[0],
                centre[1] + 320.0 * i as f32 / 14.0,
            );
            h.frame_ms(8.0);
        }
        let pull = h.pull().expect("the pull machine is mounted");
        assert!(pull.y > 90.0, "the card follows the finger: {pull:?}");
        assert!(pull.scale < 1.0, "it scales down: {pull:?}");
        assert!(h.pull_phase().0, "content.pulling");
        assert!(h.pull_progress().is_some_and(|p| p > 0.5));
        h.touch(1, rune::TouchPhase::Ended, centre[0], centre[1] + 320.0);
        h.settle_close();
        assert!(!h.present(), "AT-E26: dismissed");
        assert!(!h.scroll_locked());
        assert!(!h.layer_present());
    }

    /// Escape closes and returns focus to the tile that opened it (UI-101/AT-E17).
    #[test]
    fn escape_closes_and_returns_focus() {
        let mut h = H::new(FixtureKind::Home, Device::Desktop1280);
        h.open_at(0);
        h.key_str("Escape");
        h.settle_close();
        assert!(!h.present());
        assert!(!h.layer_present());
        assert_eq!(
            h.focus_key().as_deref(),
            Some(keys::trigger(ramka::core::TriggerId(0)).as_str())
        );
        assert!(h.focus_visible(), "AT-E17: keyboard close keeps the ring");
        assert_eq!(
            h.phase_log(),
            vec![
                MorphPhase::Opening,
                MorphPhase::None,
                MorphPhase::Closing,
                MorphPhase::None
            ]
        );
        assert!(h.phase_duration(MorphPhase::Closing).unwrap() > 80.0);
    }

    /// H-05/H-07: `drag_by` on the strip-free letterbox does not close the homepage (AT-B06), and
    /// `centre_of` is the presented centre.
    #[test]
    fn drag_by_and_centre_of() {
        let mut h = H::new(FixtureKind::Home, Device::Desktop1280);
        h.open_at(0);
        let left = [100.0, 360.0];
        h.drag_by(left, [60.0, 0.0]);
        h.settle();
        assert!(h.open(), "AT-B06: no tap-to-close on the homepage");
        let m = h.rect(&keys::media(0));
        let c = h.centre_of(&keys::media(0));
        assert!((c[0] - (m[0] + m[2] / 2.0)).abs() < 1e-4);
    }

    /// Scenario JSON replay: F-HOME, open 0, ArrowRight at t = 0, sampled every frame (PLAN §7.4).
    #[test]
    fn scenario_replay_samples_one_record_per_frame() {
        let scenario = Scenario::new("harness-open-arrow", [1280.0, 720.0], 1.0, "mouse")
            .with_open(0)
            .with_settled()
            .with_key(0.0, "ArrowRight")
            .with_samples(&["active_index", "slides_inline", "zoom", "phase", "focus"])
            .with_duration(600.0);
        let mut h = H::for_scenario(&scenario, FixtureKind::Home);
        let trace = h.replay(&scenario);
        assert!(
            trace.records.len() >= 60,
            "one record per 8.33 ms frame: {}",
            trace.records.len()
        );
        assert_eq!(trace.number("active_index"), Some(1.0));
        assert!(trace.get("zoom").is_some_and(|z| z.get("scale").is_some()));
        assert!(trace.series("slides_inline").len() == trace.records.len());
        assert!(trace.get_at(0, "t").is_some());
        // The sampled window starts after setup, so no morph runs during it (the arrow is an
        // instant cut, UI-006).
        assert!(
            trace
                .records
                .iter()
                .all(|r| r.get("phase").and_then(|p| p.as_str()) == Some("none")),
            "no morph during the sampled steps"
        );
        let jsonl = trace.to_jsonl();
        assert_eq!(jsonl.lines().count(), trace.records.len());
        assert_eq!(
            Trace::from_jsonl(&jsonl).unwrap().records.len(),
            trace.records.len()
        );
    }

    /// Wheel, trackpad pinch, key repeat and the direct slides scroll (AT-E02/E13, AT-K17, AT-T02).
    #[test]
    fn wheel_pinch_keyrepeat_and_scroll() {
        let mut h = H::new(FixtureKind::Photos, Device::Desktop1280);
        h.open_at(0);
        let centre = h.centre_of(&keys::zoom_host(0));
        h.hover(centre);
        h.wheel(centre, 1000.0, 0.0, false);
        h.settle();
        assert_eq!(
            h.active_index(),
            1,
            "AT-E02: a horizontal wheel advances one slide"
        );
        assert_eq!(h.counter(), (2, 48));

        h.pinch(centre, 2.0, 8);
        let pose = h.zoom_settled();
        assert!(pose.zoom > 1.1, "a trackpad pinch zooms in: {pose:?}");

        // The same helper on a touch device is two real fingers (Rune's recogniser subtracts its
        // 16 pt span slop, so a requested 2× lands a little under).
        let mut p = H::new(FixtureKind::Photos, Device::Pixel7);
        p.open_at(0);
        let touch_centre = p.centre_of(&keys::zoom_host(0));
        p.pinch(touch_centre, 2.0, 8);
        p.zoom_settled();
        assert!(p.scale() > 1.2, "a two-finger pinch zooms: {}", p.scale());
        h.key_str("0");
        h.run_ms(400.0);

        // Key repeat: the first event is the press, the rest auto-repeats (UI-110).
        h.key_str("Home");
        h.run_ms(50.0);
        assert_eq!(h.active_index(), 0);
        h.key_repeat("ArrowRight", 7, 33.0);
        h.settle();
        assert!(
            h.active_index() >= 6,
            "six repeats moved at least six steps"
        );

        // A direct slides scroll without settling couples the strip (AT-T02).
        let mut s = H::new(FixtureKind::Home, Device::Desktop1280);
        s.open_at(0);
        s.scroll_slides(296.815);
        assert!(
            (s.slides_inline() - 296.815).abs() < 0.01,
            "1:1 pixel wheel"
        );
        assert!(
            (s.strip_track_x() + 41.0).abs() < 0.5,
            "AT-T02: the strip couples at −41.00"
        );
    }

    /// Controls, direction, strip padding, and Rune's input markers (the harness's "handled" probe).
    #[test]
    fn controls_and_event_log() {
        let mut h = H::new(FixtureKind::Photos, Device::Desktop1280);
        h.open_at(0);
        assert_eq!(h.dir(), ramka::core::Dir::Ltr);
        assert!(
            h.zoom_out_disabled(),
            "AT-E08: rest has nothing to zoom out of"
        );
        assert!(!h.zoom_in_disabled());
        assert!(!h.prev_disabled() && !h.next_disabled(), "looping gallery");
        let (start, end) = h.strip_padding();
        assert!(start > 0.0 && (start - end).abs() < 1e-9);

        // Rune logs presses it routed, so a test can name the element a click reached.
        let _ = h.take_events();
        h.click(&keys::thumb(2));
        let events = h.take_events();
        assert!(
            events
                .iter()
                .any(|e| e.starts_with("drag Down") && e.contains("thumb-2")),
            "the press reached the thumbnail: {events:?}"
        );
        assert!(h.key_handled("ArrowRight"), "the dialog consumes an arrow");
        assert_eq!(h.active_index(), 3);

        // A boundary arrow with no loop is left to the platform (AT-K02): it reaches the app hook.
        let spec = ramka_demo::MiniSpec {
            items: 3,
            loop_: false,
            stage: false,
            text_field: false,
            ..ramka_demo::MiniSpec::default()
        };
        let mut mini = H::new(FixtureKind::Mini(spec), Device::Desktop1280);
        mini.settle_open();
        assert!(
            !mini.key_handled("ArrowLeft"),
            "AT-K02: an unconsumed arrow"
        );
        assert_eq!(mini.active_index(), 0);
        assert!(mini.key_handled("End"));
        assert_eq!(mini.active_index(), 2);
        assert!(
            !mini.key_handled("ArrowRight"),
            "AT-K02: boundary at the end"
        );
        assert_eq!(mini.active_index(), 2);
    }

    /// The library-level Mini fixture boots open with no page (AT-K/AT-B's setup) and takes keys.
    #[test]
    fn mini_fixture_boots_open_and_navigates() {
        let spec = ramka_demo::MiniSpec {
            items: 3,
            loop_: false,
            stage: false,
            text_field: false,
            ..ramka_demo::MiniSpec::default()
        };
        let mut h = H::new(FixtureKind::Mini(spec), Device::Desktop1280);
        h.settle_open();
        assert!(h.present() && h.open(), "Mini opens by default");
        assert_eq!(h.item_count(), 3);
        assert_eq!(h.focus_key().as_deref(), Some(keys::content()));
        h.key_str("End");
        assert_eq!(h.active_index(), 2);
        h.key_str("Home");
        assert_eq!(h.active_index(), 0);
        h.key_str("ArrowLeft");
        assert_eq!(h.active_index(), 0, "AT-K02: a boundary arrow is unhandled");
    }

    /// Scenario macros expand like `tools/live/record.mjs` (touch swipe over frames).
    #[test]
    fn scenario_touch_swipe_replays() {
        let mut scenario = Scenario::new("harness-swipe", [412.0, 839.0], 2.625, "touch")
            .with_open(0)
            .with_settled()
            .with_samples(&["active_index"])
            .with_duration(900.0);
        scenario.steps.push(serde_json::json!({
            "t": 0,
            "swipe": { "x": 206, "y": 419, "dx": -330, "dy": 0, "ms": 400, "frame_ms": 8 },
        }));
        let mut h = H::for_scenario(&scenario, FixtureKind::Photos);
        let trace = h.replay(&scenario);
        assert_eq!(trace.number("active_index"), Some(1.0));
    }
}
