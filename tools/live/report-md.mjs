#!/usr/bin/env node
// Markdown tables for docs/FIDELITY-REPORT.md from report/baseline-summary.json (first comparator run) and
// report/summary.json (latest), plus report/pixels/scores.json.
//   node report-md.mjs > /tmp/tables.md
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const R = path.join(HERE, 'report');
const load = (f) => (fs.existsSync(path.join(R, f)) ? JSON.parse(fs.readFileSync(path.join(R, f), 'utf8')) : []);
const before = load('baseline-summary.json');
const after = load('summary.json');
const f = (v) => (v == null ? '–' : Math.abs(v) >= 100 ? v.toFixed(0) : v.toFixed(2));
const key = (r) => r.id + '|' + r.lane;
const B = new Map(before.map((r) => [key(r), r]));
const A = new Map(after.map((r) => [key(r), r]));
const ids = [...new Set(after.map((r) => r.id))];

console.log('| group | scenario | web px ±1f before → after | web px latency-aligned | web opacity ±1f before → after | latency ms | discrete mismatches | headless px ±1f / opacity |');
console.log('|---|---|---|---|---|---|---|---|');
for (const id of ids) {
  const w = A.get(id + '|web');
  const h = A.get(id + '|headless');
  const b = B.get(id + '|web');
  if (!w) continue;
  const s = w.summary;
  console.log(`| ${w.group} | ${id} | ${f(b?.summary.px_max_1f)} → ${f(s.px_max_1f)} | ${f(s.px_aligned)} | ${f(b?.summary.opacity_max_1f)} → ${f(s.opacity_max_1f)} | ${f(s.latency_ms)} | ${s.discrete_mismatch} | ${h ? `${f(h.summary.px_max_1f)} / ${f(h.summary.opacity_max_1f)}` : '–'} |`);
}

const scores = fs.existsSync(path.join(R, 'pixels', 'scores.json')) ? JSON.parse(fs.readFileSync(path.join(R, 'pixels', 'scores.json'), 'utf8')) : {};
console.log('\n| state | viewport | scheme | region SSIM / mean abs RGB diff |');
console.log('|---|---|---|---|');
for (const [name, regions] of Object.entries(scores)) {
  const [state, vp, scheme] = name.split('-');
  console.log(`| ${state} | ${vp} | ${scheme} | ${Object.entries(regions).map(([k, v]) => `${k} ${v.ssim == null ? '–' : v.ssim.toFixed(3)} / ${v.mad == null ? '–' : v.mad.toFixed(1)}`).join('; ')} |`);
}
