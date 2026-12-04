# ICR — T-CAROUSEL (AT-E01…E07)

Owner: **T-CAROUSEL**. File: `tests/acceptance/tests/at/e_carousel.rs` (module `e_carousel`).
Suite source: `reference/ramka/e2e/carousel.spec.ts`; definitions in SPEC-ui §12.2 (tolerances §12.1).

Status: all 7 tests pass against the current port; no PORT-BUG, no BLOCKED.

## Local adaptations (faithful, not weakening)

- **Trigger activation scrolls the page first.** Playwright's `trigger.click()` scrolls the tile into
  view; the harness's `H::click`/`H::open_at` does not. E06 opens trigger 20 of F-PHOTOS, which is below
  the fold of the 5-column, 48-tile grid, so the tests use a local `open_at_scrolled` that reads the
  trigger's drawn rect, issues one instant page scroll (`tx.scroll_to_instant(keys::page(), 0, y)`) when
  the tile's centre is outside the viewport, then calls `H::open_at`. This mirrors the reference input
  rather than changing the carousel behaviour under test.
- **E06/E07's "recorded writes = []"** is sampled once per harness frame (1/120 s) over each resize and
  its 150 ms window. A transient `active_index` write that reverted inside a single frame would not be
  visible in the published `ViewState`; the harness exposes no per-frame mutation log for it. Every frame
  at which the index is read still must equal the opened index, which is the observable the reference's
  MutationObserver checks.
- **E05's "hidden from AT"** is asserted through `rt.accessibility_json()`: the active item's key is in
  the tree and the mounted inactive item's key is not (Rune drops `a11y_hidden` nodes).
