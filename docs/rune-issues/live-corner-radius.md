# DRAFT — Live binding for corner radius / clip radius

> Draft for anomalyco/rune, written by ramka-rune W0-SPIKES (docs/SPIKES.md). **Not filed.** Rune rev `cbe95190`.

## What's missing
There is no `Live` binding for `corners`/`clip_corners`. Animating a clip radius per frame means a view commit per frame (`poll` returns true), plus `instant_changes()` so the commit doesn't spring.

## Why
A shared-element morph (box + radius keyframes sampled per frame) runs entirely from `poll` through `Live` values except the radius.

## Minimal repro
`spikes/tests/s05_flight.rs`: 48 view commits in 60 frames only for the radius. Without `instant_changes` the radius lags (`s5_without_instant_changes_the_radius_springs`).

## Proposed API
```rust
pub fn live_corners(self, value: impl Into<Binding<[f32; 4]>>) -> El;      // paint radius
pub fn live_clip_corners(self, value: impl Into<Binding<[f32; 4]>>) -> El; // clip radius
```
