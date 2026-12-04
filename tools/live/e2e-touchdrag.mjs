// Replays ramka's own e2e `touchDrag` helper (reference/ramka/e2e/support/lightbox.ts:253) verbatim on
// ramka.dev at Pixel 7 — awaited CDP sends, `waitForTimeout(8)` between moves, no planned timestamps —
// and records what Chrome does after the release (AT-E24/E25). Output: recordings/E2E-touchdrag-<n>.json.
//
//   node e2e-touchdrag.mjs [--repeat 5] [--dx -330] [--back] [--dy 60]   (--dy: a vertical pull instead)
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { contextFor, sleep } from './record.mjs';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const arg = (k, d) => {
  const i = process.argv.indexOf('--' + k);
  return i < 0 ? d : process.argv[i + 1];
};
const repeat = Number(arg('repeat', 5));
const back = process.argv.includes('--back');

const { chromium } = await import('playwright');
const browser = await chromium.launch({ channel: 'chromium', headless: true });
const sc = { id: 'E2E-touchdrag', viewport: [412, 839], dpr: 2.625, device: 'Pixel 7', input: 'touch' };
const out = [];
for (let r = 0; r < repeat; r++) {
  const ctx = await contextFor(browser, sc);
  const page = await ctx.newPage();
  await page.goto(arg('url', 'https://ramka.dev'), { waitUntil: 'networkidle' });
  const trig = page.locator('[data-ramka-trigger]').nth(0);
  await trig.scrollIntoViewIfNeeded();
  await sleep(200);
  await trig.tap();
  await sleep(1500);
  const centre = await page.evaluate(() => {
    const z = document.querySelector('[data-ramka-slides] [data-active] [data-ramka-zoom]') ||
      document.querySelector('[data-ramka-slides] [data-ramka-zoom]');
    const b = z.getBoundingClientRect();
    return { x: b.left + b.width / 2, y: b.top + b.height / 2 };
  });
  const dx = Number(arg('dx', -Math.round(centre.x * 1.6)));
  await page.evaluate(() => window.__ramkaSampler.start({}));
  const cdp = await page.context().newCDPSession(page);
  const touchDrag = async (from, delta, steps = 14) => {
    const send = (type, x, y) =>
      cdp.send('Input.dispatchTouchEvent', { type, touchPoints: type === 'touchEnd' ? [] : [{ x, y }] });
    await send('touchStart', from.x, from.y);
    for (let i = 1; i <= steps; i++) {
      await send('touchMove', from.x + (delta.x * i) / steps, from.y + (delta.y * i) / steps);
      await page.waitForTimeout(8);
    }
    await send('touchEnd', from.x + delta.x, from.y + delta.y);
  };
  const dy = Number(arg('dy', 0));
  await touchDrag(centre, { x: dy ? 0 : dx, y: dy });
  const atRelease = await page.evaluate(() => document.querySelector('[data-ramka-slides]').getAttribute('data-active-index'));
  await sleep(1500);
  if (back) {
    await touchDrag(centre, { x: -dx, y: 0 });
    await sleep(1500);
  }
  await cdp.detach();
  const rec = await page.evaluate(() => window.__ramkaSampler.stop());
  const moves = rec.events.filter((e) => e.type === 'touchmove').map((e) => e.t);
  const end = rec.events.find((e) => e.type === 'touchend');
  const last = rec.frames[rec.frames.length - 1];
  const idx = [...new Set(rec.frames.map((f) => f.active_index))];
  const gaps = moves.slice(1).map((t, i) => +(t - moves[i]).toFixed(1));
  const pulls = rec.frames.map((f) => f.pull_progress).filter((v) => v != null);
  const summary = { rep: r, dx: dy ? 0 : dx, dy, centre, peak_pull_progress: pulls.length ? Math.max(...pulls) : null, open_at_end: last.open, at_release: atRelease, final_index: last.active_index, final_scroll: last.scroll_left, indices: idx, move_gaps_ms: gaps, moves_seen: moves.length };
  console.log(JSON.stringify(summary));
  out.push({ summary, frames: rec.frames, events: rec.events });
  await ctx.close();
}
await browser.close();
fs.writeFileSync(path.join(HERE, 'recordings', `E2E-touchdrag${back ? '-back' : ''}${arg('dy', 0) ? '-dy' + arg('dy', 0) : ''}.json`), JSON.stringify(out));
