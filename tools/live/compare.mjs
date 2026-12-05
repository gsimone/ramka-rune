#!/usr/bin/env node
// L-COMPARE: compare the port's traces against the ramka.dev recordings (docs/PLAN.md §6.2, §7.4 step 4).
//
//   node compare.mjs --all                    # every scenario in compare-set.json, both lanes when present
//   node compare.mjs --scenario <id>[,…]      # some scenarios
//   node compare.mjs --headless [--all|…]     # (re)run the headless lane first (cargo example `replay`)
//   node compare.mjs --web [--all|…]          # (re)run the web lane first (run-rune-web.mjs)
//   options: --lane web|headless (compare one lane), --out <dir> (default report/)
//
// Inputs: recordings/<id>.json (live, `frames[].t` = ms since the first input event) and
// report/runs/<id>.<lane>.jsonl (port, same `t` origin). Output: report/summary.json, report/index.html
// (per-scenario table + SVG plots of the main channels, live vs port).
//
// Metrics per channel: `max`/`rms` of |port − live| over the live frames in [0, duration] where both sides
// have a value, with the port sampled at the live frame time (linear interpolation between port frames);
// `max1f` is the same error allowed a ±1 frame (16.7 ms) time shift (min over the shift window), which
// separates timing jitter of the two harnesses from shape errors. Discrete channels (active index, open,
// morph phase, focus) report the time offset of each matching change in ms.
import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(HERE, '..', '..');
const REC_DIR = path.join(HERE, 'recordings');
const argv = process.argv.slice(2);
const flag = (n) => argv.includes('--' + n);
const opt = (n, d) => {
  const i = argv.indexOf('--' + n);
  return i >= 0 && i + 1 < argv.length ? argv[i + 1] : d;
};
const OUT = path.resolve(opt('out', path.join(HERE, 'report')));
const RUN_DIR = path.join(HERE, 'report', 'runs');
const FRAME = 1000 / 60;

// Tolerances (PLAN §7.4 step 4).
export const TOL = { px: 0.5, carousel_frac: 0.02, opacity: 0.01, ms: FRAME };

const SET = JSON.parse(fs.readFileSync(path.join(HERE, 'compare-set.json'), 'utf8'));
const NOTES = JSON.parse(fs.readFileSync(path.join(HERE, 'compare-notes.json'), 'utf8'));
const groupOf = (id) => Object.keys(SET).find((g) => SET[g].includes(id)) ?? 'other';

function ids() {
  if (opt('scenario')) return opt('scenario').split(',');
  if (flag('all')) return Object.values(SET).flat();
  if (opt('group')) return SET[opt('group')];
  console.error('usage: node compare.mjs --all | --scenario <id>[,…] | --group <g> [--headless] [--web] [--lane l]');
  process.exit(2);
}

function runHeadless(list) {
  execFileSync('cargo', ['build', '-q', '-p', 'ramka-demo', '--example', 'replay'], { cwd: ROOT, stdio: 'inherit' });
  const bin = path.join(ROOT, 'target', 'debug', 'examples', 'replay');
  fs.mkdirSync(RUN_DIR, { recursive: true });
  for (const id of list) {
    const rec = path.join(REC_DIR, id + '.json');
    if (!fs.existsSync(rec)) continue;
    try {
      execFileSync(bin, [rec, path.join(RUN_DIR, id + '.headless.jsonl')], { cwd: ROOT, stdio: ['ignore', 'ignore', 'inherit'] });
    } catch (e) {
      console.error(id, 'headless FAILED', e.message.split('\n')[0]);
    }
  }
}

const readJsonl = (f) => fs.readFileSync(f, 'utf8').split('\n').filter(Boolean).map((l) => JSON.parse(l));

// ── channel extraction (same names on both sides) ─────────────────────────────────────────────
function morphRect(f) {
  const g = f.morph && f.morph['lightbox-morph'];
  if (!g || g.w == null) return null;
  // ramka's composited morph: fixed w×h group, `translate() scale(sx, sy)` with transform-origin 0 0.
  const m = g.transform || [1, 0, 0, 1, 0, 0];
  return [m[4], m[5], g.w * m[0], g.h * m[3]];
}
function liveRadius(f) {
  const g = f.morph && f.morph['lightbox-morph'];
  if (!g || !g.radius) return null;
  // `h / v` in group-local px; the screen radius is scaled by the group transform.
  const v = parseFloat(g.radius);
  const a = (g.transform || [1])[0];
  return Number.isFinite(v) ? v * a : null;
}
const LIVE = {
  scroll_left: (f) => f.scroll_left,
  item_rect: (f) => (f.present ? f.item_rect : null),
  zoom_scale: (f) => (f.zoom ? f.zoom[0] : f.present ? 1 : null),
  zoom_tx: (f) => (f.zoom ? [f.zoom[4], f.zoom[5]] : f.present ? [0, 0] : null),
  strip_track_x: (f) => f.strip_track_x,
  backdrop_opacity: (f) => f.backdrop_opacity,
  content_opacity: (f) => f.content_opacity,
  chrome_opacity: (f) => f.chrome_opacity,
  placard_opacity: (f) => f.placard_opacity,
  strip_opacity: (f) => f.strip_opacity,
  pull_progress: (f) => (f.present ? f.pull_progress ?? 0 : null),
  zoom_progress: (f) => (f.present ? f.zoom_progress ?? 0 : null),
  flight_rect: morphRect,
  flight_radius: liveRadius,
  trigger_opacity: (f) => (f.trigger_hidden == null ? 1 : f.trigger_opacity),
};
const PORT = {
  scroll_left: (f) => f.scroll_left,
  item_rect: (f) => (f.present ? f.item_rect : null),
  zoom_scale: (f) => (f.zoom ? f.zoom[0] : null),
  zoom_tx: (f) => (f.zoom ? [f.zoom[4], f.zoom[5]] : null),
  strip_track_x: (f) => f.strip_track_x,
  backdrop_opacity: (f) => f.backdrop_opacity,
  content_opacity: (f) => f.content_opacity,
  chrome_opacity: (f) => f.chrome_opacity,
  placard_opacity: (f) => f.placard_opacity,
  strip_opacity: (f) => f.strip_opacity,
  pull_progress: (f) => (f.present ? f.pull_progress ?? 0 : null),
  zoom_progress: (f) => (f.present ? f.zoom_progress ?? 0 : null),
  flight_rect: (f) => (f.flight ? f.flight.clip : null),
  flight_radius: (f) => (f.flight ? f.flight.radii_h[0] : null),
  trigger_opacity: (f) => (f.trigger_hidden == null ? 1 : f.trigger_opacity),
  // UI-710 only (compare-notes `layout_xfade`): the root View Transition's new-frame opacity.
  layout_xfade: (f) => (f.morph && f.morph['root-new'] != null && !f.morph['lightbox-morph'] ? f.morph['root-new'] : 1),
};
// trigger_opacity is the opacity of the first hidden tile: only comparable while both sides hide the same one.
const SAME_TRIGGER = (lf, pf) => (lf.trigger_hidden ?? null) === (pf.trigger_hidden ?? null);
const UNIT = {
  scroll_left: 'px', item_rect: 'px', zoom_scale: 'x', zoom_tx: 'px', strip_track_x: 'px', flight_rect: 'px', flight_radius: 'px',
  backdrop_opacity: 'opacity', content_opacity: 'opacity', chrome_opacity: 'opacity', placard_opacity: 'opacity',
  strip_opacity: 'opacity', pull_progress: 'opacity', zoom_progress: 'opacity', trigger_opacity: 'opacity', layout_xfade: 'opacity',
};
// The sampler names unlabelled controls by tag + aria-label; map them onto the port's control names.
const focusName = (v) => (v && /^button\[Switch to .* layout\]$/.test(v) ? 'layout-toggle' : v);
const DISCRETE = {
  active_index: (f) => (f.present ? f.active_index : null),
  open: (f) => !!(f.present && f.open),
  focus: (f) => focusName(f.focus),
  zoom_in_disabled: (f) => (f.present ? !!f.zoom_in_disabled : null),
  trigger_hidden: (f) => f.trigger_hidden ?? null,
};

const asArr = (v) => (v == null ? null : Array.isArray(v) ? v : [v]);

/** Port value at time t: linear interpolation between the bracketing port frames (hold at the ends). */
function sampler(port, fn) {
  // One value per port frame: the last poll record of a frame time is the state that frame presents (the
  // earlier polls of the same frame run before its input and its scroll/animation steps).
  const pts = [];
  for (const f of port) {
    if (f.t == null) continue;
    const v = [f.t, asArr(fn(f))];
    if (pts.length && pts[pts.length - 1][0] === f.t) pts[pts.length - 1] = v;
    else pts.push(v);
  }
  return (t) => {
    let lo = -1;
    let a = 0;
    let b = pts.length - 1;
    if (!pts.length || t < pts[0][0] - FRAME) return null;
    while (a <= b) {
      const m = (a + b) >> 1;
      if (pts[m][0] <= t) {
        lo = m;
        a = m + 1;
      } else b = m - 1;
    }
    if (lo < 0) return pts[0][1];
    const p0 = pts[lo];
    const p1 = pts[lo + 1];
    if (!p1 || !p0[1] || !p1[1] || p0[1].length !== p1[1].length) return p0[1];
    const u = (t - p0[0]) / (p1[0] - p0[0] || 1);
    return p0[1].map((v, i) => v + (p1[1][i] - v) * u);
  };
}

function nearest(port, t) {
  let best = null;
  for (const f of port) if (f.t != null && f.t <= t + 1 && (!best || f.t >= best.t)) best = f;
  return best;
}

const err = (a, b) => (a && b && a.length === b.length ? Math.max(...a.map((v, i) => Math.abs(v - b[i]))) : null);

function changes(frames, fn, dur) {
  const out = [];
  let prev;
  for (const f of frames) {
    if (f.t == null || f.t < -50 || f.t > dur) continue;
    const v = fn(f);
    if (prev !== undefined && JSON.stringify(v) !== JSON.stringify(prev)) out.push({ t: f.t, v });
    prev = v;
  }
  return out;
}

/** The flight's first/last rects and times on each side (reported; the flight itself is compared raw). */
function flightEnds(live, port) {
  const lf = live.filter((f) => morphRect(f));
  const pf = port.filter((f) => f.flight);
  if (!lf.length || !pf.length) return null;
  return {
    start_ms: pf[0].t - lf[0].t, end_ms: pf[pf.length - 1].t - lf[lf.length - 1].t,
    live_from: morphRect(lf[0]), live_to: morphRect(lf[lf.length - 1]), port_from: pf[0].flight.clip, port_to: pf[pf.length - 1].flight.clip,
  };
}

/** Per-channel errors of the port sampled at `t + shift` against the live frames in [0, until]. */
function channelErrors(live, port, until, note, shift) {
  const out = {};
  for (const ch of Object.keys(LIVE)) {
    if (ch === 'layout_xfade' && !note.layout_xfade) continue;
    const ps0 = sampler(port, PORT[ch]);
    const ps = (t) => ps0(t + shift);
    let max = 0;
    let max1f = 0;
    let sq = 0;
    let n = 0;
    let worst = null;
    for (const f of live) {
      if (f.t < 0 || f.t > until) continue;
      const lv = asArr(LIVE[ch](f));
      if (!lv) continue;
      if (ch === 'trigger_opacity') {
        const pf = nearest(port, f.t + shift);
        if (!pf || !SAME_TRIGGER(f, pf)) continue;
      }
      // item_rect is the *active* item's box: only comparable while both sides agree on the active index
      // (the index timing itself is the discrete `active_index` channel).
      if (ch === 'item_rect') {
        const pf = nearest(port, f.t + shift);
        if (!pf || pf.active_index !== f.active_index) continue;
      }
      const pv = ps(f.t);
      // Optional per-scenario scaling (compare-notes.json): content px / relative zoom at extreme zoom.
      const k = note.content_px && f.zoom ? (UNIT[ch] === 'px' || UNIT[ch] === 'x' ? Math.max(1, f.zoom[0]) : 1) : 1;
      const e0 = err(lv, pv);
      if (e0 == null) continue;
      const e = e0 / k;
      let e1 = e;
      for (const dt of [-FRAME, -FRAME / 2, FRAME / 2, FRAME]) {
        const x = err(lv, ps(f.t + dt));
        if (x != null) e1 = Math.min(e1, x / k);
      }
      if (e > max) worst = { t: f.t, live: lv, port: pv };
      max = Math.max(max, e);
      max1f = Math.max(max1f, e1);
      sq += e * e;
      n++;
    }
    if (n) out[ch] = { unit: UNIT[ch], n, max, rms: Math.sqrt(sq / n), max1f, worst };
  }
  return out;
}

export function compareOne(rec, portIn, lane) {
  const dur = rec.scenario.duration_ms;
  // Both sides are stamped with their frame time: ramka.dev's rAF timestamp (`raf`, the time CSS/WAAPI
  // animations are sampled at) and the port's lightbox clock `now` (web: mapped onto performance.now() with
  // the run's median poll offset), instead of the time the sampler/poll happened to run.
  const live = rec.frames.filter((f) => f.t != null).map((f) => (f.raf != null ? { ...f, t: f.raf } : f));
  const header = portIn[0] && portIn[0].lane ? portIn.shift() : {};
  let portRaw = portIn;
  if (header.lane === 'web' && header.origin_perf != null && portIn.some((f) => f.raf != null)) {
    // Frame-stamped trace: the record's rAF time is its frame time.
    portRaw = portIn.filter((f) => f.raf != null).map((f) => ({ ...f, t: Math.round((f.raf - header.origin_perf) * 100) / 100 }));
  } else if (header.lane === 'web' && header.origin_perf != null) {
    const offs = portIn.filter((f) => f.perf != null && f.now != null).map((f) => f.perf - f.now).sort((a, b) => a - b);
    if (offs.length) {
      const off = offs[offs.length >> 1];
      portRaw = portIn.map((f) => ({ ...f, t: Math.round((f.now + off - header.origin_perf) * 100) / 100 }));
    }
  }
  // Morph scenarios: align on the first flight frame of each side. The latency from the input to the
  // first morph frame is reported separately (`morph_start_ms`): on ramka.dev it includes the main-thread
  // stall of React's commit + image decode (no rAF runs), which is machine-dependent.
  // Anchor = the last frame still at the flight's start rect (ramka.dev holds p = 0 over the VT capture frame).
  const anchor = (arr, rectOf) => {
    const fl = arr.filter((f) => f.t != null && rectOf(f));
    if (!fl.length) return null;
    const r0 = rectOf(fl[0]);
    let a = fl[0];
    for (const f of fl) {
      if (err(rectOf(f), r0) > 0.5) break;
      a = f;
    }
    return a;
  };
  const lf0 = anchor(live, morphRect);
  const pf0 = anchor(portRaw, (f) => f.flight && f.flight.clip);
  const shift = lf0 && pf0 ? pf0.t - lf0.t : 0;
  const port = shift ? portRaw.map((f) => ({ ...f, t: f.t == null ? null : f.t - shift })) : portRaw;
  const note = NOTES[rec.id] ?? {};
  const res = { id: rec.id, lane, group: groupOf(rec.id), header, channels: {}, discrete: {}, morph_start_ms: lf0 && pf0 ? shift : null, note: note.note ?? null };
  const until = note.until_ms ?? dur;
  res.channels = channelErrors(live, port, until, note, 0);
  // Latency-aligned shape error: the constant time shift (±66 ms) that minimises the channel errors. ramka.dev
  // often renders a discrete start (WAAPI start, React commit) 1–3 frames later than the port because its main
  // thread is busy; the shift is reported as `latency_ms` and the shape error at that shift separately.
  if (!res.morph_start_ms) {
    const score = (chs) => Object.values(chs).reduce((a, c) => a + c.max / (c.unit === 'px' ? 1 : 0.02), 0);
    let best = 0;
    let bestScore = score(res.channels);
    for (let sh = -66; sh <= 66; sh += 2) {
      const sc = score(channelErrors(live, port, until, note, sh));
      if (sc < bestScore - 1e-9) {
        bestScore = sc;
        best = sh;
      }
    }
    res.latency_ms = -best;
    res.aligned = best ? channelErrors(live, port, until, note, best) : res.channels;
  } else {
    // Morph scenarios are already aligned on the flight; instant cuts before it (an index jump) keep the
    // one-frame allowance.
    res.latency_ms = res.morph_start_ms;
    res.aligned = Object.fromEntries(Object.entries(res.channels).map(([k, c]) => [k, { ...c, max: c.max1f }]));
  }
  // The port's page has ramka.dev's layout (demo/src/landing.rs): the flight is compared raw, endpoints
  // included. The page geometry the run started from (page scroll, every tile rect) is checked separately.
  const fe = flightEnds(live, port);
  if (fe) res.flight = fe;
  const g = header.geometry;
  if (g) res.geometry_px = Math.max(g.trigger_max_px ?? 0, Math.abs((g.live_scroll ?? 0) - (g.port_scroll ?? 0)));
  // Discrete offsets are counted on the recording's frame grid: a port frame within 1 ms of a live frame is that
  // frame (both clocks are quantised to 0.1 ms and the web lane's phase lock is good to ±0.2 ms, so a change one
  // frame late measured 16.5–16.9 ms and the verdict flipped on the stamp noise).
  const liveTimes = live.map((f) => f.t).filter((t) => t != null).sort((x, y) => x - y);
  const onGrid = (t) => {
    let best = null;
    for (const lt of liveTimes) if (Math.abs(lt - t) <= 1 && (best == null || Math.abs(lt - t) < Math.abs(best - t))) best = lt;
    return best ?? t;
  };
  for (const [k, fnc] of Object.entries(DISCRETE)) {
    const a = changes(live, fnc, dur);
    const b = changes(port, fnc, dur).map((c) => ({ ...c, t: onGrid(c.t) }));
    const pairs = [];
    let j = 0;
    for (const c of a) {
      const k2 = b.findIndex((d, i) => i >= j && JSON.stringify(d.v) === JSON.stringify(c.v));
      if (k2 < 0) {
        pairs.push({ v: c.v, live: c.t, port: null });
        continue;
      }
      pairs.push({ v: c.v, live: c.t, port: b[k2].t, dt: b[k2].t - c.t });
      j = k2 + 1;
    }
    const extra = b.length - pairs.filter((p) => p.port != null).length;
    if (a.length || b.length) res.discrete[k] = { live: a.map((c) => [c.t, c.v]), port: b.map((c) => [c.t, c.v]), pairs, missing: pairs.filter((p) => p.port == null).length, extra };
  }
  res.summary = summarise(res, rec);
  Object.defineProperty(res, 'aligned', { value: port, enumerable: false });
  return res;
}

function summarise(res, rec) {
  let px = 0;
  let px1 = 0;
  let op = 0;
  let op1 = 0;
  let zs = 0;
  let pxa = 0;
  let opa = 0;
  for (const [k, c] of Object.entries(res.aligned ?? {})) {
    if (c.unit === 'px' && k !== 'flight_radius') pxa = Math.max(pxa, c.max);
    else if (c.unit === 'opacity') opa = Math.max(opa, c.max);
  }
  for (const [k, c] of Object.entries(res.channels)) {
    if (c.unit === 'px' && k !== 'flight_radius') {
      px = Math.max(px, c.max);
      px1 = Math.max(px1, c.max1f);
    } else if (c.unit === 'opacity') {
      op = Math.max(op, c.max);
      op1 = Math.max(op1, c.max1f);
    } else if (c.unit === 'x') zs = Math.max(zs, c.max1f);
  }
  let ms = 0;
  let missing = 0;
  for (const d of Object.values(res.discrete)) {
    for (const p of d.pairs) if (p.dt != null) ms = Math.max(ms, Math.abs(p.dt));
    missing += d.missing + Math.max(0, d.extra);
  }
  const stride = rec.geometry?.slides?.[1] ? rec.geometry.slides[1].left - rec.geometry.slides[0].left : null;
  const pxTol = Math.max(TOL.px, stride ? stride * TOL.carousel_frac : 0);
  const morph = res.morph_start_ms;
  // Discrete offsets after removing the measured latency.
  let msa = 0;
  for (const d of Object.values(res.discrete)) for (const p of d.pairs) if (p.dt != null) msa = Math.max(msa, Math.abs(p.dt - (res.latency_ms ?? 0)));
  // "One frame" = one of the recording's own frame intervals (16.6–16.8 ms under headless Chromium) plus the
  // 0.1 ms rounding of the recorded rAF times; a discrete change one frame off on both clocks measures 16.73.
  const rafs = rec.frames.map((f) => f.raf).filter((v) => v != null);
  const gaps = rafs.slice(1).map((v, i) => v - rafs[i]).filter((d) => d > 8 && d < 25).sort((a, b) => a - b);
  const frameTol = (gaps.length ? gaps[gaps.length >> 1] : TOL.ms) + 0.1;
  // The run must start from ramka.dev's page geometry (page scroll and tile rects within 0.5 px).
  const geo = res.geometry_px ?? 0;
  const pass = px1 <= pxTol && op1 <= TOL.opacity && zs <= 0.01 && ms <= frameTol && missing === 0 && geo <= TOL.px;
  const shape = pxa <= pxTol && opa <= TOL.opacity && missing === 0 && geo <= TOL.px;
  return { geometry_px: geo, frame_tol_ms: frameTol, px_max: px, px_max_1f: px1, opacity_max: op, opacity_max_1f: op1, zoom_scale_1f: zs, discrete_ms: ms, discrete_mismatch: missing, px_tol: pxTol, morph_start_ms: morph, latency_ms: res.latency_ms ?? 0, px_aligned: pxa, opacity_aligned: opa, discrete_ms_aligned: msa, pass, shape_pass: shape };
}

/** Median and spread (max − min) of the per-run summaries of repeated port runs. */
function spreadOf(sums) {
  const out = { n: sums.length };
  for (const k of ['px_max_1f', 'opacity_max_1f', 'px_aligned', 'opacity_aligned', 'latency_ms', 'discrete_mismatch']) {
    const v = sums.map((s) => s[k] ?? 0).sort((a, b) => a - b);
    out[k] = { median: v[(v.length - 1) >> 1], spread: v[v.length - 1] - v[0], values: v };
  }
  out.pass = sums.filter((s) => s.pass).length;
  return out;
}

// ── report ────────────────────────────────────────────────────────────────────────────────────
const f2 = (v) => (v == null ? '–' : Math.abs(v) >= 100 ? v.toFixed(0) : v.toFixed(2));

function svgPlot(rec, port, ch, w = 360, h = 120) {
  const dur = rec.scenario.duration_ms;
  const lv = rec.frames.filter((f) => f.t >= -50 && f.t <= dur).map((f) => [f.t, asArr(LIVE[ch](f))]).filter((p) => p[1]);
  const pv = port.filter((f) => f.t != null && f.t >= -50 && f.t <= dur).map((f) => [f.t, asArr(PORT[ch](f))]).filter((p) => p[1]);
  if (!lv.length && !pv.length) return '';
  const comp = ch === 'item_rect' || ch === 'flight_rect' ? 0 : 0;
  const ys = [...lv, ...pv].map((p) => p[1][comp]);
  let y0 = Math.min(...ys);
  let y1 = Math.max(...ys);
  if (y1 - y0 < 1e-6) {
    y0 -= 1;
    y1 += 1;
  }
  const X = (t) => ((t + 50) / (dur + 50)) * (w - 10) + 5;
  const Y = (v) => h - 5 - ((v - y0) / (y1 - y0)) * (h - 20);
  const line = (pts, col) => `<polyline fill="none" stroke="${col}" stroke-width="1.5" points="${pts.map((p) => `${X(p[0]).toFixed(1)},${Y(p[1][comp]).toFixed(1)}`).join(' ')}"/>`;
  return `<svg width="${w}" height="${h}" style="background:#fafafa;border:1px solid #ddd"><text x="5" y="12" font-size="10">${ch}${comp ? '' : ''} [${f2(y0)} … ${f2(y1)}]</text>${line(lv, '#d33')}${line(pv, '#36c')}</svg>`;
}

function html(results, plots) {
  const rows = results.map((r) => {
    const s = r.summary;
    return `<tr class="${s.pass ? 'ok' : 'bad'}"><td>${r.group}</td><td><a href="#${r.id}-${r.lane}">${r.id}</a></td><td>${r.lane}</td><td>${f2(s.px_max)}</td><td>${f2(s.px_max_1f)}</td><td>${f2(s.px_tol)}</td><td>${f2(s.opacity_max)}</td><td>${f2(s.opacity_max_1f)}</td><td>${f2(s.discrete_ms)}</td><td>${s.discrete_mismatch}</td><td>${f2(s.latency_ms)}</td><td>${f2(s.px_aligned)}</td><td>${f2(s.opacity_aligned)}</td><td>${s.pass ? 'pass' : s.shape_pass ? 'shape ok' : 'FAIL'}</td></tr>`;
  });
  const details = results.map((r) => {
    const chs = Object.entries(r.channels).map(([k, c]) => `<tr><td>${k}</td><td>${c.unit}</td><td>${c.n}</td><td>${f2(c.max)}</td><td>${f2(c.rms)}</td><td>${f2(c.max1f)}</td><td>${c.worst ? `t=${f2(c.worst.t)} live=${JSON.stringify(c.worst.live)} port=${JSON.stringify(c.worst.port && c.worst.port.map((v) => +v.toFixed(2)))}` : ''}</td></tr>`).join('');
    const ds = Object.entries(r.discrete).map(([k, d]) => `<tr><td>${k}</td><td colspan="6">${d.pairs.map((p) => `${JSON.stringify(p.v)}: live ${f2(p.live)} / port ${f2(p.port)}`).join('; ')}${d.extra > 0 ? ` (+${d.extra} extra port changes: ${JSON.stringify(d.port)})` : ''}</td></tr>`).join('');
    return `<h3 id="${r.id}-${r.lane}">${r.id} — ${r.lane}</h3>${r.note ? `<p><i>${r.note}</i></p>` : ""}<p>${plots[r.id + r.lane] ?? ''}</p><table>${chs}${ds}</table>`;
  });
  return `<!doctype html><meta charset="utf-8"><title>ramka-rune L-COMPARE</title><style>body{font:13px system-ui;margin:24px}table{border-collapse:collapse}td,th{border:1px solid #ddd;padding:2px 6px}tr.bad td:last-child{color:#c00;font-weight:600}tr.ok td:last-child{color:#080}</style>
<h1>L-COMPARE: port vs ramka.dev</h1><p>Generated ${new Date().toISOString()}. Red = ramka.dev (recording), blue = port. Errors: |port − live| at the live frame times; "±1f" allows a one-frame time shift. Tolerances: ${TOL.px} px (carousel: 2 % of the slide stride), opacity ${TOL.opacity}, discrete ${TOL.ms.toFixed(1)} ms.</p>
<table><tr><th>group</th><th>scenario</th><th>lane</th><th>px max</th><th>px ±1f</th><th>px tol</th><th>opacity max</th><th>opacity ±1f</th><th>discrete ms</th><th>discrete mismatches</th><th>latency ms</th><th>px (latency-aligned)</th><th>opacity (aligned)</th><th></th></tr>${rows.join('')}</table>${details.join('')}`;
}

/** A ramka.dev recording in the port trace's shape (live-vs-live spread: the same comparator on both sides). */
export function liveAsPort(rec) {
  return rec.frames.filter((f) => f.t != null).map((f) => {
    const r = morphRect(f);
    return { ...f, t: f.raf ?? f.t, flight: r ? { clip: r, radii_h: [liveRadius(f) ?? 0] } : null, zoom: f.zoom ?? (f.present ? [1, 0, 0, 1, 0, 0] : null) };
  });
}

/** Per scenario: ramka.dev repeats (recordings/repeats/<id>.<k>.json, phase-locked) against the reference. */
function liveSpread(list) {
  const dir = path.join(REC_DIR, 'repeats');
  const out = {};
  for (const id of list) {
    const rf = path.join(REC_DIR, id + '.json');
    if (!fs.existsSync(rf) || !fs.existsSync(dir)) continue;
    const rec = JSON.parse(fs.readFileSync(rf, 'utf8'));
    const reps = fs.readdirSync(dir).filter((f) => f.startsWith(id + '.') && /\.\d+\.json$/.test(f) && f.slice(id.length + 1).match(/^\d+\.json$/));
    if (!reps.length) continue;
    // The promoted reference (--promote) is one of the repeats: it is not its own spread.
    const others = reps.filter((f) => JSON.parse(fs.readFileSync(path.join(dir, f), 'utf8')).recorded_at !== rec.recorded_at);
    if (!others.length) continue;
    const sums = others.map((f) => compareOne(rec, liveAsPort(JSON.parse(fs.readFileSync(path.join(dir, f), 'utf8'))), 'live').summary);
    const max = (k) => Math.max(...sums.map((s) => s[k] ?? 0));
    out[id] = { n: sums.length, px_1f: max('px_max_1f'), opacity_1f: max('opacity_max_1f'), discrete_ms: max('discrete_ms'), discrete_mismatch: max('discrete_mismatch'), runs: sums.map((s) => ({ px_1f: s.px_max_1f, opacity_1f: s.opacity_max_1f, discrete_ms: s.discrete_ms, mismatch: s.discrete_mismatch })) };
    console.log(`${id.padEnd(32)} live×${sums.length} px±1f ${sums.map((s) => f2(s.px_max_1f)).join(' ')} | op±1f ${sums.map((s) => f2(s.opacity_max_1f)).join(' ')} | disc ${sums.map((s) => f2(s.discrete_ms) + '/' + s.discrete_mismatch).join(' ')}`);
  }
  return out;
}

const SPREAD_FILE = path.join(HERE, 'report', 'live-spread.json');

/** ramka.dev's phase-locked repeats of a scenario (the promoted reference is one of them). */
function liveRepeats(id) {
  const dir = path.join(REC_DIR, 'repeats');
  if (!fs.existsSync(dir)) return [];
  return fs.readdirSync(dir).filter((f) => f.startsWith(id + '.') && /^\d+\.json$/.test(f.slice(id.length + 1))).sort()
    .map((f) => JSON.parse(fs.readFileSync(path.join(dir, f), 'utf8')));
}

// Channels of the envelope check (scalar or vector; the unit decides px vs opacity).
const ENVELOPE_CH = ['scroll_left', 'item_rect', 'zoom_tx', 'strip_track_x', 'pull_progress', 'zoom_progress', 'content_opacity', 'backdrop_opacity', 'chrome_opacity', 'strip_opacity'];

/**
 * The port against ramka.dev's own run-to-run variation: (1) the port's ±1f error against each live repeat;
 * (2) the envelope check — at every reference frame time in [0, duration], the live repeats' min–max per channel
 * component, and how far the port (allowed the same one-frame shift) lies outside it (0 = inside live's band).
 */
function liveEnvelope(rec, reps, portIn, lane) {
  if (reps.length < 2) return null;
  const vs = reps.map((L) => compareOne(L, portIn.map((f) => ({ ...f })), lane).summary);
  const r = compareOne(rec, portIn.map((f) => ({ ...f })), lane);
  const port = r.aligned ?? [];
  const dur = (NOTES[rec.id] ?? {}).until_ms ?? rec.scenario.duration_ms;
  const lives = reps.map((L) => liveAsPort(L));
  const out = { px: 0, opacity: 0, worst: null };
  for (const ch of ENVELOPE_CH) {
    const ls = lives.map((l) => sampler(l, PORT[ch]));
    const ps = sampler(port, PORT[ch]);
    for (const f of rec.frames) {
      const t = f.raf ?? f.t;
      if (t == null || t < 0 || t > dur) continue;
      const vals = ls.map((s) => s(t)).filter(Boolean);
      if (vals.length < reps.length) continue;
      // As the comparator: the active item's box only while both sides show the same active index.
      if (ch === 'item_rect' && nearest(port, t)?.active_index !== f.active_index) continue;
      let best = Infinity;
      for (const dt of [-FRAME, -FRAME / 2, 0, FRAME / 2, FRAME]) {
        const pv = ps(t + dt);
        if (!pv || pv.length !== vals[0].length) continue;
        const d = Math.max(...pv.map((v, i) => {
          const c = vals.map((x) => x[i]);
          const lo = Math.min(...c);
          const hi = Math.max(...c);
          return v < lo ? lo - v : v > hi ? v - hi : 0;
        }));
        best = Math.min(best, d);
      }
      if (!Number.isFinite(best)) continue;
      const unit = UNIT[ch] === 'opacity' ? 'opacity' : 'px';
      if (best > out[unit]) {
        out[unit] = best;
        if (unit === 'px') out.worst = { ch, t };
      }
    }
  }
  out.vs_runs = { px_1f: vs.map((s) => s.px_max_1f), opacity_1f: vs.map((s) => s.opacity_max_1f), discrete_mismatch: vs.map((s) => s.discrete_mismatch) };
  return out;
}

/**
 * Spread gate: the port within ramka.dev's own run-to-run spread. Per scenario the tolerance is the larger of
 * the PLAN §7.4 tolerance and the worst live repeat's error against the reference recording (same metric,
 * same one-frame allowance); discrete mismatches must be ones ramka.dev itself shows between runs.
 */
function spreadGate(s, ls) {
  if (!ls) return null;
  const px = Math.max(s.px_tol, ls.px_1f);
  const op = Math.max(TOL.opacity, ls.opacity_1f);
  const ms = Math.max(s.frame_tol_ms, ls.discrete_ms + 0.1);
  return { px_tol: px, op_tol: op, ms_tol: ms, pass: s.px_max_1f <= px && s.opacity_max_1f <= op && s.discrete_ms <= ms && s.discrete_mismatch <= ls.discrete_mismatch && (s.geometry_px ?? 0) <= TOL.px };
}

/**
 * --promote: make the calibrated, phase-locked repeat that agrees best with the other repeats the scenario's
 * reference (the first recordings were made in one 24-minute run without the per-scenario clock calibration;
 * their input stamps can sit tens of ms away from the arrival). The old reference moves to recordings/legacy/.
 */
function promote(list) {
  const dir = path.join(REC_DIR, 'repeats');
  const legacy = path.join(REC_DIR, 'legacy');
  fs.mkdirSync(legacy, { recursive: true });
  const score = (s) => s.px_max_1f / s.px_tol + s.opacity_max_1f * 50 + s.discrete_mismatch * 10;
  for (const id of list) {
    const reps = fs.existsSync(dir) ? fs.readdirSync(dir).filter((f) => f.slice(id.length + 1).match(/^\d+\.json$/) && f.startsWith(id + '.')) : [];
    if (reps.length < 2) continue;
    const recs = reps.map((f) => JSON.parse(fs.readFileSync(path.join(dir, f), 'utf8')));
    const cost = recs.map((a, i) => Math.max(...recs.map((b, j) => (i === j ? 0 : score(compareOne(a, liveAsPort(b), 'live').summary)))));
    const best = cost.indexOf(Math.min(...cost));
    const ref = path.join(REC_DIR, id + '.json');
    if (fs.existsSync(ref) && !fs.existsSync(path.join(legacy, id + '.json'))) {
      fs.renameSync(ref, path.join(legacy, id + '.json'));
      if (fs.existsSync(ref + 'l')) fs.renameSync(ref + 'l', path.join(legacy, id + '.jsonl'));
    }
    fs.writeFileSync(ref, JSON.stringify(recs[best]));
    fs.writeFileSync(ref + 'l', recs[best].frames.map((f) => JSON.stringify(f)).join('\n') + '\n');
    console.log(id.padEnd(32), 'reference ←', reps[best], 'costs', cost.map((c) => c.toFixed(2)).join(' '));
  }
}

async function main() {
  const list = ids();
  if (flag('promote')) return promote(list);
  if (flag('live-spread')) {
    fs.mkdirSync(path.dirname(SPREAD_FILE), { recursive: true });
    fs.writeFileSync(SPREAD_FILE, JSON.stringify(liveSpread(list), null, 1));
    console.log('live spread:', SPREAD_FILE);
    return;
  }
  const SPREAD = fs.existsSync(SPREAD_FILE) ? JSON.parse(fs.readFileSync(SPREAD_FILE, 'utf8')) : {};
  if (flag('headless')) runHeadless(list);
  if (flag('web')) execFileSync('node', [path.join(HERE, 'run-rune-web.mjs'), '--scenario', list.join(',')], { stdio: 'inherit' });
  const lanes = opt('lane') ? [opt('lane')] : ['web', 'headless'];
  const results = [];
  const plots = {};
  for (const id of list) {
    const rf = path.join(REC_DIR, id + '.json');
    if (!fs.existsSync(rf)) {
      console.error(id, 'no recording');
      continue;
    }
    const rec = JSON.parse(fs.readFileSync(rf, 'utf8'));
    for (const lane of lanes) {
      // Repeated web runs (`run-rune-web.mjs --repeat n`): compare each and keep the median by shape error.
      const reps = fs.readdirSync(RUN_DIR).filter((f) => f.startsWith(`${id}.${lane}.r`) && f.endsWith('.jsonl')).map((f) => path.join(RUN_DIR, f));
      const pf = path.join(RUN_DIR, `${id}.${lane}.jsonl`);
      const files = reps.length ? reps : fs.existsSync(pf) ? [pf] : [];
      if (!files.length) continue;
      const runs = files.map((f) => {
        const port = readJsonl(f);
        return { port, file: f, r: compareOne(rec, port, lane) };
      }).sort((a, b) => a.r.summary.px_aligned / a.r.summary.px_tol + a.r.summary.opacity_aligned * 50 - (b.r.summary.px_aligned / b.r.summary.px_tol + b.r.summary.opacity_aligned * 50));
      const { r } = runs[(runs.length - 1) >> 1];
      r.repeats = runs.length;
      r.spread = spreadOf(runs.map((x) => x.r.summary));
      r.summary.spread_gate = spreadGate(r.summary, SPREAD[id]);
      if (r.spread.n > 1 && r.summary.spread_gate) r.spread.spread_pass = runs.filter((x) => spreadGate(x.r.summary, SPREAD[id])?.pass).length;
      if (runs.length > 1) console.log(`${''.padEnd(32)} ${lane.padEnd(8)} runs ${runs.length}: px±1f ${runs.map((x) => f2(x.r.summary.px_max_1f)).join(' ')} | op±1f ${runs.map((x) => f2(x.r.summary.opacity_max_1f)).join(' ')} | pass ${runs.filter((x) => x.r.summary.pass).length}/${runs.length}`);
      if (!flag('no-envelope')) {
        const reps = liveRepeats(id);
        if (reps.length >= 2) r.envelope = liveEnvelope(rec, reps, readJsonl(runs[(runs.length - 1) >> 1].file), lane);
      }
      results.push(r);
      const main = { morph: ['flight_rect', 'backdrop_opacity'], pull: ['item_rect', 'chrome_opacity'], zoom: ['zoom_scale', 'zoom_tx'], keys: ['strip_track_x'] }[r.group] ?? ['scroll_left', 'strip_track_x'];
      plots[id + lane] = main.map((ch) => svgPlot(rec, r.aligned, ch)).join(' ');
      const s = r.summary;
      if (r.envelope) console.log(`${''.padEnd(32)} ${lane.padEnd(8)} vs live runs px±1f ${r.envelope.vs_runs.px_1f.map(f2).join(' ')} | op±1f ${r.envelope.vs_runs.opacity_1f.map(f2).join(' ')} | outside live's band px ${f2(r.envelope.px)} op ${f2(r.envelope.opacity)}`);
      console.log(`${id.padEnd(32)} ${lane.padEnd(8)} px ${f2(s.px_max).padStart(7)} ±1f ${f2(s.px_max_1f).padStart(6)} | lat ${f2(s.latency_ms).padStart(6)} px ${f2(s.px_aligned).padStart(6)} op ${f2(s.opacity_aligned).padStart(5)} disc ${f2(s.discrete_ms_aligned).padStart(5)}/${s.discrete_mismatch} tol ${f2(s.px_tol)} ${s.pass ? 'PASS' : s.shape_pass ? 'shape-ok' : 'FAIL'}${s.spread_gate ? ` | spread tol ${f2(s.spread_gate.px_tol)}/${f2(s.spread_gate.op_tol)} ${s.spread_gate.pass ? 'PASS' : 'FAIL'}` : ''}`);
    }
  }
  fs.mkdirSync(OUT, { recursive: true });
  fs.writeFileSync(path.join(OUT, 'summary.json'), JSON.stringify(results.map((r) => ({ id: r.id, lane: r.lane, group: r.group, summary: r.summary, spread: r.spread, envelope: r.envelope, channels: Object.fromEntries(Object.entries(r.channels).map(([k, c]) => [k, { unit: c.unit, max: c.max, rms: c.rms, max1f: c.max1f, n: c.n }])), flight: r.flight && { start_ms: r.flight.start_ms, end_ms: r.flight.end_ms }, discrete: Object.fromEntries(Object.entries(r.discrete).map(([k, d]) => [k, { pairs: d.pairs, extra: d.extra }])) })), null, 1));
  fs.writeFileSync(path.join(OUT, 'index.html'), html(results, plots));
  console.log('report:', path.join(OUT, 'index.html'));
}

if (process.argv[1] && fileURLToPath(import.meta.url) === path.resolve(process.argv[1])) {
  main().catch((e) => {
    console.error(e);
    process.exit(1);
  });
}
