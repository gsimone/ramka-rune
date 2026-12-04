// For each input event in probe recordings: its timestamp t, handling delay (pt − timeStamp), and the frame
// (rAF raf time) whose callbacks ran first after it was handled; vs = the latest vsync ≤ t.
const fs = require('fs');
const ids = process.argv[2].split(',');
const types = new RegExp(process.argv[3] ?? 'wheel|touch|pointer|key|click');
for (const id of ids) for (const f of fs.readdirSync('recordings/probes').filter((f) => f.startsWith(id + '.')).sort()) {
  const r = JSON.parse(fs.readFileSync('recordings/probes/' + f));
  const o = r.origin_perf ?? 0;
  const frames = r.frames.filter((x) => x.raf != null);
  const rows = [];
  for (const e of r.events) {
    if (!types.test(e.type) || e.pt == null) continue;
    const ptRel = e.pt - (e.pt - e.t > 1e5 ? 0 : 0);
    // frame times are relative (t, raf) like events; pt is absolute perf: convert with the first event offset.
    rows.push(e);
  }
  // offset between absolute perf (pt) and relative t: frames carry `t` = perf.now() relative too.
  // The sampler stores t relative to origin for frames and events alike; pt is absolute. Use origin_perf.
  const out = [];
  for (const e of rows) {
    const pt = e.pt - r.origin_perf;
    const fr = frames.find((x) => x.t > pt); // first frame whose rAF callback ran after handling
    const vs = [...frames].reverse().find((x) => x.raf <= e.t);
    out.push(`${e.type}@${e.t.toFixed(1)} +${(pt - e.t).toFixed(1)} → raf ${fr ? fr.raf.toFixed(1) : '-'} (vs ${vs ? vs.raf.toFixed(1) : '-'}, Δ ${fr && vs ? Math.round((fr.raf - vs.raf) / 16.67) : '-'})`);
  }
  console.log(f, 'origin', r.origin_perf);
  console.log('   ' + out.join('\n   '));
}
