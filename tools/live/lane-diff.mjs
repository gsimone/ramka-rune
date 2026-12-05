#!/usr/bin/env node
// Frame-by-frame diff of two port traces (e.g. a web run against the headless run) on every compared field,
// with the live value at the same frame: prints the frames where they differ, the first divergence first.
//
//   node lane-diff.mjs <scenario> [a=web.r0] [b=headless] [--all] [--from ms] [--to ms] [--eps 0.01]
//
// a / b name report/runs/<scenario>.<a>.jsonl; frames are matched on the nearest frame time (±4 ms).
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const argv = process.argv.slice(2);
const num = (n, d) => {
  const i = argv.indexOf('--' + n);
  return i >= 0 ? Number(argv[i + 1]) : d;
};
const pos = argv.filter((a, i) => !a.startsWith('--') && !(i > 0 && argv[i - 1].startsWith('--') && argv[i - 1] !== '--all'));
const [id, la = 'web.r0', lb = 'headless'] = pos;
const from = num('from', -1e9);
const to = num('to', 1e9);
const eps = num('eps', 0.01);
const read = (f) => fs.readFileSync(f, 'utf8').split('\n').filter(Boolean).map((l) => JSON.parse(l));
const rec = JSON.parse(fs.readFileSync(path.join(HERE, 'recordings', id + '.json'), 'utf8'));

function lane(name) {
  const rows = read(path.join(HERE, 'report', 'runs', `${id}.${name}.jsonl`));
  const header = rows[0].lane ? rows.shift() : {};
  return { header, frames: rows.filter((f) => f.t != null) };
}
const FIELDS = ['open', 'active_index', 'scroll_left', 'item_rect', 'zoom', 'strip_track_x', 'pull_progress', 'zoom_progress', 'content_opacity', 'backdrop_opacity', 'chrome_opacity', 'placard_opacity', 'strip_opacity', 'trigger_opacity', 'trigger_hidden', 'zoom_in_disabled', 'zoom_out_disabled', 'focus', 'morph_phase', 'flight_rect'];
const val = (f, k) => {
  if (!f) return undefined;
  if (k === 'flight_rect') return f.flight?.rect ?? f.flight?.clip ?? null;
  return f[k];
};
const same = (x, y) => {
  if (Array.isArray(x) && Array.isArray(y)) return x.length === y.length && x.every((v, i) => same(v, y[i]));
  if (typeof x === 'number' && typeof y === 'number') return Math.abs(x - y) <= eps;
  return JSON.stringify(x) === JSON.stringify(y);
};
const fmt = (v) => (v === undefined ? '∅' : Array.isArray(v) ? '[' + v.map((x) => (typeof x === 'number' ? +x.toFixed(2) : x)).join(',') + ']' : typeof v === 'number' ? String(+v.toFixed(3)) : JSON.stringify(v));
const A = lane(la);
const B = lane(lb);
const near = (fs_, t) => {
  let best = null;
  for (const f of fs_) if (Math.abs(f.t - t) <= 4 && (!best || Math.abs(f.t - t) < Math.abs(best.t - t))) best = f;
  return best;
};
console.log(`${id}: ${la} phase ${A.header.phase ?? '-'} vs ${lb}; events ${la}:`, (A.header.events ?? []).map((e) => `${e.type}@${e.t}`).slice(0, 12).join(' '));
let first = true;
for (const f of rec.frames) {
  const t = f.raf ?? f.t;
  if (t == null || t < from || t > to) continue;
  const a = near(A.frames, t);
  const b = near(B.frames, t);
  if (!a || !b) continue;
  const diffs = [];
  for (const k of FIELDS) {
    const va = val(a, k);
    const vb = val(b, k);
    if (!same(va, vb)) diffs.push(`${k}: ${fmt(va)} | ${fmt(vb)} (live ${fmt(k === 'flight_rect' ? undefined : f[k])})`);
  }
  if (diffs.length && (first || argv.includes('--all'))) {
    console.log(`t ${t.toFixed(1).padStart(7)}  (${la} t ${a?.t ?? '-'}, ${lb} t ${b?.t ?? '-'})`);
    for (const d of diffs) console.log('    ' + d);
    if (!argv.includes('--all')) first = false;
  }
}
