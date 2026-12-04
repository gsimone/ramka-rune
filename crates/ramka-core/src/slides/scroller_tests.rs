//! Tests for `slides::scroller` (C-SCROLLER). ramka has no unit tests for this module: the carousel motion is the
//! browser's (GES-150…161, Appendix D R1). Vectors come from the spec (GES-151…158, AT-E02, AT-E24/E25/E28,
//! GES-V3/V4/V5) and from docs/LIVE-MEASUREMENTS.md §1 (Chromium profile, frozen).
use super::*;
use crate::slides::profile::{WheelSnap, profile};

const FRAME: f64 = 1000.0 / 60.0;
const MOVE_MS: f64 = 8.0;

fn close(a: f64, b: f64) -> bool {
    let tol = if b.abs() < 1.0 { 1e-9 } else { b.abs() * 1e-9 };
    (a - b).abs() <= tol
}

macro_rules! assert_close {
    ($a:expr, $b:expr) => {{
        let (a, b): (f64, f64) = ($a, $b);
        assert!(close(a, b), "{} = {} != {}", stringify!($a), a, b);
    }};
    ($a:expr, $b:expr, $tol:expr) => {{
        let (a, b, tol): (f64, f64, f64) = ($a, $b, $tol);
        assert!(
            (a - b).abs() <= tol,
            "{} = {} != {} (±{})",
            stringify!($a),
            a,
            b,
            tol
        );
    }};
}

fn uniform(n: usize, stride: f64) -> SnapSet {
    SnapSet {
        snaps: (0..n).map(|i| i as f64 * stride).collect(),
        pmax: (n - 1) as f64 * stride,
        client_width: stride,
    }
}

/// Drives a scroller on a 60 Hz frame clock and records every event with its frame time.
struct Run {
    s: Scroller,
    frame: u64,
    now: f64,
    log: Vec<(f64, ScrollerEvent)>,
}

impl Run {
    fn new(p: ScrollProfile, dir: Dir, snaps: SnapSet) -> Run {
        let mut s = Scroller::new(p, dir);
        s.set_wheel_latency(true);
        s.set_snaps(snaps);
        Run {
            s,
            frame: 0,
            now: 0.0,
            log: Vec::new(),
        }
    }
    fn chromium(n: usize, stride: f64) -> Run {
        Run::new(ScrollProfile::Chromium, Dir::Ltr, uniform(n, stride))
    }
    fn webkit(n: usize, stride: f64) -> Run {
        Run::new(ScrollProfile::WebKit, Dir::Ltr, uniform(n, stride))
    }
    fn frame(&mut self) -> Vec<ScrollerEvent> {
        self.frame += 1;
        self.now += FRAME;
        let ev = self.s.on_frame(FrameClock {
            frame: self.frame,
            now: self.now,
        });
        for e in &ev {
            self.log.push((self.now, *e));
        }
        ev
    }
    /// Runs every frame whose time is ≤ t.
    fn advance_to(&mut self, t: f64) {
        while self.now + FRAME <= t {
            self.frame();
        }
    }
    /// Frames until the scroller no longer wants one (bounded).
    fn settle(&mut self) {
        for _ in 0..2000 {
            if !self.s.wants_frame() {
                return;
            }
            self.frame();
        }
        panic!("scroller never settled");
    }
    /// Frames until every queued wheel event has reached the scroll (Chromium's main-thread round trip).
    fn flush_wheel(&mut self) -> usize {
        let mut n = 0;
        while !self.s.queued.is_empty() {
            self.frame();
            n += 1;
            assert!(n < 10, "wheel never applied");
        }
        n
    }
    /// Frames until the animation ends while a touch is down (bounded).
    fn settle_touching(&mut self) {
        for _ in 0..2000 {
            if !self.s.is_moving() {
                return;
            }
            self.frame();
        }
        panic!("animation never ended");
    }
    /// Programmatic jump to snap `i` and flush its events.
    fn rest_at(&mut self, p: f64) {
        self.s.jump_to(p);
        self.settle();
        self.log.clear();
    }
    /// Touch drag at constant speed from (x0, y0) by (dx, dy) over `duration` ms (moves every 8 ms), finger held
    /// `hold` ms, then lifted. Returns (claims, touchend time).
    fn drag(
        &mut self,
        x0: f64,
        y0: f64,
        dx: f64,
        dy: f64,
        duration: f64,
        hold: f64,
    ) -> (Vec<Claim>, f64) {
        let t0 = self.now + 1.0;
        self.s.touch_start(1, x0, y0, t0);
        let steps = (duration / MOVE_MS).ceil().max(1.0) as usize;
        let mut claims = Vec::new();
        let mut t = t0;
        for i in 1..=steps {
            t = t0 + duration * i as f64 / steps as f64;
            self.advance_to(t);
            let f = i as f64 / steps as f64;
            claims.push(self.s.touch_move(1, x0 + dx * f, y0 + dy * f, t, true));
        }
        let t_end = t + hold;
        self.advance_to(t_end);
        self.s.touch_end(1, t_end);
        (claims, t_end)
    }
    fn positions(&self) -> Vec<f64> {
        self.log
            .iter()
            .filter_map(|(_, e)| match e {
                ScrollerEvent::Position(p) => Some(*p),
                ScrollerEvent::ScrollEnd => None,
            })
            .collect()
    }
    fn scroll_ends(&self) -> usize {
        self.log
            .iter()
            .filter(|(_, e)| *e == ScrollerEvent::ScrollEnd)
            .count()
    }
}

// ---- profiles (GES-151…156, LIVE-MEASUREMENTS §1.1) -----------------------------------------------------

#[test]
fn profile_webkit_spec_values_ges_151_to_154() {
    let p = profile(ScrollProfile::WebKit);
    assert_eq!(p.touch_slop, 10.0);
    assert!(p.rubber_band);
    assert_eq!(
        p.projection,
        Projection::WebKitDeceleration { rate_per_ms: 0.998 }
    );
    assert_eq!(p.stop_rule, StopRule::GestureStartNeighbour);
    assert_eq!(
        p.snap_curve,
        SnapCurve::WebKitExponential {
            r_min: 0.990,
            r_max: 0.998,
            r_default: 0.995,
            finish_px: 0.5
        }
    );
    assert_eq!(p.release_curve, ReleaseCurve::SameAsSnap);
    assert_eq!(p.fling_threshold, 0.0);
    assert_eq!(p.trackpad_snap_max_ms, 1000.0);
    assert_eq!(p.line_px, 40.0);
    assert_eq!(p.wheel_snap, WheelSnap::Nearest);
    assert!(inverse_delta_params(p.release_curve).is_none());
    assert!(native_fling_params(p.projection).is_none());
}

#[test]
fn profile_chromium_live_measurements_1_1() {
    let p = profile(ScrollProfile::Chromium);
    assert_eq!(p.touch_slop, 15.0);
    assert!(!p.rubber_band);
    assert_eq!(
        p.stop_rule,
        StopRule::FirstBeyondLookAhead {
            look_ahead_s: 0.055
        }
    );
    assert_eq!(
        p.snap_curve,
        SnapCurve::ChromiumFling {
            rho: 0.92,
            frame_ms: 16.0,
            max_ms: 5000.0
        }
    );
    assert_eq!(p.fling_threshold, 0.0);
    assert_eq!(p.trackpad_snap_max_ms, 200.0);
    assert_eq!(p.line_px, 40.0);
    assert_eq!(p.wheel_snap, WheelSnap::DirectionalForLineDeltas);
    let id = inverse_delta_params(p.release_curve).unwrap();
    assert_eq!(
        (
            id.ramp_start_px,
            id.ramp_end_px,
            id.min_frames,
            id.max_frames
        ),
        (120.0, 480.0, 6.0, 12.0)
    );
    let nf = native_fling_params(p.projection).unwrap();
    assert_eq!((nf.alpha, nf.beta, nf.gamma), (-5707.62, 172.0, 3.7));
    assert_eq!(
        (
            nf.origin_interval_frac,
            nf.long_first_ms,
            nf.snap_update,
            nf.snap_update_long
        ),
        (0.6, 24.0, 4, 2)
    );
    assert_eq!(p.velocity, VelocityEstimator::Lsq2);
    assert!(!p.touch_stops_snap);
}

// ---- curve math (GES-152/153/154) ------------------------------------------------------------------------

#[test]
fn ges_152_rubber_band_vectors() {
    // u = −100, d = 400: −(1 − 1/(100·0.55/400 + 1))·400
    assert_close!(
        rubber_band(-100.0, 1000.0, 400.0),
        -(1.0 - 1.0 / 1.1375) * 400.0
    );
    assert_close!(rubber_band(-100.0, 1000.0, 400.0), -48.35164835164835, 1e-9);
    assert_close!(rubber_band(1100.0, 1000.0, 400.0), 1048.3516483516482, 1e-9);
    assert_eq!(rubber_band(500.0, 1000.0, 400.0), 500.0);
    // displayed overshoot never reaches d
    assert!(rubber_band(-1e9, 1000.0, 400.0) > -400.0);
    // inverse round-trips
    for raw in [-350.0, -100.0, -1.0, 0.0, 10.0, 1000.0, 1001.0, 1500.0] {
        let shown = rubber_band(raw, 1000.0, 400.0);
        assert_close!(rubber_band_inverse(shown, 1000.0, 400.0), raw, 1e-6);
    }
    // no client width → clamp
    assert_eq!(rubber_band(-50.0, 1000.0, 0.0), 0.0);
}

#[test]
fn ges_153_webkit_projection_is_0_499_v() {
    let s = Scroller::new(ScrollProfile::WebKit, Dir::Ltr);
    assert_close!(s.projection(1000.0), 499.0, 1e-9);
    assert_close!(s.projection(-2000.0), -998.0, 1e-9);
}

#[test]
fn ges_154_webkit_ratio() {
    // r = exp(−|v| / |S − p| / 1000) within [0.990, 0.998]
    assert_close!(
        webkit_ratio(1000.0, 0.0, 200.0, 0.99, 0.998, 0.995),
        (-0.005f64).exp()
    );
    // too slow (r > 0.998) / too fast (r < 0.990) → default
    assert_eq!(webkit_ratio(100.0, 0.0, 200.0, 0.99, 0.998, 0.995), 0.995);
    assert_eq!(webkit_ratio(10000.0, 0.0, 200.0, 0.99, 0.998, 0.995), 0.995);
    // velocity pointing away from the target → default
    assert_eq!(webkit_ratio(-1000.0, 0.0, 200.0, 0.99, 0.998, 0.995), 0.995);
    assert_eq!(webkit_ratio(0.0, 0.0, 200.0, 0.99, 0.998, 0.995), 0.995);
}

#[test]
fn ges_154_snap_fling_curve_vectors() {
    // Δ = 100 px, ρ = 0.92: n = ceil(−ln(1 − 100(1 − 1/0.92)) / ln 0.92) = 28 frames (448 ms)
    let n = snap_fling_frames(100.0, 0.92);
    assert_eq!(n, 28.0);
    let first = snap_fling_first_delta(100.0, 0.92, n);
    assert_close!(first, 100.0 * 0.08 / (1.0 - 0.92f64.powi(28)));
    assert_close!(first, 8.857_8, 1e-4);
    // the last delta is ≤ 1 px, one frame fewer would not be
    assert!(first * 0.92f64.powi(27) <= 1.0);
    let first27 = snap_fling_first_delta(100.0, 0.92, 27.0);
    assert!(first27 * 0.92f64.powi(26) > 1.0);
    // distance(t) = first·(1 − ρ^(t/16 + 1))/(1 − ρ), capped at Δ
    assert_close!(snap_fling_distance(first, 0.92, 0.0, 16.0, 100.0), first);
    assert_close!(
        snap_fling_distance(first, 0.92, 16.0, 16.0, 100.0),
        first + first * 0.92
    );
    assert_eq!(
        snap_fling_distance(first, 0.92, 10_000.0, 16.0, 100.0),
        100.0
    );
}

#[test]
fn ges_154_chromium_inverse_delta_duration() {
    let c = inverse_delta_params(profile(ScrollProfile::Chromium).release_curve).unwrap();
    // clamp(14 − |Δ|/60, 6, 12)/60 s
    assert_close!(inverse_delta_ms(50.0, &c), 200.0);
    assert_close!(inverse_delta_ms(120.0, &c), 200.0);
    assert_close!(inverse_delta_ms(300.0, &c), 150.0);
    assert_close!(inverse_delta_ms(-300.0, &c), 150.0);
    assert_close!(
        inverse_delta_ms(280.0, &c),
        (14.0 - 280.0 / 60.0) / 60.0 * 1000.0
    );
    assert_close!(inverse_delta_ms(480.0, &c), 100.0);
    assert_close!(inverse_delta_ms(5000.0, &c), 100.0);
    // GES-154 spec curve (kept for ReleaseCurve::EaseInOutSqrt without the measured override)
    assert_close!(sqrt_delta_ms(400.0, 42.0), 20.0 / 60.0 * 1000.0);
    assert_close!(sqrt_delta_ms(10_000.0, 42.0), 700.0);
}

#[test]
fn chromium_native_fling_curve() {
    let nf = native_fling_params(profile(ScrollProfile::Chromium).projection).unwrap();
    // v(0) = −αγ − β = 20 946.194 px/s (LIVE-MEASUREMENTS §1.5 "min(v, 20 946 px/s)")
    assert_close!(native_velocity(&nf, 0.0), 5707.62 * 3.7 - 172.0);
    assert_close!(
        native_time_at_velocity(&nf, native_velocity(&nf, 0.123)),
        0.123,
        1e-12
    );
    // 4000 px/s for 50 ms: α(e^(−γ(t+0.05)) − e^(−γt)) − 0.05β with e^(−γt) = (v + β)/(−αγ)
    let e = (4000.0 + 172.0) / (5707.62 * 3.7);
    let expected = -5707.62 * e * ((-3.7f64 * 0.05).exp() - 1.0) - 172.0 * 0.05;
    assert_close!(native_displacement(&nf, 4000.0, 50.0), expected, 1e-9);
    assert!(native_displacement(&nf, 4000.0, 50.0) < 4000.0 * 0.05);
    // capped at the curve's v(0); stops at velocity 0; nothing before the phase starts
    assert_close!(
        native_displacement(&nf, 1e9, 50.0),
        native_position(&nf, 0.05) - native_position(&nf, 0.0)
    );
    let t_end = native_time_at_velocity(&nf, 0.0);
    assert_close!(
        native_displacement(&nf, 150.0, 10_000.0),
        native_position(&nf, t_end) - native_position(&nf, native_time_at_velocity(&nf, 150.0))
    );
    assert_eq!(native_displacement(&nf, 2000.0, -5.0), 0.0);
}

#[test]
fn velocity_window_is_100_ms_before_release() {
    let samples = [(0.0, 0.0), (50.0, -50.0), (100.0, -100.0), (150.0, -150.0)];
    assert_close!(velocity(&samples, 150.0), -1000.0);
    // hold ≥ 100 ms ⇒ v = 0 (LIVE-MEASUREMENTS §1.5)
    assert_eq!(velocity(&samples, 300.0), 0.0);
    // one sample in the window ⇒ 0
    assert_eq!(velocity(&samples, 240.0), 0.0);
}

// ---- touch drag (GES-151/152, GES-V3) --------------------------------------------------------------------

#[test]
fn ges_v3_chromium_slop_15_px_subtracted() {
    // GES-V3-slop-pixel: 1 px / 8 ms from x = 300; first delivered move at x = 284.
    let mut r = Run::chromium(10, 412.0);
    r.s.touch_start(1, 300.0, 400.0, 0.0);
    for i in 1..=15 {
        let c =
            r.s.touch_move(1, 300.0 - i as f64, 400.0, i as f64 * MOVE_MS, true);
        assert_eq!(c, Claim::Pending, "travel {i}");
        assert_eq!(r.s.position(), 0.0);
    }
    assert_eq!(r.s.touch_move(1, 284.0, 400.0, 128.0, true), Claim::Claimed);
    // scroll travel = finger travel − 15 (no jump)
    assert_eq!(r.s.position(), 1.0);
    for i in 17..=60 {
        r.s.touch_move(1, 300.0 - i as f64, 400.0, i as f64 * MOVE_MS, true);
        assert_close!(r.s.position(), i as f64 - 15.0);
    }
    assert!(r.s.has_contact());
}

#[test]
fn ges_151_slop_is_euclidean_and_y_is_ignored() {
    let mut r = Run::chromium(10, 412.0);
    r.s.touch_start(1, 300.0, 400.0, 0.0);
    // (−12, 12): distance 16.97 > 15 ⇒ claim; the slop is subtracted along the travel vector.
    assert_eq!(r.s.touch_move(1, 288.0, 412.0, 8.0, true), Claim::Claimed);
    let dist = (12.0f64 * 12.0 + 12.0 * 12.0).sqrt();
    assert_close!(r.s.position(), 12.0 * (1.0 - 15.0 / dist));
    let p = r.s.position();
    // y movement is ignored
    r.s.touch_move(1, 288.0, 500.0, 16.0, true);
    assert_eq!(r.s.position(), p);
    r.s.touch_move(1, 278.0, 300.0, 24.0, true);
    assert_close!(r.s.position(), p + 10.0);
}

#[test]
fn ges_151_webkit_slop_10() {
    let mut r = Run::webkit(10, 400.0);
    r.s.touch_start(1, 300.0, 400.0, 0.0);
    assert_eq!(r.s.touch_move(1, 290.0, 400.0, 8.0, true), Claim::Pending);
    assert_eq!(r.s.touch_move(1, 289.0, 400.0, 16.0, true), Claim::Claimed);
    assert_close!(r.s.position(), 1.0);
}

#[test]
fn ges_151_rtl_follows_the_finger_the_other_way() {
    let mut r = Run::new(ScrollProfile::Chromium, Dir::Rtl, uniform(10, 412.0));
    r.s.touch_start(1, 100.0, 400.0, 0.0);
    // RTL: p = p_claim + (x − x_claim): the finger moves right to advance.
    r.s.touch_move(1, 120.0, 400.0, 8.0, true);
    assert_close!(r.s.position(), 5.0);
    r.s.touch_move(1, 220.0, 400.0, 16.0, true);
    assert_close!(r.s.position(), 105.0);
    // fast rightward flick in RTL flings toward higher indices: v = 200 px / 24 ms = 8333 px/s ⇒ look-ahead
    // 185 + 458 = 643 ⇒ first snap beyond is S_2
    r.s.touch_move(1, 300.0, 400.0, 24.0, true);
    assert_close!(r.s.position(), 185.0);
    r.s.touch_end(1, 24.0);
    r.settle();
    assert_eq!(r.s.position(), 824.0);
}

#[test]
fn ges_203_204_refusals() {
    // arbitration refuses ⇒ sticky Refused, no motion
    let mut r = Run::chromium(10, 412.0);
    r.s.touch_start(1, 300.0, 400.0, 0.0);
    assert_eq!(r.s.touch_move(1, 280.0, 400.0, 8.0, false), Claim::Refused);
    assert_eq!(r.s.touch_move(1, 200.0, 400.0, 16.0, true), Claim::Refused);
    assert_eq!(r.s.position(), 0.0);
    assert!(!r.s.has_contact());
    r.s.touch_end(1, 24.0);
    assert!(!r.s.wants_frame());

    // purely vertical travel has no horizontal motion ⇒ refused
    let mut r = Run::chromium(10, 412.0);
    r.s.touch_start(1, 300.0, 400.0, 0.0);
    assert_eq!(r.s.touch_move(1, 300.0, 430.0, 8.0, true), Claim::Refused);

    // GES-204: a second finger before the claim ⇒ no claim for the rest of the sequence
    let mut r = Run::chromium(10, 412.0);
    r.s.touch_start(1, 300.0, 400.0, 0.0);
    r.s.touch_start(2, 200.0, 400.0, 4.0);
    assert_eq!(r.s.touch_move(1, 250.0, 400.0, 8.0, true), Claim::Refused);
    assert_eq!(r.s.position(), 0.0);

    // a second finger after the claim keeps the claim
    let mut r = Run::chromium(10, 412.0);
    r.s.touch_start(1, 300.0, 400.0, 0.0);
    assert_eq!(r.s.touch_move(1, 250.0, 400.0, 8.0, true), Claim::Claimed);
    r.s.touch_start(2, 200.0, 400.0, 12.0);
    assert_eq!(r.s.touch_move(1, 240.0, 400.0, 16.0, true), Claim::Claimed);
    assert_close!(r.s.position(), 45.0);

    // GES-129: user scrolling disabled ⇒ refused
    let mut r = Run::chromium(10, 412.0);
    r.s.set_user_scroll_enabled(false);
    assert!(!r.s.user_scroll_enabled());
    r.s.touch_start(1, 300.0, 400.0, 0.0);
    assert_eq!(r.s.touch_move(1, 250.0, 400.0, 8.0, true), Claim::Refused);
}

#[test]
fn ges_152_chromium_hard_clamp_no_rubber_band() {
    // GES-152-edge: dragging 200 px toward −inline at index 0 keeps p = 0 on every frame; nothing moves on release.
    let mut r = Run::chromium(10, 412.0);
    let (claims, _) = r.drag(100.0, 400.0, 200.0, 0.0, 400.0, 250.0);
    assert!(claims.contains(&Claim::Claimed));
    r.settle();
    assert!(r.positions().is_empty());
    assert_eq!(r.s.position(), 0.0);
    assert_eq!(r.scroll_ends(), 0);

    // deltas are incremental: reversing at the edge scrolls back immediately
    let mut r = Run::chromium(10, 412.0);
    r.s.touch_start(1, 100.0, 400.0, 0.0);
    r.s.touch_move(1, 300.0, 400.0, 8.0, true);
    assert_eq!(r.s.position(), 0.0);
    r.s.touch_move(1, 250.0, 400.0, 16.0, true);
    assert_eq!(r.s.position(), 50.0);
}

#[test]
fn ges_152_webkit_rubber_band_and_spring_back() {
    let mut r = Run::webkit(10, 400.0);
    r.s.touch_start(1, 100.0, 400.0, 0.0);
    // slop 10, then 100 px of raw overshoot below 0
    r.s.touch_move(1, 210.0, 400.0, 8.0, true);
    assert_close!(r.s.position(), -48.35164835164835, 1e-9);
    r.frame();
    assert_eq!(r.positions(), vec![r.s.position()]);
    // hold, lift: springs back to S_0 with the exponential curve, ends exactly on it
    r.advance_to(400.0);
    r.s.touch_end(1, 400.0);
    r.settle();
    assert_eq!(r.s.position(), 0.0);
    let ps = r.positions();
    assert!(ps.windows(2).all(|w| w[1] >= w[0]));
    assert_eq!(r.scroll_ends(), 1);
}

// ---- release targets (GES-153, GES-V4) -------------------------------------------------------------------

/// Chromium, Pixel stride 432, rest at index 5, drag `f` widths of scroll travel, hold 250 ms, lift.
fn chromium_slow_drag(f: f64) -> f64 {
    let mut r = Run::chromium(12, 432.0);
    r.rest_at(5.0 * 432.0);
    let travel = f * 432.0 + 15.0;
    r.drag(380.0, 400.0, -travel, 0.0, travel / 0.5, 250.0);
    assert_close!(r.s.position(), 2160.0 + f * 432.0, 1e-6);
    r.settle();
    r.s.position()
}

#[test]
fn ges_v4a_chromium_slow_drags_go_to_the_nearest_snap() {
    // LIVE-MEASUREMENTS §1.4: nearest, no snap-stop limit (1.9 ⇒ 5 → 7).
    assert_eq!(chromium_slow_drag(0.4), 5.0 * 432.0);
    assert_eq!(chromium_slow_drag(0.6), 6.0 * 432.0);
    assert_eq!(chromium_slow_drag(1.4), 6.0 * 432.0);
    assert_eq!(chromium_slow_drag(1.6), 7.0 * 432.0);
    assert_eq!(chromium_slow_drag(1.9), 7.0 * 432.0);
}

/// Chromium flick: rest at 5, scroll travel `travel` px at `speed` px/s (finger leftward), lift without hold.
fn chromium_flick(travel: f64, speed: f64) -> (f64, Run) {
    let mut r = Run::chromium(12, 432.0);
    r.rest_at(5.0 * 432.0);
    let finger = travel + 15.0;
    r.drag(380.0, 400.0, -finger, 0.0, finger / speed * 1000.0, 0.0);
    r.settle();
    (r.s.position(), r)
}

#[test]
fn ges_v4_chromium_fling_targets_first_snap_beyond_look_ahead() {
    // GES-V4s-sweep-150: 150 px/s released at 24 % of the step still advances.
    assert_eq!(chromium_flick(0.24 * 432.0, 150.0).0, 6.0 * 432.0);
    // GES-V4b-flick-4000: release 250 px past S_5: 2410 + 4000·0.055 = 2630 > S_6 ⇒ two slides (5 → 7).
    assert_eq!(chromium_flick(250.0, 4000.0).0, 7.0 * 432.0);
    // same release at 2000 px/s: 2410 + 110 = 2520 < S_6 ⇒ 6.
    assert_eq!(chromium_flick(250.0, 2000.0).0, 6.0 * 432.0);
}

#[test]
fn ges_v4c_chromium_reverse_flick_goes_past_the_start_slide() {
    // 0.6 drag forward, then a fast flick back: the target is the first snap below p + v·0.055 (5 → 4).
    let mut r = Run::chromium(12, 432.0);
    r.rest_at(5.0 * 432.0);
    let t0 = r.now + 1.0;
    r.s.touch_start(1, 380.0, 400.0, t0);
    let mut x = 380.0;
    let mut t = t0;
    // forward 0.6·432 + 15 px at 1000 px/s
    while x > 380.0 - (0.6 * 432.0 + 15.0) {
        x -= 8.0;
        t += MOVE_MS;
        r.advance_to(t);
        r.s.touch_move(1, x, 400.0, t, true);
    }
    // back 416 px at 4000 px/s (the whole 100 ms velocity window is the reverse motion)
    for _ in 0..13 {
        x += 32.0;
        t += MOVE_MS;
        r.advance_to(t);
        r.s.touch_move(1, x, 400.0, t, true);
    }
    // released between S_4 and S_5, moving backward: first snap below p + v·0.055
    let p_rel = r.s.position();
    assert!(p_rel > 1728.0 && p_rel < 2160.0);
    assert_close!(
        r.s.touch
            .as_ref()
            .map_or(0.0, |_| velocity(&r.s.touch.as_ref().unwrap().samples, t)),
        4000.0,
        1e-6
    );
    r.s.touch_end(1, t);
    r.settle();
    assert_eq!(r.s.position(), 4.0 * 432.0);
}

#[test]
fn ges_154_chromium_fling_motion_native_updates_then_snap_fling_curve() {
    // LIVE-MEASUREMENTS §1.5 step 4: the Aura curve (origin t_last − 0.6·Δ) is applied once per frame, the update
    // generated at the previous frame's time; the 4th update is replaced by the snap curve from the position
    // reached, toward the first snap beyond it, with that update's time as the curve origin.
    let mut r = Run::chromium(12, 432.0);
    r.rest_at(5.0 * 432.0);
    let finger = 250.0 + 15.0;
    let (_, t_end) = r.drag(380.0, 400.0, -finger, 0.0, finger / 4000.0 * 1000.0, 0.0);
    let p_rel = r.s.position();
    r.log.clear();
    assert!(r.s.is_moving() && r.s.wants_frame());
    let nf = native_fling_params(profile(ScrollProfile::Chromium).projection).unwrap();
    let steps = (finger / 4000.0 * 1000.0 / MOVE_MS).ceil();
    let interval = finger / 4000.0 * 1000.0 / steps;
    let t0 = t_end - 0.6 * interval;
    let mut prev = r.now;
    let mut updates = 0;
    let mut snap: Option<(f64, f64, f64, f64, f64)> = None;
    loop {
        r.frame();
        let (now, p) = (r.now, r.s.position());
        if !r.s.is_moving() {
            assert_eq!(p, 7.0 * 432.0);
            break;
        }
        let b = prev;
        prev = now;
        let expected = match snap {
            Some((from, total, first, b0, _)) => {
                from + snap_fling_distance(first, 0.92, now - b0, 16.0, total)
            }
            None if b <= t_end => p_rel,
            None => {
                updates += 1;
                let reached = p_rel + native_displacement(&nf, 4000.0, b - t0);
                if updates < 4 {
                    reached
                } else {
                    let from = p_rel + native_displacement(&nf, 4000.0, (b - FRAME) - t0);
                    // the first snap beyond the reached position: S_6 or, past it, S_7
                    let to = if from < 6.0 * 432.0 { 6.0 } else { 7.0 } * 432.0;
                    let total = to - from;
                    let n = snap_fling_frames(total, 0.92);
                    let first = snap_fling_first_delta(total, 0.92, n);
                    snap = Some((from, total, first, b, to));
                    from + snap_fling_distance(first, 0.92, now - b, 16.0, total)
                }
            }
        };
        assert_close!(p, expected, 1e-6);
    }
    assert_eq!(updates, 4);
    r.settle();
    let ps = r.positions();
    assert!(ps.windows(2).all(|w| w[1] > w[0]));
    assert_eq!(*ps.last().unwrap(), 7.0 * 432.0);
    // GES-158: one scroll end, on the frame after the last position change
    assert_eq!(r.scroll_ends(), 1);
    assert_eq!(r.log.last().unwrap().1, ScrollerEvent::ScrollEnd);
    let last_pos_t = r
        .log
        .iter()
        .rev()
        .find(|(_, e)| matches!(e, ScrollerEvent::Position(_)))
        .unwrap()
        .0;
    assert_close!(r.log.last().unwrap().0 - last_pos_t, FRAME, 1e-9);
}

#[test]
fn chromium_velocity_is_lsq2() {
    // constant speed: exact
    let samples: Vec<(f64, f64)> = (0..10)
        .map(|i| (i as f64 * 8.0, -2.0 * i as f64 * 8.0))
        .collect();
    assert_close!(velocity_lsq2(&samples, 72.0), -2000.0, 1e-6);
    // decelerating x = 2000τ − 5000τ² (τ s): the slope at the newest sample
    let samples: Vec<(f64, f64)> = (0..12)
        .map(|i| {
            let t = i as f64 * 8.0 / 1000.0;
            (i as f64 * 8.0, 2000.0 * t - 5000.0 * t * t)
        })
        .collect();
    assert_close!(
        velocity_lsq2(&samples, 88.0),
        2000.0 - 10_000.0 * 0.088,
        1e-6
    );
    // the lift ≥ 80 ms after the newest move ⇒ 0; two samples ⇒ slope
    assert_eq!(velocity_lsq2(&samples, 168.0), 0.0);
    assert_close!(velocity_lsq2(&[(0.0, 0.0), (10.0, 5.0)], 10.0), 500.0, 1e-9);
}

#[test]
fn ges_154_chromium_release_without_fling_ease_in_out() {
    let mut r = Run::chromium(12, 432.0);
    r.rest_at(5.0 * 432.0);
    let travel = 100.0;
    r.drag(380.0, 400.0, -(travel + 15.0), 0.0, 230.0, 250.0);
    let from = r.s.position();
    assert_close!(from, 2260.0, 1e-9);
    r.log.clear();
    // first frame after touchend: the animation starts (no motion yet)
    assert!(r.frame().is_empty());
    let start = r.now;
    let duration = inverse_delta_ms(
        2160.0 - from,
        &inverse_delta_params(profile(ScrollProfile::Chromium).release_curve).unwrap(),
    );
    assert_close!(duration, 200.0);
    while r.s.is_moving() {
        r.frame();
        let t = r.now - start;
        if t >= duration {
            assert_eq!(r.s.position(), 2160.0);
        } else {
            assert_close!(
                r.s.position(),
                from + (2160.0 - from) * EASE_IN_OUT.eval(t / duration),
                1e-9
            );
        }
    }
    r.settle();
    assert_eq!(r.s.position(), 2160.0);
    assert_eq!(r.scroll_ends(), 1);
}

#[test]
fn ges_153_webkit_limits_to_gesture_start_neighbours() {
    // fast flick: D = 0.499·v ≫ one slide, limited to i0 + 1
    let mut r = Run::webkit(12, 400.0);
    r.rest_at(2000.0);
    r.drag(380.0, 400.0, -110.0, 0.0, 110.0 / 4.0, 0.0);
    r.settle();
    assert_eq!(r.s.position(), 2400.0);

    // slow drag of 1.9 widths: nearest is i0 + 2, limited to i0 + 1
    let mut r = Run::webkit(12, 400.0);
    r.rest_at(2000.0);
    r.drag(380.0, 400.0, -(1.9 * 400.0 + 10.0), 0.0, 1000.0, 250.0);
    assert_close!(r.s.position(), 2760.0, 1e-9);
    r.settle();
    assert_eq!(r.s.position(), 2400.0);

    // slow drag of 0.4 widths: back to i0
    let mut r = Run::webkit(12, 400.0);
    r.rest_at(2000.0);
    r.drag(380.0, 400.0, -(0.4 * 400.0 + 10.0), 0.0, 400.0, 250.0);
    r.settle();
    assert_eq!(r.s.position(), 2000.0);

    // small flick: p* = p + 0.499·v crosses the midpoint
    let mut r = Run::webkit(12, 400.0);
    r.rest_at(2000.0);
    r.drag(380.0, 400.0, -(60.0 + 10.0), 0.0, 70.0 / 0.4, 0.0);
    // v = 400 px/s ⇒ D = 199.6, p* = 2259.6 ⇒ 6
    r.settle();
    assert_eq!(r.s.position(), 2400.0);
}

#[test]
fn ges_154_webkit_exponential_curve() {
    let mut r = Run::webkit(12, 400.0);
    r.rest_at(2000.0);
    // v = 1000 px/s, p_rel = 2100: r = exp(−1000/300/1000)
    let (_, _) = r.drag(380.0, 400.0, -110.0, 0.0, 110.0, 0.0);
    let from = r.s.position();
    assert_close!(from, 2100.0, 1e-9);
    r.log.clear();
    // first frame after touchend: the animation starts (no motion yet)
    r.frame();
    assert_eq!(r.s.position(), from);
    let start = r.now;
    let ratio = (-1000.0f64 / 300.0 / 1000.0).exp();
    assert!((0.99..=0.998).contains(&ratio));
    while r.s.is_moving() {
        r.frame();
        let expected = 2400.0 - (2400.0 - from) * ratio.powf(r.now - start);
        if r.s.is_moving() {
            assert_close!(r.s.position(), expected, 1e-6);
        } else {
            // finish when |S − p| < 0.5, then p = S
            assert!((2400.0 - expected).abs() < 0.5);
            assert_eq!(r.s.position(), 2400.0);
        }
    }
}

// ---- interruption (GES-155) ------------------------------------------------------------------------------

#[test]
fn ges_155_chromium_stationary_touch_leaves_the_snap_running() {
    // LIVE-MEASUREMENTS §1.6 (GES-155-interrupt-{desk,pixel}): a second touch 76 ms after a 2000 px/s release does
    // not stop the snap-fling curve; the lift without motion does nothing.
    let mut r = Run::chromium(12, 432.0);
    r.rest_at(5.0 * 432.0);
    let finger = 100.0 + 15.0;
    let (_, t_end) = r.drag(380.0, 400.0, -finger, 0.0, finger / 2000.0 * 1000.0, 0.0);
    r.advance_to(t_end + 76.0);
    assert!(r.s.is_moving());
    r.s.touch_start(1, 200.0, 400.0, r.now + 1.0);
    assert!(r.s.is_moving() && r.s.has_contact());
    let mut last = r.s.position();
    for _ in 0..5 {
        r.frame();
        assert!(r.s.position() > last);
        last = r.s.position();
    }
    r.settle_touching();
    assert_eq!(r.s.position(), 6.0 * 432.0);
    r.s.touch_end(1, r.now + 1.0);
    r.settle();
    assert_eq!(r.s.position(), 6.0 * 432.0);
    assert_eq!(r.scroll_ends(), 1);

    // the touch's scroll begin (past the slop) stops it; the lift without motion snaps to the nearest
    let mut r = Run::chromium(12, 432.0);
    r.rest_at(5.0 * 432.0);
    let (_, t_end) = r.drag(380.0, 400.0, -finger, 0.0, finger / 2000.0 * 1000.0, 0.0);
    r.advance_to(t_end + 76.0);
    let t = r.now + 1.0;
    r.s.touch_start(1, 200.0, 400.0, t);
    assert_eq!(
        r.s.touch_move(1, 184.0, 400.0, t + 8.0, true),
        Claim::Claimed
    );
    assert!(!r.s.is_moving());
    let held = r.s.position();
    for _ in 0..10 {
        r.frame();
    }
    assert_eq!(r.s.position(), held);
    r.s.touch_end(1, r.now + 200.0);
    r.settle();
    let nearest = if held - 2160.0 < 216.0 {
        2160.0
    } else {
        2592.0
    };
    assert_eq!(r.s.position(), nearest);

    // a touch during the native phase cancels it: the content snaps to the nearest snap
    let mut r = Run::chromium(12, 432.0);
    r.rest_at(5.0 * 432.0);
    let (_, t_end) = r.drag(380.0, 400.0, -finger, 0.0, finger / 2000.0 * 1000.0, 0.0);
    r.advance_to(t_end + 20.0);
    r.s.touch_start(1, 200.0, 400.0, r.now + 1.0);
    let at = r.s.position();
    r.settle_touching();
    assert_eq!(
        r.s.position(),
        if at - 2160.0 < 216.0 { 2160.0 } else { 2592.0 }
    );
}

#[test]
fn ges_155_webkit_interrupt_uses_the_animation_target_as_i0() {
    let mut r = Run::webkit(12, 400.0);
    r.rest_at(2000.0);
    r.drag(380.0, 400.0, -110.0, 0.0, 110.0, 0.0);
    r.frame();
    r.frame();
    let t = r.now + 1.0;
    r.s.touch_start(1, 300.0, 400.0, t);
    assert_eq!(r.s.touch.as_ref().unwrap().i0, 6);
    r.s.touch_end(1, t + 50.0);
    r.settle();
    // v = 0 ⇒ nearest of the frozen position (still before the midpoint ⇒ 5), within i0 ± 1
    assert_eq!(r.s.position(), 2000.0);
}

// ---- wheel / trackpad (GES-156, GES-160, AT-E02, GES-V5) ---------------------------------------------------

#[test]
fn at_e02_horizontal_wheel_1000_advances_one_step() {
    // stride 1280, midpoint 640: one pixel-precise wheel Δx = +1000 ⇒ index 1.
    let mut r = Run::chromium(48, 1280.0);
    r.advance_to(100.0);
    assert!(r.s.wheel(1000.0, ScrollPhase::Unknown, true, r.now + 1.0));
    assert!(r.s.has_contact());
    // LIVE-MEASUREMENTS §1.7: dispatched on the first frame at or after the event, shown two frames later
    assert!(r.frame().is_empty());
    assert!(r.frame().is_empty());
    let origin = r.now;
    assert_eq!(r.frame(), vec![ScrollerEvent::Position(1000.0)]);
    // the next frame snaps, the curve's origin the compositor frame that applied the delta (one frame back)
    let duration = (14.0 - 280.0 / 60.0) / 60.0 * 1000.0;
    while r.s.is_moving() || r.s.has_contact() {
        r.frame();
        let t = r.now - origin;
        if t < duration {
            assert_close!(
                r.s.position(),
                1000.0 + 280.0 * EASE_IN_OUT.eval(t / duration),
                1e-9
            );
        }
    }
    r.settle();
    assert_eq!(r.s.position(), 1280.0);
    assert_eq!(r.scroll_ends(), 1);
}

#[test]
fn ges_v5_precise_wheel_snaps_to_nearest_no_snap_stop() {
    // GES-156-wheel-notch-100: 5 → 5 (snaps back)
    let mut r = Run::chromium(12, 1280.0);
    r.rest_at(5.0 * 1280.0);
    r.s.wheel(100.0, ScrollPhase::Unknown, true, r.now + 1.0);
    r.settle();
    assert_eq!(r.s.position(), 5.0 * 1280.0);
    // UI-711-wheel-1000 from index 2: passes index 3's stop, nearest is 3
    let mut r = Run::chromium(12, 1280.0);
    r.rest_at(2.0 * 1280.0);
    r.s.wheel(1000.0, ScrollPhase::Unknown, true, r.now + 1.0);
    r.settle();
    assert_eq!(r.s.position(), 3.0 * 1280.0);
    // a 1200 px stream crosses three slides of 432 (4 → 7)
    let mut r = Run::chromium(12, 432.0);
    r.rest_at(4.0 * 432.0);
    for _ in 0..12 {
        let t = r.now + 1.0;
        r.s.wheel(100.0, ScrollPhase::Contact, true, t);
        r.frame();
        assert!(!r.s.is_moving());
    }
    r.flush_wheel();
    r.settle();
    assert_eq!(r.s.position(), 7.0 * 432.0);
}

#[test]
fn ges_156_line_wheel_notch_steps_one_slide_in_its_direction() {
    // LIVE-MEASUREMENTS §1.7-1.8 (ICR C-SCROLLER-2): a non-precise 100 px notch from index 5 goes to 6, where a
    // precise one snaps back to 5; backwards to 4.
    let mut r = Run::chromium(12, 1280.0);
    r.rest_at(5.0 * 1280.0);
    r.s.wheel(100.0, ScrollPhase::Unknown, false, r.now + 1.0);
    r.settle();
    assert_eq!(r.s.position(), 6.0 * 1280.0);
    let mut r = Run::chromium(12, 1280.0);
    r.rest_at(5.0 * 1280.0);
    r.s.wheel(-120.0, ScrollPhase::Unknown, false, r.now + 1.0);
    r.settle();
    assert_eq!(r.s.position(), 4.0 * 1280.0);
    // WebKit keeps the nearest rule for line wheels.
    let mut r = Run::webkit(12, 1280.0);
    r.rest_at(5.0 * 1280.0);
    r.s.wheel(100.0, ScrollPhase::Unknown, false, r.now + 1.0);
    r.settle();
    assert_eq!(r.s.position(), 5.0 * 1280.0);
}

#[test]
fn ges_156_wheel_interrupts_a_snap_and_clamps_at_the_ends() {
    let mut r = Run::chromium(4, 1000.0);
    r.s.wheel(300.0, ScrollPhase::Unknown, true, 1.0);
    r.flush_wheel();
    r.frame();
    r.frame();
    assert!(r.s.is_moving());
    let p = r.s.position();
    assert!(p < 300.0 && p > 0.0);
    // a new wheel stops the snap and scrolls from the current position
    assert!(r.s.wheel(-5000.0, ScrollPhase::Unknown, true, r.now + 1.0));
    r.flush_wheel();
    assert!(!r.s.is_moving());
    assert_eq!(r.s.position(), 0.0);
    r.settle();
    assert_eq!(r.s.position(), 0.0);
    assert!(r.s.wheel(1e6, ScrollPhase::Unknown, true, r.now + 1.0));
    r.flush_wheel();
    assert_eq!(r.s.position(), 3000.0);
    // zero deltas are not consumed
    assert!(!r.s.wheel(0.0, ScrollPhase::Unknown, true, r.now + 2.0));
}

#[test]
fn ges_160_chromium_momentum_hands_over_to_the_snap_fling_curve() {
    // cc::SnapFlingController on inertial (momentum) wheels: they scroll until one decays below 0.96 of the
    // previous, which is replaced by the snap-fling curve from the current position toward the first snap beyond
    // it (time origin: that event); later momentum events are swallowed.
    let mut r = Run::chromium(12, 432.0);
    r.rest_at(5.0 * 432.0);
    for _ in 0..8 {
        let t = r.now + 1.0;
        r.s.wheel(20.0, ScrollPhase::Contact, true, t);
        r.frame();
    }
    r.flush_wheel();
    let p = r.s.position();
    assert_eq!(p, 2160.0 + 160.0);
    // first momentum event: applied (no previous inertial delta to compare)
    assert!(r.s.wheel(19.5, ScrollPhase::Momentum, true, r.now + 1.0));
    r.flush_wheel();
    assert_eq!(r.s.position(), p + 19.5);
    assert!(!r.s.is_moving());
    // 19.0 / 19.5 = 0.974 ≥ 0.96: applied; 18 / 19 = 0.947: the snap curve takes over from here
    assert!(r.s.wheel(19.0, ScrollPhase::Momentum, true, r.now + 1.0));
    r.flush_wheel();
    let from = r.s.position();
    assert_eq!(from, p + 38.5);
    let t = r.now + 1.0;
    assert!(r.s.wheel(18.0, ScrollPhase::Momentum, true, t));
    r.flush_wheel();
    assert!(r.s.is_moving());
    let total = 6.0 * 432.0 - from;
    let n = snap_fling_frames(total, 0.92);
    let first = snap_fling_first_delta(total, 0.92, n);
    assert_close!(
        r.s.position(),
        from + snap_fling_distance(first, 0.92, r.now - t, 16.0, total),
        1e-9
    );
    while r.s.is_moving() {
        assert!(r.s.wheel(15.0, ScrollPhase::Momentum, true, r.now + 1.0));
        r.frame();
    }
    assert_eq!(r.s.position(), 6.0 * 432.0);
    r.settle();
    assert_eq!(r.s.position(), 6.0 * 432.0);
    assert_eq!(r.scroll_ends(), 1);
    // a new contact gesture scrolls again
    assert!(r.s.wheel(-10.0, ScrollPhase::Contact, true, r.now + 1.0));
    r.flush_wheel();
    assert_eq!(r.s.position(), 6.0 * 432.0 - 10.0);
    assert!(r.s.has_contact());
}

#[test]
fn ges_160_chromium_momentum_that_never_decays_snaps_at_its_end() {
    let mut r = Run::chromium(12, 432.0);
    r.rest_at(5.0 * 432.0);
    for _ in 0..3 {
        r.s.wheel(30.0, ScrollPhase::Momentum, true, r.now + 1.0);
        r.frame();
    }
    r.flush_wheel();
    assert_eq!(r.s.position(), 2160.0 + 90.0);
    r.settle();
    assert_eq!(r.s.position(), 2160.0);
}

#[test]
fn ges_154_webkit_trackpad_snap_is_capped_at_1_s() {
    let mut r = Run::webkit(12, 400.0);
    r.rest_at(2000.0);
    r.s.wheel(150.0, ScrollPhase::Unknown, true, r.now + 1.0);
    r.frame();
    r.frame();
    let start = r.now;
    while r.s.is_moving() {
        r.frame();
    }
    assert_eq!(r.s.position(), 2000.0);
    assert!(r.now - start <= 1000.0 + FRAME);
    // r_default 0.995 from 150 px would need ~1100 ms to reach 0.5 px: the cap ends it
    assert!(r.now - start >= 1000.0);
}

#[test]
fn ges_129_user_scroll_disabled_preserves_position() {
    let mut r = Run::chromium(12, 432.0);
    r.rest_at(432.0);
    r.s.wheel(100.0, ScrollPhase::Unknown, true, r.now + 1.0);
    r.frame();
    r.frame();
    r.frame();
    let p = r.s.position();
    r.s.set_user_scroll_enabled(false);
    assert!(!r.s.is_moving());
    assert!(!r.s.wheel(50.0, ScrollPhase::Unknown, true, r.now + 1.0));
    assert!(!r.s.wheel(50.0, ScrollPhase::Momentum, true, r.now + 1.0));
    r.settle();
    assert_eq!(r.s.position(), p);
    r.s.set_user_scroll_enabled(true);
    assert!(r.s.wheel(50.0, ScrollPhase::Unknown, true, r.now + 1.0));
}

// ---- events (GES-158, GES-121) -----------------------------------------------------------------------------

#[test]
fn ges_158_programmatic_jump_raises_position_then_scroll_end() {
    let mut r = Run::chromium(12, 432.0);
    r.s.jump_to(864.0);
    assert_eq!(r.s.position(), 864.0);
    assert!(r.s.wants_frame());
    assert_eq!(r.frame(), vec![ScrollerEvent::Position(864.0)]);
    assert_eq!(r.frame(), vec![ScrollerEvent::ScrollEnd]);
    assert!(r.frame().is_empty());
    assert!(!r.s.wants_frame());
    // same position: nothing
    r.s.jump_to(864.0);
    assert!(!r.s.wants_frame());
    assert!(r.frame().is_empty());
    // clamped to the scroll range
    r.s.jump_to(1e9);
    assert_eq!(r.s.position(), 11.0 * 432.0);
    r.s.jump_to(-5.0);
    assert_eq!(r.s.position(), 0.0);
    // two writes in one frame raise one event
    assert_eq!(r.frame(), vec![ScrollerEvent::Position(0.0)]);
}

#[test]
fn ges_158_one_position_per_frame_during_drag_and_no_end_while_touching() {
    let mut r = Run::chromium(12, 432.0);
    r.s.touch_start(1, 300.0, 400.0, 0.0);
    r.s.touch_move(1, 250.0, 400.0, 2.0, true);
    r.s.touch_move(1, 240.0, 400.0, 4.0, true);
    assert_eq!(r.frame(), vec![ScrollerEvent::Position(45.0)]);
    // finger still down: no scroll end
    for _ in 0..5 {
        assert!(r.frame().is_empty());
    }
    assert!(r.s.has_contact());
    assert!(!r.s.wants_frame());
}

#[test]
fn set_snaps_clamps_and_stops() {
    let mut r = Run::chromium(12, 432.0);
    r.rest_at(11.0 * 432.0);
    r.s.set_snaps(uniform(5, 432.0));
    assert_eq!(r.s.position(), 4.0 * 432.0);
    assert_eq!(r.frame(), vec![ScrollerEvent::Position(4.0 * 432.0)]);
    // unchanged snaps are a no-op (an animation keeps running)
    r.s.wheel(-100.0, ScrollPhase::Unknown, true, r.now + 1.0);
    r.flush_wheel();
    r.frame();
    r.frame();
    assert!(r.s.is_moving());
    r.s.set_snaps(uniform(5, 432.0));
    assert!(r.s.is_moving());
    r.s.stop();
    assert!(!r.s.is_moving());
    // no snaps: releases do nothing
    let mut r = Run::chromium(1, 432.0);
    r.s.set_snaps(SnapSet::default());
    r.drag(300.0, 400.0, -100.0, 0.0, 50.0, 0.0);
    r.settle();
    assert_eq!(r.s.position(), 0.0);
}

// ---- acceptance at scroller level (AT-E24/E25/E28) -----------------------------------------------------------

#[test]
fn at_e24_e25_e28_swipes_on_pixel_7() {
    // Pixel 7: 432 px stride; touchDrag(centre, (∓330, dy)).
    let mut r = Run::chromium(48, 432.0);
    r.drag(206.0, 400.0, -330.0, 0.0, 160.0, 0.0);
    r.settle();
    assert_eq!(r.s.position(), 432.0, "AT-E24");
    r.drag(206.0, 400.0, 330.0, 0.0, 160.0, 0.0);
    r.settle();
    assert_eq!(r.s.position(), 0.0, "AT-E25");
    let (claims, _) = r.drag(206.0, 400.0, -330.0, 40.0, 160.0, 0.0);
    assert!(claims.contains(&Claim::Claimed));
    r.settle();
    assert_eq!(r.s.position(), 432.0, "AT-E28");
    // without fling velocity (hold) the 315 px release is past the midpoint too
    let mut r = Run::chromium(48, 432.0);
    r.drag(206.0, 400.0, -330.0, 0.0, 160.0, 300.0);
    r.settle();
    assert_eq!(r.s.position(), 432.0);
    // and on the WebKit profile
    let mut r = Run::webkit(48, 432.0);
    r.drag(206.0, 400.0, -330.0, 0.0, 160.0, 0.0);
    r.settle();
    assert_eq!(r.s.position(), 432.0);
    r.drag(206.0, 400.0, 330.0, 0.0, 160.0, 0.0);
    r.settle();
    assert_eq!(r.s.position(), 0.0);
}

#[test]
fn ges_150_rest_is_always_on_a_snap() {
    // a sweep of drags/flicks always rests exactly on one S_i
    for profile in [ScrollProfile::Chromium, ScrollProfile::WebKit] {
        for travel in [-500.0, -260.0, -120.0, -30.0, 30.0, 140.0, 333.0, 700.0] {
            for duration in [40.0, 200.0, 900.0] {
                for hold in [0.0, 300.0] {
                    let mut r = Run::new(profile, Dir::Ltr, uniform(8, 400.0));
                    r.rest_at(1600.0);
                    r.drag(500.0, 400.0, travel, 0.0, duration, hold);
                    r.settle();
                    let p = r.s.position();
                    assert!(
                        r.s.snaps.snaps.contains(&p),
                        "{profile:?} {travel} {duration} {hold}: {p}"
                    );
                    assert!(!r.s.has_contact() && !r.s.is_moving());
                }
            }
        }
    }
}

// ---- phased trackpad streams vs an independent Chromium model (GES-154/160, L-COMPARE item 6) --------------
//
// CDP cannot synthesise wheel phases or momentum, so ramka.dev cannot be recorded with them. This lane replays
// a macOS-like phased stream (contact deltas ramping up at 60 Hz, then AppKit momentum decaying geometrically)
// through the port's scroller and through a separately written frame model of Chromium's pipeline for the same
// stream (main-thread round trip: shown two frames after the first frame ≥ t; contact updates 1:1;
// `cc::SnapFlingController` on momentum: hand over on the first decay < 0.96 or the 4th after three decaying
// ones; `cc::SnapFlingCurve` toward the first snap beyond the current position; scroll end without momentum:
// nearest snap, ease-in-out over the inverse-delta duration from the compositor frame that applied the last
// delta). What stays unverified without hardware: AppKit's real delta profile and timing, Chromium's phase
// handling (`MouseWheelPhaseHandler`) between contact end and momentum start, and Rune's macOS phase reporting
// (DEVIATIONS GES-154/GES-160).

/// macOS-like phased stream: `(t, delta, phase)`.
fn macos_stream(
    contact: &[f64],
    momentum_first: f64,
    ratio: f64,
    momentum_n: usize,
) -> Vec<(f64, f64, ScrollPhase)> {
    let mut out = Vec::new();
    let mut t = 5.0;
    for &d in contact {
        out.push((t, d, ScrollPhase::Contact));
        t += FRAME;
    }
    let mut d = momentum_first;
    for _ in 0..momentum_n {
        out.push((t, d, ScrollPhase::Momentum));
        d *= ratio;
        t += FRAME;
    }
    out
}

/// Independent Chromium frame model of the same stream: positions at frames `k·FRAME`, k = 1…n.
fn chromium_model(
    snaps: &[f64],
    p0: f64,
    stream: &[(f64, f64, ScrollPhase)],
    frames: usize,
) -> Vec<f64> {
    // Dispatched on the first frame ≥ t, shown two frames later — three when the carousel scrolls in the
    // dispatch frame (ramka.dev's main thread, LIVE-MEASUREMENTS §1.7).
    let dispatch = |t: f64| (t / FRAME).ceil() as usize;
    let mut shown_at: Vec<Option<usize>> = vec![None; stream.len()];
    let pmax = *snaps.last().unwrap();
    let mut p = p0;
    let mut out = Vec::new();
    let mut prev_mom: Option<f64> = None;
    let mut decays = 0;
    let mut snap: Option<(f64, f64, f64, f64, f64)> = None; // from, sign, first, total, origin
    let mut ease: Option<(f64, f64, f64, f64)> = None; // from, to, origin, duration
    let mut last_applied = f64::NEG_INFINITY;
    for k in 1..=frames {
        let now = k as f64 * FRAME;
        let p_before = p;
        let mut applied = false;
        for (i, &(_, d, phase)) in stream.iter().enumerate() {
            if shown_at[i] != Some(k) || snap.is_some() {
                continue;
            }
            let t = stream[i].0;
            if phase == ScrollPhase::Momentum {
                let len = d.abs();
                let hand_over = match prev_mom {
                    Some(prev) => {
                        decays = if len < prev { decays + 1 } else { 0 };
                        len / prev < 0.96 || (decays >= 3 && len / prev < 1.0)
                    }
                    None => false,
                };
                prev_mom = Some(len);
                if hand_over {
                    let k = if d > 0.0 {
                        snaps.iter().position(|&s| s > p).unwrap_or(snaps.len() - 1)
                    } else {
                        snaps.iter().rposition(|&s| s < p).unwrap_or(0)
                    };
                    let total = (snaps[k] - p).abs();
                    let n = snap_fling_frames(total, 0.92);
                    snap = Some((
                        p,
                        (snaps[k] - p).signum(),
                        snap_fling_first_delta(total, 0.92, n),
                        total,
                        t,
                    ));
                    ease = None;
                    continue;
                }
            }
            ease = None;
            p = (p + d).clamp(0.0, pmax);
            applied = true;
            last_applied = now;
        }
        if let Some((from, sign, first, total, origin)) = snap {
            p = from + sign * snap_fling_distance(first, 0.92, now - origin, 16.0, total);
        } else if !applied
            && ease.is_none()
            && last_applied.is_finite()
            && now - last_applied < FRAME * 1.5
            // a phased event already received but not yet shown keeps the gesture alive
            && !stream.iter().enumerate().any(|(i, &(t, _, ph))| {
                ph != ScrollPhase::Unknown && t <= now && shown_at[i].is_none_or(|s| s > k)
            })
        {
            let to = *snaps
                .iter()
                .min_by(|a, b| (*a - p).abs().total_cmp(&(*b - p).abs()))
                .unwrap();
            let id = inverse_delta_params(profile(ScrollProfile::Chromium).release_curve).unwrap();
            ease = Some((p, to, last_applied - FRAME, inverse_delta_ms(to - p, &id)));
        }
        if let Some((from, to, origin, dur)) = ease {
            let u = ((now - origin) / dur).min(1.0);
            p = from + (to - from) * EASE_IN_OUT.eval(u);
        }
        let moving =
            p != p_before || snap.is_some() || ease.is_some_and(|(_, _, o, dur)| now - o < dur);
        for (i, &(t, _, _)) in stream.iter().enumerate() {
            if shown_at[i].is_none() && dispatch(t) <= k {
                shown_at[i] = Some(k + 2 + usize::from(moving));
            }
        }
        out.push(p);
    }
    out
}

fn replay_port(
    snaps: SnapSet,
    p0: f64,
    stream: &[(f64, f64, ScrollPhase)],
    frames: usize,
) -> Vec<f64> {
    let mut r = Run::new(ScrollProfile::Chromium, Dir::Ltr, snaps);
    r.s.jump_to(p0);
    r.s.on_frame(FrameClock { frame: 0, now: 0.0 });
    let mut out = Vec::new();
    let mut i = 0;
    for _ in 0..frames {
        let next = r.now + FRAME;
        // events arrive before the frame they precede (a host that delivers input in time)
        while i < stream.len() && stream[i].0 <= next {
            let (t, d, phase) = stream[i];
            r.s.wheel(d, phase, true, t);
            i += 1;
        }
        r.frame();
        out.push(r.s.position());
    }
    out
}

#[test]
fn phased_trackpad_streams_match_the_chromium_model() {
    let snaps = uniform(12, 432.0);
    let cases: [(&[f64], f64, f64, usize); 4] = [
        // a flick with momentum: hands over on the 2nd momentum event (decay 0.95 < 0.96)
        (&[4.0, 9.0, 15.0, 22.0, 28.0, 30.0], 29.0, 0.95, 50),
        // slow AppKit decay (0.97): three decaying events, the 4th hands over
        (&[6.0, 12.0, 18.0, 20.0], 19.0, 0.97, 40),
        // contact only (fingers lifted without momentum): nearest snap at the end
        (&[3.0, 6.0, 9.0, 12.0, 14.0], 0.0, 0.9, 0),
        // a backward swipe with momentum
        (&[-5.0, -12.0, -20.0, -26.0], -25.0, 0.94, 40),
    ];
    for (contact, first, ratio, n) in cases {
        let stream = macos_stream(contact, first, ratio, n);
        let p0 = 5.0 * 432.0;
        let port = replay_port(snaps.clone(), p0, &stream, 90);
        let model = chromium_model(&snaps.snaps, p0, &stream, 90);
        let worst = port
            .iter()
            .zip(&model)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f64, f64::max);
        assert!(
            worst < 0.5,
            "{contact:?} momentum {first}×{ratio}^n: max |port − model| = {worst}\nport  {port:?}\nmodel {model:?}"
        );
        assert!(
            snaps.snaps.contains(port.last().unwrap()),
            "rests on a snap: {port:?}"
        );
    }
}
