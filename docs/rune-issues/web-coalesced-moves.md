# DRAFT — Web: coalesced pointer samples, delivered in the frame Chrome dispatched them

> Draft for anomalyco/rune, written by ramka-rune (docs/FIDELITY-REPORT.md, web lane). **Not filed.** Rune rev `cbe95190`.

## What's missing
The web host coalesces pointer/touch moves per rAF and hands `on_drag` one merged move per frame
(`platform/web/input.rs`, "Moves and wheels are coalesced by rAF"). The merged move also reaches `on_drag` one
frame after Chrome dispatched the DOM `pointermove` (measured with a capture-phase listener: the moves of the
8 ms CDP touch stream at t = 8 / 16 ms reach `on_drag` in the frame at 36.6 ms, not 19.9 ms). The individual
samples (`PointerEvent.getCoalescedEvents()`, each with its own `timeStamp`) are lost.

## Why
Chrome's compositor scrolls and flings from every device sample (8 ms under CDP, 4–8 ms on hardware); a velocity
tracker fed one merged sample per 16 ms with the latest timestamp fits a different release velocity and fling
origin (≤ 10 px in the first fling frames), and the frame lag shows as one frame of extra input latency.

## Workaround in ramka-rune
`crates/ramka/src/raw_web.rs` records every coalesced sample of a pressed pointer from a capture-phase
listener; `state_web.rs` takes them at every poll for the pointer Rune routed to the Content's `on_drag` and
uses Rune's drag phases only as the gate.

## Proposed API
```rust
impl Drag {
    /// The device samples merged into this phase, oldest first: window point and event time.
    pub fn samples(&self) -> &[(f32, f32, rune::time::Instant)];
}
```
and deliver a move in the frame whose rAF follows the DOM event.
