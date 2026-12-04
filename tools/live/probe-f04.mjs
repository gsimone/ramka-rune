// AT-F04 on ramka.dev (desktop 1280 × 720): open tile 0, *click* Zoom in, then Tab ×5, logging the
// focused element after each step (aria-label / data attributes). Prints one JSON line per run.
// node probe-f04.mjs [click|key|rest] [--412]   (key: zoom with `+`; rest: Tab ×8 unzoomed; --412: 412 × 839)
import { contextFor, sleep } from './record.mjs';
const { chromium } = await import('playwright');
const browser = await chromium.launch({ channel: 'chromium', headless: true });
const narrow = process.argv.includes('--412');
const sc = { id: 'AT-F04-probe', viewport: narrow ? [412, 839] : [1280, 720], dpr: 2, input: 'mouse' };
const ctx = await contextFor(browser, sc);
const page = await ctx.newPage();
await page.goto('https://ramka.dev', { waitUntil: 'networkidle' });
const trig = page.locator('[data-ramka-trigger]').nth(0);
await trig.scrollIntoViewIfNeeded();
await sleep(200);
await trig.click();
await sleep(1200);
const focused = () => page.evaluate(() => {
  const a = document.activeElement;
  if (!a) return null;
  return (a.getAttribute('aria-label') || a.getAttribute('role') || a.tagName) + (a.matches(':focus-visible') ? ' [ring]' : '');
});
const out = { after_open: await focused() };
const mode = process.argv[2] || 'click';
if (mode === 'rest') {
  out.tabs = [];
  for (let i = 0; i < 8; i++) { await page.keyboard.press('Tab'); await sleep(80); out.tabs.push(await focused()); }
  console.log(JSON.stringify(out));
  await browser.close();
  process.exit(0);
}
if (mode === 'key') await page.keyboard.press('+');
else await page.locator('button[aria-label="Zoom in"]').click();
await sleep(500);
out.after_click = await focused();
out.tabs = [];
for (let i = 0; i < 5; i++) {
  await page.keyboard.press('Tab');
  await sleep(80);
  out.tabs.push(await focused());
}
out.shift_tabs = [];
for (let i = 0; i < 3; i++) {
  await page.keyboard.press('Shift+Tab');
  await sleep(80);
  out.shift_tabs.push(await focused());
}
console.log(JSON.stringify(out));
await browser.close();
