# tools/live

Owners: L-LIVE (`record.mjs`, `sampler.js`, `scenarios/`, `recordings/`), L-COMPARE (`compare.mjs`,
`run-rune-web.mjs`, `report/`). Scenario format: PLAN §7.4 (extensions below). Fitted numbers live in
`docs/LIVE-MEASUREMENTS.md`.

## Setup

```sh
cd tools/live
npm install                      # playwright 1.65.2 (node_modules is git-ignored)
npx playwright install chromium  # Chromium 159.0.8154.6 (new headless, channel "chromium")
```

## Recorder (L-LIVE)

```sh
node record.mjs --list                          # every scenario id + the spec ids it covers
node record.mjs --scenario GES-V1-swipe --dry   # validate + expand, print the step plan (no browser)
node record.mjs --scenario GES-V1-swipe         # record → recordings/GES-V1-swipe.json + .jsonl
node record.mjs --all [--filter GES-V4]         # record everything (≈ 12 min)
node record.mjs --fit                           # per-recording analysis → recordings/fit.json
# options: --headed, --url <base> (default https://ramka.dev), --repeat <n>, --screencast
```

How a recording is made:

1. Fresh browser context per scenario (light scheme, `localStorage` cleared so the snug layout is the
   default, optional `prefers-reduced-motion`), `sampler.js` installed as an init script.
2. `setup` runs (navigate, open a tile, wait until no animation runs and positions are stable for 5 polls).
3. `__ramkaSampler.start()` begins a rAF loop (one record per frame, UI-001 observables) and a capture-phase
   event log (`wheel`, `touch*`, `pointer*`, `click`, `key*`, `scroll`, `scrollend`, `focusin/out`, with
   `event.timeStamp`). With `"animations": true` it also logs `document.getAnimations()` per frame, the
   keyframes/timing of every new animation and the `::view-transition-*` pseudo styles.
4. Steps are dispatched over CDP at their scenario times. Touch/mouse/wheel commands are **pipelined** and carry the
   planned `timestamp` (Chromium acks blocking touchmoves only after the next rAF-aligned dispatch, so awaiting
   each one would stretch the timing ×2–4).
5. Output: `recordings/<id>.json` (scenario incl. expanded steps, browser + site meta, slide geometry/snap
   offsets, pre/post snapshot, frames, events, keyframes, CDP send times) and `recordings/<id>.jsonl` (PLAN §7.4
   trace: one frame per line). `t = 0` is the first input event the page saw (else the first `mark`).

### Scenario format

PLAN §7.4 fields (`id`, `viewport`, `dpr`, `input`, `setup`, `steps`, `sample`, `duration_ms`) plus:

| field | meaning |
|---|---|
| `device` | Playwright device descriptor (e.g. `"Pixel 7"`: UA, mobile, touch) |
| `mobile`, `color_scheme`, `reduced_motion` | context emulation |
| `animations` | sample `getAnimations()` + VT pseudo styles per frame |
| `covers`, `description`, `kind` | spec ids measured, prose, analysis hint |
| `park_mouse` | where the mouse rests before the steps (default `[2, 2]`) |

Setup steps: `{open: i}` (scroll trigger *i* into view, click/tap it), `{wait: "settled"}`, `{wait_ms}`,
`{key}`, `{eval}`, `{scroll_page: y}`, `{hover: [x, y]}`, `{click_sel}`, `{goto}`.

Timed primitives (`t` in ms): `touch {id, phase: start|move|end|cancel, x, y}`, `mouse {phase: move|down|up, x,
y, click_count}`, `wheel {x, y, dx, dy, ctrl, shift}`, `key {key, phase: press|down|up, repeat}`, `hover [x, y]`,
`gesture {x, y, x_distance, y_distance, speed, source, prevent_fling}` (CDP `synthesizeScrollGesture`; positive
`x_distance` scrolls toward the start), `pinch {x, y, scale, speed}`, `rate` (CDP animation playback rate),
`eval`, `mark`.
Macros (expanded before dispatch; the expansion is stored in the recording): `swipe {x, y, dx, dy, ms, frame_ms,
ease, hold_ms, release_ms, no_release}`, `touch_path {points: [[t, x, y]…], frame_ms}`, `wheel_seq {x, y, dx, dy,
events, interval_ms, profile: flat|decay, ratio, ctrl}`, `tap {x, y, ms}`, `click {x, y, ms}`,
`key_repeat {key, count, interval_ms}`.

### Limits of the headless recorder

- Input is CDP-synthesised. Chromium's desktop (Aura) gesture pipeline turns the touches into scrolls/flings; with
  `isMobile` (Pixel 7) only the viewport/UA changes — the physics are still desktop Chrome's. Android's own
  constants (e.g. `kDistanceEstimatorScalar = 40`) are not observable here. This matches DECISIONS.md (reference
  engine: Chrome desktop).
- CDP wheel events are always `deltaMode = 0` and carry no phase: line wheels (GES-161) and real trackpad momentum
  (GES-160) cannot be produced; the trackpad scenarios use pixel streams or `synthesizeScrollGesture`.
- No OS key repeat (UI-110): repeats are injected as `autoRepeat` key events at a chosen rate.
- Safari/WebKit behaviour (`GestureEvent`, UIScrollView physics, rubber-band) is out of scope by decision; use the
  manual procedure below if a WebKit profile is ever needed.

## Manual iOS-Safari / Safari-macOS procedure (WebKit profile, optional)

1. iPhone: Settings → Safari → Advanced → Web Inspector on; connect by cable; Mac Safari → Develop → *device* →
   ramka.dev.
2. Open a tile on the page, then in the Web Inspector console paste the whole of `tools/live/sampler.js`, then
   `__ramkaSampler.start({animations: true})`.
3. Perform the gesture (GES-V3 slow drag, GES-V4 drags/flicks, GES-V6 pulls, GES-V7 pinch on a Mac trackpad).
4. `copy(JSON.stringify(__ramkaSampler.stop()))` and save it as `recordings/manual-<device>-<scenario>.json`
   with a note of the device, iOS version and gesture; run `node record.mjs --fit` to analyse alongside the
   Chromium recordings.
5. Timeline → record with "JavaScript & Events" and "Rendering Frames" when frame-exact latency is needed.
