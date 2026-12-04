# ICR — T-GEST (AT-G01…G07, gesture suite)

Owner: **T-GEST**. File: `tests/acceptance/tests/at/gestures.rs` (module `gestures`).
Sources: PLAN §6.2 (`T-GEST`), SPEC-gestures (GES-203, 510, 509, 621, 631, 700, 850…853, GES-V8,
Appendix B.7/B.10), SPEC-ui §12.1 (tolerances) and §12.3 AT-K10/K11.

Status: **6 pass, 1 BLOCKED (AT-G05), 0 PORT-BUG** against the current port.

| Test | Requirement | Result |
|---|---|---|
| `at_g01_double_tap_toggles_zoom_about_the_tapped_point` | GES-621, GES-V8, GES-503/304 focal | pass |
| `at_g02_trackpad_pinch_overshoots_max_zoom_and_snaps_back` | GES-V8, GES-631, GES-306 | pass |
| `at_g03_wheel_pull_dismisses_after_three_notches` | GES-850, GES-851, GES-853, GES-807 | pass |
| `at_g04_wheel_pull_short_snaps_back_and_horizontal_latches` | GES-850 (steps 4, 11), 851, 852, 860 | pass |
| `at_g05_two_finger_to_one_lift_springs_the_overshoot_back` | GES-510, GES-620 rebase | **BLOCKED** |
| `at_g06_keyboard_pan_coast_numbers_and_edge_clamp` | AT-K10/K11, GES-509, B.7 | pass |
| `at_g07_pull_vs_swipe_arbitration_at_six_px` | GES-203, GES-803, GES-151 | pass |

## AT-G05 — why it is blocked

GES-510 is the **2 → 1** lift: `startZoomSnap` springs an out-of-bounds zoom back to the bound while one
finger is still down, and the remaining finger then pans from the rebased pose (GES-620
`rebasePanAfterPinch`).

Rune's two-finger recogniser does not expose this: when either finger of a pinch lifts it ends the whole
gesture (wheel `Ended` + magnify `Ended`) and reports **no further drags** for the remaining finger
(SPIKES S2, `spikes/tests/s02_multitouch.rs` — "the remaining finger is dead"). The Rune→core adapter can
therefore only lift both synthetic pinch pointers in the same call
(`crates/ramka/src/input.rs:374` `pinch_end`, pointers 3 then 2). The core's recogniser does run the 2→1
branch inside that batch (`Up(3)` → `startZoomSnap`; `Up(2)` → baked settle), but it is not observable:
the settle from `snapToBounds` carries the same seed velocity, so a 2→1 lift and a 2→0 lift look identical
to every published observable.

Needed to unblock: a per-finger drag/touch stream from Rune (pointer ids in `Drag`, or a raw-finger input
tap on `LightboxState`), so the test can lift one synthetic pointer, frame, and observe the live spring
plus the first post-lift pan move.

## Local adaptations (faithful, not weakening)

- **G01 focal y is the letterbox home, not the tap point.** Pixel 7 item 2's media is 231.75 px high, so
  at 2× it still fits the 839 px viewport and GES-304 collapses the y range to the home offset (the media
  is 37 px above the Content centre because of the 64/138 px insets). The test computes that home from
  GES-304 and asserts it; x overflows and keeps the tapped point fixed (`screen x = −focal_x`).
- **G06 AT-K11 geometry.** The Mini fixture has no content-size knob, so the "400 px content at 2× in a
  400 px viewport" setup is realised by opening Mini item 0 (1600 × 1067 → fits to 400 × 266.75) in a
  400 × 400 `Device::Custom` window: the x pan range is exactly ±100. The pose is parked on −100 with a
  mouse pan past the bound (rubber-band + spring), then ArrowRight must settle on −100 ± 1e-5.
- **G06 duration** is measured as the time of the last frame on which `offset_x` changed (1/120 s
  frames), so it is one frame accurate. The spec's stated bound (350, 750) ms is asserted, not the
  617 ms closed-form estimate (B.7's fixed-step bake lands at 650 ms; §12.1 allows one frame).
- **G07** asserts the arbitration contract (pull owns a ≥ 6 px vertical drag: no carousel scroll; the
  carousel owns a horizontal drag: the pull never starts, the track follows the finger 1:1 past the 15 px
  slop) but not the release index of the horizontal flick — that target belongs to GES-153/154 and is
  AT-E24's (T-TOUCH) assertion. For the record, the port's Chrome-159 profile (`FirstBeyondLookAhead
  0.055 s`, LIVE-MEASUREMENTS §1.5) sends this −330 px, 8 ms/step flick to index 2, whereas AT-E24 expects
  index 1.
