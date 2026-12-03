# DRAFT — Control (or opt out of) a modal's automatic return focus

> Draft for anomalyco/rune, written by ramka-rune W0-SPIKES (docs/SPIKES.md). **Not filed.** Rune rev `cbe95190`.

## What's missing
When a modal unmounts, Rune focuses its opener at once, without a ring. An app can't choose the target, the ring, or opt out, except by calling `tx.focus` again in the same frame.

## Why
Lightbox close semantics (ramka UI-207): focus goes to a *resolved* trigger (maybe not the opener, e.g. the "closest" thumbnail tile), with the ring **on** after Escape/keyboard close and **off** after a pointer close.

## Minimal repro
`spikes/tests/s07_modal_focus.rs::s7_escape_routes_preview_then_on_key_then_dismiss_and_rune_returns_focus_at_once`.

## Proposed API
```rust
pub fn modal_return_focus(self, to: ReturnFocus) -> El; // Opener (default) | None | Key(String, ring: Option<bool>)
```
Or let the dismiss callback set it: `tx.return_focus(key, ring)` already exists, so make it apply to the modal being dismissed (and document the order).
