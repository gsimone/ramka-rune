// quick: node td.mjs id channel run from to
import fs from 'node:fs';
const [id, ch='scroll_left', run='r0', from='-20', to='400'] = process.argv.slice(2);
const rec = JSON.parse(fs.readFileSync(`recordings/${id}.json`,'utf8'));
const rd = (f) => fs.existsSync(f) ? fs.readFileSync(f,'utf8').split('\n').filter(Boolean).map(JSON.parse) : null;
const pick = (f) => { let v = f[ch]; if (ch==='zoom_tx') v=f.zoom?.[4]; if (ch==='zoom_scale') v=f.zoom?.[0]; if (ch==='zoom_ty') v=f.zoom?.[5]; if (Array.isArray(v)) v=v[+(process.env.C||0)]; return v==null?null:+v; };
function lane(file){ const rows=rd(file); if(!rows) return null; const h=rows[0].lane?rows.shift():{}; let r=rows;
  if (h.lane==='web') { if (rows.some(f=>f.raf!=null)) r=rows.filter(f=>f.raf!=null && f.in_frame!==false).map(f=>({...f,t:f.raf-h.origin_perf}));
    else { const offs=rows.map(f=>f.perf-f.now).sort((a,b)=>a-b); const off=offs[offs.length>>1]; r=rows.map(f=>({...f,t:f.now+off-h.origin_perf})); } }
  const pts=[]; for(const f of r){ if(pts.length&&pts[pts.length-1][0]===f.t) pts[pts.length-1]=[f.t,pick(f)]; else pts.push([f.t,pick(f)]); } pts.sort((a,b)=>a[0]-b[0]);
  return (t)=>{ let best=null,bd=1e9; for(const p of pts){ const d=Math.abs(p[0]-t); if(d<bd){bd=d;best=p;} } return best&&bd<4?best[1]:null; }; }
const h = lane(`report/runs/${id}.headless.jsonl`); const w = lane(`report/runs/${id}.web.${run}.jsonl`);
const fm=(v)=>v==null?'     -':v.toFixed(3).padStart(9);
console.log('   raf    live   headl    web');
for (const f of rec.frames){ const t=f.raf??f.t; if(t<+from||t>+to) continue; console.log(t.toFixed(1).padStart(7), fm(pick(f)), fm(h?.(t)), fm(w?.(t))); }
