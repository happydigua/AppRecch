const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");
const source=fs.readFileSync("crates/desktop/ui/app.js","utf8");
function part(start,end) {
  const pos=source.indexOf(start);
  const last=source.indexOf(end,pos+start.length);
  assert(pos>=0 && last>pos);
  return source.slice(pos,last);
}
function publishContext() {
  const app = {
    id: "app", package_dir: "/build", android_package: "org.example.current",
    ios_bundle_id: "org.example.current", harmony_bundle: "org.example.current",
    store_ids: { microsoft: "store-id" }, stores: ["oppo", "google_play", "tencent"],
  };
  const kinds = {
    google_play: ["aab","apk"], oppo: ["apk"], tencent: [], rustore: ["apk"],
    huawei_harmony: ["app"], mac_app_store: ["pkg"], microsoft: ["msixbundle","msix","appx"],
  };
  const ctx = {
    app, currentApp: () => ctx.app,
    findStore: id => kinds[id] && {id, publishing: { package_kinds: kinds[id] }},
    state: { pkgs: { app: app.id, list: [] }, pkgDirScan: { app: app.id, items: [] }, statusByApp: {} },
    location: { hash: "" }, render: () => {}, errText: String,
  };
  vm.runInNewContext(part("function canRelease(", "function ensureRelState") +
    part("function storeVersionRelation(", "// Install packages:") +
    part("function syncScannedPkgsToStores(", 'window.__TAURI__?.event?.listen("tauri://drag-drop"'), ctx);
  return ctx;
}

function scanned(kind, version_code, name = "org.example.current", path = name + "." + kind) {
  return { path, info: {
    kind, package: name, path, version_code, sha256: String(version_code),
    platform: kind === "msix" ? "windows" : "android",
  }};
}

test("package selection follows the release engine and checks app identity", () => {
  const ctx = publishContext();
  const pkg=(...kinds)=>kinds.map(kind=>scanned(kind,1).info);
  assert.equal(ctx.pkgFor("google_play",pkg("apk","aab")).kind,"aab");
  assert.equal(ctx.pkgFor("microsoft",pkg("appx","msix","msixbundle")).kind,"msixbundle");
  assert.equal(ctx.pkgFor("huawei_harmony",pkg("hap")),undefined);
  assert.equal(ctx.pkgFor("rustore",pkg("aab")),undefined);
  assert.equal(ctx.pkgFor("mac_app_store",pkg("ipa","pkg")).kind,"pkg");
  assert.equal(ctx.pkgFor("tencent",pkg("apk")),undefined);
  assert.equal(ctx.pkgFor("unknown",pkg("apk")),undefined);
  assert.equal(ctx.pkgFor("oppo",[scanned("apk",9,"org.example.other").info]), undefined);
  assert.equal(ctx.pkgFor("oppo",pkg("apk"),{}), undefined);
});

test("scan ignores foreign builds, skips query-only stores and picks both APK and AAB in either order", () => {
  for (const order of [["oppo","google_play"],["google_play","oppo"]]) {
    const ctx=publishContext();
    ctx.app.stores=[...order,"tencent"];
    ctx.state.statusByApp.app={rows:[{store:"oppo",state:{status:"live",version_code:2}}]};
    ctx.state.pkgDirScan.items=[scanned("apk",2,"foreign"),scanned("apk",3),scanned("aab",3)];
    ctx.syncScannedPkgsToStores(ctx.app,{autoSkip:true});
    assert.deepEqual([...ctx.state.selected.set],order);
    assert.deepEqual(Array.from(ctx.state.pkgs.list, p=>p.info.kind).sort(),["aab","apk"]);
    assert.ok(ctx.state.pkgs.list.every(p=>p.info.package===ctx.app.android_package));
  }
});

test("a replacement or removal invalidates the preview without dropping other manual files", () => {
  const ctx=publishContext();
  const manual=scanned("ipa",1);
  ctx.state.pkgs.list=[manual];
  ctx.state.pkgDirScan.items=[scanned("apk",2)];
  ctx.syncScannedPkgsToStores(ctx.app,{autoSkip:true});
  ctx.state.rel={app:"app",plans:{oppo:{confirm:"old"}}};
  ctx.state.pkgDirScan.items=[scanned("apk",3)];
  ctx.syncScannedPkgsToStores(ctx.app,{autoSkip:true});
  assert.equal(ctx.state.pkgs.list[1].info.version_code,3);
  assert.equal(ctx.state.rel.stale,true);
  ctx.state.rel.stale=false;
  ctx.state.pkgDirScan.items=[];
  ctx.syncScannedPkgsToStores(ctx.app,{autoSkip:true});
  assert.deepEqual([...ctx.state.pkgs.list],[manual]);
  assert.equal(ctx.state.rel.stale,true);
});

test("ambiguous Windows builds require an explicit selection", () => {
  const ctx=publishContext();
  ctx.app.stores=["microsoft"];
  const chosen=scanned("msix",1,"org.example.a");
  ctx.state.pkgDirScan.items=[chosen,scanned("msix",2,"org.example.b")];
  ctx.syncScannedPkgsToStores(ctx.app,{autoSkip:true});
  assert.equal(ctx.state.pkgs.list.length,0);
  ctx.state.pkgs.list.push({...chosen,fromScan:true});
  ctx.syncScannedPkgsToStores(ctx.app);
  assert.deepEqual(Array.from(ctx.state.pkgs.list,p=>p.path),[chosen.path]);
});

test("out-of-order scans cannot overwrite a newer folder or another app", async () => {
  const ctx=publishContext();
  const waiting=[];
  ctx.invoke=()=>new Promise(resolve=>waiting.push(resolve));
  const first=ctx.scanAppPackageDir(ctx.app,true);
  const second=ctx.scanAppPackageDir(ctx.app,true);
  waiting[1]([scanned("apk",9)]);
  await second;
  waiting[0]([scanned("apk",7)]);
  await first;
  assert.equal(ctx.state.pkgs.list[0].info.version_code,9);
  const late=ctx.scanAppPackageDir(ctx.app,true);
  ctx.app={...ctx.app,id:"other"};
  ctx.state.pkgs={app:"other",list:[]};
  waiting[2]([scanned("apk",10)]);
  await late;
  assert.equal(ctx.state.pkgs.app,"other");
  assert.equal(ctx.state.pkgs.list.length,0);
  assert.equal(ctx.state.pkgDirScan.busy,false);
});

test("local config validation never saves or contacts stores", async()=>{
  const events=[];
  const ctx={location:{hash:"#stores"},state:{},render:async()=>{},invoke:async (cmd,args)=>{
    events.push(cmd);
    assert.equal(args.sourcePath,"/tmp/sample.toml");
    assert.equal(args.dryRun,true);
    return {verdict:"ok",accounts:["oppo"]};
  }};
  vm.runInNewContext(part("async function cfgLoad(","async function cfgLive("),ctx);
  await ctx.cfgLoad({name:"sample.toml",path:"/tmp/sample.toml",content:"{}"});
  assert.equal(ctx.state.cfg.report.verdict,"ok");
  assert.deepEqual(events,["import_config"]);
});
test("late client response never reaches a switched view",async()=>{
  let release;
  const ctx={t:k=>k,window:{__TAURI__:{core:{invoke:()=>new Promise(resolve=>{release=resolve;})}}}};
  vm.runInNewContext(part("let clientEpoch", "function toast("),ctx);
  const response=ctx.invoke("cached_status");
  vm.runInNewContext("clientEpoch++",ctx);
  release({old:true});
  await assert.rejects(response);
});
test("per-store cache times with legacy fallback",()=>{
  const ctx={};
  vm.runInNewContext(part("const fromCache =", "};").split("});")[0]+"});\nthis.convert=fromCache;",ctx);
  const data=ctx.convert({rows:[{store:"oppo"},{store:"honor"}],checked_at:2,checked_by_store:{oppo:5}});
  assert.equal(data.rows[0].checkedAt.getTime(),5000);
  assert.equal(data.rows[1].checkedAt.getTime(),2000);
});
test("an Apple dotted build cannot be skipped solely by marketing version",()=>{
  const ctx={};
  vm.runInNewContext(part("function storeVersionRelation(", "function autoSkipStoresByPkg("),ctx);
  const current={status:"live",version_name:"2.0",version_code:7};
  assert.equal(ctx.storeVersionRelation(current,{version_name:"2.0",build_version:"7.1.2"}),null);
  assert.equal(ctx.storeVersionRelation(current,{version_name:"2.0",version_code:8}),"newer");
  assert.equal(ctx.storeVersionRelation(current,{version_name:"2.0",version_code:7}),"same");
});

test("license consent requires a click, stays local and is specific to the displayed terms", () => {
  const saved = new Map();
  const ctx = {
    $: selector => {
      assert.equal(selector, "#license-accept");
      return ctx.button;
    },
    t: key => key,
    localStorage: { getItem: k => saved.get(k), setItem: (k, v) => saved.set(k, v) },
  };
  vm.runInNewContext(part("function wireLicense(", "// ---------- pages"), ctx);
  const show = text => {
    ctx.button = { disabled: false, addEventListener(event, handler) { this[event] = handler; } };
    ctx.wireLicense(text);
    return ctx.button;
  };
  const terms = fs.readFileSync("LICENSE", "utf8");
  const first = show(terms);
  assert.equal(saved.size, 0);
  assert.equal(first.disabled, false);
  first.click();
  assert.equal(first.disabled, true);
  assert.equal(show(terms).textContent, "set.licenseAccepted");
  assert.equal(show(terms + " revised").disabled, false);
  assert.equal(show("").click, undefined);
});


test("a failed status check preserves only a labelled historical result, never current state", () => {
  const ctx={t:(k,args)=>k==="live.previous" ? args.status : k,esc:String,state:{lang:"en-US"}};
  vm.runInNewContext(part("const fromCache =", "async function refreshStatus(")+"this.convert=fromCache;",ctx);
  const c=ctx.convert({rows:[{store:"oppo",error:{kind:"network"}}],checked_at:50,
    previous_success:{oppo:{at:10,status:"live",version_name:"2.0",version_code:21}}});
  assert.equal(c.rows[0].state,undefined);
  assert.equal(c.rows[0].checkedAt.getTime(),50000);
  assert.match(ctx.lastSuccessfulStatus(c.rows[0]),/status.live.*2.0.*21/);
  assert.equal(ctx.lastSuccessfulStatus({}),"");
});

test("Xiaomi refresh throttling uses this app's own successful check, and failures can be retried", async () => {
  const events=[];
  const ctx={state:{statusByApp:{},privacy:{network:{}}},clientEpoch:1,render(){},renderSidebar(){},
    invoke:async(_,args)=>{ events.push(args.stores);return {rows:[], checked_at:1}; }};
  vm.runInNewContext(part("const fromCache =", "// Refresh when the last result"),ctx);
  const app={id:"current",stores:["xiaomi","vivo"]};
  ctx.state.statusByApp.current={rows:[{store:"xiaomi",state:{},checkedAt:new Date()}]};
  await ctx.refreshStatus(app);
  assert.deepEqual(events[0],["vivo"]);
  await ctx.refreshStatus({...app,id:"other"});
  assert.equal(events[1],null);
  ctx.state.statusByApp.current={rows:[{store:"xiaomi",error:{},checkedAt:new Date()}]};
  await ctx.refreshStatus(app);
  assert.equal(events[2],null);
});

test("Google Play tab selection, cancelled reads and local saves never open remote edits", async () => {
  const api=[], buttons={}, app={id:"demo"};
  let agree=false;
  const binding=id=>({addEventListener(_,fn){ buttons[id]=fn; }});
  const ctx={
    state:{meta:{store:"amazon",app:app.id,busy:false}}, currentApp:()=>app,
    $:binding,$$:()=>[{...binding("tab"),dataset:{metaStore:"google_play"}}],
    render:async()=>{}, t:key=>key, toast:()=>{},errText:String,
    clientEpoch:1, askYes: async()=>agree,
    invoke:async(cmd,args)=>{api.push([cmd,args]);return {remote:{en:"demo"},local:{}};},
  };
  vm.runInNewContext(part("function wireMeta(", "function ensureMediaState("),ctx);
  ctx.wireMeta();
  await buttons.tab();
  assert.equal(ctx.state.meta.store,"google_play");
  ctx.wireMeta();
  await buttons["#meta-pull"]();
  assert.equal(api.length,0);
  agree=true;
  await buttons["#meta-pull"]();
  assert.equal(api[0][1].allowGoogleEdit,true);
  await buttons["#meta-save"]();
  assert.deepEqual(api.map(x=>x[0]),["metadata_pull","metadata_save"]);
  ctx.askYes=async()=>{ctx.clientEpoch++;return true};
  await buttons["#meta-pull"]();
  assert.equal(api.length,2);
});

test("a late render cannot replace a newer client or app view", async()=>{
  const pending=[], main={};
  const ctx={state:{privacy:{network:{},temporary:[]}},currentApp:()=>null,esc:String,clientEpoch:1,location:{hash:"#dashboard"},pages:{dashboard:()=>new Promise(r=>pending.push(r))},
    document:{querySelectorAll:()=>[]},$:()=>main,domainCenter:{banner:()=>""},updateBannerHtml:()=>"",wireUpdateBanner(){},wire(){},updateNavBadges(){},refreshBell(){}};
  vm.runInNewContext(part("let renderSequence", "// A failing button"),ctx);
  const prev=ctx.render(), current=ctx.render();
  pending[1]("new");await current;
  pending[0]("old");await prev;
  assert.equal(main.innerHTML,"new");
  const late=ctx.render();
  ctx.clientEpoch++;
  pending[2]("old client");await late;
  assert.equal(main.innerHTML,"new");
});

test("time zones preserve a real instant through gaps, folds, half-hour offsets and midnight", () => {
  const ctx={t:key=>key};
  vm.runInNewContext(part("function wallInstants(", "function zoneOptions("),ctx);
  const local=(at,zone,fold="")=>ctx.scheduleInstant({at,zone,fold});
  assert.equal(local("", "America/New_York"),null);
  assert.throws(()=>local("2026-03-08T02:30","America/New_York"),/invalidTime/);
  assert.throws(()=>local("2026-11-01T01:30","America/New_York"),/fold/);
  const fold=ctx.wallInstants("2026-11-01T01:30","America/New_York");
  assert.deepEqual([...fold].map(t=>new Date(t*1000).toISOString()),["2026-11-01T05:30:00.000Z","2026-11-01T06:30:00.000Z"]);
  assert.equal(local("2026-11-01T01:30","America/New_York",String(fold[1])),fold[1]);
  assert.throws(()=>local("2026-11-01T01:30","America/New_York","128"),/fold/);
  assert.throws(()=>local("2026-02-29T01:30","Asia/Tokyo"),/invalidTime/);
  assert.throws(()=>local("2026-02-26T01:30","Unknown/TZ"),/invalidTime/);
  assert.equal(local("2026-03-01T00:10","Asia/Kolkata"),Date.UTC(2026,1,28,18,40)/1000);
  assert.equal(local("2026-03-01T00:10","Asia/Shanghai"),Date.UTC(2026,1,28,16,10)/1000);
});

test("completed and uncertain receipts stay bound to app, package, account and track", () => {
  const ctx={accountFor:(app,set)=>app.accounts[set],setForStore:()=> "play"};
  vm.runInNewContext(part("function previousReceipt(", "function releaseSummary("),ctx);
  const entry={store:"google_play",app_id:"a",account_id:"other",track:"qa",file_sha256:"aa",ok:true};
  const get=e=>ctx.previousReceipt([e],{id:"a",accounts:{play:"other"}},"google_play",{sha256:"aa"},{googleTrack:"qa"});
  assert.equal(get(entry),entry);
  for(const delta of [{account_id:"default"},{track:"production"},{app_id:"b"},{file_sha256:"bb"},{store:"honor"},{ok:false,failed_step:"auth"}])
    assert.equal(get({...entry,...delta}),undefined);
  for(const delta of [{needs_check:true},{failed_step:"in_progress"}])
    assert.ok(get({...entry,ok:false,...delta}));
});

test("offline inspection report excludes identifiers, paths, raw warnings and key material",()=>{
  const ctx={};
  vm.runInNewContext(part("function inspectionResult(", "function inspectionCard("),ctx);
  const sensitive="private-example";
  const row={path:sensitive,info:{kind:"apk",file_name:sensitive,package:sensitive,app_name:sensitive,cert_sha256:sensitive,
    version_name:sensitive,profile:{name:sensitive},sha256:sensitive,signing:[sensitive],warnings:[sensitive]}};
  const report=ctx.inspectionReport([row,{error:sensitive}]);
  assert.equal(report.includes(sensitive),false);
  assert.deepEqual(JSON.parse(report).map(x=>x.result),["warning","blocked"]);
  row.info.warnings=[];
  assert.equal(ctx.inspectionResult(row),"parsed");
  row.info.cert_sha256=null;
  assert.equal(ctx.inspectionResult(row),"unknown");
  row.info.warnings=["unsigned: missing"];
  assert.equal(ctx.inspectionResult(row),"blocked");
});

test("separate Mac bundle ID and conflicting Windows package identities",()=>{
  const c=publishContext();
  c.app.macos_bundle_id="org.example.mac";
  const mac=scanned("pkg",4,"org.example.mac").info;
  assert.equal(c.pkgFor("mac_app_store",[scanned("pkg",2).info,mac]),mac);
  const windows=[scanned("msix",3,"Example.A").info,scanned("msixbundle",2,"Example.B").info];
  assert.equal(c.pkgFor("microsoft",windows),undefined);
});

test("offline mode and locked vault skip automatic operations, manual refresh remains opt-in",async()=>{
  const events=[],ctx={state:{privacy:{network:{offline:true},locked:false},statusByApp:{}},clientEpoch:1,
    render(){},renderSidebar(){},invoke:async cmd=>{events.push(cmd);return {rows:[],checked_at:1}}};
  const app={id:"demo",stores:["honor"]};
  vm.runInNewContext(part("const fromCache =", "// Refresh when the last result"),ctx);
  await ctx.refreshStatus(app);
  await ctx.refreshStatus(app,null,true);
  ctx.state.privacy.network={refresh:false};
  await ctx.refreshStatus(app);
  ctx.state.privacy.locked=true;
  await ctx.refreshStatus(app,null,true);
  assert.deepEqual(events,[]);
  ctx.state.privacy.locked=false;
  await ctx.refreshStatus(app,null,true);
  assert.deepEqual(events,["query_app_status"]);
});

test("no IPC endpoint can return a signing password or a dropped private key",()=>{
  const backend=fs.readFileSync("crates/desktop/src/main.rs","utf8");
  assert.doesNotMatch(backend+source,/signing_password|signing_read_path|data-sig-copy-pw/);
  const notification=partOf(backend,"fn check_and_notify(","fn start_watcher(");
  function partOf(s,start,end) {return s.slice(s.indexOf(start),s.indexOf(end));}
  assert.doesNotMatch(notification,/\.reason|\.version|app\.name/);
});

test("market controls affect only enabled stores in their own group", () => {
  const elements = (data = {}) => {
    const handlers = {};
    return {checked:false, ...data, addEventListener(k, cb) {handlers[k] = cb;}, change() {handlers.change();}};
  };
  const global = elements({dataset:{market:"global"}});
  const china = elements({dataset:{market:"mainland"}});
  const rows = ["google_play", "app_store", "oppo", "getapps"].map(value => elements({value}));
  rows[1].checked = true;
  rows[3].disabled = true;
  const form = {querySelectorAll(selector) {
    if (selector === "[data-market]") return [global, china];
    assert.equal(selector, "input[name=stores]:enabled");
    return rows.filter(r => !r.disabled);
  }};
  const ctx = {findStore: id => ({region:id === "oppo" ? "mainland" : "global"})};
  vm.runInNewContext(part("function wireMarketGroups(", "function blankApp("), ctx);
  ctx.wireMarketGroups(form);
  assert.equal(global.indeterminate, true);
  global.checked = true;
  global.change();
  assert.deepEqual(rows.map(x => x.checked), [true, true, false, false]);
  assert.equal(global.indeterminate, false);
  rows[2].checked = true;
  rows[2].change();
  assert.equal(china.checked, true);
  global.checked = false;
  global.change();
  assert.deepEqual(rows.map(x => x.checked), [false, false, true, false]);
});

const domainsSource = fs.readFileSync("crates/desktop/ui/domains.js","utf8");
function domainContext() {
  const state={privacy:{network:{links:true}},clients:{current:"a"},lib:{current:"app",apps:[
    {id:"app",name:"Test <img>",privacy_url:"https://site.example/private?ignore=1#x"},
    {id:"b",name:"App 2",privacy_url:"https://site.example/policy"},
    {id:"c",name:"Other",privacy_url:"https://username@other.example/"},
  ]}};
  const requests = [];
  const ctx={ state, requests, location:{hash:"#domains"}, URL, clientName:()=>"<Example>",currentClient:()=>({}),
    invoke:async(cmd,args)=>{ requests.push({cmd,args}); return ctx.book; },
    $:()=>null, t:(k,vars)=>{assert.ok(state.strings[k],"Missing translation "+k);return state.strings[k].replace("{n}",vars?.n||"");},
  };
  vm.runInNewContext(part("const esc =", "const zh =") + domainsSource.replace("return {page, wire,", "return {row, summary, suggested, visible, detail, page, wire,") + "\nthis.dc=domainCenter;",ctx);
  return ctx;
}
test("domain inventory renders escaped names, warnings and changes in every language without probing hosts",async()=>{
  const ctx=domainContext(), d=ctx.dc;
  const folder="crates/desktop/ui/locales/";
  const cert={issuer:"<bad>",start:100,end:200,names:["<svg>"],fingerprint:"f".repeat(64)};
  const observed={at:110,chain_ok:true,name_ok:true,verified:true,cert};
  const r={target:{apps:["app","b"],role:"origin",host:"site.example",port:8443,origin:"origin.example",watch:true,purpose:"web",provider:"aws",registration:"2030-01-01"},
    id:"a",severity:2,remaining:20,issues:["tls.different"],latest:observed,previous:observed,local:{...cert,fingerprint:"1".repeat(64)}};
  ctx.book={rows:[r]};
  for(const {code} of JSON.parse(fs.readFileSync(folder+"index.json","utf8"))){
    ctx.state.lang=code;
    ctx.state.strings=JSON.parse(fs.readFileSync(folder+code+".json","utf8"));
    const html=(await d.page())+d.summary()+d.row(r)+d.detail(r)+d.banner();
    assert.ok(html.includes("site.example:8443") && html.includes("origin.example"));
    assert.ok(html.includes("Test &lt;img&gt;") && html.includes("App 2"));
    assert.ok(!/<(img|bad|svg)>|undefined|\{n\}/.test(html));
    assert.equal(d.count(),1);
    ctx.state.privacy.network.offline=true;
    assert.match(d.row(r),/data-tls="check" disabled/);
    assert.ok(d.row(r).includes(ctx.state.strings["priv.disabled"]));
    assert.ok(!d.row(r).includes(ctx.state.strings["tls.monitoring"]));
    ctx.state.privacy.network.offline=false;
  }
  assert.ok(ctx.requests.every(r=>r.cmd==="domains_action" && r.args.action.op==="list" && r.args.client==="a"));
  assert.deepEqual([...d.suggested()],["site.example"]);
});
test("switching clients discards an in-flight domain inventory and the previous alert",async()=>{
  const ctx=domainContext();
  let finish;
  ctx.invoke=()=>new Promise(r=>{finish=r});
  const pending=ctx.dc.load();
  ctx.dc.reset();
  ctx.state.clients.current="b";
  finish({rows:[{id:"private",severity:3}]});
  await pending;
  assert.equal(ctx.dc.count(),0);
  assert.equal(ctx.dc.visible().length,0);
  assert.equal(ctx.dc.banner(),"");
});
test("domain file drops only forward a single public certificate from an unlocked UI",async()=>{
  const ctx=domainContext();
  ctx.state.strings=JSON.parse(fs.readFileSync("crates/desktop/ui/locales/en-US.json","utf8"));
  const notices=[];
  ctx.toast=message=>notices.push(message);
  for(const paths of [["skip.key"],["skip.pfx"],["a.pem","b.pem"]])await ctx.dc.drop(paths);
  assert.equal(notices.length,3);
  ctx.state.privacy.locked=true;
  await ctx.dc.drop(["locked.crt"]);
  assert.equal(ctx.requests.length,0);
  ctx.state.privacy.locked=false;
  await ctx.dc.drop(["example.CER"]);
  assert.equal(ctx.requests.length,1);
  const [{cmd,args}]=ctx.requests;
  assert.equal(cmd,"domains_file");
  assert.equal(args.client,"a");
  assert.equal(args.dropped,"example.CER");
  assert.equal(args.id,"");
});
test("a quick check contacts only the selected target even if the list changes while saving",async()=>{
  const ctx=domainContext();
  ctx.state.strings=JSON.parse(fs.readFileSync("crates/desktop/ui/locales/en-US.json","utf8"));
  const form={reset(){}}, elements={"#tls-center":{addEventListener(){}}, "#tls-search":{}, "#tls-filter":{}, "#tls-quick":form, button:{}};
  ctx.$=name=>elements[name];
  ctx.updateNavBadges=()=>{};
  ctx.FormData=class { get(){ return "site.example:8443"; } };
  const target={role:"service",host:"site.example",port:8443};
  const rows=[{id:"other",target:{...target,port:443}},{id:"selected",target}];
  const checked=[];
  ctx.invoke=async(cmd,{action})=>{
    if(cmd==="domains_preview")return [target];
    if(action.op==="check")checked.push(action.id);
    return {rows};
  };
  ctx.dc.wire();
  await form.onsubmit({preventDefault(){},target:form});
  assert.deepEqual(checked,["selected"]);
  ctx.state.privacy.network.offline=true;
  await form.onsubmit({preventDefault(){},target:form});
  assert.deepEqual(checked,["selected"]);
});

test("Apple release requires the exact app, platform and pending-developer state in every language",()=>{
  const app={id:"app",stores:["app_store","mac_app_store"],ios_bundle_id:"org.example.ios",macos_bundle_id:"org.example.mac",accounts:{apple:"team"}};
  const state={clients:{current:"client"},privacy:{network:{}}};
  const ctx={state,accountFor:(a,k)=>a.accounts[k], t:key=>{assert.ok(state.strings[key],key);return state.strings[key]}};
  vm.runInNewContext(part("const esc =", "const zh =")+part("const approvedResults =", "function wireApproved()")+
    "\nthis.button=approvedButton;this.target=approvedSelection;",ctx);
  const folder="crates/desktop/ui/locales/";
  for(const {code} of JSON.parse(fs.readFileSync(folder+"index.json","utf8"))){
    state.strings=JSON.parse(fs.readFileSync(folder+code+".json","utf8"));
    for(const store of app.stores){
      const row={store,state:{store,app_id:"123",status:"pending",raw_status:"PENDING_DEVELOPER_RELEASE",version_name:"1.0",build_number:"01.2",
        package:store==="app_store"?app.ios_bundle_id:app.macos_bundle_id}};
      assert.match(ctx.button(app,row),/data-approved=/);
      assert.equal(ctx.target(app,row).build,"01.2");
      assert.equal(ctx.target(app,row).account,"team");
      state.privacy.network.offline=true;
      assert.match(ctx.button(app,row),/ disabled/);
      state.privacy.network.offline=false;
      assert.equal(ctx.button(app,{...row,error:{kind:"network"}}),"");
      assert.equal(ctx.button(app,{...row,state:{...row.state,package:"another"}}),"");
      for(const raw_status of ["PENDING_APPLE_RELEASE","PENDING_CONTRACT","ACCEPTED","PROCESSING_FOR_DISTRIBUTION","READY_FOR_DISTRIBUTION"]){
        assert.equal(ctx.button(app,{...row,state:{...row.state,raw_status}}),"");
      }
    }
  }
});

function desktopDemo() {
  const memory = new Map(), calls=[], clicks=[];
  const document={
    addEventListener(type,fn){ if(type==="click") clicks.push(fn); },
    querySelector(selector){return selector==="dialog[open]" && this.modal?.open ? this.modal : null;},
    createElement(tag){
      assert.equal(tag,"dialog");
      const button={};
      return {setAttribute(){},showModal(){this.open=true;},close(){this.open=false;this.onclose();},
        remove(){},querySelector(s){assert.equal(s,"button");return button;},button};
    },
    body:{append(d){document.modal=d;}},
  };
  const ctx={
    setInterval(){},location:{hash:"#ai"},document,
    localStorage:{getItem:k=>memory.get(k),setItem:(k,v)=>memory.set(k,v)},
    navigator:{platform:"MacIntel"},
    window:{addEventListener(){},__TAURI__:{core:{async invoke(cmd,args){
      calls.push([cmd,args]);
      if(cmd==="cli_status") return {path:"/example/demo/apprecch"};
      if(cmd==="mcp_clients") return [{id:"desktop",name:"Claude Desktop",state:"added",path:"/demo/config.json"}];
      return [];
    }}}},
  };
  const regions=fs.readFileSync("crates/desktop/ui/regions.js","utf8")
    .replace("return {button,open};","return {button,open,names,list,target};");
  vm.runInNewContext(regions+"\n"+source.replace(/^boot\(\);/m,"")+
    "\nthis.state=state;this.pages=pages;this.regions=storefronts;",ctx);
  const state=ctx.state;
  const locale=code=>{
    state.lang=code;
    state.strings=JSON.parse(fs.readFileSync("crates/desktop/ui/locales/"+code+".json","utf8"));
  };
  state.info=JSON.parse(fs.readFileSync("crates/desktop/tauri.conf.json","utf8"));
  locale("zh-CN");
  state.lib={apps:[{id:"demo",name:"Example",stores:["app_store","mac_app_store"],ios_bundle_id:"org.example.app"}],current:"demo"};
  return {ctx,document,state,memory,calls,clicks,locale};
}

test("update dialog acknowledges each installed version once, keeps previews separate and escapes notes",()=>{
  const {ctx,state,document,memory}=desktopDemo(), current=state.info.version;
  ctx.showReleaseNotes(true);
  assert.ok(document.modal.open);
  assert.ok(document.modal.innerHTML.includes(current));
  document.modal.button.onclick();
  ctx.showReleaseNotes(true);
  assert.equal(document.modal.open,false);
  ctx.showReleaseNotes();
  assert.equal(document.modal.open,true);
  document.modal.oncancel({preventDefault(){}});
  ctx.showReleaseNotes(false,{version:"next",body:"<img src=x>"});
  assert.match(document.modal.innerHTML,/&lt;img src=x&gt;/);
  document.modal.button.onclick();
  assert.equal(memory.has("releaseNotes.seen.next"),false);
  state.info.version="next"; state.strings["upd.notes.next"]="New feature";
  state.upd.info={mandatory:true};
  ctx.showReleaseNotes(true);
  assert.equal(document.modal.open,false);
  state.upd.info=null;
  ctx.showReleaseNotes(true);
  assert.ok(document.modal.open);
});

test("push cards and editor send only the intended external URL to the native launcher",async()=>{
  const {ctx,state,calls,clicks}=desktopDemo();
  const url="https://push.oppo.com/";
  state.push.channels=[{id:"oppo",name_en:"OPPO",name_zh:"OPPO",platform:"android",fields:[],console_url:url}];
  const card=await ctx.pages.push();
  assert.ok(card.includes('data-open-url="'+url+'"'));
  assert.doesNotMatch(card,/_blank/);
  state.push.editing="oppo";
  const editor=await ctx.pages.push();
  assert.equal(editor.split('data-open-url="'+url+'"').length-1,2);
  let prevented=0;
  const click=clicks.find(fn=>fn.toString().includes("[data-open-url]"));
  await click({preventDefault(){prevented++;},target:{closest:s=>s==="[data-open-url]"?{dataset:{openUrl:url}}:null}});
  assert.equal(prevented,1);
  assert.deepEqual(JSON.parse(JSON.stringify(calls.filter(([name])=>name==="open_url"))),[["open_url",{url}]]);
});

test("AI setup renders safe prompts in all languages",async()=>{
  const {ctx,state,calls,locale}=desktopDemo();
  for(const {code} of JSON.parse(fs.readFileSync("crates/desktop/ui/locales/index.json","utf8"))){
    locale(code);
    const html=await ctx.pages.ai();
    assert.equal((html.match(/data-copy="ask-/g)||[]).length,5);
    // Examples are things people say, never tool names.
    for(const key of ["all","one","notes","precheck","status"]){
      assert.match(state.strings["ai."+key],/AppRecch/);
      assert.doesNotMatch(state.strings["ai."+key],/MCP|[a-z]_[a-z]/);
    }
    assert.ok(html.includes(state.strings["mcp.added"]));
  }
  assert.ok(calls.every(([cmd])=>["cli_status","mcp_clients"].includes(cmd)));
});

test("Apple regions respect app binding, privacy, languages and filters without loading on navigation",()=>{
  const {ctx,state,calls,locale}=desktopDemo();
  const app=state.lib.apps[0],ui=ctx.regions;
  app.macos_bundle_id="org.example.desktop";
  assert.equal(ui.target(app,"mac_app_store").bundle,"org.example.desktop");
  assert.equal(ui.target(app,"app_store").bundle,"org.example.app");
  assert.equal(ui.button(app,"google_play"),"");
  state.privacy.network.offline=true;
  assert.match(ui.button(app,"app_store"),/disabled/);
  state.privacy.network.offline=false;
  for(const {code} of JSON.parse(fs.readFileSync("crates/desktop/ui/locales/index.json","utf8"))){
    locale(code);
    const rows=ui.names([{code:"JPN",state:"preorder",reasons:[]},{code:"USA",state:"available",reasons:[]},
      {code:"CHN",state:"blocked",reasons:["<test>"]},{code:"ZZZ",state:"new_state",reasons:[]}],code);
    assert.equal(rows.find(x=>x.code==="ZZZ").state,"unknown");
    const similar=ui.names(["USA","RUS","AUS","IND","FIN"].map(code=>({code,state:"available",reasons:[]})),code);
    assert.match(ui.list(similar,""," us "),/USA/);
    assert.doesNotMatch(ui.list(similar,"","us"),/RUS|AUS/);
    assert.match(ui.list(similar,"","in"),/IND/);
    assert.doesNotMatch(ui.list(similar,"","in"),/FIN/);
    assert.match(ui.list(rows,"preorder","JP"),/JPN/);
    assert.doesNotMatch(ui.list(rows,"available","JP"),/JPN/);
    assert.match(ui.list(rows,"blocked","CHN"),/&lt;test&gt;/);
    assert.ok(ui.button(app,"app_store").includes(state.strings["regions.title"]));
    if(code==="zh-CN")assert.match(ui.list(rows,"","美国"),/USA/);
  }
  assert.equal(calls.length,0);
});

test("backup page never disables export and labels export and restore distinctly in every language",async()=>{
  const {ctx,state,locale}=desktopDemo();
  // credential_sets carries no "configured" flag; the page must not depend on it.
  state.credSets=[{id:"oppo"}];
  state.clients={current:"c",clients:[{id:"c",name:"<Acme>"}]};
  for(const {code} of JSON.parse(fs.readFileSync("crates/desktop/ui/locales/index.json","utf8"))){
    locale(code);
    const html=await ctx.pages.backup();
    const forms=html.slice(html.indexOf("backup-grid"),html.indexOf('id="dest-card"'));
    assert.doesNotMatch(forms,/ disabled/);
    assert.match(forms,/&lt;Acme&gt;/);
    assert.doesNotMatch(forms,/\{client\}|<Acme>/);
    for(const key of ["bk.exportTitle","bk.importTitle","bk.pickFile","bk.noFile","bk.restore","cr.exportDo"]) assert.ok(forms.includes(ctx.esc ? ctx.esc(state.strings[key]) : state.strings[key]),code+" "+key);
    assert.notEqual(state.strings["bk.pickFile"],state.strings["bk.file"]);
  }
});

test("local backup reports results in place and stops a restore that would conflict",async()=>{
  const {ctx,state}=desktopDemo();
  const element=extra=>({on:{},addEventListener(k,f){this.on[k]=f;},...extra});
  const button=()=>({disabled:false,textContent:"go"});
  const form=(id,elements)=>element({id,elements,button:button(),querySelector(){return this.button;},reset(){this.cleared=true;}});
  const out=form("bk-export-form",{p1:{value:"long enough"},p2:{value:"different"}});
  const back=form("bk-import-form",{p1:{value:"long enough"}});
  const outBox={},backBox={},name={};
  const picker=element({files:[]});
  const nodes={"#bk-export-form":out,"#bk-import-form":back,"#bk-import-file":picker,"#bk-import-pick":element(),"#bk-import-name":name,
    "#bk-export-form [data-result]":outBox,"#bk-import-form [data-result]":backBox};
  ctx.document.querySelector=s=>nodes[s] || null;
  const calls=[]; let fail=null;
  ctx.window.__TAURI__.core.invoke=async cmd=>{
    calls.push(cmd);
    if(fail) throw fail;
    if(cmd==="export_credentials"){ assert.equal(out.button.disabled,true); return {path:"/demo/backup.age",summary:{warnings:[]}}; }
    return {blocked:true};
  };
  ctx.wireLocalBackup();
  const submit=f=>f.on.submit({preventDefault(){}});
  await submit(out);
  assert.ok(outBox.innerHTML.includes(state.strings["cr.passMismatch"]));
  out.elements.p2.value="long enough";
  fail="no credentials saved yet";
  await submit(out);
  assert.ok(outBox.innerHTML.includes(state.strings["bk.empty"]));
  assert.equal(out.button.disabled,false);
  fail=null;
  await submit(out);
  assert.match(outBox.innerHTML,/\/demo\/backup\.age/);
  assert.ok(out.cleared);
  calls.length=0;
  await submit(back);
  assert.ok(backBox.innerHTML.includes(state.strings["bk.noFile"]));
  picker.files=[{name:"demo.age",text:async()=>"data"}];
  picker.on.change();
  assert.equal(name.textContent,"demo.age");
  await submit(back);
  assert.deepEqual(calls,["preview_restore"]);
  assert.ok(backBox.innerHTML.includes(state.strings["bk.needEmpty"]));
});

test("settings tabs each show one group, fall back to general and never use a native select",async()=>{
  const {ctx,state,locale}=desktopDemo();
  const answers={privacy_state:{encrypted:false,locked:false,temporary:[],recent:[],network:{offline:false,links:true}},
    get_watch:{enabled:true,minutes:60},license_text:"<license>"};
  ctx.window.__TAURI__.core.invoke=async cmd=>answers[cmd];
  state.languages=JSON.parse(fs.readFileSync("crates/desktop/ui/locales/index.json","utf8"));
  const marks={general:"lang-pref",refresh:"watch-min",network:"net-settings",vault:"vault-form",about:"license-text"};
  for(const {code} of state.languages){
    locale(code);
    for(const [tab,id] of Object.entries(marks)){
      const html=await ctx.pages.settings(tab);
      for(const other of Object.values(marks)) assert.equal(html.includes('id="'+other+'"'),other===id,code+" "+tab+" "+other);
      assert.equal(html.split("aria-current").length,2);
      assert.doesNotMatch(html,/<select|<license>|undefined/);
    }
  }
  assert.equal(await ctx.pages.settings("nope"),await ctx.pages.settings("general"));
  assert.match(await ctx.pages.settings("refresh"),/aria-checked="true" data-v="60"/);
  assert.match(await ctx.pages.settings("network"),/name="links" checked/);
});

test("network switches save in order and a failed save restores the stored policy",async()=>{
  const {ctx,state}=desktopDemo();
  state.privacy={network:{offline:false}};
  const input={name:"offline",checked:false}, form={on:{},addEventListener(k,f){this.on[k]=f;},querySelectorAll:()=>[input]};
  ctx.document.querySelector=s=>s==="#net-settings" ? form : s===".toast" ? {classList:{add(){},remove(){}}} : null;
  ctx.setTimeout=()=>0; ctx.clearTimeout=()=>{};
  const saved=[]; let fail=false;
  ctx.window.__TAURI__.core.invoke=async(cmd,{policy})=>{ if(fail) throw "nope"; saved.push(policy.offline); return {network:{...policy}}; };
  ctx.wirePrivacy();
  input.checked=true; form.on.change();
  input.checked=false; form.on.change();
  await new Promise(r=>setImmediate(r));
  assert.deepEqual(saved,[true,false]);
  fail=true; input.checked=true; form.on.change();
  await new Promise(r=>setImmediate(r));
  assert.equal(input.checked,false);
});

test("store rule reminders follow the app and its stores, escape text and can be marked in every language",async()=>{
  const {ctx,state,locale}=desktopDemo();
  state.stores=[{id:"app_store",name_zh:"App Store",name_en:"App Store"},{id:"google_play",name_zh:"Google Play",name_en:"Google Play"}];
  const app=state.lib.apps[0];
  state.lib.apps.push({id:"two",name:"<Two>",stores:["app_store"]});
  const row=(id,more)=>({id,key:id+"@demo",app:"demo",stores:["app_store"],scope:"app",kind:"by",date:"2027-01-12",days:11,mark:null,month_only:false,
    title_zh:id+"<b>",title_en:id+"<b>",applies_zh:"",applies_en:"",action_zh:"",action_en:"",source:"https://example.com",...more});
  state.policies={notify:true,rows:[row("soon"),row("soon",{key:"soon@two",app:"two",mark:"done"}),row("late",{days:-2}),row("april",{days:90,month_only:true,date:"2027-04-01"}),
    row("handled",{mark:"done"}),row("play",{key:"play",app:null,scope:"account",stores:["google_play"]})]};
  assert.equal(ctx.openPolicyCount(),3);
  assert.equal(ctx.openPolicyCount(app,["app_store"]),2);
  assert.equal(ctx.openPolicyCount({id:"two"},["app_store"]),0);
  for(const {code} of JSON.parse(fs.readFileSync("crates/desktop/ui/locales/index.json","utf8"))){
    locale(code);
    const html=ctx.remindersPage();
    const [open,rest]=html.split('<details id="pol-rest"');
    for(const key of ["soon@demo","late@demo","play"]) assert.ok(open.includes(`data-pol="${key}" data-mark="done"`),code);
    assert.ok(open.includes('data-pol="soon@two" data-mark=""'));
    assert.equal(open.split('data-rule="soon"').length,2);
    assert.ok(rest.includes('data-pol="handled@demo" data-mark=""'));
    assert.ok(rest.includes("2027-04<"));
    assert.doesNotMatch(html,/<Two>|<b>soon<b>|>(?:pol|rem)\.|\{n\}/);
    assert.ok(state.strings["pol.notifyText"]);
  }
  // Working pages carry no reminder list.
  assert.doesNotMatch(await ctx.pages.dashboard(),/policy-card|data-pol=/);
  state.policies={notify:true,rows:[]};
  assert.ok(ctx.remindersPage().includes(ctx.t("rem.empty")));
});

function updateContext(answers) {
  const calls=[], els={}, app={id:"demo",stores:["honor","google_play","vivo"]};
  const el=(key,extra={})=>els[key] ??= {...extra, on:{}, innerHTML:"shown", addEventListener(ev,fn){ this.on[ev]=fn; }};
  const live={honor:1,google_play:1};
  const ctx={
    state:{lang:"en-US",listingUpdate:null,media:{view:{assets:{icon:null,screenshots:[]}}}}, currentApp:()=>app, clientEpoch:1,
    META_FIELDS:["name","short_description","description","release_notes"],
    findStore:id=>({publishing:{listing_update:!!live[id],listing_read:true}}), storeName:()=>"", zh:()=>false,
    $:sel=>el(sel), $$:sel=>sel==="[data-upd-text]"?[el("text",{dataset:{updText:"description"}})]:[],
    render:async()=>{}, toast:k=>calls.push(["toast",k]), t:k=>k, errText:String, refreshStatus(){},
    askYes:async k=>{ calls.push(["ask",k]); return answers.ask(k); },
    invoke:async(cmd,args)=>{ calls.push([cmd,args]); return answers[cmd](args); },
  };
  vm.runInNewContext(part("const canUpdateListing", "function updateCard(")+part("function wireUpdate(", "// ---------- submit to stores"),ctx);
  const u=ctx.ensureUpdateState(app);
  ctx.wireUpdate();
  const submit=()=>els["#upd-results"].on.click({target:{closest:()=>true}});
  return {ctx,u,els,calls,submit,sent:name=>calls.filter(c=>c[0]===name)};
}

test("listing updates preview first, submit only what was previewed, and only once", async()=>{
  const c=updateContext({ask:()=>true,listing_update_plan:a=>({confirm:"c-"+a.store}),listing_update_submit:a=>a.store==="honor"?{ok:true}:{ok:false,uncertain:true}});
  await c.els["#upd-preview"].on.click();
  assert.deepEqual(c.calls,[["toast","lu.empty"]]);
  c.u.selected.add("honor").add("google_play").add("vivo");
  c.els.text.value="new text";
  c.els.text.on.input();
  await c.submit();
  assert.equal(c.sent("listing_update_submit").length,0);
  await c.els["#upd-preview"].on.click();
  assert.deepEqual(c.sent("listing_update_plan").map(x=>x[1].store),["honor","google_play"]);
  await c.submit();
  await c.submit();
  const sent=c.sent("listing_update_submit").map(x=>x[1]);
  assert.deepEqual(sent.map(x=>[x.store,x.confirm,x.request.text.description]),[["honor","c-honor","new text"],["google_play","c-google_play","new text"]]);
});

test("editing after the preview, or declining, sends nothing", async()=>{
  const c=updateContext({ask:k=>k!=="lu.confirm",listing_update_plan:()=>({confirm:"c"})});
  c.u.selected.add("honor");
  c.els.text.value="one"; c.els.text.on.input();
  await c.els["#upd-preview"].on.click();
  await c.submit();
  c.els.text.value="two"; c.els.text.on.input();
  assert.equal(c.els["#upd-results"].innerHTML,"");
  await c.submit();
  assert.equal(c.sent("ask").length,1);
  assert.equal(c.sent("listing_update_submit").length,0);
});

test("without consent Google Play is never read for a listing update", async()=>{
  const c=updateContext({ask:()=>false});
  c.u.selected.add("google_play");
  c.els.text.value="x"; c.els.text.on.input();
  await c.els["#upd-preview"].on.click();
  await c.els["#upd-fill"].on.click();
  assert.deepEqual(c.calls.map(x=>x[1]),["meta.googleEdit","meta.googleEdit"]);
});

test("the user count is disclosed before it is sent and its public totals show in About",async()=>{
  const {ctx,state,calls,document}=desktopDemo();
  const button={addEventListener(_,f){this.click=f;}}, card={remove(){this.gone=true;}}, total={};
  document.querySelector=s=>({"#usage-notice":card,"#usage-ok":button,"#usage-total":total})[s] || null;
  const sent=()=>calls.map(c=>c[0]).filter(c=>/usage/.test(c));
  state.privacy={temporary:[],recent:[],network:{offline:false,usage:true}};
  assert.ok(ctx.usageCard().includes(state.strings["usage.text"]));
  ctx.wireUsageCard();
  await new Promise(r=>setImmediate(r));
  assert.deepEqual(sent(),["usage_notice_shown"]);
  button.click();
  await new Promise(r=>setImmediate(r));
  assert.deepEqual(sent(),["usage_notice_shown","record_usage"]);
  assert.ok(card.gone);
  assert.equal(ctx.usageCard(),"");
  ctx.window.__TAURI__.core.invoke=async cmd=>({privacy_state:state.privacy,usage_totals:{mac:1200,windows:30,linux:4},license_text:""})[cmd];
  assert.match(await ctx.pages.settings("network"),/name="usage" checked/);
  assert.match(await ctx.pages.settings("about"),/id="usage-total"/);
  await ctx.loadUsageTotals();
  assert.match(total.outerHTML,/1,234/);
  assert.match(total.outerHTML,/Mac 1,200 · Windows 30 · Linux 4/);
});
