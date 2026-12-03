# ICR C-SCROLLER-1: Chromium profile rules the frozen `profile.rs` enums cannot express

- Package: C-SCROLLER
- File/symbol: crates/ramka-core/src/slides/profile.rs :: `Projection`, `StopRule`, `ReleaseCurve`, `ProfileParams`
- Kind: add
- Why: endorses ICR L-LIVE-1. docs/LIVE-MEASUREMENTS.md §1 (GES-151…156, GES-V4/V5) freezes Chromium rules that
  have no public encoding: (a) inverse-delta ease-in-out release/wheel snap duration `clamp(14 − |Δ|/60, 6, 12)/60 s`;
  (b) fling target = first snap strictly beyond `p_release + 0.055·v`; (c) 50 ms Aura `FlingCurve` phase starting
  15 ms after touchend, then `cc::SnapFlingCurve`; (d) wheel end snaps to the nearest snap for precise deltas.
- Proposed signature: the variants and fields of ICR L-LIVE-1 (`ReleaseCurve::EaseInOutInverseDelta`,
  `StopRule::FirstBeyondLookAhead`, `Projection::ChromiumNativeThenSnap`, `WheelSnap`). Once they land, delete
  `Measured`/`measured()` and read them from `ProfileParams`.
- Workaround in place: `profile()` returns the closest frozen encoding (LIVE-MEASUREMENTS §1.1).
  `ReleaseCurve::EaseInOutSqrt { max_frames: 42 }` is the spec value and is **not** used for Chromium. The measured
  rules are in the crate-private `profile::Measured` (`look_ahead_s`, `inverse_delta`, `native_fling`), which
  `Scroller` applies on top of `ProfileParams` (`// ICR` in the docs of `profile.rs`).
- Affected packages: none (only `Scroller` reads these).

# ICR C-SCROLLER-2: wheel input lacks "precise" and an end-of-contact phase

- Package: C-SCROLLER
- File/symbol: crates/ramka-core/src/input.rs :: `ScrollPhase`; crates/ramka-core/src/slides/scroller.rs :: `Scroller::wheel`
- Kind: add
- Why:
  1. GES-156 / LIVE-MEASUREMENTS §1.7-1.8: Chromium snaps a scroll end **directionally** (next snap in the wheel's
     direction) for non-precise (line/notch) wheels and to the **nearest** snap for precise pixel deltas. `wheel()`
     receives deltas that are already converted to pixels and has no `precise` flag, so every wheel is treated as
     precise (nearest).
  2. GES-154 (trackpad): the snap should start when the fingers lift (phase end / momentum begin). `ScrollPhase` has
     `Contact | Momentum | Unknown` and no end marker, so the scroller ends a contact/unknown gesture on the first frame
     with no wheel event (the measured CDP behaviour, LIVE-MEASUREMENTS §1.7). With real phases, a trackpad whose
     fingers rest without moving for a frame starts a snap early; the next contact event interrupts it.
- Proposed signature:
  ```rust
  pub enum ScrollPhase { Contact, ContactEnd, Momentum, MomentumEnd, Unknown }
  pub fn wheel(&mut self, inline_delta: f64, phase: ScrollPhase, precise: bool, t: Ms) -> bool;
  ```
  With `ContactEnd` the scroller would hold the gesture until the end marker (or the first `Momentum` event) instead
  of the frame gap; `precise == false` would select `first_beyond(p, sign(Δ))` at the end of the gesture.
- Workaround in place: frame-gap end detection; all wheels precise (nearest snap).
- Affected packages: I-INPUT (adapter must supply phase end + precise from Rune/NSEvent), I-ARBITER, I-CORE.

## Notes (no change requested)

- `Scroller::wheel` returns `true` when the carousel used the delta (scrolled, or swallowed a momentum event into its
  snap) and `false` when user scrolling is disabled (GES-129) or the delta is 0. Momentum events must still be
  forwarded to the other wheel consumers (GES-160); the return value does not gate them.
- `touch_move` returns `Claimed` exactly once on the move that crosses the slop (and on every later move of that
  touch): the arbiter must send `pointercancel` to zoom/pull on the first `Claimed` (GES-202).
- `has_contact()` stays true while a touch that interrupted a fling is down even if that touch was refused (the
  position is frozen until lift, LIVE-MEASUREMENTS §1.6); the lift then snaps to the nearest snap.
- Release velocity = finger travel between the first and last sample within 100 ms before touchend (LIVE-MEASUREMENTS
  §1.5). Chromium's own tracker is LSQ2; L-COMPARE should check reversal flicks (GES-V4c) against the recordings.
