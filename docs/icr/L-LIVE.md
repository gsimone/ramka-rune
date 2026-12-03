# ICR L-LIVE-1: Chromium scroller profile needs enum variants the frozen `profile.rs` lacks

- Package: L-LIVE (consumer: C-SCROLLER)
- File/symbol: crates/ramka-core/src/slides/profile.rs :: `Projection`, `StopRule`, `ReleaseCurve`, `ProfileParams`
- Kind: add
- Why: docs/LIVE-MEASUREMENTS.md §1 (GES-151…156, GES-V3/V4/V5). Measured Chrome 159 desktop behaviour on ramka.dev:
  (a) touch/wheel snaps without fling use Chromium's *inverse-delta* ease-in-out duration
  `clamp(14 − |Δ|/60, 6, 12)/60 s`, not `min(√|Δ|, max_frames)/60` (`ReleaseCurve::EaseInOutSqrt` cannot express it);
  (b) the fling target is the first snap strictly beyond `p_release + v·0.055 s` (not beyond `p_release`), so
  `StopRule::FirstBeyondRelease` needs a look-ahead;
  (c) the fling motion is a 50 ms native Aura `FlingCurve` phase (starting 15 ms after touchend) followed by
  `cc::SnapFlingCurve`; `Projection::ChromiumFling { scalar, frame_ms }` (25 × first delta) is not what Chrome 159 does
  (`kSnapFlingDecayPrediction` is enabled);
  (d) wheel/trackpad scroll end snaps to the *nearest* snap for precise deltas and directionally only for non-precise
  (line) wheels.
- Proposed signature:
  ```rust
  pub enum ReleaseCurve {
      SameAsSnap,
      EaseInOutSqrt { max_frames: f64 },
      /// Chromium kInverseDelta: frames = clamp(offset + |Δ|·slope, min_frames, max_frames), slope = (min−max)/(ramp_end−ramp_start),
      /// offset = max − ramp_start·slope; duration = frames / 60 s; easing cubic-bezier(0.42, 0, 0.58, 1).
      EaseInOutInverseDelta { ramp_start_px: f64, ramp_end_px: f64, min_frames: f64, max_frames: f64 }, // 120, 480, 6, 12
  }
  pub enum StopRule {
      GestureStartNeighbour,
      FirstBeyondRelease,
      /// First snap strictly beyond p_release + v·look_ahead_s in the direction of v (never backwards).
      FirstBeyondLookAhead { look_ahead_s: f64 }, // 0.055
  }
  pub enum Projection {
      WebKitDeceleration { rate_per_ms: f64 },
      ChromiumFling { scalar: f64, frame_ms: f64 },
      /// Native ui::FlingCurve p(t) = α·e^(−γt) − β·t − α for native_ms, starting start_delay_ms after release,
      /// then SnapCurve from the reached position.
      ChromiumNativeThenSnap { alpha: f64, beta: f64, gamma: f64, start_delay_ms: f64, native_ms: f64 }, // −5707.62, 172, 3.7, 15, 50
  }
  pub enum WheelSnap { Nearest, DirectionalForLineDeltas }
  // ProfileParams: + pub wheel_snap: WheelSnap, + pub touchmove_suppression_px: f64 /* 15: page sees no touchmove inside the slop (I-INPUT, web) */
  ```
- Workaround in place: none needed in L-LIVE's files (measurement only). C-SCROLLER can encode (a)–(c) privately inside
  `profile.rs`/`scroller.rs` until the enums change; numbers are frozen in docs/LIVE-MEASUREMENTS.md §1.1.
- Affected packages: C-SCROLLER, I-INPUT (wheel precise flag, touchmove suppression on web)

# ICR L-LIVE-2: programmatic smooth scroll curve (STI-011) differs on desktop Chrome

- Package: L-LIVE (consumer: C-STI)
- File/symbol: crates/ramka-core/src/scroll_into_view.rs :: `SmoothScroll` player
- Kind: change (values only)
- Why: docs/LIVE-MEASUREMENTS.md §1.9. Chrome 159 desktop uses `kProgrammaticScrollAnimationOverride`:
  cubic-bezier(**0.4, 0, 0, 1**), duration `min(√|Δ|, **90**)/60 s` (fit RMS ≤ 1 px for Δ ≤ 1600 px). The spec's
  (0.42, 0, 0.58, 1) with cap 42 frames is the Android curve. The homepage only uses `instant`.
- Proposed signature: no signature change; constants `SMOOTH_EASE = CubicBezier(0.4, 0.0, 0.0, 1.0)`,
  `SMOOTH_MAX_FRAMES = 90.0`.
- Workaround in place: none (C-STI owns the file).
- Affected packages: C-STI
