# DRAFT — Separate contact and momentum phases on `WheelEvent`

> Draft for anomalyco/rune, written by ramka-rune W0-SPIKES (docs/SPIKES.md). **Not filed.** Rune rev `cbe95190`.

## What's missing
winit folds `NSEvent.momentumPhase` into the same `TouchPhase` as the contact phase. Rune then infers `WheelEvent::momentum` when a second phased run begins ≤ 50 ms (`MOMENTUM_GAP`) after the first ended. The real momentum phase (and `MayBegin`) is lost, and on the web phases are always `Moved`.

## Why
Gesture code ported from browsers keys wheel streams off gaps and phases. Exact contact/momentum boundaries matter for trackpad pull-to-dismiss and carousel latching.

## Minimal repro
`spikes/tests/s10_macos_monitor.rs::s10_rune_infers_momentum_from_a_second_phased_run_right_after_the_contact_ends` (headless, showing the heuristic).

## Proposed API
```rust
pub struct WheelEvent { /* … */ pub momentum_phase: Option<GesturePhase> } // Some(..) only where the platform reports it (macOS)
```
