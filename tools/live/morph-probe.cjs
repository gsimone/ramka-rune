const fs=require("fs");
const id=process.argv[2];
for (const f of fs.readdirSync("recordings/probes").filter(f=>f.startsWith(id+".")).sort()) {
const r=JSON.parse(fs.readFileSync("recordings/probes/"+f));
const ev=r.events.filter(e=>/pointerup|click|touchend|pointerdown/.test(e.type)).map(e=>`${e.type}@${e.t}(pt ${e.pt?.toFixed(1)} tl ${e.tl?.toFixed(1)})`).join(" ");
const out=[];
for (const fr of r.frames) { if (fr.raf<40||fr.raf>200) continue; const m=fr.morph; const tag=m?(m["lightbox-morph"]?("p:"+m["lightbox-morph"].transform[4]):"cap"):"-"; out.push(`${fr.raf.toFixed(1)}[+${(fr.t-fr.raf).toFixed(0)}]${tag}`); }
console.log(f, ev); console.log("   ", out.join(" "));
}
