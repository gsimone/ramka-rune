import { chromium } from 'playwright';
const b = await chromium.launch({ channel: 'chromium' });
for (const vp of [[1280,720],[412,839]]) {
const p = await b.newPage({ viewport: { width: vp[0], height: vp[1] } });
await p.goto('https://ramka.dev', { waitUntil: 'networkidle' });
const t = p.locator('[data-ramka-trigger]').nth(0); await t.scrollIntoViewIfNeeded(); await t.click(); await p.waitForTimeout(1200);
console.log(vp, JSON.stringify(await p.evaluate(() => {
  const r = (e) => { if(!e) return null; const b = e.getBoundingClientRect(); return [b.x, b.y, b.width, b.height].map(v=>Math.round(v*100)/100); };
  const out = {};
  for (const s of ['data-ramka-close','data-ramka-zoom-in','data-ramka-zoom-out','data-ramka-caption','data-ramka-thumbnail-strip','data-ramka-slides']) out[s] = r(document.querySelector('['+s+']'));
  out.thumbs = Array.from(document.querySelectorAll('[data-ramka-thumbnail]')).map(r);
  out.media = r(document.querySelector('[data-ramka-item][data-active] [data-ramka-media]'));
  out.mediaTag = document.querySelector('[data-ramka-item][data-active] [data-ramka-media]')?.tagName;
  out.toggle = Array.from(document.querySelectorAll('[data-ramka-content] button')).map(b=>[b.getAttribute('aria-label'), r(b)]);
  return out;
})));
await p.close(); }
await b.close();
