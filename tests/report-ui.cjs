
const strict=require("node:assert/strict");const fs=require("node:fs");const vm=require("node:vm");const path=require("node:path");
let assertions=0;
function assert(value,message){assertions++;strict(value,message);}
for(const method of ["equal","match"])assert[method]=(...args)=>{assertions++;strict[method](...args);};
const html=fs.readFileSync(path.join(__dirname,"..","src","report.html"),"utf8");
assert.equal(html.split("/*__DISKMAP_DATA__*/null").length,2,"exact one marker");
assert(!html.match(/<script[^>]*\bsrc\s*=|<link[^>]*\bhref\s*=/i),"offline resources");
assert(!html.includes(".innerHTML"),"user filenames cannot become markup");
const data={root:{name:"C:\\Mock <script>alert('X')</script>",bytes:1000,files:4,dirs:1,kind:"dir",children:[{name:"Games",bytes:700,files:2,dirs:0,kind:"dir",children:[{name:"game.bin",bytes:700,files:1,dirs:0,kind:"file",children:[]},{name:"empty",bytes:0,files:1,dirs:0,kind:"file",children:[]}]},{name:"readme <img onerror=alert(1)>",bytes:250,files:1,dirs:0,kind:"file",children:[]},{name:"Other entries",bytes:50,files:1,dirs:0,kind:"other",children:[]}]},skipped:2,elapsed_ms:1250,truncated:true};
class Elem {
 constructor(tag){this.tagName=tag;this.children=[];this.handlers={};this.style={};this.attrs={};this.value="";this.disabled=false;this.clientWidth=750;this.clientHeight=500;this.textContent="";this.className="";this.classList={add:(x)=>this.className+=" "+x};}
 append(...n){this.children.push(...n)} replaceChildren(...n){this.children=n;}
 setAttribute(k,v){this.attrs[k]=v;} addEventListener(k,f){this.handlers[k]=f;} click(){this.handlers.click?.();} trigger(k){this.handlers[k]?.();}
}
const elem = {};
const doc={getElementById(id){return elem[id]??(elem[id]=new Elem(id));},createElement(t){return new Elem(t)},createElementNS(ns,t){return new Elem(t)},createTextNode(t){return {textContent:t}}};
doc.getElementById("sort").value="size";
const code=html.match(/<script>([\s\S]+?)<\/script>/)[1].replace("/*__DISKMAP_DATA__*/null",JSON.stringify(data).replace(/</g,"\\u003c"));
const ctx=vm.createContext({document:doc,window:{addEventListener(){}},Intl,cancelAnimationFrame(){},requestAnimationFrame(){}});
vm.runInContext(code,ctx);
assert.equal(elem.total.textContent,"1,000 B");assert.equal(elem.elapsed.textContent,"1.25 s");
assert.equal(elem.rootPath.textContent,data.root.name);assert(elem.notice.textContent.includes("2 items skipped"));assert.match(elem.status.className,/warn/);
assert.equal(elem.stage.children.length,3); assert.equal(elem.list.children.length,3);
assert.equal(elem.list.children[0]._node.name,"Games"); assert.equal(elem.list.children[1]._node.name,data.root.children[1].name);
elem.stage.children[0].click(); assert.equal(elem.currentName.textContent,"Games"); assert.equal(elem.stage.children.length,1);assert.equal(elem.list.children.length,2);
assert.equal(elem.list.children[1]._node.name,"empty");elem.list.children[1].click();assert.equal(elem.inspectName.textContent,"empty");
elem.filter.value="EMPTY";elem.filter.trigger("input");assert.equal(elem.list.children.length,1);assert.equal(elem.list.children[0]._node.name,"empty");
elem.reset.click();assert.equal(elem.currentName.textContent,data.root.name);assert.equal(elem.filter.value,"");
elem.sort.value="small";elem.sort.trigger("change");assert.equal(elem.list.children[0]._node.kind,"other");
elem.list.children[0].click();assert.match(elem.inspectMeta.textContent,/grouped/);
for(let sample=0;sample<60;sample++){
  const ns=Array.from({length:1+sample},(_,i)=>({name:"f"+i,bytes:i===0?0:((i*73+sample*13)%10000+1)}));
  const rects=ctx.treemap(ns,750,500);const total=ns.reduce((s,n)=>s+n.bytes,0);
  assert.equal(rects.length,ns.length-1);
  for(const r of rects){
    assert(Math.abs(r.w*r.h-750*500*r.node.bytes/total)<1e-5,"weighted rectangle area");
    assert(r.x>=0&&r.y>=0&&r.x+r.w<=750+1e-6&&r.y+r.h<=500+1e-6,"bounds");
  }
  for(let i=0;i<rects.length;i++)for(let j=i+1;j<rects.length;j++){
    const a=rects[i],b=rects[j];const overlap=Math.max(0,Math.min(a.x+a.w,b.x+b.w)-Math.max(a.x,b.x))*Math.max(0,Math.min(a.y+a.h,b.y+b.h)-Math.max(a.y,b.y));
    assert(overlap<1e-5,"rectangles don't overlap");
  }
}
assert.equal(ctx.treemap([{bytes:0}],750,500).length,0);
assert.equal(ctx.treemap([{bytes:100}],0,500).length,0);
console.log("PASS ("+assertions+" assertions): exact embedding marker, offline/safe DOM, root metrics, treemap, directory drill-down, zero-byte selection, case-insensitive search, root navigation, sort, grouped selection, 60 geometry datasets, zero/empty viewport.");

// Exercise the 3D geometry independently from the 2D fallback tested above.
ctx.performance={now:()=>1};
const city=ctx.cityLayout(data.root);
assert.equal(city.towers.length,3,"skip zero bytes");
assert.equal(city.towers[0].path[0].name,"Games");
assert.equal(city.towers[0].node.name,"game.bin");
assert.equal(ctx.cityLayout({children:[]}).tree,null);
assert(ctx.contains([[0,0],[6,0],[6,6],[0,6]],3,3));
assert(!ctx.contains([[0,0],[6,0],[6,6],[0,6]],9,9));
const input=Array.from({length:8100},(_,i)=>({
  name:"test"+i, size:(i*17)%137,
  webkitRelativePath:"Root/Folder"+(i%81)+"/<script>/test"+i,
  get arrayBuffer(){throw Error("Read contents")}
}));
const snap=ctx.browserSnapshot(input);
assert.equal(snap.root.files,input.length);
assert.equal(snap.root.dirs,162);
assert.equal(snap.root.bytes,input.reduce((s,n)=>s+n.size,0));
assert(snap.truncated);
assert.equal(snap.root.children.length,81);
assert.equal(snap.root.children.at(-1).kind,"other");
strict.throws(()=>ctx.browserSnapshot([]));
strict.throws(()=>ctx.browserSnapshot({length:100001}));
const dense=ctx.cityLayout(snap.root);
assert(dense.towers.length<=480);
assert(dense.towers.some(b=>b.node.kind==="other"));
assert.equal(dense.towers.reduce((s,b)=>s+b.node.bytes,0),snap.root.bytes);
const largest=Math.max(...dense.towers.map(b=>b.node.bytes));
for(const [i,t] of dense.towers.entries()){
  const a=t.rect;
  assert(a.w>0 && a.d>0 && a.x>=-58 && a.y>=-44 && a.x+a.w<=58 && a.y+a.d<=44);
  assert(Math.abs(t.h/35-Math.sqrt(t.node.bytes/largest))<1e-8);
  for(const other of dense.towers.slice(i+1)){
    const b=other.rect;
    assert(a.x+a.w<=b.x||b.x+b.w<=a.x||a.y+a.d<=b.y||b.y+b.d<=a.y,"overlapping lots");
  }
}
for(const angle of [0,.9,2,3.8,5.6]){
  const seen=new Set();
  ctx.paintOrder(dense.tree,Math.sin(angle),Math.cos(angle),t=>seen.add(t));
  assert.equal(seen.size,dense.towers.length);
}
console.log("PASS: browser metadata input, nested paths, capped skyline, exact totals, building heights, disjoint lots, picking and rotation.");
