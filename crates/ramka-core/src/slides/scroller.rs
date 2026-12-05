//! [BROWSER-EMULATED] scroll-snap scroller replacing the browser's `scroll-snap-type: x mandatory` +
//! `scroll-snap-stop: always` track: 1:1 touch drag after slop, rubber band (WebKit) / clamp (Chromium),
//! one-snap-per-gesture release targeting, snap animations, trackpad wheel follow + momentum replacement, line
//! wheels, interruption, scroll-end detection.
//!
//! Spec: GES-150…161, AT-E02, AT-E24/E25/E28, GES-V3/V4/V5. Owner: **C-SCROLLER**. Position is the inline
//! position `p` (GES-103); touch coordinates are client px (physical x; RTL handled via `dir`). Time: event `t`
//! and frame `now` in lightbox ms. Fields private; type stays `Clone + Debug`.
//!
//! There is no ramka source for this module: the motion is the browser's (GES-150 §2.4, Appendix D R1). The
//! Chromium profile follows docs/LIVE-MEASUREMENTS.md §1 (frozen, reference engine per docs/DECISIONS.md); the
//! WebKit profile keeps the spec's best-known values (`// VERIFY-LIVE`).
//!
//! Model summary:
//! - **Touch** (GES-151/152/155): a touch is *pending* until it leaves the slop circle; then it is claimed (if
//!   allowed) and the slop is subtracted along the travel vector (no jump). Chromium follows the finger with
//!   clamped incremental deltas; WebKit maps the raw drag through the rubber band.
//! - **Release** (GES-153/154): velocity = finger travel over the last 100 ms before touchend (a hold ⇒ 0).
//!   WebKit: project, nearest, limit to `i0 ± 1`, exponential ease-out. Chromium: fling ⇒ first snap strictly
//!   beyond `p + 0.055·v`, 50 ms native Aura fling then `cc::SnapFlingCurve`; no fling ⇒ nearest snap, ease-in-out
//!   over the inverse-delta duration. Release animations start on the first frame after the release.
//! - **Wheel** (GES-156/160): contact/unknown-phase deltas apply instantly (clamped); the first frame without a
//!   wheel event ends the gesture and snaps to the nearest snap (WebKit: limited to `i0 ± 1`; Chromium line wheels:
//!   the next snap in the wheel's direction, ICR C-SCROLLER-2). The first
//!   momentum-phase event replaces the momentum with a snap to the projected target; later momentum events are
//!   swallowed.
//! - **Events** (GES-158/121): `Position` once per frame in which `p` changed; `ScrollEnd` on the first frame after
//!   a scroll sequence with no contact, no animation and no position change.

use super::profile::{
    self, ProfileParams, Projection, ReleaseCurve, SnapCurve, StopRule, VelocityEstimator,
    WheelSnap,
};
use crate::easing::EASE_IN_OUT;
use crate::input::ScrollPhase;
use crate::js::{clamp, hypot, js_max, js_min, js_sign};
use crate::types::{Dir, FrameClock, Ms, ScrollProfile};

/// Velocity estimator window before the release (LIVE-MEASUREMENTS §1.5: "velocity over the last 100 ms of
/// moves"; a hold ⇒ v = 0). Also `ui::VelocityTracker`'s LSQ2 horizon.
const VELOCITY_WINDOW_MS: f64 = 100.0;
/// `ui::VelocityTracker` `kAssumePointerMoveStoppedTimeMs` / `kAssumePointerUpStoppedTimeMs` / `kHistorySize`.
const LSQ_MOVE_STOPPED_MS: f64 = 40.0;
const LSQ_UP_STOPPED_MS: f64 = 80.0;
const LSQ_HISTORY: usize = 20;
/// UIScrollView rubber-band coefficient (GES-152).
const RUBBER_BAND_COEFFICIENT: f64 = 0.55;
/// cc `kDurationDivisor`: animation durations are expressed in 60 Hz frames.
const DURATION_DIVISOR: f64 = 60.0;
/// `cc::SnapFlingCurve` `kMaxDecayFactor` and `cc::SnapFlingController` `kMaxFramesToWaitForDecay`.
const MAX_DECAY_FACTOR: f64 = 0.96;
const MAX_FRAMES_TO_WAIT_FOR_DECAY: u32 = 3;
/// A frame closer than this to the previous one is not a vsync (an extra host frame, e.g. one run for an input
/// event): it generates no Chromium fling update (120 Hz frames still do).
const MIN_UPDATE_GAP_MS: f64 = 6.0;
/// `cc::SnapFlingCurve` ends within 1 px of the target (GES-154).
const SNAP_FLING_FINISH_PX: f64 = 1.0;

/// Snap positions `S_i = clamp(offsets[i], 0, pmax)` (GES-150).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SnapSet {
    pub snaps: Vec<f64>,
    pub pmax: f64,
    pub client_width: f64,
}

/// Result of offering a touch move to the scroller (GES-203 arbitration).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Claim {
    /// Below slop: undecided.
    Pending,
    /// The carousel owns this touch (pull/zoom must yield; pointercancel semantics).
    Claimed,
    /// Vertical / not allowed: carousel will not scroll for this touch.
    Refused,
}

/// Scroll events raised in `on_frame` (GES-158).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ScrollerEvent {
    /// "position changed" with the new inline position.
    Position(f64),
    ScrollEnd,
}

/// One tracked touch (the first finger of a touch sequence).
#[derive(Clone, Debug)]
struct Touch {
    id: u32,
    x0: f64,
    y0: f64,
    state: Claim,
    /// Chromium: last applied finger x (incremental, clamped deltas).
    last_x: f64,
    /// WebKit: `raw = anchor_p − s·(x − anchor_x)`.
    anchor_x: f64,
    anchor_p: f64,
    /// `(t, x)` finger samples for the release velocity (touchstart included).
    samples: Vec<(Ms, f64)>,
    /// Snap index the carousel rested on (or was animating to) when the touch began (GES-153 step 3).
    i0: usize,
    /// The touch stopped a running animation or wheel gesture (GES-155): its lift re-snaps.
    interrupted: bool,
}

/// A wheel gesture in contact/unknown phase (GES-156).
#[derive(Clone, Debug)]
struct WheelGesture {
    i0: usize,
    /// A wheel event arrived since the last frame.
    fed: bool,
    /// Cumulative unclamped inline delta.
    cum: f64,
    samples: Vec<(Ms, f64)>,
    /// The latest event carried point-precise deltas (trackpad / pixel wheel) rather than line steps.
    precise: bool,
    /// Time origin of the scroll-end snap: the frame before the one that showed the last delta (Chromium snaps
    /// in the compositor frame that applied it; the page sees that frame's offset one frame later).
    end_origin: Option<Ms>,
}

/// Vsync frames of carousel motion history kept for late-delivered wheels.
const MOVING_HIST_FRAMES: usize = 4;

/// A wheel event waiting for Chromium's main-thread round trip (LIVE-MEASUREMENTS §1.7).
#[derive(Clone, Copy, Debug)]
struct QueuedWheel {
    delta: f64,
    phase: ScrollPhase,
    precise: bool,
    t: Ms,
    /// Frames still to run before it shows, counted from its dispatch frame (the first frame at or after
    /// `t`); `None` until that frame has run.
    frames_left: Option<u32>,
}

/// Interpolation of a snap animation.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Curve {
    /// WebKit `p(t) = S − (S − p0)·r^t` (t ms), finished within `finish_px` or after `cap_ms`.
    Exponential {
        r: f64,
        finish_px: f64,
        cap_ms: Option<f64>,
    },
    /// cubic-bezier(0.42, 0, 0.58, 1) over `duration_ms`.
    EaseInOut { duration_ms: f64 },
    /// `cc::SnapFlingCurve`.
    SnapFling {
        rho: f64,
        frame_ms: f64,
        total: f64,
        first: f64,
        duration_ms: f64,
        /// Distance shown by the previous frame (`current_displacement_`).
        shown: f64,
    },
}

/// Chromium's native fling, progressed once per frame until the snap curve takes over (LIVE-MEASUREMENTS §1.5).
#[derive(Clone, Copy, Debug, PartialEq)]
struct NativePhase {
    params: NativeFling,
    from: f64,
    speed: f64,
    sign: f64,
    /// Curve time origin.
    t0: Ms,
    /// Touchend: updates are generated at frame times after it.
    t_end: Ms,
    /// Updates applied so far; the update that starts the snap curve (decided on the first one).
    updates: u32,
    snap_at: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Anim {
    target_index: usize,
    from: f64,
    to: f64,
    /// `None` = starts at the next frame's `now` (the frame after the release). While `native` runs, `from`,
    /// `to`, `start` and `curve` are provisional (decided when the snap curve takes over).
    start: Option<Ms>,
    curve: Curve,
    native: Option<NativePhase>,
}

#[derive(Clone, Debug)]
pub struct Scroller {
    params: ProfileParams,
    dir: Dir,
    snaps: SnapSet,
    p: f64,
    /// Last position raised as `Position`.
    emitted: f64,
    /// A `Position` was raised and its `ScrollEnd` is still due.
    in_sequence: bool,
    user_scroll: bool,
    touch: Option<Touch>,
    wheel: Option<WheelGesture>,
    /// A momentum-phase stream was turned into a snap; its further events are swallowed (GES-154 trackpad).
    momentum: bool,
    /// Chromium: the last momentum delta's magnitude and the consecutive decaying deltas before it.
    momentum_decay: Option<(f64, u32)>,
    anim: Option<Anim>,
    /// The previous vsync frame time (Chromium's fling update is generated at the previous frame).
    last_frame: Option<Ms>,
    /// The host's frame interval (last vsync interval in 4–34 ms, else 60 Hz).
    frame_interval: Ms,
    /// The frame applying queued wheel events.
    applying_at: Option<Ms>,
    /// Wheel dispatch latency in frames (0 unless [`Scroller::set_wheel_latency`] enables the profile's).
    wheel_latency: u32,
    queued: Vec<QueuedWheel>,
    /// Whether the carousel scrolled in each of the last vsync frames (newest last): a wheel delivered after its
    /// dispatch frame takes that frame's state, not the one of the frame it arrived in.
    moving_hist: Vec<bool>,
}

impl Scroller {
    pub fn new(profile: ScrollProfile, dir: Dir) -> Self {
        Scroller {
            params: profile::profile(profile),
            dir,
            snaps: SnapSet::default(),
            p: 0.0,
            emitted: 0.0,
            in_sequence: false,
            user_scroll: true,
            touch: None,
            wheel: None,
            momentum: false,
            momentum_decay: None,
            anim: None,
            last_frame: None,
            frame_interval: 1000.0 / 60.0,
            applying_at: None,
            wheel_latency: 0,
            queued: Vec::new(),
            moving_hist: Vec::new(),
        }
    }
    /// Emulate the profile's wheel → scroll latency ([`ProfileParams::wheel_latency_frames`]).
    pub fn set_wheel_latency(&mut self, on: bool) {
        self.wheel_latency = if on {
            self.params.wheel_latency_frames
        } else {
            0
        };
    }
    pub fn set_dir(&mut self, dir: Dir) {
        self.dir = dir;
    }
    /// New snap geometry. A change stops a running animation at the current position and clamps an at-rest
    /// position into the new range (the browser clamps `scrollLeft`; ramka's refit re-targets, GES-127).
    pub fn set_snaps(&mut self, s: SnapSet) {
        if s == self.snaps {
            return;
        }
        self.snaps = s;
        self.anim = None;
        let dragging = matches!(&self.touch, Some(t) if t.state == Claim::Claimed);
        if !dragging {
            self.p = clamp(self.p, 0.0, self.snaps.pmax);
        }
    }
    pub fn position(&self) -> f64 {
        self.p
    }
    /// Instant programmatic write (raises `Position` in the next `on_frame`).
    pub fn jump_to(&mut self, p: f64) {
        // scrollLeft assignment clamps to the scroll range and aborts a running scroll animation.
        let p = clamp(p, 0.0, self.snaps.pmax);
        self.anim = None;
        if let Some(t) = self.touch.as_mut() {
            t.anchor_p = p;
            t.anchor_x = t.last_x;
        }
        self.p = p;
    }
    pub fn touch_start(&mut self, id: u32, x: f64, y: f64, t: Ms) {
        if let Some(touch) = self.touch.as_mut()
            && touch.id != id
        {
            // GES-204: no claim for the rest of a sequence that has had ≥ 2 touches.
            if touch.state == Claim::Pending {
                touch.state = Claim::Refused;
            }
            return;
        }
        let i0 = match &self.anim {
            Some(a) => a.target_index,
            None => match &self.wheel {
                Some(w) => w.i0,
                None => self.nearest(self.p),
            },
        };
        let interrupted = if self.params.touch_stops_snap {
            // GES-155: a new touch stops momentum/snap at the current position.
            let stopped = self.anim.is_some() || self.wheel.is_some();
            self.anim = None;
            stopped
        } else {
            // Chromium: the touch's GestureFlingCancel ends the native fling (its scroll end snaps to the nearest
            // snap); a snap animation keeps running until the touch starts scrolling.
            if self.anim.is_some_and(|a| a.native.is_some()) {
                self.anim = None;
                self.end_snap();
            }
            self.wheel.is_some()
        };
        self.wheel = None;
        self.momentum = false;
        self.momentum_decay = None;
        self.touch = Some(Touch {
            id,
            x0: x,
            y0: y,
            state: Claim::Pending,
            last_x: x,
            anchor_x: x,
            anchor_p: self.p,
            samples: vec![(t, x)],
            i0,
            interrupted,
        });
    }
    /// `may_claim` = arbitration allows the carousel to take this touch (GES-203).
    pub fn touch_move(&mut self, id: u32, x: f64, y: f64, t: Ms, may_claim: bool) -> Claim {
        let slop = self.params.touch_slop;
        let user_scroll = self.user_scroll;
        let p = self.p;
        let Some(touch) = self.touch.as_mut() else {
            return Claim::Refused;
        };
        if touch.id != id {
            return touch.state;
        }
        if self.params.velocity == VelocityEstimator::Lsq2
            && touch
                .samples
                .last()
                .is_some_and(|&(ts, _)| t - ts >= LSQ_MOVE_STOPPED_MS)
        {
            touch.samples.clear();
        }
        touch.samples.push((t, x));
        let from = t - VELOCITY_WINDOW_MS;
        touch.samples.retain(|&(ts, _)| ts >= from);
        match touch.state {
            Claim::Refused => Claim::Refused,
            Claim::Pending => {
                let dx = x - touch.x0;
                let dy = y - touch.y0;
                let distance = hypot(dx, dy);
                // GES-151: the claim point is the first move beyond the UA slop.
                if distance.partial_cmp(&slop) != Some(std::cmp::Ordering::Greater) {
                    return Claim::Pending;
                }
                if !may_claim || !user_scroll || dx == 0.0 {
                    touch.state = Claim::Refused;
                    return Claim::Refused;
                }
                touch.state = Claim::Claimed;
                // The scroll begins: it stops a snap animation still running under the touch (Chromium).
                self.anim = None;
                // The slop is subtracted along the travel vector: no jump (LIVE-MEASUREMENTS §1.2).
                let anchor_x = touch.x0 + dx * (slop / distance);
                touch.anchor_x = anchor_x;
                touch.last_x = anchor_x;
                touch.anchor_p = if self.params.rubber_band {
                    rubber_band_inverse(p, self.snaps.pmax, self.snaps.client_width)
                } else {
                    p
                };
                self.drag_to(x);
                Claim::Claimed
            }
            Claim::Claimed => {
                self.drag_to(x);
                Claim::Claimed
            }
        }
    }
    pub fn touch_end(&mut self, id: u32, t: Ms) {
        if !matches!(&self.touch, Some(touch) if touch.id == id) {
            return;
        }
        let Some(touch) = self.touch.take() else {
            return;
        };
        match touch.state {
            Claim::Claimed => {
                let v = -self.dir_sign()
                    * match self.params.velocity {
                        VelocityEstimator::Window100 => velocity(&touch.samples, t),
                        VelocityEstimator::Lsq2 => velocity_lsq2(&touch.samples, t),
                    };
                let origin = fling_origin_samples(&touch.samples);
                self.release_with_origin(v, Some(t), touch.i0, origin);
            }
            _ if touch.interrupted => self.release(0.0, Some(t), touch.i0),
            _ => {}
        }
    }
    pub fn touch_cancel(&mut self, id: u32) {
        if !matches!(&self.touch, Some(touch) if touch.id == id) {
            return;
        }
        let Some(touch) = self.touch.take() else {
            return;
        };
        if touch.state == Claim::Claimed || touch.interrupted {
            self.release(0.0, None, touch.i0);
        }
    }
    /// Horizontal wheel delta in inline px (DOM sign, already line-converted). `precise` = point-precise deltas
    /// (trackpad, pixel wheel) vs line/notch steps, which pick the directional scroll-end snap on Chromium
    /// (GES-156, LIVE-MEASUREMENTS §1.7-1.8, ICR C-SCROLLER-2). Returns true if consumed.
    pub fn wheel(&mut self, inline_delta: f64, phase: ScrollPhase, precise: bool, t: Ms) -> bool {
        if !self.user_scroll {
            return false;
        }
        if self.wheel_latency > 0 {
            // Consumed now (the page's decision), scrolled after the main-thread round trip.
            let consumed = match phase {
                ScrollPhase::Momentum => {
                    self.momentum
                        || self.queued.iter().any(|q| q.phase == ScrollPhase::Momentum)
                        || inline_delta != 0.0
                }
                _ => inline_delta != 0.0,
            };
            if consumed {
                // Dispatched on the first frame at or after `t`, shown `wheel_latency` frames later (counted in
                // frames, so a host frame clock that jitters around the vsync cannot move it).
                self.queued.push(QueuedWheel {
                    delta: inline_delta,
                    phase,
                    precise,
                    t,
                    frames_left: None,
                });
            }
            return consumed;
        }
        self.apply_wheel(inline_delta, phase, precise, t)
    }

    /// A wheel delta reaching the scroll (at once, or after [`ProfileParams::wheel_latency_frames`]).
    fn apply_wheel(&mut self, inline_delta: f64, phase: ScrollPhase, precise: bool, t: Ms) -> bool {
        if !self.user_scroll {
            return false;
        }
        if phase == ScrollPhase::Momentum {
            if self.momentum {
                return true;
            }
            if inline_delta == 0.0 {
                return false;
            }
            if matches!(self.params.snap_curve, SnapCurve::ChromiumFling { .. }) {
                return self.momentum_chromium(inline_delta, precise, t);
            }
            // GES-154 trackpad: momentum deltas are replaced by a snap to the projected target.
            self.momentum = true;
            let (i0, cum, mut samples) = match self.wheel.take() {
                Some(w) => (w.i0, w.cum, w.samples),
                None => (self.anim_or_nearest_index(), 0.0, Vec::new()),
            };
            samples.push((t, cum + inline_delta));
            let v = velocity(&samples, t);
            self.anim = None;
            self.momentum_snap(v, i0);
            return true;
        }
        if inline_delta == 0.0 {
            return false;
        }
        self.momentum = false;
        self.momentum_decay = None;
        let interrupted = self.anim.take().map(|a| a.target_index);
        if self.wheel.is_none() {
            let i0 = match interrupted {
                Some(k) => k,
                None => self.nearest(self.p),
            };
            self.wheel = Some(WheelGesture {
                i0,
                fed: false,
                cum: 0.0,
                samples: Vec::new(),
                precise,
                end_origin: None,
            });
        }
        // The compositor frame that applied it: one frame before the frame showing it.
        let origin = self.applying_at.map(|now| now - self.frame_interval);
        if let Some(w) = self.wheel.as_mut() {
            w.fed = true;
            w.end_origin = origin;
            w.precise = precise;
            w.cum += inline_delta;
            w.samples.push((t, w.cum));
            let from = t - VELOCITY_WINDOW_MS;
            w.samples.retain(|&(ts, _)| ts >= from);
        }
        // LIVE-MEASUREMENTS §1.7: precise wheel deltas apply instantly (no smooth-scroll animation).
        self.p = clamp(self.p + inline_delta, 0.0, self.snaps.pmax);
        true
    }
    /// `touch-action` / `overflow` swap (pull disables carousel scroll).
    pub fn set_user_scroll_enabled(&mut self, on: bool) {
        self.user_scroll = on;
        if !on {
            // GES-129: user scrolling stops with the position preserved.
            self.anim = None;
            self.wheel = None;
            self.queued.clear();
            self.momentum = false;
            if let Some(t) = self.touch.as_mut()
                && t.state != Claim::Refused
            {
                t.state = Claim::Refused;
                t.interrupted = false;
            }
        }
    }
    pub fn user_scroll_enabled(&self) -> bool {
        self.user_scroll
    }
    /// Stop any animation at the current position.
    pub fn stop(&mut self) {
        self.anim = None;
    }
    pub fn has_contact(&self) -> bool {
        let touch = match &self.touch {
            Some(t) => t.state != Claim::Refused || t.interrupted,
            None => false,
        };
        touch || self.wheel.is_some() || !self.queued.is_empty()
    }
    pub fn is_moving(&self) -> bool {
        self.anim.is_some()
    }
    /// Scroll steps (PLAN §3.2 b): advance animations, raise events.
    pub fn on_frame(&mut self, fc: FrameClock) -> Vec<ScrollerEvent> {
        let now = fc.now;
        // Chromium progresses a fling once per vsync: an extra host frame shortly after the last one (e.g. run
        // for an input event) generates no update.
        let vsync = self.last_frame.is_none_or(|p| now - p >= MIN_UPDATE_GAP_MS);
        if vsync {
            if let Some(dt) = self.last_frame.map(|p| now - p)
                && (4.0..=34.0).contains(&dt)
            {
                self.frame_interval = dt;
            }
            // A wheel the host delivers in (or after) the frame that shows it on ramka.dev applies in this frame:
            // its dispatch frame plus latency is already reached (the web host: Chrome hands the Rune page a wheel
            // 0.2 ms past a vsync two frames later, in its show frame, GES-156-wheel-notch-600). The countdown
            // below is set at the end of the arrival frame, which can only apply it a frame later.
            let interval = self.frame_interval;
            let slack = self.params.wheel_dispatch_slack_ms;
            for q in self.queued.iter_mut() {
                if q.frames_left.is_some() || q.t > now {
                    continue;
                }
                let late = ((now - q.t + slack) / interval).floor().max(0.0) as u32;
                if late == 0 {
                    continue;
                }
                // This frame is not in the history yet: the dispatch frame is the `late`-th entry from the end.
                let moving = self
                    .moving_hist
                    .len()
                    .checked_sub(late as usize)
                    .map_or_else(
                        || self.moving_hist.first().copied().unwrap_or(false),
                        |i| self.moving_hist[i],
                    );
                if self.wheel_latency + u32::from(moving) <= late {
                    q.frames_left = Some(0);
                }
            }
            // Queued wheel events reach the scroll on their frame (`last_frame`, still the previous frame here, is
            // the compositor frame that applied them).
            let mut due = Vec::new();
            self.queued.retain(|q| {
                if q.frames_left == Some(0) {
                    due.push(*q);
                    false
                } else {
                    true
                }
            });
            self.applying_at = Some(now);
            for q in due {
                self.apply_wheel(q.delta, q.phase, q.precise, q.t);
            }
            self.applying_at = None;
        }
        // GES-156: the first frame without a wheel event ends the wheel gesture (LIVE-MEASUREMENTS §1.7).
        // A phased (trackpad) gesture with a wheel still in flight to the compositor continues; a phase-less one
        // ends in the gap (GES-154-trackpad-stream-small: the snap starts in the frame the 3rd event slips).
        let phased_pending = self.queued.iter().any(|q| q.phase != ScrollPhase::Unknown);
        let ended = match self.wheel.as_mut() {
            Some(w) if w.fed => {
                w.fed = false;
                None
            }
            Some(_) if phased_pending => None,
            Some(w) => Some((w.i0, w.precise, w.cum, w.end_origin)),
            None => None,
        };
        if let Some((i0, precise, cum, origin)) = ended {
            self.wheel = None;
            self.wheel_end_snap(i0, precise, cum, origin);
        }
        let prev = if vsync {
            self.last_frame.replace(now)
        } else {
            None
        };
        if let Some(anim) = self.anim {
            self.anim = self.step(anim, prev, now);
        }
        // A wheel dispatched in a frame in which the carousel scrolls (an earlier wheel of the gesture landing,
        // a snap running) shows one frame later: ramka.dev's main thread handles that frame's `scroll` work
        // before it acks the wheel (GES-156-wheel-3notches: 2nd/3rd notch; trackpad streams from the 3rd
        // event, LIVE-MEASUREMENTS §1.7).
        if vsync {
            let moving = self.p != self.emitted || self.anim.is_some();
            if self.moving_hist.len() == MOVING_HIST_FRAMES {
                self.moving_hist.remove(0);
            }
            self.moving_hist.push(moving);
        }
        if vsync && !self.queued.is_empty() {
            let interval = self.frame_interval;
            for q in self.queued.iter_mut() {
                match q.frames_left {
                    Some(n) => q.frames_left = Some(n.saturating_sub(1)),
                    None if q.t <= now => {
                        // A host that delivers the wheel after its dispatch frame catches up: the latency and the
                        // carousel's state are its dispatch frame's (the web host hands a wheel handled after the
                        // frame's rAF over a frame later than the headless one).
                        // A wheel up to `wheel_dispatch_slack_ms` past a vsync still reaches that frame's dispatch.
                        let late = ((now - q.t + self.params.wheel_dispatch_slack_ms) / interval)
                            .floor()
                            .max(0.0) as u32;
                        let moving = self
                            .moving_hist
                            .len()
                            .checked_sub(1 + late as usize)
                            .map_or_else(
                                || self.moving_hist.first().copied().unwrap_or(false),
                                |i| self.moving_hist[i],
                            );
                        let latency = self.wheel_latency + u32::from(moving);
                        // Applied at the start of the frame after the count reaches 0 (D + latency).
                        q.frames_left = Some(latency.saturating_sub(1 + late));
                    }
                    None => {}
                }
            }
        }
        let mut events = Vec::new();
        if self.p != self.emitted {
            self.emitted = self.p;
            self.in_sequence = true;
            events.push(ScrollerEvent::Position(self.p));
        } else if self.in_sequence && !self.has_contact() && self.anim.is_none() {
            self.in_sequence = false;
            events.push(ScrollerEvent::ScrollEnd);
        }
        events
    }
    pub fn wants_frame(&self) -> bool {
        self.anim.is_some()
            || self.wheel.is_some()
            || !self.queued.is_empty()
            || self.p != self.emitted
            || (self.in_sequence && !self.has_contact())
    }

    // ---- private -------------------------------------------------------------------------------------

    /// Advance an animation to frame time `now` (`prev` = the previous frame time).
    fn step(&mut self, mut anim: Anim, prev: Option<Ms>, now: Ms) -> Option<Anim> {
        if let Some(mut n) = anim.native {
            // Chromium generates the fling update at the previous frame's time and applies it in this one; none
            // before the touchend.
            let Some(b) = prev.filter(|&b| b > n.t_end) else {
                return Some(anim);
            };
            n.updates += 1;
            if n.updates == 1 {
                n.snap_at = if b - n.t0 > n.params.long_first_ms {
                    n.params.snap_update_long
                } else {
                    n.params.snap_update
                };
            }
            if n.updates < n.snap_at {
                anim.native = Some(n);
                self.p = clamp(
                    n.from + n.sign * native_displacement(&n.params, n.speed, b - n.t0),
                    0.0,
                    self.snaps.pmax,
                );
                return Some(anim);
            }
            // `cc::SnapFlingController`: the snap curve replaces this update, from the position reached, toward
            // the first snap beyond it (snap-stop: always), its time origin the update's.
            if self.snaps.snaps.is_empty() {
                return None;
            }
            let from = self.p;
            let k = self.first_beyond(from, n.sign);
            let to = self.snaps.snaps[k];
            if to == from {
                return None;
            }
            anim = Anim {
                target_index: k,
                from,
                to,
                start: Some(b),
                curve: self.curve(false, from, to, n.sign * n.speed, None),
                native: None,
            };
        }
        let (p, finished) = sample(&mut anim, now);
        self.p = p;
        if finished { None } else { Some(anim) }
    }

    /// +1 LTR, −1 RTL: `p = p_claim − s·(x − x_claim)` (GES-151).
    fn dir_sign(&self) -> f64 {
        match self.dir {
            Dir::Ltr => 1.0,
            Dir::Rtl => -1.0,
        }
    }

    /// Apply a claimed touch's finger position (GES-151/152).
    fn drag_to(&mut self, x: f64) {
        let s = self.dir_sign();
        let pmax = self.snaps.pmax;
        let d = self.snaps.client_width;
        let rubber = self.params.rubber_band;
        let Some(touch) = self.touch.as_mut() else {
            return;
        };
        if rubber {
            let raw = touch.anchor_p - s * (x - touch.anchor_x);
            self.p = rubber_band(raw, pmax, d);
        } else {
            self.p = clamp(self.p - s * (x - touch.last_x), 0.0, pmax);
        }
        touch.last_x = x;
    }

    fn anim_or_nearest_index(&self) -> usize {
        match &self.anim {
            Some(a) => a.target_index,
            None => self.nearest(self.p),
        }
    }

    /// `argmin_i |p − S_i|` (first wins on ties).
    fn nearest(&self, p: f64) -> usize {
        let mut best = 0;
        let mut best_d = f64::INFINITY;
        for (i, s) in self.snaps.snaps.iter().enumerate() {
            let d = (p - s).abs();
            if d < best_d {
                best_d = d;
                best = i;
            }
        }
        best
    }

    /// First snap strictly beyond `look` in the direction of `v` (else the last one that way).
    fn first_beyond(&self, look: f64, v: f64) -> usize {
        let snaps = &self.snaps.snaps;
        if v > 0.0 {
            snaps
                .iter()
                .position(|&s| s > look)
                .unwrap_or(snaps.len() - 1)
        } else {
            snaps.iter().rposition(|&s| s < look).unwrap_or(0)
        }
    }

    /// GES-153 step 1: projected travel `D(v)`.
    fn projection(&self, v: f64) -> f64 {
        match self.params.projection {
            Projection::WebKitDeceleration { rate_per_ms } => {
                v * rate_per_ms / (1.0 - rate_per_ms) / 1000.0
            }
            Projection::ChromiumFling { scalar, frame_ms } => scalar * (v * frame_ms / 1000.0),
            Projection::ChromiumNativeThenSnap { .. } => {
                let nf = native_fling_params(self.params.projection)
                    .expect("ChromiumNativeThenSnap has native parameters");
                js_sign(v) * native_displacement(&nf, v.abs(), nf.provisional_ms)
            }
        }
    }

    /// GES-153: release target index for a release at `p_rel` with inline velocity `v` (px/s).
    fn release_target(&self, p_rel: f64, v: f64, i0: usize, fling: bool) -> usize {
        let n = self.snaps.snaps.len();
        match self.params.stop_rule {
            StopRule::GestureStartNeighbour => {
                let k = if fling {
                    self.nearest(p_rel + self.projection(v))
                } else {
                    self.nearest(p_rel)
                };
                let lo = i0.saturating_sub(1);
                let hi = i0.saturating_add(1);
                k.max(lo).min(hi).min(n - 1)
            }
            // LIVE-MEASUREMENTS §1.4/§1.5: slow releases go to the nearest snap (no snap-stop limit); flings to
            // the first snap strictly beyond the look-ahead point.
            StopRule::FirstBeyondRelease => {
                if fling {
                    self.first_beyond(p_rel, v)
                } else {
                    self.nearest(p_rel)
                }
            }
            StopRule::FirstBeyondLookAhead { look_ahead_s } => {
                if fling {
                    self.first_beyond(p_rel + v * look_ahead_s, v)
                } else {
                    self.nearest(p_rel)
                }
            }
        }
    }

    /// Animation curve from `from` to `to`: the release curve (no fling) or the snap curve.
    fn curve(
        &self,
        use_release_curve: bool,
        from: f64,
        to: f64,
        v: f64,
        cap_ms: Option<f64>,
    ) -> Curve {
        if use_release_curve {
            let delta = to - from;
            let duration_ms = match self.params.release_curve {
                ReleaseCurve::SameAsSnap => None,
                ReleaseCurve::EaseInOutSqrt { max_frames } => {
                    Some(sqrt_delta_ms(delta, max_frames))
                }
                ReleaseCurve::EaseInOutInverseDelta { .. } => {
                    inverse_delta_params(self.params.release_curve)
                        .map(|c| inverse_delta_ms(delta, &c))
                }
            };
            if let Some(duration_ms) = duration_ms {
                return Curve::EaseInOut { duration_ms };
            }
        }
        match self.params.snap_curve {
            SnapCurve::WebKitExponential {
                r_min,
                r_max,
                r_default,
                finish_px,
            } => Curve::Exponential {
                r: webkit_ratio(v, from, to, r_min, r_max, r_default),
                finish_px,
                cap_ms,
            },
            SnapCurve::ChromiumFling {
                rho,
                frame_ms,
                max_ms,
            } => {
                let total = (to - from).abs();
                let frames = snap_fling_frames(total, rho);
                Curve::SnapFling {
                    rho,
                    frame_ms,
                    total,
                    first: snap_fling_first_delta(total, rho, frames),
                    duration_ms: js_min(frames * frame_ms, max_ms),
                    shown: 0.0,
                }
            }
        }
    }

    /// Touch release (GES-153/154). `t` = touchend time (None for touchcancel).
    fn release(&mut self, v: f64, t: Option<Ms>, i0: usize) {
        self.release_with_origin(v, t, i0, None);
    }

    /// [`Self::release`] with the last finger sample time and its interval to the one before (Chromium's
    /// native fling time origin).
    fn release_with_origin(&mut self, v: f64, t: Option<Ms>, i0: usize, origin: Option<(Ms, Ms)>) {
        if self.snaps.snaps.is_empty() {
            return;
        }
        let p_rel = self.p;
        let fling = v.abs() > self.params.fling_threshold;
        let k = self.release_target(p_rel, v, i0, fling);
        let to = self.snaps.snaps[k];
        if to == p_rel {
            return;
        }
        if fling && let (Some(nf), Some(t_end)) = (native_fling_params(self.params.projection), t) {
            let t0 = match origin {
                Some((t_last, interval)) => t_last - nf.origin_interval_frac * interval,
                None => t_end,
            };
            self.anim = Some(Anim {
                target_index: k,
                from: p_rel,
                to,
                start: None,
                curve: self.curve(false, p_rel, to, v, None),
                native: Some(NativePhase {
                    params: nf,
                    from: p_rel,
                    speed: v.abs(),
                    sign: js_sign(v),
                    t0,
                    t_end,
                    updates: 0,
                    snap_at: nf.snap_update,
                }),
            });
            return;
        }
        self.anim = Some(Anim {
            target_index: k,
            from: p_rel,
            to,
            start: None,
            curve: self.curve(!fling, p_rel, to, v, None),
            native: None,
        });
    }

    /// End of a contact/unknown-phase wheel gesture: snap to the nearest snap (GES-153 step 4; WebKit limited to
    /// `i0 ± 1`), release curve (LIVE-MEASUREMENTS §1.7). Chromium line wheels (`!precise`) snap to the next
    /// snap in the gesture's direction from the snap it started at (`CreateForDirection`, §1.8).
    fn wheel_end_snap(&mut self, i0: usize, precise: bool, cum: f64, origin: Option<Ms>) {
        if self.snaps.snaps.is_empty() {
            return;
        }
        let from = self.p;
        let directional =
            self.params.wheel_snap == WheelSnap::DirectionalForLineDeltas && !precise && cum != 0.0;
        let k = if directional {
            self.first_beyond(self.snaps.snaps[i0.min(self.snaps.snaps.len() - 1)], cum)
        } else {
            self.release_target(from, 0.0, i0, false)
        };
        let to = self.snaps.snaps[k];
        if to == from {
            return;
        }
        let cap = Some(self.params.trackpad_snap_max_ms);
        // Chromium (delayed wheels): the snap starts in the compositor frame that applied the last delta.
        let start = if self.wheel_latency > 0 { origin } else { None };
        self.anim = Some(Anim {
            target_index: k,
            from,
            to,
            start,
            curve: self.curve(true, from, to, 0.0, cap),
            native: None,
        });
    }

    /// Scroll end without a fling: the nearest snap with the release curve, from the next frame.
    fn end_snap(&mut self) {
        if self.snaps.snaps.is_empty() {
            return;
        }
        let from = self.p;
        let k = self.nearest(from);
        let to = self.snaps.snaps[k];
        if to == from {
            return;
        }
        self.anim = Some(Anim {
            target_index: k,
            from,
            to,
            start: None,
            curve: self.curve(true, from, to, 0.0, None),
            native: None,
        });
    }

    /// Chromium momentum-phase wheel (inertial scroll update): `cc::SnapFlingController` lets the deltas scroll
    /// until one decays below 0.96 of the previous (or, after three decaying ones, below 1), then replaces the rest
    /// with the snap-fling curve from the current position toward the first snap beyond it (snap-stop: always),
    /// its time origin the event's (`snap_fling_controller.cc`, `snap_fling_curve.cc`; LIVE-MEASUREMENTS §1.7).
    fn momentum_chromium(&mut self, delta: f64, precise: bool, t: Ms) -> bool {
        let d = delta.abs();
        let decided = match self.momentum_decay {
            Some((prev, decays)) if prev > 0.0 => {
                let decays = if d < prev { decays + 1 } else { 0 };
                let decay = d / prev;
                self.momentum_decay = Some((d, decays));
                decay < MAX_DECAY_FACTOR || (decays >= MAX_FRAMES_TO_WAIT_FOR_DECAY && decay < 1.0)
            }
            _ => {
                self.momentum_decay = Some((d, 0));
                false
            }
        };
        if !decided {
            // The momentum scrolls like the contact phase (it keeps the wheel gesture alive; a stream that stops
            // before the hand-over snaps at its end).
            let decay = self.momentum_decay;
            let consumed = self.apply_wheel(delta, ScrollPhase::Contact, precise, t);
            self.momentum_decay = decay;
            return consumed;
        }
        self.momentum = true;
        self.wheel = None;
        if self.snaps.snaps.is_empty() {
            return true;
        }
        let from = self.p;
        let k = self.first_beyond(from, delta);
        let to = self.snaps.snaps[k];
        self.anim = if to == from {
            None
        } else {
            Some(Anim {
                target_index: k,
                from,
                to,
                start: Some(t),
                curve: self.curve(false, from, to, 0.0, None),
                native: None,
            })
        };
        true
    }

    /// First momentum-phase event: snap to the projected target (GES-154 trackpad, GES-160).
    fn momentum_snap(&mut self, v: f64, i0: usize) {
        if self.snaps.snaps.is_empty() {
            return;
        }
        let from = self.p;
        let fling = v.abs() > self.params.fling_threshold;
        let k = self.release_target(from, v, i0, fling);
        let to = self.snaps.snaps[k];
        if to == from {
            return;
        }
        // Chromium: the release curve (LIVE-MEASUREMENTS §1.1 `trackpad_snap_max_ms` row); WebKit: the snap curve
        // capped at `scrollSnapAnimationDuration`.
        let use_release =
            !fling || matches!(self.params.snap_curve, SnapCurve::ChromiumFling { .. });
        let cap = Some(self.params.trackpad_snap_max_ms);
        self.anim = Some(Anim {
            target_index: k,
            from,
            to,
            start: None,
            curve: self.curve(use_release, from, to, v, cap),
            native: None,
        });
    }
}

/// Velocity (units/s) between the first and last sample within `VELOCITY_WINDOW_MS` before `t_ref`.
fn velocity(samples: &[(Ms, f64)], t_ref: Ms) -> f64 {
    let from = t_ref - VELOCITY_WINDOW_MS;
    let mut first: Option<(Ms, f64)> = None;
    let mut last: Option<(Ms, f64)> = None;
    for &(t, x) in samples {
        if t >= from && t <= t_ref {
            if first.is_none() {
                first = Some((t, x));
            }
            last = Some((t, x));
        }
    }
    match (first, last) {
        (Some((t0, x0)), Some((t1, x1))) if t1 > t0 => (x1 - x0) / (t1 - t0) * 1000.0,
        _ => 0.0,
    }
}

/// The last finger sample's time and its interval to the one before with an earlier time (`None` without
/// samples; a host may stamp two coalesced deliveries with the same event time).
fn fling_origin_samples(samples: &[(Ms, f64)]) -> Option<(Ms, Ms)> {
    let (t_last, _) = *samples.last()?;
    let interval = samples
        .iter()
        .rev()
        .find(|&&(t, _)| t < t_last)
        .map_or(0.0, |&(t, _)| t_last - t);
    Some((t_last, interval))
}

/// Chromium `ui::VelocityTracker` LSQ2 velocity (units/s) at the newest sample: unweighted least-squares fit of
/// `x = b0 + b1·τ + b2·τ²` over the samples within 100 ms of the newest (at most 20; degree 1 with two
/// samples); 0 when the lift comes ≥ 80 ms after the newest sample.
fn velocity_lsq2(samples: &[(Ms, f64)], t_up: Ms) -> f64 {
    let Some(&(t_new, _)) = samples.last() else {
        return 0.0;
    };
    if t_up - t_new >= LSQ_UP_STOPPED_MS {
        return 0.0;
    }
    let pts: Vec<(f64, f64)> = samples
        .iter()
        .rev()
        .take(LSQ_HISTORY)
        .take_while(|&&(t, _)| t_new - t <= VELOCITY_WINDOW_MS)
        .map(|&(t, x)| ((t - t_new) / 1000.0, x))
        .collect();
    match pts.len() {
        0 | 1 => 0.0,
        2 => {
            let (t1, x1) = pts[0];
            let (t0, x0) = pts[1];
            if t1 > t0 { (x1 - x0) / (t1 - t0) } else { 0.0 }
        }
        _ => {
            // Normal equations S·c = r for the basis (1, τ, τ²).
            let mut m = [[0.0f64; 3]; 3];
            let mut r = [0.0f64; 3];
            for &(t, x) in &pts {
                let b = [1.0, t, t * t];
                for i in 0..3 {
                    r[i] += b[i] * x;
                    for j in 0..3 {
                        m[i][j] += b[i] * b[j];
                    }
                }
            }
            let det = |a: &[[f64; 3]; 3]| {
                a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1])
                    - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
                    + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0])
            };
            let d = det(&m);
            if d.abs() < 1e-18 {
                let (t1, x1) = pts[0];
                let (t0, x0) = pts[pts.len() - 1];
                return if t1 > t0 { (x1 - x0) / (t1 - t0) } else { 0.0 };
            }
            let mut m1 = m;
            for i in 0..3 {
                m1[i][1] = r[i];
            }
            det(&m1) / d
        }
    }
}

/// GES-152 WebKit: displayed position of a raw drag position; overshoot `u` beyond `[0, pmax]` is shown as
/// `sign(u)·(1 − 1/(|u|·0.55/d + 1))·d`.
fn rubber_band(raw: f64, pmax: f64, d: f64) -> f64 {
    if d.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
        return clamp(raw, 0.0, pmax);
    }
    if raw < 0.0 {
        let u = raw;
        return js_sign(u) * (1.0 - 1.0 / (u.abs() * RUBBER_BAND_COEFFICIENT / d + 1.0)) * d;
    }
    if raw > pmax {
        let u = raw - pmax;
        return pmax + js_sign(u) * (1.0 - 1.0 / (u.abs() * RUBBER_BAND_COEFFICIENT / d + 1.0)) * d;
    }
    raw
}

/// Inverse of [`rubber_band`] (a drag that starts on a rubber-banded position continues without a jump).
fn rubber_band_inverse(p: f64, pmax: f64, d: f64) -> f64 {
    if d.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
        return p;
    }
    let raw_overshoot = |y: f64| {
        let y = js_min(y, d * (1.0 - f64::EPSILON));
        (1.0 / (1.0 - y / d) - 1.0) * d / RUBBER_BAND_COEFFICIENT
    };
    if p < 0.0 {
        return -raw_overshoot(-p);
    }
    if p > pmax {
        return pmax + raw_overshoot(p - pmax);
    }
    p
}

/// GES-154 WebKit: `r = exp(−|v| / |S − p| / 1000)` when v points at the target and `r_min ≤ r ≤ r_max`, else
/// `r_default`.
fn webkit_ratio(v: f64, from: f64, to: f64, r_min: f64, r_max: f64, r_default: f64) -> f64 {
    let dist = to - from;
    let r = (-v.abs() / dist.abs() / 1000.0).exp();
    if v * dist > 0.0 && r >= r_min && r <= r_max {
        r
    } else {
        r_default
    }
}

/// `cc::SnapFlingCurve` frame count: `n = ceil(−ln(1 − Δ(1 − 1/ρ)) / ln ρ)` (GES-154).
fn snap_fling_frames(distance: f64, rho: f64) -> f64 {
    (-(1.0 - distance * (1.0 - 1.0 / rho)).ln() / rho.ln()).ceil()
}

/// `cc::SnapFlingCurve` first delta `Δ(1 − ρ)/(1 − ρⁿ)`.
fn snap_fling_first_delta(distance: f64, rho: f64, frames: f64) -> f64 {
    distance * (1.0 - rho) / (1.0 - rho.powf(frames))
}

/// `cc::SnapFlingCurve` distance at `t_ms`: `min(first·(1 − ρ^(t/frame_ms + 1))/(1 − ρ), total)`.
fn snap_fling_distance(first: f64, rho: f64, t_ms: f64, frame_ms: f64, total: f64) -> f64 {
    let current_frame = t_ms / frame_ms + 1.0;
    let sum = first * (1.0 - rho.powf(current_frame)) / (1.0 - rho);
    if sum <= total { sum } else { total }
}

/// [`ReleaseCurve::EaseInOutInverseDelta`] parameters.
#[derive(Clone, Copy, Debug, PartialEq)]
struct InverseDelta {
    ramp_start_px: f64,
    ramp_end_px: f64,
    min_frames: f64,
    max_frames: f64,
}

fn inverse_delta_params(c: ReleaseCurve) -> Option<InverseDelta> {
    match c {
        ReleaseCurve::EaseInOutInverseDelta {
            ramp_start_px,
            ramp_end_px,
            min_frames,
            max_frames,
        } => Some(InverseDelta {
            ramp_start_px,
            ramp_end_px,
            min_frames,
            max_frames,
        }),
        _ => None,
    }
}

/// [`Projection::ChromiumNativeThenSnap`] parameters (LIVE-MEASUREMENTS §1.5 step 4).
#[derive(Clone, Copy, Debug, PartialEq)]
struct NativeFling {
    alpha: f64,
    beta: f64,
    gamma: f64,
    origin_interval_frac: f64,
    long_first_ms: f64,
    snap_update: u32,
    snap_update_long: u32,
    provisional_ms: f64,
}

fn native_fling_params(p: Projection) -> Option<NativeFling> {
    match p {
        Projection::ChromiumNativeThenSnap {
            alpha,
            beta,
            gamma,
            origin_interval_frac,
            long_first_ms,
            snap_update,
            snap_update_long,
            provisional_ms,
        } => Some(NativeFling {
            alpha,
            beta,
            gamma,
            origin_interval_frac,
            long_first_ms,
            snap_update,
            snap_update_long,
            provisional_ms,
        }),
        _ => None,
    }
}

/// Chromium `kInverseDelta` duration in ms (LIVE-MEASUREMENTS §1.4).
fn inverse_delta_ms(delta: f64, c: &InverseDelta) -> f64 {
    let slope = (c.min_frames - c.max_frames) / (c.ramp_end_px - c.ramp_start_px);
    let offset = c.max_frames - c.ramp_start_px * slope;
    let frames = clamp(offset + delta.abs() * slope, c.min_frames, c.max_frames);
    frames / DURATION_DIVISOR * 1000.0
}

/// GES-154 spec release duration `min(√|Δ|, max_frames)/60` s in ms.
fn sqrt_delta_ms(delta: f64, max_frames: f64) -> f64 {
    js_min(delta.abs().sqrt(), max_frames) / DURATION_DIVISOR * 1000.0
}

/// Aura `FlingCurve` position at curve time `t` (s).
fn native_position(c: &NativeFling, t: f64) -> f64 {
    c.alpha * (-c.gamma * t).exp() - c.beta * t - c.alpha
}

/// Aura `FlingCurve` velocity at curve time `t` (s).
fn native_velocity(c: &NativeFling, t: f64) -> f64 {
    -c.alpha * c.gamma * (-c.gamma * t).exp() - c.beta
}

/// Aura `FlingCurve` curve time (s) at which the velocity is `v`.
fn native_time_at_velocity(c: &NativeFling, v: f64) -> f64 {
    -((v + c.beta) / (-c.alpha * c.gamma)).ln() / c.gamma
}

/// Travel (≥ 0) of the native fling `tau_ms` into its phase for a release speed `speed` (px/s): the curve is
/// entered where its velocity equals `min(speed, v(0))` and stops at velocity 0.
fn native_displacement(c: &NativeFling, speed: f64, tau_ms: f64) -> f64 {
    let v0 = js_min(speed, native_velocity(c, 0.0));
    let t_off = native_time_at_velocity(c, v0);
    let t_end = native_time_at_velocity(c, 0.0);
    let t1 = js_min(t_off + js_max(tau_ms, 0.0) / 1000.0, t_end);
    native_position(c, t1) - native_position(c, t_off)
}

/// Position of an animation at frame time `now`; `true` once it has reached its target.
fn sample(anim: &mut Anim, now: Ms) -> (f64, bool) {
    let start = *anim.start.get_or_insert(now);
    let t = js_max(now - start, 0.0);
    let (from, to) = (anim.from, anim.to);
    match anim.curve {
        Curve::Exponential {
            r,
            finish_px,
            cap_ms,
        } => {
            if cap_ms.is_some_and(|cap| t >= cap) {
                return (to, true);
            }
            let p = to - (to - from) * r.powf(t);
            if (to - p).abs() < finish_px {
                (to, true)
            } else {
                (p, false)
            }
        }
        Curve::EaseInOut { duration_ms } => {
            if t >= duration_ms {
                return (to, true);
            }
            (
                from + (to - from) * EASE_IN_OUT.eval(t / duration_ms),
                false,
            )
        }
        Curve::SnapFling {
            rho,
            frame_ms,
            total,
            first,
            duration_ms,
            shown,
        } => {
            // `SnapFlingCurve::GetScrollDelta`: ends at the duration or when the distance already shown is within
            // 1 px of the target (the frame after it got there).
            if t >= duration_ms || total == 0.0 || (total - shown).abs() < SNAP_FLING_FINISH_PX {
                return (to, true);
            }
            let d = snap_fling_distance(first, rho, t, frame_ms, total);
            if let Curve::SnapFling { shown, .. } = &mut anim.curve {
                *shown = d;
            }
            (from + js_sign(to - from) * d, false)
        }
    }
}

#[cfg(test)]
#[path = "scroller_tests.rs"]
mod tests;
