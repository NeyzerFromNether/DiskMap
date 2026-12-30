// Build an offline example without touching the user's filesystem tree.
const fs=require("node:fs"),path=require("node:path"),vm=require("node:vm");
const template=fs.readFileSync(path.join(__dirname,"..","src","report.html"),"utf8");
const fixture=[
  ["Games",39,18.3,["Worlds","Textures","Audio","Render"],"pak"],
  ["Videos",28,13.4,["Exports","Clips","Recordings"],"mp4"],
  ["Projects",25,9.7,["DiskMap","FileDNA","Prototype"],"bin"],
  ["Downloads",21,7.8,["Archives","Installers"],"zip"],
  ["Pictures",23,4.2,["Camera","Renders"],"raw"],
  ["Music",17,3.8,["Library","Sessions"],"wav"],
  ["Backups",13,3.2,["Laptop","Work"],"tar"],
  ["Documents",11,1.4,["Work","Study"],"pdf"]
];
const files=[];
for(const [folder,n,max,parts,ext] of fixture) {
  for(let i=0;i<n;i++) {
    const part=parts[i%parts.length];
    const name=part.toLowerCase()+"-"+String(i+1).padStart(2,"0")+"."+ext;
    const size=Math.round(max*2**30*(i?(.055+((i*71)%41)/49)**2/(1+i*.11):1));
    files.push({name,webkitRelativePath:["Studio",folder,part,name].join("/"),size});
  }
}
const code=template.match(/function browserSnapshot\(files\)[\s\S]*?\n\}/)[0];
const snapshot=vm.runInNewContext(code+";browserSnapshot(files)",{files,performance});
delete snapshot.browser;
snapshot.demo=true;
snapshot.elapsed_ms=42;
const result=template.replace("/*__DISKMAP_DATA__*/null",()=>JSON.stringify(snapshot).replace(/</g,"\\u003c"));
fs.writeFileSync(process.argv[2]||"DiskCity.html",result,{flag:"wx"});
