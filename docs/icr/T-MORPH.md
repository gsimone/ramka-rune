# ICR — T-MORPH (AT-E14…E23, E42, E43)

Owner: **T-MORPH**. File: `tests/acceptance/tests/at/e_morph.rs` (module `e_morph`).

Status: 11 pass, 1 BLOCKED (AT-E42), 0 PORT-BUG.

## AT-E42 blocked: the low-end gate cannot be driven headless

The only inputs to `isLowEndDevice()` are `navigator.deviceMemory` and `navigator.hardwareConcurrency`
(`L/vt-constants.ts:26-49`). In the port they are read by `crates/ramka/src/env.rs:16-44`
(`is_low_end_device()`), which returns `false` on native, and `crates/ramka/src/state.rs:617-621`
rebuilds `Environment` from that probe every pass. `LightboxState` has no setter for `Environment`
(`LightboxCore::set_environment` exists at `crates/ramka-core/src/lightbox.rs:250` but is not exposed).

Needed (same request as docs/icr/T-HARNESS.md §2): `LightboxState::set_environment_override(Option<Environment>)`
or a device-profile setter. `at_e42_low_end_device_skips_the_morph` then only needs its `low_end_photos()`
helper to boot F-PHOTOS with `low_end = true`.

AT-E43 (capable) needs nothing: native already reports capable (H-01), and the test passes.

## AT-E15/E16/E21: S-05 replacements, not skips

The specs SKIP the composited-vs-stock (E15/E16) and per-engine (E21) assertions because the port has one
morph backend. Per docs/SPEC-ui-acceptance.md §12.2 they are replaced by assertions that the single backend
produces the E14 phase log / duration and leaves no transient state:

* `at_e15_...` — E14 phases + `phaseDuration(opening) > 80` + no leaked morph state.
* `at_e16_...` — `MorphView::default()` (phase none, no flight, no crossfade, layer opacity 1) before and
  after the open, and after a close in which the flight elements (`ramka/flight*`) are gone.
* `at_e21_...` — the same phases/cleanup on desktop, Pixel 7 and iPhone 15 (no per-platform path marker).

"Leaked morph state" in the port = `ViewState.morph` non-neutral or any of `ramka/flight`,
`ramka/flight-old`, `ramka/flight-new` still mounted (the reference's leaked
`[style*="lightbox-morph"]` / `--lightbox-morph*` check).

Modal is read from the accessibility tree (the layer's node carries the `modal` state), since
`rune::ElementInfo` has no modal field.
