// Drives a headless Firefox over WebDriver BiDi: node page.mjs PART ADDRESS, with the parts of test.sh. Pictures go to target/shots.
// `webgl2` is no part: it says whether this Firefox draws WebGL2, and with what.
import { spawn } from "node:child_process"; import { mkdtempSync, readFileSync, writeFileSync } from "node:fs"; import { join } from "node:path";
const S=join(import.meta.dirname,"../target"), AT=process.argv[3], part=process.argv[2], gl=part!=="nogl", P=mkdtempSync(join(S,"profile-"));
// What the build has counted and calculated from the repository, and the page has to say.
const FACTS=JSON.parse(readFileSync(join(S,"facts.json"),"utf8")),MAP=FACTS.map,RELEASE=FACTS.release,count=n=>n.toLocaleString("en-US");
writeFileSync(join(P,"user.js"),gl?'user_pref("webgl.force-enabled",true);user_pref("gfx.webrender.software",true);':'user_pref("webgl.disabled",true);');
const fox=spawn(gl?(process.env.FIREFOX_GL||"firefox"):"firefox",["--headless","--no-remote","--profile",P,"--remote-debugging-port","0","about:blank"],{stdio:["ignore","ignore","pipe"]});
const kill=setTimeout(()=>{console.log("TIMEOUT");fox.kill();process.exit(1)},100000);
const url=await new Promise(r=>{let b="";fox.stderr.on("data",d=>{b+=d;const m=b.match(/WebDriver BiDi listening on (ws:\S+)/);if(m)r(m[1])})});
const ws=new WebSocket(url+"/session");await new Promise(r=>ws.onopen=r);let id=0;const wait=new Map,logs=[];
ws.onmessage=e=>{const m=JSON.parse(e.data);if(m.method==="network.responseCompleted"&&m.params.response.status>=400)logs.push("error: "+m.params.response.status+" "+m.params.request.url);if(m.method==="log.entryAdded")logs.push(m.params.level+": "+m.params.text);if(wait.has(m.id)){const[r,j]=wait.get(m.id);m.type==="error"?j(new Error(m.message)):r(m.result)}};
const go=(method,params={})=>new Promise((r,j)=>{wait.set(++id,[r,j]);ws.send(JSON.stringify({id,method,params}))});
const {browserVersion}=(await go("session.new",{capabilities:{}})).capabilities;await go("session.subscribe",{events:["log.entryAdded","network.responseCompleted"]});
const context=(await go("browsingContext.getTree")).contexts[0].context;
const js=async x=>{const r=await go("script.evaluate",{expression:x,target:{context},awaitPromise:true});if(r.type==="exception")throw new Error(r.exceptionDetails.text+" in "+x);return r.result?.value};
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const shot=async n=>writeFileSync(join(S,"shots",n+".png"),Buffer.from((await go("browsingContext.captureScreenshot",{context})).data,"base64"));
const until=async(x,ms=6000)=>{for(const t=Date.now();Date.now()-t<ms;await sleep(60))if(await js(x))return true;return false};
const press=(...keys)=>go("input.performActions",{context,actions:[{type:"key",id:"k",actions:keys.flatMap(c=>[{type:"keyDown",value:c},{type:"keyUp",value:c}])}]});
const type=async(sel,text)=>{await js(`{const e=document.querySelector("${sel}");e.focus();e.select()}`);await press(...text)};
const click=async sel=>{const [x,y]=JSON.parse(await js(`{const e=document.querySelector('${sel}');e.scrollIntoView({block:'center',behavior:'instant'});const b=e.getBoundingClientRect();JSON.stringify([Math.round(b.x+b.width/2),Math.round(b.y+b.height/2)])}`));await go("input.performActions",{context,actions:[{type:"pointer",id:"m",actions:[{type:"pointerMove",x,y},{type:"pointerDown",button:0},{type:"pointerUp",button:0}]}]})};
const tab=async(root,n)=>{await js(`[...document.querySelectorAll('${root} [role=tab]')].find(b=>b.textContent.trim().toLowerCase()==='${n}').click()`);await sleep(150)};
const view=async sel=>{await js(`document.querySelector('${sel}').scrollIntoView()`);await sleep(1800)};
const load=async(width,height,path="")=>{await go("browsingContext.setViewport",{context,viewport:{width,height}});await go("browsingContext.navigate",{context,url:AT+path,wait:"complete"});await sleep(1200)};
let bad=0;const check=(n,ok,got)=>{console.log(ok?"ok  ":"FAIL",n,ok?"":got??"");if(!ok)bad++};
// Code on the page against the file it comes from: the lines of a section, without the comments for the tools and what all lines are indented.
const ROOT=join(import.meta.dirname,"../.."),source=f=>readFileSync(join(ROOT,f),"utf8"),section=(f,n)=>{const l=source(f).split("\n"),a=l.findIndex(x=>x.trim()==="// site: "+n),b=l.findIndex((x,i)=>i>a&&x.trim()==="// site: end"),c=l.slice(a+1,b).map(x=>x.replace(/ \/\/ (site-part|refused):.*/,"")),d=Math.min(...c.filter(x=>x.trim()).map(x=>x.search(/\S/)));return c.map(x=>x.slice(d)).join("\n")};
const code=s=>js(`[...document.querySelectorAll('${s} .source-row')].map(e=>e.textContent).join('\\n')`),same=async(n,s,f,name)=>{const got=await code(s);check(n,got===section(f,name),got)};
const text=s=>js(`document.querySelector('${s}').innerText.replace(/\\s+/g,' ')`);
if(part==='webgl2'){
 const said=await js(`(()=>{const c=document.createElement("canvas");let why="";c.addEventListener("webglcontextcreationerror",e=>why=e.statusMessage);const g=c.getContext("webgl2");if(!g)return "no: "+why;
  g.clearColor(0,1,0,1);g.clear(g.COLOR_BUFFER_BIT);const p=new Uint8Array(4);g.readPixels(0,0,1,1,g.RGBA,g.UNSIGNED_BYTE,p);return p.join()==="0,255,0,255"?"yes: "+g.getParameter(g.RENDERER):"no: it drew "+p})()`).catch(e=>"no: "+e.message);
 console.log(`Firefox ${browserVersion}, WebGL2: ${said}`);clearTimeout(kill);fox.kill();process.exit(said.startsWith("yes")?0:1);
}
try{
 await load(1440,900);
 if(!gl){await view("#bench");check("plain bars without WebGL",await js("getComputedStyle(document.querySelector('.bs-fallback-bars')).display==='grid'"));await shot("t-nogl")}
 else{
 check("WebGL2 is there",await js("!!document.createElement('canvas').getContext('webgl2')"));
 if(part==='live'){
 const marks=`[...document.querySelectorAll('.live-text mark')].map(m=>m.textContent).join()`;
 await view("#live");await until(marks+"!==''");check("live: words",await js(marks)==="sing,walking,singing",await js(marks));
 await tab("#live","dates");check("live: dates",await until(`/^\\d{4}-\\d\\d-\\d\\d/.test(${marks})`),await js(marks));
 await tab("#live","unicode");check("live: unicode",await until(`/[^\\x00-\\x7f]/.test(${marks})`),await js(marks));
 await tab("#live","broken");check("live: the crate's error",await until("document.querySelector('.live-error')?.textContent.includes('unclosed')"));await shot("t-broken");
 await tab("#live","words");await until(marks+"==='sing,walking,singing'");
 await type("#live-pattern","[hw]\\w+");check("live: typed pattern",await until(marks+"==='while,walking,home'"),await js(marks));
 await type("#live-text","été 🦀 wow");check("live: typed text",await until(marks+"==='wow'"),await js(marks));
 const dense=x=>x.replace(/\s+/g,"");await view("#bench");for(const t of [...FACTS.speed.slice(1),FACTS.speed[0]]){const n=t.label.toLowerCase(),was=await text("#bench .bs-rail");await tab("#bench",n);await sleep(1800);check("bench: "+n,await text("#bench .bs-rail")!==was);await shot("t-bench-"+n.replace(" ",""));
  const said=dense(await text("#bench .bench-headlines p"));check("bench: the sentence of "+n,said===dense(t.headline+"%"+t.sentence),said);
  const rows=JSON.parse(await js("JSON.stringify([...document.querySelectorAll('#bench .bs-row-text[aria-hidden=false]')].map(r=>['.bs-lbl .bs-sr-only','.bs-gain','.bs-val-blood','.bs-val-rival'].map(c=>r.querySelector(c).innerText)))")).map(r=>dense(r.join()));check("bench: the rows of "+n,rows.join("\n")===t.rows.map(r=>dense([r.name,r.gain,r.blood,r.rust].join())).join("\n"),rows.join("\n"))}
 check("bench: numbers do not touch",await js("[...document.querySelectorAll('#bench .bs-row-text')].every(r=>{const c=[...r.querySelectorAll('.bs-gain,.bs-val-blood,.bs-val-rival')].map(e=>{const g=document.createRange();g.selectNodeContents(e);return g.getBoundingClientRect()});return c.every((b,i)=>!i||b.left-c[i-1].right>=6)})"));
 }
 if(part==='art'){
 await js("scrollTo(0,0)");await sleep(300);let was;const typed=f=>source("examples/start/"+f).split("\n").map(l=>l.trim()).find((l,i,a)=>a[i-1]==="# site: install").replace(/ # site-part: .*/,"").replace("$RELEASE",RELEASE),command=()=>js("[...document.querySelectorAll('#top .ink-scene')].find(e=>!e.inert&&e.getAttribute('aria-hidden')!=='true').querySelector('.start-lines').textContent.trim()");
 check("hero: install for Linux",await command()===typed("commands.sh"),await command());await tab("#top","windows");await sleep(900);check("hero: install for Windows",await command()===typed("install.ps1"),await command());await shot("t-hero-windows");check("hero: a link to the release",await js(`!!document.querySelector('#top a[href$="releases/tag/${RELEASE}"]')`));check("hero: the release is named",!(await js("document.documentElement.outerHTML")).includes("releases/latest"));check("no code that the release cannot run",!await js("!!document.querySelector('#import')||document.documentElement.outerHTML.includes('tutorial')"));
 const crates=JSON.parse(await js("JSON.stringify([...document.querySelectorAll('#crates .crates li')].map(l=>l.textContent))"));check("crates: all of them",crates.join()===FACTS.crates.join(),crates.join());was=(await text("#crates")).toLowerCase();check("crates: their number",was.startsWith(`${FACTS.crate_count} crates`),was);
 check("crates: their tests",was.includes(`${count(FACTS.tests_pass)} of ${count(FACTS.tests_all)} of the crates' own tests pass from blood, in the ${FACTS.ported} crates`),was);was=await text("#not-yet");check("not yet: the number of features",was.includes(`${MAP.all-MAP.works} of ${MAP.all} features`),was);
 // Each row against the parts of the tested files that the builder names, in its order.
 const cross=JSON.parse(await js("JSON.stringify([...document.querySelectorAll('#types .cross li code')].map(c=>c.textContent))")),parts=[...source("landing_page/builder/main.blood").matchAll(/code_word\("(.+?)#(.+?)", "(.+?)"/g)].map(([,f,n,p])=>{const l=source(f).split("\n");return l.slice(l.findIndex(x=>x.trim()==="// site: "+n)).join("\n").match(new RegExp(`// site-part: ${p} "(.+)"`))[1]});check("types: each side is its file",cross.length>0&&cross.join("\n")===parts.join("\n"),cross.join("\n"));
 await view("#borrowing");was=await text("#borrowing");const B="examples/borrowing/";await same("borrowing: the function is its file",".loan-compare .home-source",B+"bridge/src/lib.rs","longer");await same("borrowing: the call is its test",".loan-compare .rust-example",B+"src/main.blood","call");await js("[...document.querySelectorAll('#borrowing *')].filter(b=>b.textContent.trim().startsWith('swap')&&!b.textContent.includes('inputs')).at(-1).click()");await sleep(1800);check("borrowing: swap",await text("#borrowing")!==was);await same("borrowing: swapped, the other test",".loan-compare .rust-example",B+"src/main.blood","call-swapped");await same("borrowing: swapped, the other refusal",".loan-caller",B+"refused/src/move_too_soon_swapped.blood","refused");
 await tab("#borrowing","move too soon");await sleep(1500);check("borrowing: the compiler's words",await js("document.querySelector('.loan-error').textContent")===source(B+"expected/move-too-soon-swapped.txt").trim(),await text("#borrowing"));await shot("t-borrow-bad");
 await view("#meta");const SERDE="examples/serde/";await shot("t-serde");await same("serde: the struct is its file","#meta",SERDE+"src/main.blood","observation");
 const json=()=>js("(()=>{const f=e=>e.nodeType===3?e.data:e.getAttribute('aria-hidden')==='true'?'':[...e.childNodes].map(f).join('');const [target,tail]=document.querySelector('#meta .observed-json').children,[crater,end]=tail.children;return [f(target.previousSibling),'  '+f(target),...f(crater)?['  '+f(crater)]:[],f(end)].join('\\n')+'\\n'})()");
 const wrote=async(n,f)=>{for(const t=Date.now();Date.now()-t<4000&&await json()!==source(SERDE+f);await sleep(60));check("serde: "+n,await json()===source(SERDE+f),await json())};
 await wrote("what is in herschel.txt","expected/herschel.txt");await click("#meta [aria-label=Herschel]");await wrote("no crater","expected/none.txt");await click("#meta [aria-label=Merlin]");await wrote("Merlin","expected/merlin.txt");await click("#meta [aria-label=Arthur]");await wrote("Arthur","expected/arthur.txt");await sleep(900);await shot("t-serde-2");
 }
 if(part==='wide')for(const w of [1440,1024,768,390,320]){await load(w,844);const wide=[];for(const [r,ns] of [["#top",["windows"]],["#bench",["small calls","http"]],["#live",["broken"]],["#borrowing",["move too soon"]]])for(const n of ns){await tab(r,n);if(!await js("document.documentElement.scrollWidth<=document.documentElement.clientWidth"))wide.push(n)}check("no sideways scroll at "+w,!wide.length,wide.join());const out=await js("[...document.querySelectorAll('#types .cross li > *')].filter(c=>c.scrollWidth>c.clientWidth&&c.className!=='wire').map(c=>c.textContent).join()");check("types: nothing sticks out at "+w,!out,out)}
 if(part==='phone'){await load(390,844);for(const [i,s] of ["#top","#bench","#live","#borrowing","#meta","#types","#crates"].entries()){await view(s);await shot("t-phone-"+i)}}
 }
 if(part==='map'){
  const rows=()=>js("document.querySelectorAll('.map-rows li:not([data-is=h])').length"),find=async x=>{await type("#map-find",x);await sleep(300)};
  await js("document.querySelector('#top a[href$=\"feature-map.html\"]').click()");check("map: the link in the hero",await until("location.pathname.endsWith('/feature-map.html')&&!!document.querySelector('#map')"));await sleep(1500);
  check("map: all rows",await rows()===MAP.all+MAP["left out"],await rows());await shot("t-map");check("map: the numbers in its head",(await text(".map-head .bs-stamp")).toLowerCase()===`${MAP.works} of ${MAP.all}`,await text(".map-head"));
  for(const [name,k] of Object.entries(MAP).filter(([name])=>name!=="all")){const n=`${name} ${k}`;await tab("#map",n);await sleep(400);check("map: "+n,await rows()===k,await rows())}
  check("map: dots follow",await js("document.querySelectorAll('.map-dots span:not([data-off])').length")===0);
  await tab("#map","all");await find("HashMap");check("map: search",await js("[...document.querySelectorAll('.map-rows li:not([data-is=h])')].length>3&&[...document.querySelectorAll('.map-rows li:not([data-is=h])')].every(l=>(l.id+l.textContent).toLowerCase().includes('hashmap'))"),await rows());await shot("t-map-find");
  await find("zzzz");check("map: nothing found",await js("!!document.querySelector('.map-none')"));
  await find("a");check("map: letters after nothing",await rows()>0);
  const t0=await js("performance.now()");await find("x");
  for(const w of [1440,1024,768,390,320]){await load(w,844,"feature-map.html");const wide=await js("document.documentElement.scrollWidth-document.documentElement.clientWidth");check("map: no sideways scroll at "+w,wide<=0,wide);if(w===390){await js("document.querySelector('#g-type').scrollIntoView()");await sleep(300);await shot("t-map-phone")}}
  await load(1440,900,"feature-map.html");await js("document.querySelector('#g-closure').scrollIntoView()");await sleep(400);await shot("t-map-rows");
 }
 const errors=logs.filter(l=>l.startsWith("error"));check("no console errors",!errors.length,errors.slice(0,5).join("\n"));
}catch(e){console.log("CRASH",e.message);bad++}finally{clearTimeout(kill);fox.kill()}
console.log(bad?bad+" failed":"all passed");process.exit(bad?1:0);
