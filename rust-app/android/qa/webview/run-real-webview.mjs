#!/usr/bin/env node
// Genuine Android WebView only. Must be run in the isolated namespace wrapper.
import fs from 'node:fs';
import path from 'node:path';
import {execFileSync, spawn} from 'node:child_process';
import {createHash} from 'node:crypto';
import {scenario, ORIGIN, PROFILE, routes} from './fixtures.mjs';
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const [repo,out,apk]=process.argv.slice(2).map(x=>path.resolve(x));
if (!repo||!out||!apk || process.env.CU_WEBVIEW_ISOLATED!=='1') throw Error('Use run-isolated.sh, never a connected personal device');
const interfaces=JSON.parse(execFileSync('ip',['-json','link'],{encoding:'utf8'}));
if(interfaces.length!==1 || interfaces[0].ifname!=='lo') throw Error('Network namespace is not loopback-only');
const pkg=fs.readFileSync(out+'/package.txt','utf8').trim();
if(!/^com\.aryan\.custudentportal\.rustpreview(\.[a-z]+)?$/.test(pkg))throw Error('Unexpected package');
const adbArgs=['-s','emulator-5580'];
function adb(args,binary=false,timeout=15000){return execFileSync('adb',[...adbArgs,...args],{encoding:binary?undefined:'utf8',timeout,maxBuffer:20*1024*1024});}
const prop=name=>adb(['shell','getprop',name]).trim();
if(prop('ro.kernel.qemu')!=='1' || prop('ro.build.type')!=='user' || prop('ro.build.tags').includes('test-keys') || !prop('ro.build.tags').includes('release-keys'))throw Error('Requires stock Google Play user/release-keys emulator; do not spoof properties');
const image={type:prop('ro.build.type'),tags:prop('ro.build.tags'),fingerprint:prop('ro.build.fingerprint'),api:prop('ro.build.version.sdk'),webview:adb(['shell','dumpsys','webviewupdate'])};
if(Number(image.api)<33)throw Error('This lab targets Android API 34+');
const hash=()=>createHash('sha256').update(fs.readFileSync(apk)).digest('hex');
const beforeHash=hash();
for(const file of [apk,out+'/instrumentation/fixture-runner.apk']){
  // PackageManager may need longer than ordinary shell reads on a cold stock AVD.
  // One bounded attempt per synthetic APK, no app or admission policy changes.
  const installed=adb(['install',file],false,120000);
  if(!/(?:^|\n)Success\s*$/m.test(installed))throw Error('Fixture APK installation did not report Success');
  console.log('CU_WEBVIEW_INSTALL_OK '+path.basename(file));
}
let clients=[];
class CDP {
  constructor(ws){this.ws=ws;this.next=0;this.waiters=new Map();this.onEvent=()=>{};
    ws.onmessage=e=>{const m=JSON.parse(e.data);if(m.id){const p=this.waiters.get(m.id);if(p){this.waiters.delete(m.id);clearTimeout(p.timer);m.error?p.reject(Error(JSON.stringify(m.error))):p.resolve(m.result);}}else this.onEvent(m);};
    ws.onclose=()=>{for(const p of this.waiters.values()){clearTimeout(p.timer);p.reject(Error('WebView target closed'));}this.waiters.clear();};}
  static async open(url){const ws=new WebSocket(url);await new Promise((yes,no)=>{ws.onopen=yes;ws.onerror=no});const c=new CDP(ws);clients.push(c);return c;}
  send(method,params={},sessionId){const id=++this.next;return new Promise((resolve,reject)=>{const timer=setTimeout(()=>{this.waiters.delete(id);reject(Error('CDP timeout '+method));},10000);this.waiters.set(id,{resolve,reject,timer});this.ws.send(JSON.stringify({id,method,params,...(sessionId?{sessionId}:{})}));});}
  async eval(expression){const r=await this.send('Runtime.evaluate',{expression,returnByValue:true});if(r.exceptionDetails)throw Error('Browser evaluation failed');return r.result?.value;}
  close(){this.ws.close();}
}
async function until(label,fn,ms=30000){const end=Date.now()+ms;let last;while(Date.now()<end){try{const v=await fn();if(v)return v}catch(e){if(e.terminal)throw e;last=e.message+(e.cause?.code?' ['+e.cause.code+']':'');}await sleep(150);}throw Error(label+' timed out'+(last?': '+last:''));}
function terminal(message){const error=Error(message);error.terminal=true;return error;}
let port;
async function targets(){const r=await fetch(`http://127.0.0.1:${port}/json/list`,{signal:AbortSignal.timeout(1500)});if(!r.ok)throw Error('DevTools HTTP '+r.status);const list=await r.json();if(!Array.isArray(list))throw Error('DevTools target list is not an array');return list;}

// loadDataWithBaseURL sets the security origin/base separately from the
// history/DevTools URL. Do not infer this local page's identity from target.url.
const APP_BASE='https://cu-preview.invalid/';
const APP_ORIGIN='https://cu-preview.invalid';
function urlMetadata(raw){
  if(typeof raw!=='string')return {scheme:'missing',origin:null};
  const scheme=/^([a-z][a-z0-9+.-]*):/i.exec(raw)?.[1]?.toLowerCase();
  if(!scheme)return {scheme:'invalid',origin:null};
  // In particular never print data: contents, path, query, fragment or title.
  if(!['http','https','ws','wss'].includes(scheme))return {scheme,origin:null};
  try{return {scheme,origin:new URL(raw).origin};}catch{return {scheme:'invalid',origin:null};}
}
function ownedPageSocket(raw){
  try{const u=new URL(raw);return u.protocol==='ws:'&&['127.0.0.1','localhost','[::1]'].includes(u.hostname)
    &&u.port===String(port)&&!u.username&&!u.password&&!u.search&&!u.hash&&/^\/devtools\/page\/[A-Za-z0-9_-]+$/.test(u.pathname);}catch{return false;}
}
const localProbe=`(()=>{
  const origin=typeof window.origin==='string'?window.origin:null;
  let baseOrigin=null,baseMatches=false;
  try{const u=new URL(document.baseURI);baseOrigin=u.origin;baseMatches=u.href===${JSON.stringify(APP_BASE)};}catch{}
  const anchors=Array.from(document.querySelectorAll('a[href]')).filter(a=>{
    const r=a.getBoundingClientRect(),s=getComputedStyle(a);
    return a.href===${JSON.stringify(APP_BASE+'portal/students')}
      &&a.textContent.replace(/\\s+/g,' ').trim()==='Login with CUIMS'
      &&r.width>0&&r.height>0&&s.display!=='none'&&s.visibility==='visible'&&Number(s.opacity)>0
      &&a.getAttribute('aria-disabled')!=='true';
  });
  // No HTML, input values, credentials or page text leave the target.
  return {topFrame:window===window.top,origin,baseOrigin,baseMatches,loginCount:anchors.length};
})()`;
function validLocalProof(proof){return proof?.topFrame===true&&proof.origin===APP_ORIGIN
  &&proof.baseOrigin===APP_ORIGIN&&proof.baseMatches===true&&proof.loginCount===1;}
async function selectLocalTarget(state){
  const list=await targets();
  state.targetSummary=list.slice(0,12).map(t=>({type:String(t.type||'').slice(0,30),url:urlMetadata(t.url)}));
  const pages=list.filter(t=>t.type==='page');
  // Before the first portal tap a fresh install must have exactly one local
  // page in this already PID-owned socket. Never pick the first arbitrary tab.
  if(pages.length>1)throw terminal('Ambiguous initial page targets in owned app socket');
  if(pages.length!==1)return null;
  const t=pages[0],metadata=urlMetadata(t.url);
  if((['http','https'].includes(metadata.scheme)&&metadata.origin!==APP_ORIGIN)
      ||!['http','https','about','data'].includes(metadata.scheme)){
    throw terminal('Initial page metadata identifies a non-local document');
  }
  if(!ownedPageSocket(t.webSocketDebuggerUrl))throw terminal('Page debugger endpoint is not on the owned ADB forward');
  let c;
  try{
    c=await CDP.open(t.webSocketDebuggerUrl);
    const proof=await c.eval(localProbe);
    state.localDom={topFrame:proof?.topFrame===true,origin:urlMetadata(proof?.origin).origin,
      baseOrigin:urlMetadata(proof?.baseOrigin).origin,baseMatches:proof?.baseMatches===true,
      loginCount:Number.isSafeInteger(proof?.loginCount)?proof.loginCount:null};
    if(!validLocalProof(proof)){c.close();clients=clients.filter(x=>x!==c);return null;}
    return {target:t,client:c,proof};
  }catch(e){if(c){c.close();clients=clients.filter(x=>x!==c);}throw e;}
}
function nativeUiSummary(){
  try{
    // Only visible native TextView labels in our fresh synthetic app, not
    // EditText/input/password values, coordinates, screenshots or full XML.
    const xml=nativeText();const labels=[];
    for(const tag of xml.match(/<node\b[^>]*>/g)||[]){
      const attrs=Object.fromEntries(Array.from(tag.matchAll(/([\w-]+)="([^"]*)"/g),m=>[m[1],m[2]]));
      if(attrs.package!==pkg||attrs.class!=='android.widget.TextView'||attrs.password==='true'||!attrs.text)continue;
      const text=attrs.text.replace(/\s+/g,' ').slice(0,200);if(!labels.includes(text))labels.push(text);
      if(labels.length===20)break;
    }
    return {textViewLabels:labels};
  }catch{return {error:'bounded native UI label probe failed'};}
}

function dbFiles(){return adb(['shell','run-as',pkg,'ls','no_backup']).trim().split(/\s+/).filter(n=>/^cuims-[A-Za-z0-9_-]+\.sqlite$/.test(n));}
async function tap(c,selector){const p=await c.eval(`(()=>{const e=document.querySelector(${JSON.stringify(selector)});if(!e)return null;e.scrollIntoView({block:'center'});const r=e.getBoundingClientRect();return {x:r.left+r.width/2,y:r.top+r.height/2};})()`);if(!p)throw Error('Missing UI control '+selector);await c.send('Input.dispatchTouchEvent',{type:'touchStart',touchPoints:[p]});await c.send('Input.dispatchTouchEvent',{type:'touchEnd',touchPoints:[]});}
function nativeText(){// Fresh emulator contains only synthetic pages; do not use this on a user device.
  adb(['shell','uiautomator','dump','/data/local/tmp/cuims-fixture-window.xml']);return adb(['exec-out','cat','/data/local/tmp/cuims-fixture-window.xml']);}
function copyDb(dir){const files=dbFiles();if(files.length!==1)throw Error('Expected exactly one synthetic academic database');fs.mkdirSync(dir,{recursive:true});const name=files[0];
  for(const suffix of ['', '-wal','-shm']){try{fs.writeFileSync(dir+'/observed.sqlite'+suffix,adb(['exec-out','run-as',pkg,'cat','no_backup/'+name+suffix],true));}catch(e){if(!suffix)throw e;}}
  return JSON.parse(execFileSync('python3',[path.join(path.dirname(new URL(import.meta.url).pathname),'verify-synthetic-db.py'),dir+'/observed.sqlite'],{encoding:'utf8'}));}
// Metadata/exception diagnostics from the fresh, network-isolated fixture
// emulator only. Never dumps cookies, inputs, databases, app files or environment.
const bounded=(value,limit=6000)=>String(value).slice(-limit);
function safeAdb(args){try{return adb(args).trim();}catch(e){return bounded('ERROR '+e.message+'\n'+(e.stderr||''),1500);}}
function runnerOutput(dir){try{return bounded(fs.readFileSync(dir+'/instrumentation.log','utf8'));}catch{return '';}}
function appPids(){return safeAdb(['shell','pidof',pkg]).split(/\s+/).filter(x=>/^\d+$/.test(x));}
function debugSockets(){return safeAdb(['shell','cat','/proc/net/unix']).split('\n').map(x=>x.trim().split(/\s+/).at(-1)).filter(x=>/^@?webview_devtools_remote_\d+$/.test(x));}

// Metadata only, on the disposable fixture emulator under the app's own UID.
// Paths are fixed app-local names; never inspect SQLite contents, IDs or cookies.
function privateStorageMetadata(){
  const fixed=['no_backup','no_backup/cu-account-alias-v1',
    'no_backup/cu-account-alias-v1/registry.lock','no_backup/cu-account-alias-v1/aliases.sqlite'];
  function stat(relative){
    const raw=safeAdb(['shell','run-as',pkg,'stat','-c','%a,%u,%g,%s,%h,%F',relative]);
    const m=/^(\d+),(\d+),(\d+),(\d+),(\d+),([^\r\n]+)$/.exec(raw);
    return m?{mode:m[1],uid:Number(m[2]),gid:Number(m[3]),bytes:Number(m[4]),links:Number(m[5]),type:m[6],zeroLength:m[4]==='0'}:
      {unavailable:true,reason:raw.includes('No such file')?'absent':raw.includes('Permission denied')?'permission-denied':'stat-failed'};
  }
  let databases=null;try{databases=dbFiles();}catch{}
  const physical=safeAdb(['shell','run-as',pkg,'readlink','-f','no_backup']);
  const roots=['/data/user/0/'+pkg+'/no_backup','/data/data/'+pkg+'/no_backup'];
  return {canonicalRoot:roots.includes(physical)?physical.replace(pkg,'<package>'):'unavailable-or-unexpected',
    knownFiles:fixed.map(relative=>({relative,...stat(relative)})),
    academicDatabaseCount:databases?.length??null,
    academicDatabases:(databases||[]).slice(0,2).map((name,index)=>({index,...stat('no_backup/'+name)}))};
}
function syntheticFlowSummary(f,finalServed,unexpected,fatal){
  const names=new Set(['dashboard','profile',...Object.keys(routes)]);
  return {scenario:f.name,profileGets:f.profileGets,finalProfileServed:finalServed,
    visited:f.visited.slice(0,40).map(name=>names.has(name)?name:'unknown'),
    unexpectedRequestCount:unexpected.length,fatalPresent:!!fatal};
}

async function diagnostics(dir,state,inst,error){
  const pids=[...new Set([...state.pids,...appPids()])].slice(-3);
  const details={classification:'fixture lab setup/flow failure, NOT acceptance pass',
    error:error.message,cause:error.cause?.code||null,phase:state.phase,pids,
    syntheticFlow:state.syntheticFlow||null,privateStorage:privateStorageMetadata(),
    forwardPort:port||null,observedSockets:debugSockets().slice(-12),
    targetSummary:state.targetSummary||[],localDom:state.localDom||null,nativeUi:nativeUiSummary(),
    forwards:bounded(safeAdb(['forward','--list']),1800),
    runner:{exitCode:inst.exitCode,signalCode:inst.signalCode,output:runnerOutput(dir)},
    webviewProvider:bounded(image.webview,3000),
    appProcesses:bounded(safeAdb(['shell','ps','-A']).split('\n').filter(x=>x.includes(pkg)).join('\n'),1200),
    instrumentation:bounded(safeAdb(['shell','pm','list','instrumentation']).split('\n').filter(x=>x.includes('org.cuportal.fixtureqa')||x.includes(pkg)).join('\n'),1200),
    logcat:pids.map(pid=>({pid,output:bounded(safeAdb(['logcat','-d','-v','brief','--pid='+pid,'-t','100','AndroidRuntime:V','WebViewFactory:V','chromium:W','cr_WebViewFactoryProvider:V','*:S']),6000)}))};
  if(port){try{const r=await fetch(`http://127.0.0.1:${port}/json/version`,{signal:AbortSignal.timeout(1500)});details.endpoint={status:r.status,body:bounded(await r.text(),1800)};}catch(e){details.endpoint={error:e.message,cause:e.cause?.code||null};}}
  fs.writeFileSync(dir+'/diagnostics.json',JSON.stringify(details,null,2));
  console.error('CU_WEBVIEW_DIAGNOSTICS '+JSON.stringify(details));
}
const results=[];
for(let round=1;round<=2;round++)for(const name of ['bootstrap','delayed-profile','same-document','wrong-final-uid','missing-profile-uid']){
  const f=scenario(name,repo);const dir=`${out}/round-${round}/${name}`;fs.mkdirSync(dir,{recursive:true});
  const log=fs.openSync(dir+'/instrumentation.log','w');
  adb(['shell','am','force-stop',pkg]);adb(['shell','pm','clear',pkg]);
  const inst=spawn('adb',[...adbArgs,'shell','am','instrument','-w','org.cuportal.fixtureqa/.FixtureInstrumentation'],{stdio:['ignore',log,log]});
  let fatal=null; const unexpected=[]; let portal,local,browser,remote,servedProfileFinal=false;
  const state={phase:'instrumentation-start',pids:[]};port=undefined;let spawnError=null;
  inst.on('error',e=>{spawnError=e;});
  try{
    // A process can exist before Instrumentation creates a WebView, or exit
    // during provider/native initialization. ADB happily forwards an absent
    // Unix socket, so PID existence alone is not DevTools readiness.
    await until('instrumentation ready',async()=>{
      if(spawnError)throw terminal('Could not start instrumentation: '+spawnError.message);
      if(inst.exitCode!==null||inst.signalCode!==null)throw terminal('Instrumentation exited before ready; see bounded runner output');
      state.pids=[...new Set([...state.pids,...appPids()])];
      return /(?:^|\n)INSTRUMENTATION_STATUS: fixtureRunner=ready\r?(?:\n|$)/.test(runnerOutput(dir));
    },60000);
    state.phase='discover-own-devtools-socket';
    const socket=await until('observed app WebView socket',async()=>{
      if(inst.exitCode!==null||inst.signalCode!==null)throw terminal('Instrumentation exited during socket discovery');
      const currentPids=appPids();state.pids=[...new Set([...state.pids,...currentPids])];
      return debugSockets().find(socket=>currentPids.includes(socket.match(/_(\d+)$/)[1]));
    },30000);
    port=adb(['forward','tcp:0','localabstract:'+socket.replace(/^@/,'')]).trim();
    if(!/^\d{1,5}$/.test(port)||Number(port)<1||Number(port)>65535)throw terminal('ADB returned an invalid forward port');
    state.phase='fetch-devtools-target-list';
    state.phase='local-device-admission';
    const selected=await until('unique owned local WebView / genuine admission / Login with CUIMS',()=>selectLocalTarget(state),60000);
    local=selected.client;
    console.log('CU_WEBVIEW_DISCOVERY '+JSON.stringify({pids:state.pids,socket,port:Number(port),targetUrl:urlMetadata(selected.target.url),localDom:state.localDom}));
    if(dbFiles().length)throw Error('Fresh install has academic data');
    const oldIds=new Set((await targets()).map(t=>t.id));
    const version=await (await fetch(`http://127.0.0.1:${port}/json/version`)).json();
    if(!version.webSocketDebuggerUrl)throw Error('BLOCKED: WebView lacks browser-level DevTools endpoint');
    browser=await CDP.open(version.webSocketDebuggerUrl);
    const sessions=new Map();
    function child(id){return {send:(method,params={})=>browser.send(method,params,id),eval:async expression=>{
      const r=await browser.send('Runtime.evaluate',{expression,returnByValue:true},id);
      if(r.exceptionDetails)throw Error('Browser evaluation failed');return r.result?.value;
    }};}
    browser.onEvent=m=>{
      (async()=>{
        if(m.method==='Target.attachedToTarget'){
          const {sessionId,targetInfo}=m.params;const c=child(sessionId);sessions.set(sessionId,c);
          if(targetInfo.type==='page'&&!oldIds.has(targetInfo.targetId)){
            if(remote)throw Error('Unexpected second new page target');
            remote={id:targetInfo.targetId};portal=c;
            // Pause-at-creation avoids a network-error race: the real app
            // closes its portal on an initial failed request. Install the
            // synthetic transport before allowing the real navigation to run.
            await c.send('Fetch.enable',{patterns:[{urlPattern:'*',requestStage:'Request'}]});
          }
          await c.send('Runtime.runIfWaitingForDebugger');
        }else if(m.method==='Fetch.requestPaused'){
          const c=sessions.get(m.sessionId);if(!c)throw Error('Unknown fixture CDP session');
          const p=m.params;const answer=f.response(p.request.url,p.request.method);
          if(!answer){unexpected.push(p.request.url);await c.send('Fetch.failRequest',{requestId:p.requestId,errorReason:'BlockedByClient'});return;}
          if(answer.final){if(dbFiles().length)throw Error('Academic rows written before fresh final Profile proof');servedProfileFinal=true;}
          await c.send('Fetch.fulfillRequest',{requestId:p.requestId,responseCode:200,responseHeaders:[{name:'Content-Type',value:'text/html; charset=utf-8'},{name:'Cache-Control',value:'no-store'}],body:Buffer.from(answer.body).toString('base64')});
        }
      })().catch(e=>{fatal=e;});
    };
    await browser.send('Target.setAutoAttach',{autoAttach:true,waitForDebuggerOnStart:true,flatten:true});
    state.phase='official-webview-autoattach';
    await tap(local,'a[href*="portal/students"]');
    await until('official WebView auto-attached before first navigation',async()=>{if(fatal)throw fatal;return portal;});
    await until('synthetic sign-in document',()=>portal.eval(`!!document.getElementById('fixture-login')`));
    await sleep(2500);if(dbFiles().length||f.profileGets)throw Error('Started capture while sign-in controls were present');
    state.phase='post-login-flow';
    await tap(portal,'#fixture-login'); // last user action; no Sync now / Profile tap.
    if(f.expectedSave){
      let lastSaveDenialProbe=0;
      await until('automatic save and return to the app',async()=>{
        if(fatal)throw fatal;
        if(servedProfileFinal&&Date.now()-lastSaveDenialProbe>=3000){
          lastSaveDenialProbe=Date.now();
          // A real native save denial is terminal, never cured by a longer wait.
          if(nativeText().includes('CUIMS save not confirmed'))throw terminal('Native save denied after final Profile; no automatic retry');
        }
        const list=await targets();
        const closed=!list.some(t=>t.id===remote.id);
        return closed&&await local.eval(`document.body.innerText.includes('Unlock saved academics')`);
      },100000);
      if(fatal)throw fatal;
      if(!servedProfileFinal)throw Error('No final Profile proof');
      for(const key of Object.keys(routes))if(!f.visited.includes(key))throw Error('Section not visited '+key);
      const db=copyDb(dir);results.push({round,name,result:'pass',automaticReturn:true,profileGets:f.profileGets,visited:f.visited,db});
    }else{
      await until('negative terminal message',async()=>{if(fatal)throw fatal;return f.profileGets>0&&/Nothing was saved/.test(nativeText())&&/could not|did not|conflicting/i.test(nativeText());},100000);
      const count=f.visited.length;await sleep(12000);
      if(fatal)throw fatal;
      if(dbFiles().length)throw Error('Negative case wrote academic data');
      if(f.visited.length!==count)throw Error('Negative case continued navigating');
      if(name==='wrong-final-uid'&&!servedProfileFinal)throw Error('Wrong-account negative did not reach final proof');
      results.push({round,name,result:'pass',saved:false,stopped:true,profileGets:f.profileGets,visited:f.visited});
    }
    if(unexpected.length)throw Error('Unexpected request(s): '+JSON.stringify(unexpected));
    fs.writeFileSync(dir+'/receipt.json',JSON.stringify(results.at(-1),null,2));
  }catch(e){state.syntheticFlow=syntheticFlowSummary(f,servedProfileFinal,unexpected,fatal);fs.writeFileSync(dir+'/failure.json',JSON.stringify({error:e.message,fatal:fatal?.message,visited:f.visited,unexpected},null,2));await diagnostics(dir,state,inst,e);throw e;}
  finally{for(const c of clients)c.close();clients=[];safeAdb(['shell','am','force-stop',pkg]);inst.kill();fs.closeSync(log);if(port&&/^\d+$/.test(port))safeAdb(['forward','--remove','tcp:'+port]);}
}
if(hash()!==beforeHash)throw Error('Application APK changed');
fs.writeFileSync(out+'/webview-receipt.json',JSON.stringify({classification:'genuine Android WebView; synthetic local documents only',liveCuims:false,physicalPhone:false,apkSha256:beforeHash,image,results},null,2));
console.log(JSON.stringify({scenarios:results.length,genuineWebView:true,liveCuims:false,physicalPhone:false,apkSha256:beforeHash}));


