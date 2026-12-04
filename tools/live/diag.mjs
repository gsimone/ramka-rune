// node diag.mjs id[,id] : per channel web/headless ±1f and discrete pairs (from report/summary.json)
import fs from 'node:fs';
const s = JSON.parse(fs.readFileSync('report/summary.json', 'utf8'));
for (const id of process.argv[2].split(',')) {
  const by = Object.fromEntries(s.filter((r) => r.id === id).map((r) => [r.lane, r]));
  console.log('==', id, Object.entries(by).map(([l, r]) => `${l}:${r.summary.pass ? 'PASS' : 'fail'}`).join(' '));
  const chs = new Set(Object.values(by).flatMap((r) => Object.keys(r.channels)));
  for (const c of chs) {
    const v = Object.entries(by).map(([l, r]) => `${l} ${r.channels[c] ? r.channels[c].max1f.toFixed(3) : '-'}`).join('  ');
    console.log('  ', c.padEnd(18), v);
  }
  for (const [l, r] of Object.entries(by)) for (const [k, d] of Object.entries(r.discrete)) console.log('   ', l.padEnd(8), k.padEnd(18), d.pairs.map((p) => `${JSON.stringify(p.v)}@${p.live?.toFixed(1)}${p.dt == null ? ' MISS' : (p.dt >= 0 ? '+' : '') + p.dt.toFixed(1)}`).join(' '), d.extra ? `extra ${d.extra}` : '');
}
