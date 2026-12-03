# ICR C-KEYS-1: use `direction::arrow_key_index_delta` once C-GEOM lands

- Package: C-KEYS
- File/symbol: crates/ramka-core/src/keyboard.rs :: `arrow_delta`
- Kind: change (dependency swap, no interface change)
- Why: SPEC-ui UI-107/UI-109 and RTL-004 require the *shared* arrow→delta table of
  `L/lightbox-direction.ts:68-81`, and `crate::direction::arrow_key_index_delta` is the frozen owner of that
  table. In wave 1 the stub body is still unimplemented (panics with the `C-GEOM` marker), so calling it would panic every keyboard/focus
  test in this worktree (`cargo test -p ramka-core` is the C-KEYS gate). `keyboard.rs` therefore carries a
  12-line private copy with identical branch order (ArrowRight `rtl ? -1 : +1`, ArrowLeft `rtl ? +1 : -1`,
  ArrowDown +1, ArrowUp -1, else 0).
- Proposed signature: unchanged — `pub fn arrow_key_index_delta(key: Key, dir: Dir) -> i64` (already frozen).
- Workaround in place: private `fn arrow_delta(key: Key, dir: Dir) -> i64` in `keyboard.rs`; both
  `content_key_down`, `tablist_key_down` and `nav_target` go through it. Delete it and call
  `crate::direction::arrow_key_index_delta` in the same three places at integration (after C-GEOM is
  implemented); the C-KEYS tests already assert the full table (LTR/RTL × 4 arrows + Home/End).
- Affected packages: C-KEYS (two-line change on its side), C-GEOM (must keep the table exact).

## Note (no change requested): `tab_wrap` models native sequential order

The guards are Content's *siblings* (`L/lightbox-content.tsx:408-410, 441-443`), so they only ever see a Tab
that leaves Content (Tab from the last tabbable → after-guard → first; Shift+Tab from the first →
before-guard → last) or a Tab from the dialog container itself. A focused element *inside* Content that is no
longer tabbable (a roving thumbnail that lost `tabIndex={0}` when a swipe moved `activeIndex` away) is
traversed by the browser from its own position in tree order — so `tab_wrap` scans `stops` forward/backward
from that stop's index and only falls back to `tabbables[0]` / `tabbables[len-1]` at the ends. B-OVERLAY /
I-BIND must therefore NOT replace native Tab ordering with an endpoint jump: let the platform move focus
inside Content and only redirect when a guard receives focus (call `tab_wrap` with the guard's direction and
the element that lost focus).

## Note (no change requested)

UI-109's focus move is `getThumb(next)?.focus({ preventScroll: !!thumbnailStrip })`. `TablistOutcome` only
carries the index, which is enough: the caller (B-THUMBS/I-BIND) knows whether a ThumbnailStrip is mounted,
so it must pass `preventScroll = strip_mounted` — `false` for a plain ThumbnailGroup (browser focus scroll),
`true` inside a strip (its `overflow: clip` would otherwise pan the nearest scroller, the Slides viewport).
