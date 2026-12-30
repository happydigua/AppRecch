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
test("package selection follows the channel priority and compatibility list",()=>{
  const ctx={};
  vm.runInNewContext(part("function pkgFor(", "function ensureRelState"),ctx);
  const pkg=(...kinds)=>kinds.map(kind=>({kind}));
  assert.equal(ctx.pkgFor("google_play",pkg("apk","aab")).kind,"aab");
  assert.equal(ctx.pkgFor("microsoft",pkg("appx","msix","msixbundle")).kind,"msixbundle");
  assert.equal(ctx.pkgFor("huawei_harmony",pkg("hap")),undefined);
  assert.equal(ctx.pkgFor("rustore",pkg("aab")),undefined);
  assert.equal(ctx.pkgFor("mac_app_store",pkg("ipa","pkg")).kind,"pkg");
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
