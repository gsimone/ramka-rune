#!/usr/bin/env node
// L-COMPARE pixel gates (docs/DECISIONS.md: pixel-level similarity for chrome, icons and tooltips).
//
//   scripts/web.sh && node pixels.mjs [--only open,pull] [--vp 1280x720] [--scheme dark] [--attempts 4]
//
// Screenshots ramka.dev and the Rune web build (target/web) in the same state, viewport and colour scheme, at
// DPR 2, and scores each region with SSIM (luma, 8×8 windows) and the mean absolute RGB difference (0–255).
// Output: report/pixels/<state>-<vp>-<scheme>.{live,port}.png, .side.jpg (live left, port right, regions
// outlined) and report/pixels/scores.json (scores + the state each side was asserted in).
//
// States: home (gallery grid), open (tile 0, snug), zoomed (double click), pull (touch pull +160 px held),
// tooltip (hover Close), focus (Tab → Close with its ring). Regions come from ramka.dev's DOM
// (getBoundingClientRect), which the port lays out identically (UI-630, and the page around the gallery,
// demo/src/landing.rs).
//
// Every capture is asserted: each side is driven into the state, polled until the state holds and is stable
// (open, active index, zoom scale, pull, focus ring, tooltip, page scroll, nothing animating), captured with
// Playwright's screenshot, and re-read after the capture (a capture that disturbed the state is
// discarded). The two sides must then agree (page scroll, zoom, pull progress, media box). A side that does not
// reach the state is rebuilt from a fresh context, up to --attempts times; then the run fails with the observed
// state (no stale scores are kept for it).
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { contextFor, sleep } from './record.mjs';
import { serve, launchGpu, bootPort, waitPortSettled, scrollPort, scrollIntoViewTarget } from './run-rune-web.mjs';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const OUT_DEFAULT = path.join(HERE, 'report', 'pixels');
const argv = process.argv.slice(2);
const opt = (n, d) => {
  const i = argv.indexOf('--' + n);
  return i >= 0 && i + 1 < argv.length ? argv[i + 1] : d;
};
const STATES = ['home', 'open', 'zoomed', 'pull', 'tooltip', 'focus'];
const VPS = [[1280, 720], [412, 839]];
const SCHEMES = ['light', 'dark'];
// --dpr n (default 2), --web <dir> (default target/web), --out <dir> (default report/pixels).
const DPR = Number(opt('dpr', '2'));
const OUT = path.resolve(opt('out', OUT_DEFAULT));
const ATTEMPTS = Number(opt('attempts', '4'));
const PULL_PX = 160;

const probe = (page) => page.evaluate(async () => {
  const p = (await import('/app.js')).ramka_probe();
  return p ? JSON.parse(p) : null;
});

const desk = (vp) => vp[0] >= 768;
/** Tile 0 140 / 108 px below the viewport top on both pages (home). */
const homeScroll = (vp) => Math.round(desk(vp) ? 721.5 - 140 : 613 - 108);
const mediaPoint = (vp) => [vp[0] / 2, desk(vp) ? 330 : 380];
const closePoint = (vp) => (desk(vp) ? [1250, 30] : [382, 30]);

/** One side's state in a common shape. */
async function readState(page, port) {
  if (port) {
    const p = await probe(page);
    if (!p) return null;
    return {
      present: p.mounted,
      open: p.mounted && p.open,
      active: p.mounted ? p.active_index : null,
      zoom: p.mounted ? p.zoom : null,
      pulling: p.pulling,
      pull_progress: p.pull_progress ?? 0,
      pull_y: p.pull ? p.pull[1] : 0,
      scroll_y: p.page_scroll ? p.page_scroll[0] : null,
      focus: p.focus,
      focus_visible: p.focus_visible,
      hovered: p.hovered,
      busy: p.animating,
      item_rect: p.mounted ? p.item_rect ?? null : null,
      sig: JSON.stringify([p.mounted, p.open, p.active_index, p.zoom, p.pull, p.page_scroll, p.item_rect, p.focus, p.hovered]),
    };
  }
  return page.evaluate(() => {
    const s = window.__ramkaSampler.snapshot();
    const busy = document.documentElement.hasAttribute('data-ramka-view-transition')
      // Scroll-driven animations (the narrow strip track's) always run; only time-based ones count.
      || document.getAnimations().some((a) => a.playState === 'running' && a.timeline === document.timeline && a.effect?.getComputedTiming().iterations !== Infinity);
    const tip = s.tooltip && s.tooltip.state === 'open' && !s.tooltip.starting && s.tooltip.opacity === 1 ? s.tooltip.text : null;
    return {
      present: s.present,
      open: s.present && s.open,
      active: s.active_index,
      zoom: s.present ? (s.zoom ? s.zoom[0] : 1) : null,
      pulling: !!s.pulling,
      pull_progress: s.pull_progress ?? 0,
      scroll_y: s.scroll_y,
      focus: s.focus,
      focus_visible: s.focus_visible,
      tooltip: tip,
      busy,
      item_rect: s.item_rect,
      sig: JSON.stringify([s.present, s.open, s.active_index, s.zoom, s.scroll_y, s.item_rect, s.focus, tip, s.pull_progress]),
    };
  });
}

/** Does `s` show `state`? Returns null when it does, else the reason. */
function check(state, vp, s, port, ctx) {
  if (!s) return 'no state';
  if (state === 'home') {
    if (s.present) return 'overlay present';
    if (Math.abs(s.scroll_y - homeScroll(vp)) > 0.5) return `page scroll ${s.scroll_y} ≠ ${homeScroll(vp)}`;
    return null;
  }
  if (!s.open) return 'not open';
  if (s.active !== 0) return `active index ${s.active}`;
  if (ctx.scroll_y != null && Math.abs(s.scroll_y - ctx.scroll_y) > 0.5) return `page scroll ${s.scroll_y} ≠ ${ctx.scroll_y} (at open)`;
  if (state === 'zoomed') {
    if (!(s.zoom > 1.5)) return `zoom ${s.zoom}`;
  } else if (Math.abs(s.zoom - 1) > 1e-3) return `zoom ${s.zoom}`;
  if (state === 'pull') {
    if (!s.pulling) return 'not pulling';
    if (!(s.pull_progress > 0.05)) return `pull progress ${s.pull_progress}`;
  } else if (s.pulling || s.pull_progress > 1e-3) return `pull progress ${s.pull_progress}`;
  if (state === 'focus') {
    if (s.focus !== 'close' || !s.focus_visible) return `focus ${s.focus} visible ${s.focus_visible}`;
  }
  if (state === 'tooltip') {
    if (port ? !/close/.test(s.hovered ?? '') : s.tooltip !== 'Close') return `tooltip ${port ? s.hovered : s.tooltip}`;
  }
  if (s.busy) return 'animating';
  return null;
}

/** Poll until `state` holds on 6 consecutive reads (≈ 300 ms) or `ms` elapse. */
async function settle(page, port, state, vp, ctx, ms) {
  const t0 = Date.now();
  let last = null;
  let stable = 0;
  let s = null;
  let why = null;
  while (Date.now() - t0 < ms) {
    s = await readState(page, port);
    why = check(state, vp, s, port, ctx);
    stable = !why && s.sig === last ? stable + 1 : 0;
    last = why ? null : s.sig;
    if (stable >= 5) return { s, why: null };
    await sleep(50);
  }
  return { s, why: why ?? 'not stable' };
}

// Playwright's capture (CDP `Page.captureScreenshot` alone returns CSS-px images under its device emulation);
// `caret: 'initial'` keeps it from injecting a style into the page.
const capture = (page) => page.screenshot({ scale: 'device', caret: 'initial', animations: 'allow' });

/** Drive one side into `state` (fresh page), assert it, capture, re-assert. */
async function captureSide(browser, base, sc, state, vp, port, scorer) {
  const ctx = await contextFor(browser, sc);
  try {
    const page = await ctx.newPage();
    const cdp = await ctx.newCDPSession(page);
    if (port) {
      await bootPort(page, base);
      await sleep(2000); // image uploads
    } else {
      await page.goto('https://ramka.dev/', { waitUntil: 'networkidle' });
      await page.evaluate(() => document.fonts && document.fonts.ready);
    }
    const park = async () => page.mouse.move(2, vp[1] - 2);
    await park();
    const c = { scroll_y: null };
    if (state === 'home') {
      if (port) await scrollPort(page, homeScroll(vp));
      else await page.evaluate((y) => window.scrollTo(0, y), homeScroll(vp));
      await sleep(600);
    } else {
      // Open tile 0 (Playwright's scrollIntoViewIfNeeded + click, on both sides).
      if (port) {
        let pr = await probe(page);
        const sy = scrollIntoViewTarget(pr.triggers[0], pr.page_scroll[0], pr.viewport[1]);
        if (sy != null) pr = await scrollPort(page, sy);
        await sleep(300);
        pr = await probe(page);
        c.scroll_y = pr.page_scroll[0];
        const t = pr.triggers[0];
        const [x, y] = [t[0] + t[2] / 2, t[1] + t[3] / 2];
        // The run-rune-web.mjs open: CDP press/release 40 ms apart.
        await cdp.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y, button: 'none', pointerType: 'mouse' });
        await cdp.send('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', buttons: 1, clickCount: 1, pointerType: 'mouse' });
        await sleep(40);
        await cdp.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', buttons: 0, clickCount: 1, pointerType: 'mouse' });
      } else {
        const t = page.locator('[data-ramka-trigger]').nth(0);
        await t.scrollIntoViewIfNeeded();
        await sleep(200);
        c.scroll_y = await page.evaluate(() => window.scrollY);
        await t.click();
      }
      await park();
      const o = await settle(page, port, 'open', vp, c, 5000);
      if (o.why) return { fail: `open: ${o.why}`, s: o.s };
      const [cx, cy] = mediaPoint(vp);
      if (state === 'zoomed') {
        await page.mouse.dblclick(cx, cy);
        await park();
      } else if (state === 'pull') {
        await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x: cx, y: cy, id: 1 }] });
        for (let i = 1; i <= PULL_PX / 8; i++) {
          await cdp.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [{ x: cx, y: cy + 8 * i, id: 1 }] });
          await sleep(16);
        }
      } else if (state === 'tooltip') {
        // The port's tooltip is Rune's (no observable state): the reference capture before the hover must
        // differ from the one after it in the tooltip's box (asserted below).
        c.before = await capture(page);
        await page.mouse.move(...closePoint(vp));
        await sleep(1400);
      } else if (state === 'focus') {
        for (let i = 0; i < (desk(vp) ? 3 : 1); i++) {
          await page.keyboard.press('Tab');
          await sleep(150);
        }
      }
    }
    const st = await settle(page, port, state, vp, c, 5000);
    if (st.why) return { fail: st.why, s: st.s };
    const regions = port ? null : await liveRegions(page, state);
    const img = await capture(page);
    const after = await readState(page, port);
    const why = check(state, vp, after, port, c);
    if (why || after.sig !== st.s.sig) return { fail: `changed by the capture: ${why ?? 'state moved'}`, s: after };
    let tipDiff = null;
    if (state === 'tooltip' && port) tipDiff = c.before;
    return { img, s: st.s, regions, tipDiff };
  } finally {
    await ctx.close();
  }
}

/** The two sides agree on what is on screen (else the scores would compare different states). */
function agree(state, live, port) {
  const d = [];
  if (Math.abs(live.scroll_y - port.scroll_y) > 0.5) d.push(`page scroll ${live.scroll_y} / ${port.scroll_y}`);
  if (state === 'home') return d;
  if (Math.abs(live.zoom - port.zoom) > 0.01) d.push(`zoom ${live.zoom} / ${port.zoom}`);
  if (Math.abs(live.pull_progress - port.pull_progress) > 0.01) d.push(`pull progress ${live.pull_progress} / ${port.pull_progress}`);
  if (live.item_rect && port.item_rect) {
    const m = Math.max(...live.item_rect.map((v, i) => Math.abs(v - port.item_rect[i])));
    if (m > 2) d.push(`media box ${live.item_rect} / ${port.item_rect}`);
  }
  return d;
}

async function liveRegions(page, state) {
  return page.evaluate((state) => {
    const r = (el) => {
      if (!el) return null;
      const b = el.getBoundingClientRect();
      return b.width > 0 && b.height > 0 ? [b.x, b.y, b.width, b.height] : null;
    };
    const q = (s) => document.querySelector(s);
    const out = {};
    if (state === 'home') {
      const t = Array.from(document.querySelectorAll('[data-ramka-trigger]'));
      const rs = t.map(r).filter((x) => x && x[1] >= 0 && x[1] + x[3] <= innerHeight);
      if (rs.length) {
        const x0 = Math.min(...rs.map((a) => a[0]));
        const y0 = Math.min(...rs.map((a) => a[1]));
        const x1 = Math.max(...rs.map((a) => a[0] + a[2]));
        const y1 = Math.max(...rs.map((a) => a[1] + a[3]));
        out.tiles = [x0, y0, x1 - x0, y1 - y0];
      }
      return out;
    }
    const pad = (a, p) => a && [a[0] - p, a[1] - p, a[2] + 2 * p, a[3] + 2 * p];
    out.close = pad(r(q('[data-ramka-close]')), 4);
    const zi = r(q('[data-ramka-zoom-in]'));
    const zo = r(q('[data-ramka-zoom-out]'));
    if (zi && zo) out.zoom_capsule = pad([zo[0], zo[1], zi[0] + zi[2] - zo[0], zi[3]], 4);
    const toggle = Array.from(document.querySelectorAll('[data-ramka-content] button')).find((b) => /layout/i.test(b.getAttribute('aria-label') || ''));
    out.layout_toggle = pad(r(toggle), 4);
    const icon = (el) => {
      const svg = el && el.querySelector('svg');
      return r(svg);
    };
    out.icon_close = pad(icon(q('[data-ramka-close]')), 1);
    out.icon_zoom_in = pad(icon(q('[data-ramka-zoom-in]')), 1);
    out.caption = pad(r(q('[data-ramka-caption]')), 6);
    out.strip = r(q('[data-ramka-thumbnail-strip]'));
    out.media = r(q('[data-ramka-item][data-active] [data-ramka-media]'));
    const tip = q('[data-slot="tooltip-content"]') || q('[role="tooltip"]');
    if (state === 'tooltip') out.tooltip = pad(r(tip), 8);
    for (const k of Object.keys(out)) if (!out[k]) delete out[k];
    return out;
  }, state);
}

/** SSIM (luma, 8×8 windows) + mean abs RGB diff, computed in a browser canvas; side-by-side JPEG. */
async function score(page, a, b, regions) {
  return page.evaluate(
    async ({ a, b, regions, dpr }) => {
      const load = (src) => new Promise((res) => {
        const im = new Image();
        im.onload = () => res(im);
        im.src = src;
      });
      const [A, B] = await Promise.all([load(a), load(b)]);
      const W = A.width;
      const H = A.height;
      const cv = (im) => {
        const c = document.createElement('canvas');
        c.width = W;
        c.height = H;
        const g = c.getContext('2d');
        g.drawImage(im, 0, 0, W, H);
        return g.getImageData(0, 0, W, H).data;
      };
      const da = cv(A);
      const db = cv(B);
      const out = {};
      for (const [name, r] of Object.entries(regions)) {
        const x0 = Math.max(0, Math.round(r[0] * dpr));
        const y0 = Math.max(0, Math.round(r[1] * dpr));
        const x1 = Math.min(W, Math.round((r[0] + r[2]) * dpr));
        const y1 = Math.min(H, Math.round((r[1] + r[3]) * dpr));
        let mad = 0;
        let n = 0;
        const L = (d, i) => 0.299 * d[i] + 0.587 * d[i + 1] + 0.114 * d[i + 2];
        for (let y = y0; y < y1; y++) for (let x = x0; x < x1; x++) {
          const i = (y * W + x) * 4;
          mad += (Math.abs(da[i] - db[i]) + Math.abs(da[i + 1] - db[i + 1]) + Math.abs(da[i + 2] - db[i + 2])) / 3;
          n++;
        }
        const C1 = (0.01 * 255) ** 2;
        const C2 = (0.03 * 255) ** 2;
        let ssim = 0;
        let wins = 0;
        for (let y = y0; y + 8 <= y1; y += 4) for (let x = x0; x + 8 <= x1; x += 4) {
          let ma = 0, mb = 0;
          for (let j = 0; j < 8; j++) for (let i = 0; i < 8; i++) {
            const k = ((y + j) * W + x + i) * 4;
            ma += L(da, k);
            mb += L(db, k);
          }
          ma /= 64;
          mb /= 64;
          let va = 0, vb = 0, cov = 0;
          for (let j = 0; j < 8; j++) for (let i = 0; i < 8; i++) {
            const k = ((y + j) * W + x + i) * 4;
            const pa = L(da, k) - ma;
            const pb = L(db, k) - mb;
            va += pa * pa;
            vb += pb * pb;
            cov += pa * pb;
          }
          va /= 63;
          vb /= 63;
          cov /= 63;
          ssim += ((2 * ma * mb + C1) * (2 * cov + C2)) / ((ma * ma + mb * mb + C1) * (va + vb + C2));
          wins++;
        }
        out[name] = { ssim: wins ? ssim / wins : null, mad: n ? mad / n : null, rect: r };
      }
      const c = document.createElement('canvas');
      c.width = W * 2 + 8;
      c.height = H;
      const g = c.getContext('2d');
      g.fillStyle = '#f0f';
      g.fillRect(0, 0, c.width, c.height);
      g.drawImage(A, 0, 0);
      g.drawImage(B, W + 8, 0);
      g.strokeStyle = 'rgba(255,0,128,0.8)';
      g.lineWidth = 2;
      for (const r of Object.values(regions)) for (const ox of [0, W + 8]) g.strokeRect(ox + r[0] * dpr, r[1] * dpr, r[2] * dpr, r[3] * dpr);
      return { out, side: c.toDataURL('image/jpeg', 0.85) };
    },
    { a, b, regions, dpr: DPR },
  );
}

const url = (buf) => 'data:image/png;base64,' + buf.toString('base64');

async function main() {
  fs.mkdirSync(OUT, { recursive: true });
  const webDir = path.resolve(opt('web', path.join(HERE, '..', '..', 'target', 'web')));
  const server = await serve(webDir);
  const base = 'http://127.0.0.1:' + server.address().port;
  const browser = await launchGpu();
  const scoresPath = path.join(OUT, 'scores.json');
  const scores = fs.existsSync(scoresPath) ? JSON.parse(fs.readFileSync(scoresPath, 'utf8')) : {};
  const scorer = await (await browser.newContext()).newPage();
  const failed = [];
  try {
    for (const vp of VPS) {
      if (opt('vp') && opt('vp') !== vp.join('x')) continue;
      for (const scheme of SCHEMES) {
        if (opt('scheme') && opt('scheme') !== scheme) continue;
        for (const state of STATES) {
          if (opt('only') && !opt('only').split(',').includes(state)) continue;
          const name = `${state}-${vp.join('x')}-${scheme}`;
          const sc = { viewport: vp, dpr: DPR, input: state === 'pull' ? 'touch' : 'mouse', color_scheme: scheme, mobile: false };
          delete scores[name];
          let live = null;
          let port = null;
          const log = [];
          for (let k = 0; k < ATTEMPTS && !(live?.img && port?.img); k++) {
            if (!live?.img) live = await captureSide(browser, base, sc, state, vp, false, scorer);
            if (!port?.img) port = await captureSide(browser, base, sc, state, vp, true, scorer);
            if (live.fail) log.push(`live #${k}: ${live.fail}`);
            if (port.fail) log.push(`port #${k}: ${port.fail}`);
            if (live.img && port.img) {
              const d = agree(state, live.s, port.s);
              if (d.length) {
                log.push(`#${k} sides disagree: ${d.join('; ')}`);
                live = null;
                port = null;
              }
            }
          }
          if (log.length) console.log(name, log.join(' | '));
          if (!(live?.img && port?.img)) {
            failed.push(name);
            console.error(`FAIL ${name}: state not reached after ${ATTEMPTS} attempts (live ${JSON.stringify(live?.s)}, port ${JSON.stringify(port?.s)})`);
            continue;
          }
          const regions = live.regions;
          if (port.tipDiff) {
            const t = await score(scorer, url(port.tipDiff), url(port.img), { tooltip: regions.tooltip });
            if (!(t.out.tooltip.mad > 8)) {
              failed.push(name);
              console.error(`FAIL ${name}: the port shows no tooltip (box diff ${t.out.tooltip.mad.toFixed(1)})`);
              continue;
            }
          }
          const res = await score(scorer, url(live.img), url(port.img), regions);
          fs.writeFileSync(path.join(OUT, name + '.live.png'), live.img);
          fs.writeFileSync(path.join(OUT, name + '.port.png'), port.img);
          fs.writeFileSync(path.join(OUT, name + '.side.jpg'), Buffer.from(res.side.split(',')[1], 'base64'));
          const strip = ({ sig, ...s }) => s;
          scores[name] = { ...res.out, _state: { live: strip(live.s), port: strip(port.s), retries: log } };
          console.log(name.padEnd(28), Object.entries(res.out).map(([k, v]) => `${k} ${v.ssim?.toFixed(3)}/${v.mad?.toFixed(1)}`).join('  '));
          fs.writeFileSync(scoresPath, JSON.stringify(scores, null, 1));
        }
      }
    }
  } finally {
    await browser.close();
    server.close();
  }
  if (failed.length) {
    console.error(`pixels: ${failed.length} state(s) not captured: ${failed.join(', ')}`);
    process.exit(1);
  }
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
