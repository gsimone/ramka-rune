#!/usr/bin/env node
// Per-scenario table for docs/FIDELITY-REPORT.md: report/prev-summary.json (previous report) → report/summary.json
// (this run; web rows carry the 3-run spread) and report/live-spread.json (ramka.dev's own spread).
//   node report-table.mjs > /tmp/table.md
import fs from 'node:fs';
const load = (f) => (fs.existsSync(f) ? JSON.parse(fs.readFileSync(f, 'utf8')) : []);
const prev = load('report/prev-summary.json');
const now = load('report/summary.json');
const spread = fs.existsSync('report/live-spread.json') ? JSON.parse(fs.readFileSync('report/live-spread.json', 'utf8')) : {};
const f = (v) => (v == null ? '–' : Math.abs(v) >= 100 ? v.toFixed(0) : v.toFixed(2));
const get = (arr, id, lane) => arr.find((r) => r.id === id && r.lane === lane);
const gate = (s) => (s ? `${s.pass ? '✓' : '✗'}/${s.spread_gate?.pass ? '✓' : '✗'}` : '–');
console.log('| group | scenario | web px ±1f prev → median ±spread | web opacity ±1f prev → median ±spread | web strict/spread (strict passes) | headless px ±1f prev → now | headless opacity ±1f | headless strict/spread | live spread px / opacity / discrete ms |');
console.log('|---|---|---|---|---|---|---|---|---|');
const ids = [...new Set(now.map((r) => r.id))];
for (const id of ids) {
  const w = get(now, id, 'web');
  const h = get(now, id, 'headless');
  const pw = get(prev, id, 'web');
  const ph = get(prev, id, 'headless');
  const ls = spread[id];
  const wsp = w?.spread;
  const wpx = w ? `${f(pw?.summary.px_max_1f)} → ${f(wsp ? wsp.px_max_1f.median : w.summary.px_max_1f)} ±${f(wsp ? wsp.px_max_1f.spread : 0)}` : '–';
  const wop = w ? `${f(pw?.summary.opacity_max_1f)} → ${f(wsp ? wsp.opacity_max_1f.median : w.summary.opacity_max_1f)} ±${f(wsp ? wsp.opacity_max_1f.spread : 0)}` : '–';
  console.log(`| ${(w ?? h).group} | ${id} | ${wpx} | ${wop} | ${gate(w?.summary)} (${wsp ? `${wsp.pass}/${wsp.n}` : '–'}) | ${f(ph?.summary.px_max_1f)} → ${f(h?.summary.px_max_1f)} | ${f(h?.summary.opacity_max_1f)} | ${gate(h?.summary)} | ${ls ? `${f(ls.px_1f)} / ${f(ls.opacity_1f)} / ${f(ls.discrete_ms)}` : '–'} |`);
}

// Against ramka.dev's own variation (compare.mjs `envelope`): the port's ±1f error against each live repeat
// (min–max) next to the live repeats' own spread against the reference, and how far the port lies outside the
// repeats' per-frame min–max band (0 = inside).
console.log('');
console.log('| scenario | lane | port vs each live run px ±1f (min–max) | live repeats vs reference px ±1f (min–max) | outside live band px / opacity |');
console.log('|---|---|---|---|---|');
const mm = (v) => (v && v.length ? `${f(Math.min(...v))}–${f(Math.max(...v))}` : '–');
for (const id of ids) {
  for (const lane of ['web', 'headless']) {
    const r = get(now, id, lane);
    if (!r?.envelope) continue;
    const ls = spread[id];
    console.log(`| ${id} | ${lane} | ${mm(r.envelope.vs_runs.px_1f)} | ${ls ? mm(ls.runs.map((x) => x.px_1f).concat([0])) : '–'} | ${f(r.envelope.px)} / ${f(r.envelope.opacity)} |`);
  }
}
