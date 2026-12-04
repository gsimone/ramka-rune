#!/usr/bin/env node
// L-COMPARE: replay ramka.dev recordings against the Rune web build in headless Chromium (WebGPU) with the SAME
// CDP input the recorder sent (docs/PLAN.md §6.2 L-COMPARE, §7.4 step 3b).
//
//   scripts/web.sh                                   # build target/web first
//   node run-rune-web.mjs --scenario <id>[,<id>…]    # → report/runs/<id>.web.jsonl
//   node run-rune-web.mjs --set [--group wheel]      # every scenario in compare-set.json (or one group)
//   options: --web <dir> (default ../../target/web), --headed, --dpr <n> (override the recording's DPR)
//
// Per scenario: same viewport/DPR/device/colour scheme/reduced motion as the recording; the page's own
// input events are logged by sampler.js (t = 0 = first input event, as in the recordings); the port's
// per-frame state comes from the wasm trace hook (`ramka_trace()`, demo/src/trace.rs), whose `perf` stamp is
// performance.now() at the poll.
//
// The port's page is the gallery section only (no hero, DEVIATIONS UI-600), so the closed page's tiles sit
// elsewhere: pointer steps that land on a tile while the lightbox is closed are remapped onto the port's
// rect of the same tile (same relative point). `setup.scroll_page` is therefore ignored.
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { performance } from 'node:perf_hooks';
import { contextFor, makeDispatcher, phaseLock, recPhase, sleep } from './record.mjs';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const REC_DIR = path.join(HERE, 'recordings');
const RUN_DIR = path.join(HERE, 'report', 'runs');

const argv = process.argv.slice(2);
const flag = (n) => argv.includes('--' + n);
const opt = (n, d) => {
  const i = argv.indexOf('--' + n);
  return i >= 0 && i + 1 < argv.length ? argv[i + 1] : d;
};

const MIME = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm', '.jpg': 'image/jpeg', '.png': 'image/png', '.ttf': 'font/ttf', '.json': 'application/json' };

export function serve(root) {
  const dir = path.resolve(root);
  return new Promise((resolve) => {
    const server = http.createServer((req, res) => {
      const u = decodeURIComponent(new URL(req.url, 'http://x').pathname);
      const f = path.join(dir, u === '/' ? 'index.html' : u);
      if (!f.startsWith(dir) || !fs.existsSync(f) || fs.statSync(f).isDirectory()) {
        res.writeHead(404);
        return res.end();
      }
      res.writeHead(200, { 'content-type': MIME[path.extname(f)] ?? 'application/octet-stream', 'cache-control': 'no-store' });
      fs.createReadStream(f).pipe(res);
    });
    server.listen(0, '127.0.0.1', () => resolve(server));
  });
}

export async function launchGpu() {
  const { chromium } = await import('playwright');
  return chromium.launch({ channel: 'chromium', headless: !flag('headed'), args: ['--enable-unsafe-webgpu', '--ignore-gpu-blocklist'] });
}

const probe = (page) => page.evaluate(async () => {
  const m = await import('/app.js');
  const p = m.ramka_probe();
  return p ? JSON.parse(p) : null;
});

export async function bootPort(page, base) {
  await page.goto(base + '/index.html', { waitUntil: 'load' });
  const t0 = Date.now();
  while (Date.now() - t0 < 30000) {
    const p = await probe(page).catch(() => null);
    if (p && p.triggers && p.triggers.length) return p;
    await sleep(100);
  }
  throw new Error('port did not boot (no probe)');
}

export async function waitPortSettled(page, maxMs = 4000) {
  const t0 = Date.now();
  let last = null;
  let stable = 0;
  let p = null;
  while (Date.now() - t0 < maxMs) {
    p = await probe(page);
    const s = JSON.stringify(p);
    stable = s === last && !p.animating ? stable + 1 : 0;
    last = s;
    if (stable >= 5) return p;
    await sleep(50);
  }
  return p;
}

const inView = (r, vp) => r && r[1] >= 0 && r[1] + r[3] <= vp[1];

async function openTile(page, cdp, i, touch) {
  let p = await probe(page);
  for (let n = 0; n < 40 && !inView(p.triggers[i], p.viewport); n++) {
    const r = p.triggers[i];
    const dy = r ? Math.max(-400, Math.min(400, r[1] + r[3] / 2 - p.viewport[1] / 2)) : 300;
    await cdp.send('Input.dispatchMouseEvent', { type: 'mouseWheel', x: p.viewport[0] / 2, y: p.viewport[1] / 2, deltaX: 0, deltaY: dy, pointerType: 'mouse' });
    await sleep(120);
    p = await probe(page);
  }
  await sleep(300);
  p = await probe(page);
  const r = p.triggers[i];
  const x = r[0] + r[2] / 2;
  const y = r[1] + r[3] / 2;
  if (touch) {
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y, id: 1 }] });
    await sleep(40);
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
  } else {
    await cdp.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y, button: 'none', pointerType: 'mouse' });
    await cdp.send('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', buttons: 1, clickCount: 1, pointerType: 'mouse' });
    await sleep(40);
    await cdp.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', buttons: 0, clickCount: 1, pointerType: 'mouse' });
  }
  await sleep(600);
}

const hit = (r, x, y) => r && x >= r[0] && x <= r[0] + r[2] && y >= r[1] && y <= r[1] + r[3];

/** Remap the first click/tap on a tile (lightbox closed) onto the port's rect of the same tile. */
export function remapSteps(steps, liveTriggers, portTriggers) {
  const out = steps.map((s) => JSON.parse(JSON.stringify(s)));
  if (!liveTriggers) return { steps: out, remap: null };
  const first = out.find((s) => s.mouse?.phase === 'down' || s.touch?.phase === 'start');
  if (!first) return { steps: out, remap: null };
  const pt = first.mouse ?? first.touch;
  const i = liveTriggers.findIndex((r) => hit(r, pt.x, pt.y));
  if (i < 0 || !portTriggers[i]) return { steps: out, remap: null };
  const L = liveTriggers[i];
  const P = portTriggers[i];
  const map = (o) => {
    o.x = P[0] + ((o.x - L[0]) / L[2]) * P[2];
    o.y = P[1] + ((o.y - L[1]) / L[3]) * P[3];
  };
  for (const s of out) {
    const o = s.mouse ?? s.touch;
    if (!o) continue;
    if (o.x != null) map(o);
    if (o.phase === 'up' || o.phase === 'end') break;
  }
  return { steps: out, remap: { trigger: i, live: L, port: P } };
}

async function runOne(browser, base, id, rep = null) {
  const rec = JSON.parse(fs.readFileSync(path.join(REC_DIR, id + '.json'), 'utf8'));
  const sc = { ...rec.scenario };
  if (opt('dpr')) sc.dpr = Number(opt('dpr'));
  const ctx = await contextFor(browser, sc);
  const page = await ctx.newPage();
  const logs = [];
  page.on('console', (m) => { if (m.type() === 'error') logs.push(m.text()); });
  const cdp = await ctx.newCDPSession(page);
  let p = await bootPort(page, base);
  await sleep(1500); // image uploads
  const touch = sc.input === 'touch';
  for (const s of sc.setup || []) {
    if ('open' in s) await openTile(page, cdp, s.open, touch);
    else if ('wait' in s) p = await waitPortSettled(page);
    else if ('wait_ms' in s) await sleep(s.wait_ms);
    else if ('key' in s) await page.keyboard.press(s.key);
    else if ('hover' in s) await page.mouse.move(s.hover[0], s.hover[1]);
  }
  p = await waitPortSettled(page);
  if (!touch) await page.mouse.move(sc.park_mouse?.[0] ?? 2, sc.park_mouse?.[1] ?? 2).catch(() => {});
  await sleep(200);
  p = await probe(page);
  const { steps, remap } = p.mounted ? { steps: sc.steps_expanded, remap: null } : remapSteps(sc.steps_expanded, rec.pre?.triggers, p.triggers);

  // t = 0 at the recording's frame phase (record.mjs `phaseLock`): the same input → frame mapping as ramka.dev.
  const phase = flag('no-lock') ? null : recPhase(rec);
  const park = touch ? [1, 1] : [sc.park_mouse?.[0] ?? 2, sc.park_mouse?.[1] ?? 2];
  const lock = await phaseLock(page, cdp, phase, 250, park);
  const t0 = lock.t0;
  await page.evaluate(async () => {
    const m = await import('/app.js');
    m.ramka_trace_start();
    window.__ramkaSampler.start({});
  });
  const dispatch = makeDispatcher(page, cdp, lock.epochAt);
  // A wheel over a point implies the cursor is there (a real mouse/trackpad moves first), but CDP's mouseWheel
  // does not move Rune's pointer, which Rune uses for the pinch-wheel anchor and the wheel hit test. Move the
  // mouse to the wheel position first (ramka.dev ignores the move: wheels carry clientX/Y).
  let mouseAt = touch ? null : [sc.park_mouse?.[0] ?? 2, sc.park_mouse?.[1] ?? 2];
  for (const st0 of steps) {
    // Under device-metrics emulation at DPR ≠ 1, Chromium reports CDP wheel deltas to the DOM divided by the DPR
    // while its compositor scrolls the full CDP delta (ramka.dev, DPR 2: DOM deltaX −23.4, carousel −46.8 per
    // event). The port scrolls from the DOM delta, so it gets the delta ramka.dev's compositor applied (as on a
    // real display, where the two agree). Ctrl wheels go to ramka's JS (DOM delta) and stay as recorded.
    const st = st0.wheel && !st0.wheel.ctrl && (sc.dpr ?? 1) !== 1 ? { ...st0, wheel: { ...st0.wheel, dx: (st0.wheel.dx ?? 0) * sc.dpr, dy: (st0.wheel.dy ?? 0) * sc.dpr } } : st0;
    if (st.mouse) mouseAt = [st.mouse.x ?? mouseAt?.[0], st.mouse.y ?? mouseAt?.[1]];
    if (st.hover) mouseAt = st.hover;
    if (st.wheel && (!mouseAt || mouseAt[0] !== st.wheel.x || mouseAt[1] !== st.wheel.y)) {
      mouseAt = [st.wheel.x, st.wheel.y];
      await dispatch({ t: st.t, mouse: { phase: 'move', x: st.wheel.x, y: st.wheel.y } });
    }
    while (performance.now() - t0 < st.t) {
      if (st.t - (performance.now() - t0) > 3) await sleep(1);
    }
    await dispatch(st);
  }
  await dispatch.flush();
  await sleep(Math.max(0, sc.duration_ms - (performance.now() - t0)));
  const { trace, events, rafs } = await page.evaluate(async () => {
    const m = await import('/app.js');
    const trace = m.ramka_trace();
    const { events, frames } = window.__ramkaSampler.stop();
    return { trace, events, rafs: frames.map((f) => f.raf) };
  });
  await ctx.close();
  const INPUT = /^(touch|pointer|wheel|key|click|mouse)/;
  const first = events.find((e) => INPUT.test(e.type));
  const origin = first ? first.t : null;
  const recs = trace.split('\n').filter(Boolean).map((l) => JSON.parse(l));
  // One record per frame: the port stamps each record with its frame time (`raf`, the rAF timestamp the core
  // ran at) and whether the poll ran inside a frame; polls in a discrete input task between frames are not
  // presented. Rune may poll more than once per frame: keep the last. (Older builds: one per perf stamp.)
  const byFrame = new Map();
  for (const r of recs) {
    if (r.raf != null) {
      if (r.in_frame !== false) byFrame.set(r.raf, r);
    } else byFrame.set(r.perf, r);
  }
  const frames = [...byFrame.values()].map((r) => ({ ...r, t: origin == null ? null : Math.round(((r.raf ?? r.perf) - origin) * 100) / 100 }));
  const firstRaf = origin == null ? null : rafs.filter((t) => t != null && t >= origin).sort((a, b) => a - b)[0];
  const header = { lane: 'web', id, dpr: sc.dpr, remap, origin_perf: origin, phase_wanted: phase, clock: lock.map, phase: firstRaf == null ? null : Math.round((firstRaf - origin) * 100) / 100, events: events.filter((e) => INPUT.test(e.type)).map((e) => ({ ...e, t: origin == null ? e.t : Math.round((e.t - origin) * 100) / 100 })), console_errors: logs.slice(0, 5) };
  fs.mkdirSync(RUN_DIR, { recursive: true });
  fs.writeFileSync(path.join(RUN_DIR, id + (rep == null ? '.web.jsonl' : `.web.r${rep}.jsonl`)), [JSON.stringify(header), ...frames.map((f) => JSON.stringify(f))].join('\n') + '\n');
  const gaps = rafs.filter((t) => t != null).sort((a, b) => a - b).map((t, i, a) => (i ? t - a[i - 1] : null)).filter((d) => d != null).sort((a, b) => a - b);
  const frameMs = gaps.length ? gaps[gaps.length >> 1] : null;
  return { frames: frames.length, origin, phase: header.phase, wanted: phase, frameMs };
}

async function main() {
  const webDir = path.resolve(opt('web', path.join(HERE, '..', '..', 'target', 'web')));
  if (!fs.existsSync(path.join(webDir, 'app_bg.wasm'))) {
    console.error('run-rune-web.mjs: no web build at ' + webDir + ' (run scripts/web.sh)');
    process.exit(2);
  }
  let ids;
  if (opt('scenario')) ids = opt('scenario').split(',');
  else if (flag('set')) {
    const set = JSON.parse(fs.readFileSync(path.join(HERE, 'compare-set.json'), 'utf8'));
    ids = opt('group') ? set[opt('group')] : Object.values(set).flat();
  } else {
    console.error('usage: node run-rune-web.mjs --scenario <id>[,…] | --set [--group g]');
    process.exit(2);
  }
  const server = await serve(webDir);
  const base = 'http://127.0.0.1:' + server.address().port;
  const browser = await launchGpu();
  try {
    const repeat = Number(opt('repeat', '0'));
    for (const id of ids) {
      for (const f of fs.existsSync(RUN_DIR) ? fs.readdirSync(RUN_DIR) : []) if (f.startsWith(id + '.web.r')) fs.rmSync(path.join(RUN_DIR, f));
      for (let k = 0; k < Math.max(1, repeat); k++) {
        const t = Date.now();
        try {
          // Headless Chromium sometimes paces a page at 30 Hz for a while: such a run is not comparable with a
          // 60 Hz recording, so it is repeated (at most twice).
          let r = await runOne(browser, base, id, repeat ? k : null);
          for (let retry = 0; retry < 2 && r.frameMs != null && r.frameMs > 25; retry++) {
            console.log(id, 'frame pacing', r.frameMs.toFixed(1), 'ms — rerun');
            r = await runOne(browser, base, id, repeat ? k : null);
          }
          console.log(id, repeat ? `#${k}` : '', (Date.now() - t) + 'ms', 'frames', r.frames, 'phase', r.phase, '/', r.wanted, 'frame', r.frameMs?.toFixed(1), r.origin == null ? 'NO INPUT SEEN' : '');
        } catch (e) {
          console.error(id, 'FAILED', e.message);
        }
      }
    }
  } finally {
    await browser.close();
    server.close();
  }
}

if (process.argv[1] && fileURLToPath(import.meta.url) === path.resolve(process.argv[1])) {
  main().catch((e) => {
    console.error(e);
    process.exit(1);
  });
}
