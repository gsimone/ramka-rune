# ICR — T-RTL (AT-E29…E41)

Owner: **T-RTL**. File: `tests/acceptance/tests/at/e_rtl.rs` (module `e_rtl`).
Suite source: `reference/ramka/e2e/rtl.spec.ts`; definitions in SPEC-ui §12.2 (tolerances §12.1),
requirements RTL-001…RTL-008 (SPEC-lifecycle-morph).

Status: 5 pass (E29, E30, E37, E38, E39); 8 are `#[ignore = "PORT-BUG: …"]` (E31, E32, E33, E34, E35,
E36, E40, E41). No BLOCKED.

## Root cause of E31–E34, E40, E41 (one bug)

`crates/ramka/src/state.rs:674` builds the slides measurement as `left: r.left - track.left`, but
`ramka/track`'s own laid-out box is right-aligned inside the RTL scrollport (at 1280 × 720 it sits at
`x = −60160` while `ramka/slides` is at `x = 0`). The reference measures `slide.offsetLeft` from the
scrollport's padding edge (`SG:26-39`) and then flips around the *client* width (`DIR:54-61`), so slide 0
must reach `measure_slides_geometry` as `left = 0` (slide 1 as `−1280`). The port feeds it `+60160` /
`+58880`, which `to_inline_offset` flips a second time into `−60160` / `−58880`. Every snap offset is
then negative and `scroll_to_index` clamps them to `0` (`crates/ramka-core/src/slides/controller.rs:243`,
`max = scroll_width - client_width`):

* `slides.track_translate_x` (= `H::scroll_physical`) stays `0` at every index → E31, E32, E41;
* the active item is never translated, so it sits `−1280·k` px off the midline → E33;
* `slides_scroll_progress_at` reads progress `1` for the broken offsets, so the strip coupling
  (`crates/ramka-core/src/strip.rs:180-189`) parks the track at `travel[47] = 3854` even at index 0 →
  E34, and every RTL tab is drawn off-window (thumb 5 at `x = 4048`), so the reference's pointer click
  never lands → E40.

LTR is unaffected only because `track.left == 0` there, which is why every LTR sibling suite is green.
The fix is one expression: measure from the slides viewport (`r.left - port.left`) — equivalently,
translate the RTL row's origin before mirroring. E31's expected values also pin the harness contract
(`H::scroll_physical` "negative in RTL", AT-E31 `= −1280`), which the core's `+p` transform value only
satisfies once the sign of the published physical scroll matches `scrollLeft`; the ignored tests keep
the spec's sign rather than the port's.

## Root cause of E35/E36 (separate bug)

The morph flight is built inside `ramka/portal`, which carries the viewer's direction
(`crates/ramka/src/parts/portal.rs:155`), and `ramka/flight` positions itself with
`absolute(clip.left, clip.top)` (`crates/ramka/src/flight.rs:59`). Rune mirrors `absolute()` in an
RTL parent, so the flight box lands at `1280 − clip.left − clip.width`: at open frame 0 the group clip
is `left = 256.40` (from trigger 3) while the flight is presented at `left = 769.19` — the reference's
pre-fix bug exactly ("snapshots anchored to the group's right edge while the transforms assumed the
left", `rtl.spec.ts:202-212`), and `RTL-006` forbids it. The worst error over the 44 sampled frames is
7679.9 px (opening) / 7680.0 px (closing); the larger drift is the destination endpoint being off-screen
through the slides bug above. The assertion is the spec's port form: each frame's `ramka/flight` box
must equal `MorphView::flight.clip`. In LTR the same assertion passes with a worst error of 6.1e-5 px, so
the test itself is sound.

## Local adaptations (faithful, not weakening)

- **`getComputedStyle(slides).direction` → `H::dir()`.** Rune's `ElementInfo` has no direction field,
  and the harness exposes no page/portal direction (ICR T-HARNESS §4). `ViewState.dir` is the value the
  Portal/Layer lays the viewer out in (RTL-001), which is the premise E29 and E41 assert.
- **AT-E41 page direction.** The harness cannot read the page's direction either, so the page side is
  pinned by the fixture (`fixture(RtlHandle).config.root.dir == Some(Rtl)` — the *viewer's* direction,
  the page itself carries none) plus the presence of the LTR page host (`ramka::keys::page()`).
- **AT-E41's "zero `[ramka]` lines".** UI-308 dev warnings are optional and the port has no warning
  logger at all (no `[ramka]`-prefixed output path in `crates/ramka`), so the clause holds by
  construction; the test asserts what the warning guards (the `dir` prop crossing the portal), and says
  so in its doc comment.
- **AT-E40's `data-active` → `aria-selected`.** Rune exposes selectedness on the a11y node
  (`.checked(active)` → `"selected"`/`"unselected"` in `accessibility_json`), not as a flag on
  `ElementInfo`; the test reads that node for `ramka/thumb-5` and `ramka/thumb-0`.
- **Settling.** E33/E34/E40/E41 settle after the input (the reference's `toHaveAttribute`/`toBeVisible`
  polls for up to 5 s); E30/E31/E32 read immediately, as the reference does, because index commits and
  GES-110 jumps are synchronous.
