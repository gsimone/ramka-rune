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
// The port's page has ramka.dev's layout (demo/src/landing.rs), so the steps' coordinates are used as recorded;
// `setup.scroll_page` scrolls the port's page and `open` scrolls like Playwright's scrollIntoViewIfNeeded. The
// header's `geometry` reports the page scroll and tile rects at the start against the recording's.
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
      // Cross-origin isolated: the page's clocks (performance.now, event.timeStamp, rAF times) resolve 5 µs
      // instead of 100 µs, so an input 0.1 ms from a vsync lands on the same side of it every run.
      res.writeHead(200, { 'content-type': MIME[path.extname(f)] ?? 'application/octet-stream', 'cache-control': 'no-store', 'cross-origin-opener-policy': 'same-origin', 'cross-origin-embedder-policy': 'require-corp' });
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

/** Scroll the port's page instantly to `y` (`ramka_scroll_page`) and wait until the probe shows it. */
export async function scrollPort(page, y) {
  await page.evaluate(async (y) => (await import('/app.js')).ramka_scroll_page(y), y);
  for (let n = 0; n < 50; n++) {
    await sleep(20);
    const p = await probe(page);
    if (p && p.page_scroll && Math.abs(p.page_scroll[0] - Math.min(y, p.page_scroll[1])) < 0.01) return p;
  }
  return probe(page);
}

/**
 * Playwright's `scrollIntoViewIfNeeded` (CDP `DOM.scrollIntoViewIfNeeded`, Blink `ScrollAlignment::CenterIfNeeded`):
 * a visible tile stays, a hidden one is centred, a partly visible one is scrolled to the nearest edge; Chrome keeps
 * the document scroll in whole CSS px.
 */
export function scrollIntoViewTarget(r, scroll, vh) {
  const top = r[1];
  const bottom = r[1] + r[3];
  if (top >= 0 && bottom <= vh) return null;
  let d;
  if (bottom <= 0 || top >= vh) d = top + r[3] / 2 - vh / 2;
  else d = top < 0 ? top : bottom - vh;
  return Math.max(0, Math.round(scroll + d));
}

async function openTile(page, cdp, i, touch) {
  let p = await probe(page);
  const y = scrollIntoViewTarget(p.triggers[i], p.page_scroll[0], p.viewport[1]);
  if (y != null) p = await scrollPort(page, y);
  await sleep(300);
  p = await probe(page);
  const r = p.triggers[i];
  const x = r[0] + r[2] / 2;
  const yc = r[1] + r[3] / 2;
  if (touch) {
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y: yc, id: 1 }] });
    await sleep(40);
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
  } else {
    await cdp.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y: yc, button: 'none', pointerType: 'mouse' });
    await cdp.send('Input.dispatchMouseEvent', { type: 'mousePressed', x, y: yc, button: 'left', buttons: 1, clickCount: 1, pointerType: 'mouse' });
    await sleep(40);
    await cdp.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y: yc, button: 'left', buttons: 0, clickCount: 1, pointerType: 'mouse' });
  }
  await sleep(600);
}

/** Page scroll and tile rects of the port against the recording's (`pre.scroll_y`, `pre.triggers`). */
export function geometryCheck(rec, p) {
  let tmax = 0;
  for (const [i, l] of (rec.pre?.triggers ?? []).entries()) {
    const q = p.triggers?.[i];
    if (l && q) for (let k = 0; k < 4; k++) tmax = Math.max(tmax, Math.abs(l[k] - q[k]));
  }
  return { live_scroll: rec.pre?.scroll_y ?? null, port_scroll: p.page_scroll?.[0] ?? null, trigger_max_px: Math.round(tmax * 1000) / 1000 };
}

async function runOne(browser, base, id, rep = null) {
  const rec = JSON.parse(fs.readFileSync(path.join(REC_DIR, id + '.json'), 'utf8'));
  const sc = { ...rec.scenario };
  if (opt('dpr')) sc.dpr = Number(opt('dpr'));
  const ctx = await contextFor(browser, sc);
  const page = await ctx.newPage();
  const logs = [];
  const debug = [];
  page.on('console', (m) => {
    if (m.type() === 'error') logs.push(m.text());
    else if (process.env.RAMKA_DEBUG) debug.push(m.text());
  });
  if (process.env.RAMKA_DEBUG) await page.addInitScript(() => { window.__ramkaDebug = false; });
  const cdp = await ctx.newCDPSession(page);
  let p = await bootPort(page, base);
  await sleep(1500); // image uploads
  const touch = sc.input === 'touch';
  for (const s of sc.setup || []) {
    if ('open' in s) await openTile(page, cdp, s.open, touch);
    else if ('scroll_page' in s) p = await scrollPort(page, s.scroll_page);
    else if ('wait' in s) p = await waitPortSettled(page);
    else if ('wait_ms' in s) await sleep(s.wait_ms);
    else if ('key' in s) await page.keyboard.press(s.key);
    else if ('hover' in s) await page.mouse.move(s.hover[0], s.hover[1]);
  }
  p = await waitPortSettled(page);
  if (!touch) await page.mouse.move(sc.park_mouse?.[0] ?? 2, sc.park_mouse?.[1] ?? 2).catch(() => {});
  await sleep(200);
  p = await probe(page);
  const steps = sc.steps_expanded;
  const geometry = geometryCheck(rec, p);

  // t = 0 at the recording's frame phase (record.mjs `phaseLock`): the same input → frame mapping as ramka.dev.
  const phase = flag('no-lock') ? null : recPhase(rec);
  const park = touch ? [1, 1] : [sc.park_mouse?.[0] ?? 2, sc.park_mouse?.[1] ?? 2];
  const lock = await phaseLock(page, cdp, phase, 250, park);
  const t0 = lock.t0;
  await page.evaluate(async () => {
    const m = await import('/app.js');
    if ('__ramkaDebug' in window) window.__ramkaDebug = true;
    m.ramka_trace_start();
    window.__ramkaSampler.start({});
  });
  const dispatch = makeDispatcher(page, cdp, lock.epochAt, { stampKeys: true });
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
  const header = { lane: 'web', id, dpr: sc.dpr, geometry, origin_perf: origin, phase_wanted: phase, clock: lock.map, phase: firstRaf == null ? null : Math.round((firstRaf - origin) * 100) / 100, events: events.filter((e) => INPUT.test(e.type)).map((e) => ({ ...e, t: origin == null ? e.t : Math.round((e.t - origin) * 100) / 100 })), console_errors: logs.slice(0, 5) };
  fs.mkdirSync(RUN_DIR, { recursive: true });
  if (process.env.RAMKA_DEBUG) fs.writeFileSync(path.join(RUN_DIR, id + '.web.debug.log'), `origin_perf ${origin}\n` + debug.join('\n') + '\n');
  fs.writeFileSync(path.join(RUN_DIR, id + (rep == null ? '.web.jsonl' : `.web.r${rep}.jsonl`)), [JSON.stringify(header), ...frames.map((f) => JSON.stringify(f))].join('\n') + '\n');
  const gaps = rafs.filter((t) => t != null).sort((a, b) => a - b).map((t, i, a) => (i ? t - a[i - 1] : null)).filter((d) => d != null).sort((a, b) => a - b);
  const frameMs = gaps.length ? gaps[gaps.length >> 1] : null;
  // Frames headless Chromium dropped inside the scenario (page rAF and the port's own frames): a gap over 1.5
  // frames between t = −50 ms and the end. Such a run is not the input → frame mapping the recording had.
  const inWindow = (t) => origin != null && t >= origin - 50 && t <= origin + sc.duration_ms;
  const dropsOf = (ts) => {
    const s = ts.filter((t) => t != null && inWindow(t)).sort((a, b) => a - b);
    return s.slice(1).map((t, i) => t - s[i]).filter((d) => frameMs != null && d > 1.5 * frameMs).length;
  };
  const dropped = { page: dropsOf(rafs), port: dropsOf(frames.map((f) => f.raf)) };
  // Circular: a phase of 16.5 against a wanted 0.1 is the same input landing 0.3 ms before the other side of a vsync.
  const pd = header.phase == null || phase == null ? null : Math.abs(header.phase - phase);
  const phaseErr = pd == null ? null : Math.min(pd, Math.abs((frameMs ?? 1000 / 60) - pd));
  // CDP synthesized gestures start when Chrome runs them: no frame phase to lock.
  const synth = steps.some((st) => st.gesture || st.pinch);
  return { frames: frames.length, origin, phase: header.phase, wanted: phase, frameMs, dropped, phaseErr: synth ? null : phaseErr };
}

/** Why a run is not comparable (redone): 30 Hz pacing, dropped frames, or a frame phase off the recording's. */
function badRun(r) {
  if (r.origin == null) return 'no input seen';
  if (r.frameMs != null && r.frameMs > 25) return `frame pacing ${r.frameMs.toFixed(1)} ms`;
  if (r.dropped.page || r.dropped.port) return `dropped frames page ${r.dropped.page} port ${r.dropped.port}`;
  if (r.phaseErr != null && r.phaseErr > 0.5) return `phase ${r.phase} / ${r.wanted}`;
  return null;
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
    const stats = { runs: 0, redone: 0, reasons: {}, still_bad: [] };
    for (const id of ids) {
      for (const f of fs.existsSync(RUN_DIR) ? fs.readdirSync(RUN_DIR) : []) if (f.startsWith(id + '.web.r')) fs.rmSync(path.join(RUN_DIR, f));
      for (let k = 0; k < Math.max(1, repeat); k++) {
        const t = Date.now();
        try {
          // Headless Chromium sometimes paces a page at 30 Hz for a while or drops a frame: such a run is not
          // comparable with the 60 Hz recording, so it is redone (at most 4 times; counted in report/web-redo.json).
          let r = await runOne(browser, base, id, repeat ? k : null);
          stats.runs++;
          let why = badRun(r);
          for (let retry = 0; retry < 4 && why; retry++) {
            console.log(id, why, '— rerun');
            stats.redone++;
            stats.reasons[why.split(' ')[0]] = (stats.reasons[why.split(' ')[0]] ?? 0) + 1;
            r = await runOne(browser, base, id, repeat ? k : null);
            why = badRun(r);
          }
          if (why) stats.still_bad.push(`${id}#${k}: ${why}`);
          console.log(id, repeat ? `#${k}` : '', (Date.now() - t) + 'ms', 'frames', r.frames, 'phase', r.phase, '/', r.wanted, 'frame', r.frameMs?.toFixed(1), r.origin == null ? 'NO INPUT SEEN' : '');
        } catch (e) {
          console.error(id, 'FAILED', e.message);
        }
      }
    }
    console.log(`web runs ${stats.runs}, redone ${stats.redone} (${stats.runs ? ((100 * stats.redone) / stats.runs).toFixed(1) : 0} %)`, JSON.stringify(stats.reasons), stats.still_bad.length ? 'still bad: ' + stats.still_bad.join('; ') : '');
    fs.writeFileSync(path.join(HERE, 'report', 'web-redo.json'), JSON.stringify({ at: new Date().toISOString(), scenarios: ids.length, ...stats }, null, 1));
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
