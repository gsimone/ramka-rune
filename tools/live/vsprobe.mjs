// node vsprobe.mjs <id> [dir=probes] : the port lanes (headless; web r0..r2) and the reference against each probe recording.
import fs from 'node:fs';
import { compareOne, liveAsPort } from './compare.mjs';
const [id, dir = 'probes'] = process.argv.slice(2);
const rd = (f) => fs.readFileSync(f, 'utf8').split('\n').filter(Boolean).map((l) => JSON.parse(l));
const probes = fs.readdirSync(`recordings/${dir}`).filter((f) => f.startsWith(id + '.')).sort();
const ref = JSON.parse(fs.readFileSync(`recordings/${id}.json`, 'utf8'));
for (const p of probes) {
  const rec = JSON.parse(fs.readFileSync(`recordings/${dir}/${p}`, 'utf8'));
  const row = [];
  const sum = (s) => `${s.px_max_1f.toFixed(2)}/${s.opacity_max_1f.toFixed(2)}/${s.discrete_ms.toFixed(0)}${s.discrete_mismatch ? 'm' + s.discrete_mismatch : ''}${s.pass ? ' PASS' : ''}`;
  if (fs.existsSync(`report/runs/${id}.headless.jsonl`)) row.push('headless ' + sum(compareOne(rec, rd(`report/runs/${id}.headless.jsonl`), 'headless').summary));
  for (const k of [0, 1, 2]) { const f = `report/runs/${id}.web.r${k}.jsonl`; if (fs.existsSync(f)) row.push(`web${k} ` + sum(compareOne(rec, rd(f), 'web').summary)); }
  row.push('ref ' + sum(compareOne(rec, liveAsPort(ref), 'live').summary));
  console.log(p.padEnd(40), row.join(' | '));
}
