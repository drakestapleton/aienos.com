// Independent browser verification only. Chrome is an external measuring tool.
// node scripts/test-learn-browser.mjs --base http://127.0.0.1:8096 --out /tmp/learn-evidence
import {spawn} from 'node:child_process';
import {mkdtempSync,rmSync,mkdirSync,writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import assert from 'node:assert/strict';
const args=Object.fromEntries(process.argv.slice(2).reduce((a,v,i,all)=>(v.startsWith('--')&&a.push([v.slice(2),all[i+1]]),a),[]));
const base=new URL(args.base).origin, out=args.out;
mkdirSync(out,{recursive:true});
const dir=mkdtempSync(join(tmpdir(),'learn-browser-'));
const proc=spawn(args.chrome||'google-chrome',['--headless=new','--disable-gpu','--disable-software-rasterizer','--no-first-run','--no-default-browser-check','--disable-background-networking','--disable-extensions',`--user-data-dir=${dir}`,'--remote-debugging-port=0','about:blank'],{stdio:['ignore','ignore','pipe']});
const exited = new Promise(resolve => proc.once('exit', resolve));
const endpoint=await new Promise((res,rej)=>{let err='';proc.stderr.on('data',d=>{err+=d;const m=/DevTools listening on (ws:\S+)/.exec(err);if(m)res(m[1]);});proc.on('exit',code=>rej(Error(`Chrome ${code}: ${err.slice(-600)}`)));});
const ws=new WebSocket(endpoint);let id=0;const waiting=new Map(),handlers=new Map();
ws.onmessage=e=>{const m=JSON.parse(e.data);if(m.id){const p=waiting.get(m.id);waiting.delete(m.id);m.error?p.reject(Error(JSON.stringify(m.error))):p.resolve(m.result);}else handlers.get(m.sessionId)?.(m);};
await new Promise((resolve,reject)=>{ws.onopen=resolve;ws.onerror=reject;});
const send=(method,params={},sessionId)=>new Promise((resolve,reject)=>{const n=++id;waiting.set(n,{resolve,reject});ws.send(JSON.stringify({id:n,method,params,sessionId}));});
const pause=ms=>new Promise(r=>setTimeout(r,ms));
const report={version:await send('Browser.getVersion'),cases:[]};
try {
for(const item of [
 {name:'chrome-desktop',width:1512,height:920,brand:'Google Chrome',hint:true},
 {name:'chrome-mobile',width:390,height:844,brand:'Google Chrome',mobile:true,hint:false},
 {name:'firefox',width:1512,height:920,ua:'Mozilla/5.0 Firefox/132.0',hint:false},
 {name:'edge',width:1512,height:920,brand:'Microsoft Edge',hint:false},
 {name:'opera',width:1512,height:920,brand:'Opera',hint:false},
 {name:'brave',width:1512,height:920,brand:'Google Chrome',brave:true,hint:false},
 {name:'chromium',width:1512,height:920,brand:'Chromium',hint:false},
 {name:'no-client-hints',width:1512,height:920,noHints:true,hint:false},
 {name:'clipboard-denied',width:1512,height:920,brand:'Google Chrome',denied:true,hint:true},
 {name:'no-js',width:390,height:844,noJs:true,hint:false},
 {name:'light',width:1512,height:920,brand:'Google Chrome',hint:true,theme:'light'},
 {name:'contrast',width:1512,height:920,brand:'Google Chrome',hint:true,theme:'contrast'},
 {name:'cvd',width:1512,height:920,brand:'Google Chrome',hint:true,theme:'cvd'}
]) {
 const {browserContextId}=await send('Target.createBrowserContext');
 const {targetId}=await send('Target.createTarget',{url:'about:blank',browserContextId});
 const {sessionId}=await send('Target.attachToTarget',{targetId,flatten:true});
 const s=(m,p)=>send(m,p,sessionId);let loaded=false;const errors=[],offsite=[],bad=[];
 handlers.set(sessionId,m=>{if(m.method==='Page.loadEventFired')loaded=true;if(m.method==='Runtime.exceptionThrown')errors.push(m.params.exceptionDetails.text+': '+m.params.exceptionDetails.exception?.description);if(m.method==='Log.entryAdded'&&m.params.entry.level==='error')errors.push(m.params.entry.text);if(m.method==='Network.responseReceived'&&m.params.response.status>=400)bad.push(m.params.response.url+' '+m.params.response.status);if(m.method==='Network.requestWillBeSent'&&!m.params.request.url.startsWith(base)&&!m.params.request.url.startsWith('data:'))offsite.push(m.params.request.url);});
 const ev=async expression=>{const r=await s('Runtime.evaluate',{expression,returnByValue:true,awaitPromise:true,userGesture:true});if(r.exceptionDetails)throw Error(r.exceptionDetails.exception?.description||r.exceptionDetails.text);return r.result.value;};
 await s('Page.enable');await s('Runtime.enable');await s('Log.enable');await s('Network.enable');
 await s('Emulation.setDeviceMetricsOverride',{width:item.width,height:item.height,deviceScaleFactor:1,mobile:!!item.mobile});
 const ua=item.ua||`Mozilla/5.0 (${item.mobile?'Linux; Android 14':'X11; Linux aarch64'}) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 ${item.mobile?'Mobile ':''}Safari/537.36`;
 await s('Network.setUserAgentOverride',{userAgent:ua,...(item.brand?{userAgentMetadata:{brands:[{brand:item.brand,version:'142'}],fullVersion:'142.0.0.0',platform:item.mobile?'Android':'Linux',platformVersion:'',architecture:'arm',model:'',mobile:!!item.mobile}}:{})});
 let init=`window.__csp=[];addEventListener('securitypolicyviolation',e=>window.__csp.push(e.violatedDirective));`;
 if(item.brave)init+=`Object.defineProperty(navigator,'brave',{value:{isBrave:async()=>true}});`;
 if(item.noHints||item.ua)init+=`Object.defineProperty(navigator,'userAgentData',{value:undefined});`;
 if(item.denied)init+=`Object.defineProperty(navigator,'clipboard',{value:{writeText:async()=>{throw Error('denied')}}});`;
 await s('Page.addScriptToEvaluateOnNewDocument',{source:init});
 if(item.noJs)await s('Emulation.setScriptExecutionDisabled',{value:true});
 await send('Browser.grantPermissions',{origin:base,browserContextId,permissions:['clipboardReadWrite','clipboardSanitizedWrite']});
 await s('Page.navigate',{url:base+'/learn/'});
 for(let i=0;i<150&&!loaded;i++)await pause(100);
 assert(loaded,'page loaded');await pause(250);
 assert.equal(await ev(`!document.getElementById('learn-chrome').hidden`),item.hint,item.name+' hint');
 assert.equal(await ev('document.documentElement.scrollWidth <= innerWidth'),true,item.name+' overflow');
 assert.equal(await ev(`document.querySelectorAll('#workflow .learn-steps > li').length`),7,'original loop retained');
 assert.equal(await ev(`!!document.querySelector('#brief pre code')`),true,'original brief retained');
 assert.equal(await ev(`document.querySelectorAll('.learn-copy:not([hidden])').length`),item.noJs?0:4);
 const storageBefore = await ev('JSON.stringify([document.cookie, Object.entries(localStorage), Object.entries(sessionStorage)])');
 if(item.name==='chrome-desktop')writeFileSync(join(out,'links.json'),JSON.stringify(await ev(`Array.from(document.querySelectorAll('a[href],link[href]')).map(a=>a.href)`),null,2));
 if(!item.noJs){
   assert.deepEqual(await ev('window.__csp'),[],item.name+' CSP');
   if(item.name==='chrome-desktop'||item.denied){
     for(const key of item.denied?['guide']:['guide','make','check','share']){
       await ev(`document.querySelector('[data-copy="prompt-${key}"]').click()`);await pause(100);
       if(item.denied)assert.match(await ev(`document.querySelector('.learn-copy-status').textContent`),/Copy command/);
       else assert.equal(await ev('navigator.clipboard.readText()'),await ev(`document.getElementById('prompt-${key}').textContent`));
     }
   }
 }
 assert.equal(await ev('JSON.stringify([document.cookie, Object.entries(localStorage), Object.entries(sessionStorage)])'),storageBefore,'copy must not change cookies or storage');
 if(item.theme)await ev(`document.documentElement.dataset.theme=${JSON.stringify(item.theme)}`);
 if(['chrome-desktop','chrome-mobile','firefox','no-js'].includes(item.name)){
   await ev("scrollTo({top:0,behavior:'instant'})");await pause(100);
   writeFileSync(join(out,item.name+'-top.png'),Buffer.from((await s('Page.captureScreenshot',{format:'png'})).data,'base64'));
 }
 await ev(`document.getElementById('ask-ai').scrollIntoView({behavior:'instant',block:'start'})`);await pause(100);
 writeFileSync(join(out,item.name+'.png'),Buffer.from((await s('Page.captureScreenshot',{format:'png'})).data,'base64'));
 assert.deepEqual(errors,[],item.name+' console');assert.deepEqual(bad,[],item.name+' HTTP');assert.deepEqual(offsite,[],item.name+' offsite');
 report.cases.push({...item,errors,bad,offsite,pass:true});
 await send('Target.disposeBrowserContext',{browserContextId});
 console.log('PASS '+item.name);
}
writeFileSync(join(out,'browser.json'),JSON.stringify(report,null,2));
} finally {await send('Browser.close').catch(()=>{});ws.close();proc.kill();await exited;rmSync(dir,{recursive:true,force:true,maxRetries:10,retryDelay:100});}
