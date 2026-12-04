# ICR — T-HOME (AT-H01…H16, homepage demo visuals and geometry)

Owner: **T-HOME**. File: `tests/acceptance/tests/at/homepage.rs` (plus this note).

All 16 AT-H tests are written; 15 pass, AT-H09 is `BLOCKED` (below). Two AT lines in
`docs/SPEC-ui-acceptance.md` §12.7 conflict with the measured oracle; both are recorded here and the
tests assert the oracle, with the conflict quoted in a comment at the assertion.

## T-HOME-1 — the acceptance binary boots F-HOME from the developer's real prefs file — **B**, owner T-HARNESS

- File/symbol: `demo/src/gallery/skin.rs` `Prefs::load` / `open_store`, reached from `H::new`
  (`tests/acceptance/src/lib.rs` → `ramka_demo::init`).
- Why: `open_store()` returns `Prefs::memory()` only under `cfg(test)`. When `ramka-demo` is compiled as a
  **dependency of `ramka-acceptance`** that cfg is off, so `Prefs::load()` reads
  `~/Library/Application Support/ramka-docs/prefs.json` and F-HOME boots in whatever layout the last app
  run (or another suite's AT-H11) persisted. UI-630's numbers are only valid at `slides_layout = snug`.
- Workaround: every test in this suite boots through `home()`, which pins
  `prefs.slides_layout = Snug` and rebuilds the skin before opening, i.e. the fixture's documented
  "no stored layout preference" state.
- Requested (one of):
  1. `H::new`/`H::for_scenario` should reset `DemoApp::prefs` to `Prefs::default()` (and rebuild the
     skin) after boot, so every suite gets F-HOME's first-visit layout; or
  2. `demo/src/gallery/skin.rs` should expose an in-memory store for non-wasm builds
     (`fn open_store() -> Prefs` honouring an env var or a `#[cfg(any(test, feature = "headless"))]`).
- Affected suites: T-HOME (worked around), any AT-* that asserts snug geometry or reads
  `prefs.slides_layout`; AT-H11 writes the file for everyone (it restores the original at the end).

## T-HOME-2 — AT-H07's close line is contradicted by CLS-003 — oracle wins

`docs/SPEC-ui-acceptance.md:652` ends AT-H07 with “Close: reverse to 0 over 360 ms”.
`docs/SPEC-lifecycle-morph.md:271` (CLS-003) and `docs/LIVE-MEASUREMENTS.md:209-210,312` measured the
opposite on ramka.dev: the plain-path close samples Content's animations **before** the closed state
commits, so the overlay unmounts on the first frame after the key — **no exit fade**. The port reproduces
that (`RootFacts.content_animating` is false after an internal close,
`crates/ramka-core/src/lightbox.rs:457`, `crates/ramka-core/src/root/lifecycle.rs:996`). `at_h07`
therefore asserts the open curves exactly (0.826 @ 90 ms, 0.972 @ 180 ms, chrome 0.802 @ 100 ms) and the
confirmed no-exit-fade close. **No test change is needed in the port; the AT line should be corrected.**

## T-HOME-3 — AT-H13's “60 px” is the pull distance after the direction lock

AT-H13 says “drag down 60 px and hold … backdrop = 1 − 0.6·0.6 = 0.64”. The 6 px direction lock
(`DIRECTION_LOCK_DISTANCE`, `crates/ramka-core/src/pull.rs:37`) re-anchors the pull origin at the first
move beyond 6 px (GES-203, no jump by the slop), so a 60 px finger travel yields progress ≈ 0.54. The
test drives 66 px of finger travel (6 px lock + 60 px pull) to reach the AT's normative 0.6/0.64, and
moves slowly (285 px/s) so the release snaps back instead of committing the 400 px/s dismiss.

## T-HOME-4 — AT-H09 SSIM needs reference rasters — **resolved**

“Render each icon at its size and compare to lucide 1.73.0 SVG rasterised with stroke 2.25 (SSIM ≥ 0.98)”
needs the lucide 1.73.0 shapes rasterised at 18 px (X) and 16 px (the four controls); neither reference
bitmaps nor an SVG rasteriser ship with the repo, and `demo/src/icons.rs` only carries the parsed node
lists. `at_h09_icons` is `#[ignore = "BLOCKED: …"]`; its body still checks, with real GPU pixels, that
every glyph renders at its size (18/16), is centred in its control, that the capsule divider is the 1 px
22 %–78 % line, and that the Zoom-in bar's 1.5 px stroke covers at most two device pixels. Requested:
`demo/assets/icons/lucide-1.73.0/*.png` (18 px and 16 px, stroke 2.25, or the raw SVGs plus a rasteriser
dependency) so the SSIM half can run.

Implemented: `tests/acceptance/assets/lucide/{x-18,zoom-in-16,zoom-out-16,gallery-horizontal-16,
rectangle-horizontal-16}.{svg,pgm}` (rsvg-convert at 4×, box-downsampled; the committed SVG keeps the
lucide 1.73.0 nodes) and `at_h09_icons` computes the ink-map SSIM (global window, C1/C2) ≥ 0.98.

## Notes on observables used (no action)

* `H::element` reads `Runtime::elements`, which still lists **exiting** elements; “is it in the tree”
  assertions use `h.rt.find(key)` instead (AT-H03's column count after the 800 → 760 resize).
* No page-scroll sampler exists (T-HARNESS ICR §5), so AT-H14 reads the scroll through the close
  target's presented rect (`ramka/trigger-11`), which is the quantity UI-627 is about.
* Tooltips: Rune's `help_tooltip()` reports the open tip's box at full size; the enter/exit alpha
  (150 ms) is drawn but not published. AT-H10 asserts the 600 ms delay, the box position/centring, its
  stability at 750 ms, the warm-window sibling and the withdrawal on leave.
* Pixel probes use `rune::render::Gpu::test_headless()` + an `Offscreen` target; without a GPU the probe
  returns `None` and the pixel assertions are skipped (Rune's own integration-test convention, PLAN §6).
  AT-H08's state assertions (hover instant, press 1 + scale 0.96, disabled 30 % and no tooltip) run
  either way.
