# DRAFT — Let a touch drag that starts on an `on_press` child reach an ancestor's `on_drag`

> Draft for anomalyco/rune, written by ramka-rune W0-SPIKES (docs/SPIKES.md). **Not filed.** Rune rev `cbe95190`.

## What's missing
A finger that lands on an element with only `on_press` stays with that element for the whole gesture, even after 20 pt of travel (and the press still fires). An ancestor's `on_drag` (even with `touch_drags_at_once`) never hears it.

## Why
A thumbnail strip: each thumbnail is a button (tap selects), but dragging across the strip, starting on a thumbnail, must scrub the strip (the web behaviour: `click` is suppressed after a drag, pointer events bubble to the strip).

## Minimal repro
`spikes/tests/s01_touch.rs::s1_touch_drag_from_on_press_child_never_reaches_parent_drag`.

## Proposed API
```rust
/// Once a touch (or mouse) that pressed this element travels past the slop, hand the gesture to the
/// nearest ancestor with on_drag: this element's press is cancelled and the ancestor hears Down at
/// the original contact point, then Move/Up.
pub fn press_yields_to_drag(self) -> El;
```
