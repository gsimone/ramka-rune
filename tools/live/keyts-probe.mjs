// Probe: does CDP Input.dispatchKeyEvent's `timestamp` become the page's KeyboardEvent.timeStamp?
import { chromium } from 'playwright';
const b = await chromium.launch({ channel: 'chromium' });
const ctx = await b.newContext();
const page = await ctx.newPage();
await page.setContent('<input id=i>');
await page.focus('#i');
const cdp = await ctx.newCDPSession(page);
await page.evaluate(() => {
  window.__k = [];
  addEventListener('keydown', (e) => window.__k.push([e.timeStamp, performance.now(), document.timeline.currentTime]), true);
});
const origin = await page.evaluate(() => performance.timeOrigin);
for (let i = 0; i < 5; i++) {
  const now = await page.evaluate(() => performance.now());
  const ts = (origin + now - 30) / 1000;
  await cdp.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', key: 'ArrowRight', code: 'ArrowRight', windowsVirtualKeyCode: 39, timestamp: ts });
  await cdp.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'ArrowRight', code: 'ArrowRight', windowsVirtualKeyCode: 39, timestamp: ts });
  const k = await page.evaluate(() => window.__k.at(-1));
  console.log('sent stamp page-ms', (now - 30).toFixed(1), 'event.timeStamp', k[0].toFixed(1), 'handler', k[1].toFixed(1), 'timeline', k[2]?.toFixed(1));
}
await b.close();
