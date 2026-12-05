//! [BROWSER-EMULATED] scroll-snap engine profiles (GES-006, GES-151…156, UI-711). Values are the specs'
//! best-known parameters, marked `// VERIFY-LIVE` until fitted by L-LIVE (docs/LIVE-MEASUREMENTS.md).
//! Owner: **C-SCROLLER**.
//!
//! The Chromium profile is frozen from docs/LIVE-MEASUREMENTS.md §1 (Chrome 159 desktop on ramka.dev), encoded
//! with the variants added by ICR L-LIVE-1 / C-SCROLLER-1.

use crate::types::ScrollProfile;

/// Release projection `D(v)` (GES-153 step 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Projection {
    /// WebKit: `D = v · rate / (1 − rate) / 1000` with `rate = 0.998` per ms.
    WebKitDeceleration { rate_per_ms: f64 },
    /// Chromium: `D = scalar × first inertial delta`, first delta ≈ `v × frame_ms / 1000`.
    ChromiumFling { scalar: f64, frame_ms: f64 },
    /// Chrome 159 desktop (LIVE-MEASUREMENTS §1.5 step 4): native Aura `ui::FlingCurve`
    /// `p(t) = α·e^(−γt) − β·t − α` (t in s) progressed once per frame (the update generated at the previous
    /// frame's time is applied in the next one), curve time 0 at `t_last − origin_interval_frac·Δ` (the last
    /// touchmove and its interval to the one before). The `cc::SnapFlingController` takes over at update
    /// `snap_update` (`snap_update_long` when the first update spans more than `long_first_ms` of curve time),
    /// from the position the earlier updates reached, toward the first snap beyond it. `D(v)` (provisional
    /// target only) is the displacement over `provisional_ms`.
    ChromiumNativeThenSnap {
        alpha: f64,
        beta: f64,
        gamma: f64,
        origin_interval_frac: f64,
        long_first_ms: f64,
        snap_update: u32,
        snap_update_long: u32,
        provisional_ms: f64,
    },
}

/// Release velocity estimator (GES-153 step 1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VelocityEstimator {
    /// Slope between the first and last finger sample of the last 100 ms before the release.
    #[default]
    Window100,
    /// Chromium `ui::VelocityTracker` LSQ2: unweighted degree-2 least squares over the samples within 100 ms of
    /// the newest (≤ 20), history cleared by a 40 ms gap between moves or an 80 ms gap before the lift.
    Lsq2,
}

/// `scroll-snap-stop: always` limit (GES-153 step 3).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StopRule {
    /// WebKit: `k ∈ [i0 − 1, i0 + 1]` around the snap the gesture started from.
    GestureStartNeighbour,
    /// Chromium: first snap beyond the release position in the direction of travel.
    FirstBeyondRelease,
    /// Chrome 159 desktop (LIVE-MEASUREMENTS §1.5 step 3): first snap strictly beyond
    /// `p_release + v·look_ahead_s` in the direction of `v` (never backwards). Slow releases: nearest snap.
    FirstBeyondLookAhead { look_ahead_s: f64 },
}

/// Snap animation after a release (GES-154).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SnapCurve {
    /// WebKit exponential ease-out `p(t) = S − (S − p0)·r^t` (t ms), r from velocity within
    /// `[r_min, r_max]` else `r_default`; finish within `finish_px`.
    WebKitExponential {
        r_min: f64,
        r_max: f64,
        r_default: f64,
        finish_px: f64,
    },
    /// Chromium snap-fling geometric series per `frame_ms` with ratio `rho`, end within 1 px or `max_ms`.
    ChromiumFling {
        rho: f64,
        frame_ms: f64,
        max_ms: f64,
    },
}

/// Release without fling, and the wheel/trackpad scroll-end snap.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ReleaseCurve {
    SameAsSnap,
    /// GES-154 spec value: ease-in-out over `min(√|Δ|, max_frames) / 60` s.
    EaseInOutSqrt {
        max_frames: f64,
    },
    /// Chromium `kInverseDelta` (LIVE-MEASUREMENTS §1.4): `frames = clamp(offset + |Δ|·slope, min_frames,
    /// max_frames)`, `slope = (min − max)/(ramp_end − ramp_start)`, `offset = max − ramp_start·slope`; duration
    /// `frames / 60` s; easing `cubic-bezier(0.42, 0, 0.58, 1)`.
    EaseInOutInverseDelta {
        ramp_start_px: f64,
        ramp_end_px: f64,
        min_frames: f64,
        max_frames: f64,
    },
}

/// Snap target at the end of a wheel/trackpad gesture (GES-156, LIVE-MEASUREMENTS §1.7-1.8).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WheelSnap {
    /// The nearest snap of the resting position (the [`StopRule`] still applies).
    #[default]
    Nearest,
    /// Chromium `CreateForDirection`: non-precise (line/notch) wheels go to the next snap in the gesture's
    /// direction; precise pixel deltas to the nearest snap.
    DirectionalForLineDeltas,
}

/// All parameters of one engine profile.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProfileParams {
    /// UA touch slop before the carousel claims a touch (px).
    pub touch_slop: f64,
    /// Rubber-band at the edges during drag (WebKit) vs hard clamp (Chromium).
    pub rubber_band: bool,
    pub projection: Projection,
    pub stop_rule: StopRule,
    pub snap_curve: SnapCurve,
    pub release_curve: ReleaseCurve,
    /// |v| below this (px/s) counts as "no fling" (GES-153 step 4).
    pub fling_threshold: f64,
    /// Trackpad momentum snap animation cap (ms; WebKit `scrollSnapAnimationDuration = 1 s`).
    pub trackpad_snap_max_ms: f64,
    /// Pixels per wheel line (GES-161: 40).
    pub line_px: f64,
    pub wheel_snap: WheelSnap,
    pub velocity: VelocityEstimator,
    /// A touch that has not started scrolling stops a running snap animation (WebKit, GES-155). Chromium: only
    /// its scroll begin does; a stationary touch cancels the native fling phase only (the content then snaps).
    pub touch_stops_snap: bool,
    /// Frames between the first frame at or after a wheel event and the frame that shows its scroll (Chromium:
    /// ramka's non-passive wheel listener makes the wheel a blocking, rAF-aligned main-thread event before the
    /// compositor scrolls). 0 = applied at once.
    pub wheel_latency_frames: u32,
    /// How far past a vsync (ms) a wheel's timestamp may lie and still count that vsync as its dispatch frame
    /// (Chromium: ramka.dev's main thread dispatches the rAF-aligned wheels that reached it ~31–34 ms before
    /// the frame that handles them, so the cut-off sits a little after the vsync two frames earlier).
    pub wheel_dispatch_slack_ms: f64,
}

/// Parameters for a profile (GES-151…154 values).
pub fn profile(p: ScrollProfile) -> ProfileParams {
    match p {
        ScrollProfile::WebKit => ProfileParams {
            // GES-151: UIKit pan hysteresis ≈ 10 pt. VERIFY-LIVE (no WebKit recordings, LIVE-MEASUREMENTS §9)
            touch_slop: 10.0,
            // GES-152: UIScrollView rubber band.
            rubber_band: true,
            // GES-153 step 1: UIScrollViewDecelerationRateNormal.
            projection: Projection::WebKitDeceleration { rate_per_ms: 0.998 },
            // GES-153 step 3. VERIFY-LIVE
            stop_rule: StopRule::GestureStartNeighbour,
            // GES-154 WebKit profile. VERIFY-LIVE
            snap_curve: SnapCurve::WebKitExponential {
                r_min: 0.990,
                r_max: 0.998,
                r_default: 0.995,
                finish_px: 0.5,
            },
            release_curve: ReleaseCurve::SameAsSnap,
            // GES-153 step 4: UIKit always projects; with v = 0 the projection is the release position.
            // VERIFY-LIVE
            fling_threshold: 0.0,
            // GES-154 trackpad: `ScrollingMomentumCalculator scrollSnapAnimationDuration = 1 s`.
            trackpad_snap_max_ms: 1000.0,
            // GES-161.
            line_px: 40.0,
            // GES-156 WebKit: nearest, limited to `i0 ± 1` by the stop rule. VERIFY-LIVE
            wheel_snap: WheelSnap::Nearest,
            velocity: VelocityEstimator::Window100,
            // GES-155. VERIFY-LIVE
            touch_stops_snap: true,
            // VERIFY-LIVE (no WebKit recordings)
            wheel_latency_frames: 0,
            wheel_dispatch_slack_ms: 0.0,
        },
        ScrollProfile::Chromium => ProfileParams {
            // LIVE-MEASUREMENTS §1.2: 15 px, subtracted (no jump).
            touch_slop: 15.0,
            // LIVE-MEASUREMENTS §1.3: hard clamp.
            rubber_band: false,
            // LIVE-MEASUREMENTS §1.5 step 4 (fling start refit, tools/live/fit/fling-fit.mjs): Aura curve from
            // `t_last − 0.6·Δ`, snap curve on the 4th update (2nd when the first spans > 24 ms).
            projection: Projection::ChromiumNativeThenSnap {
                alpha: -5707.62,
                beta: 172.0,
                gamma: 3.7,
                origin_interval_frac: 0.6,
                long_first_ms: 24.0,
                snap_update: 4,
                snap_update_long: 2,
                provisional_ms: 55.0,
            },
            // LIVE-MEASUREMENTS §1.5 step 3 (43/48 recordings).
            stop_rule: StopRule::FirstBeyondLookAhead {
                look_ahead_s: 0.055,
            },
            // LIVE-MEASUREMENTS §1.5: cc::SnapFlingCurve ρ 0.92 per 16 ms, 5 s cap.
            snap_curve: SnapCurve::ChromiumFling {
                rho: 0.92,
                frame_ms: 16.0,
                max_ms: 5000.0,
            },
            // LIVE-MEASUREMENTS §1.4: `clamp(14 − |Δ|/60, 6, 12)/60 s` (the spec's √|Δ| curve is not Chrome's).
            release_curve: ReleaseCurve::EaseInOutInverseDelta {
                ramp_start_px: 120.0,
                ramp_end_px: 480.0,
                min_frames: 6.0,
                max_frames: 12.0,
            },
            // LIVE-MEASUREMENTS §1.5: any non-zero release velocity flings.
            fling_threshold: 0.0,
            // LIVE-MEASUREMENTS §1.1: Chromium trackpad snaps use the release curve (≤ 200 ms).
            trackpad_snap_max_ms: 200.0,
            // GES-161 / LIVE-MEASUREMENTS §1.8 (not measurable; spec value).
            line_px: 40.0,
            // LIVE-MEASUREMENTS §1.7: nearest for precise deltas, directional for line wheels.
            wheel_snap: WheelSnap::DirectionalForLineDeltas,
            // LIVE-MEASUREMENTS §1.5: `ui::VelocityTracker` default strategy.
            velocity: VelocityEstimator::Lsq2,
            // LIVE-MEASUREMENTS §1.6 (GES-155-interrupt-{desk,pixel}): a second touch 76 ms after a fling release
            // leaves the snap-fling curve running to its end.
            touch_stops_snap: false,
            // LIVE-MEASUREMENTS §1.7: a wheel at t shows two frames after the first frame ≥ t (notch-40/100/250/
            // 600/1000, trackpad streams).
            wheel_latency_frames: 2,
            // Single wheels bound it to (0.1, 1.9) ms: GES-156-wheel-notch-600 (0.1 ms past a vsync) shows a
            // frame earlier than notch-100 / 3notches (1.9 ms past). Within a stream the cut-off drifts by
            // ~2 ms between sessions (trackpad-long: 31–31.7 ms before the handling frame in the reference and
            // its 3 probes; trackpad-stream: 33.0–33.7 ms), which decides which two wheels share a dispatch
            // and merge into one scroll update.
            wheel_dispatch_slack_ms: crate::input::WHEEL_DISPATCH_SLACK_MS,
        },
    }
}
