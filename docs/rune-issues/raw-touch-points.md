# DRAFT — Raw per-finger touch points for handlers

> Draft for anomalyco/rune, written by ramka-rune W0-SPIKES (docs/SPIKES.md). **Not filed.** Rune rev `cbe95190`.

## What's missing
Handlers can't see individual fingers. A second finger cancels the first finger's `on_drag` at once. Two-finger input only arrives as `WheelEvent{touch}` + `MagnifyEvent`, and only after a 16 pt span slop with the slop subtracted from the first delta. When one finger of a pinch lifts, the remaining finger produces nothing until it lifts.

## Why
A port of a web lightbox (PointerEvents per finger) has to reproduce pinch gating from per-pointer geometry (alignment, pan vs zoom, dominance), the pinch→pan hand-off when a finger lifts, and "ignore a second finger mid-swipe". With today's events none of these can be exact.

## Minimal repro
`spikes/tests/s02_multitouch.rs`: an element with `touch_drags_at_once` + `on_drag` + `on_wheel` + `on_magnify`. `rt.touch(1, Started)`, move 3 pt, `rt.touch(2, Started)`. The drag hears a cancelled Up in the next frame. Spread the fingers: nothing until |Δspan| > 16, then Wheel Began, Magnify Began, Magnify(δ = span/(span0+16) − 1). Lift finger 2: wheel/magnify Ended. Move finger 1: nothing.

## Proposed API
```rust
/// Every touch contact over this element (and captured to it once down), as the platform reports
/// them: no slop, no recognition, no cancellation of other handlers unless the handler returns true.
pub fn on_touches<S: 'static>(self, f: impl Fn(&mut S, &TouchFrame, &mut Tx) -> bool + 'static) -> El;
pub struct TouchFrame { pub changed: TouchContact, pub active: Vec<TouchContact> }
pub struct TouchContact { pub id: u64, pub phase: TouchPhase, pub window: [f32; 2], pub local: [f32; 2], pub time: Option<rune::time::Instant> }
```
Returning true claims the contact, so Rune's own drag/pan/pinch recognition skips it.
