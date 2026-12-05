#!/usr/bin/env node
// L-LIVE: Playwright (Chromium) recorder for https://ramka.dev (docs/PLAN.md §6.2 L-LIVE, §7.4).
//
//   node record.mjs --list                         list scenarios
//   node record.mjs --scenario GES-V1-swipe --dry  validate + expand a scenario, print the step plan
//   node record.mjs --scenario <id>[,<id>…]        record scenario(s) → recordings/<id>.json + .jsonl
//   node record.mjs --all [--filter <prefix>]      record every scenario (optionally filtered)
//   node record.mjs --fit                          fit parameters from recordings → recordings/fit.json
//   options: --headed, --url <base>, --repeat <n>, --screencast (CDP screencast JPEGs in recordings/<id>/)
//
// Scenario format: PLAN §7.4 plus the extensions documented in tools/live/README.md.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { performance } from 'node:perf_hooks';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const SCEN_DIR = path.join(HERE, 'scenarios');
const REC_DIR = path.join(HERE, 'recordings');

// ---------------------------------------------------------------------------------------------
// CLI
const argv = process.argv.slice(2);
const flag = (n) => argv.includes('--' + n);
const opt = (n, d) => {
  const i = argv.indexOf('--' + n);
  return i >= 0 && i + 1 < argv.length ? argv[i + 1] : d;
};

function loadScenarios() {
  const out = new Map();
  for (const f of fs.readdirSync(SCEN_DIR).sort()) {
    if (!f.endsWith('.json')) continue;
    const raw = JSON.parse(fs.readFileSync(path.join(SCEN_DIR, f), 'utf8'));
    for (const s of Array.isArray(raw) ? raw : [raw]) {
      if (out.has(s.id)) throw new Error('duplicate scenario id ' + s.id + ' in ' + f);
      out.set(s.id, { ...s, file: f });
    }
  }
  return out;
}

// ---------------------------------------------------------------------------------------------
// Scenario expansion: macro steps → primitive timed steps.
const PRIMS = ['touch', 'mouse', 'wheel', 'key', 'gesture', 'pinch', 'mark', 'eval', 'hover', 'rate'];

function expand(sc) {
  const steps = [];
  for (const st of sc.steps || []) {
    const t = st.t ?? 0;
    if (st.swipe) {
      // Touch swipe: start at (x, y), move by (dx, dy) over ms in frame_ms increments with an
      // optional ease ("linear" | "decel" | "accel"), hold hold_ms, release.
      const s = st.swipe;
      const id = s.id ?? 1;
      const fm = s.frame_ms ?? 8;
      const n = Math.max(1, Math.round(s.ms / fm));
      const ease = (u) => (s.ease === 'decel' ? 1 - (1 - u) * (1 - u) : s.ease === 'accel' ? u * u : u);
      steps.push({ t, touch: { id, phase: 'start', x: s.x, y: s.y } });
      for (let i = 1; i <= n; i++) {
        const u = ease(i / n);
        steps.push({ t: t + i * fm, touch: { id, phase: 'move', x: r2(s.x + s.dx * u), y: r2(s.y + (s.dy ?? 0) * u) } });
      }
      const tend = t + n * fm + (s.hold_ms ?? 0);
      if (s.hold_ms) steps.push({ t: tend, touch: { id, phase: 'move', x: r2(s.x + s.dx), y: r2(s.y + (s.dy ?? 0)) } });
      if (!s.no_release) steps.push({ t: tend + (s.release_ms ?? 0), touch: { id, phase: 'end', x: r2(s.x + s.dx), y: r2(s.y + (s.dy ?? 0)) } });
    } else if (st.wheel_seq) {
      // Wheel stream: total (dx, dy) split over n events every interval_ms; profile "flat" or
      // "decay" (geometric ratio, trackpad-like momentum tail).
      const w = st.wheel_seq;
      const n = w.events;
      const ratio = w.ratio ?? 0.9;
      const weights = Array.from({ length: n }, (_, i) => (w.profile === 'decay' ? Math.pow(ratio, i) : 1));
      const sum = weights.reduce((a, b) => a + b, 0);
      for (let i = 0; i < n; i++) {
        steps.push({
          t: t + i * (w.interval_ms ?? 16),
          wheel: { x: w.x, y: w.y, dx: r2(((w.dx ?? 0) * weights[i]) / sum), dy: r2(((w.dy ?? 0) * weights[i]) / sum), ctrl: !!w.ctrl, shift: !!w.shift },
        });
      }
    } else if (st.touch_path) {
      // Piecewise-linear touch path through waypoints [[t, x, y], …] (t relative to the step),
      // sampled every frame_ms; starts at the first waypoint, ends (lifts) at the last unless no_release.
      const s = st.touch_path;
      const id = s.id ?? 1;
      const fm = s.frame_ms ?? 8;
      const P = s.points;
      steps.push({ t: t + P[0][0], touch: { id, phase: 'start', x: P[0][1], y: P[0][2] } });
      for (let k = 1; k < P.length; k++) {
        const [ta, xa, ya] = P[k - 1];
        const [tb, xb, yb] = P[k];
        const n = Math.max(1, Math.round((tb - ta) / fm));
        for (let i = 1; i <= n; i++) {
          const u = i / n;
          steps.push({ t: t + ta + (tb - ta) * u, touch: { id, phase: 'move', x: r2(xa + (xb - xa) * u), y: r2(ya + (yb - ya) * u) } });
        }
      }
      const L = P[P.length - 1];
      if (!s.no_release) steps.push({ t: t + L[0] + (s.release_ms ?? 0), touch: { id, phase: 'end', x: L[1], y: L[2] } });
    } else if (st.tap) {
      const s = st.tap;
      steps.push({ t, touch: { id: s.id ?? 1, phase: 'start', x: s.x, y: s.y } });
      steps.push({ t: t + (s.ms ?? 40), touch: { id: s.id ?? 1, phase: 'end', x: s.x, y: s.y } });
    } else if (st.click) {
      const s = st.click;
      steps.push({ t, mouse: { phase: 'move', x: s.x, y: s.y } });
      steps.push({ t: t + 1, mouse: { phase: 'down', x: s.x, y: s.y } });
      steps.push({ t: t + (s.ms ?? 60), mouse: { phase: 'up', x: s.x, y: s.y } });
    } else if (st.key_repeat) {
      const k = st.key_repeat;
      for (let i = 0; i < k.count; i++) steps.push({ t: t + i * k.interval_ms, key: { key: k.key, phase: 'down', repeat: i > 0 } });
      steps.push({ t: t + (k.count - 1) * k.interval_ms + 30, key: { key: k.key, phase: 'up' } });
    } else {
      if (!PRIMS.some((p) => p in st)) throw new Error(sc.id + ': unknown step ' + JSON.stringify(st));
      steps.push({ ...st, t });
    }
  }
  steps.sort((a, b) => a.t - b.t);
  return steps;
}
const r2 = (v) => Math.round(v * 100) / 100;

function validate(sc) {
  const errs = [];
  if (!sc.id) errs.push('missing id');
  if (!Array.isArray(sc.viewport) || sc.viewport.length !== 2) errs.push('viewport must be [w, h]');
  if (!['touch', 'mouse'].includes(sc.input)) errs.push('input must be touch|mouse');
  if (typeof sc.duration_ms !== 'number') errs.push('duration_ms required');
  for (const s of sc.setup || []) {
    const k = Object.keys(s)[0];
    if (!['open', 'wait', 'wait_ms', 'key', 'eval', 'scroll_page', 'hover', 'goto', 'click_sel', 'reload'].includes(k)) errs.push('unknown setup ' + k);
  }
  return errs;
}

// ---------------------------------------------------------------------------------------------
// Recording
async function launch() {
  const { chromium } = await import('playwright');
  return chromium.launch({ channel: 'chromium', headless: !flag('headed') });
}

async function contextFor(browser, sc) {
  const { devices } = await import('playwright');
  const base = sc.device ? { ...devices[sc.device] } : {};
  const ctx = await browser.newContext({
    ...base,
    viewport: { width: sc.viewport[0], height: sc.viewport[1] },
    deviceScaleFactor: sc.dpr ?? base.deviceScaleFactor ?? 2,
    hasTouch: sc.input === 'touch' || !!base.hasTouch,
    isMobile: sc.mobile ?? base.isMobile ?? false,
    colorScheme: sc.color_scheme ?? 'light',
    reducedMotion: sc.reduced_motion ? 'reduce' : 'no-preference',
  });
  if (sc.clear_storage !== false) await ctx.addInitScript(() => { try { localStorage.clear(); } catch {} });
  await ctx.addInitScript(fs.readFileSync(path.join(HERE, process.env.SAMPLER ?? 'sampler.js'), 'utf8'));
  return ctx;
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function waitSettled(page, maxMs = 4000) {
  const t0 = Date.now();
  let stable = 0;
  let last = null;
  while (Date.now() - t0 < maxMs) {
    const s = await page.evaluate(() => {
      const h = document.documentElement;
      const busy = document.getAnimations().some((a) => a.playState === 'running');
      const sl = document.querySelector('[data-ramka-slides]');
      return JSON.stringify([h.getAttribute('data-ramka-view-transition'), busy, sl ? sl.scrollLeft : null, window.scrollY]);
    });
    stable = s === last && !JSON.parse(s)[0] && !JSON.parse(s)[1] ? stable + 1 : 0;
    last = s;
    if (stable >= 5) return;
    await sleep(50);
  }
}

async function runSetup(page, cdp, sc) {
  const baseUrl = opt('url', 'https://ramka.dev');
  await page.goto(baseUrl + (sc.path ?? '/'), { waitUntil: 'networkidle' });
  await page.evaluate(() => document.fonts && document.fonts.ready);
  for (const s of sc.setup || []) {
    if ('open' in s) {
      const trig = page.locator('[data-ramka-trigger]').nth(s.open);
      await trig.scrollIntoViewIfNeeded();
      await sleep(200);
      if (sc.input === 'touch') await trig.tap();
      else await trig.click();
    } else if ('wait' in s) {
      if (s.wait === 'settled') await waitSettled(page);
      else await page.waitForSelector(s.wait);
    } else if ('wait_ms' in s) {
      await sleep(s.wait_ms);
    } else if ('key' in s) {
      await page.keyboard.press(s.key);
    } else if ('eval' in s) {
      await page.evaluate(s.eval);
    } else if ('scroll_page' in s) {
      await page.evaluate((y) => window.scrollTo(0, y), s.scroll_page);
    } else if ('hover' in s) {
      await page.mouse.move(s.hover[0], s.hover[1]);
    } else if ('click_sel' in s) {
      await page.click(s.click_sel);
    } else if ('goto' in s) {
      await page.goto(baseUrl + s.goto, { waitUntil: 'networkidle' });
    }
  }
  await page.mouse.move(sc.park_mouse?.[0] ?? 2, sc.park_mouse?.[1] ?? 2).catch(() => {});
}

// Touch/mouse/wheel commands are pipelined (not awaited one by one): ramka's non-passive touch
// listeners make Chromium ack each touchmove only after the next rAF-aligned dispatch, which would
// otherwise stretch the scenario timing. Every command carries the planned timestamp so Chromium's
// velocity tracker and event.timeStamp see the scenario's clock, not the CDP round-trip.
// Playwright's US layout entries for the keys the scenarios press (code, key, Windows key code, text).
const KEY_DESC = {
  Escape: { code: 'Escape', key: 'Escape', vk: 27 },
  Enter: { code: 'Enter', key: 'Enter', vk: 13, text: '\r' },
  Tab: { code: 'Tab', key: 'Tab', vk: 9 },
  ArrowRight: { code: 'ArrowRight', key: 'ArrowRight', vk: 39 },
  ArrowLeft: { code: 'ArrowLeft', key: 'ArrowLeft', vk: 37 },
  ArrowUp: { code: 'ArrowUp', key: 'ArrowUp', vk: 38 },
  ArrowDown: { code: 'ArrowDown', key: 'ArrowDown', vk: 40 },
  ' ': { code: 'Space', key: ' ', vk: 32, text: ' ' },
  '+': { code: 'Equal', key: '+', vk: 187, text: '+' },
  '=': { code: 'Equal', key: '=', vk: 187, text: '=' },
  '-': { code: 'Minus', key: '-', vk: 189, text: '-' },
  Shift: { code: 'ShiftLeft', key: 'Shift', vk: 16, location: 1 },
};
const MOD_BIT = { Shift: 8, Control: 2, Alt: 1, Meta: 4 };
const heldMods = new Set();

/**
 * Playwright's `keyboard.press/down/up` as CDP key events stamped with the scenario time (`ts`, CDP seconds): the
 * page's `event.timeStamp` is the planned time, not the arrival (which lags 1–3 ms and varies between runs), so
 * the key's place in the frame is the recording's every run (the headless lane uses the step time too).
 */
async function stampedKey(cdp, k, ts) {
  const parts = k.key === '+' ? ['+'] : k.key.split('+');
  const main = parts.pop();
  const mods = () => [...heldMods].reduce((m, x) => m | (MOD_BIT[x] ?? 0), 0);
  const down = async (name, autoRepeat = false) => {
    const d = KEY_DESC[name];
    if (!d) throw new Error('stampedKey: no key description for ' + name);
    if (MOD_BIT[name]) heldMods.add(name);
    await cdp.send('Input.dispatchKeyEvent', { type: d.text ? 'keyDown' : 'rawKeyDown', modifiers: mods(), windowsVirtualKeyCode: d.vk, code: d.code, key: d.key, text: d.text, unmodifiedText: d.text, autoRepeat, location: d.location ?? 0, timestamp: ts });
  };
  const up = async (name) => {
    const d = KEY_DESC[name];
    if (MOD_BIT[name]) heldMods.delete(name);
    await cdp.send('Input.dispatchKeyEvent', { type: 'keyUp', modifiers: mods(), windowsVirtualKeyCode: d.vk, code: d.code, key: d.key, location: d.location ?? 0, timestamp: ts });
  };
  if (k.phase === 'press') {
    for (const m of parts) await down(m);
    await down(main);
    await up(main);
    for (const m of parts.reverse()) await up(m);
  } else if (k.phase === 'down') await down(main, !!k.repeat);
  else await up(main);
}

function makeDispatcher(page, cdp, epochAt, { stampKeys = false } = {}) {
  heldMods.clear();
  const touches = new Map();
  const inflight = [];
  const send = (method, params, st) => {
    const p = cdp.send(method, { ...params, timestamp: epochAt(st.t) }).catch((e) => console.error(method, e.message));
    inflight.push(p);
    return p;
  };
  const mouse = { x: 0, y: 0, buttons: 0 };
  const touchPoints = () => [...touches.entries()].map(([id, p]) => ({ id, x: p.x, y: p.y, radiusX: 1, radiusY: 1, force: 1 }));
  async function dispatch(st) {
    if (st.touch) {
      const { id, phase, x, y } = st.touch;
      if (phase === 'start') {
        touches.set(id, { x, y });
        send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: touchPoints() }, st);
      } else if (phase === 'move') {
        touches.set(id, { x, y });
        send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: touchPoints() }, st);
      } else if (phase === 'end' || phase === 'cancel') {
        touches.delete(id);
        send('Input.dispatchTouchEvent', { type: phase === 'end' ? 'touchEnd' : 'touchCancel', touchPoints: touchPoints() }, st);
      }
    } else if (st.mouse) {
      const m = st.mouse;
      mouse.x = m.x ?? mouse.x;
      mouse.y = m.y ?? mouse.y;
      const type = m.phase === 'down' ? 'mousePressed' : m.phase === 'up' ? 'mouseReleased' : 'mouseMoved';
      if (m.phase === 'down') mouse.buttons = 1;
      if (m.phase === 'up') mouse.buttons = 0;
      send('Input.dispatchMouseEvent', {
        type, x: mouse.x, y: mouse.y, button: m.phase === 'move' ? (mouse.buttons ? 'left' : 'none') : 'left',
        buttons: mouse.buttons, clickCount: m.click_count ?? 1, pointerType: 'mouse',
      }, st);
    } else if (st.wheel) {
      const w = st.wheel;
      send('Input.dispatchMouseEvent', {
        type: 'mouseWheel', x: w.x, y: w.y, deltaX: w.dx ?? 0, deltaY: w.dy ?? 0,
        modifiers: (w.ctrl ? 2 : 0) | (w.shift ? 8 : 0) | (w.meta ? 4 : 0), pointerType: 'mouse',
      }, st);
    } else if (st.key && stampKeys) {
      await stampedKey(cdp, st.key, epochAt(st.t));
    } else if (st.key) {
      const k = st.key;
      if (k.phase === 'press') await page.keyboard.press(k.key);
      else if (k.phase === 'down' && k.repeat) {
        await cdp.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', key: k.key, code: k.key, windowsVirtualKeyCode: VK[k.key] ?? 0, autoRepeat: true });
      } else if (k.phase === 'down') await page.keyboard.down(k.key);
      else await page.keyboard.up(k.key);
    } else if (st.gesture) {
      const g = st.gesture;
      // Fire-and-forget: synthesizeScrollGesture resolves only when the gesture finished.
      cdp.send('Input.synthesizeScrollGesture', {
        x: g.x, y: g.y, xDistance: g.x_distance ?? 0, yDistance: g.y_distance ?? 0, speed: g.speed ?? 800,
        gestureSourceType: g.source ?? 'touch', preventFling: g.prevent_fling ?? false, repeatCount: 0,
      }).catch((e) => console.error('gesture', e.message));
    } else if (st.pinch) {
      const g = st.pinch;
      cdp.send('Input.synthesizePinchGesture', { x: g.x, y: g.y, scaleFactor: g.scale, relativeSpeed: g.speed ?? 800, gestureSourceType: g.source ?? 'touch' })
        .catch((e) => console.error('pinch', e.message));
    } else if (st.hover) {
      send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: st.hover[0], y: st.hover[1], button: 'none', buttons: 0, pointerType: 'mouse' }, st);
    } else if (st.rate != null) {
      await cdp.send('Animation.setPlaybackRate', { playbackRate: st.rate });
    } else if (st.eval) {
      await page.evaluate(st.eval);
    } else if (st.mark) {
      await page.evaluate((l) => window.__ramkaSampler.mark(l), st.mark);
    }
  }
  dispatch.flush = () => Promise.all(inflight);
  return dispatch;
}
// ---------------------------------------------------------------------------------------------
// Frame-phase lock. Chrome processes CDP input at the next frame boundary after it arrives, so where the
// first input falls inside the 16.7 ms vsync interval decides which frame every reaction lands on (a whole
// frame of run-to-run noise when inputs are sent at an arbitrary wall-clock time). The recorder and the web
// runner therefore place t = 0 at a fixed offset before a frame of the page's own frame clock: the phase of
// the reference recording (`recPhase`), so each run sees the same input → frame mapping.

/** Phase of the recording's frame clock: the first rAF time ≥ the first input (ms, 0 … one frame). */
export function recPhase(rec) {
  const fr = (rec.frames || []).filter((f) => f.raf != null).map((f) => f.raf).sort((a, b) => a - b);
  const first = fr.find((t) => t >= 0);
  return first == null ? null : first;
}

/** Page rAF times (page `performance.now()`), and the frame period / last frame fitted to them. */
async function frameClock(page, n = 40) {
  const ts = await page.evaluate((n) => new Promise((res) => {
    const out = [];
    const f = (t) => {
      out.push(t);
      if (out.length < n) requestAnimationFrame(f);
      else res(out);
    };
    requestAnimationFrame(f);
  }), n);
  const d = ts.slice(1).map((t, i) => t - ts[i]).sort((a, b) => a - b);
  const period = d[d.length >> 1];
  // Least-squares line through (k, t) on the frames that follow the median period (skips dropped frames).
  const last = ts[ts.length - 1];
  const ks = ts.map((t) => Math.round((t - last) / period));
  const mk = ks.reduce((a, b) => a + b, 0) / ks.length;
  const mt = ts.reduce((a, b) => a + b, 0) / ts.length;
  let num = 0;
  let den = 0;
  for (let i = 0; i < ts.length; i++) {
    num += (ks[i] - mk) * (ts[i] - mt);
    den += (ks[i] - mk) * (ks[i] - mk);
  }
  const p = den ? num / den : period;
  return { period: p, last: mt - mk * p, n: ts.length };
}

/**
 * Clock map between this process and the page, measured per scenario (not through the epoch clocks: over a
 * long run `performance.timeOrigin` of node and the CDP timestamp conversion drift apart by tens of ms, which
 * put the stamped input time 40 ms away from its arrival late in a 25-minute web run).
 * - `off`: page `performance.now()` − node `performance.now()` (min-RTT bracketed evaluate);
 * - `C`: CDP epoch timestamp (ms) − the `event.timeStamp` the page sees for it (one calibration mouse move).
 */
async function clockMap(page, cdp, at = [1, 1]) {
  let best = null;
  for (let i = 0; i < 15; i++) {
    const a = performance.now();
    const pp = await page.evaluate(() => performance.now());
    const b = performance.now();
    if (!best || b - a < best.rtt) best = { rtt: b - a, off: pp - (a + b) / 2 };
  }
  await page.evaluate(() => {
    window.__clockCalib = null;
    addEventListener('mousemove', (e) => { window.__clockCalib = e.timeStamp; }, { once: true, capture: true });
  });
  const X = Date.now();
  await cdp.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: at[0], y: at[1], button: 'none', buttons: 0, pointerType: 'mouse', timestamp: X / 1000 });
  let stamp = null;
  for (let i = 0; i < 50 && stamp == null; i++) {
    stamp = await page.evaluate(() => window.__clockCalib);
    if (stamp == null) await sleep(10);
  }
  const C = stamp == null ? await page.evaluate(() => performance.timeOrigin) : X - stamp;
  return { off: best.off, rtt: best.rtt, C, calibrated: stamp != null };
}

/**
 * The scenario's t = 0 (node `performance.now()`, ≥ now + leadMs) and the CDP timestamp of any scenario time:
 * the stamps the page sees equal the page time each command is sent at. With `phase` the page's frames fall at
 * t0 + phase + k·period (the reference recording's input → frame mapping).
 */
export async function phaseLock(page, cdp, phase, leadMs = 150, at = [1, 1]) {
  const map = await clockMap(page, cdp, at);
  let t0 = performance.now() + leadMs;
  let period = null;
  if (phase != null) {
    const clock = await frameClock(page);
    period = clock.period;
    const lastNode = clock.last - map.off;
    const want = performance.now() + leadMs;
    const k = Math.ceil((want + phase - lastNode) / clock.period);
    t0 = lastNode + k * clock.period - phase;
  }
  return { t0, period, map, epochAt: (t) => (t0 + map.off + t + map.C) / 1000 };
}

const VK = { ArrowRight: 39, ArrowLeft: 37, ArrowUp: 38, ArrowDown: 40, Enter: 13, ' ': 32, Escape: 27, Tab: 9, '+': 187, '-': 189 };

async function siteMeta(page) {
  return page.evaluate(() => {
    const scripts = Array.from(document.scripts).map((s) => s.src).filter(Boolean);
    const build = scripts.map((s) => (s.match(/_next\/static\/([^/]+)\/_/) || [])[1]).find(Boolean) || null;
    const chunk = scripts.find((s) => /\/_next\/static\/chunks\//.test(s)) || null;
    return { build_id: build, sample_chunk: chunk, element_count: document.getElementsByTagName('*').length, ua: navigator.userAgent };
  });
}

async function record(browser, sc, rep, lockPhase = null) {
  const ctx = await contextFor(browser, sc);
  const page = await ctx.newPage();
  const cdp = await ctx.newCDPSession(page);
  await cdp.send('Animation.enable').catch(() => {});
  const resp = [];
  page.on('response', (r) => { if (r.url().replace(/\/$/, '') === opt('url', 'https://ramka.dev')) resp.push({ status: r.status(), headers: r.headers() }); });
  await runSetup(page, cdp, sc);
  if (sc.settle_before !== false) await waitSettled(page);
  const pre = await page.evaluate(() => ({ ...window.__ramkaSampler.snapshot(), triggers: window.__ramkaSampler.triggers() }));
  const geometry = await page.evaluate(() => window.__ramkaSampler.geometry());
  const meta = await siteMeta(page);
  const frames = [];
  if (flag('screencast')) {
    const dir = path.join(REC_DIR, sc.id);
    fs.mkdirSync(dir, { recursive: true });
    cdp.on('Page.screencastFrame', async (f) => {
      frames.push(f.metadata.timestamp);
      fs.writeFileSync(path.join(dir, String(frames.length).padStart(5, '0') + '.jpg'), Buffer.from(f.data, 'base64'));
      cdp.send('Page.screencastFrameAck', { sessionId: f.sessionId }).catch(() => {});
    });
    await cdp.send('Page.startScreencast', { format: 'jpeg', quality: 70, everyNthFrame: 1 });
  }
  const steps = expand(sc);
  // The clock calibration's mouse move happens before the sampler starts (it is not the first input).
  const park = sc.park_mouse ?? [2, 2];
  const lock = await phaseLock(page, cdp, lockPhase, Math.max(200, sc.lead_ms ?? 100), park);
  const startPerf = await page.evaluate((o) => window.__ramkaSampler.start(o), { animations: !!sc.animations });
  const t0 = lock.t0;
  const dispatch = makeDispatcher(page, cdp, lock.epochAt);
  const sent = [];
  for (const st of steps) {
    while (performance.now() - t0 < st.t) {
      if (st.t - (performance.now() - t0) > 3) await sleep(1);
    }
    const ts = performance.now() - t0;
    await dispatch(st);
    sent.push({ t_plan: st.t, t_sent: Math.round(ts * 100) / 100, t_ret: Math.round((performance.now() - t0) * 100) / 100 });
  }
  await dispatch.flush();
  const tail = Math.max(0, sc.duration_ms - (performance.now() - t0));
  await sleep(tail);
  if (flag('screencast')) await cdp.send('Page.stopScreencast').catch(() => {});
  const rec = await page.evaluate(() => window.__ramkaSampler.stop());
  const post = await page.evaluate(() => window.__ramkaSampler.snapshot());
  await cdp.send('Animation.setPlaybackRate', { playbackRate: 1 }).catch(() => {});
  await ctx.close();
  // t = 0 at the first input event the page saw (PLAN §7.4 step 4); fall back to the sampler start.
  const INPUT = /^(touch|pointer|wheel|key|click|mouse)/;
  const firstInput = rec.events.find((e) => INPUT.test(e.type));
  const firstMark = rec.events.find((e) => e.type === 'mark');
  const origin = firstInput ? firstInput.t : firstMark ? firstMark.t : startPerf;
  return {
    id: sc.id,
    rep,
    recorded_at: new Date().toISOString(),
    browser: { name: 'chromium', version: browser.version(), headless: !flag('headed') },
    site: { url: opt('url', 'https://ramka.dev') + (sc.path ?? '/'), ...meta, response: resp[0] ?? null },
    scenario: { ...sc, steps_expanded: steps },
    origin_perf: origin,
    pre,
    geometry,
    post,
    sent,
    frames: rec.frames.map((f) => ({ ...f, t: r2(f.t - origin), raf: r2(f.raf - origin) })),
    events: rec.events.map((e) => ({ ...e, t: r2(e.t - origin) })),
    keyframes: rec.keyframes.map((k) => ({ ...k, t: r2(k.t - origin) })),
    screencast_frames: frames.length,
  };
}

// ---------------------------------------------------------------------------------------------
// Fitting (GES-V*, UI-790): reads recordings/*.json, writes recordings/fit.json.
//
// Models are Chromium's own (cc/, Chromium main ≈ Chrome 159, see docs/LIVE-MEASUREMENTS.md) and are
// checked against the recordings; each fit reports RMS / max error in px over the sampled frames.
const bez = (x1, y1, x2, y2) => (x) => {
  if (x <= 0) return 0;
  if (x >= 1) return 1;
  const B = (t, p1, p2) => ((1 - 3 * p2 + 3 * p1) * t + (3 * p2 - 6 * p1)) * t * t + 3 * p1 * t;
  let lo = 0, hi = 1, t = x;
  for (let i = 0; i < 80; i++) {
    const cx = B(t, x1, x2);
    if (Math.abs(cx - x) < 1e-10) break;
    if (cx < x) lo = t; else hi = t;
    t = (lo + hi) / 2;
  }
  return B(t, y1, y2);
};
const EASE_IN_OUT = bez(0.42, 0, 0.58, 1);
const PROGRAMMATIC = bez(0.4, 0, 0, 1);
const EASE = bez(0.25, 0.1, 0.25, 1);
const ROOT_FADE = bez(0.16, 1, 0.3, 1);
const r1 = (v) => (v == null ? v : Math.round(v * 10) / 10);

// cc/animation/scroll_offset_animation_curve.cc, DurationBehavior::kInverseDelta (frames → ms).
const inverseDeltaMs = (d) => (Math.min(Math.max(14 - Math.abs(d) / 60, 6), 12) / 60) * 1000;
// kDeltaBased (programmatic): min(√|Δ|, max_ms/1000·60)/60 s.
const deltaBasedMs = (d, maxMs) => (Math.min(Math.sqrt(Math.abs(d)), (maxMs / 1000) * 60) / 60) * 1000;

// cc/input/snap_fling_curve.cc (non-Android): ratio 0.92, 16 ms frames, 5 s cap, ends within 1 px.
const SNAP_RATIO = 0.92;
function snapFlingCurve(distance) {
  const D = Math.abs(distance);
  const frames = Math.ceil(-Math.log(1 - D * (1 - 1 / SNAP_RATIO)) / Math.log(SNAP_RATIO));
  const first = (D * (1 - SNAP_RATIO)) / (1 - Math.pow(SNAP_RATIO, frames));
  const at = (tMs) => {
    if (tMs >= Math.min(frames * 16, 5000)) return D;
    const f = tMs / 16 + 1;
    return Math.min((first * (1 - Math.pow(SNAP_RATIO, f))) / (1 - SNAP_RATIO), D);
  };
  return { frames, first, duration_ms: frames * 16, at };
}

function errs(pts, f) {
  let se = 0, mx = 0;
  for (const [t, p] of pts) {
    const e = f(t) - p;
    se += e * e;
    mx = Math.max(mx, Math.abs(e));
  }
  return { rms: r2(Math.sqrt(se / Math.max(1, pts.length))), max: r2(mx) };
}

// Fit an ease curve p = p0 + Δ·E((t − t0)/T): free start t0 (within ±1 frame of the first moving
// frame) and duration T; also reports the error with T fixed to a model duration.
function fitEase(pts, p0, S, E, modelMs) {
  const D = S - p0;
  const tFirst = pts[0][0];
  let best = null;
  for (let t0 = tFirst - 34; t0 <= tFirst + 2; t0 += 0.5) {
    for (let T = 30; T <= 1600; T += 1) {
      const e = errs(pts, (t) => p0 + D * E((t - t0) / T));
      if (!best || e.rms < best.rms) best = { t0: r1(t0 - tFirst), T, ...e };
    }
  }
  let model = null;
  if (modelMs != null) {
    for (let t0 = tFirst - 34; t0 <= tFirst + 2; t0 += 0.5) {
      const e = errs(pts, (t) => p0 + D * E((t - t0) / modelMs));
      if (!model || e.rms < model.rms) model = { t0: r1(t0 - tFirst), T: r1(modelMs), ...e };
    }
  }
  return { delta: r2(D), free: best, model };
}

// Snap-fling fit: choose the prediction frame k (the first frame of the geometric tail) that best
// matches cc::SnapFlingCurve from p[k−1] to S; time base = frame k's timestamp.
function fitSnapFling(F, iFrom, S) {
  let best = null;
  for (let k = iFrom + 1; k < Math.min(F.length - 2, iFrom + 30); k++) {
    const p0 = F[k - 1].scroll_left;
    const D = S - p0;
    if (Math.abs(D) < 2) break;
    const c = snapFlingCurve(D);
    const tk = F[k].t;
    const pts = F.slice(k).filter((f) => f.t - tk <= c.duration_ms + 80).map((f) => [f.t, f.scroll_left]);
    const e = errs(pts, (t) => p0 + Math.sign(D) * c.at(t - tk));
    const cand = { k_after_release: k - iFrom, start_pos: p0, start_t: r1(tk), distance: r2(D), frames: c.frames, first_delta: r2(c.first), duration_ms: c.duration_ms, ...e };
    if (!best || e.rms < best.rms) best = cand;
  }
  // Free geometric ratio for comparison.
  if (best) {
    const k = iFrom + best.k_after_release;
    const p0 = F[k - 1].scroll_left, D = S - p0, tk = F[k].t;
    const pts = F.slice(k).map((f) => [f.t, f.scroll_left]);
    let fr = null;
    for (let rho = 0.8; rho <= 0.98; rho += 0.002) {
      const frames = Math.ceil(-Math.log(1 - Math.abs(D) * (1 - 1 / rho)) / Math.log(rho));
      if (!Number.isFinite(frames)) continue;
      const first = (Math.abs(D) * (1 - rho)) / (1 - Math.pow(rho, frames));
      const at = (t) => (t >= frames * 16 ? Math.abs(D) : Math.min((first * (1 - Math.pow(rho, t / 16 + 1))) / (1 - rho), Math.abs(D)));
      const e = errs(pts, (t) => p0 + Math.sign(D) * at(t - tk));
      if (!fr || e.rms < fr.rms) fr = { rho: Math.round(rho * 1000) / 1000, ...e };
    }
    best.free_ratio = fr;
  }
  return best;
}

// ui/events/gestures/fling_curve.cc (desktop touch fling): p(t) = α·e^(−γt) − β·t − α.
const FC_A = -5.70762e3, FC_B = 1.72e2, FC_G = 3.7;
function auraFlingOffset(v, ms) {
  const vmax = -FC_A * FC_G - FC_B;
  const v0 = Math.min(v, vmax);
  const pos = (t) => FC_A * Math.exp(-FC_G * t) - FC_B * t - FC_A;
  const t0 = -Math.log((v0 + FC_B) / (-FC_A * FC_G)) / FC_G;
  const tEnd = -Math.log(FC_B / (-FC_A * FC_G)) / FC_G;
  return pos(Math.min(t0 + ms / 1000, tEnd)) - pos(t0);
}
const nearestIdx = (snaps, p) => snaps.reduce((bi, s, i) => (Math.abs(p - s) < Math.abs(p - snaps[bi]) ? i : bi), 0);

function analyseTouchCarousel(rec, out) {
  const F = rec.frames, E = rec.events, snaps = rec.geometry?.snaps || [];
  const ts = E.find((e) => e.type === 'touchstart');
  const tend = [...E].reverse().find((e) => e.type === 'touchend');
  if (!ts || !tend) return;
  const x0 = ts.touches[0][1];
  const moves = E.filter((e) => e.type === 'touchmove' && e.touches?.length);
  const firstMove = moves[0];
  out.first_touchmove = firstMove ? { t: firstMove.t, finger_travel: r2(firstMove.touches[0][1] - x0) } : null;
  // Slop: steady-state offset between finger travel and scroll travel during the drag.
  const p0 = rec.pre.scroll_left;
  const offs = [];
  for (const f of F) {
    if (f.t <= ts.t || f.t >= tend.t) continue;
    const mv = moves.filter((m) => m.t < f.t - 1).pop();
    if (!mv || f.scroll_left === p0) continue;
    offs.push(r2(Math.abs(mv.touches[0][1] - x0) - Math.abs(f.scroll_left - p0)));
  }
  out.slop_offsets = offs.slice(0, 6).concat(offs.length > 6 ? ['…', ...offs.slice(-3)] : []);
  const win = moves.filter((m) => tend.t - m.t <= 100 && m.touches.length === 1);
  out.release_velocity_px_s = win.length > 1 ? Math.round(((win[win.length - 1].touches[0][1] - win[0].touches[0][1]) / (win[win.length - 1].t - win[0].t)) * -1000) : 0;
  const lastMove = moves[moves.length - 1];
  out.release_pos = lastMove ? r2(p0 + Math.max(0, Math.abs(lastMove.touches[0][1] - x0) - 15) * Math.sign(x0 - lastMove.touches[0][1] || 1)) : p0;
  const S = rec.post?.scroll_left;
  out.target_index = rec.post?.active_index;
  out.target_pos = S;
  out.nearest_to_release = nearestIdx(snaps, out.release_pos);
  const dir = Math.sign(out.release_pos - p0);
  const beyond = snaps.findIndex((sn) => (dir > 0 ? sn > out.release_pos + 0.5 : false));
  const behind = [...snaps].reverse().findIndex((sn) => (dir < 0 ? sn < out.release_pos - 0.5 : false));
  out.first_beyond_release = dir > 0 ? beyond : dir < 0 && behind >= 0 ? snaps.length - 1 - behind : null;
  const iRel = F.findIndex((f) => f.t >= tend.t);
  if (iRel < 1 || S == null) return;
  const post = F.slice(iRel);
  const lastMoving = post.reduce((a, f, i) => (i > 0 && f.scroll_left !== post[i - 1].scroll_left ? i : a), 0);
  out.settle_ms = r1(post[lastMoving].t - tend.t);
  out.scrollend_after_release_ms = (() => {
    const se = E.filter((e) => e.type === 'scrollend' && e.t > tend.t).pop();
    return se ? r1(se.t - tend.t) : null;
  })();
  // Fling detection: first post-release frame delta larger than the last drag frame delta ⇒ inertial.
  const relPos = F[iRel - 1].scroll_left;
  out.rendered_at_release = relPos;
  const flingish = Math.abs(S - relPos) > 1 && post.length > 3;
  if (!flingish) return;
  const pts = post.slice(0, lastMoving + 1).map((f) => [f.t, f.scroll_left]);
  out.fit_snap_fling = fitSnapFling(F, iRel - 1, S);
  const firstMovingPost = post.findIndex((f, i) => i > 0 && f.scroll_left !== post[i - 1].scroll_left);
  const p00 = post[Math.max(0, firstMovingPost - 1)].scroll_left;
  const pp = post.slice(Math.max(0, firstMovingPost), lastMoving + 1).map((f) => [f.t, f.scroll_left]);
  if (pp.length > 2) out.fit_ease_in_out = fitEase(pp, p00, S, EASE_IN_OUT, inverseDeltaMs(S - p00));
  if (out.fit_snap_fling && out.fit_snap_fling.distance && Math.abs(out.fit_snap_fling.distance) > 2) {
    const f = out.fit_snap_fling;
    const v = Math.abs(out.release_velocity_px_s);
    out.prediction = {
      release_to_curve_ms: r1(f.start_t - tend.t),
      travel_release_to_prediction: r2(Math.abs(f.start_pos - out.release_pos)),
      aura_fling_offset_2_frames: v > 0 ? r2(auraFlingOffset(v, 2 * 16.667)) : 0,
      aura_fling_offset_3_frames: v > 0 ? r2(auraFlingOffset(v, 3 * 16.667)) : 0,
      first_beyond_prediction_pos: (() => {
        const dirn = Math.sign(S - f.start_pos);
        const c = dirn > 0 ? snaps.findIndex((sn) => sn > f.start_pos + 0.5) : snaps.length - 1 - [...snaps].reverse().findIndex((sn) => sn < f.start_pos - 0.5);
        return c;
      })(),
    };
  }
  out.max_overshoot = r2(Math.max(0, ...pts.map(([, p]) => (S > relPos ? p - S : S - p))));
}

function analyseWheel(rec, out) {
  const F = rec.frames, E = rec.events, snaps = rec.geometry?.snaps || [];
  const wheels = E.filter((e) => e.type === 'wheel');
  out.wheel_events = wheels.length;
  out.wheel_dom_dx_sum = r2(wheels.reduce((a, w) => a + w.dx, 0));
  out.wheel_dom_dy_sum = r2(wheels.reduce((a, w) => a + w.dy, 0));
  out.wheel_mode = [...new Set(wheels.map((w) => w.mode))];
  const p0 = rec.pre.scroll_left;
  if (p0 == null) return;
  const S = rec.post?.scroll_left;
  out.target_index = rec.post?.active_index;
  out.target_pos = S;
  const lastW = wheels[wheels.length - 1];
  if (!lastW) return;
  const iAfter = F.findIndex((f) => f.t > lastW.t);
  // Extremum of travel (where the wheel input left the track) and the snap that follows.
  const seg = F.slice(Math.max(0, iAfter - 1));
  let iEx = 0;
  for (let i = 0; i < seg.length && seg[i].t < lastW.t + 70; i++) if (Math.abs(seg[i].scroll_left - p0) >= Math.abs(seg[iEx].scroll_left - p0)) iEx = i;
  const pEx = seg[iEx].scroll_left;
  out.travel_end_pos = pEx;
  out.input_travel = r2(pEx - p0);
  out.nearest_to_travel_end = nearestIdx(snaps, pEx);
  const se = E.filter((e) => e.type === 'scrollend').pop();
  out.scrollend_after_last_wheel_ms = se ? r1(se.t - lastW.t) : null;
  if (S != null && Math.abs(S - pEx) >= 1) {
    const tail = seg.slice(iEx + 1);
    const lastMoving = tail.reduce((a, f, i) => (i > 0 && f.scroll_left !== tail[i - 1].scroll_left ? i : a), 0);
    const pts = tail.slice(0, lastMoving + 1).map((f) => [f.t, f.scroll_left]);
    if (pts.length > 2) out.fit_snap_ease_in_out = fitEase(pts, pEx, S, EASE_IN_OUT, inverseDeltaMs(S - pEx));
  }
}

function analyseSmoothScroll(rec, out) {
  const F = rec.frames;
  const y0 = rec.pre.scroll_y, y1 = rec.post.scroll_y;
  const D = y1 - y0;
  out.delta = D;
  const i0 = F.findIndex((f) => f.t >= 0);
  const pts = F.slice(i0).filter((f) => f.scroll_y !== y1 || true).map((f) => [f.t, f.scroll_y]);
  let last = pts.length - 1;
  while (last > 1 && pts[last - 1][1] === y1) last--;
  const P = pts.slice(0, last + 1).filter(([, y]) => y !== y0 || false);
  const movingFrom = pts.findIndex(([, y]) => y !== y0);
  const pp = pts.slice(Math.max(0, movingFrom), last + 1);
  out.frames_moving = pp.length;
  out.duration_observed_ms = r1(pp[pp.length - 1][0] - pp[0][0]);
  out.fit_programmatic_04_0_0_1 = fitEase(pp, y0, y1, PROGRAMMATIC, deltaBasedMs(D, 1500));
  out.fit_ease_in_out_spec = fitEase(pp, y0, y1, EASE_IN_OUT, deltaBasedMs(D, 700));
  void P;
}

function transitions(rec) {
  return rec.keyframes.map((k) => ({
    t: k.t, target: k.pseudo || k.target, name: k.name, kind: k.kind,
    duration: k.timing?.duration, easing: k.timing?.easing, delay: k.timing?.delay,
    frames: k.keyframes?.length,
    from: k.keyframes?.[0] && Object.fromEntries(Object.entries(k.keyframes[0]).filter(([n]) => !['offset', 'computedOffset', 'composite', 'easing'].includes(n))),
    to: k.keyframes?.length && Object.fromEntries(Object.entries(k.keyframes[k.keyframes.length - 1]).filter(([n]) => !['offset', 'computedOffset', 'composite', 'easing'].includes(n))),
    kf_easing: k.keyframes?.[0]?.easing,
  }));
}

function timeline(rec, keys) {
  const out = [];
  let last = null;
  for (const f of rec.frames) {
    const v = keys.map((k) => (typeof k === 'function' ? k(f) : f[k]));
    const s = JSON.stringify(v);
    if (s !== last) out.push([f.t, ...v]);
    last = s;
  }
  return out;
}

function analyse(rec) {
  const F = rec.frames;
  const E = rec.events;
  const out = { id: rec.id, covers: rec.scenario.covers, kind: rec.scenario.kind ?? null };
  out.index_from = rec.pre?.active_index;
  out.index_to = rec.post?.active_index;
  out.pos_from = rec.pre?.scroll_left;
  out.pos_to = rec.post?.scroll_left;
  out.index_sequence = [];
  for (const f of F) if (f.active_index !== out.index_sequence[out.index_sequence.length - 1]) out.index_sequence.push(f.active_index);
  const dts = F.slice(1).map((f, i) => f.raf - F[i].raf).filter((d) => d > 0).sort((a, b) => a - b);
  out.frame_ms_median = dts.length ? r2(dts[Math.floor(dts.length / 2)]) : null;
  const id = rec.id;
  if (rec.scenario.input === 'touch' && /^(GES-V[134]|GES-15[25]|UI-619-strip)/.test(id)) analyseTouchCarousel(rec, out);
  else if (/^(GES-15[46]|UI-711|UI-619-wheel)/.test(id)) analyseWheel(rec, out);
  else if (/^STI-011/.test(id)) analyseSmoothScroll(rec, out);
  if (rec.scenario.animations) out.transitions = transitions(rec);
  out.events = E.filter((e) => !/^(pointermove|scroll|touchmove|wheel)$/.test(e.type)).map((e) => [e.t, e.type, e.target, e.key ?? e.related ?? e.label ?? undefined].filter((v) => v !== undefined));
  out.timeline = timeline(rec, ['present', 'open', 'transition_phase', 'active_index', 'focus', 'focus_visible', 'zoomed', 'pulling', 'pull_snapping', 'pull_dismissing', 'zoom_in_disabled',
    (f) => (f.zoom ? f.zoom[0] : null), (f) => (f.tooltip ? f.tooltip.text + ':' + f.tooltip.opacity : null), 'close_scale', (f) => (f.close_bg && f.close_bg !== 'none' ? f.close_bg.slice(16, 40) : null),
    'backdrop_opacity', 'content_opacity', 'close_opacity', 'caption_opacity', 'trigger_hidden', 'trigger_opacity', 'pull_progress', 'scroll_y', 'strip_track_x']).slice(0, 400);
  out.timeline_columns = ['t', 'present', 'open', 'transition_phase', 'active_index', 'focus', 'focus_visible', 'zoomed', 'pulling', 'pull_snapping', 'pull_dismissing', 'zoom_in_disabled', 'zoom', 'tooltip', 'close_scale', 'close_overlay', 'backdrop_opacity', 'content_opacity', 'close_opacity', 'caption_opacity', 'trigger_hidden', 'trigger_opacity', 'pull_progress', 'scroll_y', 'strip_track_x'];
  return out;
}

async function fitAll() {
  const files = fs.readdirSync(REC_DIR).filter((f) => f.endsWith('.json') && f !== 'fit.json').sort();
  const results = [];
  for (const f of files) {
    const r = JSON.parse(fs.readFileSync(path.join(REC_DIR, f), 'utf8'));
    try {
      results.push({ file: f, ...analyse(r) });
    } catch (e) {
      results.push({ file: f, id: r.id, error: String(e.stack || e) });
    }
  }
  fs.writeFileSync(path.join(REC_DIR, 'fit.json'), JSON.stringify(results, null, 1));
  for (const r of results) {
    const bits = [r.file.replace(/\.json$/, '').padEnd(36), 'idx', JSON.stringify(r.index_sequence)];
    if (r.first_touchmove) bits.push('1st-move@' + r.first_touchmove.finger_travel, 'slop', JSON.stringify(r.slop_offsets?.slice(-1)));
    if (r.release_velocity_px_s != null) bits.push('v', r.release_velocity_px_s, 'rel', r.release_pos, 'near', r.nearest_to_release, 'beyond', r.first_beyond_release, '→', r.target_index);
    if (r.prediction) bits.push('pred', JSON.stringify(r.prediction));
    if (r.fit_snap_fling) bits.push('snapfling', JSON.stringify({ k: r.fit_snap_fling.k_after_release, d: r.fit_snap_fling.distance, rms: r.fit_snap_fling.rms, max: r.fit_snap_fling.max, rho: r.fit_snap_fling.free_ratio?.rho }));
    if (r.fit_ease_in_out) bits.push('eio', JSON.stringify({ free: r.fit_ease_in_out.free, model: r.fit_ease_in_out.model }));
    if (r.fit_snap_ease_in_out) bits.push('wheelsnap', JSON.stringify({ d: r.fit_snap_ease_in_out.delta, free: r.fit_snap_ease_in_out.free, model: r.fit_snap_ease_in_out.model }));
    if (r.input_travel != null) bits.push('travel', r.input_travel, 'near', r.nearest_to_travel_end, '→', r.target_index);
    if (r.fit_programmatic_04_0_0_1) bits.push('prog', JSON.stringify({ d: r.delta, free: r.fit_programmatic_04_0_0_1.free, model: r.fit_programmatic_04_0_0_1.model, spec: r.fit_ease_in_out_spec.model }));
    if (r.error) bits.push('ERROR', r.error.split('\n')[0]);
    console.log(bits.join(' '));
  }
}

// ---------------------------------------------------------------------------------------------
async function main() {
  if (flag('fit')) return fitAll();
  const all = loadScenarios();
  if (flag('list')) {
    for (const [id, s] of all) console.log(id.padEnd(36), s.covers ? s.covers.join(',') : '', '-', s.description ?? '');
    return;
  }
  let ids = [];
  if (opt('scenario')) ids = opt('scenario').split(',');
  else if (flag('all')) ids = [...all.keys()].filter((id) => id.startsWith(opt('filter', '')));
  else {
    console.error('usage: node record.mjs --list | --scenario <id> [--dry] | --all [--filter p] | --fit');
    process.exit(2);
  }
  for (const id of ids) {
    const sc = all.get(id);
    if (!sc) {
      console.error('unknown scenario ' + id);
      process.exit(2);
    }
    const errs = validate(sc);
    if (errs.length) {
      console.error(id + ': ' + errs.join('; '));
      process.exit(1);
    }
  }
  if (flag('dry')) {
    for (const id of ids) {
      const sc = all.get(id);
      const steps = expand(sc);
      console.log(JSON.stringify({ id, viewport: sc.viewport, dpr: sc.dpr, input: sc.input, setup: sc.setup, steps: steps.length, first: steps.slice(0, 3), last: steps.slice(-2), duration_ms: sc.duration_ms }));
    }
    return;
  }
  fs.mkdirSync(REC_DIR, { recursive: true });
  const browser = await launch();
  const reps = Number(opt('repeat', '1'));
  // --spread n: n more recordings per scenario for ramka.dev's own run-to-run spread, each locked to the
  // reference recording's frame phase → recordings/repeats/<id>.<k>.json (git-ignored; compare.mjs --live-spread).
  const spread = Number(opt('spread', '0'));
  // --out <dir> [--repeat n]: probe recordings, locked to the reference's phase → recordings/<dir>/<id>.<k>.json
  // (git-ignored); the references stay untouched.
  const out = opt('out', null);
  try {
    for (const id of ids) {
      const sc = all.get(id);
      const refFile = path.join(REC_DIR, id + '.json');
      const lock = (spread || out) && fs.existsSync(refFile) ? recPhase(JSON.parse(fs.readFileSync(refFile, 'utf8'))) : null;
      for (let rep = 0; rep < (spread || reps); rep++) {
        const t = Date.now();
        let rec;
        try {
          rec = await record(browser, sc, rep, lock);
        } catch (e) {
          console.error(id, 'FAILED', e.message);
          continue;
        }
        const name = out ? path.join(out, id + '.' + rep) : spread ? path.join('repeats', id + '.' + rep) : reps > 1 ? id + '.' + rep : id;
        fs.mkdirSync(path.dirname(path.join(REC_DIR, name)), { recursive: true });
        fs.writeFileSync(path.join(REC_DIR, name + '.json'), JSON.stringify(rec));
        if (!spread && !out) fs.writeFileSync(path.join(REC_DIR, name + '.jsonl'), rec.frames.map((f) => JSON.stringify(f)).join('\n') + '\n');
        const a = analyse(rec);
        console.log(name, (Date.now() - t) + 'ms', 'frames', rec.frames.length, 'idx', JSON.stringify(a.index_sequence), 'pos', a.pos_from, '→', a.pos_to);
      }
    }
  } finally {
    await browser.close();
  }
}

// Shared with the L-COMPARE runner (run-rune-web.mjs).
export { loadScenarios, expand, validate, contextFor, makeDispatcher, sleep, VK };

if (process.argv[1] && fileURLToPath(import.meta.url) === path.resolve(process.argv[1])) {
  main().catch((e) => {
    console.error(e);
    process.exit(1);
  });
}
