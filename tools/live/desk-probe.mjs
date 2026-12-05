#!/usr/bin/env node
// Per frame of a ramka.dev touch recording: scroll offset, its change, the touch events handled since the last
// frame (handler time after that frame's vsync) and long animation frames: node desk-probe.mjs <recording.json> [to ms]
import fs from 'node:fs';
const [file, to = '700'] = process.argv.slice(2);
const r = JSON.parse(fs.readFileSync(file, 'utf8'));
const o = r.origin_perf;
const fr = r.frames.filter((f) => f.raf != null && f.raf > -40 && f.raf < +to);
const ev = r.events.filter((e) => /^(touch|pointer)/.test(e.type) && !/^pointer/.test(e.type) || e.type === 'pointermove');
const loaf = r.events.filter((e) => e.type === 'loaf').map((e) => ({ ...e, t: e.t }));
let prev = null;
for (let i = 0; i < fr.length; i++) {
  const f = fr[i];
  const next = fr[i + 1]?.raf ?? Infinity;
  const handled = ev.filter((e) => e.pt != null && e.pt - o >= f.raf && e.pt - o < next && /^touch/.test(e.type));
  const pm = ev.filter((e) => e.type === 'pointermove' && e.pt - o >= f.raf && e.pt - o < next);
  const lf = loaf.filter((e) => e.t >= f.raf - 1 && e.t < next - 1);
  const d = prev == null ? 0 : f.scroll_left - prev;
  prev = f.scroll_left;
  console.log(`${f.raf.toFixed(1).padStart(7)} sl ${String(f.scroll_left).padStart(5)} Δ ${d.toFixed(0).padStart(4)} idx ${f.active_index}  handled ${handled.map((e) => `${e.type.slice(5)}@${e.t}→${(e.pt - o - f.raf).toFixed(1)}`).join(' ')}${pm.length ? '  co ' + pm.map((e) => (e.co ?? []).length).join(',') : ''}${lf.length ? '  LoAF ' + lf.map((e) => `${e.duration}ms`).join(',') : ''}`);
}
