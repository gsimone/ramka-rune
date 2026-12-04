//! macOS raw input (I-RAWINPUT): **intentionally a no-op in v1** (SPIKES S10, ICR W0-SPIKES-4 deferred).
//!
//! An `NSEvent` local monitor (`addLocalMonitorForEventsMatchingMask`) would add exact `momentumPhase` and
//! trackpad `NSTouch`es over what Rune already delivers, but it needs `objc2`/`block2` and `unsafe`, which the
//! workspace forbids (`[workspace.lints.rust] unsafe_code = "forbid"`). What the port uses instead:
//! - scroll phases: Rune's `WheelEvent::{phase, momentum}` (winit folds `momentumPhase` into the phase; Rune
//!   marks a second phased run starting ≤ 50 ms after an End as momentum, verified in S10);
//! - trackpad pinch: Rune's `MagnifyEvent`, mapped to Chrome's synthetic ctrl-wheel (I-INPUT);
//! - timestamps: the `NSEvent` timestamp already reaches `tx.input_time()` (`el/tx/keys.rs:50`), mapped by
//!   `InputClock`;
//! - raw trackpad touches: ramka never reads them.
//!
//! The resulting differences are logged in `docs/DEVIATIONS.md` (GES-154/156 end detection, S10). Compiled
//! only on macOS.
