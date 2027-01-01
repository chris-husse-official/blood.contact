// Drives a headless Firefox over WebDriver BiDi: node page.mjs live|art|wide|phone|nogl|map ADDRESS. Pictures go to target/shots.
import { spawn } from "node:child_process"; import { mkdtempSync, writeFileSync } from "node:fs"; import { join } from "node:path";
const S=join(import.meta.dirname,"../target"), AT=process.argv[3], part=process.argv[2], gl=part!=="nogl", P=mkdtempSync(join(S,"profile-"));
writeFileSync(join(P,"user.js"),gl?'user_pref("webgl.force-enabled",true);user_pref("gfx.webrender.software",true);':'user_pref("webgl.disabled",true);');
const fox=spawn(gl?(process.env.FIREFOX_GL||"firefox"):"firefox",["--headless","--no-remote","--profile",P,"--remote-debugging-port","0","about:blank"],{stdio:["ignore","ignore","pipe"]});
const kill=setTimeout(()=>{console.log("TIMEOUT");fox.kill();process.exit(1)},100000);
const url=await new Promise(r=>{let b="";fox.stderr.on("data",d=>{b+=d;const m=b.match(/WebDriver BiDi listening on (ws:\S+)/);if(m)r(m[1])})});
const ws=new WebSocket(url+"/session");await new Promise(r=>ws.onopen=r);let id=0;const wait=new Map,logs=[];
ws.onmessage=e=>{const m=JSON.parse(e.data);if(m.method==="network.responseCompleted"&&m.params.response.status>=400)logs.push("error: "+m.params.response.status+" "+m.params.request.url);if(m.method==="log.entryAdded")logs.push(m.params.level+": "+m.params.text);if(wait.has(m.id)){const[r,j]=wait.get(m.id);m.type==="error"?j(new Error(m.message)):r(m.result)}};
const go=(method,params={})=>new Promise((r,j)=>{wait.set(++id,[r,j]);ws.send(JSON.stringify({id,method,params}))});
await go("session.new",{capabilities:{}});await go("session.subscribe",{events:["log.entryAdded","network.responseCompleted"]});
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
const text=s=>js(`document.querySelector('${s}').innerText.replace(/\\s+/g,' ')`);
try{
 await load(1440,900);
 if(!gl){await view("#bench");check("plain bars without WebGL",await js("getComputedStyle(document.querySelector('.bs-fallback-bars')).display==='grid'"));await shot("t-nogl")}
 else{
 if(part==='live'){
 const marks=`[...document.querySelectorAll('.live-text mark')].map(m=>m.textContent).join()`;
 await view("#live");await until(marks+"!==''");check("live: words",await js(marks)==="sing,walking,singing",await js(marks));
 await tab("#live","dates");check("live: dates",await until(`/^\\d{4}-\\d\\d-\\d\\d/.test(${marks})`),await js(marks));
 await tab("#live","unicode");check("live: unicode",await until(`/[^\\x00-\\x7f]/.test(${marks})`),await js(marks));
 await tab("#live","broken");check("live: the crate's error",await until("document.querySelector('.live-error')?.textContent.includes('unclosed')"));await shot("t-broken");
 await tab("#live","words");await until(marks+"==='sing,walking,singing'");
 await type("#live-pattern","[hw]\\w+");check("live: typed pattern",await until(marks+"==='while,walking,home'"),await js(marks));
 await type("#live-text","été 🦀 wow");check("live: typed text",await until(marks+"==='wow'"),await js(marks));
 await view("#bench");for(const n of ["small calls","data","http","crates"]){const was=await text("#bench .bs-rail");await tab("#bench",n);await sleep(1800);check("bench: "+n,await text("#bench .bs-rail")!==was);await shot("t-bench-"+n.replace(" ",""))}
 check("bench: numbers do not touch",await js("[...document.querySelectorAll('#bench .bs-row-text')].every(r=>{const c=[...r.querySelectorAll('.bs-gain,.bs-val-blood,.bs-val-rival')].map(e=>{const g=document.createRange();g.selectNodeContents(e);return g.getBoundingClientRect()});return c.every((b,i)=>!i||b.left-c[i-1].right>=6)})"));
 }
 if(part==='art'){
 await js("scrollTo(0,0)");await sleep(300);let was=await text("#top");check("hero: install for Linux",was.includes("install.sh | sh"));await tab("#top","windows");check("hero: install for Windows",await until("document.querySelector('#top').innerText.includes('install.ps1 | iex')"));await shot("t-hero-windows");const file=()=>text("#import");check("import: package.blood names the crate",(await file()).includes('name: "regex"')&&!(await file()).includes("find_iter"));await js("document.querySelector('label[for=file-main]').click()");check("import: main.blood",(await file()).includes("find_iter")&&!(await file()).includes("Crate {"));check("no tutorial on the main page",!await js("!!document.querySelector('#steps,#beside')"));
 await view("#borrowing");was=await text("#borrowing");await js("[...document.querySelectorAll('#borrowing *')].filter(b=>b.textContent.trim().startsWith('swap')&&!b.textContent.includes('inputs')).at(-1).click()");await sleep(1800);check("borrowing: swap",await text("#borrowing")!==was);
 await tab("#borrowing","move too soon");await sleep(1500);check("borrowing: the compiler's words",(await text("#borrowing")).includes("cannot mutate or move"),await text("#borrowing"));await shot("t-borrow-bad");
 await view("#meta");was=await text("#meta");await shot("t-serde");await click("#meta [aria-label=Arthur]");check("serde: crater click",await until("document.querySelector('#meta').innerText.includes('\"Arthur\"')"),await text("#meta"));await sleep(900);await shot("t-serde-2");
 }
 if(part==='wide')for(const w of [1440,1024,768,390,320]){await load(w,844);const wide=[];for(const [r,ns] of [["#top",["windows"]],["#bench",["small calls","http"]],["#live",["broken"]],["#borrowing",["move too soon"]]])for(const n of ns){await tab(r,n);if(!await js("document.documentElement.scrollWidth<=document.documentElement.clientWidth"))wide.push(n)}check("no sideways scroll at "+w,!wide.length,wide.join())}
 if(part==='phone'){await load(390,844);for(const [i,s] of ["#top","#bench","#live","#borrowing","#meta","#types","#crates"].entries()){await view(s);await shot("t-phone-"+i)}}
 }
 if(part==='map'){
  const rows=()=>js("document.querySelectorAll('.map-rows li:not([data-is=h])').length"),find=async x=>{await type("#map-find",x);await sleep(300)};
  await js("document.querySelector('#top a[href$=\"feature-map.html\"]').click()");check("map: the link in the hero",await until("location.pathname.endsWith('/feature-map.html')&&!!document.querySelector('#map')"));await sleep(1500);
  check("map: all rows",await rows()===535,await rows());await shot("t-map");
  for(const [n,k] of [["works 301",301],["not yet 204",204],["never 10",10],["not tried 14",14],["left out 6",6]]){await tab("#map",n);await sleep(400);check("map: "+n,await rows()===k,await rows())}
  check("map: dots follow",await js("document.querySelectorAll('.map-dots span:not([data-off])').length")===0);
  await tab("#map","all");await find("HashMap");check("map: search",await js("[...document.querySelectorAll('.map-rows li:not([data-is=h])')].length>3&&[...document.querySelectorAll('.map-rows li:not([data-is=h])')].every(l=>(l.id+l.textContent).toLowerCase().includes('hashmap'))"),await rows());await shot("t-map-find");
  await find("zzzz");check("map: nothing found",await js("!!document.querySelector('.map-none')"));
  await find("a");check("map: letters after nothing",await rows()>0);
  const t0=await js("performance.now()");await find("x");
  for(const w of [1440,390,320]){await load(w,844,"tutorial.html");check("tutorial: no sideways scroll at "+w,await js("document.documentElement.scrollWidth<=document.documentElement.clientWidth"))}check("tutorial: every step",await js("(t=>['rustup toolchain install','Crate {','find_iter','hello from plain',\"Ffi has no field 'rust'\"].every(x=>t.includes(x)))(document.body.innerText)"));
  for(const w of [1440,1024,768,390,320]){await load(w,844,"feature-map.html");const wide=await js("document.documentElement.scrollWidth-document.documentElement.clientWidth");check("map: no sideways scroll at "+w,wide<=0,wide);if(w===390){await js("document.querySelector('#g-type').scrollIntoView()");await sleep(300);await shot("t-map-phone")}}
  await load(1440,900,"feature-map.html");await js("document.querySelector('#g-closure').scrollIntoView()");await sleep(400);await shot("t-map-rows");
 }
 const errors=logs.filter(l=>l.startsWith("error"));check("no console errors",!errors.length,errors.slice(0,5).join("\n"));
}catch(e){console.log("CRASH",e.message);bad++}finally{clearTimeout(kill);fox.kill()}
console.log(bad?bad+" failed":"all passed");process.exit(bad?1:0);
