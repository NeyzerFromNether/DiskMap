// Optional real-browser UI smoke test. Run with a generated synthetic report,
// never with personal disk contents:
//   node tests/browser-smoke.cjs path/to/DiskMap-Demo.html
// CHROMIUM_PATH may identify Chrome or Edge. No npm dependencies.
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const os = require('node:os');
const path = require('node:path');
const { spawn } = require('node:child_process');
const { pathToFileURL } = require('node:url');
const delay = ms => new Promise(resolve => setTimeout(resolve, ms));
async function waitFor(fn, timeout = 10000) {
  const end = Date.now() + timeout;
  while (Date.now() < end) { try { const x = await fn(); if (x) return x; } catch {} await delay(80); }
  throw new Error('Timed out waiting for browser state');
}
async function locate() {
  const candidates = [process.env.CHROMIUM_PATH,
    process.env.ProgramFiles && path.join(process.env.ProgramFiles, 'Google/Chrome/Application/chrome.exe'),
    process.env['ProgramFiles(x86)'] && path.join(process.env['ProgramFiles(x86)'], 'Microsoft/Edge/Application/msedge.exe'),
    '/usr/bin/google-chrome', '/usr/bin/chromium'].filter(Boolean);
  for (const p of candidates) { try { await fs.access(p); return p; } catch {} }
  throw new Error('Set CHROMIUM_PATH to an installed Chrome or Edge executable.');
}
async function main() {
  const report = process.argv[2]; assert.ok(report, 'Specify generated synthetic demo HTML');
  const absolute = path.resolve(report);
  await fs.access(absolute);
  const chrome = await locate();
  const profile = await fs.mkdtemp(path.join(os.tmpdir(), 'diskmap-browser-test-'));
  const child = spawn(chrome, ['--headless=new','--disable-gpu','--no-first-run','--disable-background-networking',
    '--disable-extensions','--remote-debugging-port=0','--remote-debugging-address=127.0.0.1',
    '--user-data-dir='+profile,'--window-size=1440,900','about:blank'], {windowsHide:true,stdio:'ignore'});
  let ws;
  try {
    const port = await waitFor(async () => Number((await fs.readFile(path.join(profile,'DevToolsActivePort'),'utf8')).split(/\r?\n/)[0]));
    const targets = await (await fetch('http://127.0.0.1:'+port+'/json/list')).json();
    const page = targets.find(x=>x.type==='page'); assert.ok(page);
    ws = new WebSocket(page.webSocketDebuggerUrl);
    await new Promise((ok,no)=>{ws.addEventListener('open',ok,{once:true});ws.addEventListener('error',no,{once:true});});
    let id=0; const pending=new Map(); const errors=[];
    ws.addEventListener('message',event=>{
      const m=JSON.parse(event.data);
      if(m.id && pending.has(m.id)) {const p=pending.get(m.id);pending.delete(m.id);m.error?p.reject(new Error(m.error.message)):p.resolve(m.result);}
      if(m.method==='Runtime.exceptionThrown') errors.push(m.params.exceptionDetails.text);
    });
    function send(method,params={}) {return new Promise((resolve,reject)=>{const index=++id;pending.set(index,{resolve,reject});ws.send(JSON.stringify({id:index,method,params}));});}
    async function evaluate(expression) {const r=await send('Runtime.evaluate',{expression,returnByValue:true});if(r.exceptionDetails)throw new Error(r.exceptionDetails.text);return r.result.value;}
    await send('Runtime.enable'); await send('Page.enable');
    await send('Emulation.setDeviceMetricsOverride',{width:1440,height:900,deviceScaleFactor:1,mobile:false});
    await send('Page.navigate',{url:pathToFileURL(absolute).href});
    await waitFor(()=>evaluate("document.querySelector('#files')?.textContent === '13'"));
    assert.equal(await evaluate("document.querySelector('#rootPath').textContent"),'Sample library');
    assert.equal(await evaluate("document.querySelector('#total').textContent"),'29.5 MiB');
    assert.ok(await evaluate("!document.querySelector('#cityView').hidden && document.querySelector('#cityInfo').textContent.includes('12 towers')"));
    await evaluate("document.querySelector('#mode2').click()");
    assert.ok(await evaluate("document.querySelectorAll('#stage .tile').length>=3"));
    await evaluate("document.querySelector('#mode3').click()");
    await evaluate("document.querySelector('#list .row').click()");
    assert.equal(await evaluate("document.querySelector('#currentName').textContent"),'Games');
    await evaluate("(()=>{const i=document.querySelector('#filter');i.value='texture';i.dispatchEvent(new Event('input',{bubbles:true}));})()");
    assert.equal(await evaluate("document.querySelectorAll('#list .row').length"),1);
    await evaluate("document.querySelector('#reset').click()");
    assert.equal(await evaluate("document.querySelector('#currentName').textContent"),'Sample library');
    assert.equal(await evaluate("document.querySelector('#filter').value"),'');
    assert.ok(await evaluate("document.body.innerText.includes('@NeyzerFromNether')"));
    const anims=await evaluate("document.getAnimations().filter(a=>a.playState==='running').length");
    assert.ok(anims>0,'Expected animated backdrop in normal motion mode');
    const before=await evaluate("document.getAnimations().filter(a=>a.playState==='running')[0].currentTime");
    await delay(220);
    const after=await evaluate("document.getAnimations().filter(a=>a.playState==='running')[0].currentTime");
    assert.ok(after>before,'Animation clock advances');
    await send('Emulation.setEmulatedMedia',{features:[{name:'prefers-reduced-motion',value:'reduce'}]});
    await waitFor(()=>evaluate("document.getAnimations().filter(a=>a.playState==='running').length===0"));
    assert.deepEqual(errors,[]);
    if(process.argv[3]) {
      const shot=await send('Page.captureScreenshot',{format:'png',captureBeyondViewport:false});
      await fs.writeFile(path.resolve(process.argv[3]),Buffer.from(shot.data,'base64'));
    }
    console.log('PASS: real Chromium render, totals, map, folder click, search, reset, GitHub watermark, animation and reduced-motion, zero JS errors.');
  } finally { if(ws)ws.close(); child.kill(); await new Promise(resolve=>{if(child.exitCode!==null||child.signalCode!==null)resolve();else child.once('exit',resolve);setTimeout(resolve,3000).unref();});
    // Only delete the uniquely-created temporary test profile.
    assert.equal(path.dirname(profile),os.tmpdir()); assert.ok(path.basename(profile).startsWith('diskmap-browser-test-'));
    await fs.rm(profile,{recursive:true,force:true,maxRetries:3,retryDelay:100}).catch(()=>{});
  }
}
main().catch(e=>{console.error(e);process.exitCode=1;});
