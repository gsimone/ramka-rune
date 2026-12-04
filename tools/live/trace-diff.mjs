#!/usr/bin/env node
// Per-frame diff of one channel, live vs the port lanes, at the live frame (rAF) times.
//
//   node trace-diff.mjs <scenario> [channel=scroll_left] [--from ms] [--to ms] [--events]
//
// Channels: any key of compare.mjs LIVE/PORT; item_rect / zoom_tx print component 0 (x).
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const argv = process.argv.slice(2);
const opt = (n, d) => {
  const i = argv.indexOf('--' + n);
  return i >= 0 ? Number(argv[i + 1]) : d;
};
const pos = argv.filter((a, i) => !a.startsWith('--') && !(i > 0 && argv[i - 1].startsWith('--') && argv[i - 1] !== '--events'));
const [id, ch = 'scroll_left'] = pos;
const from = opt('from', -20);
const to = opt('to', 1e9);
const rec = JSON.parse(fs.readFileSync(path.join(HERE, 'recordings', id + '.json'), 'utf8'));
const readJsonl = (f) => (fs.existsSync(f) ? fs.readFileSync(f, 'utf8').split('\n').filter(Boolean).map((l) => JSON.parse(l)) : null);

const pick = (f) => {
  let v = f[ch];
  if (ch === 'zoom_tx') v = f.zoom ? f.zoom[4] : null;
  if (ch === 'zoom_ty') v = f.zoom ? f.zoom[5] : null;
  if (ch === 'zoom_scale') v = f.zoom ? f.zoom[0] : null;
  if (Array.isArray(v)) v = v[0];
  return v == null ? null : +v;
};

function port(lane) {
  const rows = readJsonl(path.join(HERE, 'report', 'runs', `${id}.${lane}.jsonl`));
  if (!rows) return null;
  const header = rows[0].lane ? rows.shift() : {};
  let r = rows;
  if (header.lane === 'web' && header.origin_perf != null) {
    const offs = rows.filter((f) => f.perf != null && f.now != null).map((f) => f.perf - f.now).sort((a, b) => a - b);
    const off = offs[offs.length >> 1];
    r = rows.map((f) => ({ ...f, t: f.now + off - header.origin_perf }));
  }
  const pts = [];
  for (const f of r) {
    if (f.t == null) continue;
    if (pts.length && pts[pts.length - 1][0] === f.t) pts[pts.length - 1] = [f.t, pick(f)];
    else pts.push([f.t, pick(f)]);
  }
  return (t) => {
    let lo = -1;
    for (let i = 0; i < pts.length; i++) if (pts[i][0] <= t) lo = i;
    if (lo < 0) return pts.length ? pts[0][1] : null;
    const a = pts[lo];
    const b = pts[lo + 1];
    if (!b || a[1] == null || b[1] == null) return a[1];
    return a[1] + ((b[1] - a[1]) * (t - a[0])) / (b[0] - a[0] || 1);
  };
}
const h = port('headless');
const w = port('web');
if (argv.includes('--events')) {
  for (const e of rec.events) if (e.t >= from && e.t <= to && !/^pointer/.test(e.type)) {
    const c = e.changed?.[0] ?? [];
    console.log(`  ev ${e.t.toFixed(1).padStart(7)} ${e.type} ${c.slice(1).join(',')} ${e.dx ?? ''} ${e.dy ?? ''}`);
  }
}
const fmt = (v) => (v == null ? '     -' : v.toFixed(1).padStart(7));
console.log('   raf    live   headl    Δh      web     Δw');
for (const f of rec.frames) {
  const t = f.raf ?? f.t;
  if (t < from || t > to) continue;
  const lv = pick(f);
  const hv = h ? h(t) : null;
  const wv = w ? w(t) : null;
  console.log(`${t.toFixed(1).padStart(7)} ${fmt(lv)} ${fmt(hv)} ${fmt(hv != null && lv != null ? hv - lv : null)} ${fmt(wv)} ${fmt(wv != null && lv != null ? wv - lv : null)}`);
}
