# DRAFT — Web: the frame's rAF timestamp in `poll` and handlers

> Draft for anomalyco/rune, written by ramka-rune (docs/FIDELITY-REPORT.md, web lane). **Not filed.** Rune rev `cbe95190`.

## What's missing
On the web host `poll`'s `now` (and `Tx::clock`) is `Instant::now()` taken when the runtime steps
(`platform/web/frame.rs` `step_runtime`), about 0.5–3 ms after the browser's frame time and jittering by ±1 ms
from frame to frame. Chrome samples CSS/WAAPI animations and passes `requestAnimationFrame` callbacks the frame
time (`document.timeline.currentTime`). Discrete input (keys, touch end) also steps the runtime in an
immediate zero-length frame between rAFs; `poll` cannot tell that it is not a rendered frame.

## Why
An app that emulates browser animation curves frame by frame needs the browser's frame time: sampling at the
poll time moved ramka-rune's large wheel snaps and flings by 10–48 px between identical runs (run-to-run spread
on the web lane), and an animation started in an immediate frame was stepped as if a frame had been rendered.

## Workaround in ramka-rune
`crates/ramka/src/raw_web.rs` reads `document.timeline.currentTime` in `poll` and marks discrete DOM input
tasks from capture-phase listeners (a poll whose timeline time equals the one the discrete listener saw is
outside a frame).

## Proposed API
```rust
impl Tx {
    /// The browser frame time of the frame being stepped (web: the rAF timestamp; native: the target
    /// presentation time), `None` in an immediate input frame that is not presented.
    pub fn frame_time(&self) -> Option<rune::time::Instant>;
}
```
