# ICR — T-FOCUS (AT-F01…F10)

Owner: **T-FOCUS**. File: `tests/acceptance/tests/at/focus.rs`.

Status: all ten tests pass against the current port; none ignored. No harness changes were needed.

## How focus is observed

* `H::focus_key()` — authored key of the focused element (`ramka/content`, `ramka/trigger-N`,
  `ramka/thumb-N`, `ramka/control-*`).
* `H::focus_visible()` — whether the keyboard ring is drawn (`ElementInfo::focus_visible`); this is the
  only ring observable Rune publishes.
* `H::is_focusable()` — whether an element is a Tab stop (disabled/hidden/inert excluded).
* Tab/Shift+Tab are pressed as real keys, so tab order and the focus guards are the port's own.
* `ValueChange.source` (AT-F10) is read from the core event queue:
  `h.rt.state.lb.take_events()` (`ramka::core::LightboxEvent`) — the drain the harness ICR §1 asks for
  already exists on `LightboxState`; the harness just has no `H::take_events` wrapper yet.

## Decisions / notes

1. **AT-F04 starts from Content.** The spec's sequence ("Zoom out → Zoom in → Close → wrap") is the cycle
   when Tab starts on Content. A pointer press on the Zoom in button focuses it without a ring (UI-208),
   and on desktop the zoom capsule stays visible while zoomed (UI-622), so no focus fix-up applies and the
   next Tab would be Close. The test therefore zooms with `+` (Content focused) and then runs the cycle.
   The zoomed tab set is identical either way: `{Zoom out, Zoom in, Close}`.
2. **The 200 ms visibility delay (UI-621)** is checked on a second harness: 100 ms after the zoom, Tab
   still reaches the layout toggle and thumbnail 0; at 250 ms neither is in the cycle.
3. **AT-F05 zooms by double-tap** (no zoom capsule on a 412-wide phone) and asserts the mobile top row's
   opacity is 0 and Close/toggle/thumbnail are not Tab stops; Tab and Shift+Tab then leave focus on
   Content.
4. **AT-F06's ring style** (2 px, offset 2, `#2b7fff`) is authored at `demo/src/page.rs:249` and is not
   readable from `ElementInfo`; the test asserts the ring *shows* (FOC-004) and cross-checks the demo's
   `theme::tokens(false).trigger_ring` (`#2b7fff`). Width/offset are not asserted — Rune has no ring
   geometry observable.
5. **AT-F08** also reads the close flight (`morph().flight`): the last closing clip must equal tile 11's
   rect within 0.5 px and `flight.new.source == FlightSource::Trigger(11)`, which is the "closing morph
   lands on tile 11" half of the expectation. The ×1-arrow variant (index 12) is covered too.

## Observed port behaviour worth knowing (not failures)

* A pointer press on Zoom in leaves focus on the button (Chromium model, UI-208); because the capsule is
  still visible on ≥md (UI-622) that is correct and no fix-up is due.
* With nothing tabbable, Tab/Shift+Tab leave focus on Content and Rune still marks it focus-visible (no
  ring is painted — Content is `no_focus_ring`); AT-F05 does not read the ring.
