# T-LIFE notes — AT-L lifecycle acceptance suite

Owner: **T-LIFE**. File: `tests/acceptance/tests/at/lifecycle.rs`. Normative sources:
`docs/SPEC-lifecycle-morph.md` (INT-003, OPN-028, CLS-012, CLS-021/022, PLH-001/010/011, EXT-001,
LCK-002), `docs/PLAN.md` §6.2 T-LIFE, `docs/SPEC-ui-acceptance.md` §12.1.

## Coverage

| AT id | Requirement | Observable |
|---|---|---|
| AT-L01 | OPN-028 morph open | `ValueChange` → `OpenChange(true)` at reveal → `OpenChangeComplete(true)` at 360 ms; `[Opening, None]` |
| AT-L02 | OPN-028 plain open | value change + `OpenChange(true)` in the click; complete after the 360 ms Content fade; no phase |
| AT-L03 | CLS-012 morph close | `BeforeClose` → `OpenChange(false)` → focus (ring) → `OpenChangeComplete(false)`; lock held to completion |
| AT-L04 | CLS-012 / CLS-003 plain close | all three in the close frame; unmount before next paint; focus + ring |
| AT-L05 | INT-003 close before reveal (prepared frame) | no `OpenChange(true)`/complete; close runs; lock never taken; no Content focus; `[Closing, None]` |
| AT-L06 | INT-003 Escape during open morph after reveal | no `OpenChangeComplete(true)`; `[Opening, Closing, None]`; close completes |
| AT-L07 | INT-003 close during plain open | no `OpenChangeComplete(true)`; close completes; no phase |
| AT-L08 | INT-003 open during morph close | no close completion/unlock/focus return; new open completes; `[…] Closing, Opening …` |
| AT-L09 | INT-003 / LIF-025 open while open | full new open (second `Opening`), value change source `imperative` |
| AT-L10 | CLS-021 budget + LIF-024.1 | repeat close joins; wait gives up on its 8th tick; one `BeforeClose`/`OpenChange(false)` |
| AT-L11 | CLS-022 / LIF-024.2 | a new open aborts the pending reveal wait; no `BeforeClose` |
| AT-L12 | EXT-001 | controlled open/close: no open/complete callbacks, no morph, no focus return; unmount after the 360 ms exit fade |
| AT-L13 | LCK-002 | closed/morph/plain/external/initial lock points |
| AT-L14 | PLH-001 / PLH-011 | decoded destination ⇒ no placeholder (pixels injected through `rune::ImageCache`) |
| AT-L15 | INT-001/INT-002 | superseded open morph: no live `None`, one completion, full newer duration |

Frames are 1/120 s in the harness; a 360 ms morph is 44 frames (366.7 ms). Duration windows are
`340…384 ms`; event times use one frame (`SPEC-ui` §12.1). The CLS-021 assertion counts its 8th tick in
the input frame because PLAN §3.2's input-before-rAF ordering runs the rAF requested by the close task in
the same frame's rAF step (Chromium's begin-frame order as well).

## Formerly blocked rows (all resolved)

1. **AT-L16 — PLH-010/011 removal frames — resolved.** The placeholder machine needs a *pending* destination image
   whose trigger/`imageRef` source exists. The demo derives both from the same `DemoApp::images` slot per
   index (`demo/src/page.rs:417-429`, `demo/src/gallery/viewer.rs:217-231`), so a source can never
   outlive its destination; the headless harness registers no pixels by default (it can inject one shared
   raster, AT-L14). Core precondition: `crates/ramka-core/src/lightbox.rs:813-832`.
   Resolved: `DemoApp.images.pending_destination` (AT-L16's setup uses `inject_images` + a +50 ms
   decode deadline), so the trigger thumbnail exists while the destination media is pending.
2. **AT-L17 — INT-003 open during a plain close settle — resolved.** Each `LightboxState::action` is its own task
   (`crates/ramka-core/src/lightbox.rs:322-332` flushes microtasks per action) and an internal plain
   close reports `content_animating = false` (`crates/ramka-core/src/lightbox.rs:455-458`, CLS-003), so
   the settle never spans a frame and there is no harness way to dispatch close+open in one task.
   Resolved: `LightboxState::actions` / `H::actions` dispatch a slice of actions in one task.
3. **AT-L18 — INT-003 `onBeforeOpen` throws/aborts (OPN-022) — resolved.** The port previously had no
   hook (ICR `C-ROOT.md` C-ROOT-4). Implemented per C-ROOT-4: `RootConfig::before_open`,
   `BeforeOpenResult`, `Root::resolve_before_open` / `LightboxState::resolve_before_open`.

No PORT-BUG was found: every other INT-003/OPN/CLS/EXT/LCK row passed with the spec's numbers.

## Observation (not a test)

The first open of a fresh gallery at the initial index 0 fires **no** `onValueChange`: no Item has
registered when `perform_open` runs (`Registry::item_id_at` is registry-only), and IDX-002's adoption of
the initial position is silent. OPN-028's ordering is therefore asserted with tile 3 (AT-L01/L02), where
the item id resolves at the activation.
