// node gates.mjs [summary.json] : strict / spread gate counts per lane, web run-to-run spread and web−headless gaps.
import fs from 'node:fs';
const s = JSON.parse(fs.readFileSync(process.argv[2] ?? 'report/summary.json', 'utf8'));
const lanes = {};
for (const r of s) {
  const l = (lanes[r.lane] ??= { n: 0, strict: 0, spread: 0 });
  l.n++;
  if (r.summary.pass) l.strict++;
  if (r.summary.spread_gate?.pass) l.spread++;
}
console.log(JSON.stringify(lanes));
const by = {};
for (const r of s) (by[r.id] ??= {})[r.lane] = r;
let spreadOk = 0, spreadN = 0, eq = 0, eqN = 0;
const rows = [];
for (const [id, l] of Object.entries(by)) {
  const w = l.web, h = l.headless;
  if (w?.spread?.n > 1) {
    spreadN++;
    const px = w.spread.px_max_1f.spread, op = w.spread.opacity_max_1f.spread;
    if (px <= 1 && op <= 0.02) spreadOk++;
  }
  if (w && h) {
    eqN++;
    const dpx = Math.abs(w.summary.px_max_1f - h.summary.px_max_1f), dop = Math.abs(w.summary.opacity_max_1f - h.summary.opacity_max_1f);
    const same = dpx <= 1 && dop <= 0.02 && w.summary.pass === h.summary.pass;
    if (same) eq++;
    rows.push([id, w.summary.pass ? 'P' : '-', h.summary.pass ? 'P' : '-', w.summary.px_max_1f.toFixed(2), h.summary.px_max_1f.toFixed(2), w.summary.opacity_max_1f.toFixed(2), h.summary.opacity_max_1f.toFixed(2), w.spread ? `${w.spread.px_max_1f.spread.toFixed(2)}/${w.spread.opacity_max_1f.spread.toFixed(2)} (${w.spread.pass}/${w.spread.n})` : '', same ? '' : '≠']);
  }
}
console.log(`web spread ≤1px/0.02: ${spreadOk}/${spreadN}; web≈headless (±1px/0.02, same strict verdict): ${eq}/${eqN}`);
if (process.argv.includes('-v')) for (const r of rows) console.log(r.map((v, i) => (i ? String(v).padStart(8) : v.padEnd(30))).join(' '));
