#!/usr/bin/env node
// The port's runs against probe recordings of ramka.dev (recordings/<dir>/<id>.<k>.json) and the reference:
//   node probe-vs.mjs <dir> <id>[,…] [run=headless …]
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { compareOne, liveAsPort } from './compare.mjs';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const [dir, ids, ...runs] = process.argv.slice(2);
const read = (f) => fs.readFileSync(f, 'utf8').split('\n').filter(Boolean).map((l) => JSON.parse(l));
for (const id of ids.split(',')) {
  const lives = [['ref', path.join(HERE, 'recordings', id + '.json')], ...fs.readdirSync(path.join(HERE, 'recordings', dir)).filter((f) => f.startsWith(id + '.') && f.endsWith('.json')).map((f) => [f.slice(id.length + 1, -5), path.join(HERE, 'recordings', dir, f)])];
  const recs = lives.map(([k, f]) => [k, JSON.parse(fs.readFileSync(f, 'utf8'))]);
  console.log('== ' + id);
  for (const run of runs.length ? runs : ['headless']) {
    const f = path.join(HERE, 'report', 'runs', `${id}.${run}.jsonl`);
    if (!fs.existsSync(f)) continue;
    const cells = recs.map(([k, rec]) => {
      const s = compareOne(rec, read(f), run.startsWith('web') ? 'web' : 'headless').summary;
      return `${k}: ${s.pass ? 'P' : '-'} px ${s.px_max_1f.toFixed(2)} op ${s.opacity_max_1f.toFixed(3)} d ${s.discrete_ms.toFixed(1)}/${s.discrete_mismatch}`;
    });
    console.log(`  ${run.padEnd(9)} ${cells.join(' | ')}`);
  }
  // ramka.dev's probes against its reference.
  console.log('  live vs ref ' + recs.slice(1).map(([k, rec]) => { const s = compareOne(recs[0][1], liveAsPort(rec), 'live').summary; return `${k}: px ${s.px_max_1f.toFixed(2)} op ${s.opacity_max_1f.toFixed(3)}`; }).join(' | '));
}
