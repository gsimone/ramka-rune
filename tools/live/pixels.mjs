#!/usr/bin/env node
// L-COMPARE pixel gates (docs/DECISIONS.md: pixel-level similarity for chrome, icons and tooltips).
//
//   scripts/web.sh && node pixels.mjs [--only open] [--vp 1280x720] [--scheme dark]
//
// Screenshots ramka.dev and the Rune web build (target/web) in the same state, viewport and colour scheme, at
// DPR 2, and scores each region with SSIM (luma, 8×8 windows) and the mean absolute RGB difference (0–255).
// Output: report/pixels/<state>-<vp>-<scheme>.{live,port,side}.png and report/pixels/scores.json.
//
// States: home (gallery grid), open (tile 0, snug), zoomed (double click, 2×), pull (touch pull +160 px held),
// tooltip (hover Close 1.2 s), focus (Tab ×3 → Close with its ring). Regions come from ramka.dev's DOM
// (getBoundingClientRect), which the port lays out identically (UI-630, and the page around the gallery,
// demo/src/landing.rs): both pages are scrolled to the same offset (tile 0 140 / 108 px down).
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

const probe = (page) => page.evaluate(async () => JSON.parse((await import('/app.js')).ramka_probe()));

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
      out.tile0 = r(t[0]);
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

/** Drive one side into `state`. `port` = Rune web build (probe-driven), else ramka.dev. */
async function enterState(page, cdp, state, vp, port) {
  if (state === 'home') {
    // The same page offset on both sides (the port's page has ramka.dev's layout): tile 0 140 / 108 px down.
    const y = vp[0] >= 768 ? 721.5 - 140 : 613 - 108;
    if (port) await scrollPort(page, Math.round(y));
    else await page.evaluate((y) => window.scrollTo(0, y), Math.round(y));
    await sleep(600);
    return;
  }
  // Open tile 0.
  if (port) {
    let pr = await probe(page);
    const sy = scrollIntoViewTarget(pr.triggers[0], pr.page_scroll[0], pr.viewport[1]);
    if (sy != null) pr = await scrollPort(page, sy);
    const t = pr.triggers[0];
    await page.mouse.click(t[0] + t[2] / 2, t[1] + t[3] / 2);
  } else {
    const t = page.locator('[data-ramka-trigger]').nth(0);
    await t.scrollIntoViewIfNeeded();
    await sleep(200);
    await t.click();
  }
  await sleep(1200);
  const cx = vp[0] / 2;
  const cy = vp[0] >= 768 ? 330 : 380;
  if (state === 'zoomed') {
    await page.mouse.dblclick(cx, cy);
    await sleep(1200);
  } else if (state === 'pull') {
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x: cx, y: cy, id: 1 }] });
    for (let i = 1; i <= 20; i++) {
      await cdp.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [{ x: cx, y: cy + 8 * i, id: 1 }] });
      await sleep(16);
    }
    await sleep(500);
  } else if (state === 'tooltip') {
    const close = vp[0] >= 768 ? [1250, 30] : [382, 30];
    await page.mouse.move(close[0], close[1]);
    await sleep(1400);
  } else if (state === 'focus') {
    const n = vp[0] >= 768 ? 3 : 1;
    for (let i = 0; i < n; i++) {
      await page.keyboard.press('Tab');
      await sleep(150);
    }
    await sleep(500);
  }
  await page.mouse.move(2, vp[1] - 2).catch(() => {});
  if (state === 'tooltip') {
    const close = vp[0] >= 768 ? [1250, 30] : [382, 30];
    await page.mouse.move(close[0], close[1]);
    await sleep(300);
  }
}

/** SSIM (luma, 8×8 windows) + mean abs RGB diff, computed in a browser canvas. */
async function score(page, a, b, regions, sidePath) {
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
      // Side by side: live | port, region outlines.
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
      return { out, side: c.toDataURL('image/png') };
    },
    { a, b, regions, dpr: DPR },
  );
}

async function main() {
  fs.mkdirSync(OUT, { recursive: true });
  const webDir = path.resolve(opt('web', path.join(HERE, '..', '..', 'target', 'web')));
  const server = await serve(webDir);
  const base = 'http://127.0.0.1:' + server.address().port;
  const browser = await launchGpu();
  const scoresPath = path.join(OUT, 'scores.json');
  const scores = fs.existsSync(scoresPath) ? JSON.parse(fs.readFileSync(scoresPath, 'utf8')) : {};
  const scorer = await (await browser.newContext()).newPage();
  try {
    for (const vp of VPS) {
      if (opt('vp') && opt('vp') !== vp.join('x')) continue;
      for (const scheme of SCHEMES) {
        if (opt('scheme') && opt('scheme') !== scheme) continue;
        for (const state of STATES) {
          if (opt('only') && !opt('only').split(',').includes(state)) continue;
          const name = `${state}-${vp.join('x')}-${scheme}`;
          const sc = { viewport: vp, dpr: DPR, input: state === 'pull' ? 'touch' : 'mouse', color_scheme: scheme, mobile: false };
          // ramka.dev
          const lctx = await contextFor(browser, sc);
          const lp = await lctx.newPage();
          await lp.goto('https://ramka.dev/', { waitUntil: 'networkidle' });
          await lp.evaluate(() => document.fonts && document.fonts.ready);
          const lcdp = await lctx.newCDPSession(lp);
          await enterState(lp, lcdp, state, vp, false);
          const regions = await liveRegions(lp, state);
          const live = await lp.screenshot();
          // Port
          const pctx = await contextFor(browser, sc);
          const pp = await pctx.newPage();
          await bootPort(pp, base);
          await sleep(2000);
          const pcdp = await pctx.newCDPSession(pp);
          await enterState(pp, pcdp, state, vp, true);
          if (state !== 'home') await waitPortSettled(pp, 1500);
          let portShift = [0, 0];
          if (state === 'home') {
            // Both pages sit at the same offset; any residual tile 0 offset is shifted out (and reported).
            const pr = await probe(pp);
            const lt = regions.tile0;
            if (lt && pr.triggers[0]) portShift = [pr.triggers[0][0] - lt[0], pr.triggers[0][1] - lt[1]];
            if (Math.abs(portShift[0]) > 0.5 || Math.abs(portShift[1]) > 0.5) console.log(state, vp, 'tile 0 offset', portShift);
          }
          const port = await pp.screenshot();
          await lctx.close();
          await pctx.close();
          let portImg = port;
          if (portShift[0] || portShift[1]) {
            // Shift the port screenshot so tile 0 lands where the live one is.
            portImg = Buffer.from((await scorer.evaluate(async ({ src, dx, dy }) => {
              const im = await new Promise((res) => { const i = new Image(); i.onload = () => res(i); i.src = src; });
              const c = document.createElement('canvas');
              c.width = im.width;
              c.height = im.height;
              const g = c.getContext('2d');
              g.fillStyle = '#888';
              g.fillRect(0, 0, c.width, c.height);
              g.drawImage(im, -dx, -dy);
              return c.toDataURL('image/png').split(',')[1];
            }, { src: 'data:image/png;base64,' + port.toString('base64'), dx: portShift[0] * DPR, dy: portShift[1] * DPR })), 'base64');
          }
          delete regions.tile0;
          const res = await score(scorer, 'data:image/png;base64,' + live.toString('base64'), 'data:image/png;base64,' + portImg.toString('base64'), regions);
          fs.writeFileSync(path.join(OUT, name + '.live.png'), live);
          fs.writeFileSync(path.join(OUT, name + '.port.png'), portImg);
          fs.writeFileSync(path.join(OUT, name + '.side.png'), Buffer.from(res.side.split(',')[1], 'base64'));
          scores[name] = res.out;
          console.log(name.padEnd(28), Object.entries(res.out).map(([k, v]) => `${k} ${v.ssim?.toFixed(3)}/${v.mad?.toFixed(1)}`).join('  '));
          fs.writeFileSync(scoresPath, JSON.stringify(scores, null, 1));
        }
      }
    }
  } finally {
    await browser.close();
    server.close();
  }
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
