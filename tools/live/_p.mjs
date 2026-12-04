import { serve, launchGpu, bootPort } from './run-rune-web.mjs';
const s = await serve(process.cwd() + '/../../target/web'); const b = await launchGpu();
const ctx = await b.newContext({ viewport: { width: 412, height: 839 }, reducedMotion: 'no-preference', hasTouch: true });
const p = await ctx.newPage(); console.log(await bootPort(p, 'http://127.0.0.1:' + s.address().port));
console.log(await p.evaluate(() => [matchMedia('(prefers-reduced-motion: reduce)').matches, navigator.hardwareConcurrency, navigator.deviceMemory]));
await b.close(); s.close();
