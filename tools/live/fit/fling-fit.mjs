// Fit Chrome's touch-fling start (native Aura fling GSUs + cc::SnapFlingController hand-off) to the recordings.
//   node fit/fling-fit.mjs [filter] [--os ms] [--grid]
// Model, per frame T (live rAF times): the browser's fling progress at the previous frame B = T_prev
// generates GSU_k = native(B − t_s) − native(B_prev − t_s) (t_s = t_end + os), applied in frame T; the first
// GSU whose delta decays below 0.96 of the previous one starts the snap curve at the position before it
// (target = first snap strictly beyond it in the fling direction), curve start time B, sampled at T.
// Before the first GSU the frame shows the drag (finger at T − L, interpolated).
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
const HERE = path.dirname(fileURLToPath(import.meta.url));
const REC = path.join(HERE, '..', 'recordings');
const argv = process.argv.slice(2);
const opt = (n, d) => { const i = argv.indexOf('--' + n); return i >= 0 ? Number(argv[i + 1]) : d; };
const A = -5707.62, Bt = 172, G = 3.7;
const pos = (t) => A * Math.exp(-G * t) - Bt * t - A;
const vel = (t) => -A * G * Math.exp(-G * t) - Bt;
const tAt = (v) => -Math.log((v + Bt) / (-A * G)) / G;
const disp = (v, ms) => { const v0 = Math.min(v, vel(0)); const t0 = tAt(v0); const t1 = Math.min(t0 + Math.max(ms, 0) / 1000, tAt(0)); return pos(t1) - pos(t0); };
const RHO = 0.92;
function snapCurve(D) { const n = Math.ceil(-Math.log(1 - D * (1 - 1 / RHO)) / Math.log(RHO)); const first = D * (1 - RHO) / (1 - RHO ** n); return { n, first, dist: (ms) => (ms >= n * 16 ? D : Math.min(first * (1 - RHO ** (ms / 16 + 1)) / (1 - RHO), D)) }; }

// ui::VelocityTracker LSQ2 (degree-2 least squares, unweighted) over the samples within 100 ms of the latest.
export function lsq2(moves, tEnd) {
  const last = moves[moves.length - 1];
  if (!last || tEnd - last.t > 40) return 0;
  const pts = moves.filter((m) => last.t - m.t <= 100).map((m) => [(m.t - last.t) / 1000, m.touch.x]);
  if (pts.length < 2) return 0;
  // finger x → scroll direction: velocity of −x (finger left ⇒ scroll right)
  if (pts.length === 2) return -(pts[1][1] - pts[0][1]) / (pts[1][0] - pts[0][0] || 1e-9);
  let S = [[0, 0, 0], [0, 0, 0], [0, 0, 0]], R = [0, 0, 0];
  for (const [t, x] of pts) { const b = [1, t, t * t]; for (let i = 0; i < 3; i++) { R[i] += b[i] * x; for (let j = 0; j < 3; j++) S[i][j] += b[i] * b[j]; } }
  // solve S·c = R (Cramer)
  const det = (m) => m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0]) + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
  const D = det(S);
  if (Math.abs(D) < 1e-18) return -(pts.at(-1)[1] - pts[0][1]) / (pts.at(-1)[0] - pts[0][0]);
  const m1 = S.map((row, i) => row.map((v, j) => (j === 1 ? R[i] : v)));
  return -det(m1) / D;
}

export function load(f) {
  const r = JSON.parse(fs.readFileSync(path.join(REC, f), 'utf8'));
  const st = r.scenario.steps_expanded.filter((s) => s.touch && s.touch.id === 1);
  const end = st.find((s) => s.touch.phase === 'end');
  if (!end || st.some((s) => s.touch.phase === 'start' && s !== st[0])) return null;
  const x0 = st[0].touch.x;
  const s0 = r.geometry.scroll_left;
  const snaps = r.geometry.slides.map((s) => Math.min(s.snap, r.geometry.pmax));
  return { id: f.replace('.json', ''), r, st, end, x0, s0, snaps, pmax: r.geometry.pmax };
}

export function simulate(d, p) {
  const { st, end, x0, s0, snaps, pmax } = d;
  const tEnd = end.t;
  const sgnF = Math.sign(x0 - end.touch.x); // +1: finger moves left ⇒ scroll increases
  const P = (x) => Math.min(Math.max(s0 + sgnF * (Math.abs(x0 - x) - 15), 0), pmax);
  const fx = (t) => { let a = st[0]; for (const s of st) { if (s.t <= t) a = s; else { const u = (t - a.t) / (s.t - a.t); return a.touch.x + (s.touch.x - a.touch.x) * u; } } return a.touch.x; };
  const moves = st.filter((s) => s.t <= tEnd && s.touch.phase !== 'end');
  const win = moves.filter((s) => s.t >= tEnd - 100);
  let v = p.lsq ? lsq2(moves, tEnd) : win.length > 1 ? ((win[0].touch.x - win[win.length - 1].touch.x) / (win[win.length - 1].t - win[0].t)) * 1000 : 0;
  const sgn = Math.sign(v);
  const speed = Math.abs(v);
  const lastMove = moves[moves.length - 1] ?? end;
  const pRel = P(p.end_pos ? end.touch.x : lastMove.touch.x);
  // Fling start = the last GSU the browser saw before the GFS: with a final touchmove coinciding with the
  // touchend, the move before it (p.tsmode = 1); else the last move.
  const prevMove = moves.length > 1 ? moves[moves.length - 2] : lastMove;
  const tsRef = p.tsmode === 1 ? (lastMove.t >= tEnd - 0.5 ? prevMove.t : lastMove.t) : tEnd;
  const interval = lastMove.t - prevMove.t;
  const ts = p.tsmode === 2 ? lastMove.t - (p.ca * interval + p.cb) : tsRef + p.os;
  const live = d.r.frames.map((q) => ({ t: q.raf ?? q.t, s: q.scroll_left, late: q.t - (q.raf ?? q.t) > 8 }));
  // Regular 60 Hz grid with the live frames' phase (Chrome keeps producing compositor frames when the main thread
  // skips one).
  const FR = 1000 / 60;
  const ph = live.find((q) => q.t >= tEnd)?.t ?? tEnd;
  const grid = [];
  for (let T = ph - 4 * FR; T <= tEnd + p.until + FR; T += FR) grid.push(T);
  const modelAt = new Map();
  let b1 = null;
  let prevNat = 0, prevDelta = null, snap = null, decays = 0, pcur = pRel, target = null, nGsu = 0;
  for (const T of grid) {
    const B = T - p.gsu_lag;
    let model;
    if (B <= tEnd + p.first_gate) {
      model = P(fx(T - p.L));
      if (p.gsu0 && T > tEnd && speed > 0) {
        const nat = disp(speed, tEnd + p.eps - ts);
        prevNat = nat;
        pcur = Math.min(Math.max(pRel + sgn * nat, 0), pmax);
        model = pcur;
      }
    } else if (snap) {
      model = snap.from + snap.sg * snap.c.dist(T - snap.t0);
    } else {
      const nat = disp(speed, B - ts);
      const delta = nat - prevNat;
      let started = false;
      if (delta > 0.1) {
        nGsu++;
        if (nGsu === 1) b1 = (B - ts).toFixed(1);
        if ((prevDelta != null || p.force_k === 1 || p.force_k === -1) && nGsu > p.skip) {
          if (delta < prevDelta) decays++; else decays = 0;
          const decay = delta / prevDelta;
          if (p.force_k === -1 ? nGsu === (Number(b1) > p.th1 ? 1 : Number(b1) > p.th2 ? 2 : 4) : p.force_k ? nGsu === p.force_k : (decay < p.decay || (decays >= 3 && decay < 1))) {
            const from = pcur;
            let k = sgn > 0 ? snaps.findIndex((s) => s > from + p.fudge) : snaps.findLastIndex((s) => s < from - p.fudge);
            if (k < 0) k = sgn > 0 ? snaps.length - 1 : 0;
            target = k;
            const D = Math.abs(snaps[k] - from);
            snap = { from, sg: Math.sign(snaps[k] - from), c: snapCurve(D), t0: B };
            model = from + snap.sg * snap.c.dist(T - B);
            started = true;
          }
        }
        if (!started) { prevDelta = delta; prevNat = nat; pcur = Math.min(Math.max(pRel + sgn * nat, 0), pmax); }
      }
      if (!started) model = pcur;
    }
    modelAt.set(T, model);
  }
  const keys = [...modelAt.keys()];
  const at = (t) => { let best = keys[0]; for (const k of keys) if (Math.abs(k - t) < Math.abs(best - t)) best = k; return modelAt.get(best); };
  const out = [];
  for (const q of live) {
    if (q.t < ph - 4 * FR + 1 || q.t > tEnd + p.until) continue;
    out.push({ T: q.t, dt: q.t - tEnd, live: q.s, model: at(q.t), late: q.late, flingFrom: grid.find((T) => T - p.gsu_lag > tEnd) - tEnd - 1 });
  }
  const finalIdx = d.r.frames.at(-1).active_index;
  return { out, v, target, finalIdx, b1 };
}

const P0 = { flingonly: opt('flingonly', 0), ca: opt('ca', 0.65), cb: opt('cb', 0), th2: opt('th2', 24), th1: opt('th1', 1e9), gsu0: opt('gsu0', 0), eps: opt('eps', 1), osfix: opt('osfix', NaN), tsmode: opt('tsmode', 0), end_pos: opt('end_pos', 0), lsq: opt('lsq', 1), force_k: opt('force_k', 0), skip: opt('skip', 0), os: opt('os', -6), gsu_lag: opt('lag', 1000 / 60), first_gate: opt('gate', 0), L: opt('L', 20), decay: opt('decay', 0.96), fudge: opt('fudge', 0), until: opt('until', 160) };
function score(d, p) {
  const { out, target, finalIdx } = simulate(d, p);
  const e = out.filter((o) => !o.late && o.dt > (p.flingonly ? o.flingFrom : 0)).map((o) => o.model - o.live);
  const rms = Math.sqrt(e.reduce((a, b) => a + b * b, 0) / Math.max(e.length, 1));
  const max = Math.max(...e.map(Math.abs));
  return { rms, max, target, finalIdx, out };
}
if (process.argv[1] && fileURLToPath(import.meta.url) === path.resolve(process.argv[1])) {
  const filt = argv[0] && !argv[0].startsWith('--') ? new RegExp(argv[0]) : /pixel|V1/;
  const files = fs.readdirSync(REC).filter((f) => (/^GES-V(4[bscp]|1)-.*\.json$/.test(f) || /^FIT-fling.*\.json$/.test(f)) && !/synth/.test(f) && filt.test(f));
  const ds = files.map(load).filter(Boolean);
  if (argv.includes('--rule')) {
    const rows = [];
    for (const ca of [0.5, 0.6, 0.65, 0.7, 0.8]) for (const cb of [-1, 0, 1, 2]) for (const th2 of [20, 22, 24, 26]) {
      const p = { ...P0, tsmode: 2, force_k: -1, ca, cb, th2 };
      const s = ds.map((d) => score(d, p)).filter((x) => Number.isFinite(x.rms));
      const rms = s.map((x) => x.rms).sort((a, b) => a - b);
      rows.push([ca, cb, th2, rms[rms.length >> 1], rms.reduce((a, b) => a + b, 0) / rms.length, s.filter((x) => x.rms < 3).length + '/' + s.length]);
    }
    rows.sort((a, b) => a[4] - b[4]);
    for (const r of rows.slice(0, 12)) console.log('ca', r[0], 'cb', r[1], 'th2', r[2], 'median', r[3].toFixed(2), 'mean', r[4].toFixed(2), 'rms<3', r[5]);
  } else if (argv.includes('--perrec')) {
    for (const d of ds) {
      let best = null;
      for (let os = -16; os <= 6; os += 1) for (let k = 1; k <= 6; k++) for (const lag of [1000 / 60]) {
        const p = { ...P0, os, force_k: k, gsu_lag: lag };
        if (P0.osfix != null && !Number.isNaN(P0.osfix) && os !== P0.osfix) continue;
        const s = score(d, p);
        if (!best || s.rms < best.rms) best = { ...s, os, k, lag };
      }
      const sim = simulate(d, { ...P0, os: best.os }); console.log(d.id.padEnd(28), 'v', sim.v.toFixed(0).padStart(6), 'B1-ts', sim.b1, 'best k', best.k, 'os', best.os, 'rms', best.rms.toFixed(1), 'max', best.max.toFixed(1), '|', best.out.filter((o) => o.dt > -20).slice(0, 9).map((o) => `${o.dt.toFixed(0)}:${(o.model - o.live).toFixed(0)}${o.late ? '!' : ''}`).join(' '));
    }
  } else if (argv.includes('--grid')) {
    for (const os of [-10, -8, -6, -4, -2, 0, 2]) for (const skip of [0, 1, 2]) for (const gate of [0]) {
      const p = { ...P0, os, skip, first_gate: gate };
      const s = ds.map((d) => score(d, p));
      const rms = s.map((x) => x.rms).sort((a, b) => a - b);
      console.log('os', os, 'skip', skip, 'median rms', rms[rms.length >> 1].toFixed(2), 'mean', (rms.reduce((a, b) => a + b, 0) / rms.length).toFixed(2), 'max', Math.max(...s.map((x) => x.max)).toFixed(1), 'targets ok', s.filter((x) => x.target == null || x.target === x.finalIdx).length + '/' + s.length);
    }
  } else {
    for (const d of ds) {
      const s = score(d, P0);
      console.log(d.id.padEnd(28), 'rms', s.rms.toFixed(1).padStart(5), 'max', s.max.toFixed(1).padStart(5), 'idx', s.target, s.finalIdx, '|', s.out.filter((o) => o.dt > -20).slice(0, 9).map((o) => `${o.dt.toFixed(0)}:${(o.model - o.live).toFixed(0)}${o.late ? '!' : ''}`).join(' '));
    }
  }
}
