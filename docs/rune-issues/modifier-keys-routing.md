# DRAFT — Deliver `Key::Modifier` to `on_key_capture` / `on_key_preview`, not only `AppSpec::on_key`

> Draft for anomalyco/rune, written by ramka-rune W0-SPIKES (docs/SPIKES.md). **Not filed.** Rune rev `cbe95190`.

## What's missing
With `App::modifier_keys()`, `Key::Modifier{ControlLeft, pressed}` reaches only `AppSpec::on_key` and a focused text input's key handler (`runtime/input/modifier_keys.rs route_modifier`). It doesn't reach `App::on_key_capture`, `El::on_key_preview` or `El::on_key`. Without the option, a bare Control press reaches nothing.

## Why
A component (no access to the app's `on_key` fn pointer) has to track a held physical Control key to tell a browser's synthetic trackpad-pinch Ctrl+wheel from a real Ctrl+wheel (Chromium sets `ctrlKey` on both; only the real one has a Control keydown). Today every app embedding the component must enable `modifier_keys` and forward `AppSpec::on_key`.

## Minimal repro
`spikes/tests/s08_wheel_magnify.rs::s8_physical_control_reaches_only_app_on_key_and_only_with_modifier_keys`.

## Proposed API
Route `Key::Modifier` through the normal key path (capture → preview → focused `on_key` → app) when `modifier_keys` is on. Or add an element-level opt-in: `El::hears_modifier_keys(true)`. Optionally add `Tx::physical_mods()`: modifiers held on the keyboard, as opposed to flags reported on the event.
