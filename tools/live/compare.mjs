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
};
// trigger_opacity is the opacity of the first hidden tile: only comparable while both sides hide the same one.
const SAME_TRIGGER = (lf, pf) => (lf.trigger_hidden ?? null) === (pf.trigger_hidden ?? null);
const UNIT = {
  scroll_left: 'px', item_rect: 'px', zoom_scale: 'x', zoom_tx: 'px', strip_track_x: 'px', flight_rect: 'px', flight_radius: 'px',
  backdrop_opacity: 'opacity', content_opacity: 'opacity', chrome_opacity: 'opacity', placard_opacity: 'opacity',
  strip_opacity: 'opacity', pull_progress: 'opacity', zoom_progress: 'opacity', trigger_opacity: 'opacity',
};
const DISCRETE = {
  active_index: (f) => (f.present ? f.active_index : null),
  open: (f) => !!(f.present && f.open),
  focus: (f) => f.focus,
  zoom_in_disabled: (f) => (f.present ? !!f.zoom_in_disabled : null),
  trigger_hidden: (f) => f.trigger_hidden ?? null,
};

const asArr = (v) => (v == null ? null : Array.isArray(v) ? v : [v]);

/** Port value at time t: linear interpolation between the bracketing port frames (hold at the ends). */
function sampler(port, fn) {
  const pts = port.filter((f) => f.t != null).map((f) => [f.t, asArr(fn(f))]);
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
  for (const f of port) if (f.t != null && f.t <= t + 1 && (!best || f.t > best.t)) best = f;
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

/** Flight comparison in endpoint-normalised form when the two sides fly between different rects. */
function flightNormalised(live, port) {
  const lf = live.filter((f) => morphRect(f));
  const pf = port.filter((f) => f.flight);
  if (lf.length < 2 || pf.length < 2) return null;
  const ends = (arr, fn) => [fn(arr[0]), fn(arr[arr.length - 1])];
  const [l0, l1] = ends(lf, morphRect);
  const [p0, p1] = ends(pf, (f) => f.flight.clip);
  const norm = (r, a, b) => r.map((v, i) => (Math.abs(b[i] - a[i]) < 1 ? 0 : (v - a[i]) / (b[i] - a[i])));
  const span = l1.map((v, i) => Math.abs(v - l0[i]));
  const ps = sampler(pf.map((f) => ({ t: f.t, r: norm(f.flight.clip, p0, p1) })), (f) => f.r);
  let max = 0;
  let sq = 0;
  let n = 0;
  for (const f of lf) {
    const pr = ps(f.t);
    if (!pr) continue;
    const lr = norm(morphRect(f), l0, l1);
    const e = Math.max(...lr.map((v, i) => Math.abs(v - pr[i]) * span[i]));
    max = Math.max(max, e);
    sq += e * e;
    n++;
  }
  return {
    n, max, rms: n ? Math.sqrt(sq / n) : 0,
    start_ms: pf[0].t - lf[0].t, end_ms: pf[pf.length - 1].t - lf[lf.length - 1].t,
    live_from: l0, live_to: l1, port_from: p0, port_to: p1,
  };
}

export function compareOne(rec, portRaw, lane) {
  const dur = rec.scenario.duration_ms;
  const live = rec.frames.filter((f) => f.t != null);
  const header = portRaw[0] && portRaw[0].lane ? portRaw.shift() : {};
  // Morph scenarios: align on the first flight frame of each side. The latency from the input to the
  // first morph frame is reported separately (`morph_start_ms`): on ramka.dev it includes the main-thread
  // stall of React's commit + image decode (no rAF runs), which is machine-dependent.
  const lf0 = live.find((f) => morphRect(f));
  const pf0 = portRaw.find((f) => f.flight && f.t != null);
  const shift = lf0 && pf0 ? pf0.t - lf0.t : 0;
  const port = shift ? portRaw.map((f) => ({ ...f, t: f.t == null ? null : f.t - shift })) : portRaw;
  const res = { id: rec.id, lane, group: groupOf(rec.id), header, channels: {}, discrete: {}, morph_start_ms: lf0 && pf0 ? shift : null };
  for (const ch of Object.keys(LIVE)) {
    const ps = sampler(port, PORT[ch]);
    let max = 0;
    let max1f = 0;
    let sq = 0;
    let n = 0;
    let worst = null;
    for (const f of live) {
      if (f.t < 0 || f.t > dur) continue;
      const lv = asArr(LIVE[ch](f));
      if (!lv) continue;
      if (ch === 'trigger_opacity') {
        const pf = nearest(port, f.t);
        if (!pf || !SAME_TRIGGER(f, pf)) continue;
      }
      const pv = ps(f.t);
      const e = err(lv, pv);
      if (e == null) continue;
      let e1 = e;
      for (const dt of [-FRAME, -FRAME / 2, FRAME / 2, FRAME]) {
        const x = err(lv, ps(f.t + dt));
        if (x != null) e1 = Math.min(e1, x);
      }
      if (e > max) worst = { t: f.t, live: lv, port: pv };
      max = Math.max(max, e);
      max1f = Math.max(max1f, e1);
      sq += e * e;
      n++;
    }
    if (n) res.channels[ch] = { unit: UNIT[ch], n, max, rms: Math.sqrt(sq / n), max1f, worst };
  }
  // The flight rect is only meaningful raw when both sides fly between the same rects.
  const fn = flightNormalised(live, port);
  if (fn) {
    res.flight = fn;
    const same = err(fn.live_from, fn.port_from) < 1 && err(fn.live_to, fn.port_to) < 1;
    if (!same) {
      res.channels.flight_rect = { unit: 'px', n: fn.n, max: fn.max, rms: fn.rms, max1f: fn.max, normalised: true };
    }
  }
  for (const [k, fnc] of Object.entries(DISCRETE)) {
    const a = changes(live, fnc, dur);
    const b = changes(port, fnc, dur);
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
  const pass = px1 <= pxTol && op1 <= TOL.opacity && zs <= 0.01 && ms <= TOL.ms + 0.01 && missing === 0;
  return { px_max: px, px_max_1f: px1, opacity_max: op, opacity_max_1f: op1, zoom_scale_1f: zs, discrete_ms: ms, discrete_mismatch: missing, px_tol: pxTol, morph_start_ms: morph, pass };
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
    return `<tr class="${s.pass ? 'ok' : 'bad'}"><td>${r.group}</td><td><a href="#${r.id}-${r.lane}">${r.id}</a></td><td>${r.lane}</td><td>${f2(s.px_max)}</td><td>${f2(s.px_max_1f)}</td><td>${f2(s.px_tol)}</td><td>${f2(s.opacity_max)}</td><td>${f2(s.opacity_max_1f)}</td><td>${f2(s.discrete_ms)}</td><td>${s.discrete_mismatch}</td><td>${f2(s.morph_start_ms)}</td><td>${s.pass ? 'pass' : 'FAIL'}</td></tr>`;
  });
  const details = results.map((r) => {
    const chs = Object.entries(r.channels).map(([k, c]) => `<tr><td>${k}${c.normalised ? ' (normalised)' : ''}</td><td>${c.unit}</td><td>${c.n}</td><td>${f2(c.max)}</td><td>${f2(c.rms)}</td><td>${f2(c.max1f)}</td><td>${c.worst ? `t=${f2(c.worst.t)} live=${JSON.stringify(c.worst.live)} port=${JSON.stringify(c.worst.port && c.worst.port.map((v) => +v.toFixed(2)))}` : ''}</td></tr>`).join('');
    const ds = Object.entries(r.discrete).map(([k, d]) => `<tr><td>${k}</td><td colspan="6">${d.pairs.map((p) => `${JSON.stringify(p.v)}: live ${f2(p.live)} / port ${f2(p.port)}`).join('; ')}${d.extra > 0 ? ` (+${d.extra} extra port changes: ${JSON.stringify(d.port)})` : ''}</td></tr>`).join('');
    return `<h3 id="${r.id}-${r.lane}">${r.id} — ${r.lane}</h3><p>${plots[r.id + r.lane] ?? ''}</p><table>${chs}${ds}</table>`;
  });
  return `<!doctype html><meta charset="utf-8"><title>ramka-rune L-COMPARE</title><style>body{font:13px system-ui;margin:24px}table{border-collapse:collapse}td,th{border:1px solid #ddd;padding:2px 6px}tr.bad td:last-child{color:#c00;font-weight:600}tr.ok td:last-child{color:#080}</style>
<h1>L-COMPARE: port vs ramka.dev</h1><p>Generated ${new Date().toISOString()}. Red = ramka.dev (recording), blue = port. Errors: |port − live| at the live frame times; "±1f" allows a one-frame time shift. Tolerances: ${TOL.px} px (carousel: 2 % of the slide stride), opacity ${TOL.opacity}, discrete ${TOL.ms.toFixed(1)} ms.</p>
<table><tr><th>group</th><th>scenario</th><th>lane</th><th>px max</th><th>px ±1f</th><th>px tol</th><th>opacity max</th><th>opacity ±1f</th><th>discrete ms</th><th>discrete mismatches</th><th>morph start Δ ms</th><th></th></tr>${rows.join('')}</table>${details.join('')}`;
}

async function main() {
  const list = ids();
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
      const pf = path.join(RUN_DIR, `${id}.${lane}.jsonl`);
      if (!fs.existsSync(pf)) continue;
      const port = readJsonl(pf);
      const r = compareOne(rec, port, lane);
      results.push(r);
      const main = { morph: ['flight_rect', 'backdrop_opacity'], pull: ['item_rect', 'chrome_opacity'], zoom: ['zoom_scale', 'zoom_tx'], keys: ['strip_track_x'] }[r.group] ?? ['scroll_left', 'strip_track_x'];
      plots[id + lane] = main.map((ch) => svgPlot(rec, r.aligned, ch)).join(' ');
      const s = r.summary;
      console.log(`${id.padEnd(34)} ${lane.padEnd(8)} px ${f2(s.px_max).padStart(7)} (±1f ${f2(s.px_max_1f).padStart(7)}, tol ${f2(s.px_tol)})  op ${f2(s.opacity_max)} (±1f ${f2(s.opacity_max_1f)})  disc ${f2(s.discrete_ms)} ms/${s.discrete_mismatch}${s.morph_start_ms != null ? ` morphΔ ${f2(s.morph_start_ms)}` : ''}  ${s.pass ? 'pass' : 'FAIL'}`);
    }
  }
  fs.mkdirSync(OUT, { recursive: true });
  fs.writeFileSync(path.join(OUT, 'summary.json'), JSON.stringify(results.map((r) => ({ id: r.id, lane: r.lane, group: r.group, summary: r.summary, channels: Object.fromEntries(Object.entries(r.channels).map(([k, c]) => [k, { unit: c.unit, max: c.max, rms: c.rms, max1f: c.max1f, n: c.n }])), flight: r.flight && { start_ms: r.flight.start_ms, end_ms: r.flight.end_ms }, discrete: Object.fromEntries(Object.entries(r.discrete).map(([k, d]) => [k, { pairs: d.pairs, extra: d.extra }])) })), null, 1));
  fs.writeFileSync(path.join(OUT, 'index.html'), html(results, plots));
  console.log('report:', path.join(OUT, 'index.html'));
}

if (process.argv[1] && fileURLToPath(import.meta.url) === path.resolve(process.argv[1])) {
  main().catch((e) => {
    console.error(e);
    process.exit(1);
  });
}
