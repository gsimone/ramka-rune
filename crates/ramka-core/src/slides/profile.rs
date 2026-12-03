//! [BROWSER-EMULATED] scroll-snap engine profiles (GES-006, GES-151…156, UI-711). Values are the specs'
//! best-known parameters, marked `// VERIFY-LIVE` until fitted by L-LIVE (docs/LIVE-MEASUREMENTS.md).
//! Owner: **C-SCROLLER**.

use crate::types::ScrollProfile;

/// Release projection `D(v)` (GES-153 step 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Projection {
    /// WebKit: `D = v · rate / (1 − rate) / 1000` with `rate = 0.998` per ms.
    WebKitDeceleration { rate_per_ms: f64 },
    /// Chromium: `D = scalar × first inertial delta`, first delta ≈ `v × frame_ms / 1000`.
    ChromiumFling { scalar: f64, frame_ms: f64 },
}

/// `scroll-snap-stop: always` limit (GES-153 step 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopRule {
    /// WebKit: `k ∈ [i0 − 1, i0 + 1]` around the snap the gesture started from.
    GestureStartNeighbour,
    /// Chromium: first snap beyond the release position in the direction of travel.
    FirstBeyondRelease,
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

/// Release without fling (Chromium): ease-in-out over `min(√|Δ|, max_frames) / 60` s.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ReleaseCurve {
    SameAsSnap,
    EaseInOutSqrt { max_frames: f64 },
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
}

/// Parameters for a profile (GES-151…154 values).
pub fn profile(p: ScrollProfile) -> ProfileParams {
    let _ = p;
    todo!("C-SCROLLER")
}
