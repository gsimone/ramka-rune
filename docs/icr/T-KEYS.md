# ICR — T-KEYS (AT-K01…K17)

Owner: **T-KEYS**. File: `tests/acceptance/tests/at/keyboard.rs`.

Result: 15 pass, 2 blocked (K05, K07), 0 port bugs. `cargo test -p ramka-acceptance --test at keyboard::`
→ 15 passed / 0 failed / 2 ignored; file is clippy-clean and rustfmt-clean.

## 1. Blocked: Mini's Stage + sidebar and its text field — **B**, owners D-VIEWER / D-FIXTURES

Same gap as `docs/icr/D-FIXTURES-3` and `docs/icr/T-HARNESS.md` §3, now with test ids attached:

- **AT-K05** (Stage scoping). `MiniSpec.stage` sets `LightboxConfig.has_stage`, but the demo viewer never
  mounts `parts::stage` (`grep -r "parts::stage" demo/src` is empty) and there is no focusable sidebar
  sibling, so no element can be focused *outside* Stage but *inside* Content. The guard under test
  (`focusOutsideStage`, `L/use-content-keyboard.ts:99-102` → `crates/ramka-core/src/keyboard.rs:124-159`)
  is therefore unreachable from the demo. Everything else in K05 is already exercised elsewhere: Content
  focus navigates (K01/K03), `+` outside Stage is consumed without zooming, Escape closes.
- **AT-K07** (typing surface, UI-112). `MiniSpec.text_field` is consumed nowhere and
  `crates/ramka/src/keys.rs:110-146` (`focus_target_of`) has no key that maps to
  `FocusTarget::TextField`, so `crates/ramka-core/src/keyboard.rs:113-116` can never fire.

Requested (unchanged from D-FIXTURES-3, re-stated for these ids): for `Mini(stage)`, wrap Slides in
`parts::stage` and render a keyed focusable sidebar (`viewer/mini-sidebar`); for `Mini(text_field)`,
render a keyed focusable single-line field inside Content (`viewer/mini-field`) and map that key to
`FocusTarget::TextField` in `keys::focus_target_of`.

## 2. Pan-test geometry (K10…K12) — note, no change requested

The reference's pan cases (`L/lightbox.test.tsx:4981-5011›`) mock a 400 × 400 media box inside a 400 × 400
viewport. A headless fixture cannot set the measured box: it comes from the demo layout, and the skin
chrome insets it (590 × 590 at 800 × 800; a 16:9 item at 400 × 400 is 400 × 225; a square item at 400 × 400
is 272 × 272 → pan only ±36). The tests therefore pick the F-PHOTOS item whose *measured* box reproduces
the spec's numbers:

- K10/K12 — item 2 (synthetic 1600 × 1600 → 590 × 590 at 800 × 800): pan range ±95, so the −50 step is
  unclamped and `offsetX ∈ (−56,−44)`, screen x ≈ −96 (2 × the resting −48.1).
- K11 — item 3 (1600 × 900 → a 400 px-wide box at 400 × 400): pan range exactly ±100, the reference's
  "content 400 @ 2× in a 400 viewport".

Observed pan glide: ~617 ms of motion (the harness's four-quiet-frame end detection reads 666.7 ms, inside
the spec's 350…750 window and ≈ the reference's 617 ideal). The resting offset is −48.13 rather than −50
(the baked friction-coast rest pose, same as the reference's `expect(offsetX).toBeLessThan(-44)`).

## 3. Fixtures used where §12.3's default does not exist

- **AT-K04 (RTL)** — a 3-item RTL gallery is not expressible (`MiniSpec` has no `dir`); the RTL half uses
  `F-PHOTOS-RTL`. The clause under test (vertical arrows are index-ordered, never mirrored) is identical.
- **AT-K15 (tablist)** — Mini is `Thumbnails::Never`; the smallest strip is F-HOME's 14 tabs. Assertions
  are item-count independent (End → last thumb 13, ArrowRight at the end handled with no change), and the
  scrub step is F-HOME's 82 px thumb travel (AT-T02's number).
- **AT-K08 (reduced motion)** — the `reduced_motion` flag is sampled when a `ZoomEngine` is created
  (`crates/ramka-core/src/zoom/engine.rs:163-169`, `crates/ramka-core/src/lightbox.rs:723-736`), so
  toggling it on an open gallery does not reach an existing engine. K08/K12 set it before the Zoom part
  mounts (F-PHOTOS before `open_at`, Mini after a close/reopen) — behaviour matching the reference, which
  reads the media query per render. Not raised as a bug: H-01 only requires the preference at boot.
