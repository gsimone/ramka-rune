# ICR — T-TOUCH (AT-E24…E28)

Owner: **T-TOUCH**. File: `tests/acceptance/tests/at/e_touch.rs` (module `e_touch`).

Status: 5 pass, 0 PORT-BUG, 0 BLOCKED. No harness or fixture change is needed.

## 1. AT-E24/E25 are read at the release, not after `settle`

Both reference specs assert the index straight after `touchDrag` (`toHaveAttribute` auto-retries, so the
first value it sees wins). In the port the 330 px drag commits the next index during the drag and the
one-snap-per-gesture release fling then carries it on: after AT-E24's drag `active_index = 1`, after a
`settle` it is 2 (`slides.track_translate_x = −864` = 2 × the 432 px stride). AT-E24 already says the
assertion is "independent of fling velocity", so the tests assert at that instant and never settle
between AT-E25's two drags (re-reading the centre once, as the reference does).

## 2. AT-E26/E27 intermediate transforms: the AT numbers are the formula at the raw Δ

The AT quotes `120·(1 − e^(−320/120)) = 111.66` (E26) and `47.22 / 0.6 / 0.91` (E27), which are GES-807
applied to the full pointer Δ. GES-803 re-anchors at the 6 px direction lock and discards the activation
travel, and H-06's moves are large enough that the lock frame is:

* E26: first move 320/14 = 22.86 px → 297.14 px of travel → damped y **109.91** (1.75 px below the AT
  note, inside the 0.5 px tolerance of a different number).
* E27: first move 60/14 = 4.29 px, second (8.57 px) locks → 51.43 px → y **41.83**, progress **0.514**,
  scale **0.923** (AT note: 47.22 / 0.6 / 0.91).

`crates/ramka-core/src/pull_tests.rs:1040-1080` pins the AT numbers exactly by modelling a 6 px lock move
followed by a full Δ move, i.e. the same formula at Δ past the anchor. The AT suite asserts the GES-807
formula at the travel H-06 actually produces (0.5 px / 0.01 tolerances), so a real regression in the damped
curve still fails. Progress/scale in E26 (1.0 / 0.85) are the AT's exact numbers: both deltas are ≥ 100.

## 3. AT-E27's gesture needs a real-browser cadence

H-06's fixed 8 ms per move makes E27's 60 px drag release at **536 px/s** (GES-805's window is the last 5
samples = 4 moves of 4.29 px over 32 ms), above the 400 px/s dismiss velocity, so GES-805 correctly
*dismisses* — the opposite of AT-E27's "content.open stays". The reference never sees this because its
`page.waitForTimeout(8)` plus the CDP `touchMove` round-trip costs ~11–16 ms per move; that is the cadence
the AT's own "release velocity from the last 5 samples < 400 px/s" describes. The test therefore drives
the same 14-step, 60 px path with `step_ms = 16` (268 px/s) through `H::touch` — the rest of `touch_drag`
verbatim — and asserts the AT's snap-back expectations, including the 270 ms spring (±20 ms).

If H-06 ever gains a slow-drag variant (or a per-move overhead), E27 should switch to it; nothing in the
port needs to change.
