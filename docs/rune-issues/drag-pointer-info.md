# DRAFT — Pointer kind, id and timestamp on `Drag`; no zero-travel Move on lift

> Draft for anomalyco/rune, written by ramka-rune W0-SPIKES (docs/SPIKES.md). **Not filed.** Rune rev `cbe95190`.

## What's missing
`Drag` doesn't say whether it is touch, mouse or pen, and has no pointer id or event time. Inside `on_drag`, `tx.pressing()` and `tx.touch_tap()` are false for both. The only working signal is the indirect `tx.hovered().is_none()` (documented None "when driven by touch"). On a touch lift Rune also delivers a `Move` with zero travel before `Up`, so a tap is Down/Move/Up.

## Why
Web gesture code branches on `pointerType` (touch-only pull-to-dismiss and swipe) and computes velocity from event timestamps. A DOM tap has no `pointermove`.

## Minimal repro
`spikes/tests/s01_touch.rs`: `s1_drag_tx_has_no_pointer_type_but_hover_snapshot_discriminates`, `s1_at_once_tap_is_down_then_zero_move_then_up`.

## Proposed API
```rust
impl Drag {
    pub fn pointer(&self) -> PointerKind;          // Mouse | Touch | Pen
    pub fn pointer_id(&self) -> u64;               // touch id / 1 for the mouse
    pub fn time(&self) -> Option<rune::time::Instant>; // = tx.input_time() of the event that caused this phase
}
```
And don't emit a Move on lift unless the finger moved since the last delivered phase (or flag it: `Drag::lift`).
