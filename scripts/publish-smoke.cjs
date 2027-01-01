// Feed the real registry from `apprecch --json stores` to the desktop renderer.
// No network, native windows, file inspection or actual release commands.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");
const json = path => JSON.parse(fs.readFileSync(path, "utf8"));
const stores = json(0);
const ui = "crates/desktop/ui/";
const source = fs.readFileSync(ui + "app.js", "utf8").replace(/^boot\(\);/m, "");
const requests = [];
const ctx = {
  setInterval() {}, location: { hash: "#publish" },
  window: {
    addEventListener() {},
    __TAURI__: { core: { invoke: async cmd => { requests.push(cmd); return []; } } },
  },
  document: { addEventListener() {} },
  localStorage: { getItem: () => null },
  navigator: { platform: "MacIntel" },
};
vm.runInNewContext(source + "\nthis.testState = state; this.pages = pages;", ctx);
const state = ctx.testState;
const app = {
  id: "demo", name: "Example", stores: stores.map(s => s.id),
  android_package: "org.example.app", ios_bundle_id: "org.example.app",
  harmony_bundle: "org.example.app", store_ids: { microsoft: "example" },
};
state.stores = stores;
state.info = { rules_version: "1", data_dir: "/demo" };
state.lib = { apps: [app], current: app.id };
const kinds = { apk:"android", aab:"android", app:"harmony", msix:"windows", ipa:"ios", pkg:"macos" };
const pkgs = Object.entries(kinds).map(([kind, platform]) => ({
  package: app.android_package, file_name: "demo." + kind, path: "demo." + kind, kind, platform,
  version_code: 3, version_name: "1.0", size: 42, warnings: [], signing: [],
}));
state.pkgs = { app: app.id, list: pkgs.map(info => ({ path: info.path, info })) };

async function main() {
  const locales = json(ui + "locales/index.json");
  const supported = stores.filter(s => s.publishing.package_kinds.length);
  assert.equal(supported.length, 15);
  assert.equal(supported.filter(s => s.publishing.scheduled).length, 7);
  assert.equal(stores.filter(s => s.publishing.listing_read).length, 13);
  assert.equal(stores.filter(s => s.publishing.listing_write).length, 10);
  assert.equal(stores.filter(s => s.publishing.media_write).length, 9);
  assert.equal(stores.filter(s => s.publishing.listing_update).length, 11);
  assert.equal(stores.filter(s => s.publishing.listing_update_media).length, 9);
  state.languages = locales;
  state.accounts = [];
  for (const { code } of locales) {
    state.lang = code;
    state.strings = json(ui + "locales/" + code + ".json");
    state.rel = state.selected = null;
    state.privacy = { network: {offline:true}, temporary:[], recent:[{at:1, service:"Apple", method:"GET", status:403}] };
    const controls = ctx.networkSettings() + ctx.vaultSettings();
    assert.match(controls, /name="offline" checked/);
    assert.match(controls, /HTTP 403/);
    assert.match(controls, /minlength="12"/);
    state.privacy.encrypted = state.privacy.locked = true;
    assert.doesNotMatch(ctx.vaultSettings(), /minlength="12"/);
    assert.match(ctx.inspectionCard(), /id="inspect-sample"/);
    state.appEdit = {...app, hidden_sections:["push"]};
    const editor = await ctx.pages.apps();
    assert.match(editor, /data-market="mainland"/);
    assert.match(editor, /data-market="global"/);
    assert.match(editor, /name="section" value="signing" checked/);
    assert.doesNotMatch(editor, /name="section" value="push" checked/);
    assert.doesNotMatch(editor + controls + ctx.inspectionCard(), />(?:priv|inspect|apps|nav)\.[a-z]+</);
    state.privacy = {network:{}, temporary:[]};
    state.listingsTab = "update";
    state.listingUpdate = null;
    const listing = await ctx.pages.listings();
    assert.equal(listing.match(/data-upd-store=/g).length, 11);
    assert.doesNotMatch(listing, /data-upd-store="(?:vivo|rustore|app_store|mac_app_store|tencent)"|>(?:lu|li)\.[a-zA-Z.]+</);
    const first = await ctx.pages.publish();
    assert.match(first, /data-store="tencent"[^>]*disabled/);
    assert.deepEqual([...state.selected.set], supported.map(s => s.id));
    assert.equal(ctx.pkgFor("google_play", pkgs).kind, "aab");
    state.rel.step = 2;
    assert.match(await ctx.pages.publish(), /id="rel-notes"/);
    state.rel.step = 3;
    for (const { id } of supported) {
      const pkg = ctx.pkgFor(id, pkgs);
      assert.ok(pkg, id);
      state.rel.plans[id] = { store: id, package: pkg, checks: [], calls: [], confirm: "preview" };
    }
    const last = await ctx.pages.publish();
    assert.match(last, /id="rel-send-all"/);
    assert.doesNotMatch(last, /data-go-store="(?:tencent|getapps|onestore)"/);
    const target = state.rel.plans.google_play;
    target.confirm = "";
    target.live_version_code = target.package.version_code;
    target.checks = [{severity:"error", code:"version_not_higher", message:"same"}];
    for (const status of ["unknown", "pending", "rejected", "live"]) {
      target.remote_status = status;
      const rendered = await ctx.pages.publish();
      assert.equal(rendered.includes("✓ " + ctx.t("pub.statusAlreadyLive")), status === "live", code);
    }
    state.rel.stale = true;
    assert.doesNotMatch(await ctx.pages.publish(), /id="rel-send-all"/);
  }
  const allowed = new Set(["signing_list", "media_diffs", "check_packages", "list_policies", "check_short_description", "media_load"]);
  for (const cmd of requests) assert.ok(allowed.has(cmd), cmd);
  console.log("Publish flow passed for %d locales and %d channels", locales.length, stores.length);
}

main().catch(error => { console.error(error.message.slice(0, 160)); process.exitCode = 1; });
