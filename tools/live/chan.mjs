#!/usr/bin/env node
// Per-channel errors of one port run: node chan.mjs <scenario> [run=web.r0 …]
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { compareOne } from './compare.mjs';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const [idList, ...runArgs] = process.argv.slice(2);
const brief = runArgs.includes('--brief');
const runs = runArgs.filter((a) => a !== '--brief');
const read = (f) => fs.readFileSync(f, 'utf8').split('\n').filter(Boolean).map((l) => JSON.parse(l));
for (const id of idList.split(',')) {
const rec = JSON.parse(fs.readFileSync(path.join(HERE, 'recordings', id + '.json'), 'utf8'));
console.log('== ' + id);
for (const run of runs.length ? runs : ['web.r0', 'web.r1', 'web.r2', 'headless']) {
  const f = path.join(HERE, 'report', 'runs', `${id}.${run}.jsonl`);
  if (!fs.existsSync(f)) continue;
  const r = compareOne(rec, read(f), run.startsWith('web') ? 'web' : 'headless');
  const s = r.summary;
  console.log(`${run.padEnd(9)} ${s.pass ? 'PASS' : 'FAIL'} px1f ${s.px_max_1f.toFixed(2)} op1f ${s.opacity_max_1f.toFixed(3)} disc ${s.discrete_ms.toFixed(1)}/${s.discrete_mismatch} phase ${r.header.phase ?? '-'}`);
  if (brief) continue;
  for (const [k, c] of Object.entries(r.channels)) if (c.max1f > (c.unit === 'opacity' ? 0.005 : 0.5)) console.log(`   ${k.padEnd(18)} max ${c.max.toFixed(3)} 1f ${c.max1f.toFixed(3)} worst@${c.worst?.t?.toFixed(1)} live ${JSON.stringify(c.worst?.live?.map((v) => +v.toFixed(2)))} port ${JSON.stringify(c.worst?.port?.map((v) => +v.toFixed(2)))}`);
  for (const [k, d] of Object.entries(r.discrete)) {
    const bad = d.pairs.filter((p) => p.dt == null || Math.abs(p.dt) > 1);
    if (bad.length || d.extra) console.log(`   ${k}: ${bad.map((p) => `${JSON.stringify(p.v)} live ${p.live} port ${p.port}`).join('; ')}${d.extra ? ` extra ${d.extra} port ${JSON.stringify(d.port)}` : ''}`);
  }
}
}
