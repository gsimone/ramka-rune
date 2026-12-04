# ICR — T-STRIP (AT-T01…T13, thumbnail strip)

Owner: **T-STRIP**. File: `tests/acceptance/tests/at/strip.rs`.

## 1. F-HOME boots the developer's persisted layout (suite-wide hazard)

`DemoApp::init` → `Prefs::load()` (`demo/src/gallery/skin.rs:138`) reads the native prefs file
(`~/Library/Application Support/ramka-docs/prefs.json` on macOS) when `fixture.gallery.layout_toggle` is on.
On this machine it held `"bleed"`, so a bare `H::new(FixtureKind::Home, …)` boots F-HOME in **bleed**, not the
spec's snug layout (UI-630): slide widths 1280, snap offsets `0, 1280, 2560, …` instead of `0, 593.63, 1449.34`.
That silently breaks every AT-T/AT-H/AT-E number derived from UI-630.

The strip suite pins the layout in its `home()` helper:

```rust
h.update(|s| {
    s.prefs.slides_layout = SlidesLayout::Snug;
    s.skin = Skin::new(&s.fixture, &s.prefs);
});
h.rt.invalidate();
h.frame();
```

It does not write prefs. Other F-HOME suites should do the same (or the harness should own it) until
`Prefs::load` stops reading the user's store in tests.

## 2. Scrub sampling and the input frame

Input dispatched between frames is handled at the next frame's lightbox clock (`tx.input_time()` is `None`
headless, so `InputClock::map` clamps to `now_ms`). A click at `t0` therefore has the click's frame
(`h.t_ms` after `h.click`) as the scrub's `currentTime = 0`; the spec's scrub times are sampled at
`click_frame + t`. Two clicks dispatched 100 ms apart see exactly 100 ms of scrub progress (AT-T07), which is
why a second `click` at `t0 + 100` yields the spec's live `from_x = −294.24`.

## 3. PORT-BUG — AT-T11 remeasure latency

`LightboxState::sync` → `assemble` (`crates/ramka/src/state.rs:600, 737-755`) builds `StripMeasure` from the
**previously published** pass. On a resize the strip root already measures 1000 px on the first frame with the
new layout while `strip_padding` is still 592/592; `464/464` only lands one frame later. AT-T11 keeps the spec's
"within one frame" assertion and is `#[ignore]`d with the observed/expected numbers.

## 4. Fixture/harness gaps handled in-suite

- **No Previous/Next chrome** in any demo fixture. AT-T08's button half drives the exact core action the
  buttons dispatch (`ScriptStep::Action(Action::Next/Previous)` → `navigate(.., NavSource::Button)`,
  `crates/ramka-core/src/lightbox.rs:1140, 1164`), asserted via the drained `LightboxEvent::ValueChange`.
- **Touch devices clip the strip**: on Pixel 7 (412) only thumbs 0–2 sit inside the strip root, so thumb 5 is
  not hittable. AT-T05 picks a *reachable* thumb (helper `reachable_thumb`); AT-T10 uses a 1280 × 720
  touch-capable `Device::Custom` so the spec's "click thumbnail 5" and a swipe are both possible.
- **No native rubber-band**: the demo's scroller clamps at 0; AT-T02's "s < 0 → 0" is asserted against the
  port's coupling rule (`slides_geometry::slides_scroll_progress_at`, `strip_geometry::thumb_travel_at_progress`)
  plus the live clamp, since negative positions are unreachable through input.
- **F-HOME 320 px / 40 px thumb examples** (UI-502) cannot be produced by the demo skin (fixed 72 px thumbs,
  root = viewport − 24). AT-T01 exercises those two numbers through `strip_geometry::midline_padding` and the
  live F-HOME 1280/412 cases through the harness.

## 5. Values confirmed live

With snug pinned: `o = [0, 593.63, 1449.34, 2330.68, 2949.93, 3352.43, …]`, strip travel step 82 px, padding
592 (1280) / 158 (412), scrub curve −164.45 / −313.59 / −394.17 / −408.73 / −410.00 at 45 / 112.5 / 225 /
337.5 / 450 ms, interruption `from_x = −294.24` at 100 ms → −164 at +450 ms, zoom fade = 1 − `ease` over
200 ms with the strip inert afterwards, wheel Δx +1000 → index 1 with the strip coupling to −82.
