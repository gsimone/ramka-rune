// Probe Chrome's touch fling start in the recordings: per fling frame, the native-curve time τ that explains the
// displayed offset from the 1:1 release position, and the drag lag L of the last drag frames.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
const HERE = path.dirname(fileURLToPath(import.meta.url));
const REC = path.join(HERE, '..', 'recordings');
const A = -5707.62, B = 172, G = 3.7;
const pos = (t) => A * Math.exp(-G * t) - B * t - A;
const vel = (t) => -A * G * Math.exp(-G * t) - B;
const tAt = (v) => -Math.log((v + B) / (-A * G)) / G;
const disp = (v, ms) => { const v0 = Math.min(v, vel(0)); const t0 = tAt(v0); const t1 = Math.min(t0 + Math.max(ms, 0) / 1000, tAt(0)); return pos(t1) - pos(t0); };
const tauFor = (v, d) => { let lo = 0, hi = 400; for (let i = 0; i < 60; i++) { const m = (lo + hi) / 2; if (disp(v, m) < d) lo = m; else hi = m; } return (lo + hi) / 2; };
const files = fs.readdirSync(REC).filter((f) => /^GES-V(4[bscp]|1)-.*\.json$/.test(f) && !/synth/.test(f));
const filt = process.argv[2] ? new RegExp(process.argv[2]) : null;
for (const f of files) {
  if (filt && !filt.test(f)) continue;
  const r = JSON.parse(fs.readFileSync(path.join(REC, f), 'utf8'));
  const st = r.scenario.steps_expanded.filter((s) => s.touch && s.touch.id === 1);
  const end = st.find((s) => s.touch.phase === 'end');
  if (!end) continue;
  const x0 = st[0].touch.x;
  const s0 = r.geometry.scroll_left;
  const sgn = Math.sign(x0 - end.touch.x);
  const P = (x) => s0 + sgn * (Math.abs(x0 - x) - 15);
  const moves = st.filter((s) => s.touch.phase !== 'start');
  // finger x at time t (linear interpolation of the CDP stream)
  const fx = (t) => { let a = st[0]; for (const s of st) { if (s.t <= t) a = s; else { const u = (t - a.t) / (s.t - a.t); return a.touch.x + (s.touch.x - a.touch.x) * u; } } return a.touch.x; };
  const tEnd = end.t;
  const win = moves.filter((s) => s.t >= tEnd - 100);
  const v = Math.abs((win[win.length - 1].touch.x - win[0].touch.x) / (win[win.length - 1].t - win[0].t)) * 1000;
  const pRel = P(end.touch.x);
  const fr = r.frames.map((q) => ({ t: q.raf ?? q.t, s: q.scroll_left, late: (q.t - (q.raf ?? q.t)) })).filter((q) => q.t > tEnd - 40 && q.t < tEnd + 120);
  const out = [];
  for (const q of fr) {
    const d = sgn * (q.s - pRel);
    if (q.t < tEnd + 1) {
      // drag lag: time at which the finger had the displayed position
      let lo = 0, hi = tEnd; for (let i = 0; i < 40; i++) { const m = (lo + hi) / 2; if (sgn * (P(fx(m)) - q.s) < 0) lo = m; else hi = m; }
      out.push(`${(q.t - tEnd).toFixed(1)}:L${(q.t - lo).toFixed(1)}`);
    } else out.push(`${(q.t - tEnd).toFixed(1)}:${d.toFixed(0)}/τ${d > 0 ? tauFor(v, d).toFixed(1) : '-'}${q.late > 8 ? '!' : ''}`);
  }
  console.log(f.replace('.json', '').padEnd(30), 'v', v.toFixed(0).padStart(5), 'tEnd', tEnd, '|', out.join(' '));
}
