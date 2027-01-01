// AppRecch desktop UI. Plain JS, no build step: every page is rendered from
// data the Rust core returns through Tauri commands.
"use strict";

const state = {
  lang: "en-US",
  strings: {},
  fallback: {},
  languages: [],
  stores: [],
  info: null,
  selected: null, // { app, set } of store ids chosen on the New release page
  pkgs: { app: null, list: [] }, // packages added on the New release page
  pkgDirScan: { app: null, dir: "", items: [], busy: false, error: null }, // watched package dir scan
  appleSign: { loaded: false, busy: false, error: null, tab: "certs", data: null },
  harmonyCsr: null,
  dests: [], // backup destinations (no keys)
  destEdit: null, // destination being added or edited
  destRun: null, // id of the destination the backup form is open for
  destDel: null, // id waiting for a second click to delete
  upd: { busy: false, installing: false, info: null, error: null, pct: 0, dismissed: false },
  // real data
  credSets: [],
  credStatus: [],
  credCheck: {},
  editing: null,
  panel: null,
  lib: { apps: [], current: null },
  appEdit: null, // app being edited on the Apps page (object), or null
  statusByApp: {}, // app id -> { rows, at }, also loaded from status-cache.json
  querying: false, // id of the app being queried
  addFlow: null, // { step: "choose" | "pull", ... } while adding an app
  listable: [], // stores whose API lists an account's apps
  clients: { clients: [], current: "default" },
  accounts: [], // the current client's extra store accounts
  sigTab: "android", // "android" | "harmony" | "apple"
  sigs: [], // signing vault rows
  inspection: [],
  sigPending: null, // a signing file being added
  privacy: { network: {}, temporary: [] },
  sigPwEdit: null, // signing id currently editing password inline
  mediaDiffs: null, // { app, map: { [store]: MediaDiff } }
  clientEdit: null, // client being added/renamed on the Clients page
  dashFilter: "all",
  storeFilter: "all",
  listingsTab: "media",
  editPublic: {},
  mp: { loaded: false, items: [], env: null, edit: null, editInspect: null, busyId: null, results: {}, drafts: {} },
  push: { app: null, channels: [], statuses: [], editing: null, editPublic: {}, testChannel: null, testRes: null, testBusy: false, exportText: null, exportKind: null },
};

// ---------- helpers ----------
const $ = (sel, root = document) => root.querySelector(sel);
const $$ = (sel, root = document) => [...root.querySelectorAll(sel)];
const esc = (s) =>
  String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
const zh = () => state.lang.startsWith("zh");

function t(key, vars = {}) {
  let s = state.strings[key] ?? key;
  for (const [k, v] of Object.entries(vars)) s = s.replaceAll(`{${k}}`, v);
  return s;
}
const RAW_ZH_KEYS = {
  "已上架": "raw.cn.live",
  "已上线": "raw.cn.live",
  "上架审核不通过": "raw.cn.publish_rejected",
  "已下架": "raw.cn.removed",
  "待上架": "raw.cn.pending_release",
  "审核中": "raw.cn.in_review",
  "待审核": "raw.cn.pending_review",
  "升级审核中": "raw.cn.update_in_review",
  "更新审核中": "raw.cn.update_in_review",
  "申请下架": "raw.cn.removal_requested",
  "草稿": "raw.cn.draft",
  "升级审核不通过": "raw.cn.update_rejected",
  "更新审核不通过": "raw.cn.update_rejected",
  "下架审核不通过": "raw.cn.removal_rejected",
  "应用被开发者下架": "raw.cn.removed_by_dev",
  "撤销上架": "raw.cn.release_withdrawn",
  "预审中": "raw.cn.pre_review",
  "预审不通过": "raw.cn.pre_review_rejected",
  "审核通过": "raw.cn.approved",
  "更新审核通过": "raw.cn.update_approved",
  "审核不通过": "raw.cn.rejected",
  "非审核状态": "raw.cn.not_in_review",
  "编辑中，未提交审核": "raw.cn.editing_unsubmitted",
  "撤销审核": "raw.cn.review_withdrawn",
  "已撤销": "raw.cn.withdrawn",
  "未提交": "raw.cn.not_submitted",
  "允许提交更新": "raw.cn.update_allowed",
  "不允许版本更新（一般是有版本正在审核）": "raw.cn.update_blocked_review",
  "开发者已撤回更新，线上仍是旧版本": "raw.cn.update_withdrawn_old_live",
};

function formatRawStatus(raw) {
  if (!raw) return "";
  const mapToken = (tok) => {
    const trimmed = tok.trim();
    if (!trimmed) return "";
    if (RAW_ZH_KEYS[trimmed] && state.strings[RAW_ZH_KEYS[trimmed]]) return state.strings[RAW_ZH_KEYS[trimmed]];
    const stripped = trimmed.replace(/^RELEASE_LIFECYCLE_STATE_/, "");
    if (state.strings["track." + stripped]) return state.strings["track." + stripped];
    if (state.strings["raw." + stripped]) return state.strings["raw." + stripped];
    if (stripped.endsWith("_REJECTED") && state.strings["raw._REJECTED"]) return state.strings["raw._REJECTED"];
    if (stripped.endsWith("_SUSPENDED") && state.strings["raw._SUSPENDED"]) return state.strings["raw._SUSPENDED"];
    if (stripped.endsWith("_CANCELED") && state.strings["raw._CANCELED"]) return state.strings["raw._CANCELED"];
    if (stripped.endsWith("_DELAYED") && state.strings["raw._DELAYED"]) return state.strings["raw._DELAYED"];
    if (stripped.startsWith("UNDER_") && state.strings["raw.UNDER_REVIEW"]) return state.strings["raw.UNDER_REVIEW"];
    if (stripped.startsWith("BETA_") && state.strings["raw._BETA"]) return state.strings["raw._BETA"];
    return trimmed;
  };
  const mapPart = (part) => {
    const trimmed = part.trim();
    if (!trimmed) return "";
    const direct = mapToken(trimmed);
    if (direct !== trimmed) return direct;
    if (trimmed.includes("，")) {
      const sep = zh() ? "，" : ", ";
      return trimmed.split("，").map(mapToken).filter(Boolean).join(sep);
    }
    return trimmed;
  };
  return String(raw).split(" · ").map(mapPart).filter(Boolean).join(" · ");
}

// A yes/no question in the system's own dialog.
async function askYes(text) {
  const d = window.__TAURI__?.dialog;
  return d?.ask ? d.ask(text, { title: "AppRecch", kind: "warning" }) : window.confirm(text);
}

let clientEpoch = 0;
async function invoke(cmd, args) {
  const epoch = clientEpoch;
  const tauri = window.__TAURI__;
  if (!tauri || !tauri.core) throw new Error(t("need.tauri"));
  const result = await tauri.core.invoke(cmd, args);
  if (clientEpoch !== epoch) throw new Error(t("client.label"));
  return result;
}

function toast(msg) {
  let el = $(".toast");
  if (!el) {
    el = document.createElement("div");
    el.className = "toast";
    el.setAttribute("role", "status");
    document.body.appendChild(el);
  }
  el.textContent = msg;
  el.classList.add("show");
  clearTimeout(toast.timer);
  toast.timer = setTimeout(() => el.classList.remove("show"), 1800);
}

const storeName = (s) => (zh() ? s.name_zh || s.store_zh : s.name_en || s.store_en);
const findStore = (id) => state.stores.find((s) => s.id === id);
const pill = (status) => `<span class="pill s-${status}">${esc(t("status." + status))}</span>`;

function promiseCard(dismissible) {
  return `<section class="promise" role="note"${dismissible ? ' id="promise"' : ""}>
    <div class="promise-head"><svg aria-hidden="true" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="4" y="10" width="16" height="11" rx="2"/><path d="M8 10V7a4 4 0 0 1 8 0v3"/></svg>
      <strong>${esc(t("promise.title"))}</strong>
      ${dismissible ? `<button class="btn sm" id="promise-ok" style="margin-left:auto">${esc(t("promise.dismiss"))}</button>` : ""}</div>
    <ul class="list">
      <li>${esc(t("promise.1"))}</li>
      <li>${esc(t("promise.2"))}</li>
      <li>${esc(t("promise.3"))}</li>
      <li><strong>${esc(t("promise.4"))}</strong></li>
    </ul></section>`;
}

function localizeApiError(msg) {
  const s = String(msg || "").trim();
  if (!s) return "";
  if (/204144649|the app current state can not allow modify/i.test(s)) {
    return `${t("err.storeStateLocked")} [204144649]`;
  }
  if (/\[in_review\]|当前有版本正在审核|当前正在审核中|doesn't allow an update now/i.test(s)) {
    return t("err.storeStateLocked");
  }
  if (/App Store 图标随 \.ipa 包提审/.test(s)) {
    return t("err.appleIconInIpa");
  }
  if (/PREPARE_FOR_SUBMISSION/.test(s) && /草稿版本|draft/i.test(s)) {
    return t("err.appleNeedDraft");
  }
  if (/None of the fallback platforms .* were found in the response/i.test(s)) {
    return t("err.updatePlatformMissing");
  }
  if (/Could not fetch a valid release JSON from the remote/i.test(s)) {
    return t("err.updateManifestMissing");
  }
  return s;
}

function errText(e) {
  const why = typeof e === "string" ? e : e?.message || e?.detail;
  if (["err.openBrowser","mp.changed","mp.identity","mp.uncertain","mp.keyMissing","mp.dirMissing","mp.moveKey","mp.invalidProject","mp.shellChars"].includes(why)) return t(why);
  if (["network_offline", "network_disabled", "vault_locked", "vault_changed", "unlock_failed", "vault_damaged", "passphrase_short", "session_changed"].includes(why))
    return t("priv." + ({ network_offline: "offline", network_disabled: "disabled", vault_locked: "locked", passphrase_short: "notice" }[why] || "failed"));
  if (!e) return "";
  if (typeof e === "string") return localizeApiError(e);
  const kind = t("err." + e.kind);
  // "not configured" carries the internal account id as detail: not for people.
  const rawDetail = e.kind === "not_configured" ? "" : e.detail;
  const detail = rawDetail ? localizeApiError(rawDetail) : "";
  return `${kind}${e.code ? ` [${e.code}]` : ""}${detail ? ` · ${detail}` : ""}`;
}

const setName = (s) => (zh() ? s.name_zh : s.name_en);
// Which stores each credential set serves (mirrors creds::set_for_store).
const SET_STORES = {
  huawei: ["huawei_harmony", "huawei_android"],
  honor: ["honor"],
  xiaomi: ["xiaomi"],
  oppo: ["oppo"],
  vivo: ["vivo"],
  tencent: ["tencent"],
  meizu: ["meizu"],
  apple: ["app_store", "mac_app_store"],
  google_play: ["google_play"],
  huawei_global: ["appgallery_global"],
  samsung: ["samsung"],
  microsoft: ["microsoft"],
  amazon: ["amazon"],
  rustore: ["rustore"],
};
const SET_STORES_FLAT = Object.values(SET_STORES).flat();
const setForStore = (store) => Object.keys(SET_STORES).find((k) => SET_STORES[k].includes(store));
const isSetConfigured = (setId) =>
  !!state.credStatus.find((c) => c.id === setId)?.configured ||
  state.accounts.some((a) => a.set === setId && a.configured);
function storeMatchesApp(storeId, app) {
  if (!app) return false;
  if (storeId === "app_store") return !!(app.ios_bundle_id || "").trim();
  if (storeId === "mac_app_store") return !!app.macos_bundle_id?.trim() || (!!app.ios_bundle_id?.trim() && !app.stores.includes("app_store"));
  if (storeId === "huawei_harmony") return !!(app.harmony_bundle || "").trim();
  if (storeId === "microsoft") return !!((app.store_ids || {}).microsoft || "").trim();
  return !!(app.android_package || "").trim();
}
function unaddedConfiguredStores(app) {
  if (!app) return [];
  return state.stores
    .filter((s) => s.available && !app.stores.includes(s.id) && isSetConfigured(setForStore(s.id)) && storeMatchesApp(s.id, app))
    .map((s) => s.id);
}
async function enableAppStores(app, storeIds) {
  if (!app) return;
  const toAdd = storeIds.filter((id) => !app.stores.includes(id));
  if (!toAdd.length) return;
  const next = { ...app, stores: [...app.stores, ...toAdd] };
  state.lib = await invoke("save_app", { app: next });
  renderSidebar();
  const updated = state.lib.apps.find((a) => a.id === app.id) || next;
  toast(t("dash.addedStores", { stores: toAdd.map((id) => storeName(findStore(id)) || id).join(zh() ? "、" : ", ") }));
  await refreshStatus(updated, state.statusByApp[updated.id] ? toAdd : null);
}
const NO_API_URLS = {
  xiaomi_global: "https://global.developer.mi.com/",
  one_store: "https://dev.onestore.co.kr/",
};
function credLinksHtml(set) {
  if (!set) return "";
  const links = [];
  if (set.console_url) {
    links.push(`<a href="#" class="btn sm ext-link" data-open-url="${esc(set.console_url)}">${esc(t("cr.openConsole"))} ↗</a>`);
  }
  if (set.api_url && set.api_url !== set.console_url) {
    links.push(`<a href="#" class="btn sm ext-link" data-open-url="${esc(set.api_url)}">${esc(t("cr.openApiPage"))} ↗</a>`);
  }
  return links.length ? `<div class="ext-links">${links.join("")}</div>` : "";
}

// Folded sections (AI helpers and such) remember whether they were open.
const foldOpen = (id) => (localStorage.getItem("fold." + id) === "1" ? "open" : "");
document.addEventListener(
  "toggle",
  (e) => {
    const d = e.target;
    if (d.dataset?.fold) localStorage.setItem("fold." + d.dataset.fold, d.open ? "1" : "0");
  },
  true,
);

// The account a store uses for this app: the app's bound account, else the default.
const accountFor = (app, set) => (app?.accounts || {})[set] || null;

// Fill in one store's account right where the user is: a dialog over the
// current page, prefilled with what's known (imported IDs), the first empty
// field focused. Saving checks with the store, closes the dialog and
// refreshes only the rows that use this account.
async function openCred(store, appId) {
  if (!state.credSets?.length) await loadCreds();
  const setId = setForStore(store) || store;
  const set = state.credSets.find((x) => x.id === setId);
  if (!set) return toast(t("err.unsupported"));
  const app = state.lib.apps.find((a) => a.id === appId) || currentApp();
  const account = accountFor(app, setId);
  const acc = account ? state.accounts.find((a) => a.set === setId && a.id === account) : null;
  const pubVals = await invoke("credential_public_values", { set: setId, account: account || null }).catch(() => ({}));
  const isConfigured = account
    ? !!acc?.configured
    : !!state.credStatus.find((c) => c.id === setId)?.configured;
  const draft = account ? {} : state.drafts?.[setId] || {};
  const init = { ...draft, ...pubVals };
  const inputs = set.fields
    .map((f) => {
      const req = f.required && !(isConfigured && (f.kind === "secret" || f.kind === "file"));
      const keepPh = isConfigured && (f.kind === "secret" || f.kind === "file") ? t("cr.keepBlank") : "";
      return f.kind === "file"
        ? `<label class="field"><span>${esc(zh() ? f.label_zh : f.label_en)}</span>
            <textarea name="${esc(f.key)}" class="mono" rows="4" autocomplete="off" spellcheck="false" ${req ? "required" : ""}
              placeholder="${esc(keepPh || t("cr.fileHint"))}">${init[f.key] ? esc(init[f.key]) : ""}</textarea></label>`
        : `<label class="field"><span>${esc(zh() ? f.label_zh : f.label_en)}</span>
            <input type="${f.kind === "secret" ? "password" : "text"}" name="${esc(f.key)}" autocomplete="off" spellcheck="false" ${req ? "required" : ""}
              ${f.kind !== "secret" && init[f.key] ? `value="${esc(init[f.key])}"` : ""}
              ${keepPh ? `placeholder="${esc(keepPh)}"` : ""}></label>`;
    })
    .join("");
  const served = SET_STORES[setId].filter((x) => !app || app.stores.includes(x)).map((x) => storeName(findStore(x)) || x);
  const dlg = document.createElement("dialog");
  dlg.className = "modal";
  dlg.setAttribute("aria-labelledby", "credm-title");
  dlg.innerHTML = `<form class="stack" id="credm-form">
      <h2 id="credm-title" style="margin:0">${esc(setName(set))}${acc ? " · " + esc(acc.label || t("acc.unnamed")) : ""}</h2>
      ${served.length > 1 ? `<div class="notice small">${esc(t("cr.sharedBy", { stores: served.join(zh() ? "、" : ", ") }))}</div>` : ""}
      <div class="muted small wrap">${esc(zh() ? set.help_zh : set.help_en)}</div>
      ${credLinksHtml(set)}
      ${Object.keys(draft).length ? `<div class="notice small">${esc(t("cr.draftNote"))}</div>` : ""}
      ${inputs}
      <div class="muted small">${esc(t("cr.secretHint"))}</div>${sessionChoice()}
      <div class="bad small" id="credm-err" hidden></div>
      <div class="row"><button class="btn primary" id="credm-save">${esc(t("cr.save"))}</button><button type="button" class="btn" id="credm-cancel">${esc(t("cr.cancel"))}</button></div>
    </form>`;
  document.body.append(dlg);
  const close = () => (dlg.close(), dlg.remove());
  dlg.addEventListener("cancel", (e) => (e.preventDefault(), close()));
  dlg.querySelector("#credm-cancel").addEventListener("click", close);
  dlg.showModal();
  ([...dlg.querySelectorAll("input, textarea")].find((i) => !i.value) || dlg.querySelector("input, textarea"))?.focus();
  dlg.querySelector("#credm-form").addEventListener("submit", async (e) => {
    e.preventDefault();
    const values = Object.fromEntries(new FormData(e.target).entries());
    const btn = dlg.querySelector("#credm-save");
    const err = dlg.querySelector("#credm-err");
    err.hidden = true;
    btn.disabled = true;
    btn.textContent = t("cfg.verifying");
    const session = dlg.querySelector("[data-session]").checked;
    const save = (force) => invoke("save_credentials", { set: setId, values, account, force, session });
    let how;
    try {
      try {
        how = await save(false);
      } catch (x) {
        const msg = String(x?.message || x);
        if (msg.startsWith("unreachable") && (await askYes(t("cr.unreachableAsk")))) how = await save(true);
        else throw msg.startsWith("rejected") ? new Error(t("cr.rejected", { why: msg.replace(/^rejected:\s*/, "") })) : x;
      }
    } catch (x) {
      err.textContent = errText(x?.message || x);
      err.hidden = false;
      btn.disabled = false;
      btn.textContent = t("cr.save");
      return;
    }
    close();
    toast(t(session ? "priv.session" : how === "verified" ? "cr.savedVerified" : how === "forced" ? "cr.savedForced" : "cr.saved"));
    await loadCreds();
    state.credCheck[account ? setId + "|" + account : setId] = how === "verified" ? "online" : state.credCheck[setId];
    // Refresh just the rows of the apps that use this account.
    for (const a of state.lib.apps) {
      const rows = SET_STORES[setId].filter((x) => a.stores.includes(x) && accountFor(a, setId) === account);
      if (rows.length) await refreshStatus(a, rows);
    }
    render();
  });
}

// Every "set up this account" link opens the dialog in place.
document.addEventListener("click", (e) => {
  const zoom = e.target.closest?.("[data-zoom-img]");
  if (zoom) {
    e.preventDefault();
    const dlg = document.createElement("dialog");
    dlg.className = "img-lightbox";
    dlg.innerHTML = `<div class="stack" style="gap:10px">
      <div class="row" style="justify-content:space-between;align-items:center">
        <span class="small muted">${esc(zoom.dataset.zoomCap || "")}</span>
        <button type="button" class="btn sm" id="lb-close">×</button>
      </div>
      <img src="${esc(zoom.dataset.zoomImg)}" alt="">
    </div>`;
    document.body.append(dlg);
    const close = () => (dlg.close(), dlg.remove());
    dlg.addEventListener("click", (ev) => { if (ev.target === dlg) close(); });
    dlg.addEventListener("cancel", (ev) => (ev.preventDefault(), close()));
    dlg.querySelector("#lb-close")?.addEventListener("click", close);
    dlg.showModal();
    return;
  }
  const ext = e.target.closest?.("[data-open-url]");
  if (ext) {
    e.preventDefault();
    invoke("open_url", { url: ext.dataset.openUrl }).catch((err) => {
      const hint = err === "network_disabled" ? `${t("priv.title")} · ${t("priv.links")} · ` : "";
      toast(hint + errText(err));
    });
    return;
  }
  const a = e.target.closest?.("[data-cred-store]");
  if (!a) return;
  e.preventDefault();
  openCred(a.dataset.credStore, a.dataset.credApp);
});

// The first store of an app whose account isn't set up yet.
const firstUnset = (app) =>
  (app?.stores || []).find((x) => {
    const set = setForStore(x);
    return set && !state.credStatus.some((c) => c.id === set && c.configured);
  });
const credLink = (store, app, label) =>
  store ? `<a href="#" data-cred-store="${esc(store)}" data-cred-app="${esc(app?.id || "")}">${esc(label)}</a>` : "";
// Stores that need the app's own id there (mirrors apps::STORES_WITH_APP_ID).
const STORE_ID_FIELDS = ["tencent", "amazon", "microsoft"];
const PLATFORM = { huawei_harmony: "HarmonyOS", app_store: "iOS", mac_app_store: "macOS", microsoft: "Windows" };
const platformOf = (id) => PLATFORM[id] || "Android";

function sessionChoice() {
  const p = state.privacy;
  return `<label class="row"><input type="checkbox" data-session ${p.locked || !p.encrypted ? "checked" : ""} ${p.locked ? "disabled" : ""}>${esc(t("priv.session"))}</label>
    ${!p.encrypted || p.locked ? `<a href="#settings/vault" class="small">${esc(t(p.locked ? "priv.locked" : "priv.plain"))}</a>` : ""}`;
}

// One setting per line: what it is on the left, its control on the right.
const setRow = (label, control, note = "", tag = "div") => `<${tag} class="set-row">
  <span class="set-text"><span class="set-label">${esc(label)}</span>${note ? `<span class="muted small">${esc(note)}</span>` : ""}</span>
  <span class="set-control">${control}</span></${tag}>`;
const setSwitch = (attrs, on) => `<input type="checkbox" class="switch" role="switch" ${attrs} ${on ? "checked" : ""}>`;
const setSeg = (id, label, options, current) => `<span class="seg" role="radiogroup" aria-label="${esc(label)}" id="${id}">${options
  .map(([v, n]) => `<button type="button" role="radio" aria-checked="${String(current) === String(v)}" data-v="${esc(v)}">${esc(n)}</button>`)
  .join("")}</span>`;
const setCard = (title, body) => `<section class="card set-card">${title ? `<h2>${esc(title)}</h2>` : ""}${body}</section>`;

const SETTINGS_TABS = [["general", "set.general"], ["refresh", "set.refresh"], ["network", "priv.title"], ["vault", "set.vault"], ["about", "set.about"]];

function networkSettings() {
  const p = state.privacy;
  const rows = ["offline", "updates", "refresh", "links", "cloud"]
    .map((k) => setRow(t("priv." + k), setSwitch(`name="${k}"`, p.network[k]), "", "label"))
    .join("");
  return setCard(t("priv.title"), `<form id="net-settings">${rows}</form>`) + setCard(t("priv.activity"), p.recent?.length
    ? `<ul class="set-log small">${p.recent.map((x) => `<li><bdi>${esc(new Date(x.at * 1000).toLocaleString(state.lang))} · ${esc(x.service)} · ${esc(x.method)} · ${x.status == null ? esc(t("status.unknown")) : "HTTP " + esc(String(x.status))}</bdi></li>`).join("")}</ul>`
    : `<div class="muted small">0</div>`);
}

function vaultSettings() {
  const p = state.privacy;
  const mode = !p.encrypted ? "plain" : p.locked ? "locked" : "unlocked";
  const unlocked = p.encrypted && !p.locked;
  const lock = unlocked || p.temporary.length ? `<button type="button" class="btn" id="vault-lock">${esc(t(unlocked ? "priv.lock" : "priv.clear"))}</button>` : "";
  const field = (key, name, min) => `<label class="field"><span>${esc(t(key))}</span><input type="password" name="${name}" autocomplete="off" minlength="${min}" required></label>`;
  return setCard(t("set.vault"), setRow(t("priv." + mode), lock, p.temporary.length ? `${t("priv.session")} · ${p.temporary.length}` : "")
    + (unlocked ? "" : `<form id="vault-form" class="stack set-form">
      ${p.encrypted ? "" : `<div class="notice small">${esc(t("priv.notice"))}</div>`}
      ${field("cr.passOne", "pass", p.encrypted ? 1 : 12)}${p.encrypted ? "" : field("cr.pass2", "again", 12)}
      <div><button class="btn primary">${esc(t(p.encrypted ? "priv.unlock" : "priv.encrypt"))}</button></div>
    </form>`))
    + setCard(t("set.data"), `<p class="muted small">${esc(t("set.dataSub"))}</p><div class="mono set-path">${esc(state.info.data_dir)}</div>`);
}

function aboutSettings(license) {
  const u = state.upd;
  return setCard(t("set.about"), setRow(t("set.version"), `<bdi>AppRecch ${esc(state.info.version)}</bdi>`) + setRow(t("set.rules"), `<bdi>${esc(state.info.rules_version)}</bdi>`)
    + `<div class="stack set-form"><div class="row">
        <button type="button" class="btn" id="upd-check" ${u.busy || u.installing ? "disabled" : ""}>${esc(t(u.busy ? "upd.checking" : "upd.check"))}</button>
        <button type="button" class="btn" id="upd-notes" aria-haspopup="dialog">${esc(t("upd.whatsNew"))}</button>
        ${u.info?.available ? `<button type="button" class="btn primary" id="upd-install" ${u.installing ? "disabled" : ""}>${esc(u.installing ? t("upd.installing", { pct: u.pct }) : t("upd.install", { v: u.info.version }))}</button>` : ""}
      </div>
      ${u.info && !u.info.available ? `<div class="muted small">${esc(t("upd.latest"))}</div>` : ""}
      ${u.info?.available && u.info.body ? `<div class="notice small" style="white-space:pre-wrap">${esc(u.info.body)}</div>` : ""}
      ${u.error ? `<div class="notice err small">${esc(u.error)}</div>` : ""}</div>`)
    + setCard("", `<details class="fold"><summary>${esc(t("set.license"))} (中文 / English)</summary>
      <pre id="license-text" tabindex="0" dir="ltr" class="code">${esc(license)}</pre>
      <button type="button" class="btn sm" id="license-accept">${esc(t("set.licenseAccept"))}</button></details>`);
}

let networkSave = Promise.resolve();
function wirePrivacy() {
  const net = $("#net-settings");
  net?.addEventListener("submit", (e) => e.preventDefault());
  // Saves run in order, so the last switch flipped always wins.
  net?.addEventListener("change", () => {
    const inputs = [...net.querySelectorAll("input")];
    const policy = Object.fromEntries(inputs.map((i) => [i.name, i.checked]));
    networkSave = networkSave.then(async () => {
      try {
        state.privacy = await invoke("save_network", { policy });
      } catch (err) {
        for (const i of inputs) i.checked = !!state.privacy.network[i.name];
        toast(errText(err));
      }
    });
  });
  $("#vault-form")?.addEventListener("submit", async e => {
    e.preventDefault();
    const form=e.target, passphrase=form.elements.pass.value, enable=!state.privacy.encrypted;
    if (enable && passphrase !== form.elements.again.value) return toast(t("cr.passMismatch"));
    if (enable && !(await askYes(t("priv.notice")))) return;
    form.reset();
    form.querySelector("button").disabled = true;
    try {
      await invoke("unlock_vault",{passphrase, enable});
      location.reload();
    } catch (err) { toast(errText(err)); form.querySelector("button").disabled = false; }
  });
  $("#vault-lock")?.addEventListener("click", async () => {
    try { await invoke("lock_vault"); location.reload(); }
    catch (err) { toast(errText(err)); }
  });
}

async function loadCreds() {
  const epoch = clientEpoch;
  const [privacy, sets, statuses, accounts, drafts] = await Promise.all([
    invoke("privacy_state"),
    invoke("credential_sets"),
    invoke("credential_statuses"),
    invoke("list_accounts"),
    invoke("credential_drafts").catch(() => ({})),
  ]);
  if (epoch !== clientEpoch) return;
  Object.assign(state, {privacy, credSets: sets, credStatus: statuses, accounts, drafts});
}

const clientName = (c) => (c?.name ? c.name : t("client.default"));
const currentClient = () => state.clients.clients.find((c) => c.id === state.clients.current);

// Everything shown belongs to the current client: reload it all.
async function switchClient(id) {
  $("#regions-dialog")?.close();
  approvedResults.clear();
  approvedBusy="";
  domainCenter.reset();
  clientEpoch++;
  state.clients = await invoke("set_current_client", { id });
  clientEpoch++;
  state.querying = false;
  state.inspection = [];
  state.sigPending = null;
  state.sigs = [];
  state.mediaDiffs = null;
  state.meta = null;
  state.media = null;
  state.sigPwEdit = null;
  state.appleSign = { loaded:false,busy:false,error:null,tab:"certs",data:null };
  state.rel = null;
  state.cfg = null;
  state.mcpPlan = null;
  let cache;
  [state.lib, cache] = await Promise.all([invoke("list_apps"), invoke("cached_status")]);
  state.statusByApp = {};
  for (const [k, c] of Object.entries(cache || {})) state.statusByApp[k] = fromCache(c);
  state.credCheck = {};
  state.appEdit = null;
  state.addFlow = null;
  state.pkgs = { app: null, list: [] };
  state.pkgDirScan = { app: null, dir: "", items: [], busy: false, error: null };
  state.selected = null;
  state.mp = { loaded: false, items: [], env: state.mp.env, edit: null, editInspect: null, busyId: null, results: {}, drafts: {} };
  state.push = { app: null, channels: state.push.channels, statuses: [], editing: null, editPublic: {}, testChannel: null, testRes: null, testBusy: false, exportText: null, exportKind: null };
  await loadCreds();
  await domainCenter.load();
  renderSidebar();
  await render();
  refreshStatus(currentApp());
}

function capSummary(store) {
  if (!store) return "";
  const c = store.capabilities;
  const parts = [];
  if (c.withdraw === "yes") parts.push(t("cap.withdraw.yes"));
  else if (c.withdraw === "no") parts.push(t("cap.withdraw.no"));
  else if (c.withdraw === "unverified") parts.push(t("cap.withdraw.unverified"));
  if (c.exact_status === "no") parts.push(t("cap.noStatus"));
  if (store.publishing?.scheduled) parts.push(t("cap.scheduled"));
  if (c.staged_rollout === "yes") parts.push(t("cap.staged"));
  return parts.join(" · ");
}

// ---------- i18n ----------
// Adding a language = add ui/locales/<code>.json and one line in index.json.
// Missing keys fall back to English.
const FALLBACK = "en-US";

async function fetchJson(path) {
  const res = await fetch(path);
  if (!res.ok) throw new Error(`${path}: ${res.status}`);
  return res.json();
}

async function loadLang(lang) {
  if (!state.languages.some((l) => l.code === lang)) lang = FALLBACK;
  if (!Object.keys(state.fallback).length) state.fallback = await fetchJson(`locales/${FALLBACK}.json`);
  const strings = lang === FALLBACK ? state.fallback : await fetchJson(`locales/${lang}.json`);
  state.strings = { ...state.fallback, ...strings };
  state.lang = lang;
  if (window.__TAURI__?.core) {
    invoke("domains_language", {notice: t("tls.notifyText")}).catch(() => {});
    invoke("policies_language", {notice: t("pol.notifyText")}).catch(() => {});
  }
  document.documentElement.lang = lang;
  document.documentElement.dir = lang.startsWith("ar") ? "rtl" : "ltr";
  if ($("#brand-ver")) $("#brand-ver").title = t("upd.whatsNew");
  document.querySelectorAll("[data-i18n]").forEach((el) => (el.textContent = t(el.dataset.i18n)));
  if (state.languages.length && $("#app-switch")?.innerHTML) renderSidebar();
  if (state.info) $("#foot-version").textContent = t("foot.version", { v: state.info.version });
}

// Picks the best available language from the system's preferred list:
// exact match first (pt-BR), Traditional vs Simplified Chinese script/region, then base language.
function systemLang() {
  const prefs = navigator.languages?.length ? navigator.languages : [navigator.language || FALLBACK];
  const codes = state.languages.map((l) => l.code);
  for (const p of prefs) {
    const low = p.toLowerCase();
    const exact = codes.find((c) => c.toLowerCase() === low);
    if (exact) return exact;
    if (low.startsWith("zh")) {
      const isHant = /-(hant|tw|hk|mo)\b/.test(low);
      const zhTarget = isHant ? "zh-TW" : "zh-CN";
      if (codes.includes(zhTarget)) return zhTarget;
    }
    const base = codes.find((c) => c.split("-")[0] === low.split("-")[0]);
    if (base) return base;
  }
  return FALLBACK;
}

function preferredLang() {
  const pref = localStorage.getItem("langPref") || "system";
  return pref === "system" ? systemLang() : pref;
}

async function setLangPref(pref) {
  localStorage.setItem("langPref", pref);
  await loadLang(pref === "system" ? systemLang() : pref);
  renderSidebar();
  render();
}


// ---------- dropdown menus (app switcher, language) ----------
const ICON = {
  chevron: '<svg class="chev" aria-hidden="true" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M7 10l5 5 5-5"/></svg>',
  check: '<svg aria-hidden="true" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12l5 5 9-10"/></svg>',
  globe: '<svg aria-hidden="true" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c2.5 2.7 3.8 5.7 3.8 9s-1.3 6.3-3.8 9c-2.5-2.7-3.8-5.7-3.8-9S9.5 5.7 12 3z"/></svg>',
  upload: '<svg aria-hidden="true" width="40" height="40" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M12 15V4M7 9l5-5 5 5"/><path d="M4 15v3a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-3"/></svg>',
  file: '<svg aria-hidden="true" width="36" height="36" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z"/><path d="M14 3v5h5M9 13h6M9 17h4"/></svg>',
  plus: '<svg aria-hidden="true" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M12 5v14M5 12h14"/></svg>',
  gear: '<svg aria-hidden="true" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M4 6h10M18 6h2M4 12h4M12 12h8M4 18h12M20 18h0"/><circle cx="16" cy="6" r="2"/><circle cx="10" cy="12" r="2"/><circle cx="18" cy="18" r="2"/></svg>',
  sun: '<svg aria-hidden="true" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M4.93 19.07l1.41-1.41M17.66 6.34l1.41-1.41"/></svg>',
  moon: '<svg aria-hidden="true" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z"/></svg>',
  eye: '<svg aria-hidden="true" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8z"/><circle cx="12" cy="12" r="3"/></svg>',
  eyeOff: '<svg aria-hidden="true" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M17.94 17.94A10.07 10.07 0 0 1 12 20c-7 0-11-8-11-8a18.45 18.45 0 0 1 5.06-5.94M9.9 4.24A9.12 9.12 0 0 1 12 4c7 0 11 8 11 8a18.5 18.5 0 0 1-2.16 3.19m-6.72-1.07a3 3 0 1 1-4.24-4.24"/><line x1="1" y1="1" x2="23" y2="23"/></svg>',
  copy: '<svg aria-hidden="true" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="9" width="13" height="13" rx="2" ry="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/></svg>',
};

const STORE_BRAND = {
  huawei: { bg: "#CF0A2C", ch: "H" },
  huawei_android: { bg: "#CF0A2C", ch: "H" },
  huawei_harmony: { bg: "#CF0A2C", ch: "H" },
  huawei_global: { bg: "#CF0A2C", ch: "H" },
  appgallery_global: { bg: "#CF0A2C", ch: "H" },
  honor: { bg: "#0066FF", ch: "R" },
  xiaomi: { bg: "#FF6900", ch: "Mi" },
  oppo: { bg: "#009E60", ch: "O" },
  vivo: { bg: "#415FFF", ch: "v" },
  tencent: { bg: "#0078D7", ch: "宝" },
  apple: { bg: "#1D1D1F", ch: "A" },
  app_store: { bg: "#1D1D1F", ch: "A" },
  mac_app_store: { bg: "#1D1D1F", ch: "M" },
  google_play: { bg: "#01875F", ch: "▶" },
  samsung: { bg: "#1428A0", ch: "S" },
  microsoft: { bg: "#00A4EF", ch: "⊞" },
  amazon: { bg: "#FF9900", ch: "a" },
  rustore: { bg: "#0077FF", ch: "Ru" },
  baidu: { bg: "#2932E1", ch: "百" },
  "360": { bg: "#19B955", ch: "3" },
  wandoujia: { bg: "#24B35B", ch: "豌" },
  meizu: { bg: "#008CFF", ch: "M" },
  lenovo: { bg: "#E2231A", ch: "L" },
};

function translateReasonLine(line) {
  let m;
  if ((m = line.match(/^当前线上版本\s+(.+)$/))) {
    return t("reason.liveVersion", { ver: m[1] });
  }
  if ((m = line.match(/^已上传构建\s+(.+?)（处理完成，待绑定提审）$/))) {
    return t("reason.appleBuildValid", { label: m[1] });
  }
  if ((m = line.match(/^已上传构建\s+(.+?)（Apple 云端处理中）$/))) {
    return t("reason.appleBuildProcessing", { label: m[1] });
  }
  if ((m = line.match(/^构建\s+(.+?)\s+校验未通过（(.+?)）$/))) {
    return t("reason.appleBuildInvalid", { label: m[1], state: m[2] });
  }
  if ((m = line.match(/^已上传构建\s+(.+)$/))) {
    return t("reason.appleBuildUploaded", { label: m[1] });
  }
  return line;
}

function formatReason(raw) {
  if (!raw) return "";
  let text = String(raw).trim();
  if (text.startsWith("{")) {
    try {
      const obj = JSON.parse(text);
      if (obj && typeof obj === "object" && !Array.isArray(obj)) {
        const picked = (zh() ? obj.zh_CN || obj.en_US : obj.en_US || obj.zh_CN) || Object.values(obj).find((v) => typeof v === "string");
        if (typeof picked === "string") text = picked;
      }
    } catch {}
  }
  return text
    .split(/\r?\n/)
    .map((l) => translateReasonLine(l.trim()))
    .filter(Boolean)
    .join(" ");
}

function storeBadge(id, cls = "") {
  const b = STORE_BRAND[id] || { bg: "#64748B", ch: (id || "?")[0].toUpperCase() };
  return `<span class="store-badge${cls ? " " + cls : ""}" aria-hidden="true" style="background:${b.bg}">${esc(b.ch)}</span>`;
}

function resolvedTheme() {
  const pref = localStorage.getItem("themePref") || "system";
  if (pref === "light" || pref === "dark") return pref;
  return window.matchMedia && window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
}

function applyTheme() {
  const theme = resolvedTheme();
  document.documentElement.dataset.theme = theme;
  const btn = $("#theme-toggle");
  if (btn) {
    btn.innerHTML = theme === "dark" ? ICON.sun : ICON.moon;
    const label = theme === "dark" ? t("set.themeLight") : t("set.themeDark");
    btn.title = label;
    btn.setAttribute("aria-label", label);
  }
}

function setThemePref(pref) {
  localStorage.setItem("themePref", pref);
  applyTheme();
}

function updateNavBadges() {
  const setBadge = (sel, text, cls) => {
    const el = $(sel);
    if (!el) return;
    if (!text) {
      el.textContent = "";
      el.hidden = true;
      el.className = "nav-badge";
    } else {
      el.textContent = text;
      el.hidden = false;
      el.className = "nav-badge " + cls;
    }
  };
  const app = currentApp();
  const rows = app ? state.statusByApp[app.id]?.rows || [] : [];
  const attn = rows.filter(
    (r) => r.state?.status === "rejected" || (!r.state && !["not_configured", "no_package", "unsupported"].includes(r.error.kind))
  ).length;
  setBadge("#badge-dashboard", attn ? String(attn) : "", "danger");
  const tlsCount = domainCenter.count();
  setBadge("#badge-domains", tlsCount ? String(tlsCount) : "", "warn");
  setBadge("#badge-apps", state.lib.apps.length ? String(state.lib.apps.length) : "", "neutral");
  const configured = state.credStatus.filter((c) => c.configured).length;
  setBadge("#badge-stores", configured ? String(configured) : "", "neutral");
  const soon = state.sigs.filter((r) => r.days_left != null && r.days_left <= 30).length;
  setBadge("#badge-signing", soon ? String(soon) : "", "warn");
}

const PALETTE = ["#2449C9", "#0F7B6C", "#B4461B", "#7A3FC2", "#B3245C", "#1F6F9F", "#6B5B12"];
function appIcon(app, size = 32) {
  if (app?.icon) return `<img class="appicon" src="${esc(app.icon)}" alt="" width="${size}" height="${size}" style="width:${size}px;height:${size}px">`;
  const name = (app?.name || "?").trim();
  const ch = [...name][0]?.toUpperCase() || "?";
  let h = 0;
  for (const c of name) h = (h * 31 + c.codePointAt(0)) >>> 0;
  return `<span class="appicon" aria-hidden="true" style="width:${size}px;height:${size}px;font-size:${Math.round(size * 0.46)}px;background:${PALETTE[h % PALETTE.length]}">${esc(ch)}</span>`;
}

const currentApp = () => state.lib.apps.find((a) => a.id === state.lib.current) || null;
const primaryPkg = (a) => a.android_package || a.harmony_bundle || a.ios_bundle_id || a.macos_bundle_id || "";

/// A trigger button plus a menu of buttons. items: {value, html, checked} or "sep".
function dropdown(id, triggerHtml, label, items) {
  const body = items
    .map((it) =>
      it === "sep"
        ? '<div class="menu-sep" role="separator"></div>'
        : `<button type="button" class="menu-item${it.checked ? " on" : ""}" role="menuitem" data-value="${esc(it.value)}">
            ${it.html}<span class="menu-check">${it.checked ? ICON.check : ""}</span></button>`
    )
    .join("");
  return `<button type="button" class="dd-trigger" aria-haspopup="menu" aria-expanded="false" aria-label="${esc(label)}" id="${id}-btn">${triggerHtml}${ICON.chevron}</button>
    <div class="menu" role="menu" aria-labelledby="${id}-btn" hidden>${body}</div>`;
}

function wireDropdown(root, onPick) {
  const btn = $(".dd-trigger", root);
  const menu = $(".menu", root);
  const items = () => [...menu.querySelectorAll(".menu-item")];
  const close = (focus) => {
    menu.hidden = true;
    btn.setAttribute("aria-expanded", "false");
    root.classList.remove("open");
    if (focus) btn.focus();
  };
  const open = () => {
    document.querySelectorAll(".dd.open").forEach((d) => d !== root && d._close?.());
    menu.hidden = false;
    root.classList.add("open");
    btn.setAttribute("aria-expanded", "true");
    (menu.querySelector(".menu-item.on") || items()[0])?.focus();
  };
  root._close = () => close(false);
  btn.addEventListener("click", () => (menu.hidden ? open() : close(true)));
  btn.addEventListener("keydown", (e) => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") (e.preventDefault(), open());
  });
  menu.addEventListener("keydown", (e) => {
    const list = items();
    const i = list.indexOf(document.activeElement);
    if (e.key === "Escape") (e.preventDefault(), close(true));
    else if (e.key === "ArrowDown") (e.preventDefault(), list[(i + 1) % list.length].focus());
    else if (e.key === "ArrowUp") (e.preventDefault(), list[(i - 1 + list.length) % list.length].focus());
    else if (e.key === "Tab") close(false);
  });
  menu.addEventListener("click", (e) => {
    const it = e.target.closest(".menu-item");
    if (!it) return;
    close(true);
    onPick(it.dataset.value);
  });
}
document.addEventListener("click", (e) => {
  document.querySelectorAll(".dd.open").forEach((d) => !d.contains(e.target) && d._close?.());
});

function renderSidebar() {
  const app = currentApp();
  const clientRoot = $("#client-switch");
  if (clientRoot) {
    const cur = currentClient();
    const items = state.clients.clients.map((c) => ({
      value: "client:" + c.id,
      checked: c.id === state.clients.current,
      html: `<span class="dd-text"><span class="dd-title">${esc(clientName(c))}</span><span class="dd-sub">${esc(t("client.apps", { n: c.apps }))}</span></span>`,
    }));
    items.push("sep");
    items.push({ value: "new", html: `<span class="menu-ico">${ICON.plus}</span><span>${esc(t("client.add"))}</span>` });
    items.push({ value: "manage", html: `<span class="menu-ico">${ICON.gear}</span><span>${esc(t("client.manage"))}</span>` });
    clientRoot.innerHTML =
      `<div class="dd-label">${esc(t("client.label"))}</div>` +
      dropdown("client-switch", `<span class="dd-text"><span class="dd-title">${esc(clientName(cur))}</span></span>`, t("client.label"), items);
    wireDropdown(clientRoot, async (v) => {
      if (v === "new" || v === "manage") {
        state.clientEdit = v === "new" ? { id: "", name: "", note: "" } : null;
        if (location.hash !== "#clients") location.hash = "#clients";
        else render();
        return;
      }
      const id = v.slice(7);
      if (id === state.clients.current) return;
      try {
        await switchClient(id);
      } catch (err) {
        toast(errText(err));
      }
    });
  }
  const appRoot = $("#app-switch");
  const trigger = app
    ? `${appIcon(app, 30)}<span class="dd-text"><span class="dd-title">${esc(app.name)}</span><span class="dd-sub${primaryPkg(app) ? " pkg" : ""}">${esc(primaryPkg(app) || t("apps.noPkg"))}</span></span>`
    : `<span class="appicon blank" aria-hidden="true" style="width:30px;height:30px">${ICON.plus}</span><span class="dd-text"><span class="dd-title">${esc(t("apps.none"))}</span><span class="dd-sub">${esc(t("apps.addFirst"))}</span></span>`;
  const items = state.lib.apps.map((a) => ({
    value: "app:" + a.id,
    checked: a.id === state.lib.current,
    html: `${appIcon(a, 26)}<span class="dd-text"><span class="dd-title">${esc(a.name)}</span><span class="dd-sub${primaryPkg(a) ? " pkg" : ""}">${esc(primaryPkg(a) || t("apps.noPkg"))}</span>${liveSummary(a)}</span>`,
  }));
  if (items.length) items.push("sep");
  items.push({ value: "add", html: `<span class="menu-ico">${ICON.plus}</span><span>${esc(t("apps.add"))}</span>` });
  items.push({ value: "manage", html: `<span class="menu-ico">${ICON.gear}</span><span>${esc(t("apps.manage"))}</span>` });
  appRoot.innerHTML = `<div class="dd-label">${esc(t("nav.currentApp"))}</div>` + dropdown("app-switch", trigger, t("nav.currentApp"), items);
  wireDropdown(appRoot, async (v) => {
    if (v === "add") return startAdd();
    if (v === "manage") {
      state.appEdit = null;
      location.hash = "#apps";
      return render();
    }
    const id = v.slice(4);
    if (id === state.lib.current) return;
    try {
      state.lib = await invoke("set_current_app", { id });
    } catch (err) {
      return toast(errText(err));
    }
    renderSidebar();
    render();
    refreshIfStale(currentApp(), 2);
  });

  const langRoot = $("#lang-switch");
  const pref = localStorage.getItem("langPref") || "system";
  const cur = state.languages.find((l) => l.code === state.lang);
  const langItems = [
    { value: "system", checked: pref === "system", html: `<span class="dd-text"><span class="dd-title">${esc(t("set.follow"))}</span><span class="dd-sub">${esc(state.languages.find((l) => l.code === systemLang())?.name || "")}</span></span>` },
    "sep",
    ...state.languages.map((l) => ({ value: l.code, checked: pref === l.code, html: `<span class="dd-title">${esc(l.name)}</span>` })),
  ];
  langRoot.innerHTML = dropdown("lang-switch", `<span class="menu-ico">${ICON.globe}</span><span class="dd-title">${esc(cur?.name || state.lang)}</span>`, "Language", langItems);
  wireDropdown(langRoot, (v) => setLangPref(v));
  applyTheme();
  updateNavBadges();
}

const OPTIONAL_SECTIONS = ["listings", "miniprogram", "signing", "push"];

function wireMarketGroups(form) {
  if (!form) return;
  for (const group of form.querySelectorAll("[data-market]")) {
    const rows = [...form.querySelectorAll("input[name=stores]:enabled")].filter(
      el => findStore(el.value)?.region === group.dataset.market);
    const update = () => {
      const count = rows.filter(el => el.checked).length;
      group.disabled = !rows.length;
      group.checked = rows.length > 0 && count === rows.length;
      group.indeterminate = count > 0 && count < rows.length;
    };
    group.addEventListener("change", () => {
      for (const el of rows) el.checked = group.checked;
      update();
    });
    for (const el of rows) el.addEventListener("change", update);
    update();
  }
}

function blankApp() {
  const stores = state.stores
    .filter((s) => s.available && s.id !== "mac_app_store" && isSetConfigured(setForStore(s.id)))
    .map((s) => s.id);
  return { id: "", name: "", icon: null, android_package: "", harmony_bundle: "", ios_bundle_id: "", macos_bundle_id: "", privacy_url: "", icp_number: "", icp_entity: "", copyright_number: "", review_info: { login_type: "password", account: "", password: "", access_code: "", notes: "" }, last_release_notes: "", store_ids: {}, stores };
}

// Resize a picked image to a 128px PNG data URL so apps.json stays small.
function iconFromFile(file) {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.onload = () => {
      const c = document.createElement("canvas");
      c.width = c.height = 128;
      const g = c.getContext("2d");
      const side = Math.min(img.width, img.height);
      g.drawImage(img, (img.width - side) / 2, (img.height - side) / 2, side, side, 0, 0, 128, 128);
      URL.revokeObjectURL(img.src);
      resolve(c.toDataURL("image/png"));
    };
    img.onerror = reject;
    img.src = URL.createObjectURL(file);
  });
}

const fromCache = (c) => ({
  rows: c.rows.map(row => ({
    ...row,
    checkedAt: new Date((c.checked_by_store?.[row.store] ?? c.checked_at) * 1000),
    previousSuccess: row.error ? c.previous_success?.[row.store] : undefined,
  })),
  at: new Date(c.checked_at * 1000)
});

function lastSuccessfulStatus(row) {
  const last = row.previousSuccess;
  if (!last) return "";
  const status = [t("status." + (last.status || "unknown")), last.version_name,
    last.version_code != null ? "(" + last.version_code + ")" : ""].filter(Boolean).join(" · ");
  const time = new Date(last.at * 1000).toLocaleString(state.lang);
  return `<div class="muted small">${esc(t("live.previous", { time, status }))}</div>`;
}

async function refreshStatus(app, stores, manual = false) {
  if (state.privacy.network.offline || state.privacy.locked || (!manual && state.privacy.network.refresh === false)) return;
  if (!app || !app.stores.length || state.querying) return;
  let targetStores = stores || null;
  // Avoid triggering Xiaomi's strict rate limit (-20035) on back-to-back full refreshes
  // when Xiaomi already succeeded within the last 15 seconds.
  if (!targetStores && app.stores.includes("xiaomi") && app.stores.length > 1) {
    const prevMi = state.statusByApp[app.id]?.rows?.find((r) => r.store === "xiaomi");
    const age = Date.now() - prevMi?.checkedAt?.getTime();
    if (prevMi?.state && !prevMi.error && age >= 0 && age < 15000) {
      targetStores = app.stores.filter((s) => s !== "xiaomi");
    }
  }
  const epoch = clientEpoch;
  state.querying = app.id;
  render();
  try {
    const res = fromCache(await invoke("query_app_status", { id: app.id, stores: targetStores }));
    state.statusByApp[app.id] = res;
  } catch (err) {
    if (epoch === clientEpoch) toast(errText(err));
  }
  if (epoch !== clientEpoch) return;
  state.querying = false;
  renderSidebar();
  render();
}

// Refresh when the last result is older than maxAgeMin (0: always).
function refreshIfStale(app, maxAgeMin) {
  const c = app && state.statusByApp[app.id];
  if (!app || (c && Date.now() - c.at.getTime() < maxAgeMin * 60000)) return;
  refreshStatus(app);
}

// ---------- live store status (chips) ----------
function ago(at) {
  const m = Math.floor((Date.now() - at.getTime()) / 60000);
  if (m < 1) return t("live.justNow");
  if (m < 60) return t("live.minAgo", { n: m });
  const h = Math.floor(m / 60);
  return h < 24 ? t("live.hourAgo", { n: h }) : t("live.dayAgo", { n: Math.floor(h / 24) });
}

// What one store said about an app, as a chip: class, label, version, link.
function rowChip(r) {
  if (r.state) {
    const s = r.state;
    const ver = s.version_name || (s.version_code != null ? String(s.version_code) : "");
    if (!s.status) return { cls: "s-unknown", label: formatRawStatus(s.raw_status) || t("live.listed"), ver, title: t("dash.noStatusApi") };
    return { cls: "s-" + s.status, label: t("status." + s.status), ver, title: [formatRawStatus(s.raw_status), s.reason].filter(Boolean).join(" · ") };
  }
  const k = r.error?.kind;
  const map = {
    not_configured: ["s-unknown", "live.notConnected", "cred"],
    app_not_found: ["s-withdrawn", "live.notFound", ""],
    no_package: ["s-unknown", "live.noPkg", ""],
    unsupported: ["s-unknown", "live.noApi", ""],
    auth_failed: ["s-rejected", "live.authFailed", "cred"],
    network: ["s-rejected", "live.network", ""],
  };
  const [cls, key, href] = map[k] || ["s-rejected", "live.error", ""];
  return { cls, label: t(key), ver: "", title: errText(r.error), href };
}

function liveChips(app) {
  if (!app.stores.length) return `<span class="muted small">${esc(t("dash.noStores"))}</span>`;
  const c = state.statusByApp[app.id];
  const chips = app.stores
    .map((id) => {
      const st = findStore(id);
      const name = st ? storeName(st) : id;
      const r = c?.rows.find((x) => x.store === id);
      const k = r ? rowChip(r) : { cls: "s-none", label: t("live.unchecked"), ver: "", title: "" };
      const inner = `<b>${esc(name)}</b><span>${esc(k.label)}</span>${k.ver ? `<span class="mono">${esc(k.ver)}</span>` : ""}`;
      return k.href === "cred"
        ? `<a class="lchip ${k.cls}" href="#" data-cred-store="${esc(id)}" data-cred-app="${esc(app.id)}" title="${esc(k.title)}">${inner}</a>`
        : k.href
        ? `<a class="lchip ${k.cls}" href="${k.href}" title="${esc(k.title)}">${inner}</a>`
        : `<a class="lchip ${k.cls}" href="#detail/${esc(id)}" data-use-app="${esc(app.id)}" title="${esc(k.title)}">${inner}</a>`;
    })
    .join("");
  return `<div class="lchips">${chips}</div><div class="muted small">${esc(liveWhen(app))}</div>`;
}

function liveWhen(app) {
  if (state.querying === app.id) return t("dash.querying");
  const c = state.statusByApp[app.id];
  return c ? t("live.checked", { ago: ago(c.at) }) : t("live.never");
}

// One line for the app switcher: counts by state plus when it was checked.
function liveSummary(app) {
  const c = state.statusByApp[app.id];
  if (!c || !app.stores.length) return "";
  const counts = {};
  for (const id of app.stores) {
    const r = c.rows.find((x) => x.store === id);
    const k = r ? rowChip(r) : { cls: "s-none", label: t("live.unchecked") };
    const key = k.cls + "|" + k.label;
    counts[key] = (counts[key] || 0) + 1;
  }
  const dots = Object.entries(counts)
    .map(([key, n]) => {
      const [cls, label] = key.split("|");
      return `<span class="ldot ${cls}" title="${esc(label)}">${n}</span>`;
    })
    .join("");
  return `<span class="lsum">${dots}<span>${esc(ago(c.at))}</span></span>`;
}

// ---------- adding an app: by hand, or pulled from a store ----------
function mcpPlanHtml(p) {
  const lines = p.diff
    .map((l) => `<span class="${l.startsWith("+") ? "d-add" : l.startsWith("-") ? "d-del" : ""}">${esc(l)}</span>`)
    .join("\n");
  return `<div class="mcp-plan stack" style="gap:8px"><div class="small">${esc(t(p.exists ? "mcp.willEdit" : "mcp.willCreate", { path: p.path }))}</div>
    <pre class="code diff">${lines}</pre>
    <div class="row"><button class="btn primary sm" id="mcp-apply">${esc(t("mcp.confirm"))}</button><button class="btn sm" id="mcp-cancel">${esc(t("cr.cancel"))}</button></div></div>`;
}

// ---------- config import ----------

function cfgPrompt(mode) {
  const lines = t(mode === "mcp" ? "cfg.promptMcp" : "cfg.promptCli", { client: clientName(currentClient()) });
  return lines + "\n\n```json\n" + (state.cfgTemplate || "").trim() + "\n```\n";
}

const fmtSize = (n) => (n < 1024 ? n + " B" : n < 1048576 ? (n / 1024).toFixed(1) + " KB" : (n / 1048576).toFixed(1) + " MB");

function cfgSteps(c) {
  const mode = state.cfgMode || "cli";
  const file = c.file;
  const ai = `<details class="fold" data-fold="cfg-ai" ${foldOpen("cfg-ai")}><summary>${esc(t("cfg.aiFold"))}</summary><div class="cfg-step" style="margin-top:10px">
      <div class="muted small">${esc(t("cfg.s1sub"))}</div>
      <div class="seg" role="tablist">
        <button type="button" role="tab" class="${mode === "cli" ? "on" : ""}" data-cfg-mode="cli" aria-selected="${mode === "cli"}">${esc(t("cfg.modeCli"))}</button>
        <button type="button" role="tab" class="${mode === "mcp" ? "on" : ""}" data-cfg-mode="mcp" aria-selected="${mode === "mcp"}">${esc(t("cfg.modeMcp"))}</button>
      </div>
      <textarea class="code prompt" id="cfg-prompt" readonly rows="7" aria-label="${esc(t("cfg.s1"))}">${esc(cfgPrompt(mode))}</textarea>
      <div class="row"><button type="button" class="btn primary" id="cfg-copy">${esc(t("cfg.copy"))}</button>
        <button type="button" class="btn" id="cfg-template">${esc(t("cfg.template"))}</button>
        <span class="muted small">${esc(t("cfg.noSecrets"))}</span></div>
    </div></details>`;
  return `<div class="cfg-step">
      <div class="cfg-h"><b>${esc(t("cfg.s2"))}</b></div>
      <label class="drop${file ? " has" : ""}" id="cfg-drop" for="cfg-file">
        <input type="file" id="cfg-file" accept=".json,.toml,application/json" hidden>
        ${file
          ? `<span class="drop-ico">${ICON.file || "📄"}</span><span class="drop-name">${esc(file.name)}</span><span class="muted small">${esc(fmtSize(file.size))}</span>
             ${c.checking ? `<span class="spin" aria-hidden="true"></span><span class="small">${esc(t("cfg.checking"))}</span>` : `<span class="link">${esc(t("cfg.change"))}</span>`}`
          : `<span class="drop-ico">${ICON.upload || "⬆"}</span><span class="drop-t">${esc(t("cfg.dropHere"))}</span>
             <span class="btn primary lg">${esc(t("cfg.choose"))}</span><span class="muted small">${esc(t("cfg.file"))}</span>`}
      </label>
      <div class="muted small wrap">${esc(c.checking ? t("cfg.checking") : t("cfg.note"))}</div>
    </div>${ai}`;
}

// A chosen or dropped file is checked at once (nothing is saved); the
// only click left is to confirm the import.
async function cfgLoad(file) {
  // file: {name, size, content}
  state.cfg = { file, name: file.name, content: file.content, checking: true };
  state.panel = "config";
  if (!(location.hash || "").startsWith("#stores")) location.hash = "#stores";
  else await render();
  try {
    const report = await invoke("import_config", { content: file.content, sourcePath:file.path || null, dryRun: true });
    if (state.cfg?.content !== file.content) return;
    state.cfg = { file, name: file.name, content: file.content, report };

  } catch (err) {
    if (state.cfg?.file !== file) return;
    state.cfg = { file, name: file.name, content: file.content };
    toast(errText(err));
  }
  await render();
}

async function cfgLive(force, again) {
  const c = state.cfg;
  if (!c) return;
  state.cfg = { ...c, live: true, retrying: force };
  await render();
  try {
    const out = await invoke("import_config_live", { content: c.content, sourcePath:c.file.path || null, force, again });
    if (state.cfg?.content !== c.content) return;
    const prev = again ? c.outcome?.checked || [] : [];
    const checked = [...prev.filter((p) => !out.checked.some((x) => x.account === p.account && x.client === p.client)), ...out.checked];
    state.cfg = { ...c, live: false, report: out, outcome: { ...out, checked } };
    state.credCheck = {};
    await loadCreds();
    state.lib = await invoke("list_apps");
    renderSidebar();
  } catch (err) {
    if (state.cfg?.file !== c.file) return;
    state.cfg = { ...c, live: false };
    toast(errText(err));
  }
  await render();
}

// The live check: one row per account while stores answer, then what
// was saved, what a store turned down and what couldn't be reached.
function cfgOutcome(c) {
  const setLabel = (id) => {
    const base = String(id).split("#")[0];
    const set = state.credSets.find((x) => x.id === base);
    return set ? setName(set) : id;
  };
  const chip = (file) => `<div class="row filechip">${ICON.file}<span><b>${esc(c.name || "")}</b>${file ? ` <span class="muted small">${esc(fmtSize(file.size))}</span>` : ""}</span></div>`;
  if (c.live && !c.outcome) {
    const rows = (c.report?.accounts || []).map((a) => `<li class="row"><span class="spin" aria-hidden="true"></span><b>${esc(setLabel(a.split(" / ").pop()))}</b><span class="muted small">${esc(t("cfg.verifying"))}</span></li>`).join("");
    return `<div class="stack">${chip(c.file)}
      <div class="alert"><div class="t1">${esc(t("cfg.liveTitle"))}</div><div class="small">${esc(t("cfg.liveSub"))}</div></div>
      <ul class="live-rows">${rows || `<li class="row"><span class="spin"></span>${esc(t("cfg.verifying"))}</li>`}</ul></div>`;
  }
  const o = c.outcome;
  const by = (k) => o.checked.filter((x) => k.includes(x.live));
  const saved = by(["verified", "unchecked", "forced"]);
  const rejected = by(["rejected"]);
  const unreachable = by(["unreachable"]);
  const pill = { verified: ["s-live", "cfg.lv.verified"], unchecked: ["s-pending", "cfg.lv.unchecked"], forced: ["s-pending", "cfg.lv.forced"] };
  const row = (x, extra) => `<li class="row" style="gap:8px;flex-wrap:wrap"><b>${esc(setLabel(x.account))}</b>${extra}</li>`;
  const incomplete = (o.issues || []).filter((i) => i.code === "account_incomplete");
  const fieldLabel = (setId, key) => {
    const f = state.credSets.find((x) => x.id === setId)?.fields.find((x) => x.key === key);
    return f ? (zh() ? f.label_zh : f.label_en) : key;
  };
  const tone = rejected.length || unreachable.length || incomplete.length ? "warn" : "ok";
  const busy = c.live ? "disabled" : "";
  return `<div class="stack">${chip(c.file)}
    <div class="alert ${tone}"><div class="t1">${esc(tone === "ok" ? t("cfg.allSaved") : t("cfg.needAttention"))}</div>
      <div class="small">${esc(t("cfg.savedSum", { apps: o.apps.length, accounts: saved.length }))}${incomplete.length ? esc(t("cfg.incSum", { n: incomplete.length })) : ""}${rejected.length ? esc(t("cfg.rejSum", { n: rejected.length })) : ""}${unreachable.length ? esc(t("cfg.unrSum", { n: unreachable.length })) : ""}</div></div>
    ${incomplete.length ? `<div class="cfg-group"><div class="cfg-gh">${esc(t("cfg.g.incomplete"))}</div>
      <ul class="live-rows">${incomplete.map((i) => row({ account: i.subject }, `<span class="small">${esc(t("cfg.missingSecret", { fields: i.fields.map((k) => fieldLabel(i.subject, k)).join("、") }))}</span>
        <button type="button" class="btn sm primary" data-fill="${esc(i.subject)}">${esc(t("cr.fillSecret"))}</button>`)).join("")}</ul>
      <div class="small muted">${esc(t("cfg.draftKept"))}</div></div>` : ""}
    ${saved.length || o.apps.length ? `<div class="cfg-group"><div class="cfg-gh">${esc(t("cfg.g.saved"))}</div>
      ${o.apps.length ? `<div>${o.apps.map((a) => `<span class="pill s-live">${esc(a)}</span>`).join(" ")}</div>` : ""}
      <ul class="live-rows">${saved.map((x) => row(x, `<span class="pill ${pill[x.live][0]}">${esc(t(pill[x.live][1]))}</span>${(x.missing_apps || []).length ? `<span class="muted small">${esc(t("cfg.missingApps", { list: x.missing_apps.join("、") }))}</span>` : ""}`)).join("")}</ul></div>` : ""}
    ${rejected.length ? `<div class="cfg-group"><div class="cfg-gh">${esc(t("cfg.g.rejected"))}</div>
      <ul class="live-rows">${rejected.map((x) => row(x, `<span class="pill s-rejected">${esc(t("cfg.lv.rejected"))}</span><span class="small wrap">${esc(x.reason || "")}</span>`)).join("")}</ul>
      <div class="small muted">${esc(t("cfg.rejHelp"))}</div></div>` : ""}
    ${unreachable.length ? `<div class="cfg-group"><div class="cfg-gh">${esc(t("cfg.g.unreachable"))}</div>
      <ul class="live-rows">${unreachable.map((x) => row(x, `<span class="pill s-pending">${esc(t("cfg.lv.unreachable"))}</span>
        <button type="button" class="btn sm" data-retry ${busy}>${esc(t("cfg.retry"))}</button>
        <button type="button" class="btn sm" data-force="${esc(x.client + ":" + x.account)}" ${busy}>${esc(t("cfg.forceSave"))}</button>`)).join("")}</ul></div>` : ""}
    ${(o.untouched || []).length ? `<div class="small muted">${esc(t("cfg.untouched", { list: o.untouched.map(setLabel).join("、") }))}</div>` : ""}
    <div class="row">
      <button type="button" class="btn primary lg" id="cfg-finish">${esc(t("cfg.finish"))}</button>
      <button type="button" class="btn" id="cfg-undo" ${busy}>${esc(t("cfg.undo"))}</button>
      <button type="button" class="btn" id="cfg-again">${esc(t("cfg.change"))}</button>
    </div></div>`;
}

// ---------- listing folder & media sync ----------
const META_FIELDS = ["name", "short_description", "description", "release_notes"];
const mediaWritable = s => !!findStore(s)?.publishing?.media_write;

// Listing text is local. Google Play requires a temporary edit to read it.
function metaCard(app) {
  const stores = app.stores.filter((s) => findStore(s)?.publishing?.listing_read);
  if (!state.meta || state.meta.app !== app.id) state.meta = { app: app.id, store: stores[0] || null, view: null, plan: null, busy: false };
  const m = state.meta;
  if (!stores.includes(m.store)) {
    m.store = stores[0] || null;
    m.view = m.plan = null;
  }
  if (!stores.length)
    return `<section class="card stack"><h2 style="margin:0">${esc(t("meta.title"))}</h2><div class="muted">${esc(t("meta.none"))}</div></section>`;
  const sname = (id) => storeName(findStore(id)) || id;
  const writable = findStore(m.store)?.publishing?.listing_write;
  const tabs = stores
    .map((s) => `<button type="button" class="${s === m.store ? "on" : ""}" data-meta-store="${esc(s)}" ${m.busy ? "disabled" : ""}>${storeBadge(s, "sm")}<span>${esc(sname(s))}</span></button>`)
    .join("");
  let body = "";
  if (m.busy) body = `<div class="row small"><span class="spin"></span>${esc(t("meta.reading"))}</div>`;
  else if (m.view) {
    const v = m.view;
    const langs = [...new Set([...Object.keys(v.remote), ...Object.keys(v.local)])];
    const cell = (x) => (x == null ? `<span class="muted">—</span>` : `<div class="meta-text">${esc(x)}</div>`);
    const scope = langs.includes(m.lang) ? m.lang : "";
    m.lang = scope;
    const changes = v.changes.filter(c=> !scope || c.lang===scope);
    const rows = langs.filter(lang => !scope || lang===scope)
      .flatMap((lang) =>
        META_FIELDS.map((f) => {
          const l = v.local[lang]?.[f];
          const r = v.remote[lang]?.[f];
          if (l == null && r == null) return "";
          const changed = v.changes.some((c) => c.lang === lang && c.field === f);
          return `<tr class="${changed ? "meta-changed" : ""}">
            <td class="small"><div class="meta-field-cell"><strong>${esc(t("meta.f." + f))}</strong><span class="meta-lang-tag mono">${esc(lang)}</span></div></td>
            <td>${cell(r)}</td>
            <td>${cell(l)}${changed && writable ? `<span class="pill s-pending" style="margin-top:4px">${esc(t("meta.willSend"))}</span>` : ""}</td>
          </tr>`;
        }),
      )
      .join("");
    const hasLocal = Object.keys(v.local).length > 0;
    body = `
      <label class="field"><span>${esc(t("media.lang"))}</span><select id="meta-lang"><option value="">${esc(t("st.filter.all"))}</option>${langs.map(l=>`<option value="${esc(l)}" ${scope===l?"selected":""}>${esc(l)}</option>`).join("")}</select></label>
      ${!writable ? `<div class="notice small">${esc(t("meta.readOnlyStore"))}</div>` : ""}
      <div class="alert ${changes.length ? "warn" : "ok"} small"><div class="t1">${esc(
        !hasLocal ? t("meta.noLocal") : changes.length ? t("meta.changes", { n: changes.length }) : t("meta.same"),
      )}</div></div>
      <div class="tablewrap"><table class="t meta-table"><thead><tr><th style="width:130px">${esc(t("meta.field"))}</th>
        <th>${esc(t("meta.store"))}</th><th>${esc(t("meta.local"))}</th></tr></thead><tbody>${rows || `<tr><td colspan="3" class="muted">${esc(t("meta.empty"))}</td></tr>`}</tbody></table></div>
      <div class="row" style="flex-wrap:wrap">
        <button class="btn" id="meta-save">${esc(hasLocal ? t("meta.overwrite") : t("meta.saveLocal"))}</button>
        ${writable && changes.length ? `<button class="btn primary" id="meta-plan">${esc(t("meta.preview"))}</button>` : ""}
      </div>
      ${m.plan ? metaPlan(m.plan) : ""}`;
  } else body = `<div class="muted small">${esc(t("meta.hint"))}</div>`;
  return `<section class="card stack" id="meta-card">
    <div class="row" style="justify-content:space-between;align-items:center">
      <div><h2 style="margin:0">${esc(t("meta.title"))}</h2><div class="muted small">${esc(t("meta.sub"))}</div></div>
      <div class="row" style="gap:6px">
        <button type="button" class="btn sm" id="meta-pull" ${m.busy ? "disabled" : ""}>${esc(t("meta.pull"))}</button>
        <button type="button" class="btn sm" id="meta-open">${esc(t("meta.open"))}</button>
      </div>
    </div>
    <div class="tabs">${tabs}</div>
    ${body}</section>`;
}

function metaPlan(p) {
  if (p.done != null) return `<div class="alert ok small"><div class="t1">${esc(t("meta.sent", { n: p.done }))}</div></div>`;
  return `<div class="rel-store">
    ${p.problems.map((x) => `<div class="bad small">✗ ${esc(x)}</div>`).join("")}
    <details open><summary class="small">${esc(t("rel.calls", { n: p.calls.length }))}</summary>
    <table class="small rel-calls"><tbody>${p.calls
      .map((c) => `<tr><td class="mono">${esc(c.method)}</td><td class="mono small wrap">${esc(c.endpoint)}${c.params.map(([k, v]) => `<div><span class="muted">${esc(k)}</span> = ${esc(v)}</div>`).join("")}</td></tr>`)
      .join("")}</tbody></table></details>
    ${p.confirm ? `<div class="row" style="gap:8px;margin-top:4px"><button type="button" class="btn primary" id="meta-go-btn">${esc(t("meta.push"))}</button></div>` : ""}</div>`;
}

function wireMeta() {
  const app = currentApp();
  const m = state.meta;
  if (!app || !m) return;
  // Capture the exact app, client and store before asking or waiting. Do not
  // reuse another tab's view, preview code, or confirmation after a switch.
  const store = m.store;
  const epoch = clientEpoch;
  const active = () => epoch === clientEpoch && currentApp()?.id === app.id && state.meta === m && m.store === store;
  const run = async (operation, readsListing = true) => {
    if (m.busy || !store || !active()) return;
    m.busy = true;
    try {
      const allowGoogleEdit = readsListing && store === "google_play";
      if (allowGoogleEdit && !(await askYes(t("meta.googleEdit")))) return;
      if (!active()) return;
      await render();
      if (active()) await operation({ app: app.id, store, allowGoogleEdit });
    } catch (err) {
      if (active()) toast(errText(err));
    } finally {
      m.busy = false;
      if (active()) render();
    }
  };
  const pull = () => run(async args => {
    m.view = m.plan = null;
    const view = await invoke("metadata_pull", args);
    if (active()) m.view = view;
  });
  $$("[data-meta-store]").forEach((b) =>
    b.addEventListener("click", () => {
      if (!active() || m.busy || store === b.dataset.metaStore) return;
      m.store = b.dataset.metaStore;
      m.lang = "";
      m.view = m.plan = null;
      // Selecting a tab never opens a remote edit or starts a network call.
      render();
    }),
  );
  $("#meta-pull")?.addEventListener("click", pull);
  $("#meta-lang")?.addEventListener("change", e=>{
    m.lang = e.target.value;
    m.plan = null;
    render();
  });
  $("#meta-open")?.addEventListener("click", () => invoke("metadata_open", { app: app.id }).catch((e) => toast(errText(e))));
  $("#meta-save")?.addEventListener("click", async () => {
    const view = m.view;
    if (!view || (Object.keys(view.local).length && !(await askYes(t("meta.overwriteAsk"))))) return;
    if (m.view !== view) return;
    await run(async args => {
      const n = await invoke("metadata_save", { app: args.app, store, listing: m.lang ? (view.remote[m.lang] ? {[m.lang]:view.remote[m.lang]} : {}) : view.remote });
      // Saving files does not authorize another remote edit.
      if (active()) {
        m.view = m.plan = null;
        toast(t("meta.saved", { n }));
      }
    }, false);
  });
  $("#meta-plan")?.addEventListener("click", () => run(async args => {
    m.plan = null;
    const plan = await invoke("metadata_plan", { ...args, lang:m.lang || null });
    if (active()) m.plan = plan;
  }));
  $("#meta-go-btn")?.addEventListener("click", async () => {
    const confirm = m.plan?.confirm;
    if (!confirm || m.busy || !active()) return;
    const sname = storeName(findStore(store)) || store;
    if (!(await askYes(t("meta.confirmPush", { store: sname }))) || m.plan?.confirm !== confirm) return;
    await run(async args => {
      m.plan = null;
      const n = await invoke("metadata_push", { ...args, confirm, lang:m.lang || null });
      if (!active()) return;
      m.plan = { done: n };
      // Fetching again on Google Play would create another edit.
      if (store === "google_play") {
        m.view = null;
        toast(t("meta.sent", { n }));
      } else {
        const view = await invoke("metadata_pull", args);
        if (active()) m.view = view;
      }
      if (active()) refreshStatus(app, [store]);
    });
  });
}

function ensureMediaState(app) {
  const syncStores = app.stores.filter((s) => mediaWritable(s));
  if (!state.media || state.media.app !== app.id) {
    state.media = {
      app: app.id,
      view: null,
      selected: new Set(syncStores),
      lang: state.lang,
      includeIcon: true,
      includeScreenshots: true,
      pasteTarget: "shots",
      plans: {},
      busy: {},
      out: {},
    };
  }
  return state.media;
}

// Convert a pasted or dropped image File into [name, bytes] (auto-converting non-PNG/JPG to PNG).
async function imageFileToBytes(file, fallbackName) {
  const rawName = (file.name || fallbackName || "image.png").trim();
  if (file.type === "image/png" || file.type === "image/jpeg" || /\.(png|jpe?g)$/i.test(rawName)) {
    const buf = await file.arrayBuffer();
    return [rawName, [...new Uint8Array(buf)]];
  }
  const url = URL.createObjectURL(file);
  try {
    const img = await new Promise((resolve, reject) => {
      const el = new Image();
      el.onload = () => resolve(el);
      el.onerror = reject;
      el.src = url;
    });
    const c = document.createElement("canvas");
    c.width = img.naturalWidth || img.width;
    c.height = img.naturalHeight || img.height;
    c.getContext("2d").drawImage(img, 0, 0);
    const blob = await new Promise((resolve) => c.toBlob(resolve, "image/png"));
    const buf = await blob.arrayBuffer();
    const base = rawName.replace(/\.[^.]+$/, "") || "pasted";
    return [`${base}.png`, [...new Uint8Array(buf)]];
  } finally {
    URL.revokeObjectURL(url);
  }
}

async function applyMediaImageFiles(target, files) {
  const app = currentApp();
  if (!app || !files.length) return;
  const mm = ensureMediaState(app);
  try {
    if (target === "icon") {
      const [, bytes] = await imageFileToBytes(files[0], "icon.png");
      mm.view = await invoke("media_set_icon_bytes", { app: app.id, bytes });
      mm.plans = {};
      mm.out = {};
      toast(t("media.pastedIcon"));
    } else {
      const payloads = await Promise.all(files.map((f, i) => imageFileToBytes(f, `shot_${i + 1}.png`)));
      mm.view = await invoke("media_add_screenshots_bytes", { app: app.id, files: payloads });
      mm.plans = {};
      mm.out = {};
      toast(t("media.pastedShots", { n: payloads.length }));
    }
    render();
  } catch (err) {
    toast(errText(err));
  }
}

function mediaCard(app) {
  const mm = ensureMediaState(app);
  const v = mm.view;
  const assets = v?.assets || { dir: "", icon: null, screenshots: [] };
  const checks = v?.checks || [];
  const checkByStore = Object.fromEntries(checks.map((c) => [c.store, c]));
  const syncStores = app.stores.filter((s) => mediaWritable(s));
  const otherStores = app.stores.filter((s) => !mediaWritable(s));
  const sname = (id) => storeName(findStore(id)) || id;
  const hasAnyMedia = !!(assets.icon || assets.screenshots.length);

  const ico = assets.icon;
  const iconBox = `<div class="media-icon-box${mm.pasteTarget === "icon" ? " paste-active" : ""}" id="media-icon-box" tabindex="0" data-paste-target="icon">
    <div class="small" style="font-weight:600">${esc(t("media.iconTitle"))}</div>
    ${ico?.data_url
      ? `<img class="media-icon-preview" src="${esc(ico.data_url)}" alt="" data-zoom-img="${esc(ico.data_url)}" data-zoom-cap="${esc(`${ico.name} · ${ico.width}×${ico.height} · ${fmtSize(ico.size)}`)}">`
      : `<div class="media-icon-empty">${esc(t("media.noIcon"))}</div>`}
    ${ico ? `<div class="muted small mono">${ico.width}×${ico.height} · ${esc(fmtSize(ico.size))}</div>` : ""}
    <div class="row" style="justify-content:center;gap:6px">
      <button type="button" class="btn sm" id="media-pick-icon">${esc(ico ? t("media.replaceIcon") : t("media.pickIcon"))}</button>
      ${ico ? `<button type="button" class="btn sm" id="media-del-icon">${esc(t("media.remove"))}</button>` : ""}
    </div>
    <div class="paste-hint">${esc(t("media.pasteHintIcon"))}</div>
    <div class="muted small" style="font-size:11px;line-height:1.35">${esc(t("media.iconSpecHint"))}</div>
  </div>`;

  const shotCards = assets.screenshots
    .map((f) => `<div class="shot-card">
      <button type="button" class="media-shot-del" data-del-shot="${esc(f.name)}" title="${esc(t("media.remove"))}">×</button>
      ${f.data_url ? `<img class="shot-img" src="${esc(f.data_url)}" alt="" data-zoom-img="${esc(f.data_url)}" data-zoom-cap="${esc(`${f.name} · ${f.width}×${f.height} · ${fmtSize(f.size)}`)}">` : ""}
      <div class="shot-cap"><span class="mono">${f.width}×${f.height}</span><span>${esc(t("media.orient." + f.orientation))}</span></div>
      <div class="shot-cap" style="padding-top:0"><span class="muted" style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap">${esc(f.name)}</span><span>${esc(fmtSize(f.size))}</span></div>
    </div>`)
    .join("");

  const shotsBox = `<div class="media-shots-box${mm.pasteTarget === "shots" ? " paste-active" : ""}" id="media-shots-box" tabindex="0" data-paste-target="shots">
    <div class="row" style="justify-content:space-between;align-items:center">
      <div><strong class="small">${esc(t("media.shotsTitle"))}</strong> <span class="muted small">(${assets.screenshots.length})</span></div>
      <span class="paste-hint">${esc(t("media.pasteHintShots"))}</span>
    </div>
    ${shotCards ? `<div class="shot-grid">${shotCards}</div>` : `<div class="muted small">${esc(t("media.noShots"))}</div>`}
  </div>`;

  // Inline spec hint per store checkbox + collapsible detail list only when issues/warnings/notes exist
  const specHint = (storeId) => {
    if (!hasAnyMedia) return `<small>${esc(t("media.specEmptyShort"))}</small>`;
    const c = checkByStore[storeId];
    if (!c) return "";
    const issues = zh() ? c.issues_zh : c.issues_en;
    const warns = zh() ? (c.warnings_zh || []) : (c.warnings_en || []);
    const notes = zh() ? (c.notes_zh || []) : (c.notes_en || []);
    if (issues.length > 0 || c.level === "fail") return `<small class="bad">✗ ${esc(t("media.specFailShort", { n: issues.length }))}</small>`;
    if (warns.length > 0 || c.level === "warn") return `<small class="warnc">! ${esc(t("media.specWarnShort", { n: warns.length }))}</small>`;
    if (notes.length > 0) return `<small class="ok">↻ ${esc(t("media.specAutoShort"))}</small>`;
    return `<small class="ok">✓ ${esc(t("media.specOkShort"))}</small>`;
  };
  const allIssues = checks.flatMap((c) => {
    const store = zh() ? c.store_zh : c.store_en;
    const issues = (zh() ? c.issues_zh : c.issues_en).map((msg) => ({ store, cls: "bad", prefix: "✗ ", msg }));
    const warns = (zh() ? (c.warnings_zh || []) : (c.warnings_en || [])).map((msg) => ({ store, cls: "warnc", prefix: "! ", msg }));
    const notes = (zh() ? (c.notes_zh || []) : (c.notes_en || [])).map((msg) => ({ store, cls: "muted", prefix: "↻ ", msg }));
    return [...issues, ...warns, ...notes];
  });
  const specIssuesBlock = allIssues.length
    ? `<details class="fold" data-fold="media-spec" ${foldOpen("media-spec")}>
        <summary class="small">${esc(t("media.specIssues", { n: allIssues.length }))}</summary>
        <ul class="spec-issues-list small">${allIssues.map((it) => `<li class="${it.cls}">${it.prefix}<b>${esc(it.store)}</b>：${esc(it.msg)}</li>`).join("")}</ul>
      </details>`
    : "";

  // Current live screenshots for every configured store (show explicit reason when API omits images)
  const cachedRows = state.statusByApp[app.id]?.rows || [];
  const rowByStore = Object.fromEntries(cachedRows.map((r) => [r.store, r]));
  const liveMediaRows = app.stores
    .map((storeId) => {
      const r = rowByStore[storeId];
      const name = r ? (zh() ? r.store_zh : r.store_en) : sname(storeId);
      const d = r?.state?.detail;
      const hasImgs = !!(d && (d.icon_url || (d.screenshots && d.screenshots.length)));
      if (hasImgs) {
        const imgs = [
          d.icon_url ? `<img class="live-ico" src="${esc(d.icon_url)}" alt="" data-zoom-img="${esc(d.icon_url)}" data-zoom-cap="${esc(name + " · " + t("media.iconTitle"))}">` : "",
          ...(d.screenshots || []).map((u, idx) => `<img src="${esc(u)}" alt="" data-zoom-img="${esc(u)}" data-zoom-cap="${esc(`${name} · #${idx + 1}`)}">`),
        ].filter(Boolean).join("");
        return `<div class="media-live-store">
          <div class="row" style="justify-content:space-between"><span class="store-cell">${storeBadge(storeId, "sm")}<b>${esc(name)}</b></span><span class="muted small">${(d.screenshots || []).length} ${zh() ? "张主图" : "screenshots"}</span></div>
          <div class="media-live-thumbs">${imgs}</div>
        </div>`;
      }
      const reason = storeId === "xiaomi"
        ? t("media.liveNoApiXiaomi")
        : r
          ? t("media.liveNoImgs")
          : t("media.liveNotFetched");
      return `<div class="media-live-store">
        <div class="row" style="justify-content:space-between"><span class="store-cell">${storeBadge(storeId, "sm")}<b>${esc(name)}</b></span><span class="muted small">—</span></div>
        <div class="muted small">${esc(reason)}</div>
      </div>`;
    })
    .join("");

  const anyBusy = Object.values(mm.busy).some(Boolean);
  const selectedSync = syncStores.filter((s) => mm.selected.has(s));
  const readyPlans = selectedSync.filter((s) => mm.plans[s]?.confirm && !mm.out[s]);
  const planBlocks = selectedSync
    .filter((s) => mm.plans[s] || mm.out[s] || mm.busy[s])
    .map((s) => {
      const p = mm.plans[s];
      const o = mm.out[s];
      let inner = "";
      if (mm.busy[s]) inner = `<div class="row small"><span class="spin"></span>${esc(t("media.pushing"))}</div>`;
      else if (o) inner = `<div class="alert ${o.ok ? "ok" : "warn"} small">${esc(o.msg)}</div>`;
      else if (p) {
        const prevItems = [];
        if (p.preview_icon?.data_url) {
          const ic = p.preview_icon;
          const cap = `${sname(s)} · ${t("media.iconTitle")} (${ic.width}×${ic.height})`;
          prevItems.push(`<div class="media-prev-card is-icon">
            <img class="media-prev-img is-icon" src="${esc(ic.data_url)}" alt="" data-zoom-img="${esc(ic.data_url)}" data-zoom-cap="${esc(cap)}">
            <div class="media-prev-meta mono">${ic.width}×${ic.height}</div>
            <div class="media-prev-meta muted">${esc(fmtSize(ic.size))}</div>
          </div>`);
        }
        (p.preview_screenshots || []).forEach((sc, idx) => {
          if (!sc?.data_url) return;
          const cap = `${sname(s)} · #${idx + 1} (${sc.width}×${sc.height})`;
          prevItems.push(`<div class="media-prev-card">
            <img class="media-prev-img" src="${esc(sc.data_url)}" alt="" data-zoom-img="${esc(sc.data_url)}" data-zoom-cap="${esc(cap)}">
            <div class="media-prev-meta mono">${sc.width}×${sc.height}</div>
            <div class="media-prev-meta muted">${esc(fmtSize(sc.size))}</div>
          </div>`);
        });
        const previewStrip = prevItems.length
          ? `<div class="media-preview-strip">${prevItems.join("")}</div>`
          : "";
        inner = `${(p.problems || []).map((x) => `<div class="bad small">✗ ${esc(x)}</div>`).join("")}
          ${(p.warnings || []).map((x) => `<div class="warnc small">! ${esc(x)}</div>`).join("")}
          ${(p.notes || []).map((x) => `<div class="muted small">↻ ${esc(x)}</div>`).join("")}
          ${previewStrip}`;
      }
      return `<div class="rel-store"><div class="rel-h"><span class="store-cell">${storeBadge(s, "sm")}<b>${esc(sname(s))}</b></span></div>${inner}</div>`;
    })
    .join("");

  return `<section class="card stack" id="media-card">
    <div class="row" style="justify-content:space-between;align-items:center">
      <div><h2 style="margin:0">${esc(t("media.localTitle"))}</h2><div class="muted small">${esc(t("media.sub"))}</div></div>
      <div class="row" style="gap:6px">
        <button type="button" class="btn sm" id="media-add-shots">${ICON.plus}&nbsp;${esc(t("media.addShots"))}</button>
        <button type="button" class="btn sm" id="media-open-dir">${esc(t("meta.open"))}</button>
      </div>
    </div>
    <div class="media-split">${iconBox}${shotsBox}</div>
  </section>
  <section class="card stack">
    <div class="row" style="justify-content:space-between;align-items:center">
      <h2 style="margin:0">${esc(t("media.syncTitle"))}</h2>
      ${syncStores.length ? `<label class="row small" style="gap:6px"><span class="muted">${esc(t("media.lang"))}</span>
        <select id="media-lang" style="height:30px;font-size:12.5px">${languageOptions(mm.lang)}
        </select>
      </label>` : ""}
    </div>
    ${syncStores.length ? `
      <div class="checks">${syncStores.map((s) => `<label class="check"><input type="checkbox" data-media-store="${esc(s)}" ${mm.selected.has(s) ? "checked" : ""}><span>${esc(sname(s))}${specHint(s)}</span></label>`).join("")}</div>
      ${specIssuesBlock}
      <div class="row" style="justify-content:space-between;flex-wrap:wrap;gap:12px">
        <div class="row" style="gap:14px">
          <label class="row small" style="gap:6px;cursor:pointer"><input type="checkbox" id="media-inc-icon" ${mm.includeIcon ? "checked" : ""}><span>${esc(t("media.includeIcon"))}</span></label>
          <label class="row small" style="gap:6px;cursor:pointer"><input type="checkbox" id="media-inc-shots" ${mm.includeScreenshots ? "checked" : ""}><span>${esc(t("media.includeShots", { n: assets.screenshots.length }))}</span></label>
        </div>
        <div class="row" style="gap:8px">
          <button type="button" class="btn ${readyPlans.length ? "" : "primary"}" id="media-preview" ${anyBusy ? "disabled" : ""}>${esc(t("media.preview"))}</button>
          ${readyPlans.length ? `<button type="button" class="btn primary" id="media-push-all" ${anyBusy ? "disabled" : ""}>${esc(t("media.pushSelected", { n: readyPlans.length }))}</button>` : ""}
        </div>
      </div>
      ${planBlocks}
    ` : `<div class="muted small">${esc(t("media.noSyncStores"))}</div>`}
    ${otherStores.length ? `<div class="muted small">${esc(t("media.otherStoresNote", { list: otherStores.map(sname).join(zh() ? "、" : ", ") }))}</div>` : ""}
  </section>
  <details class="card fold" data-fold="media-live" ${foldOpen("media-live")}>
    <summary style="font-weight:600">${esc(t("media.liveCompare"))}</summary>
    <div class="media-live-strip" style="margin-top:12px">${liveMediaRows || `<div class="row" style="justify-content:space-between"><span class="muted small">${esc(t("media.noLiveMedia"))}</span><button type="button" class="btn sm" id="media-refresh-live" ${state.querying ? "disabled" : ""}>${esc(t("media.refreshLive"))}</button></div>`}</div>
  </details>`;
}

function wireMedia() {
  const app = currentApp();
  if (!app) return;
  const mm = ensureMediaState(app);
  const epoch = clientEpoch;
  const active = () => epoch === clientEpoch && state.media === mm && currentApp()?.id === app.id;
  const clearPlans = () => { mm.plans = {}; mm.out = {}; };
  const setTarget = (target) => {
    if (mm.pasteTarget === target) return;
    mm.pasteTarget = target;
    $("#media-icon-box")?.classList.toggle("paste-active", target === "icon");
    $("#media-shots-box")?.classList.toggle("paste-active", target === "shots");
  };
  $$("[data-paste-target]").forEach((box) => {
    const target = box.dataset.pasteTarget;
    box.addEventListener("mousedown", () => setTarget(target));
    box.addEventListener("focus", () => setTarget(target));
    box.addEventListener("dragover", (e) => {
      e.preventDefault();
      box.classList.add("over");
      setTarget(target);
    });
    box.addEventListener("dragleave", () => box.classList.remove("over"));
    box.addEventListener("drop", async (e) => {
      e.preventDefault();
      box.classList.remove("over");
      const imgs = [...(e.dataTransfer?.files || [])].filter((f) => f.type.startsWith("image/") || /\.(png|jpe?g|webp)$/i.test(f.name));
      if (imgs.length) await applyMediaImageFiles(target, imgs);
    });
  });
  $("#media-open-dir")?.addEventListener("click", () => invoke("metadata_open", { app: app.id }).catch((e) => toast(errText(e))));
  $("#media-refresh-live")?.addEventListener("click", () => refreshStatus(app, null, true));
  $("#media-pick-icon")?.addEventListener("click", async () => {
    const dlg = window.__TAURI__?.dialog;
    if (!dlg) return toast(t("need.tauri"));
    const picked = await dlg.open({ multiple: false, filters: [{ name: "Images", extensions: ["png", "jpg", "jpeg"] }] });
    if (!picked) return;
    const path = Array.isArray(picked) ? picked[0] : picked;
    try {
      mm.view = await invoke("media_set_icon", { app: app.id, path });
      clearPlans();
      toast(t("media.iconUpdated"));
      render();
    } catch (err) { toast(errText(err)); }
  });
  $("#media-del-icon")?.addEventListener("click", async () => {
    try {
      mm.view = await invoke("media_remove_icon", { app: app.id });
      clearPlans();
      render();
    } catch (err) { toast(errText(err)); }
  });
  $("#media-add-shots")?.addEventListener("click", async () => {
    const dlg = window.__TAURI__?.dialog;
    if (!dlg) return toast(t("need.tauri"));
    const picked = await dlg.open({ multiple: true, filters: [{ name: "Images", extensions: ["png", "jpg", "jpeg"] }] });
    if (!picked) return;
    const paths = [].concat(picked);
    if (!paths.length) return;
    try {
      mm.view = await invoke("media_add_screenshots", { app: app.id, paths });
      clearPlans();
      toast(t("media.shotsAdded"));
      render();
    } catch (err) { toast(errText(err)); }
  });
  $$("[data-del-shot]").forEach((b) =>
    b.addEventListener("click", async () => {
      try {
        mm.view = await invoke("media_remove_screenshot", { app: app.id, name: b.dataset.delShot });
        clearPlans();
        render();
      } catch (err) { toast(errText(err)); }
    }),
  );
  $$("[data-media-store]").forEach((cb) =>
    cb.addEventListener("change", () => {
      cb.checked ? mm.selected.add(cb.dataset.mediaStore) : mm.selected.delete(cb.dataset.mediaStore);
      clearPlans();
      render();
    }),
  );
  $("#media-inc-icon")?.addEventListener("change", (e) => { mm.includeIcon = e.target.checked; clearPlans(); render(); });
  $("#media-inc-shots")?.addEventListener("change", (e) => { mm.includeScreenshots = e.target.checked; clearPlans(); render(); });
  $("#media-lang")?.addEventListener("change", (e) => { mm.lang = e.target.value; clearPlans(); render(); });
  $("#media-preview")?.addEventListener("click", async () => {
    const targets = app.stores.filter((s) => mediaWritable(s) && mm.selected.has(s));
    if (!targets.length || (!mm.includeIcon && !mm.includeScreenshots)) return toast(t("media.selectSomething"));
    mm.plans = {};
    mm.out = {};
    targets.forEach((s) => (mm.busy[s] = true));
    await render();
    await Promise.all(
      targets.map(async (s) => {
        try {
          if (!active()) return;
          mm.plans[s] = await invoke("media_plan", {
            app: app.id,
            store: s,
            lang: mm.lang,
            includeIcon: mm.includeIcon,
            includeScreenshots: mm.includeScreenshots,
          });
        } catch (err) {
          mm.out[s] = { ok: false, msg: errText(err) };
        }
        mm.busy[s] = false;
      }),
    );
    render();
  });
  $("#media-push-all")?.addEventListener("click", async () => {
    const targets = app.stores.filter((s) => mediaWritable(s) && mm.selected.has(s) && mm.plans[s]?.confirm && !mm.out[s]);
    if (!targets.length) return;
    const names = targets.map((s) => storeName(findStore(s)) || s).join(zh() ? "、" : ", ");
    if (!(await askYes(t("media.confirmPush", { stores: names })))) return;
    for (const s of targets) {
      mm.busy[s] = true;
      await render();
      try {
        if (!active() || !mm.plans[s]?.confirm || mm.out[s]) return;
        const n = await invoke("media_push", {
          app: app.id,
          store: s,
          lang: mm.lang,
          includeIcon: mm.includeIcon,
          includeScreenshots: mm.includeScreenshots,
          confirm: mm.plans[s].confirm,
        });
        mm.out[s] = { ok: true, msg: t("media.pushed", { n, store: storeName(findStore(s)) || s }) };
      } catch (err) {
        mm.out[s] = { ok: false, msg: errText(err) };
      }
      mm.busy[s] = false;
      await render();
    }
    if (active()) refreshStatus(app, targets);
  });
}

// ---------- submit to stores ----------
// The release engine supplies supported formats in priority order. Store API
// capabilities can include features AppRecch does not implement yet.
function canRelease(store) {
  return !!findStore(store)?.publishing?.package_kinds?.length;
}

function pkgFor(store, pkgs, app = currentApp()) {
  const kinds = findStore(store)?.publishing?.package_kinds || [];
  if (!app || !kinds.length) return undefined;
  const expected = (store === "huawei_harmony" ? app.harmony_bundle
    : store === "mac_app_store" ? (app.macos_bundle_id || app.ios_bundle_id)
    : store === "app_store" ? app.ios_bundle_id
    : store === "microsoft" ? app.store_ids?.microsoft : app.android_package)?.trim();
  if (!expected) return undefined;
  if (store === "microsoft" && new Set(pkgs.filter(p=>kinds.includes(p.kind)).map(p=>p.package)).size>1) return undefined;
  // A Microsoft Store ID is not a Windows package identity. The release plan
  // compares that identity with the Store response before allowing submission.
  for (const kind of kinds) {
    const pick = pkgs.find(p => p.kind === kind && (store === "microsoft" || p.package === expected));
    if (pick) return pick;
  }
}

function ensureRelState(app) {
  if (!state.rel || state.rel.app !== app.id) {
    const ri = app.review_info || {};
    state.rel = {
      app: app.id,
      step: 1,
      notes: (app.last_release_notes || "").trim() || t("rel.defaultNotes"),
      at: "", zone: Intl.DateTimeFormat().resolvedOptions().timeZone || "UTC", fold: "",
      notesLocale: state.lang, mediaLocale: state.media?.app === app.id ? state.media.lang : state.lang,
      googleTrack: "production",
      privacyUrl: "",
      stale: false,
      syncMedia: true,
      reviewInfo: {
        login_type: ri.login_type || "password",
        account: ri.account || "",
        password: ri.password || "",
        access_code: ri.access_code || "",
        notes: ri.notes || "",
      },
      plans: {},
      out: {},
      busy: {},
      prog: {},
    };
  }
  if (!state.rel.step) state.rel.step = 1;
  if (!state.rel.reviewInfo) state.rel.reviewInfo = { login_type: "password", account: "", password: "", access_code: "", notes: "" };
  return state.rel;
}

function effectivePrivacyUrl(app) {
  const r = state.rel;
  const manual = (r?.app === app.id ? r.privacyUrl : "")?.trim();
  if (manual) return { url: manual, fromStore: null };
  const saved = (app.privacy_url || "").trim();
  if (saved) return { url: saved, fromStore: null };
  for (const row of state.statusByApp[app.id]?.rows || []) {
    const u = row.state?.detail?.privacy_url?.trim();
    if (u) return { url: u, fromStore: row.store };
  }
  return { url: "", fromStore: null };
}

function localizePkgWarn(w) {
  if (!w) return "";
  const exact = {
    "HarmonyOS signatures are checked by AppGallery Connect, not here": "pkg.warn.harmonySig",
    "unsigned: no v1, v2 or v3 signature found": "pkg.warn.unsignedApk",
    "unsigned: sign the AAB with your upload key": "pkg.warn.unsignedAab",
    "a .hap is a module; AppGallery Connect takes the signed .app package": "pkg.warn.hapModule",
    "versionName is a resource reference; check it in the store console": "pkg.warn.versionRes",
    "CFBundleVersion is not a number": "pkg.warn.cfBundleVer",
    "embedded.mobileprovision could not be read": "pkg.warn.provisionUnreadable",
    "no embedded.mobileprovision: is this a signed build?": "pkg.warn.noProvision",
    "not code-signed": "pkg.warn.notCodesigned",
  };
  if (exact[w]) return t(exact[w]);
  const m = /^provisioning profile expired (.+)$/.exec(w);
  if (m) return t("pkg.warn.provisionExpired", { date: m[1] });
  return w;
}

function localizeCheck(c, store) {
  const sname = storeName(findStore(store)) || store;
  const msg = c.message || "";
  switch (c.code) {
    case "update_blocked":
      return t("raw.UPDATE_BLOCKED");
    case "unsupported":
      return t("chk.unsupported", { store: sname });
    case "wrong_kind": {
      const m = /^.+ takes (.+), not (.+)$/.exec(msg);
      return m ? t("chk.wrong_kind", { store: sname, want: m[1], file: m[2] }) : msg;
    }
    case "package_mismatch": {
      const m = /^the package is (.+), but this app is (.+) at .+$/.exec(msg);
      return m ? t("chk.package_mismatch", { got: m[1], store: sname, want: m[2] }) : msg;
    }
    case "no_package":
      return t("chk.no_package", { store: sname });
    case "no_version_code":
      return t("chk.no_version_code");
    case "signature_mismatch":
      return t("chk.signature_mismatch");
    case "unsigned":
      return t("chk.unsigned");
    case "no_notes":
      return t("chk.no_notes");
    case "version_not_higher": {
      const m = /^version code (\d+) is not higher than the store's (\d+)$/.exec(msg);
      return m ? t("chk.version_not_higher", { new: m[1], live: m[2] }) : msg;
    }
    case "in_review":
      return t("chk.in_review");
    case "app_not_found":
      return t("chk.app_not_found");
    case "query_failed":
      return t("chk.query_failed", { detail: msg.replace(/^couldn't read the store's current version:\s*/i, "") });
    case "plan_failed":
      if (/privacy policy URL/i.test(msg)) return t("chk.xiaomiPrivacy");
      return msg;
    case "review_info_console_only":
      return t("chk.review_info_console_only", { store: sname });
    case "package":
      return localizePkgWarn(msg);
    default:
      return msg;
  }
}

// Convert a wall-clock minute to all real instants in an IANA zone.
// Probe on both sides of a transition and require an exact round trip.
function wallInstants(value, zone) {
  if (!/^\d{4}-\d\d-\d\dT\d\d:\d\d$/.test(value) || !zone) return [];
  const wall = Date.parse(value + ":00Z");
  if (!Number.isFinite(wall) || new Date(wall).toISOString().slice(0,16) !== value) return [];
  try {
    const fmt = new Intl.DateTimeFormat("en-GB", {
      timeZone: zone, calendar: "gregory", numberingSystem:"latn", hourCycle: "h23",
      year: "numeric", month: "2-digit", day: "2-digit", hour: "2-digit", minute: "2-digit",
    });
    const civil = ms => {
      const f = Object.fromEntries(fmt.formatToParts(ms).map(v => [v.type,v.value]));
      return Date.UTC(+f.year, +f.month - 1, +f.day, +f.hour, +f.minute);
    };
    const times = new Set();
    for (const hour of [-36,0,36]) {
      const probe = wall + hour * 3600000;
      const candidate = wall - (civil(probe) - probe);
      if (civil(candidate) === wall) times.add(candidate / 1000);
    }
    return [...times].sort((a,b) => a-b);
  } catch { return []; }
}
function scheduleInstant(r) {
  if (!r.at) return null;
  const times = wallInstants(r.at,r.zone);
  if (times.length === 1) return times[0];
  if (r.fold && times.includes(Number(r.fold))) return Number(r.fold);
  throw new Error(t(times.length ? "rel.fold" : "rel.invalidTime"));
}
function scheduleSummary(r) {
  if (!r.at) return t("pub.now");
  try {
    const date = new Date(scheduleInstant(r)*1000);
    const display = timeZone => date.toLocaleString(state.lang, {timeZone, dateStyle:"medium", timeStyle:"short"});
    return `${display(r.zone)} (${r.zone}) · ${display("Asia/Shanghai")} (UTC+8) · ${date.toISOString()}`;
  } catch (e) { return e.message; }
}
function zoneOptions(zone) {
  const zones = new Set([zone,"UTC","Asia/Shanghai","Asia/Tokyo","Asia/Kolkata","Europe/London","America/New_York",
    ...(typeof Intl.supportedValuesOf === "function" ? Intl.supportedValuesOf("timeZone") : [])]);
  return [...zones].map(z=>`<option value="${esc(z)}" ${z===zone?"selected":""}>${esc(z)}</option>`).join("");
}
function languageOptions(lang) {
  return [...new Set([lang, ...state.languages.map(l=>l.code), "en-US","zh-CN","zh-TW","en-GB","fr-CA","es-MX","hi-IN","nl-NL","th-TH","he-IL","pt-PT"])].map(code =>
    `<option value="${esc(code)}" ${code===lang?"selected":""}>${esc(code)} ${esc(state.languages.find(l=>l.code===code)?.name || "")}</option>`).join("");
}
function releaseHasLanguage(store) {
  return ["app_store","mac_app_store","google_play","amazon","honor","appgallery_global","huawei_android","huawei_harmony"].includes(store);
}
function relArgs(app, store, pkg) {
  const r = ensureRelState(app);
  return {
    app: app.id,
    store,
    path: pkg.path,
    notes: r.notes || "",
    release_at: scheduleInstant(r),
    notes_locale: releaseHasLanguage(store) ? r.notesLocale : "",
    media_locale: r.mediaLocale,
    google_track: store === "google_play" ? r.googleTrack : "",
    privacy_url: store === "xiaomi" ? effectivePrivacyUrl(app).url || null : null,
    sync_media: !!r.syncMedia,
    review_info: r.reviewEdited ? r.reviewInfo : null,
  };
}

const stepName = (s) => {
  const k = "rel.step." + s;
  const v = t(k);
  return v === k ? s : v;
};

function renderPublishConfig(app, pkgs, sel) {
  const r = ensureRelState(app);
  const can = sel.filter((s) => canRelease(s));
  const cannot = sel.filter((s) => !canRelease(s));
  const sname = (id) => storeName(findStore(id)) || id;
  const unscheduled = can.filter(id=>!findStore(id)?.publishing?.scheduled).map(sname);
  const diffMap = state.mediaDiffs?.app === app.id ? state.mediaDiffs.map : {};
  const autoChanged = can.filter((s) => diffMap[s]?.changed && (diffMap[s].sync_mode === "auto" || diffMap[s].sync_mode === "icon_only"));
  const consoleChanged = can.filter((s) => diffMap[s]?.changed && diffMap[s].sync_mode === "console_only");
  const anyLocalMedia = can.some((s) => diffMap[s]?.has_local);
  const effPriv = effectivePrivacyUrl(app);
  const needXiaomiPrivacy = can.includes("xiaomi");
  const times = wallInstants(r.at, r.zone);

  if (!can.length) {
    return `<section class="card stack"><div class="muted">${esc(t("rel.none"))}</div>
      ${cannot.length ? `<div class="muted small">${esc(t("rel.notHere", { list: cannot.map(sname).join(zh() ? "、" : ", ") }))}</div>` : ""}</section>`;
  }

  const privacyBlock = needXiaomiPrivacy
    ? effPriv.fromStore
      ? `<div class="pub-privacy-pill"><span>✓ ${esc(t("pub.privacyAuto", { store: sname(effPriv.fromStore) }))}</span><span class="mono" style="opacity:.85;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;max-width:260px" title="${esc(effPriv.url)}">${esc(effPriv.url)}</span></div>`
      : `<label class="field"><span>${esc(t("pub.privacyLabel"))}</span><input type="url" id="rel-privacy-url" value="${esc(r.privacyUrl || app.privacy_url || "")}" placeholder="${esc(t("pub.privacyPh"))}"></label>`
    : "";

  return `<section class="card stack">
    <div class="grid2">
      <label class="field"><span>${esc(t("rel.notes"))}</span><textarea id="rel-notes" rows="3" maxlength="1000">${esc(r.notes)}</textarea></label>
      <div class="stack" style="gap:10px">
        ${can.includes("google_play") ? `<label class="field"><span>Google Play · ${esc(t("rel.track"))}</span><select id="rel-track">${["production","qa","alpha","beta"].map(track=>`<option value="${track}" ${track===r.googleTrack?"selected":""}>${track==="qa" ? t("rel.internal")+" (qa)" : track}</option>`).join("")}</select></label>` : ""}
        ${can.some(releaseHasLanguage) ? `<label class="field"><span>${esc(t("rel.notes"))} · ${esc(t("media.lang"))}</span><select id="rel-language">${languageOptions(r.notesLocale)}</select></label>` : ""}
        ${anyLocalMedia ? `<label class="field"><span>${esc(t("media.lang"))} · ${esc(t("media.title"))}</span><select id="rel-media-language">${languageOptions(r.mediaLocale)}</select></label>` : ""}
        <label class="field"><span>${esc(t("capname.scheduled_release"))} · ${esc(t("rel.zone"))}</span><select id="rel-zone">${zoneOptions(r.zone)}</select></label>
        <label class="field"><span>${esc(t("capname.scheduled_release"))}</span><input type="datetime-local" id="rel-at" value="${esc(r.at)}" ${unscheduled.length && !r.at ? "disabled" : ""}></label>
        ${times.length > 1 ? `<label class="field"><span>${esc(t("rel.fold"))}</span><select id="rel-fold"><option value="">—</option>${times.map(at=>`<option value="${at}" ${String(at)===r.fold?"selected":""}>${new Date(at*1000).toISOString()}</option>`).join("")}</select></label>` : ""}
        ${r.at ? `<div class="small wrap" role="status">${esc(scheduleSummary(r))}</div>` : ""}
        ${unscheduled.length ? `<div class="small muted">${esc(t("privacy.schedule"))} · ${esc(unscheduled.join(", "))}</div>` : ""}
        ${privacyBlock}
      </div>
    </div>
    ${(() => {
      const ri = r.reviewInfo || {};
      const hasRev = !!(ri.account || ri.password || ri.access_code || ri.notes);
      return `<details class="rel-media-box" ${hasRev ? "open" : ""}>
        <summary class="small" style="cursor:pointer;font-weight:600">${esc(t("rel.reviewTitle"))}${(hasRev || app.review_configured) ? " ✓" : ""}</summary>
        <div class="stack" style="gap:10px;margin-top:10px">
          <div class="muted small">${esc(t("rel.reviewHint"))}</div>
          <div class="grid3">
            <label class="field"><span>${esc(t("apps.revType"))}</span><select id="rel-rev-type"><option value="password" ${(ri.login_type || "password") === "password" ? "selected" : ""}>${esc(t("apps.revTypePwd"))}</option><option value="sms" ${ri.login_type === "sms" ? "selected" : ""}>${esc(t("apps.revTypeSms"))}</option></select></label>
            <label class="field"><span>${esc(t("apps.revAccount"))}</span><input type="text" id="rel-rev-account" value="${esc(ri.account || "")}" placeholder="${esc(t("apps.optional"))}" spellcheck="false" autocomplete="off"></label>
            <label class="field"><span>${esc(ri.login_type === "sms" ? t("apps.revSmsCode") : t("apps.revPassword"))}</span><input type="password" autocomplete="new-password" id="rel-rev-password" value="${esc(ri.password || "")}" placeholder="${esc(t("apps.optional"))}" spellcheck="false" autocomplete="off"></label>
          </div>
          <label class="field"><span>${esc(t("apps.revCode"))}</span><input type="password" autocomplete="new-password" id="rel-rev-code" value="${esc(ri.access_code || "")}" placeholder="${esc(t("apps.optional"))}" spellcheck="false" autocomplete="off"></label>
          <label class="field"><span>${esc(t("apps.revNotes"))}</span><textarea id="rel-rev-notes" rows="2" placeholder="${esc(t("apps.revNotesPh"))}">${esc(ri.notes || "")}</textarea></label>
        </div>
      </details>`;
    })()}
    ${anyLocalMedia ? `<div class="rel-media-box">
      <div class="row" style="justify-content:space-between;align-items:center;gap:8px;flex-wrap:wrap">
        <label class="chk small"><input type="checkbox" id="rel-sync-media" ${r.syncMedia ? "checked" : ""}><span>${esc(t("rel.syncMedia"))}</span></label>
        <a class="small" href="#listings">${esc(t("rel.syncMediaEdit"))}</a>
      </div>
      ${autoChanged.length ? `<div class="warnc small">${esc(t("rel.syncMediaAuto", { list: autoChanged.map(sname).join(zh() ? "、" : ", ") }))}</div>` : ""}
      ${consoleChanged.length ? `<div class="muted small">${esc(t("rel.syncMediaConsole", { list: consoleChanged.map(sname).join(zh() ? "、" : ", ") }))}</div>` : ""}
    </div>` : ""}
    ${cannot.length ? `<div class="muted small">${esc(t("rel.notHere", { list: cannot.map(sname).join(zh() ? "、" : ", ") }))}</div>` : ""}
  </section>`;
}

function fmtSpeed(bps) {
  if (!bps || bps <= 0) return "";
  if (bps >= 1024 * 1024) return (bps / (1024 * 1024)).toFixed(1) + " MB/s";
  if (bps >= 1024) return (bps / 1024).toFixed(0) + " KB/s";
  return bps + " B/s";
}

function renderUploadBox(store, pr) {
  const phase = pr?.phase || "starting";
  const pct = pr?.pct ?? 0;
  const indet = phase === "starting" || (phase === "finalizing" && pct >= 100);
  const phaseText = t("rel.phase." + phase);
  const bytesText = pr?.total ? `${fmtSize(pr.sent || 0)} / ${fmtSize(pr.total)}` : "";
  const speedText = phase === "uploading" ? fmtSpeed(pr?.bps) : "";
  return `<div class="pub-up-box" data-up-store="${esc(store)}">
    <div class="pub-up-head">
      <span class="pub-up-status"><span class="pub-up-pulse"></span><span data-up-phase>${esc(phaseText)}</span></span>
      <span class="pub-up-pct" data-up-pct>${pct}%</span>
    </div>
    <div class="pub-up-track"><div class="pub-up-fill ${indet ? "indet" : ""}" data-up-fill style="width:${indet ? 38 : pct}%"></div></div>
    <div class="pub-up-meta"><span data-up-bytes>${esc(bytesText)}</span><span data-up-speed>${esc(speedText)}</span></div>
  </div>`;
}

function updateUploadDom(store, pr) {
  const box = document.querySelector(`[data-up-store="${CSS.escape(store)}"]`);
  if (!box) return;
  const phase = pr?.phase || "starting";
  const pct = pr?.pct ?? 0;
  const indet = phase === "starting" || (phase === "finalizing" && pct >= 100);
  const elPhase = box.querySelector("[data-up-phase]");
  const elPct = box.querySelector("[data-up-pct]");
  const elFill = box.querySelector("[data-up-fill]");
  const elBytes = box.querySelector("[data-up-bytes]");
  const elSpeed = box.querySelector("[data-up-speed]");
  if (elPhase) elPhase.textContent = t("rel.phase." + phase);
  if (elPct) elPct.textContent = pct + "%";
  if (elFill) {
    elFill.classList.toggle("indet", indet);
    elFill.style.width = (indet ? 38 : pct) + "%";
  }
  if (elBytes) elBytes.textContent = pr?.total ? `${fmtSize(pr.sent || 0)} / ${fmtSize(pr.total)}` : "";
  if (elSpeed) elSpeed.textContent = phase === "uploading" ? fmtSpeed(pr?.bps) : "";
}

window.__TAURI__?.event?.listen("release-progress", (e) => {
  const pr = e?.payload;
  if (!pr?.store || !state.rel || pr.client_id !== state.clients.current ||
      pr.app_id !== state.rel.app || !state.rel.busy[pr.store]) return;
  state.rel.prog ||= {};
  state.rel.prog[pr.store] = pr;
  updateUploadDom(pr.store, pr);
});

function releaseCredGroup(store) {
  if (store === "huawei_android" || store === "huawei_harmony" || store === "appgallery_global") return "huawei";
  if (store === "app_store" || store === "mac_app_store") return "apple";
  return store;
}

function previousReceipt(entries, app, store, pkg, r) {
  if (!pkg?.sha256) return;
  const account = accountFor(app, setForStore(store)) || "default";
  const track = store === "google_play" ? r.googleTrack : "";
  return entries.find(e => e.store === store && e.file_sha256 === pkg.sha256 &&
    (e.app_id ? e.app_id === app.id : e.package === pkg.package && e.app === app.name) &&
    (e.account_id || "default") === account && (e.track || (store === "google_play" ? "production" : "")) === track &&
    (e.ok || e.needs_check || e.failed_step === "in_progress"));
}
function releaseSummary(app, store, pkg, p) {
  const id = p?.account_id || accountFor(app,setForStore(store)) || "default";
  const label = state.accounts.find(a=>a.id===id && a.set===setForStore(store))?.label;
  const target = [clientName(currentClient()),app.name, label ? `${label} (${id})` : id, app.store_ids?.[store],pkg?.package,p?.track].filter(Boolean);
  if (p?.notes_locale && releaseHasLanguage(store)) target.push(t("rel.notes")+" "+p.notes_locale);
  if (p?.media_locale && p.media_diff?.has_local && state.rel.syncMedia) target.push(t("media.lang")+" "+p.media_locale);
  return target.join(" · ");
}
function renderPublishPlans(app, pkgs, sel) {
  const r = ensureRelState(app);
  r.openMap ||= {};
  const can = sel.filter((s) => canRelease(s));
  const cannot = sel.filter((s) => !canRelease(s));
  const sname = (id) => storeName(findStore(id)) || id;
  const isInReview = (s) => !!(r.plans[s]?.checks || []).some((c) => c.code === "in_review");
  const isAlreadyHandledStore = (s) => {
    const p = r.plans[s];
    const o = r.out[s];
    if (!p || o || r.busy[s]) return false;
    const sameVer =
      p.live_version_code != null &&
      p.package?.version_code != null &&
      Number(p.live_version_code) === Number(p.package.version_code);
    if (!sameVer || !["live", "in_review"].includes(p.remote_status)) return false;
    const errs = (p.checks || []).filter((c) => c.severity === "error");
    return errs.length > 0 && errs.every((c) => c.code === "version_not_higher" || c.code === "samsung_in_review_locked");
  };
  const readyStores = can.filter((s) => pkgFor(s, pkgs) && r.plans[s]?.confirm && !isInReview(s) && !r.out[s] && !r.stale);
  const blockedCount = can.filter((s) => {
    const pkg = pkgFor(s, pkgs);
    const p = r.plans[s];
    const o = r.out[s];
    if (o) return !o.ok;
    if (!pkg) return true;
    if (isAlreadyHandledStore(s)) return false;
    return p && !p.confirm;
  }).length;
  const sentCount = can.filter((s) => r.out[s]?.ok).length;
  const anyBusy = Object.values(r.busy).some(Boolean);
  const totalTrackable = can.filter((s) => pkgFor(s, pkgs) && (r.plans[s]?.confirm || r.out[s])).length;
  const pipePct = totalTrackable > 0 ? Math.round((sentCount * 100) / totalTrackable) : 0;

  const items = can
    .map((store) => {
      const pkg = pkgFor(store, pkgs);
      const p = r.plans[store];
      const o = r.out[store];
      const isUploading = !!r.busy[store] && !!p;
      const isPreviewing = !!r.busy[store] && !p;
      const isDone = !!(o && o.ok);
      const isFailed = !!(o && !o.ok);
      const isAlreadyHandled = isAlreadyHandledStore(store);
      const warns = p ? p.checks.filter((c) => c.severity === "warning") : [];
      const errs = p ? p.checks.filter((c) => c.severity === "error") : [];
      const hasInReview = warns.some((c) => c.code === "in_review") || errs.some((c) => c.code === "samsung_in_review_locked");
      const isAlreadyInReview = isAlreadyHandled && p.remote_status === "in_review";
      const isAlreadyLive = isAlreadyHandled && p.remote_status === "live";
      const isBlocked = !isAlreadyHandled && (!pkg || (p && !p.confirm));
      const isReady = !!(p?.confirm && !r.stale && !o && !isUploading);

      // Pipeline auto-collapse logic:
      // - Uploading: always open (hero spotlight)
      // - Already submitted / live with the exact same version: auto-collapsed to 1 calm row
      // - Failed / Blocked: open by default so user sees reason immediately
      // - Done (submitted): auto-collapsed to 1-line green row (user can click to expand)
      // - Ready / Queued: compact 1-line row (user can click to expand details/warnings/API calls)
      const manual = r.openMap[store];
      const isOpen = isUploading
        ? true
        : manual !== undefined
        ? !!manual
        : isAlreadyHandled
        ? false
        : (isFailed || isBlocked || hasInReview);

      const cls = isUploading
        ? "is-uploading"
        : isDone || isAlreadyHandled
        ? "is-done"
        : isFailed || isBlocked
        ? "is-blocked"
        : hasInReview
        ? "is-warn"
        : "";

      const liveV = p ? `${p.live_version || "—"}${p.live_version_code != null ? ` (${p.live_version_code})` : ""}` : "";
      const newV = p ? `${p.package?.version_name || "—"}${p.package?.build_version || p.package?.version_code != null ? ` (${p.package.build_version || p.package.version_code})` : ""}` : "";
      const verPill = p
        ? isAlreadyHandled
          ? `<span class="pub-pipe-ver"><b>${esc(newV)}</b></span>`
          : `<span class="pub-pipe-ver">${esc(liveV)} <span class="pub-ver-arrow">→</span> <b>${esc(newV)}</b></span>`
        : "";

      let statusTag = "";
      if (isUploading) statusTag = `<span class="tag s-review">${esc(t("rel.sending"))}</span>`;
      else if (isPreviewing) statusTag = `<span class="row small muted"><span class="spin"></span>${esc(t("rel.previewing"))}</span>`;
      else if (isDone) statusTag = `<span class="tag s-live">✓ ${esc(t("pub.statusSent"))}</span>`;
      else if (isAlreadyInReview) statusTag = `<span class="tag s-review">✓ ${esc(t("pub.statusAlreadyInReview"))}</span>`;
      else if (isAlreadyLive) statusTag = `<span class="tag s-live">✓ ${esc(t("pub.statusAlreadyLive"))}</span>`;
      else if (o?.needs_check || o?.failed_step === "in_progress") statusTag = `<span class="tag s-pending">${esc(t("rel.verify"))}</span>`;
      else if (isFailed) statusTag = `<span class="tag s-rejected">${esc(t("pub.statusFailed"))}</span>`;
      else if (!pkg) statusTag = `<span class="tag s-rejected">${esc(t("pub.unmatched"))}</span>`;
      else if (isBlocked) statusTag = `<span class="tag s-rejected">${esc(t("pub.statusBlocked"))}</span>`;
      else if (hasInReview) statusTag = `<span class="tag s-pending">${esc(t("pub.statusInReview"))}</span>`;
      else if (p) statusTag = `<span class="tag s-live">${esc(t("pub.statusReady"))}</span>`;

      const grp = releaseCredGroup(store);
      const sameGroupBusy = Object.keys(r.busy).some((k) => r.busy[k] && releaseCredGroup(k) === grp);
      const inlineRight = isDone
        ? `${o.reference ? `<span class="pub-pipe-ref" title="${esc(o.reference)}">${esc(o.reference)}</span><button type="button" class="btn sm" data-copy-ref="${esc(o.reference)}">${esc(t("pub.copyRef"))}</button>` : ""}${statusTag}`
        : isReady
        ? `${warns.length ? `<span class="warnc small" title="${esc(warns.map((w) => localizeCheck(w, store)).join("\n"))}">! ${warns.length}</span>` : ""}${statusTag}<button type="button" class="btn ${hasInReview ? "" : "primary"} sm" data-go-store="${esc(store)}" ${sameGroupBusy ? "disabled" : ""}>${esc(hasInReview ? t("pub.forceSend") : t("rel.send", { store: sname(store) }))}</button>`
        : statusTag;

      let bodyHtml = "";
      if (isOpen) {
        if (isUploading) {
          bodyHtml = `${pkg ? `<div class="muted small mono">${esc(pkg.file_name)}</div>` : ""}${renderUploadBox(store, r.prog?.[store])}`;
        } else if (o) {
          const stepPills = `<div class="pub-done-steps">${o.done.map((d) => `<span class="pub-done-step">✓ ${esc(stepName(d))}</span>`).join("")}${o.failed_step ? `<span class="pub-done-step bad">✗ ${esc(stepName(o.failed_step))}</span>` : ""}</div>`;
          const failDetail =
            o.error?.code === "not_in_service"
              ? `<div class="bad small wrap">${esc(t("rel.samsungFirst"))} <a href="#" data-open-url="https://seller.samsungapps.com">${esc(t("rel.samsungPortal"))} ↗</a></div>`
              : o.failed_step && o.error?.detail
                ? `<div class="bad small">${esc(o.error.detail)}</div>`
                : "";
          const receiptBox = o.ok
            ? `<div class="pub-receipt"><div style="min-width:0;display:flex;align-items:center;gap:6px;flex:1"><span style="flex:none">${esc(t("pub.receiptLabel"))}</span><span class="pub-receipt-id" title="${esc(o.reference || "—")}">${esc(o.reference || "—")}</span></div>${o.reference ? `<button type="button" class="btn sm" data-copy-ref="${esc(o.reference)}">${esc(t("pub.copyRef"))}</button>` : ""}</div>`
            : `<div class="alert warn small">${esc(t("rel.failed"))}</div>`;
          const consoleUrl = state.credSets.find(c=>c.id===setForStore(store))?.console_url;
          const verify = !o.ok && consoleUrl ? `<button class="btn sm" data-open-url="${esc(consoleUrl)}">${esc(t("cr.openConsole"))} ↗</button>` : "";
          const repeat = o.fromHistory && p?.confirm && !r.stale ? `<button type="button" class="btn sm" data-go-store="${esc(store)}">${esc(t("pub.forceSend"))}</button>` : "";
          bodyHtml = `${stepPills}${failDetail}${receiptBox}${verify} ${repeat}`;
        } else if (!pkg) {
          bodyHtml = `<div class="muted small">${esc(t("rel.noPkg"))}</div>`;
        } else if (p && isAlreadyHandled) {
          bodyHtml = `
            <div class="muted small mono">${esc(pkg.file_name)}</div>
            <div class="ok small">✓ ${esc(t(isAlreadyInReview ? "pub.alreadyInReviewDesc" : "pub.alreadyLiveDesc", { ver: newV }))}</div>`;
        } else if (p) {
          const calls = p.calls
            .map(
              (c) => `<tr><td>${esc(stepName(c.step))}</td><td class="mono">${esc(c.method)}</td>
              <td class="mono small wrap">${esc(c.endpoint)}${c.file ? `<div>📦 ${esc(c.file[0])} · ${esc(fmtSize(c.file[1]))}</div>` : ""}
              ${c.params.map(([k, v]) => `<div><span class="muted">${esc(k)}</span> = ${esc(v)}</div>`).join("")}</td></tr>`,
            )
            .join("");
          bodyHtml = `
            <div class="muted small mono">${esc(pkg.file_name)}</div>
            ${p.media_diff?.changed ? `<div class="warnc small">↻ ${esc(t("rel.mediaChanged"))}</div>` : p.media_diff?.has_local ? `<div class="ok small">✓ ${esc(t("rel.mediaSynced"))}</div>` : ""}
            ${errs.map((c) => (c.code === "samsung_not_in_service" ? `<div class="bad small wrap">✗ ${esc(t("rel.samsungFirst"))} <a href="#" data-open-url="https://seller.samsungapps.com">${esc(t("rel.samsungPortal"))} ↗</a></div>` : c.code === "account_missing" ? `<div class="bad small">✗ ${esc(t("rel.noAccount"))} ${credLink(store, app, t("dash.setupCreds"))}</div>` : `<div class="bad small">✗ ${esc(localizeCheck(c, store))}</div>`)).join("")}
            ${hasInReview ? `<div class="warnc small">⏸ ${esc(t("pub.inReviewNote"))}</div>` : ""}
            ${warns.map((c) => `<div class="warnc small">! ${esc(localizeCheck(c, store))}</div>`).join("")}
            ${calls ? `<details><summary class="small muted">${esc(t("rel.calls", { n: p.calls.length }))}</summary>
              <table class="small rel-calls"><tbody>${calls}</tbody></table></details>` : ""}`;
        }
      }

      return `<article class="pub-pipe-item ${cls} ${isOpen ? "is-open" : ""}">
        <div class="pub-pipe-row" ${isUploading ? "" : `data-pipe-toggle="${esc(store)}"`}>
          <div class="pub-pipe-left">
            ${storeBadge(store, "sm")}
            <span class="pub-pipe-name">${esc(sname(store))}</span>
            ${verPill}
          </div>
          <div class="pub-pipe-right">
            ${inlineRight}
            ${isUploading ? "" : `<span class="pub-pipe-chev">▾</span>`}
          </div>
        </div>
        ${pkg && p ? `<div class="small wrap muted" style="padding:0 14px 8px">${esc(releaseSummary(app,store,pkg,p))}
          <div class="mono wrap">${esc(pkg.file_name)} · SHA-256 ${esc(p.package?.sha256 || pkg.sha256 || "—")}</div></div>` : ""}
        ${bodyHtml ? `<div class="pub-pipe-body">${bodyHtml}</div>` : ""}
      </article>`;
    })
    .join("");

  return `<div class="stack" id="rel-card">
    <div class="notice small wrap">${esc(scheduleSummary(r))} · ${esc(t("rel.notes"))} · ${esc(r.notes || "—")}</div>
    <div class="pub-plan-toolbar">
      <div style="flex:1;min-width:200px">
        <div class="row" style="gap:10px;flex-wrap:wrap">
          <strong>${esc(sentCount > 0 ? t("pub.sentStat", { sent: sentCount, ready: readyStores.length }) : t("pub.readyStat", { ready: readyStores.length, blocked: blockedCount }))}</strong>
          ${sentCount === 0 && !anyBusy ? `<span class="muted small">${esc(t("rel.previewHint"))}</span>` : ""}
        </div>
        ${sentCount > 0 || anyBusy ? `<div class="pub-pipe-progbar"><div class="pub-pipe-progfill" style="width:${pipePct}%"></div></div>` : ""}
      </div>
      <div class="row" style="gap:8px">
        <button class="btn sm" id="rel-preview" ${pkgs.length && !anyBusy ? "" : "disabled"}>${esc(t("rel.repreview"))}</button>
        ${readyStores.length > 0 ? `<button class="btn primary sm" id="rel-send-all" ${anyBusy ? "disabled" : ""}>${esc(t("rel.sendAll", { n: readyStores.length }))}</button>` : ""}
      </div>
    </div>
    ${r.stale ? `<div class="notice small">${esc(t("rel.stale"))}</div>` : ""}
    ${can.length ? `<div class="pub-pipe">${items}</div>` : `<div class="card muted">${esc(t("rel.none"))}</div>`}
    ${cannot.length ? `<div class="muted small">${esc(t("rel.notHere", { list: cannot.map(sname).join(zh() ? "、" : ", ") }))}</div>` : ""}
  </div>`;
}

function wireSubmit() {
  $("#release-history")?.addEventListener("toggle", async e => {
    const box=e.currentTarget;
    if (!box.open) return;
    const body=box.querySelector("div");
    try {
      const entries=await invoke("release_history");
      body.innerHTML=entries.map(x=>`<div class="row small"><time>${esc(new Date(x.at*1000).toLocaleString(state.lang))}</time>
        <b>${esc(x.app)}</b> ${esc(x.store)} · ${esc(x.account_id || "—")} ${esc(x.track)} · ${esc(x.version_name || "—")} (${esc(x.build_version || x.version_code || "-")})
        <span class="${x.ok?"":"bad"}">${x.ok?"✓":x.needs_check || x.failed_step==="in_progress"?esc(t("privacy.unfinished")):"✗ "+esc(x.failed_step || "-")}</span>
        <code>${esc(x.file_sha256.slice(0,12))}</code> ${esc((x.done || []).map(stepName).join(" → "))} ${esc(x.reference || "")}</div>`).join("") || "—";
    } catch(err) { body.textContent=errText(err); }
  });
  const app = currentApp();
  const r = app ? ensureRelState(app) : null;
  if (!app || !r) return;
  const epoch = clientEpoch;
  const active = () => epoch === clientEpoch && state.rel === r && currentApp()?.id === app.id;
  const keep = () => {
    if ($("#rel-notes")) r.notes = $("#rel-notes").value;
    const previous = [r.at,r.zone].join("/");
    for (const [id,key] of Object.entries({"rel-at":"at","rel-zone":"zone","rel-fold":"fold","rel-track":"googleTrack","rel-language":"notesLocale","rel-media-language":"mediaLocale"})) {
      const el = $("#"+id);
      if (el) r[key]=el.value;
    }
    if ([r.at,r.zone].join("/") !== previous) r.fold="";
    if ($("#rel-privacy-url")) r.privacyUrl = $("#rel-privacy-url").value;
    if ($("#rel-sync-media")) r.syncMedia = $("#rel-sync-media").checked;
    if (!r.reviewInfo) r.reviewInfo = { login_type: "password", account: "", password: "", access_code: "", notes: "" };
    if ($("#rel-rev-type")) r.reviewInfo.login_type = $("#rel-rev-type").value;
    if ($("#rel-rev-account")) r.reviewInfo.account = $("#rel-rev-account").value;
    if ($("#rel-rev-password")) r.reviewInfo.password = $("#rel-rev-password").value;
    if ($("#rel-rev-code")) r.reviewInfo.access_code = $("#rel-rev-code").value;
    if ($("#rel-rev-notes")) r.reviewInfo.notes = $("#rel-rev-notes").value;
  };
  const persistDefaults = () => {
    if (!app.id) return;
    if ((r.notes || "").trim()) app.last_release_notes = r.notes.trim();
    if ((r.privacyUrl || "").trim()) app.privacy_url = r.privacyUrl.trim();
    invoke("save_app", { app: { ...app } }).then((lib) => {
      if (lib && lib.apps) state.lib = lib;
    }).catch(() => {});
  };
  $("#rel-rev-type")?.addEventListener("change", () => {
    keep();
    r.reviewEdited = true;
    if (Object.keys(r.plans).length) r.stale = true;
    render();
  });
  ["#rel-notes", "#rel-at", "#rel-zone", "#rel-fold", "#rel-track", "#rel-language", "#rel-media-language", "#rel-privacy-url", "#rel-sync-media", "#rel-rev-account", "#rel-rev-password", "#rel-rev-code", "#rel-rev-notes"].forEach((id) =>
    $(id)?.addEventListener("change", () => {
      keep();
      if (id.startsWith("#rel-rev-")) r.reviewEdited = true;
      if (id === "#rel-notes" || id === "#rel-privacy-url") persistDefaults();
      if (["#rel-at","#rel-zone","#rel-fold","#rel-track","#rel-language","#rel-media-language"].includes(id)) {
        r.stale = true;
        return render();
      }
      if (Object.keys(r.plans).length && !r.stale) {
        r.stale = true;
        render();
      }
    }),
  );
  const pkgs = state.pkgs.list.filter((p) => p.info).map((p) => p.info);
  const runPreview = async () => {
    if (!active() || Object.values(r.busy).some(Boolean)) return;
    keep();
    try { scheduleInstant(r); } catch (e) { toast(e.message); return; }
    if (r.at && [...state.selected.set].some(id=>!findStore(id)?.publishing?.scheduled)) {
      return toast(t("privacy.schedule"));
    }
    r.step = 3;
    r.stale = false;
    r.plans = {};
    const stores = [...state.selected.set].filter((s) => canRelease(s) && pkgFor(s, pkgs));
    stores.forEach((s) => (r.busy[s] = true));
    let history;
    try { history = await invoke("release_history"); }
    catch (err) { r.busy = {}; r.stale = true; toast(errText(err)); return render(); }
    if (!active()) return;
    const prior = {};
    for (const store of stores) {
      const receipt = previousReceipt(history,app,store,pkgFor(store,pkgs),r);
      if (receipt) prior[store] = {...receipt, fromHistory:true};
    }
    r.out = prior;
    await render();
    await Promise.all(
      stores.map(async (s) => {
        try {
          if (!active()) return;
          r.plans[s] = await invoke("release_plan", { args: relArgs(app, s, pkgFor(s, pkgs)) });
        } catch (err) {
          toast(errText(err));
        }
        r.busy[s] = false;
      }),
    );
    await render();
  };
  $("#rel-preview")?.addEventListener("click", runPreview);

  document.querySelectorAll("[data-pub-step]").forEach((b) =>
    b.addEventListener("click", () => {
      keep();
      const target = Number(b.dataset.pubStep);
      if (target >= 1 && target <= 3) {
        r.step = target;
        render();
      }
    }),
  );
  document.querySelectorAll("[data-pub-next]").forEach((b) =>
    b.addEventListener("click", () => {
      keep();
      const target = Number(b.dataset.pubNext);
      if (target === 2) {
        r.step = 2;
        render();
      } else if (target === 3) {
        runPreview();
      }
    }),
  );

  const sendOne = async (store, single = false) => {
    if (!active()) return;
    const p = r.plans[store];
    const pkg = pkgFor(store, pkgs);
    if (!p?.confirm || !pkg || r.stale || r.busy[store] || (r.out[store] && !(single && r.out[store].fromHistory)) ||
        !state.selected?.set.has(store)) return;
    keep();
    r.prog ||= {};
    r.prog[store] = { store, phase: "starting", sent: 0, total: pkg.size || 0, pct: 0, bps: 0 };
    r.busy[store] = true;
    await render();
    try {
      if (!active() || r.stale || r.plans[store] !== p || !state.selected?.set.has(store) || (!single && r.out[store])) {
        r.busy[store] = false;
        delete r.prog[store];
        return;
      }
      r.out[store] = await invoke("release_execute", { args: relArgs(app, store, pkg), confirm: p.confirm, allowRepeat: false });
    } catch (err) {
      const msg = errText(err);
      const m = /was already sent to [^\s]+ (\d+) minutes ago/i.exec(msg);
      if (m && active() && single) {
        const sname = storeName(findStore(store)) || store;
        if (await askYes(t("rel.confirmRepeat", { store: sname, min: m[1] })) &&
            active() && !r.stale && r.plans[store] === p && state.selected?.set.has(store)) {
          try {
            r.out[store] = await invoke("release_execute", { args: relArgs(app, store, pkg), confirm: p.confirm, allowRepeat: true });
          } catch (err2) {
            toast(errText(err2));
          }
        }
      } else {
        toast(msg);
      }
    }
    const out = r.out[store];
    if (out && !out.ok) out.needs_check = out.needs_check || out.done?.some(k=>["edit","upload","bind","draft","submit","sync_media"].includes(k)) ||
        ["upload","submit","bind","wait","journal","sync_media","notes","track","draft","review_info","compliance"].includes(out.failed_step);
    r.busy[store] = false;
    delete r.prog[store];
    r.openMap ||= {};
    r.openMap[store] = r.out[store]?.ok ? false : true;
    await render();
  };
  document.querySelectorAll("[data-go-store]").forEach((b) =>
    b.addEventListener("click", async () => {
      const store = b.dataset.goStore;
      const name = storeName(findStore(store)) || store;
      if (!(await askYes(t("rel.confirmOne", { store: name })))) return;
      await sendOne(store,true);
      if (active()) refreshStatus(app, [store]);
    }),
  );
  document.querySelectorAll("[data-pipe-toggle]").forEach((row) =>
    row.addEventListener("click", (ev) => {
      if (ev.target.closest("button, a")) return;
      const store = row.dataset.pipeToggle;
      r.openMap ||= {};
      const item = row.closest(".pub-pipe-item");
      r.openMap[store] = !item?.classList.contains("is-open");
      render();
    }),
  );
  document.querySelectorAll("[data-copy-ref]").forEach((b) =>
    b.addEventListener("click", async (ev) => {
      ev.stopPropagation();
      try {
        await navigator.clipboard.writeText(b.dataset.copyRef);
        toast(t("pub.refCopied"));
      } catch {}
    }),
  );
  $("#rel-send-all")?.addEventListener("click", async () => {
    const targets = [...state.selected.set].filter((s) => canRelease(s) && pkgFor(s, pkgs) && r.plans[s]?.confirm && !(r.plans[s]?.checks || []).some((c) => c.code === "in_review") && !r.out[s] && !r.stale && !r.busy[s]);
    if (!targets.length || r.sendingBatch) return;
    const planned = r.plans;
    const names = targets.map((s) => storeName(findStore(s)) || s).join(zh() ? "、" : ", ");
    if (!(await askYes(t("rel.confirmAll", { n: targets.length, stores: names })))) return;
    if (r.sendingBatch || !active() || r.stale || planned !== r.plans) return;
    r.sendingBatch=true;
    const grouped = new Map();
    for (const store of targets) {
      const g = releaseCredGroup(store);
      if (!grouped.has(g)) grouped.set(g, []);
      grouped.get(g).push(store);
    }
    const lanes = [...grouped.values()];
    const concurrency = Math.min(4, lanes.length);
    let nextLane = 0;
    const worker = async () => {
      while (nextLane < lanes.length) {
        const lane = lanes[nextLane++];
        for (const store of lane) {
          if (!active() || r.stale || planned !== r.plans || r.out[store]) continue;
          await sendOne(store);
        }
      }
    };
    try { await Promise.all(Array.from({ length: concurrency }, worker)); }
    finally { r.sendingBatch = false; }
    if (active()) refreshStatus(app, targets);
  });
}

// For credential sets with more than one account: which one this app uses.
function accountPickers(e) {
  const sets = [...new Set(state.accounts.map((a) => a.set))];
  if (!sets.length) return "";
  const rows = sets
    .map((set) => {
      const s = state.credSets.find((x) => x.id === set);
      const cur = (e.accounts || {})[set] || "default";
      const opts = [{ id: "default", label: t("acc.first") }, ...state.accounts.filter((a) => a.set === set)]
        .map((a) => `<option value="${esc(a.id)}" ${a.id === cur ? "selected" : ""}>${esc(a.label || t("acc.unnamed"))}</option>`)
        .join("");
      return `<label class="field"><span>${esc(s ? setName(s) : set)}</span><select name="acc_${esc(set)}">${opts}</select></label>`;
    })
    .join("");
  return `<div class="stack" style="gap:8px"><div class="field-legend">${esc(t("acc.bind"))}</div><div class="grid3">${rows}</div></div>`;
}

// Accounts come first: with none saved, adding an app starts by adding
// one; otherwise it starts by pulling apps from the connected stores.
async function startAdd() {
  state.appEdit = null;
  await loadCreds();
  state.addFlow = connectedStores().length ? newPull() : { step: "needAccounts" };
  if (location.hash !== "#apps") location.hash = "#apps";
  else render();
}

const newPull = () => ({ step: "pull", found: [], picked: new Set(), misses: [], busy: new Set(), pkg: "", sid: "", auto: true });

function startManual() {
  state.addFlow = null;
  state.appEdit = blankApp();
  if (location.hash !== "#apps") location.hash = "#apps";
  render().then(() => $("#app-form input[name=name]")?.focus());
}

function goAccounts(panel) {
  state.panel = panel || null;
  if (location.hash !== "#stores") location.hash = "#stores";
  else render();
}

// The three steps of setting up a client: client, store accounts, apps.
function inspectionResult(row) {
  const i = row.info;
  if (!i) return "blocked";
  if (!i.package || i.kind === "hap" || i.warnings.some(w=>/^(unsigned:|not code-signed|provisioning profile expired)/i.test(w))) return "blocked";
  if (i.warnings.length) return "warning";
  if (!i.cert_sha256) return "unknown";
  return "parsed";
}
// Explicit allowlist for the copyable diagnostic report. Never include the raw error,
// file name, path, app or client identifiers, profile, fingerprint or package hash.
function inspectionReport(rows) {
  return JSON.stringify(rows.map(row => ({
    result: inspectionResult(row),
    format: row.info?.kind || null,
    bytes: row.info?.size || 0,
    version_present: !!row.info?.version_name,
    build_present: !!(row.info?.build_version || row.info?.version_code),
    certificate_found: !!row.info?.cert_sha256,
    warnings: row.info?.warnings?.length || 0,
  })), null, 2);
}
function inspectionCard() {
  const rows=state.inspection;
  return `<section id="local-check" class="card stack">
    <h2>${esc(t("inspect.title"))}</h2>
    <div class="muted small">${esc(t("pkg.local"))} ${esc(t("inspect.note"))}</div>
    <div class="row" style="flex-wrap:wrap">
      <button type="button" class="btn primary" id="inspect-pick">${esc(t("pkg.choose"))}</button>
      <button type="button" class="btn" id="inspect-sample">${esc(t("inspect.sample"))}</button>
      ${rows.length ? `<button type="button" class="btn" id="inspect-clear">${esc(t("pkg.dirClear"))}</button>` : ""}
    </div>
    <div class="small muted">APK · AAB · APP · HAP · IPA · PKG · MSIX · MSIXBundle · AppX</div>
    <div role="status" class="stack">${rows.map(row=>{
      const i=row.info;
      const result=inspectionResult(row);
      const msg = {blocked:"pub.statusBlocked",warning:"inspect.warning",unknown:"status.unknown",parsed:"inspect.parsed"}[result];
      const title = i?.file_name || row.path?.split(/[\\/]/).pop() || "—";
      return `<article class="notice wrap"><strong>${esc(title)}</strong> · ${esc(t(msg))}
        ${i ? `<div class="mono wrap">${esc(i.package || "—")} · ${esc(i.version_name || "—")} (${esc(i.build_version || i.version_code || "—")}) · ${esc(fmtSize(i.size))}</div>
        <div class="small mono wrap">SHA-256 · ${esc(i.sha256 || "—")}</div>
        <div class="small wrap">${esc(t("pkg.cert"))} · ${esc(i.cert_sha256 || t("status.unknown"))} ${esc((i.signing || []).join(", "))}</div>
        ${i.warnings.map(w=>`<div class="warnc small">${esc(localizePkgWarn(w))}</div>`).join("")}` :
        `<div class="bad small">${esc(t(row.error==="too_large" ? "inspect.large":"inspect.bad"))}</div>`}</article>`;
    }).join("")}</div>
    ${rows.length ? `<details><summary>${esc(t("inspect.report"))}</summary><pre class="code">${esc(inspectionReport(rows))}</pre>
      <button class="btn sm" id="inspect-copy">${esc(t("set.copy"))}</button></details>` : ""}
  </section>`;
}
async function inspectOnly(paths) {
  const epoch=clientEpoch;
  const owner=state.inspection=[];
  toast(t("pkg.reading"));
  try {
    const result=await invoke("inspect_packages",{paths});
    if (epoch === clientEpoch && state.inspection===owner) {
      state.inspection=result;
      if (location.hash!=="#inspect") location.hash="#inspect";
      else render();
    }
  } catch (e) { if(epoch===clientEpoch) toast(errText(e)); }
}
function wireInspection() {
  $("#inspect-pick")?.addEventListener("click", async ()=>{
    const dlg=window.__TAURI__?.dialog;
    if (!dlg) return toast(t("need.tauri"));
    const epoch=clientEpoch;
    const selected=await dlg.open({multiple:true,filters:[{name:t("pkg.title"),extensions:["apk","aab","app","hap","ipa","pkg","msix","msixbundle","appx"]}]});
    if (selected && epoch===clientEpoch) await inspectOnly([].concat(selected));
  });
  $("#inspect-sample")?.addEventListener("click", ()=>{
    state.inspection=[{info:{kind:"apk", file_name:t("inspect.sample")+" · Example.apk", package:"org.example.demo",version_name:"1.0",version_code:1,size:2048,warnings:["unsigned: no v1, v2 or v3 signature found"]}}];
    render();
  });
  $("#inspect-clear")?.addEventListener("click",()=>{state.inspection=[]; render();});
  $("#inspect-copy")?.addEventListener("click",async ()=>{
    await navigator.clipboard.writeText(inspectionReport(state.inspection)); toast(t("sg.copiedText"));
  });
}

function setupCard() {
  const saved = state.credStatus.filter((c) => c.configured).length + state.accounts.filter((a) => a.configured).length;
  const checks = Object.values(state.credCheck);
  const ok = checks.filter((c) => c === "online" || c === "local_only").length;
  const apps = state.lib.apps.length;
  const step = !saved ? 2 : !apps ? 3 : 4;
  const li = (n, title, sub, body) =>
    `<li class="${n < step ? "done" : n === step ? "now" : ""}"><span class="n">${n < step ? "✓" : n}</span>
      <div class="stack" style="gap:6px;min-width:0"><b>${esc(title)}</b><span class="muted small">${sub}</span>${n === step ? body : ""}</div></li>`;
  return `${inspectionCard()}<div class="row" style="flex-wrap:wrap;margin:12px 0">
    <button class="btn" id="start-local">${esc(t("setup.manual"))}</button>
    <a class="btn" href="#stores">${esc(t("nav.stores"))}</a>
    <a class="btn" href="#backup">${esc(t("nav.backup"))}</a>
    </div><section class="card stack" id="setup"><h2 style="margin:0">${esc(t("setup.title", { client: clientName(currentClient()) }))}</h2>
    <ol class="setup">
      ${li(1, t("setup.s1"), esc(clientName(currentClient())), "")}
      ${li(2, t("setup.s2"), esc(saved ? t("setup.s2done", { n: saved, ok }) : t("setup.s2sub")),
        `<div class="row"><button class="btn primary lg" id="setup-accounts">${esc(t("setup.addAccounts"))}</button>
          <button class="btn" id="setup-config">${esc(t("cfg.button"))}</button></div>`)}
      ${li(3, t("setup.s3"), esc(apps ? t("client.apps", { n: apps }) : t("setup.s3sub")),
        `<div class="row"><button class="btn primary lg" id="setup-pull">${esc(t("setup.pull"))}</button>
          <button class="btn" id="setup-accounts2">${esc(t("setup.moreAccounts"))}</button>
          <a href="#apps" class="link small" id="setup-manual">${esc(t("setup.manual"))}</a></div>`)}
    </ol></section>`;
}

function wireSetup() {
  $("#setup-accounts")?.addEventListener("click", () => goAccounts());
  $("#setup-accounts2")?.addEventListener("click", () => goAccounts());
  $("#setup-config")?.addEventListener("click", () => goAccounts("config"));
  $("#setup-pull")?.addEventListener("click", () => startAdd());
  $("#setup-manual")?.addEventListener("click", (e) => (e.preventDefault(), startManual()));
}

const connectedStores = () =>
  state.stores.filter((s) => {
    const set = Object.keys(SET_STORES).find((k) => SET_STORES[k].includes(s.id));
    return set && state.credStatus.some((c) => c.id === set && c.configured);
  });

const foundKey = (f) => `${f.store}|${f.package}|${f.app_id || ""}`;
const inLibrary = (f) =>
  state.lib.apps.some((a) =>
    f.store === "microsoft" ? f.app_id && (a.store_ids || {}).microsoft === f.app_id : f.package && [a.android_package, a.harmony_bundle, a.ios_bundle_id, a.macos_bundle_id].includes(f.package)
  );

function addFlowCard() {
  const f = state.addFlow;
  if (!f) return "";
  if (f.step === "needAccounts")
    return `<section class="card stack" id="add-flow"><h2 style="margin:0">${esc(t("add.needTitle"))}</h2>
      <p class="muted" style="margin:0">${esc(t("add.needSub"))}</p>
      <div class="row"><button class="btn primary lg" id="add-go-accounts">${esc(t("setup.addAccounts"))}</button>
        <button class="btn" id="add-go-config">${esc(t("cfg.button"))}</button>
        <a href="#apps" class="link small" id="add-manual-link">${esc(t("setup.manual"))}</a>
        <button class="btn" id="add-cancel">${esc(t("cr.cancel"))}</button></div></section>`;
  if (f.step === "choose")
    return `<section class="card stack" id="add-flow"><h2 style="margin:0">${esc(t("add.title"))}</h2>
      <div class="choose2">
        <button class="choice" id="add-manual"><b>${esc(t("add.manual"))}</b><span class="muted small">${esc(t("add.manualSub"))}</span></button>
        <button class="choice" id="add-pull"><b>${esc(t("add.pull"))}</b><span class="muted small">${esc(t("add.pullSub"))}</span></button>
      </div>
      <div class="row"><button class="btn" id="add-cancel">${esc(t("cr.cancel"))}</button></div></section>`;

  const conn = connectedStores();
  if (!conn.length)
    return `<section class="card stack" id="add-flow"><h2 style="margin:0">${esc(t("add.pull"))}</h2>
      <div class="notice">${esc(t("add.noStores"))} <a href="#stores">${esc(t("add.setup"))}</a></div>
      <div class="row"><button class="btn" id="add-back">${esc(t("add.back"))}</button></div></section>`;
  const listable = conn.filter((s) => state.listable.includes(s.id));
  const lookupOnly = conn.filter((s) => !state.listable.includes(s.id));
  const busy = (id) => f.busy.has(id);
  const listBtns = listable
    .map((s) => `<button class="btn sm" data-list-store="${esc(s.id)}" ${busy(s.id) ? "disabled" : ""}>${esc(busy(s.id) ? t("add.finding") : t("add.listBtn", { store: storeName(s) }))}</button>`)
    .join("");
  const rows = f.found
    .map((x) => {
      const st = findStore(x.store);
      const k = foundKey(x);
      const extra = x.state ? `${rowChip({ state: x.state }).label}${x.state.version_name ? " · " + x.state.version_name : ""}` : "";
      return `<tr><td><input type="checkbox" data-pick="${esc(k)}" ${f.picked.has(k) ? "checked" : ""} aria-label="${esc(x.name || x.package)}"></td>
        <td><b>${esc(x.name || "—")}</b>${inLibrary(x) ? ` <span class="tag s-unknown">${esc(t("add.inLib"))}</span>` : ""}</td>
        <td class="mono">${esc(x.package || "—")}</td><td>${esc(st ? storeName(st) : x.store)}</td><td class="muted">${esc(extra)}</td></tr>`;
    })
    .join("");
  const misses = f.misses.length ? `<div class="muted small">${esc(t("add.misses"))} ${f.misses.map((m) => esc(m)).join("、")}</div>` : "";
  return `<section class="card stack" id="add-flow"><h2 style="margin:0">${esc(t("add.pull"))}</h2>
    ${listable.length ? `<div class="stack" style="gap:8px"><b>${esc(t("add.listTitle"))}</b><div class="muted small">${esc(t("add.listSub"))}</div><div class="row">${listBtns}</div></div>` : ""}
    ${
      lookupOnly.length || listable.length
        ? `<form class="stack" id="add-lookup" style="gap:8px"><b>${esc(t("add.lookupTitle"))}</b>
        <div class="muted small">${esc(t("add.lookupSub", { stores: conn.map(storeName).join("、") }))}</div>
        <div class="row" style="align-items:flex-end">
          <label class="field" style="flex:2"><span>${esc(t("add.pkg"))}</span><input type="text" name="pkg" value="${esc(f.pkg)}" placeholder="com.example.app" spellcheck="false" autocomplete="off" required></label>
          ${conn.some((s) => STORE_ID_FIELDS.includes(s.id)) ? `<label class="field" style="flex:1"><span>${esc(t("add.sid"))}</span><input type="text" name="sid" value="${esc(f.sid)}" placeholder="${esc(t("apps.optional"))}" spellcheck="false" autocomplete="off"></label>` : ""}
          <button class="btn" ${f.busy.has("lookup") ? "disabled" : ""}>${esc(f.busy.has("lookup") ? t("add.finding") : t("add.find"))}</button>
        </div></form>`
        : ""
    }
    ${misses}
    ${
      f.found.length
        ? `<div class="tablewrap"><table class="t"><thead><tr><th style="width:32px"></th><th>${esc(t("add.colApp"))}</th><th>${esc(t("add.pkg"))}</th><th>${esc(t("col.store"))}</th><th>${esc(t("col.status"))}</th></tr></thead><tbody>${rows}</tbody></table></div>
        <div class="muted small">${esc(t("add.mergeNote"))}</div>`
        : ""
    }
    <div class="row">
      ${f.found.length ? `<button class="btn primary" id="add-import" ${f.picked.size ? "" : "disabled"}>${esc(t("add.import", { n: f.picked.size }))}</button>
      <button class="btn" id="add-prefill" ${f.picked.size ? "" : "disabled"}>${esc(t("add.prefill"))}</button>` : ""}
      <a href="#apps" class="link small" id="add-manual-link">${esc(t("setup.manual"))}</a>
      <button class="btn" id="add-cancel">${esc(t("cr.cancel"))}</button></div></section>`;
}

// The ticked results as one app for the manual form (first name wins).
function prefillFrom(found) {
  const e = blankApp();
  e.stores = [];
  for (const x of found) {
    if (!e.name && x.name) e.name = x.name;
    if (x.store === "app_store") e.ios_bundle_id = x.package;
    else if (x.store === "mac_app_store") e.macos_bundle_id = x.package;
    else if (x.store === "huawei_harmony") e.harmony_bundle = x.package;
    else if (x.store !== "microsoft" && x.package) e.android_package = x.package;
    if (STORE_ID_FIELDS.includes(x.store) && x.app_id) e.store_ids[x.store] = x.app_id;
    if (!e.stores.includes(x.store)) e.stores.push(x.store);
  }
  e.name = e.name || found[0]?.package || "";
  return e;
}

function wireAddFlow() {
  const f = state.addFlow;
  if (!f) return;
  $("#add-cancel")?.addEventListener("click", () => ((state.addFlow = null), render()));
  $("#add-manual")?.addEventListener("click", () => {
    state.addFlow = null;
    state.appEdit = blankApp();
    render().then(() => $("#app-form input[name=name]")?.focus());
  });
  $("#add-pull")?.addEventListener("click", async () => {
    await loadCreds();
    state.addFlow = newPull();
    render();
  });
  $("#add-back")?.addEventListener("click", () => ((state.addFlow = { step: "choose" }), render()));
  $("#add-manual-link")?.addEventListener("click", (e) => (e.preventDefault(), startManual()));
  $("#add-go-accounts")?.addEventListener("click", () => ((state.addFlow = null), goAccounts()));
  $("#add-go-config")?.addEventListener("click", () => ((state.addFlow = null), goAccounts("config")));
  const addFound = (list) => {
    for (const x of list) {
      const k = foundKey(x);
      if (f.found.some((y) => foundKey(y) === k)) continue;
      f.found.push(x);
      if (!inLibrary(x)) f.picked.add(k);
    }
  };
  document.querySelectorAll("[data-list-store]").forEach((b) =>
    b.addEventListener("click", async () => {
      const id = b.dataset.listStore;
      f.busy.add(id);
      render();
      try {
        const list = await invoke("list_store_apps", { store: id });
        addFound(list);
        if (!list.length) toast(t("add.none"));
      } catch (err) {
        toast(storeName(findStore(id)) + " · " + errText(err));
      }
      f.busy.delete(id);
      render();
    })
  );
  $("#add-lookup")?.addEventListener("submit", async (ev) => {
    ev.preventDefault();
    const d = new FormData(ev.target);
    f.pkg = (d.get("pkg") || "").trim();
    f.sid = (d.get("sid") || "").trim();
    if (!f.pkg) return;
    f.busy.add("lookup");
    f.misses = [];
    render();
    const conn = connectedStores();
    // One read-only query per connected store, all at once.
    const res = await Promise.all(
      conn.map((s) =>
        invoke("lookup_store_app", { store: s.id, package: f.pkg, storeAppId: STORE_ID_FIELDS.includes(s.id) && f.sid ? f.sid : null }).then(
          (st) => ({ s, st }),
          (err) => ({ s, err })
        )
      )
    );
    const hits = [];
    for (const { s, st, err } of res) {
      if (st) hits.push({ store: s.id, package: s.id === "microsoft" ? f.pkg : f.pkg, name: st.app_name || null, app_id: st.app_id || null, state: st });
      else f.misses.push(`${storeName(s)}（${err?.kind === "app_not_found" ? t("live.notFound") : errText(err)}）`);
    }
    addFound(hits);
    if (!hits.length) toast(t("add.none"));
    f.busy.delete("lookup");
    render();
  });
  document.querySelectorAll("[data-pick]").forEach((c) =>
    c.addEventListener("change", () => {
      c.checked ? f.picked.add(c.dataset.pick) : f.picked.delete(c.dataset.pick);
      render();
    })
  );
  // Opening the pull step lists every connected store that can list apps.
  if (f.step === "pull" && f.auto) {
    f.auto = false;
    connectedStores()
      .filter((s) => state.listable.includes(s.id))
      .forEach((s) => document.querySelector(`[data-list-store="${s.id}"]`)?.click());
  }
  const picked = () => f.found.filter((x) => f.picked.has(foundKey(x))).map(({ store, package: pkg, name, app_id }) => ({ store, package: pkg, name, app_id }));
  $("#add-import")?.addEventListener("click", async () => {
    try {
      const before = state.lib.apps.length;
      state.lib = await invoke("import_found_apps", { found: picked() });
      state.addFlow = null;
      renderSidebar();
      toast(t("add.imported", { n: Math.max(state.lib.apps.length - before, 0) }));
      render();
      refreshStatus(currentApp());
    } catch (err) {
      toast(errText(err));
    }
  });
  $("#add-prefill")?.addEventListener("click", () => {
    state.appEdit = prefillFrom(picked());
    state.addFlow = null;
    render().then(() => $("#app-editor")?.scrollIntoView({ behavior: "smooth" }));
  });
}

// The app's short description, kept on this computer per app.
const descKey = () => "shortDesc:" + state.clients.current + ":" + (state.lib.current || "");
const getDesc = () => localStorage.getItem(descKey()) || "";
const setDesc = (v) => localStorage.setItem(descKey(), v);

function noAppCard() {
  return setupCard();
}

// Compare a store's live/pending version against a candidate package.
// Returns "same" | "older" | "newer" | null (only for live/pending stores).
function storeVersionRelation(st, pkg) {
  if (!st || !pkg) return null;
  if (st.status !== "live" && st.status !== "pending") return null;
  if (st.version_code != null && pkg.version_code != null) {
    const a = Number(pkg.version_code);
    const b = Number(st.version_code);
    if (Number.isFinite(a) && Number.isFinite(b)) {
      return a === b ? "same" : a < b ? "older" : "newer";
    }
  }
  const nv = (v) => String(v || "").trim().replace(/^v/i, "");
  if (pkg.build_version && pkg.version_code == null) return null;
  const pv = nv(pkg.version_name);
  const sv = nv(st.version_name);
  if (!pv || !sv) return null;
  if (pv === sv) return "same";
  if (/^\d+(\.\d+)*$/.test(pv) && /^\d+(\.\d+)*$/.test(sv)) {
    const pa = pv.split(".").map(Number);
    const sa = sv.split(".").map(Number);
    const len = Math.max(pa.length, sa.length);
    for (let i = 0; i < len; i++) {
      const d = (pa[i] || 0) - (sa[i] || 0);
      if (d !== 0) return d < 0 ? "older" : "newer";
    }
    return "same";
  }
  return null;
}

function autoSkipStoresByPkg(app, candidatePkgs) {
  if (!app || !candidatePkgs?.length) return;
  const statusMap = Object.fromEntries((state.statusByApp[app.id]?.rows || []).map((row) => [row.store, row.state]));
  if (!state.selected || state.selected.app !== app.id) {
    const initStores = app.stores.filter((id) => canRelease(id) && statusMap[id]?.status !== "in_review");
    state.selected = { app: app.id, set: new Set(initStores), manual: new Set() };
  }
  if (!state.selected.manual) state.selected.manual = new Set();
  const r = state.rel?.app === app.id ? state.rel : null;
  for (const id of app.stores) {
    if (!canRelease(id)) {
      state.selected.set.delete(id);
      continue;
    }
    if (state.selected.manual.has(id)) continue;
    const st = statusMap[id];
    const inReview = st?.status === "in_review" || !!r?.out?.[id]?.ok;
    if (inReview) {
      state.selected.set.delete(id);
      continue;
    }
    const pkg = pkgFor(id, candidatePkgs, app);
    const rel = storeVersionRelation(st, pkg);
    if (rel === "same" || rel === "older") {
      state.selected.set.delete(id);
    } else if (pkg) {
      state.selected.set.add(id);
    }
  }
}

// Install packages: dropped onto the window or picked in a file dialog.
async function addPackages(paths) {
  const fresh = paths.filter((p) => !state.pkgs.list.some((x) => x.path === p));
  if (!fresh.length) return;
  toast(t("pkg.reading"));
  try {
    const app = currentApp();
    const owner = state.pkgs;
    const inspected = await invoke("inspect_packages", { paths: fresh });
    if (state.pkgs !== owner || currentApp()?.id !== app?.id) return;
    state.pkgs.list.push(...inspected);
    if (state.rel && Object.keys(state.rel.plans || {}).length) state.rel.stale = true;
    if (app) autoSkipStoresByPkg(app, state.pkgs.list.filter((p) => p.info).map((p) => p.info));
  } catch (err) {
    toast(errText(err));
  }
  if ((location.hash || "").startsWith("#publish")) render();
}
function syncScannedPkgsToStores(app, { autoSkip = false } = {}) {
  if (!app || state.pkgs.app !== app.id || state.pkgDirScan?.app !== app.id) return;
  const scan = state.pkgDirScan;
  if (scan.busy || scan.error) return;
  const byPath = new Map(scan.items.map(item => [item.path, item]));
  const previous = state.pkgs.list;
  // A re-scan may replace an existing file without renaming it. Refresh even
  // manually chosen files from this directory, but keep unrelated manual picks.
  const manual = previous.filter(p => !p.autoPicked && (!p.fromScan || byPath.has(p.path)))
    .map(p => byPath.has(p.path) ? { ...p, ...byPath.get(p.path) } : p);
  const valid = scan.items.filter(p => p.info && !p.error && !scan.excluded?.has(p.path));
  const manualInfos = manual.filter(p => p.info && !p.error).map(p => p.info);
  const candidates = [...manualInfos, ...valid.map(p => p.info)];
  const windowsIds = new Set(candidates.filter(p => p.platform === "windows").map(p => p.package));
  // Do not silently bind another Windows identity when multiple apps share a directory.
  const choices = store => store === "microsoft" && windowsIds.size > 1 ? manualInfos : candidates;
  if (autoSkip) autoSkipStoresByPkg(app, windowsIds.size > 1
    ? candidates.filter(p => p.platform !== "windows" || manualInfos.includes(p)) : candidates);
  const selected = state.selected?.app === app.id ? state.selected.set : app.stores;
  const next = [...manual];
  const seen = new Set(next.map(p => p.path));
  for (const id of selected) {
    const best = pkgFor(id, choices(id), app);
    if (!best) continue;
    const item = valid.find(p => p.info === best);
    if (item && !seen.has(item.path)) {
      next.push({ ...item, autoPicked: true });
      seen.add(item.path);
    }
  }
  state.pkgs.list = next;
  if (state.rel?.app === app.id && Object.keys(state.rel.plans || {}).length &&
      (previous.length !== next.length || next.some((p, i) =>
        p.path !== previous[i].path || p.info?.sha256 !== previous[i].info?.sha256))) {
    state.rel.stale = true;
  }
}

async function scanAppPackageDir(app, autoPick = false) {
  const dir = app?.package_dir || "";
  const prior = state.pkgDirScan;
  const excluded = prior?.app === app?.id && prior.dir === dir ? prior.excluded : null;
  const scan = { app: app?.id || null, dir, items: [], busy: !!dir, error: null, excluded: excluded || new Set() };
  state.pkgDirScan = scan;
  if ((location.hash || "").startsWith("#publish")) render();
  if (!dir) return;
  const active = () => state.pkgDirScan === scan && currentApp()?.id === scan.app && currentApp()?.package_dir === dir;
  try {
    const items = (await invoke("scan_package_dir", { dir })) || [];
    if (!active()) return;
    scan.items = items;
    scan.busy = false;
    if (state.pkgs.app !== app.id) state.pkgs = { app: app.id, list: [] };
    syncScannedPkgsToStores(app, { autoSkip: autoPick });
  } catch (err) {
    if (!active()) return;
    scan.busy = false;
    scan.error = errText(err);
    if (state.rel?.app === app.id) state.rel.stale = true;
  } finally {
    if (state.pkgDirScan === scan && !active()) {
      state.pkgDirScan = { app: null, dir: "", items: [], busy: false, error: null };
    }
  }
  if ((location.hash || "").startsWith("#publish")) render();
}
window.__TAURI__?.event?.listen("tauri://drag-drop", async (e) => {
  const paths = e.payload?.paths || [];
  if (!paths.length) return;
  if (location.hash.split("/")[0] === "#domains") return domainCenter.drop(paths);
  // Signing files go to the signing vault (and .json too while on that page).
  const onSigning = (location.hash || "").startsWith("#signing");
  const sig = paths.find((p) => /\.(jks|keystore|p12|pfx|mobileprovision|provisionprofile|p7b|p8|cer|crt|der)$/i.test(p) || (onSigning && /\.(json|pem)$/i.test(p)));
  if (sig) {
    try {
      const name = sig.split(/[\\/]/).pop();
      if (!onSigning) {
        location.hash = "#signing";
        await new Promise((r) => setTimeout(r, 150));
      }
      await state.sigTake?.(name, null, sig);
    } catch (err) {
      toast(errText(err));
    }
    return;
  }
  // Image files dropped while on the Listings media tab go straight to local icon/screenshots.
  const onListingsMedia = (location.hash || "").startsWith("#listings") && state.listingsTab !== "copy";
  const imgPaths = paths.filter((p) => /\.(png|jpe?g)$/i.test(p));
  if (onListingsMedia && imgPaths.length && currentApp()) {
    const app = currentApp();
    const mm = ensureMediaState(app);
    try {
      if (mm.pasteTarget === "icon" && imgPaths.length === 1) {
        mm.view = await invoke("media_set_icon", { app: app.id, path: imgPaths[0] });
        toast(t("media.iconUpdated"));
      } else {
        mm.view = await invoke("media_add_screenshots", { app: app.id, paths: imgPaths });
        toast(t("media.shotsAdded"));
      }
      mm.plans = {};
      mm.out = {};
      render();
    } catch (err) {
      toast(errText(err));
    }
    return;
  }
  // A config file goes to the config import; anything else is a package.
  const cfg = paths.find((p) => /\.(json|toml)$/i.test(p));
  if (cfg) {
    try {
      await cfgLoad(await invoke("read_config_file", { path: cfg }));
    } catch (err) {
      toast(errText(err));
    }
    return;
  }
  if (!currentApp() || location.hash === "#inspect") return inspectOnly(paths);
  if (!(location.hash || "").startsWith("#publish")) location.hash = "#publish";
  addPackages(paths);
});

// Paste images directly from clipboard into the active icon/screenshots box (or app editor icon).
document.addEventListener("paste", async (e) => {
  const el = document.activeElement;
  if (el && (el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.tagName === "SELECT" || el.isContentEditable)) return;
  const cd = e.clipboardData;
  if (!cd) return;
  const imgs = [];
  for (const item of cd.items || []) {
    if (item.kind === "file" && item.type.startsWith("image/")) {
      const f = item.getAsFile();
      if (f) imgs.push(f);
    }
  }
  if (!imgs.length) {
    for (const f of cd.files || []) {
      if (f.type.startsWith("image/") || /\.(png|jpe?g|webp)$/i.test(f.name)) imgs.push(f);
    }
  }
  if (!imgs.length) return;
  const hash = location.hash || "#dashboard";
  if (hash.startsWith("#listings") && state.listingsTab !== "copy" && currentApp()) {
    e.preventDefault();
    const mm = ensureMediaState(currentApp());
    await applyMediaImageFiles(mm.pasteTarget || "shots", imgs);
  } else if (hash.startsWith("#apps") && state.appEdit) {
    e.preventDefault();
    try {
      state.appEdit.icon = await iconFromFile(imgs[0]);
      toast(t("media.pastedIcon"));
      render();
    } catch {
      toast(t("apps.iconBad"));
    }
  }
});

// Auto refresh of the current app's status, at the interval chosen in Settings.
setInterval(() => {
  const v = localStorage.getItem("interval") || "15";
  const app = currentApp();
  if (v === "off" || !app || !app.stores.length || state.querying) return;
  if (!state.credStatus.some((c) => c.configured)) return;
  const cached = state.statusByApp[app.id];
  if (cached && Date.now() - cached.at.getTime() < Number(v) * 60000) return;
  refreshStatus(app);
}, 60000);

const PROVIDERS = ["cos", "oss", "s3"];
const blankDest = () => ({ id: "", name: "", provider: "cos", region: "", bucket: "", endpoint: "", prefix: "apprecch-backup/", path_style: false });

function destCard() {
  const rows = state.dests
    .map((d) => {
      const run =
        state.destRun === d.id
          ? `<tr><td colspan="4"><form class="stack" id="dest-run" data-id="${esc(d.id)}" style="max-width:720px">
            <div class="grid2"><label class="field"><span>${esc(t("cr.pass"))}</span><input type="password" name="p1" minlength="8" required autocomplete="new-password"></label>
            <label class="field"><span>${esc(t("cr.pass2"))}</span><input type="password" name="p2" minlength="8" required autocomplete="new-password"></label></div>
            <div class="muted small">${esc(t("bk.runNote"))}</div>
            <div class="row"><button class="btn primary">${esc(t("bk.runDo"))}</button><button type="button" class="btn" data-dest-cancel>${esc(t("cr.cancel"))}</button></div>
          </form></td></tr>`
          : "";
      return `<tr><th scope="row">${esc(d.name)}</th><td>${esc(t("bk.p." + d.provider))}</td>
        <td class="mono small">${esc(d.bucket)}/${esc(d.prefix)}</td>
        <td><div class="row" style="gap:6px">
          <button class="btn sm" data-dest-test="${esc(d.id)}">${esc(t("bk.test"))}</button>
          <button class="btn sm primary" data-dest-run="${esc(d.id)}">${esc(t("bk.run"))}</button>
          <button class="btn sm" data-dest-edit="${esc(d.id)}">${esc(t("cr.edit"))}</button>
          <button class="btn sm" data-dest-del="${esc(d.id)}">${esc(state.destDel === d.id ? t("bk.delSure") : t("cr.delete"))}</button>
        </div></td></tr>${run}`;
    })
    .join("");
  let form = "";
  const e = state.destEdit;
  if (e) {
    const opt = PROVIDERS.map((p) => `<option value="${p}" ${e.provider === p ? "selected" : ""}>${esc(t("bk.p." + p))}</option>`).join("");
    const f = (k, label, extra = "") =>
      `<label class="field"><span>${esc(label)}</span><input type="text" name="${k}" value="${esc(e[k])}" autocomplete="off" spellcheck="false" ${extra}></label>`;
    form = `<form class="stack" id="dest-form" style="max-width:720px">
      <div class="grid2"><label class="field"><span>${esc(t("bk.provider"))}</span><select name="provider">${opt}</select></label>
        ${f("name", t("bk.name"), "required")}</div>
      <div class="grid2">${f("region", t("bk.region"), `required placeholder="${esc(t("bk.regionHint." + e.provider))}"`)}${f("bucket", t("bk.bucket"), "required")}</div>
      <div class="grid2">${f("prefix", t("bk.prefix"))}${f("endpoint", t(e.provider === "s3" ? "bk.endpointS3" : "bk.endpoint"))}</div>
      <label class="check"><input type="checkbox" name="path_style" ${e.path_style ? "checked" : ""}><span>${esc(t("bk.pathStyle"))}</span></label>
      <div class="grid2">
        <label class="field"><span>${esc(t("bk.ak"))}</span><input type="password" name="ak" autocomplete="off" ${e.id ? "" : "required"}></label>
        <label class="field"><span>${esc(t("bk.sk"))}</span><input type="password" name="sk" autocomplete="off" ${e.id ? "" : "required"}></label></div>
      <div class="muted small">${esc(t(e.id ? "bk.keysKeep" : "bk.keysNote"))}</div>
      <div class="row"><button class="btn primary">${esc(t("cr.save"))}</button><button type="button" class="btn" data-dest-cancel>${esc(t("cr.cancel"))}</button></div>
    </form>`;
  }
  return `<section class="card stack" id="dest-card"><div class="row" style="justify-content:space-between"><h2 style="margin:0">${esc(t("bk.title"))}</h2>
      ${e ? "" : `<button class="btn" id="dest-add">${ICON.plus}&nbsp;${esc(t("bk.add"))}</button>`}</div>
    <div class="muted small">${esc(t("bk.sub"))}</div>
    ${state.dests.length ? `<div class="tablewrap"><table class="t"><tbody>${rows}</tbody></table></div>` : e ? "" : `<div class="muted">${esc(t("bk.none"))}</div>`}
    ${form}</section>`;
}

function backupError(err) {
  const why = typeof err === "string" ? err : err?.message;
  const key = { "no credentials saved yet": "bk.empty", "wrong passphrase or damaged file": "bk.wrongPass", "not an AppRecch credentials export": "bk.notBackup" }[why];
  return key ? t(key) : errText(err);
}

// The result stays next to the button that caused it; a toast is gone too soon.
function backupResult(form, text, ok) {
  const box = $(form + " [data-result]");
  if (box) box.innerHTML = text ? `<div class="${ok ? "notice" : "alert warn"} small" role="${ok ? "status" : "alert"}">${esc(text)}</div>` : "";
}

async function backupBusy(form, label, run) {
  const button = form.querySelector("button.primary");
  const idle = button.textContent;
  button.disabled = true;
  button.textContent = label;
  backupResult("#" + form.id, "");
  try {
    await run();
  } catch (err) {
    backupResult("#" + form.id, backupError(err));
  } finally {
    button.disabled = false;
    button.textContent = idle;
  }
}

function wireLocalBackup() {
  const out = $("#bk-export-form"), back = $("#bk-import-form"), picker = $("#bk-import-file");
  out?.addEventListener("submit", async (e) => {
    e.preventDefault();
    const pass = out.elements.p1.value;
    if (pass !== out.elements.p2.value) return backupResult("#bk-export-form", t("cr.passMismatch"));
    if (pass.length < 8) return backupResult("#bk-export-form", t("cr.passShort"));
    await backupBusy(out, t("bk.exporting"), async () => {
      const r = await invoke("export_credentials", { passphrase: pass });
      out.reset();
      backupResult("#bk-export-form", [t("cr.exported", { path: r.path }), ...(r.summary?.warnings || [])].join(" · "), true);
    });
  });
  $("#bk-import-pick")?.addEventListener("click", () => picker.click());
  picker?.addEventListener("change", () => {
    $("#bk-import-name").textContent = picker.files?.[0]?.name || t("bk.noFile");
    backupResult("#bk-import-form", "");
  });
  back?.addEventListener("submit", async (e) => {
    e.preventDefault();
    const file = picker.files?.[0];
    if (!file) return backupResult("#bk-import-form", t("bk.noFile"));
    await backupBusy(back, t("bk.restoring"), async () => {
      const params = { content: await file.text(), passphrase: back.elements.p1.value };
      const client = state.clients.current;
      const preview = await invoke("preview_restore", params);
      if (preview.blocked) return backupResult("#bk-import-form", t("bk.needEmpty"));
      if (!(await askYes(t("privacy.restore", { ...preview, client: clientName(currentClient()) }))) || state.clients.current !== client) return;
      const r = await invoke("import_credentials", params);
      back.reset();
      await switchClient(client);
      const names = [r.sets.join(", "), r.signing?.join(", ")].filter(Boolean).join(" · ") || "✓";
      backupResult("#bk-import-form", [t("cr.imported", { sets: names }), ...(r.warnings || [])].join(" · "), true);
    });
  });
}

function wireDests() {
  const again = () => render();
  $("#dest-add")?.addEventListener("click", () => ((state.destEdit = blankDest()), again()));
  document.querySelectorAll("[data-dest-cancel]").forEach((b) => b.addEventListener("click", () => ((state.destEdit = null), (state.destRun = null), again())));
  document.querySelectorAll("[data-dest-edit]").forEach((b) =>
    b.addEventListener("click", () => ((state.destEdit = structuredClone(state.dests.find((d) => d.id === b.dataset.destEdit))), again()))
  );
  document.querySelectorAll("[data-dest-run]").forEach((b) => b.addEventListener("click", () => ((state.destRun = b.dataset.destRun), again())));
  document.querySelectorAll("[data-dest-del]").forEach((b) =>
    b.addEventListener("click", async () => {
      const id = b.dataset.destDel;
      if (state.destDel !== id) return (state.destDel = id), again();
      state.destDel = null;
      try {
        await invoke("remove_backup_destination", { id });
        toast(t("bk.deleted"));
      } catch (err) {
        toast(errText(err));
      }
      again();
    })
  );
  document.querySelectorAll("[data-dest-test]").forEach((b) =>
    b.addEventListener("click", async () => {
      b.disabled = true;
      b.textContent = t("cr.checking");
      try {
        await invoke("test_backup_destination", { id: b.dataset.destTest });
        toast(t("bk.testOk"));
      } catch (err) {
        toast(t("bk.testFail") + " · " + errText(err));
      }
      again();
    })
  );
  const form = $("#dest-form");
  form?.querySelector("select[name=provider]").addEventListener("change", (ev) => {
    Object.assign(state.destEdit, Object.fromEntries(new FormData(form)), { provider: ev.target.value, path_style: form.path_style.checked });
    again();
  });
  form?.addEventListener("submit", async (ev) => {
    ev.preventDefault();
    const f = new FormData(form);
    const dest = { ...state.destEdit };
    for (const k of ["name", "provider", "region", "bucket", "prefix", "endpoint"]) dest[k] = String(f.get(k) || "").trim();
    dest.path_style = form.path_style.checked;
    try {
      await invoke("save_backup_destination", { dest, accessKeyId: f.get("ak"), secretAccessKey: f.get("sk") });
      form.reset();
      state.destEdit = null;
      toast(t("cr.saved"));
    } catch (err) {
      return toast(errText(err));
    }
    again();
  });
  $("#dest-run")?.addEventListener("submit", async (ev) => {
    ev.preventDefault();
    const f = new FormData(ev.target);
    if (f.get("p1") !== f.get("p2")) return toast(t("cr.passMismatch"));
    if (String(f.get("p1")).length < 8) return toast(t("cr.passShort"));
    const btn = ev.target.querySelector("button.primary");
    btn.disabled = true;
    btn.textContent = t("bk.running");
    try {
      const r = await invoke("backup_to_destination", { id: ev.target.dataset.id, passphrase: f.get("p1") });
      ev.target.reset();
      state.destRun = null;
      await render();
      $("#dest-card")?.insertAdjacentHTML("beforeend", `<div class="notice" role="status">${esc(t("bk.done", { key: r.uploaded.key, sets: r.summary.sets.join(", ") }))}</div>`);
    } catch (err) {
      btn.disabled = false;
      btn.textContent = t("bk.runDo");
      toast(errText(err));
    }
  });
}

// The local acknowledgement is specific to the exact bundled text. Reading the
// terms never implies acceptance and a changed agreement must be accepted anew.
function wireLicense(text) {
  const button = $("#license-accept");
  if (!button || !text) return;
  const accepted = () => {
    button.textContent = t("set.licenseAccepted");
    button.disabled = true;
  };
  if (localStorage.getItem("acceptedLicense") === text) return accepted();
  button.addEventListener("click", () => {
    localStorage.setItem("acceptedLicense", text);
    accepted();
  });
}

// ---------- store rule changes ----------
// Dated store rules that affect this client's apps. Reminders only: they never
// block a release, because only the developer knows what was declared.
async function loadPolicies() {
  try {
    const view = await invoke("list_policies");
    state.policies = Array.isArray(view?.rows) ? view : null;
  } catch (e) {
    state.policies = { error: errText(e) };
  }
}

const POLICY_SOON = 45;
function policyRows(app, stores) {
  return (state.policies?.rows || []).filter((r) => (!r.app || r.app === app.id) && r.stores.some((s) => stores.includes(s)));
}
function openPolicies(rows) {
  return rows.filter((r) => !r.mark && r.days <= POLICY_SOON);
}

function policyCard(app, stores) {
  if (state.policies?.error) return `<div class="alert warn small">${esc(t("pol.title"))} · ${esc(state.policies.error)}</div>`;
  const rows = policyRows(app, stores);
  if (!rows.length) return "";
  const lang = zh() ? "zh" : "en";
  const when = (r) => {
    const late = r.days < 0;
    const label = late ? t(r.kind === "by" ? "pol.past" : "pol.active") : r.month_only ? r.date.slice(0, 7) : r.days === 0 ? t("pol.today") : t("pol.days", { n: r.days });
    return `<span class="tag ${r.days <= 7 ? "s-rejected" : r.days <= 30 ? "s-pending" : "s-unknown"}">${esc(label)}</span>`;
  };
  const row = (r) => `<details class="pol-row">
      <summary class="row" style="gap:8px">${r.stores.filter((s) => stores.includes(s)).map((s) => storeBadge(s, "sm")).join("")}<b>${esc(r["title_" + lang])}</b>${when(r)}
        ${r.month_only ? "" : `<span class="muted small">${esc(r.date)}</span>`}
        ${r.scope === "account" ? `<span class="muted small">${esc(t("pol.account"))}</span>` : ""}
        ${r.mark ? `<span class="tag s-live">${esc(t(r.mark === "done" ? "pol.done" : "pol.na"))}</span>` : ""}</summary>
      <div class="muted small">${esc(r["applies_" + lang])}</div>
      <div class="small">${esc(r["action_" + lang])}</div>
      <div class="row" style="gap:6px"><a href="#" class="small" data-open-url="${esc(r.source)}">${esc(t("pol.source"))}</a>
        ${r.mark
          ? `<button type="button" class="btn sm" data-pol="${esc(r.key)}" data-mark="">${esc(t("pol.undo"))}</button>`
          : `<button type="button" class="btn sm" data-pol="${esc(r.key)}" data-mark="done">${esc(t("pol.done"))}</button>
        <button type="button" class="btn sm" data-pol="${esc(r.key)}" data-mark="not_applicable">${esc(t("pol.na"))}</button>`}</div>
    </details>`;
  const open = openPolicies(rows);
  const rest = rows.filter((r) => !open.includes(r));
  return `<section class="card stack" id="policy-card">
    <div class="row" style="justify-content:space-between;gap:8px"><h2 style="margin:0">${esc(t("pol.title"))}</h2>
      <label class="chk small"><input type="checkbox" id="pol-notify" ${state.policies.notify ? "checked" : ""}>${esc(t("pol.notify"))}</label></div>
    <div class="muted small">${esc(t("pol.sub"))}</div>
    ${open.map(row).join("")}
    ${rest.length ? `<details id="pol-rest" ${state.policyOpen ? "open" : ""}><summary class="small muted">${esc(t("pol.more", { n: rest.length }))}</summary>${rest.map(row).join("")}</details>` : ""}
  </section>`;
}

function wirePolicies() {
  const card = $("#policy-card");
  if (!card) return;
  const save = async (cmd, args) => {
    try {
      await invoke(cmd, args);
    } catch (e) {
      toast(errText(e));
    }
    render();
  };
  card.querySelector("#pol-rest")?.addEventListener("toggle", (e) => (state.policyOpen = e.target.open));
  card.querySelectorAll("[data-pol]").forEach((b) =>
    b.addEventListener("click", () => {
      b.disabled = true;
      save("mark_policy", { key: b.dataset.pol, mark: b.dataset.mark || null });
    })
  );
  card.querySelector("#pol-notify").addEventListener("change", (e) => save("notify_policies", { on: e.target.checked }));
}

// ---------- pages ----------
const pages = {
  async inspect() { return inspectionCard(); },
  async domains() { return domainCenter.page(); },
  async dashboard() {
    await loadCreds();
    const firstRun = localStorage.getItem("promiseSeen") ? "" : promiseCard(true);
    const app = currentApp();
    if (!app) return `${firstRun}${setupCard()}`;
    await loadPolicies();
    const cached = state.statusByApp[app.id];
    const configured = state.credStatus.filter((c) => c.configured).length;
    const rows = cached?.rows || [];
    const counts = {};
    rows.forEach((r) => {
      const k = r.state ? r.state.status || "unknown" : ["not_configured", "no_package", "unsupported"].includes(r.error.kind) ? "notready" : "error";
      counts[k] = (counts[k] || 0) + 1;
    });
    const order = ["live", "in_review", "rejected", "pending", "draft", "withdrawn", "unknown", "error", "notready"];
    const countLabel = (k) => (k === "error" ? t("dash.error") : k === "notready" ? t("dash.notReady") : t("status." + k));
    const countCls = (k) => (k === "error" ? "s-rejected" : k === "notready" ? "s-unknown" : "s-" + k);
    const action = (r) => {
      if (!r.error) return "";
      if (r.error.kind === "not_configured" || r.error.kind === "auth_failed") return credLink(r.store, app, t("dash.setupCreds"));
      if (r.error.kind === "no_package") return `<a href="#apps" data-edit-app="${esc(app.id)}">${esc(t("dash.fillPkg"))}</a>`;
      return `<button type="button" class="btn sm" data-refresh-store="${esc(r.store)}" ${state.querying ? "disabled" : ""}>${esc(t("dash.retryOne"))}</button>`;
    };
    const isAttn = (r) => r.state?.status === "rejected" || (!r.state && !["not_configured", "no_package", "unsupported"].includes(r.error.kind));
    const filterFn = {
      all: () => true,
      live: (r) => r.state?.status === "live",
      in_review: (r) => r.state?.status === "in_review",
      pending: (r) => r.state?.status === "pending",
      attention: isAttn,
    };
    let filteredRows = rows.filter(filterFn[state.dashFilter] || filterFn.all);
    if (rows.length && !filteredRows.length) {
      state.dashFilter = "all";
      filteredRows = rows;
    }
    const attentionCount = (counts.rejected || 0) + (counts.error || 0);
    const kpiGrid = rows.length
      ? `<div class="kpi-grid">${[
          ["all", t("dash.kpi.all"), rows.length, "#3B82F6"],
          ["live", t("status.live"), counts.live || 0, "var(--green)"],
          ["in_review", t("status.in_review"), counts.in_review || 0, "var(--blue)"],
          ["pending", t("status.pending"), counts.pending || 0, "var(--amber)"],
          ["attention", t("dash.kpi.attention"), attentionCount, "var(--red)"],
        ]
          .map(
            ([k, label, val, dot]) => `<button type="button" class="kpi-card${state.dashFilter === k ? " active" : ""}" data-dash-filter="${k}">
              <div class="kpi-top"><span>${esc(label)}</span><span class="kpi-dot" style="background:${dot}"></span></div>
              <div class="kpi-val">${val}</div></button>`
          )
          .join("")}</div>`
      : "";
    const rej = rows.find((r) => r.state?.status === "rejected");
    const rejBanner = rej
      ? `<div class="alert"><div><div class="t1">${esc(t("dash.rejected", { store: zh() ? rej.store_zh : rej.store_en, note: rej.state.reason || formatRawStatus(rej.state.raw_status) || "-" }))}</div><div class="muted small">${esc(t("dash.rejectedSub"))}</div></div><a class="btn sm" href="#detail/${esc(rej.store)}">${esc(t("dash.rejectedGo"))}</a></div>`
      : "";
    const unadded = unaddedConfiguredStores(app);
    const unaddedBanner = unadded.length
      ? `<div class="notice row" style="justify-content:space-between;align-items:center"><div>${esc(t("dash.unaddedHint", { stores: unadded.map((id) => storeName(findStore(id)) || id).join(zh() ? "、" : ", ") }))}</div><div class="row" style="gap:6px">${unadded.map((id) => `<button type="button" class="btn sm primary" data-enable-store="${esc(id)}" ${state.querying ? "disabled" : ""}>+ ${esc(storeName(findStore(id)) || id)}</button>`).join("")}${unadded.length > 1 ? `<button type="button" class="btn sm" id="enable-all-stores" ${state.querying ? "disabled" : ""}>${esc(t("dash.enableAll"))}</button>` : ""}</div></div>`
      : "";
    const body = filteredRows
      .map((r) => {
        const name = zh() ? r.store_zh : r.store_en;
        const link = `<span class="store-cell">${storeBadge(r.store)}<a href="#detail/${esc(r.store)}">${esc(name)}</a></span>${r.checkedAt ? `<div class="muted small" title="${esc(r.checkedAt.toLocaleString(state.lang))}">${esc(ago(r.checkedAt))}</div>` : ""}`;
        const s = r.state;
        if (!s) {
          const soft = ["not_configured", "no_package", "unsupported"].includes(r.error.kind);
          return `<tr><th scope="row">${link}</th><td><span class="pill ${soft ? "s-unknown" : "s-rejected"}">${esc(t(soft ? "dash.notReady" : "dash.error"))}</span></td>
            <td colspan="2" class="${soft ? "muted" : "bad"}">${esc(errText(r.error))}${lastSuccessfulStatus(r)}</td><td>${action(r)}</td></tr>`;
        }
        const ver = [s.version_name, s.build_number ? `(${s.build_number})` : s.version_code != null ? `(${s.version_code})` : ""].filter(Boolean).join(" ");
        return `<tr><th scope="row">${link}</th><td>${pill(s.status || "no_api")}</td><td class="muted" title="${esc(s.raw_status || "")}">${esc(formatRawStatus(s.raw_status) || "-")}</td>
          <td class="mono">${esc(ver || "-")}</td><td class="${s.reason && s.status === "rejected" ? "bad" : "muted"}">${esc(s.status === "live" ? "" : formatReason(s.reason) || (s.status ? "" : t("dash.noStatusApi")))}${approvedButton(app,r)}</td></tr>`;
      })
      .join("");
    const pkgs = [
      ["Android", app.android_package],
      ["HarmonyOS", app.harmony_bundle],
      ["iOS", app.ios_bundle_id], ["macOS", app.macos_bundle_id],
    ]
      .filter(([, p]) => p)
      .map(([k, p]) => `<span class="kvp"><span class="muted">${k}</span> <span class="mono">${esc(p)}</span></span>`)
      .join("");
    let table;
    if (!app.stores.length) table = `<div class="card muted">${esc(t("dash.noStores"))} <a href="#apps" data-edit-app="${esc(app.id)}">${esc(t("apps.edit"))}</a></div>`;
    else if (!cached)
      table = `<div class="card muted">${esc(state.querying ? t("dash.querying") : configured ? t("dash.notQueried") : t("dash.noCreds"))}
        ${configured ? "" : credLink(firstUnset(app), app, t("dash.setup"))}</div>`;
    else
      table = `<div class="tablewrap"><table class="t" style="min-width:820px"><thead><tr><th style="width:18%">${esc(t("col.store"))}</th><th style="width:12%">${esc(
        t("col.status")
      )}</th><th style="width:18%">${esc(t("col.raw"))}</th><th style="width:14%">${esc(t("col.version"))}</th><th>${esc(t("col.reason"))}</th></tr></thead><tbody>${body}</tbody></table></div>`;

    return `
      ${firstRun}
      <div class="head">
        <div class="row" style="gap:14px;align-items:center">${appIcon(app, 52)}
          <div><h1 style="margin-bottom:4px">${esc(app.name)}</h1><div class="row small" style="gap:14px">${pkgs || `<span class="muted">${esc(t("apps.noPkg"))}</span>`}</div></div>
        </div>
        <div class="row">
          <button class="btn" id="refresh" ${state.querying || !app.stores.length ? "disabled" : ""}>${esc(state.querying ? t("dash.querying") : t("dash.refresh"))}</button>
          <a class="btn primary" href="#publish">${esc(t("dash.new"))}</a>
        </div>
      </div>
      <div class="muted small">${esc(t("dash.realSub"))} · <span title="${esc(cached ? cached.at.toLocaleString(state.lang) : "")}">${esc(liveWhen(app))}</span></div>
      ${kpiGrid}
      ${rejBanner}
      ${unaddedBanner}
      ${policyCard(app, app.stores)}
      ${table}
      <div class="foot"><div>${esc(t("dash.foot"))}</div><a href="#stores">${esc(t("dash.more"))}</a></div>`;
  },

  async apps() {
    const e = state.appEdit;
    const cards = state.lib.apps
      .map((a) => {
        const isCur = a.id === state.lib.current;
        const pk = [
          ["Android", a.android_package],
          ["HarmonyOS", a.harmony_bundle],
          ["iOS", a.ios_bundle_id], ["macOS", a.macos_bundle_id],
        ]
          .map(([k, p]) => `<span class="muted">${k}</span><span class="mono">${esc(p || "—")}</span>`)
          .join("");
        return `<article class="appcard${isCur ? " cur" : ""}">
          <div class="row" style="gap:12px;align-items:center;flex-wrap:nowrap">${appIcon(a, 44)}
            <div style="min-width:0;flex:1"><div class="appcard-name">${esc(a.name)}</div>${isCur ? `<span class="tag s-live">${esc(t("apps.current"))}</span>` : ""}</div></div>
          <div class="kv small">${pk}</div>
          <div class="stack" style="gap:6px">${liveChips(a)}</div>
          <div class="row" style="gap:6px;margin-top:auto">
            ${isCur ? "" : `<button class="btn sm" data-use="${esc(a.id)}">${esc(t("apps.use"))}</button>`}
            <button class="btn sm" data-refresh-app="${esc(a.id)}" ${state.querying || !a.stores.length ? "disabled" : ""}>${esc(t("dash.refresh"))}</button>
            <button class="btn sm" data-edit-app="${esc(a.id)}">${esc(t("apps.edit"))}</button>
            <button class="btn sm" data-del-app="${esc(a.id)}">${esc(t("cr.delete"))}</button>
          </div></article>`;
      })
      .join("");

    let editor = "";
    if (e) {
      const group = (region) =>
        state.stores
          .filter((s) => s.region === region)
          .map(
            (s) => `<label class="check${s.available ? "" : " disabled"}"><input type="checkbox" name="stores" value="${esc(s.id)}" ${e.stores.includes(s.id) ? "checked" : ""} ${s.available ? "" : "disabled"}>
              <span>${esc(storeName(s))}<small>${esc(s.available ? platformOf(s.id) : t("pub.noApi"))}</small></span></label>`
          )
          .join("");
      editor = `<section class="card stack" id="app-editor">
        <h2 style="margin:0">${esc(e.id ? t("apps.editTitle") : t("apps.addTitle"))}</h2>
        <form id="app-form" class="stack">
          <div class="row" style="gap:16px;align-items:center">
            <label class="iconpick" title="${esc(t("apps.icon"))}">${appIcon(e, 64)}<input type="file" id="icon-input" accept="image/*" hidden><span class="small">${esc(t("apps.iconPick"))}</span></label>
            ${e.icon ? `<button type="button" class="btn sm" id="icon-clear">${esc(t("apps.iconClear"))}</button>` : ""}
          </div>
          <label class="field"><span>${esc(t("apps.name"))}</span><input type="text" name="name" value="${esc(e.name)}" required maxlength="60" autocomplete="off"></label>
          <div class="grid3">
            <label class="field"><span>${esc(t("apps.android"))}</span><input type="text" name="android_package" value="${esc(e.android_package)}" placeholder="com.example.app" spellcheck="false" autocomplete="off"></label>
            <label class="field"><span>${esc(t("apps.harmony"))}</span><input type="text" name="harmony_bundle" value="${esc(e.harmony_bundle)}" placeholder="com.example.app" spellcheck="false" autocomplete="off"></label>
            <label class="field"><span>macOS · Bundle ID</span><input type="text" name="macos_bundle_id" value="${esc(e.macos_bundle_id || "")}" placeholder="${esc(e.ios_bundle_id || "com.example.mac")}" spellcheck="false" autocomplete="off"></label>
            <label class="field"><span>${esc(t("apps.ios"))}</span><input type="text" name="ios_bundle_id" value="${esc(e.ios_bundle_id)}" placeholder="com.example.app" spellcheck="false" autocomplete="off"></label>
          </div>
          <div class="muted small">${esc(t("apps.pkgHint"))}</div>
          <label class="field"><span>${esc(t("apps.privacyUrl"))}</span><input type="url" name="privacy_url" value="${esc(e.privacy_url || "")}" placeholder="https://" spellcheck="false" autocomplete="off"></label>
          <div class="muted small">${esc(t("apps.privacyHint"))}</div>
          <div class="grid3">
            <label class="field"><span>${esc(t("apps.icpNumber"))}</span><input type="text" name="icp_number" value="${esc(e.icp_number || "")}" placeholder="${esc(t("apps.optional"))}" spellcheck="false" autocomplete="off"></label>
            <label class="field"><span>${esc(t("apps.icpEntity"))}</span><input type="text" name="icp_entity" value="${esc(e.icp_entity || "")}" placeholder="${esc(t("apps.optional"))}" spellcheck="false" autocomplete="off"></label>
            <label class="field"><span>${esc(t("apps.copyrightNumber"))}</span><input type="text" name="copyright_number" value="${esc(e.copyright_number || "")}" placeholder="${esc(t("apps.optional"))}" spellcheck="false" autocomplete="off"></label>
          </div>
          <div class="muted small">${esc(t("apps.complianceHint"))}</div>
          <fieldset class="stack" style="border:1px solid var(--line);border-radius:10px;padding:12px;margin:0;gap:10px">
            <legend class="field-legend" style="padding:0 6px">${esc(t("apps.reviewTitle"))}</legend>
            <div class="grid3">
              ${e.review_configured ? `<label class="chk"><input type="checkbox" name="clear_review" ${e.clear_review ? "checked" : ""}>${esc(t("privacy.clearReview"))}</label>` : ""}
              <label class="field"><span>${esc(t("apps.revType"))}</span><select name="rev_login_type"><option value="password" ${((e.review_info?.login_type || "password") === "password") ? "selected" : ""}>${esc(t("apps.revTypePwd"))}</option><option value="sms" ${(e.review_info?.login_type === "sms") ? "selected" : ""}>${esc(t("apps.revTypeSms"))}</option></select></label>
              <label class="field"><span>${esc(t("apps.revAccount"))}</span><input type="text" name="rev_account" value="${esc(e.review_info?.account || "")}" placeholder="${esc(t("apps.optional"))}" spellcheck="false" autocomplete="off"></label>
              <label class="field"><span>${esc(t("apps.revPassword"))}</span><input type="password" autocomplete="new-password" name="rev_password" value="${esc(e.review_info?.password || "")}" placeholder="${esc(t("apps.optional"))}" spellcheck="false" autocomplete="off"></label>
            </div>
            <div class="grid2">
              <label class="field"><span>${esc(t("apps.revCode"))}</span><input type="password" autocomplete="new-password" name="rev_access_code" value="${esc(e.review_info?.access_code || "")}" placeholder="${esc(t("apps.optional"))}" spellcheck="false" autocomplete="off"></label>
              <label class="field"><span>${esc(t("apps.revNotes"))}</span><input type="text" name="rev_notes" value="${esc(e.review_info?.notes || "")}" placeholder="${esc(t("apps.revNotesPh"))}" spellcheck="false" autocomplete="off"></label>
            </div>
            <div class="muted small">${esc(t("apps.reviewHint"))}</div>
          </fieldset>
          <div class="grid3">${STORE_ID_FIELDS.map(
            (id) => `<label class="field"><span>${esc(t("apps.storeId." + id))}</span><input type="text" name="sid_${id}" value="${esc((e.store_ids || {})[id] || "")}" placeholder="${esc(t("apps.optional"))}" spellcheck="false" autocomplete="off"></label>`
          ).join("")}</div>
          <div class="muted small">${esc(t("apps.storeIdHint"))}</div>
          ${accountPickers(e)}
          <fieldset class="stack" style="border:0;padding:0;margin:0"><legend class="field-legend">${esc(t("apps.stores"))}</legend>
            <label class="row"><input type="checkbox" data-market="mainland">${esc(t("pub.mainland"))}</label><div class="checks">${group("mainland")}</div>
            <label class="row"><input type="checkbox" data-market="global">${esc(t("pub.global"))}</label><div class="checks">${group("global")}</div>
          </fieldset>
          <fieldset class="stack" style="border:0;padding:0;margin:0">
            <legend class="field-legend">${esc(t("apps.sections"))}</legend>
            <div class="checks">${OPTIONAL_SECTIONS.map(key => `<label class="check"><input type="checkbox" name="section" value="${key}" ${e.hidden_sections?.includes(key) ? "" : "checked"}>${esc(t("nav."+key))}</label>`).join("")}</div>
          </fieldset>
          <div class="row"><button class="btn primary">${esc(t("apps.save"))}</button><button type="button" class="btn" id="app-cancel">${esc(t("cr.cancel"))}</button></div>
        </form></section>`;
    }

    return `
      <div class="head"><div><h1>${esc(t("apps.title"))}</h1><div class="muted">${esc(t("apps.sub"))}</div></div>
        <button class="btn primary" id="app-add">${ICON.plus}&nbsp;${esc(t("apps.add"))}</button></div>
      ${addFlowCard()}
      ${editor}
      ${
        state.lib.apps.length
          ? `<div class="appgrid">${cards}</div>`
          : e || state.addFlow
          ? ""
          : `<section class="empty"><div class="empty-ico">${ICON.plus}</div><h1>${esc(t("apps.emptyTitle"))}</h1><p class="muted">${esc(t("apps.emptySub"))}</p></section>`
      }`;
  },

  async publish() {
    const app = currentApp();
    if (!app) return noAppCard();
    const r = ensureRelState(app);
    const statusMap = Object.fromEntries((state.statusByApp[app.id]?.rows || []).map((row) => [row.store, row.state]));
    if (state.pkgs.app !== app.id) state.pkgs = { app: app.id, list: [] };
    if (!state.selected || state.selected.app !== app.id) {
      const initStores = app.stores.filter((id) => canRelease(id) && statusMap[id]?.status !== "in_review");
      state.selected = { app: app.id, set: new Set(initStores), manual: new Set() };
      const initGood = state.pkgs.list.filter((p) => p.info).map((p) => p.info);
      if (initGood.length) autoSkipStoresByPkg(app, initGood);
    }
    if (!state.selected.manual) state.selected.manual = new Set();
    const sel = state.selected.set;
    for (const id of sel) if (!app.stores.includes(id) || !canRelease(id)) sel.delete(id);
    if (!state.sigs.length) state.sigs = await invoke("signing_list").catch(() => []);
    const diffs = await invoke("media_diffs", { app: app.id, lang:r.mediaLocale }).catch(() => []);
    state.mediaDiffs = { app: app.id, map: Object.fromEntries(diffs.map((d) => [d.store, d])) };
    const vaultMatch = (fp) => fp && state.sigs.find((s) => s.certs?.some((c) => c.sha256?.toUpperCase() === fp.toUpperCase()));
    const good = state.pkgs.list.filter((p) => p.info).map((p) => p.info);

    const canStep2 = [...sel].some(id => pkgFor(id, good, app));
    const hasPlans = Object.keys(r.plans).length > 0 || Object.values(r.busy).some(Boolean);
    if (r.step > 1 && !canStep2) r.step = 1;
    if (r.step === 3 && !hasPlans) r.step = 2;
    const step = r.step;

    const stepper = `<nav class="pub-stepper" aria-label="Publish steps">
      <button type="button" class="pub-step-btn ${step === 1 ? "active" : "done"}" data-pub-step="1">${step > 1 ? "✓ " : "1. "}${esc(t("pub.step1"))}</button>
      <span class="pub-step-sep">›</span>
      <button type="button" class="pub-step-btn ${step === 2 ? "active" : step > 2 ? "done" : ""}" data-pub-step="2" ${canStep2 ? "" : "disabled"}>${step > 2 ? "✓ " : "2. "}${esc(t("pub.step2"))}</button>
      <span class="pub-step-sep">›</span>
      <button type="button" class="pub-step-btn ${step === 3 ? "active" : ""}" data-pub-step="3" ${canStep2 && hasPlans ? "" : "disabled"}>3. ${esc(t("pub.step3"))}</button>
    </nav>`;

    let summaryBar = "";
    if (step > 1) {
      const sum1 = `<div class="pub-sum-chip"><span class="pub-sum-dot"></span><span>${esc(t("pub.sum1", { pkgs: good.length, stores: sel.size }))}</span><button type="button" class="pub-sum-edit" data-pub-step="1">${esc(t("pub.edit"))}</button></div>`;
      const schedText = r.at ? t("pub.scheduledAt", { time: scheduleSummary(r) }) : t("pub.now");
      const mediaText = r.syncMedia ? t("pub.mediaOn") : t("pub.mediaOff");
      const sum2 = step > 2
        ? `<span class="pub-sum-div"></span><div class="pub-sum-chip"><span class="pub-sum-dot"></span><span>${esc(t("pub.sum2", { schedule: schedText, media: mediaText }))}</span><button type="button" class="pub-sum-edit" data-pub-step="2">${esc(t("pub.edit"))}</button></div>`
        : "";
      summaryBar = `<div class="pub-summary-bar">${sum1}${sum2}</div>`;
    }

    let stageHtml = "";
    if (step === 1) {
      const short = (fp) => (fp ? fp.slice(0, 8) + "…" + fp.slice(-8) : "");
      const dir = app.package_dir || "";
      const scan = state.pkgDirScan.app === app.id && state.pkgDirScan.dir === dir ? state.pkgDirScan : { items: [], busy: false, error: null };

      const dirStrip = !dir
        ? `<div class="pub-dir-strip">
            <span class="muted small">${esc(t("pkg.dirAutoHint"))}</span>
            <button type="button" class="btn sm" id="pkg-dir-pick">${esc(t("pkg.dirSet"))}</button>
          </div>`
        : `<div class="pub-dir-strip">
            <div class="pub-dir-info">
              <span class="tag s-unknown">${esc(t("pkg.dirLabel"))}</span>
              <span class="pub-dir-path" title="${esc(dir)}">${esc(dir)}</span>
            </div>
            <div class="row" style="gap:4px">
              <button type="button" class="btn sm" id="pkg-dir-scan" ${scan.busy ? "disabled" : ""}>${esc(t("pkg.dirScan"))}</button>
              <button type="button" class="btn sm" id="pkg-dir-pick">${esc(t("pkg.dirChange"))}</button>
              <button type="button" class="btn sm" id="pkg-dir-clear">${esc(t("pkg.dirClear"))}</button>
            </div>
          </div>`;

      // Build ONE unified list: scanned directory items + any manually added files outside the directory
      const seenPaths = new Set();
      const unified = [];
      for (let idx = 0; idx < scan.items.length; idx++) {
        const item = scan.items[idx];
        seenPaths.add(item.path);
        const selIdx = state.pkgs.list.findIndex((x) => x.path === item.path);
        const selObj = selIdx >= 0 ? state.pkgs.list[selIdx] : null;
        unified.push({
          source: "scan",
          scanIdx: idx,
          selIdx,
          checked: selIdx >= 0,
          path: item.path,
          info: selObj?.info || item.info,
          error: selObj?.error || item.error,
          modified_at: item.modified_at,
        });
      }
      for (let i = 0; i < state.pkgs.list.length; i++) {
        const p = state.pkgs.list[i];
        if (seenPaths.has(p.path)) continue;
        unified.push({
          source: "manual",
          scanIdx: -1,
          selIdx: i,
          checked: true,
          path: p.path,
          info: p.info,
          error: p.error,
          modified_at: null,
        });
      }

      let pkgListHtml = "";
      if (scan.busy && !unified.length) {
        pkgListHtml = `<div class="muted small">${esc(t("pkg.dirScanning"))}</div>`;
      } else if (scan.error && !unified.length) {
        pkgListHtml = `<div class="bad small">${esc(scan.error)}</div>`;
      } else if (unified.length) {
        pkgListHtml = `<div class="pub-pkg-list">${unified
          .map((u) => {
            const x = u.info;
            const name = x?.file_name || u.path.split(/[\\/]/).pop();
            const ts = u.modified_at
              ? new Date(u.modified_at * 1000).toLocaleString(state.lang, { month: "2-digit", day: "2-digit", hour: "2-digit", minute: "2-digit" })
              : "";
            const verStr = x ? [x.version_name, x.version_code != null ? `(${x.version_code})` : ""].filter(Boolean).join(" ") : "";
            const toggleControl = u.source === "scan"
              ? `<input type="checkbox" data-scan-toggle="${u.scanIdx}" ${u.checked ? "checked" : ""}>`
              : `<input type="checkbox" checked disabled>`;

            // Unchecked scanned item: ultra-compact single-line muted row
            if (!u.checked) {
              return `<label class="pub-pkg-row dim">
                ${toggleControl}
                <div class="pub-pkg-top" style="flex:1;min-width:0">
                  <span class="pub-pkg-name" title="${esc(name)}">${esc(name)}</span>
                  ${x ? `<span class="tag s-unknown">${esc(t("pkg.kind." + x.kind))}</span>` : ""}
                  ${verStr ? `<span class="mono small muted">${esc(verStr)}</span>` : ""}
                  ${ts ? `<span class="small muted" style="margin-left:auto">${esc(ts)}</span>` : ""}
                </div>
              </label>`;
            }

            // Checked item with parse error
            if (!x) {
              return `<div class="pub-pkg-row selected">
                ${toggleControl}
                <div class="pub-pkg-body">
                  <span class="pub-pkg-name">${esc(name)}</span>
                  <div class="bad small">${esc(u.error || "")}</div>
                </div>
                ${u.source === "manual" ? `<button type="button" class="btn sm" data-pkg-del="${u.selIdx}" aria-label="${esc(t("cr.delete"))}">×</button>` : ""}
              </div>`;
            }

            // Checked valid package: crisp compact metadata inline
            const known = app.signing?.[x.platform];
            const matchedSig = vaultMatch(x.cert_sha256);
            const canSave = x.cert_sha256 && x.platform !== "harmony" && !known && !matchedSig;
            const metaLine = [
              x.package,
              x.cert_sha256 ? short(x.cert_sha256) : "",
              x.profile ? `${x.profile.team_id} · ${x.profile.expires.slice(0, 10)}` : "",
            ].filter(Boolean).join(" · ");

            return `<div class="pub-pkg-row selected">
              ${toggleControl}
              <div class="pub-pkg-body">
                <div class="pub-pkg-top">
                  <span class="pub-pkg-name" title="${esc(name)}">${esc(name)}</span>
                  <span class="tag s-unknown">${esc(t("pkg.kind." + x.kind))}</span>
                  ${verStr ? `<span class="mono small muted">${esc(verStr)}</span>` : ""}
                  ${matchedSig ? `<span class="tag s-live">${esc(t("pkg.vaultMatch", { name: matchedSig.label }))}</span>` : ""}
                  ${ts ? `<span class="small muted" style="margin-left:auto">${esc(ts)}</span>` : ""}
                </div>
                ${metaLine ? `<div class="pub-pkg-meta" title="${esc(metaLine)}">${esc(metaLine)}</div>` : ""}
                ${x.warnings.map((w) => `<div class="warnc small">! ${esc(localizePkgWarn(w))}</div>`).join("")}
                ${canSave ? `<div style="margin-top:4px"><button type="button" class="btn sm" data-pkg-sign="${u.selIdx}">${esc(t("pkg.saveSign"))}</button></div>` : ""}
              </div>
              ${u.source === "manual" ? `<button type="button" class="btn sm" data-pkg-del="${u.selIdx}" aria-label="${esc(t("cr.delete"))}">×</button>` : ""}
            </div>`;
          })
          .join("")}</div>`;
      } else {
        pkgListHtml = `<div class="pub-drop-mini">
          <span class="muted small">${esc(t("pkg.drop"))}</span>
        </div>`;
      }

      if (app.stores.includes("microsoft") && new Set(good.filter(p=>["msix","msixbundle","appx"].includes(p.kind)).map(p=>p.package)).size>1)
        pkgListHtml += `<div class="alert warn">${esc(t("rel.windowsChoice"))}</div>`;
      const scannedGood = scan.items.filter((x) => x.info && !x.error).map((x) => x.info);
      const storeTiles = app.stores
        .map((id) => findStore(id))
        .filter(Boolean)
        .map((s) => {
          const checked = sel.has(s.id);
          const st = statusMap[s.id];
          const inReview = st?.status === "in_review" || (!r.stale && !!r.out?.[s.id]?.ok);
          const liveVer = st?.version_name ? `v${st.version_name}` : "";
          const matchedPkg = good.length ? pkgFor(s.id, good) : null;
          const matched = good.length ? !!matchedPkg : null;
          const refPkg = matchedPkg || pkgFor(s.id, scannedGood);
          const verRel = !inReview ? storeVersionRelation(st, refPkg) : null;
          const isSameOrOlder = verRel === "same" || verRel === "older";
          const reviewBadge = inReview
            ? `<span class="pub-match-tag review">${esc(t(st?.status === "in_review" ? "pub.statusInReview" : "pub.statusSent"))}</span>`
            : "";
          const verBadge = !inReview && isSameOrOlder && (!checked || matched)
            ? `<span class="pub-match-tag same">${esc(verRel === "older" ? t("pub.olderVersion") : t("pub.sameVersion"))}</span>`
            : "";
          const matchBadge = !inReview && !verBadge && checked && matched !== null
            ? `<span class="pub-match-tag ${matched ? "ok" : "miss"}">${esc(matched ? t("pub.matched") : t("pub.unmatched"))}</span>`
            : "";
          const supported = canRelease(s.id);
          const subLine = supported ? [platformOf(s.id), liveVer].filter(Boolean).join(" · ")
            : t("chk.unsupported", { store: storeName(s) });
          const optCls = inReview ? "is-in-review" : isSameOrOlder && !checked ? "is-same-ver" : "";
          return `<label class="pub-store-opt ${optCls}">
            <input type="checkbox" data-store="${esc(s.id)}" ${checked ? "checked" : ""} ${supported ? "" : "disabled"}>
            ${storeBadge(s.id, "sm")}
            <span class="pub-store-meta">
              <span class="pub-store-name">${esc(storeName(s))}</span>
              <span class="pub-store-sub">${esc(subLine)}</span>
            </span>
            ${reviewBadge}${verBadge}${matchBadge}
          </label>`;
        })
        .join("");

      stageHtml = `<div class="grid2">
        <section class="card stack pub-pkg-card" id="drop">
          <div class="row" style="justify-content:space-between;gap:8px">
            <div class="row" style="gap:8px"><h2 style="margin:0">${esc(t("pkg.title"))}</h2><span class="muted small">${esc(t("pkg.local"))}</span></div>
            <button type="button" class="btn sm" id="pkg-pick">${esc(t("pkg.choose"))}</button>
          </div>
          ${dirStrip}
          ${pkgListHtml}
        </section>
        <section class="card stack">
          <div class="row" style="justify-content:space-between">
            <h2 style="margin:0">${esc(t("pub.appStores"))}</h2>
            <span class="muted small">${esc(t("pub.selected", { n: sel.size }))}</span>
          </div>
          ${storeTiles ? `<div class="pub-store-grid">${storeTiles}</div>` : `<div class="muted">${esc(t("dash.noStores"))}</div>`}
          <div class="small" style="margin-top:auto"><a href="#apps" data-edit-app="${esc(app.id)}">${esc(t("pub.editStores"))}</a></div>
        </section>
      </div>
      <div class="pub-footer">
        <span></span>
        <button type="button" class="btn primary" data-pub-next="2" ${canStep2 ? "" : "disabled"}>${esc(t("pub.nextStep2"))}</button>
      </div>`;
    } else if (step === 2) {
      await loadPolicies();
      const ruleCount = openPolicies(policyRows(app, [...sel])).length;
      const versions = {};
      for (const row of state.statusByApp[app.id]?.rows || []) {
        const v = ["rejected","draft"].includes(row.state?.status) ? row.state.shelf_version_code : row.state?.version_code;
        if (v != null) versions[row.store]=v;
      }
      const pkgResults = good.length && sel.size ? await invoke("check_packages", { id: app.id, packages: good, stores: [...sel], versions }) : [];
      const byStore = {};
      for (const item of pkgResults) (byStore[item.store] ||= []).push(item);
      const groups = Object.values(byStore);
      const failedGroups = groups.filter((rs) => rs.some((x) => x.level === "fail"));
      const okGroups = groups.filter((rs) => !rs.some((x) => x.level === "fail"));

      const pills = groups
        .map((rs) => {
          const bad = rs.some((x) => x.level === "fail");
          return `<span class="pub-chk-pill ${bad ? "bad" : "ok"}">${bad ? "✗" : "✓"} ${esc(zh() ? rs[0].store_zh : rs[0].store_en)}</span>`;
        })
        .join("");

      const renderGroupList = (rs) => `<div class="alert" style="margin-top:4px"><div style="width:100%"><div class="t1">${esc(zh() ? rs[0].store_zh : rs[0].store_en)}</div>
        <ul class="list small" style="list-style:none;padding:0;margin:4px 0 0">${rs
          .map((x) => `<li class="${x.level === "pass" ? "ok" : x.level === "fail" ? "bad" : "muted"}">${x.level === "pass" ? "✓" : x.level === "fail" ? "✗" : "–"} ${esc(zh() ? x.rule_zh : x.rule_en)} · ${esc(zh() ? x.message_zh : x.message_en)}</li>`)
          .join("")}</ul></div></div>`;

      const failedHtml = failedGroups.map(renderGroupList).join("");
      const allDetailsHtml = groups.length
        ? `<details><summary class="small muted">${esc(t("pub.precheckDetail"))}</summary><div class="stack" style="gap:6px;margin-top:8px">${groups
            .map((rs) => `<div class="small"><b>${esc(zh() ? rs[0].store_zh : rs[0].store_en)}</b>: ${rs
              .map((x) => `<span class="${x.level === "pass" ? "ok" : x.level === "fail" ? "bad" : "muted"}" style="margin-right:8px">${x.level === "pass" ? "✓" : x.level === "fail" ? "✗" : "–"} ${esc(zh() ? x.rule_zh : x.rule_en)} (${esc(zh() ? x.message_zh : x.message_en)})</span>`)
              .join("")}</div>`)
            .join("")}</div></details>`
        : "";

      const summaryTag = failedGroups.length
        ? `<span class="tag s-rejected">${esc(t("pub.precheckIssues", { fail: failedGroups.length, ok: okGroups.length }))}</span>`
        : `<span class="tag s-live">${esc(t("pub.precheckOk", { n: okGroups.length }))}</span>`;

      const canReleaseAny = [...sel].some((s) => canRelease(s) && pkgFor(s, good));

      stageHtml = `<section class="card stack">
        <div class="row" style="justify-content:space-between;flex-wrap:wrap;gap:8px">
          <div class="row" style="gap:8px"><h2 style="margin:0">${esc(t("pub.precheck"))}</h2>${groups.length ? summaryTag : ""}${ruleCount ? `<span class="tag s-pending">${esc(t("pol.title"))} · ${ruleCount}</span>` : ""}</div>
          <span class="tag s-unknown">${esc(t("pub.rules", { v: state.info.rules_version }))}</span>
        </div>
        ${pills ? `<div class="pub-precheck-strip">${pills}</div>` : `<div class="muted small">${esc(t("pkg.none"))}</div>`}
        ${failedHtml}
        ${allDetailsHtml}
      </section>
      ${policyCard(app, [...sel])}
      ${renderPublishConfig(app, good, [...sel])}
      <div class="pub-footer">
        <button type="button" class="btn" data-pub-step="1">${esc(t("pub.back"))}</button>
        <button type="button" class="btn primary" id="rel-preview" ${canReleaseAny ? "" : "disabled"}>${esc(t("pub.nextStep3"))}</button>
      </div>`;
    } else {
      stageHtml = `${renderPublishPlans(app, good, [...sel])}
      <div class="pub-footer">
        <button type="button" class="btn" data-pub-step="2">${esc(t("pub.back"))}</button>
        <span></span>
      </div>`;
    }

    return `
      <div class="pub-head">
        <div>
          <div class="crumb"><a href="#dashboard">${esc(app.name)}</a><span>/</span><span>${esc(t("pub.title"))}</span></div>
          <h1 style="margin:0">${esc(t("pub.title"))}</h1>
        </div>
        ${stepper}
      </div>
      ${summaryBar}
      <div class="pub-stage">${stageHtml}</div>
      <details class="card stack" id="release-history"><summary>${esc(t("privacy.history"))}</summary><div class="stack"></div></details>`;
  },

  async detail(param) {
    const app = currentApp();
    if (!app) return noAppCard();
    if (!app.stores.length)
      return `<h1>${esc(t("nav.detail"))}</h1><div class="card muted">${esc(t("dash.noStores"))} <a href="#apps" data-edit-app="${esc(app.id)}">${esc(t("apps.edit"))}</a></div>`;
    const id = app.stores.includes(param) ? param : app.stores[0];
    const s = findStore(id);
    const cached = state.statusByApp[app.id];
    const dotColor = (storeId) => {
      const r = cached?.rows.find((x) => x.store === storeId);
      if (!r) return "var(--gray)";
      if (r.error) return ["not_configured", "no_package", "unsupported"].includes(r.error.kind) ? "var(--gray)" : "var(--red)";
      const st = r.state?.status;
      if (st === "live") return "var(--green)";
      if (st === "in_review") return "var(--blue)";
      if (st === "pending") return "var(--amber)";
      if (st === "rejected") return "var(--red)";
      return "var(--gray)";
    };
    const tabs = app.stores
      .map((x) => findStore(x))
      .filter(Boolean)
      .map((x) => `<a class="${x.id === id ? "on" : ""}" href="#detail/${esc(x.id)}">${storeBadge(x.id, "sm")}<span>${esc(storeName(x))}</span><span class="tab-dot" style="background:${dotColor(x.id)}"></span></a>`)
      .join("");
    const row = cached?.rows.find((r) => r.store === id);
    const rejAlert = row?.state?.status === "rejected"
      ? `<div class="alert"><div><div class="t1">${esc(t("dash.rejected", { store: storeName(s), note: formatReason(row.state.reason) || formatRawStatus(row.state.raw_status) || "-" }))}</div><div class="muted small">${esc(t("dash.rejectedSub"))}</div></div><a class="btn sm primary" href="#publish">${esc(t("dash.new"))}</a></div>`
      : "";
    let status;
    if (!row) {
      const configured = state.credStatus.some((c) => c.configured);
      status = `<div class="muted">${esc(state.querying ? t("dash.querying") : configured ? t("dash.notQueried") : t("dash.noCreds"))}
        ${configured ? "" : credLink(firstUnset(app), app, t("dash.setup"))}</div>`;
    } else if (row.error) {
      const k = row.error.kind;
      const fix =
        k === "not_configured" || k === "auth_failed" ? credLink(id, app, t("dash.setupCreds")) : k === "no_package" ? `<a href="#apps" data-edit-app="${esc(app.id)}">${esc(t("dash.fillPkg"))}</a>` : "";
      status = `<div class="${["not_configured", "no_package", "unsupported"].includes(k) ? "muted" : "bad"}">${esc(errText(row.error))}</div>${lastSuccessfulStatus(row)}${fix}`;
    } else {
      const r = row.state;
      const ver = [r.version_name, r.build_number ? `(${r.build_number})` : r.version_code != null ? `(${r.version_code})` : ""].filter(Boolean).join(" ");
      status = `<div class="kv">
        <span class="muted">${esc(t("col.status"))}</span><span>${pill(r.status || "no_api")}</span>
        <span class="muted">${esc(t("col.raw"))}</span><span title="${esc(r.raw_status || "")}">${esc(formatRawStatus(r.raw_status) || "—")}</span>
        <span class="muted">${esc(t("col.version"))}</span><span class="mono">${esc(ver || "—")}</span>
        <span class="muted">${esc(t("det.storeApp"))}</span><span>${esc([r.app_name, r.app_id].filter(Boolean).join(" · ") || "—")}</span>
        <span class="muted">${esc(t("det.reason"))}</span><span class="${r.reason && r.status === "rejected" ? "bad" : "muted"}">${esc(formatReason(r.reason) || (r.status ? t("det.noReason") : t("dash.noStatusApi")))}</span>
      </div>${approvedButton(app,row)}`;
    }
    const caps = Object.entries({
      ...s.capabilities,
      upload_submit: canRelease(s.id) ? "yes" : "no",
      scheduled_release: s.publishing?.scheduled ? "yes" : "no",
    })
      .map(([k, v]) => {
        const cls = v === "yes" ? "s-live" : v === "no" ? "s-rejected" : "s-pending";
        return `<tr><th scope="row">${esc(t("capname." + k))}</th><td><span class="pill ${cls}">${esc(t("sup." + v))}</span></td></tr>`;
      })
      .join("");
    const credSetId = Object.entries(SET_STORES).find(([, list]) => list.includes(s.id))?.[0];
    const d = row?.state?.detail;
    const isCnStore = s.region === "mainland" || s.id === "samsung";
    const localIcp = isCnStore ? (app.icp_number || "").trim() : "";
    const localEntity = isCnStore ? (app.icp_entity || "").trim() : "";
    const localCopyright = isCnStore ? (app.copyright_number || "").trim() : "";
    const icpVal = d?.icp_number || (localIcp ? `${localIcp} (${t("det.localTag")})` : "");
    const entityVal = d?.icp_entity || (localEntity ? `${localEntity} (${t("det.localTag")})` : "");
    const copyrightVal = localCopyright ? `${localCopyright} (${t("det.localTag")})` : "";
    let detailSection = "";
    if (row?.state && d) {
      const metaFields = [
        [t("det.icp"), icpVal, true],
        [t("det.icpEntity"), entityVal, false],
        [t("det.copyright"), copyrightVal, true],
        [t("det.category"), d.category, false],
        [t("det.ageRating"), d.age_rating, false],
        [t("det.developer"), d.developer_name, false],
        [t("det.supportEmail"), d.support_email, false],
        [t("det.supportPhone"), d.support_phone, false],
        [t("det.privacy"), d.privacy_url, "url"],
        [t("det.website"), d.website, "url"],
      ].filter(([, v]) => v);
      const metaKv = metaFields.length
        ? `<div class="kv">${metaFields
            .map(([k, v, mode]) => `<span class="muted">${esc(k)}</span><span class="${mode === true ? "mono" : "wrap"}">${mode === "url" && /^https?:\/\//i.test(v) ? `<a href="#" data-open-url="${esc(v)}">${esc(v)}</a>` : esc(v)}</span>`)
            .join("")}</div>`
        : "";
      const shots = d.screenshots || [];
      const hero = d.icon_url || row.state.app_name
        ? `<div class="detail-hero">
            ${d.icon_url ? `<img class="detail-icon" src="${esc(d.icon_url)}" alt="" data-zoom-img="${esc(d.icon_url)}" data-zoom-cap="${esc(storeName(s) + " · " + t("media.iconTitle"))}">` : storeBadge(s.id, "lg")}
            <div style="min-width:0">
              <div style="font-weight:700;font-size:15px">${esc(row.state.app_name || app.name)}</div>
              ${row.state.app_id ? `<div class="muted small mono">ID: ${esc(row.state.app_id)}</div>` : ""}
              ${d.short_description ? `<div class="small" style="margin-top:4px">${esc(d.short_description)}</div>` : ""}
            </div>
          </div>`
        : "";
      detailSection = `<section class="card stack">
        <div class="row" style="justify-content:space-between;align-items:center">
          <h2 style="margin:0">${esc(t("det.infoTitle"))}</h2>
          <a class="btn sm" href="#listings">${esc(t("det.syncLink"))}</a>
        </div>
        ${hero}
        ${metaKv}
        ${d.release_notes ? `<div class="stack" style="gap:5px"><strong class="small">${esc(t("det.releaseNotes"))}</strong><div class="detail-desc-box">${esc(d.release_notes)}</div></div>` : ""}
        ${d.description ? `<div class="stack" style="gap:5px"><strong class="small">${esc(t("det.description"))}</strong><div class="detail-desc-box">${esc(d.description)}</div></div>` : ""}
        <div class="stack" style="gap:8px">
          <div class="row" style="justify-content:space-between">
            <strong class="small">${esc(t("det.screenshots", { n: shots.length }))}</strong>
            ${shots.length ? `<span class="muted small">${esc(t("det.zoomHint"))}</span>` : ""}
          </div>
          ${shots.length
            ? `<div class="shot-grid">${shots.map((u, idx) => `<div class="shot-card"><img class="shot-img" src="${esc(u)}" alt="" data-zoom-img="${esc(u)}" data-zoom-cap="${esc(`${storeName(s)} · #${idx + 1}`)}"></div>`).join("")}</div>`
            : `<div class="muted small">${esc(t("det.noScreenshots"))}</div>`}
        </div>
      </section>`;
    } else if (row?.state) {
      const localMeta = [
        [t("det.icp"), icpVal, true],
        [t("det.icpEntity"), entityVal, false],
        [t("det.copyright"), copyrightVal, true],
      ].filter(([, v]) => v);
      const localMetaKv = localMeta.length
        ? `<div class="kv">${localMeta.map(([k, v, mono]) => `<span class="muted">${esc(k)}</span><span class="${mono ? "mono" : "wrap"}">${esc(v)}</span>`).join("")}</div>`
        : "";
      detailSection = `<section class="card stack">
        <div class="row" style="justify-content:space-between;align-items:center">
          <h2 style="margin:0">${esc(t("det.infoTitle"))}</h2>
          <a class="btn sm" href="#listings">${esc(t("det.syncLink"))}</a>
        </div>
        ${localMetaKv}
        <div class="muted small">${esc(t("det.noDetail"))}</div>
      </section>`;
    }
    return `
      <div class="head"><div class="row" style="gap:12px;align-items:center">${storeBadge(s.id, "lg")}<div><div class="crumb"><a href="#dashboard">${esc(app.name)}</a><span>/</span><span>${esc(storeName(s))}</span></div>
        <h1 style="margin:0">${esc(storeName(s))}</h1></div></div>
        <div class="row">
          ${credSetId ? `<button class="btn" data-cred-store="${esc(s.id)}" data-cred-app="${esc(app.id)}">${esc(t("det.creds"))}</button>` : ""}
          <button class="btn" data-refresh-store="${esc(s.id)}" ${state.querying ? "disabled" : ""}>${esc(state.querying ? t("dash.querying") : t("det.refreshOne"))}</button>
          <a class="btn primary" href="#publish">${esc(t("dash.new"))}</a>
        </div></div>
      <div class="tabs">${tabs}</div>
      ${rejAlert}
      <div class="grid2">
        <section class="card stack">
          <div class="row" style="justify-content:space-between"><h2 style="margin:0">${esc(t("det.status"))}</h2>${row?.state ? pill(row.state.status || "no_api") : ""}</div>
          ${status}
          ${storefronts.button(app,s.id)}
          ${row?.checkedAt ? `<div class="muted small">${esc(t("dash.updated", { time: row.checkedAt.toLocaleString(state.lang) }))}</div>` : ""}
          <div class="muted small">${esc(zh() ? s.note_zh : s.note_en)}</div>
        </section>
        <section class="card stack"><h2 style="margin:0">${esc(t("det.caps", { store: storeName(s) }))}</h2><div class="tablewrap"><table class="t"><tbody>${caps}</tbody></table></div></section>
      </div>
      ${detailSection}`; 
  },

  async stores() {
    await loadCreds();
    if (state.panel === "config" && !state.cfgTemplate) state.cfgTemplate = await invoke("config_template");
    const statusOf = (id) => state.credStatus.find((c) => c.id === id) || {};
    const setRegion = (set) => findStore(SET_STORES[set.id]?.[0])?.region || "global";
    const rowsFor = (region) => state.credSets
      .filter((set) => setRegion(set) === region)
      .map((set) => {
        const st = statusOf(set.id);
        const check = state.credCheck[set.id];
        let checkCell = "";
        if (check === "checking") checkCell = `<span class="muted">${esc(t("cr.checking"))}</span>`;
        else if (check === "online") checkCell = `<span class="ok">✓ ${esc(t("cr.ok"))}</span>`;
        else if (check === "local_only") checkCell = `<span class="ok">✓</span> <span class="muted small">${esc(t("cr.localOnly"))}</span>`;
        else if (check) checkCell = `<span class="bad">✗ ${esc(errText(check))}</span>`;
        else if (st.error) checkCell = `<span class="bad">${esc(st.error)}</span>`;
        const used = (SET_STORES[set.id] || []).map((id) => findStore(id)).filter(Boolean).map(storeName).join(" · ");
        const extra = state.accounts
          .filter((a) => a.set === set.id)
          .map((a) => {
            const key = set.id + "|" + a.id;
            const ck = state.credCheck[key];
            let cell = "";
            if (ck === "checking") cell = `<span class="muted">${esc(t("cr.checking"))}</span>`;
            else if (ck === "online") cell = `<span class="ok">✓ ${esc(t("cr.ok"))}</span>`;
            else if (ck === "local_only") cell = `<span class="ok">✓</span> <span class="muted small">${esc(t("cr.localOnly"))}</span>`;
            else if (ck) cell = `<span class="bad">✗ ${esc(errText(ck))}</span>`;
            return `<tr class="subrow"><th scope="row">↳ ${esc(a.label || t("acc.unnamed"))}</th><td class="muted small">${esc(t("acc.extra"))}</td>
              <td>${a.configured ? `<span class="pill s-live">${esc(t("cr.configured"))}</span>` : `<span class="pill s-unknown">${esc(t("cr.notConfigured"))}</span>`}</td>
              <td class="small">${cell}</td>
              <td><div class="row" style="gap:6px"><button class="btn sm" data-edit="${esc(key)}">${esc(a.configured ? t("cr.edit") : t("cr.setup"))}</button>
                ${a.configured ? `<button class="btn sm" data-verify="${esc(key)}">${esc(t("cr.verify"))}</button>` : ""}
                <button class="btn sm" data-del-account="${esc(key)}">${esc(t("cr.delete"))}</button></div></td></tr>`;
          })
          .join("");
        const nameHtml = set.console_url
          ? `<a href="#" class="store-link" data-open-url="${esc(set.console_url)}" title="${esc(t("cr.openConsole"))}">${esc(setName(set))} ↗</a>`
          : esc(setName(set));
        return `<tr><th scope="row"><span class="store-cell">${storeBadge(set.id)}<span>${nameHtml}${state.accounts.some((a) => a.set === set.id) ? `<div class="muted small">${esc(t("acc.first"))}</div>` : ""}</span></span></th><td class="muted small">${esc(used)}</td>
          <td>${st.configured ? `<span class="pill s-live">${esc(t("cr.configured"))}</span>` : state.drafts?.[set.id] ? `<span class="pill s-pending">${esc(t("cr.draft"))}</span>` : `<span class="pill s-unknown">${esc(t("cr.notConfigured"))}</span>`}</td>
          <td class="small">${checkCell}</td>
          <td><div class="row" style="gap:6px">
            <button class="btn sm ${!st.configured && state.drafts?.[set.id] ? "primary" : ""}" data-edit="${esc(set.id)}">${esc(st.configured ? t("cr.edit") : state.drafts?.[set.id] ? t("cr.fillSecret") : t("cr.setup"))}</button>
            ${st.configured ? `<button class="btn sm" data-verify="${esc(set.id)}">${esc(t("cr.verify"))}</button>
            <button class="btn sm" data-delete="${esc(set.id)}">${esc(t("cr.delete"))}</button>
            <button class="btn sm" data-add-account="${esc(set.id)}" title="${esc(t("acc.addTip"))}">${ICON.plus}</button>` : ""}
          </div></td></tr>${extra}`;
      })
      .join("");
    const table = (region) => `<h2 style="margin:0;font-size:16px">${esc(t("pub." + region))}</h2>
      <div class="tablewrap"><table class="t" style="min-width:820px"><thead><tr>
        <th style="width:20%">${esc(t("cr.set"))}</th><th style="width:20%">${esc(t("cr.usedBy"))}</th><th style="width:11%">${esc(t("cr.status"))}</th>
        <th>${esc(t("cr.check"))}</th><th style="width:250px">${esc(t("col.action"))}</th>
      </tr></thead><tbody>${rowsFor(region)}</tbody></table></div>`;

    let form = "";
    const [editSet, editAcc] = (state.editing || "").split("|");
    const set = state.credSets.find((x) => x.id === editSet);
    const acc = editAcc ? state.accounts.find((a) => a.set === editSet && a.id === editAcc) : null;
    if (set) {
      const draft = !editAcc ? state.drafts?.[set.id] || {} : {};
      const isConfigured = editAcc ? !!acc?.configured : !!statusOf(set.id).configured;
      const init = { ...draft, ...(state.editPublic || {}) };
      const inputs = set.fields
        .map((f) => {
          const req = f.required && !(isConfigured && (f.kind === "secret" || f.kind === "file"));
          const keepPh = isConfigured && (f.kind === "secret" || f.kind === "file") ? t("cr.keepBlank") : "";
          return f.kind === "file"
            ? `<label class="field"><span>${esc(zh() ? f.label_zh : f.label_en)}</span>
                <textarea name="${esc(f.key)}" class="mono" rows="4" autocomplete="off" spellcheck="false" ${req ? "required" : ""}
                  placeholder="${esc(keepPh || t("cr.fileHint"))}">${init[f.key] ? esc(init[f.key]) : ""}</textarea></label>`
            : `<label class="field"><span>${esc(zh() ? f.label_zh : f.label_en)}</span>
                <input type="${f.kind === "secret" ? "password" : "text"}" name="${esc(f.key)}" autocomplete="off" spellcheck="false" ${req ? "required" : ""}
                  ${f.kind !== "secret" && init[f.key] ? `value="${esc(init[f.key])}"` : ""}
                  ${keepPh ? `placeholder="${esc(keepPh)}"` : ""}></label>`;
        })
        .join("");
      form = `<section class="card stack" id="cred-panel"><h2 style="margin:0">${esc(setName(set))}${acc ? " · " + esc(acc.label || t("acc.unnamed")) : ""}</h2>
        <div class="muted small">${esc(zh() ? set.help_zh : set.help_en)}</div>
        ${credLinksHtml(set)}
        <div class="muted small">${esc(t("acc.forClient", { client: clientName(currentClient()) }))}</div>
        ${Object.keys(draft).length ? `<div class="notice small">${esc(t("cr.draftNote"))}</div>` : ""}
        <form id="cred-form" class="stack" data-set="${esc(set.id)}" data-account="${esc(editAcc || "")}">
          ${acc ? `<label class="field"><span>${esc(t("acc.label"))}</span><input type="text" name="__label" value="${esc(acc.label)}" maxlength="40" autocomplete="off" placeholder="${esc(t("acc.labelPh"))}" required></label>` : ""}${inputs}
          <div class="muted small">${esc(t("cr.secretHint"))}</div>${sessionChoice()}
          <div class="row"><button class="btn primary">${esc(t("cr.save"))}</button><button type="button" class="btn" id="cred-cancel">${esc(t("cr.cancel"))}</button></div>
        </form></section>`;
    }

    let panel = "";
    if (state.panel === "config") {
      const c = state.cfg || {};
      let body = "";
      if (c.live || c.outcome) {
        body = cfgOutcome(c);
      } else if (c.report) {
        const r = c.report;
        const errs = r.issues.filter((i) => i.severity === "error");
        const setLabel = (id) => {
          const set = state.credSets.find((x) => x.id === id.split(" / ").pop());
          return set ? setName(set) : id;
        };
        const fieldLabel = (setId, key) => {
          const f = state.credSets.find((x) => x.id === setId)?.fields.find((x) => x.key === key);
          return f ? (zh() ? f.label_zh : f.label_en) : key;
        };
        const incomplete = r.issues.filter((i) => i.code === "account_incomplete");
        const noPkg = {};
        r.issues.filter((i) => i.code === "store_no_package").forEach((i) => (noPkg[i.fields[0]] ||= []).push(storeName(findStore(i.subject)) || i.subject));
        const other = r.issues.filter((i) => i.severity === "warning" && !["account_incomplete", "store_no_package", "plain_secrets"].includes(i.code));
        const realErrs = errs.filter((i) => i.code !== "template");
        const skipped = incomplete.length + (r.untouched || []).length;
        const summary = t("cfg.summary", { apps: r.apps.length, accounts: r.accounts.length }) + (skipped ? t("cfg.summarySkip", { n: skipped }) : "");
        body = `<div class="stack">
          <div class="row filechip">${ICON.file}<span><b>${esc(c.name || "")}</b>${c.file ? ` <span class="muted small">${esc(fmtSize(c.file.size))}</span>` : ""}</span>
            <button type="button" class="btn sm" id="cfg-again">${esc(t("cfg.change"))}</button></div>
          ${r.template
            ? `<div class="alert warn"><div class="t1">${esc(t("cfg.template1"))}</div><div class="small">${esc(t("cfg.template2"))}</div></div>`
            : `<div class="alert ${errs.length ? "warn" : "ok"}"><div class="t1">${esc(errs.length ? t("cfg.errors", { n: errs.length }) : summary)}</div>
                ${errs.length ? "" : `<div class="small">${esc(t("cfg.dryRunOk"))}</div>`}</div>`}
          ${realErrs.length ? `<ul class="small issues">${realErrs.map((i) => `<li class="bad"><span class="mono">${esc(i.at)}</span> · ${esc(i.message)}</li>`).join("")}</ul>` : ""}
          ${r.template ? "" : `
          <div class="cfg-group"><div class="cfg-gh">${esc(t("cfg.apps"))}</div>
            ${(r.clients || []).length ? `<div class="small"><span class="muted">${esc(t("client.label"))}：</span>${esc(r.clients.join(" · "))}</div>` : `<div class="small"><span class="muted">${esc(t("client.label"))}：</span>${esc(clientName(currentClient()))}</div>`}
            <div>${r.apps.length ? r.apps.map((a) => `<span class="pill s-live">${esc(a)}</span>`).join(" ") : `<span class="muted small">—</span>`}</div>
            ${Object.entries(noPkg).map(([app, stores]) => `<div class="small muted">${esc(t("cfg.noPkg", { app, stores: stores.join("、") }))}</div>`).join("")}
          </div>
          <div class="cfg-group"><div class="cfg-gh">${esc(t("cfg.accounts"))}</div>
            ${r.accounts.length ? `<div>${r.accounts.map((a) => `<span class="pill s-live">${esc(setLabel(a))}</span>`).join(" ")}</div>` : `<div class="muted small">${esc(t("cfg.noAccounts"))}</div>`}
            ${incomplete.map((i) => `<div class="row small" style="gap:8px"><span>${esc(t("cfg.missing", { account: setLabel(i.subject), fields: i.fields.map((k) => fieldLabel(i.subject, k)).join("、") }))}</span>
              <button type="button" class="btn sm" data-edit="${esc(i.subject)}">${esc(t("cfg.fill"))}</button></div>`).join("")}
            ${(r.untouched || []).length ? `<div class="small muted">${esc(t("cfg.untouched", { list: r.untouched.map(setLabel).join("、") }))}</div>` : ""}
          </div>`}
          ${other.length ? `<ul class="small muted issues">${other.map((i) => `<li><span class="mono">${esc(i.at)}</span> · ${esc(i.message)}</li>`).join("")}</ul>` : ""}
          ${r.plain_secrets.length ? `<div class="alert warn small">${esc(t("cfg.plain", { fields: r.plain_secrets.join(", ") }))}</div>` : ""}
          <div class="row">
            ${c.online ? `<ul class="small">${c.online.map(x=>`<li>${esc(x.client)} · ${esc(setLabel(x.account))} · ${esc(x.live==="unchecked" ? t("live.unchecked") : t("cfg.lv."+x.live))} ${esc((x.missing_apps || []).join(", "))}</li>`).join("")}</ul>` : ""}
            ${r.accounts.length ? `<button type="button" class="btn" id="cfg-online" ${errs.length ? "disabled" : ""}>${esc(t("privacy.online"))}</button>` : ""}
            <button type="button" class="btn primary lg" id="cfg-apply" ${errs.length || (r.accounts.length && !c.online) ? "disabled" : ""}>${esc(t("cfg.apply"))}</button>
            ${errs.length ? `<button type="button" class="btn" id="cfg-recheck">${esc(t("cfg.recheck"))}</button>` : ""}
          </div></div>`;
      } else {
        body = cfgSteps(c);
      }
      const step = c.outcome || c.live || c.online ? 3 : c.report ? 2 : 1;
      const steps = [t("cfg.s2"), t("privacy.online"), t("cfg.apply")]
        .map((x, i) => `<li class="${i + 1 < step ? "done" : i + 1 === step ? "now" : ""}"><span class="n">${i + 1}</span>${esc(x)}</li>`)
        .join("");
      panel = `<section class="card stack" id="io-panel">
        <div class="row" style="justify-content:space-between"><h2 style="margin:0">${esc(t("cfg.title"))}</h2><button type="button" class="btn sm" data-close>${esc(t("cr.cancel"))}</button></div>
        <ol class="steps">${steps}</ol>${body}</section>`;
    }

    const anyConfigured = state.credStatus.some((c) => c.configured);
    const planned = state.stores
      .filter((s) => !SET_STORES_FLAT.includes(s.id))
      .map((s) => NO_API_URLS[s.id]
        ? `<a href="#" class="pill s-unknown pill-link" data-open-url="${esc(NO_API_URLS[s.id])}" title="${esc(t("cr.openConsole"))}">${esc(storeName(s))} ↗</a>`
        : `<span class="pill s-unknown">${esc(storeName(s))}</span>`)
      .join(" ");
    return `
      <div class="head"><div><h1>${esc(t("st.title"))}</h1><div class="muted">${esc(t("st.sub"))}</div></div>
        <div class="row">
          <button class="btn" data-panel="config">${esc(t("cfg.button"))}</button>
          <a class="btn" href="#backup">${esc(t("nav.backup"))}</a>
          <button class="btn primary" id="check-all" ${anyConfigured ? "" : "disabled"}>${esc(t("cr.checkAll"))}</button>
        </div></div>
      ${anyConfigured && !state.lib.apps.length ? `<div class="notice row" style="justify-content:space-between"><span>${esc(t("setup.next"))}</span>
        <button class="btn primary" id="setup-pull">${esc(t("setup.pull"))}</button></div>` : ""}
      ${panel}
      <div class="seg" role="radiogroup" id="store-region-filter">${[
        ["all", t("st.filter.all")],
        ["mainland", t("pub.mainland")],
        ["global", t("pub.global")],
      ]
        .map(([v, label]) => `<button type="button" role="radio" aria-checked="${state.storeFilter === v}" data-store-filter="${v}">${esc(label)}</button>`)
        .join("")}</div>
      ${state.storeFilter !== "global" ? table("mainland") : ""}
      ${state.storeFilter !== "mainland" ? table("global") : ""}
      ${form}
      ${planned ? `<section class="card"><h2>${esc(t("st.noApi"))}</h2><div class="row">${planned}</div>
        <p class="muted small">${esc(t("cr.noApiNote"))}</p></section>` : ""}`;
  },

  async signing() {
    [state.dests, state.sigs] = await Promise.all([invoke("backup_destinations"), invoke("signing_list")]);
    const p = state.sigPending;
    let pending = "";
    if (p) {
      const it = p.item;
      pending = `<section class="card stack" id="sig-pending"><h2 style="margin:0">${esc(t("sg.adding", { name: p.name }))}</h2>
        ${it ? `<div class="muted small">${esc(t("sg.kind." + it.kind))}${it.certs?.length ? " · " + esc(it.certs[0].subject) : ""}</div>` : ""}
        <form id="sig-form" class="stack">
          <label class="field"><span>${esc(t("sg.label"))}</span><input type="text" name="label" value="${esc(p.label || it?.label || "")}" maxlength="60" autocomplete="off"></label>
          ${p.needsPassword || p.askPassword ? `<label class="field"><span>${esc(t("sg.password"))}</span><input type="password" name="password" autocomplete="off" ${p.needsPassword ? "required" : ""}></label>
          <div class="muted small">${esc(p.needsPassword ? t("sg.needsPassword") : t("sg.passwordOptional"))}</div>` : ""}
          <div class="row"><button class="btn primary">${esc(t("sg.save"))}</button><button type="button" class="btn" id="sig-cancel">${esc(t("cr.cancel"))}</button></div>
        </form></section>`;
    }
    const sigPlatform = (r) => {
      const fn = (r.file_name || "").toLowerCase();
      const lbl = (r.label || "").toLowerCase();
      const subj = (r.certs?.[0]?.subject || "").toLowerCase();
      if (r.kind === "keystore" || r.kind === "play_service_account") return "android";
      if (fn.endsWith(".p7b") || /harmony|ohos|huawei|鸿蒙|华为/.test(`${fn} ${lbl} ${subj}`)) return "harmony";
      if (r.kind === "apple_key" || r.kind === "profile" || r.kind === "pkcs12" || r.kind === "certificate") return "apple";
      return "android";
    };
    const byPlat = { android: [], harmony: [], apple: [] };
    for (const r of state.sigs) byPlat[sigPlatform(r)].push(r);
    const activeTab = ["android", "harmony", "apple"].includes(state.sigTab) ? state.sigTab : "android";
    const soonByPlat = {
      android: byPlat.android.filter((r) => r.days_left != null && r.days_left <= 30),
      harmony: byPlat.harmony.filter((r) => r.days_left != null && r.days_left <= 30),
      apple: byPlat.apple.filter((r) => r.days_left != null && r.days_left <= 30),
    };
    const renderVaultCard = (list, titleKey, typesKey) => {
      const rows = list
        .map((r) => {
          const d = r.days_left;
          const exp = r.expires
            ? `<span class="pill ${d < 0 ? "s-rejected" : d <= 30 ? "s-pending" : "s-live"}">${esc(d < 0 ? t("sg.expired") : t("sg.daysLeft", { n: d }))}</span> <span class="muted small">${esc(r.expires.slice(0, 10))}</span>`
            : `<span class="muted small">—</span>`;
          const fp = r.certs?.[0]?.sha256;
          const alias = r.certs?.[0]?.alias || "";
          const isKs = r.kind === "keystore" || r.kind === "pkcs12";
          let pwBlock = "";
          if (isKs) {
            if (state.sigPwEdit === r.id) {
              pwBlock = `<form class="sig-pw-row" id="sig-pw-form" data-sig-pw-save="${esc(r.id)}">
                <input type="password" name="password" placeholder="${esc(t("sg.password"))}" autocomplete="off" required style="min-width:110px;padding:3px 7px;font-size:12px">
                <button class="btn sm primary">${esc(t("apps.save"))}</button>
                <button type="button" class="btn sm" id="sig-pw-cancel">${esc(t("cr.cancel"))}</button>
              </form>`;
            } else if (r.has_password) {
              pwBlock = `<div class="sig-pw-row">
                <span class="muted">${esc(t("sg.pw"))}:</span>
                <span class="mono sig-pw-val">••••••••</span>
                <button type="button" class="btn sm" data-sig-edit-pw="${esc(r.id)}">${esc(t("sg.pwEdit"))}</button>
              </div>`;
            } else {
              pwBlock = `<div class="sig-pw-row"><span class="muted">${esc(t("sg.pwMissing"))}</span>
                <button type="button" class="btn sm" data-sig-edit-pw="${esc(r.id)}">${esc(t("sg.pwSet"))}</button></div>`;
            }
          }
          const detail = [
            r.profile_name && `${t("sg.profile")}: ${r.profile_name}${r.profile_kind ? " (" + r.profile_kind + ")" : ""}`,
            r.app_id && `App ID: ${r.app_id}`,
            r.team_id && `Team: ${r.team_id}`,
            r.key_id && `Key ID: ${r.key_id}`,
            r.client_email && r.client_email,
            alias && `${t("sg.alias")}: ${alias}`,
          ].filter(Boolean);
          const quickCopy = [
            alias && `<button type="button" class="btn sm" data-copy-text="${esc(alias)}">${esc(t("sg.copyAlias"))}</button>`,
            r.file_path && `<button type="button" class="btn sm" data-copy-text="${esc(r.file_path)}" title="${esc(r.file_path)}">${esc(t("sg.copyPath"))}</button>`,
          ].filter(Boolean).join("");
          return `<tr><th scope="row"><div>${esc(r.label)}</div><div class="muted small mono">${esc(r.file_name)}</div>${quickCopy ? `<div class="sig-quick-copy">${quickCopy}</div>` : ""}</th>
            <td class="small">${esc(t("sg.kind." + r.kind))}${detail.length ? `<div class="muted">${detail.map(esc).join("<br>")}</div>` : ""}${pwBlock}</td>
            <td class="small">${fp ? `<span class="mono fp" title="SHA-256">${esc(fp)}</span>
              <button class="btn sm" data-copy-fp="${esc(fp)}">${esc(t("sg.copy"))}</button>` : "—"}
              ${r.used_by.length ? `<div class="muted">${esc(t("sg.usedBy", { apps: r.used_by.join("、") }))}</div>` : ""}</td>
            <td>${exp}</td>
            <td><div class="row" style="gap:6px"><button class="btn sm" data-sig-rename="${esc(r.id)}">${esc(t("apps.edit"))}</button>
              <button class="btn sm" data-sig-del="${esc(r.id)}">${esc(t("cr.delete"))}</button></div></td></tr>`;
        })
        .join("");
      return `<section class="card stack">
        <div class="sig-section-head">
          <div class="row" style="align-items:center;gap:8px"><h2 style="margin:0">${esc(t(titleKey))}</h2><span class="sig-count">${list.length}</span></div>
          <label class="btn sm" for="sig-file">${ICON.plus}&nbsp;${esc(t("sg.add"))}</label>
        </div>
        ${list.length
          ? `<div class="tablewrap"><table class="t" style="min-width:780px"><thead><tr>
              <th style="width:22%">${esc(t("sg.colName"))}</th><th style="width:24%">${esc(t("sg.colKind"))}</th><th>${esc(t("sg.colFp"))}</th>
              <th style="width:15%">${esc(t("sg.colExp"))}</th><th style="width:140px">${esc(t("col.action"))}</th></tr></thead><tbody>${rows}</tbody></table></div>`
          : `<label class="drop sig-drop-compact" for="sig-file" id="sig-drop">
              <span class="drop-ico">${ICON.upload}</span><span class="drop-t">${esc(t("sg.dropHere"))}</span>
              <span class="muted small">${esc(t(typesKey))}</span></label>`}
      </section>`;
    };

    const renderAppleCloudCard = () => {
      const as = state.appleSign;
      let body = "";
      if (as.busy) {
        body = `<div class="muted small">${esc(t("sg.appleLoading"))}</div>`;
      } else if (as.error) {
        body = `<div class="bad small">${esc(as.error)}</div>`;
      } else if (as.loaded && as.data) {
        const d = as.data;
        const tab = as.tab || "certs";
        const appleEnum = (prefix, raw) => (raw ? state.strings[`${prefix}.${raw}`] || raw : "—");
        const tabs = `<div class="seg" role="radiogroup">
          <button type="button" data-apple-tab="certs" class="${tab === "certs" ? "on" : ""}">${esc(t("sg.appleTabCerts"))} (${d.certificates.length})</button>
          <button type="button" data-apple-tab="bundles" class="${tab === "bundles" ? "on" : ""}">${esc(t("sg.appleTabBundles"))} (${d.bundle_ids.length})</button>
          <button type="button" data-apple-tab="profiles" class="${tab === "profiles" ? "on" : ""}">${esc(t("sg.appleTabProfiles"))} (${d.profiles.length})</button>
          <button type="button" data-apple-tab="devices" class="${tab === "devices" ? "on" : ""}">${esc(t("sg.appleTabDevices"))} (${d.devices.length})</button>
        </div>`;
        if (tab === "certs") {
          const cRows = d.certificates.map((c) => `<tr>
            <th scope="row"><div>${esc(c.display_name || c.name)}</div><div class="muted small mono">${esc(c.serial_number || c.id)}</div></th>
            <td class="small">${esc(appleEnum("sg.appleCertType", c.certificate_type))}</td>
            <td class="small">${esc((c.expiration_date || "—").slice(0, 10))}</td>
            <td><button type="button" class="btn sm" data-apple-cert-revoke="${esc(c.id)}" data-apple-cert-name="${esc(c.display_name || c.name)}">${esc(t("sg.appleRevoke"))}</button></td>
          </tr>`).join("");
          body = `${tabs}
            <form id="apple-cert-form" class="sig-form-bar">
              <label class="field" style="max-width:220px"><span>${esc(t("sg.appleCertType"))}</span>
                <select name="cert_type">
                  <option value="DISTRIBUTION">${esc(appleEnum("sg.appleCertType", "DISTRIBUTION"))}</option>
                  <option value="DEVELOPMENT">${esc(appleEnum("sg.appleCertType", "DEVELOPMENT"))}</option>
                  <option value="IOS_DISTRIBUTION">${esc(appleEnum("sg.appleCertType", "IOS_DISTRIBUTION"))}</option>
                  <option value="IOS_DEVELOPMENT">${esc(appleEnum("sg.appleCertType", "IOS_DEVELOPMENT"))}</option>
                  <option value="MAC_APP_DISTRIBUTION">${esc(appleEnum("sg.appleCertType", "MAC_APP_DISTRIBUTION"))}</option>
                </select></label>
              <label class="field" style="max-width:190px"><span>${esc(t("sg.appleCertCn"))}</span><input type="text" name="common_name" value="AppRecch Signing" required></label>
              <label class="field" style="max-width:160px"><span>${esc(t("sg.appleCertPw"))}</span><input type="password" name="password" placeholder="apprecch" autocomplete="off"></label>
              <button class="btn primary">${esc(t("sg.appleCertCreateBtn"))}</button>
            </form>
            ${cRows ? `<div class="tablewrap"><table class="t"><tbody>${cRows}</tbody></table></div>` : `<div class="muted small">${esc(t("sg.appleEmpty"))}</div>`}`;
        } else if (tab === "bundles") {
          const bRows = d.bundle_ids.map((b) => `<tr>
            <th scope="row"><div class="mono">${esc(b.identifier)}</div><div class="muted small">${esc(b.name)}</div></th>
            <td class="small">${esc(appleEnum("sg.applePlatform", b.platform))}</td>
            <td class="muted small mono">${esc(b.id)}</td>
            <td><button type="button" class="btn sm" data-apple-bundle-del="${esc(b.id)}" data-apple-bundle-name="${esc(b.identifier)}">${esc(t("cr.delete"))}</button></td>
          </tr>`).join("");
          body = `${tabs}
            <form id="apple-bundle-form" class="sig-form-bar">
              <label class="field" style="max-width:200px"><span>${esc(t("sg.appleBundleName"))}</span><input type="text" name="name" placeholder="${esc(t("sg.appleBundleNamePh"))}" required></label>
              <label class="field" style="max-width:260px"><span>${esc(t("sg.appleBundleIdent"))}</span><input type="text" name="identifier" class="mono" placeholder="com.example.myapp" required></label>
              <label class="field" style="max-width:160px"><span>${esc(t("sg.appleBundlePlatform"))}</span>
                <select name="platform">
                  <option value="IOS">${esc(appleEnum("sg.applePlatform", "IOS"))}</option>
                  <option value="MAC_OS">${esc(appleEnum("sg.applePlatform", "MAC_OS"))}</option>
                  <option value="UNIVERSAL">${esc(appleEnum("sg.applePlatform", "UNIVERSAL"))}</option>
                </select></label>
              <button class="btn primary">${esc(t("sg.appleBundleCreateBtn"))}</button>
            </form>
            ${bRows ? `<div class="tablewrap"><table class="t"><tbody>${bRows}</tbody></table></div>` : `<div class="muted small">${esc(t("sg.appleEmpty"))}</div>`}`;
        } else if (tab === "profiles") {
          const pRows = d.profiles.map((pr) => `<tr>
            <th scope="row"><div>${esc(pr.name)}</div><div class="muted small mono">${esc(pr.uuid || pr.id)}</div></th>
            <td class="small">${esc(appleEnum("sg.appleProfileType", pr.profile_type))}</td>
            <td><span class="pill ${pr.profile_state === "ACTIVE" ? "s-live" : "s-rejected"}">${esc(appleEnum("sg.appleProfileState", pr.profile_state))}</span></td>
            <td class="small">${esc((pr.expiration_date || "—").slice(0, 10))}</td>
            <td><div class="row" style="gap:6px">
              <button type="button" class="btn sm" data-apple-prof-dl="${esc(pr.id)}">${esc(t("sg.appleProfileDownload"))}</button>
              <button type="button" class="btn sm" data-apple-prof-del="${esc(pr.id)}">${esc(t("cr.delete"))}</button>
            </div></td>
          </tr>`).join("");
          const bOpts = d.bundle_ids.map((b) => `<option value="${esc(b.id)}">${esc(b.identifier)} (${esc(b.name)})</option>`).join("");
          const cOpts = d.certificates.map((c) => `<option value="${esc(c.id)}">${esc(c.display_name || c.name)} (${esc(appleEnum("sg.appleCertType", c.certificate_type))})</option>`).join("");
          body = `${tabs}
            ${bOpts && cOpts ? `<form id="apple-profile-form" class="sig-form-bar">
              <label class="field" style="max-width:190px"><span>${esc(t("sg.appleProfileName"))}</span><input type="text" name="name" placeholder="${esc(t("sg.appleProfileNamePh"))}" required></label>
              <label class="field" style="max-width:190px"><span>${esc(t("sg.appleProfileType"))}</span>
                <select name="profile_type">
                  <option value="IOS_APP_STORE">${esc(appleEnum("sg.appleProfileType", "IOS_APP_STORE"))}</option>
                  <option value="IOS_APP_DEVELOPMENT">${esc(appleEnum("sg.appleProfileType", "IOS_APP_DEVELOPMENT"))}</option>
                  <option value="IOS_APP_ADHOC">${esc(appleEnum("sg.appleProfileType", "IOS_APP_ADHOC"))}</option>
                  <option value="MAC_APP_STORE">${esc(appleEnum("sg.appleProfileType", "MAC_APP_STORE"))}</option>
                </select></label>
              <label class="field" style="max-width:210px"><span>${esc(t("sg.appleBundleId"))}</span><select name="bundle_id">${bOpts}</select></label>
              <label class="field" style="max-width:210px"><span>${esc(t("sg.applePickCert"))}</span><select name="cert_id">${cOpts}</select></label>
              <button class="btn primary">${esc(t("sg.appleProfileCreateBtn"))}</button>
            </form>` : `<div class="muted small">${esc(t("sg.appleNeedBundleOrCert"))}</div>`}
            ${pRows ? `<div class="tablewrap"><table class="t"><tbody>${pRows}</tbody></table></div>` : `<div class="muted small">${esc(t("sg.appleEmpty"))}</div>`}`;
        } else {
          const dRows = d.devices.map((dev) => `<tr>
            <th scope="row">${esc(dev.name)}</th>
            <td class="mono small">${esc(dev.udid)}</td>
            <td class="small">${esc(appleEnum("sg.applePlatform", dev.platform))}</td>
            <td><span class="pill ${dev.status === "ENABLED" ? "s-live" : "s-unknown"}">${esc(appleEnum("sg.appleDeviceStatus", dev.status))}</span></td>
          </tr>`).join("");
          body = `${tabs}
            <form id="apple-dev-form" class="sig-form-bar">
              <label class="field" style="max-width:180px"><span>${esc(t("sg.appleDeviceName"))}</span><input type="text" name="name" placeholder="iPhone 16" required></label>
              <label class="field" style="max-width:280px"><span>${esc(t("sg.appleDeviceUdid"))}</span><input type="text" name="udid" class="mono" required></label>
              <label class="field" style="max-width:140px"><span>${esc(t("sg.appleBundlePlatform"))}</span><select name="platform"><option value="IOS">${esc(appleEnum("sg.applePlatform", "IOS"))}</option><option value="MAC_OS">${esc(appleEnum("sg.applePlatform", "MAC_OS"))}</option></select></label>
              <button class="btn primary">${esc(t("sg.appleDeviceRegBtn"))}</button>
            </form>
            ${dRows ? `<div class="tablewrap"><table class="t"><tbody>${dRows}</tbody></table></div>` : `<div class="muted small">${esc(t("sg.appleEmpty"))}</div>`}`;
        }
      }
      return `<section class="card stack">
        <div class="sig-section-head">
          <div><h2 style="margin:0">${esc(t("sg.appleTitle"))}</h2><div class="muted small">${esc(t("sg.appleSub"))}</div></div>
          <button type="button" class="btn" id="apple-sign-load" ${as.busy ? "disabled" : ""}>${esc(as.loaded ? t("sg.appleRefresh") : t("sg.appleLoad"))}</button>
        </div>
        ${body}
      </section>`;
    };

    const renderHarmonyCsrCard = () => `<section class="card stack">
      <div class="sig-section-head">
        <div><h2 style="margin:0">${esc(t("sg.harmonyTitle"))}</h2><div class="muted small">${esc(t("sg.harmonySub"))}</div></div>
        <a href="#" class="btn sm ext-link" data-open-url="https://developer.huawei.com/consumer/cn/service/josp/agc/index.html">${esc(t("sg.harmonyOpenAgc"))} ↗</a>
      </div>
      <form id="harmony-csr-form" class="sig-form-bar">
        <label class="field" style="max-width:220px"><span>${esc(t("sg.harmonyCn"))}</span><input type="text" name="common_name" value="harmony_release" required></label>
        <label class="field" style="max-width:240px"><span>${esc(t("sg.harmonyOrg"))}</span><input type="text" name="org" placeholder="Company"></label>
        <button class="btn primary">${esc(t("sg.harmonyGenBtn"))}</button>
      </form>
      ${state.harmonyCsr ? `<div class="notice small mono wrap">${esc(t("sg.harmonyDone", { key: state.harmonyCsr.key_path, csr: state.harmonyCsr.csr_path }))}</div>` : ""}
    </section>`;

    const activeSoon = soonByPlat[activeTab];
    let tabContent = "";
    if (activeTab === "android") {
      tabContent = `
        ${renderVaultCard(byPlat.android, "sg.vaultAndroid", "sg.typesAndroid")}
        <section class="card"><h2>${esc(t("sg.where"))}</h2><ul class="list"><li>${esc(t("sg.where1"))}</li><li>${esc(t("sg.where2"))}</li></ul></section>`;
    } else if (activeTab === "harmony") {
      tabContent = `
        ${renderHarmonyCsrCard()}
        ${renderVaultCard(byPlat.harmony, "sg.vaultHarmony", "sg.typesHarmony")}`;
    } else {
      tabContent = `
        ${renderAppleCloudCard()}
        ${renderVaultCard(byPlat.apple, "sg.vaultApple", "sg.typesApple")}`;
    }

    const platTabs = [
      { id: "android", label: t("sg.tabAndroid"), count: byPlat.android.length, warn: soonByPlat.android.length > 0 },
      { id: "harmony", label: t("sg.tabHarmony"), count: byPlat.harmony.length, warn: soonByPlat.harmony.length > 0 },
      { id: "apple", label: t("sg.tabApple"), count: byPlat.apple.length, warn: soonByPlat.apple.length > 0 },
    ];

    return `
      <div class="head"><div><h1>${esc(t("sg.title"))}</h1><div class="muted">${esc(t("sg.sub"))}</div></div>
        <label class="btn primary" for="sig-file">${ICON.plus}&nbsp;${esc(t("sg.add"))}</label>
        <input type="file" id="sig-file" hidden accept=".jks,.keystore,.p12,.pfx,.mobileprovision,.provisionprofile,.p7b,.p8,.json,.cer,.crt,.pem,.der"></div>
      <div class="sig-tabs" role="tablist">
        ${platTabs.map((pt) => `<button type="button" role="tab" aria-selected="${activeTab === pt.id}" class="sig-tab${activeTab === pt.id ? " on" : ""}" data-sig-tab="${pt.id}">
          <span>${esc(pt.label)}</span>
          <span class="sig-tab-count">${pt.count}</span>
          ${pt.warn ? `<span class="sig-tab-dot" aria-hidden="true"></span>` : ""}
        </button>`).join("")}
      </div>
      ${pending}
      ${activeSoon.length ? `<div class="alert warn"><div class="t1">${esc(t("sg.soon", { n: activeSoon.length }))}</div>
        <div class="small">${activeSoon.map((r) => esc(r.label) + " · " + esc(r.days_left < 0 ? t("sg.expired") : t("sg.daysLeft", { n: r.days_left }))).join("<br>")}</div></div>` : ""}
      <div class="stack">${tabContent}</div>
      <div class="muted small" style="margin-top:8px">${esc(t("sg.privacy"))}</div>`;
  },

  async backup() {
    try {
      state.dests = await invoke("backup_destinations");
    } catch {}
    const client = clientName(currentClient());
    return `
      <div class="head"><div><h1>${esc(t("nav.backup"))}</h1><p class="sub">${esc(t("bk.pageSub", { client }))}</p></div></div>
      <div class="backup-grid">
        <form class="card stack" id="bk-export-form">
          <div><h2>${esc(t("bk.exportTitle"))}</h2><p class="muted small">${esc(t("privacy.archive"))}</p></div>
          <label class="field"><span>${esc(t("cr.pass"))}</span><input type="password" name="p1" minlength="8" required autocomplete="new-password"></label>
          <label class="field"><span>${esc(t("cr.pass2"))}</span><input type="password" name="p2" minlength="8" required autocomplete="new-password"></label>
          <div class="muted small">${esc(t("cr.exportNote"))}</div>
          <div class="row"><button class="btn primary">${esc(t("cr.exportDo"))}</button></div>
          <div data-result></div>
        </form>
        <form class="card stack" id="bk-import-form">
          <div><h2>${esc(t("bk.importTitle"))}</h2><p class="muted small">${esc(t("bk.importSub", { client }))}</p></div>
          <div class="field"><span>${esc(t("bk.file"))}</span><div class="row"><input type="file" id="bk-import-file" accept=".age,.txt" hidden><button type="button" class="btn" id="bk-import-pick">${esc(t("bk.pickFile"))}</button><span class="muted small" id="bk-import-name">${esc(t("bk.noFile"))}</span></div></div>
          <label class="field"><span>${esc(t("cr.passOne"))}</span><input type="password" name="p1" required autocomplete="off"></label>
          <div class="muted small">${esc(t("cr.importNote"))}</div>
          <div class="row"><button class="btn primary">${esc(t("bk.restore"))}</button></div>
          <div data-result></div>
        </form>
      </div>
      ${destCard()}
      <section class="card"><h2>${esc(t("sg.where"))}</h2><ul class="list"><li>${esc(t("sg.where1"))}</li><li>${esc(t("sg.where2"))}</li></ul></section>`;
  },

  async listings() {
    const app = currentApp();
    if (!app) return noAppCard();
    const tab = state.listingsTab === "copy" ? "copy" : "media";
    let body = "";
    if (tab === "media") {
      const mm = ensureMediaState(app);
      if (!mm.view) mm.view = await invoke("media_load", { app: app.id }).catch(() => null);
      body = mediaCard(app);
    } else {
      const desc = getDesc();
      const results = desc ? await invoke("check_short_description", { text: desc, stores: app.stores.length ? app.stores : null }) : [];
      const rows = results
        .map((r) => {
          const cls = r.level === "pass" ? "ok" : r.level === "fail" ? "bad" : "muted";
          return `<tr><th scope="row">${esc(zh() ? r.store_zh : r.store_en)}</th><td>${esc(zh() ? r.rule_zh : r.rule_en)}</td>
            <td class="${cls}">${esc(zh() ? r.message_zh : r.message_en)}</td></tr>`;
        })
        .join("");
      body = `${metaCard(app)}
        <details class="card fold" data-fold="short-desc" ${foldOpen("short-desc")}>
          <summary style="font-weight:600">${esc(t("li.field"))}</summary>
          <div class="stack" style="margin-top:12px">
            <input type="text" id="short-desc" value="${esc(desc)}" placeholder="${esc(t("li.placeholder"))}">
            <div class="tablewrap"><table class="t"><thead><tr><th>${esc(t("col.store"))}</th><th>${esc(t("li.rule"))}</th><th>${esc(
              t("li.check")
            )}</th></tr></thead><tbody id="li-rows">${rows}</tbody></table></div>
          </div>
        </details>`;
    }
    return `
      <div class="head">
        <div><h1>${esc(t("li.title"))}</h1><div class="muted">${esc(t("li.sub", { app: app.name }))}</div></div>
        <div class="seg" role="tablist" id="listings-tabs">
          <button type="button" role="tab" class="${tab === "media" ? "on" : ""}" aria-selected="${tab === "media"}" data-li-tab="media">${esc(t("li.tab.media"))}</button>
          <button type="button" role="tab" class="${tab === "copy" ? "on" : ""}" aria-selected="${tab === "copy"}" data-li-tab="copy">${esc(t("li.tab.copy"))}</button>
        </div>
      </div>
      ${body}`;
  },

  async clients() {
    state.clients = await invoke("list_clients");
    const e = state.clientEdit;
    const form = e
      ? `<section class="card stack" id="client-editor"><h2 style="margin:0">${esc(e.id ? t("client.editTitle") : t("client.add"))}</h2>
        <form id="client-form" class="stack">
          <label class="field"><span>${esc(t("client.name"))}</span><input type="text" name="name" value="${esc(e.name)}" ${e.id === "default" ? "" : "required"} maxlength="60" autocomplete="off" placeholder="${esc(t("client.namePh"))}"></label>
          <label class="field"><span>${esc(t("client.note"))}</span><input type="text" name="note" value="${esc(e.note)}" maxlength="200" autocomplete="off" placeholder="${esc(t("apps.optional"))}"></label>
          <div class="row"><button class="btn primary">${esc(t("apps.save"))}</button><button type="button" class="btn" id="client-cancel">${esc(t("cr.cancel"))}</button></div>
        </form></section>`
      : "";
    const cards = state.clients.clients
      .map((c) => {
        const cur = c.id === state.clients.current;
        return `<article class="appcard${cur ? " cur" : ""}">
          <div><div class="appcard-name">${esc(clientName(c))}</div>${cur ? `<span class="tag s-live">${esc(t("apps.current"))}</span>` : ""}</div>
          ${c.note ? `<div class="muted small">${esc(c.note)}</div>` : ""}
          <div class="muted small">${esc(t("client.apps", { n: c.apps }))}</div>
          <div class="row" style="gap:6px;margin-top:auto">
            ${cur ? "" : `<button class="btn sm" data-use-client="${esc(c.id)}">${esc(t("apps.use"))}</button>`}
            <button class="btn sm" data-edit-client="${esc(c.id)}">${esc(t("apps.edit"))}</button>
            ${state.clients.clients.length > 1 ? `<button class="btn sm" data-del-client="${esc(c.id)}">${esc(t("cr.delete"))}</button>` : ""}
          </div></article>`;
      })
      .join("");
    return `<div class="head"><div><h1>${esc(t("client.title"))}</h1><div class="muted">${esc(t("client.sub"))}</div></div>
        <button class="btn primary" id="client-add">${ICON.plus}&nbsp;${esc(t("client.add"))}</button></div>
      ${form}<div class="appgrid">${cards}</div>
      <div class="muted small">${esc(t("client.deleteNote"))}</div>`;
  },

  async miniprogram() {
    if (!state.mp.loaded) {
      const mp=state.mp, epoch=clientEpoch;
      const [items, env] = await Promise.all([
        invoke("mp_list"),
        invoke("mp_env").catch(() => null),
      ]);
      if (mp!==state.mp || epoch!==clientEpoch) return "";
      for (const id of Object.keys(mp.results)) {
        const current=items.find(m=>m.id===id), prior=mp.items.find(m=>m.id===id);
        const result=mp.results[id], latest=current?.history?.[0];
        const isReceipt=latest?.via==="desktop" && latest.operation==="upload" &&
          latest.version===result.version && latest.at===result.uploaded_at && (latest.state==="uploaded")===result.ok;
        if (!current || (!isReceipt && JSON.stringify(current.history)!==JSON.stringify(prior?.history))) delete mp.results[id];
      }
      state.mp.items = items;
      state.mp.env = env;
      state.mp.loaded = true;
      const b = $("#badge-mp");
      if (b) { b.hidden = !items.length; b.textContent = String(items.length); }
    }
    const MP_META = {
      wechat: { label: t("mp.plat.wechat"), short: zh() ? "微" : "WX", color: "#07C160", keyLabel: t("mp.keyWechat"), keyHint: t("mp.keyWechatHint") },
      alipay: { label: t("mp.plat.alipay"), short: zh() ? "支" : "AP", color: "#1677FF", keyLabel: t("mp.keyAlipay"), keyHint: t("mp.keyAlipayHint") },
      douyin: { label: t("mp.plat.douyin"), short: zh() ? "抖" : "DY", color: "#111827", keyLabel: t("mp.keyDouyin"), keyHint: t("mp.keyDouyinHint") },
    };
    const env = state.mp.env || {};
    const envChip = (label, ok, sub) => `<span class="pill ${ok ? "s-live" : "s-unknown"}" title="${esc(sub || "")}">${esc(label)}${sub ? " · " + esc(sub) : ""}</span>`;
    const envBar = `<div class="banner"><span class="muted small">${esc(t("mp.envLabel"))}</span>
      ${envChip("Node.js", !!env.node, env.node ? "OK" : t("mp.envMissing"))}
      ${envChip("miniprogram-ci", !!env.miniprogram_ci, env.miniprogram_ci ? "CLI" : t("mp.envMissing"))}
      ${envChip("minidev", !!env.minidev, env.minidev ? "CLI" : t("mp.envMissing"))}
      ${envChip("tma", !!env.tma, env.tma ? "CLI" : t("mp.envOptional"))}</div>`;

    const ed = state.mp.edit;
    const ins = state.mp.editInspect;
    let editor = "";
    if (ed) {
      const pm = MP_META[ed.platform] || MP_META.wechat;
      const hasSavedKey = ed.id ? state.mp.items.find((x) => x.id === ed.id)?.key_configured : false;
      const detNote = ins?.exists
        ? `<div class="notice small">${esc(t("mp.detectedSummary", { version: ins.version || "—", source: ins.version_source || "—", dir: ins.upload_dir || ed.project_dir }))}</div>`
        : ed.project_dir && ins && !ins.exists
        ? `<div class="alert warn small">${esc(t("mp.dirMissing"))}</div>`
        : "";
      editor = `<form class="card stack" id="mp-form">
        <div class="row" style="justify-content:space-between"><h2 style="margin:0">${esc(ed.id ? t("mp.editTitle") : t("mp.addTitle"))}</h2></div>
        <div class="field" style="max-width:none">
          <span>${esc(t("mp.projectDir"))}</span>
          <div class="row" style="gap:8px">
            <input type="text" name="project_dir" id="mp-dir-input" value="${esc(ed.project_dir)}" placeholder="/Users/.../my-miniprogram" style="flex:1;min-width:260px" required>
            <button type="button" class="btn" id="mp-pick-dir">${esc(t("mp.pickDir"))}</button>
          </div>
        </div>
        ${detNote}
        <div class="grid3">
          <label class="field"><span>${esc(t("mp.platform"))}</span>
            <select name="platform" id="mp-plat-select">
              ${["wechat", "alipay", "douyin"].map((p) => `<option value="${p}" ${ed.platform === p ? "selected" : ""}>${esc(MP_META[p].label)}</option>`).join("")}
            </select>
          </label>
          <label class="field"><span>${esc(t("mp.name"))}</span><input type="text" name="name" value="${esc(ed.name)}" required></label>
          <label class="field"><span>AppID</span><input type="text" name="app_id" class="mono" value="${esc(ed.app_id)}" placeholder="wx..." spellcheck="false" autocomplete="off"></label>
        </div>
        <div class="grid2">
          <label class="field"><span>${esc(t("mp.uploadDir"))}</span><input type="text" name="upload_dir" class="mono" value="${esc(ed.upload_dir || "")}" placeholder="${esc(t("mp.uploadDirHint"))}" spellcheck="false"></label>
          ${ed.platform === "wechat" ? `<label class="field"><span>${esc(t("mp.robot"))}</span><input type="text" name="robot" class="mono" value="${esc(ed.robot || 1)}" placeholder="1-30"></label>` : "<div></div>"}
        </div>
        ${ed.platform !== "douyin" ? `<label class="field" style="max-width:none">
          <div class="row" style="justify-content:space-between"><span>${esc(pm.keyLabel)}</span><button type="button" class="btn sm" id="mp-pick-key">${esc(t("mp.pickKeyFile"))}</button></div>
          <textarea name="private_key" id="mp-key-input" class="mono" rows="4" spellcheck="false" autocomplete="off" placeholder="${esc(hasSavedKey ? t("cr.keepBlank") : pm.keyHint)}"></textarea>
        </label>` : `<div class="muted small">${esc(pm.keyHint)}</div>`}
        ${ed.platform === "wechat" ? `<label class="row small">
          <input type="checkbox" name="mcp_upload" ${ed.mcp_upload ? "checked" : ""}>
          <span>${esc(t("mp.allowMcp"))}</span></label>` : ""}
        <div class="row">
          <button type="submit" class="btn primary">${esc(t("push.save"))}</button>
          <button type="button" class="btn" id="mp-cancel">${esc(t("cr.cancel"))}</button>
        </div>
      </form>`;
    }

    const fmtTime = (sec) => (sec ? new Date(sec * 1000).toLocaleString(state.lang) : "—");
    const cards = state.mp.items
      .map((m) => {
        const pm = MP_META[m.platform] || MP_META.wechat;
        const det = m.detected || {};
        const draft = state.mp.drafts[m.id] || {
          version: det.version || m.last_upload?.version || "1.0.0",
          desc: "",
        };
        const busy = state.mp.busyId === m.id;
        const blocked = [];
        if (state.privacy.locked) blocked.push(t("priv.locked"));
        if (state.privacy.network.offline) blocked.push(t("priv.offline"));
        if (m.platform==="wechat" && !env.node) blocked.push("Node.js · "+t("mp.envMissing"));
        const needsKey=m.platform==="wechat" && !state.privacy.locked && !m.key_configured;
        if (m.platform==="wechat" && !env.miniprogram_ci) blocked.push("npm i -g miniprogram-ci");
        if (m.platform==="alipay" && !env.minidev) blocked.push("npm i -g minidev");
        if (m.platform==="douyin" && !env.tma) blocked.push(t("mp.keyDouyinHint"));
        const disabled = state.mp.busyId || !det.exists || needsKey || blocked.length ? "disabled" : "";
        const res = state.mp.results[m.id];
        const verBadge = det.version
          ? `<span class="tag s-live">${esc(t("mp.localVer", { v: det.version }))}${det.version_source ? ` · ${esc(det.version_source)}` : ""}</span>`
          : `<span class="tag s-unknown">${esc(t("mp.noVerDetected"))}</span>`;
        const keyBadge =
          m.platform === "douyin"
            ? `<span class="tag s-unknown">CLI</span>`
            : state.privacy.locked ? ""
            : m.key_configured
            ? `<span class="tag s-live">${esc(t("mp.keyOk"))}</span>`
            : needsKey ? `<button type="button" data-mp-edit="${esc(m.id)}" class="btn sm">${esc(t("mp.keyMissing"))} · ${esc(t("apps.edit"))}</button>`
            : "";
        const lastLine = m.last_upload
          ? `<div class="muted small">${esc(t("mp.lastUpload", { v: m.last_upload.version, time: fmtTime(m.last_upload.uploaded_at), status: m.last_upload.ok ? t("mp.ok") : t("mp.fail") }))}</div>`
          : "";
        let resBox = "";
        if (res) {
          if (res.qr_data_url) {
            resBox = `<div class="notice stack" style="gap:10px">
              <div class="row" style="justify-content:space-between"><b>${esc(t("mp.previewReady"))}</b><button type="button" class="btn sm" data-mp-clear-res="${esc(m.id)}">${esc(t("cr.cancel"))}</button></div>
              <div class="row" style="align-items:center;gap:14px">
                <img src="${esc(res.qr_data_url)}" alt="QR" style="width:148px;height:148px;border-radius:8px;background:#fff;padding:6px;border:1px solid var(--line)">
                <div class="muted small">${esc(t("mp.previewHint"))}</div>
              </div>
            </div>`;
          } else {
            resBox = `<div class="alert ${res.ok ? "ok" : ""}">
              <div>
                <div class="t1">${esc(res.ok ? t("mp.uploadOk", { v: res.version }) : t("mp.uploadFail"))}</div>
                ${!res.ok ? `<div class="muted small">${esc(res.output)}</div>` : ""}
              </div>
              <div class="row" style="gap:6px">
                <button type="button" class="btn sm" data-mp-clear-res="${esc(m.id)}">×</button>
              </div>
            </div>
            ${res.output ? `<details class="fold small"><summary>${esc(t("mp.cliLog"))}</summary><pre class="code" style="margin-top:6px;max-height:220px;overflow:auto">${esc(res.output)}</pre></details>` : ""}`;
          }
        }
        return `<article class="card stack" style="gap:12px" data-mp-card="${esc(m.id)}">
          <div class="row" style="justify-content:space-between;align-items:flex-start">
            <div class="row" style="gap:10px;align-items:center">
              <span class="store-badge lg" style="background:${pm.color}">${esc(pm.short)}</span>
              <div>
                <div class="row" style="gap:8px;align-items:center">
                  <strong style="font-size:15px">${esc(m.name)}</strong>
                  <span class="muted small">${esc(pm.label)}</span>
                  ${verBadge}
                  ${keyBadge}
                  ${m.mcp_upload ? `<span class="tag s-live">MCP · ${esc(t("mp.uploadBtn"))}</span>` : ""}
                </div>
                <div class="muted small mono" style="margin-top:2px">${esc(m.app_id || "—")} · ${esc(m.upload_dir || det.upload_dir || m.project_dir)}</div>
              </div>
            </div>
            <div class="row" style="gap:6px">
              ${m.platform==="wechat" ? `<a class="btn sm ext-link" data-open-url="${esc(m.versions_url)}" href="#">${esc(t("mp.goPublish"))} ↗</a>` : ""}
              <a href="#" class="btn sm ext-link" data-open-url="${esc(m.console_url)}">${esc(t("mp.openConsole"))} ↗</a>
              <button type="button" class="btn sm" data-mp-edit="${esc(m.id)}">${esc(t("apps.edit"))}</button>
              <button type="button" class="btn sm" data-mp-del="${esc(m.id)}">${esc(t("cr.delete"))}</button>
            </div>
          </div>
          ${!det.exists ? `<div class="alert warn small">${esc(t("mp.dirMissing"))}</div>` : ""}
          ${blocked.length ? `<div class="notice small">${esc(blocked.join(" · "))}</div>` : ""}
          <div class="row" style="gap:8px;align-items:center">
            <input type="text" class="mono" style="width:130px" data-mp-ver="${esc(m.id)}" value="${esc(draft.version)}" placeholder="1.0.0" ${busy ? "disabled" : ""}>
            <button type="button" class="btn sm" data-mp-bump="${esc(m.id)}" title="${esc(t("mp.bumpTitle"))}" ${busy ? "disabled" : ""}>+0.0.1</button>
            <input type="text" style="flex:1;min-width:180px" data-mp-desc="${esc(m.id)}" value="${esc(draft.desc)}" placeholder="${esc(t("mp.descPlaceholder"))}" ${busy ? "disabled" : ""}>
            <button type="button" class="btn primary" data-mp-upload="${esc(m.id)}" ${disabled}>${esc(busy ? t("mp.uploading") : t("mp.uploadBtn"))}</button>
            ${m.platform === "wechat" ? `<button type="button" class="btn" data-mp-preview="${esc(m.id)}" ${disabled}>${esc(t("mp.previewBtn"))}</button>` : ""}
          </div>
          <div class="row muted small" style="justify-content:space-between">
            <div>${det.modified_at ? esc(t("mp.dirUpdated", { time: fmtTime(det.modified_at) })) : ""}</div>
            ${lastLine}
          </div>
          ${resBox}
          ${miniHistory(m,fmtTime)}
        </article>`;
      })
      .join("");

    const empty = !state.mp.items.length && !ed
      ? `<div class="empty"><div class="empty-ico">${ICON.plus}</div><h1>${esc(t("mp.emptyTitle"))}</h1><p class="muted">${esc(t("mp.emptySub"))}</p><button type="button" class="btn primary" id="mp-add-empty">${esc(t("mp.add"))}</button></div>`
      : "";

    return `<div class="head"><div><h1>${esc(t("mp.title"))}</h1><div class="muted">${esc(t("mp.sub"))}</div></div>
        <div class="row">
          <button type="button" class="btn" id="mp-refresh">${esc(t("mp.refresh"))}</button>
          <button type="button" class="btn primary" id="mp-add">${ICON.plus}&nbsp;${esc(t("mp.add"))}</button>
        </div></div>
      ${envBar}
      ${editor}
      ${empty}
      <div class="stack">${cards}</div>`;
  },

  async ai() {
    const [cli, clients] = await Promise.all([invoke("cli_status"), invoke("mcp_clients")]);
    const configured = clients.filter(c => c.state === "added").map(c => c.name);
    // Absolute path, so the AI tool finds it whatever its PATH is.
    const cmd = cli.path || "apprecch";
    const q = (p) => (/\s/.test(p) ? `"${p}"` : p);
    const snippets = [
      ["Claude Code", `claude mcp add apprecch --scope user -- ${q(cmd)} mcp`],
      ["Codex", `codex mcp add apprecch -- ${q(cmd)} mcp`],
      ["Gemini CLI", `gemini mcp add -s user apprecch ${q(cmd)} mcp`],
      [t("mcp.otherTools"), JSON.stringify({ mcpServers: { apprecch: { command: cmd, args: ["mcp"] } } }, null, 2)],
    ]
      .map(
        ([name, code], idx) => `<div><div class="row" style="justify-content:space-between;margin-bottom:6px"><strong>${esc(name)}</strong>
          <button class="btn sm" data-copy="${idx}">${esc(t("set.copy"))}</button></div><pre class="code" id="snip-${idx}">${esc(code)}</pre></div>`
      )
      .join("");
    const prompts = [
      "ai.verify", "ai.mini", "ai.history", "ai.upload", "ai.check", "ai.cached", "ai.live",
    ].map((key, i) => `<article class="ai-prompt">
        <button type="button" data-copy="ask-${i}" class="btn sm" aria-describedby="snip-ask-${i}">${esc(t("set.copy"))}</button>
        <p id="snip-ask-${i}"><bdi class="mono small">${esc(t(key).split("\n")[0])}</bdi>
${esc(t(key).split("\n").slice(1).join("\n"))}</p>
      </article>`).join("");
    return `<div class="stack ai-page">
      <div class="head"><div><h1>${esc(t("set.mcp"))}</h1><p class="sub">${esc(t("set.mcpSub"))}</p></div>
        <button type="button" class="btn" id="ai-refresh">${esc(t("dash.refresh"))}</button>
      </div>
      <div class="ai-columns">
        <section class="card stack">
          <h2>${esc(t("mcp.oneClick"))}</h2>
            <div class="stack">
              <div class="${cli.path ? "notice" : "alert warn"} small" style="overflow-wrap:anywhere">${cli.path ? esc(t("mcp.cliFound", { path: cli.path })) : esc(t("mcp.cliMissing"))}
                ${cli.bundled && (!cli.path || cli.install_path) ? `<button class="btn sm primary" id="cli-install" data-dest="${esc(cli.install_path || "")}">${esc(t(cli.path ? "mcp.cliUpdate" : "mcp.cliInstall"))}</button>` : ""}
                ${!cli.path && !cli.bundled ? `<pre class="code">cargo install --path crates/cli</pre>` : ""}</div>
              <div class="muted small">${esc(t("mcp.oneClickSub"))}</div>
              <div class="mcp-list">${clients
                .map(
                  (c) => `<div class="mcp-row"><div style="min-width:0"><b>${esc(c.name)}</b><div class="muted small mono" style="overflow-wrap:anywhere">${esc(c.path)}</div>${c.error ? `<div class="bad small">${esc(c.error)}</div>` : ""}</div>
                  ${c.state === "added" ? `<span class="pill s-live">${esc(t("mcp.added"))}</span>` : c.state === "no_cli" || c.state === "unreadable" ? `<span class="pill s-unknown">${esc(t("mcp." + c.state))}</span>` : `<button class="btn sm" data-mcp="${esc(c.id)}">${esc(t(c.state === "no_config" ? "mcp.addNew" : "mcp.add"))}</button>`}</div>
                  ${state.mcpPlan?.client === c.id ? mcpPlanHtml(state.mcpPlan) : ""}`
                )
                .join("")}</div>
              <details><summary class="small">${esc(t("mcp.manual"))}</summary><div class="stack" style="margin-top:10px">${snippets}</div></details>
            </div>
        </section>
        <section class="card stack ai-guide">
          <h2>${esc(t("ai.guide"))}</h2>
          ${configured.length ? `<div class="small ai-ready"><strong>${esc(t("mcp.added"))}</strong> · <bdi>${esc(configured.join(" · "))}</bdi></div>` : ""}
          <p>${esc(t("ai.start"))}</p>
          <div class="notice small">${esc(t("ai.privacy"))}</div>
          ${prompts}
          <a class="small" href="#miniprogram">${esc(t("nav.miniprogram"))} →</a>
          <p class="muted small">${esc(t("ai.trouble"))}</p>
        </section>
      </div>
    </div>`;
  },

  async settings(param) {
    const tab = SETTINGS_TABS.some(([id]) => id === param) ? param : "general";
    state.privacy = await invoke("privacy_state");
    let body;
    if (tab === "general") {
      body = setCard("", setRow(t("set.theme"), setSeg("theme-pref", t("set.theme"), [
        ["system", t("set.themeSystem")], ["light", t("set.themeLight")], ["dark", t("set.themeDark")],
      ], localStorage.getItem("themePref") || "system")))
        + setCard(t("set.uiLang"), setSeg("lang-pref", t("set.uiLang"), [["system", t("set.follow")], ...state.languages.map((l) => [l.code, l.name])], localStorage.getItem("langPref") || "system"));
    } else if (tab === "refresh") {
      const watch = await invoke("get_watch").catch(() => null);
      body = (watch ? setCard(t("watch.title"), setRow(t("watch.on"), setSwitch('id="watch-on"', watch.enabled), t("watch.note"), "label")
        + setRow(t("watch.every"), setSeg("watch-min", t("watch.every"), [15, 30, 60, 180].map((m) => [m, t("watch.min", { n: m })]), watch.minutes))) : "")
        + setCard("", setRow(t("set.interval"), setSeg("interval", t("set.interval"), ["15", "30", "60", "off"].map((v) => [v, t(v === "off" ? "set.off" : "set.i" + v)]), localStorage.getItem("interval") || "15"), t("set.refreshNote")));
    } else if (tab === "network") body = networkSettings();
    else if (tab === "vault") body = vaultSettings();
    else body = aboutSettings(await invoke("license_text"));
    return `<div class="settings">
      <div class="head"><h1>${esc(t("set.title"))}</h1></div>
      <nav class="set-tabs" aria-label="${esc(t("set.title"))}">${SETTINGS_TABS
        .map(([id, key]) => `<a href="#settings/${id}"${id === tab ? ' aria-current="page"' : ""}>${esc(t(key))}</a>`).join("")}</nav>
      <div class="stack">${body}</div></div>`;
  },

  async push() {
    const app = currentApp();
    if (!state.push.channels.length) {
      try { state.push.channels = await invoke("push_channels"); } catch {}
    }
    if (app && state.push.app !== app.id) {
      state.push.app = app.id;
      state.push.editing = null;
      state.push.testChannel = null;
      state.push.testRes = null;
      state.push.exportText = null;
      try { state.push.statuses = await invoke("push_statuses", { app: app.id }); } catch { state.push.statuses = []; }
    }
    const statusMap = Object.fromEntries((state.push.statuses || []).map((s) => [s.id, s]));
    const groups = [
      { id: "android", title: t("push.group.android") },
      { id: "harmony", title: t("push.group.harmony") },
      { id: "ios", title: t("push.group.ios") },
      { id: "global", title: t("push.group.global") },
    ];
    const chName = (c) => (zh() ? c.name_zh : c.name_en);
    const chNote = (c) => c.fields.map((f) => (zh() ? f.label_zh : f.label_en)).join(" · ");
    const consoleLink = (c, cls) => c.console_url
      ? `<a class="${cls}" href="#" data-open-url="${esc(c.console_url)}">${esc(t("push.console"))} ↗</a>` : "";
    const editSpec = state.push.editing ? state.push.channels.find((c) => c.id === state.push.editing) : null;
    const testSpec = state.push.testChannel ? state.push.channels.find((c) => c.id === state.push.testChannel) : null;

    return `
      <div class="page stack">
        <header class="head">
          <div><h1>${esc(t("push.title"))}</h1><p class="sub">${esc(t("push.sub"))}</p></div>
          ${app ? `<div class="row" style="gap:8px;flex-wrap:wrap">
            <button class="btn" id="push-export-env">${esc(t("push.exportEnv"))}</button>
            <button class="btn" id="push-export-agc">${esc(t("push.exportAgc"))}</button>
          </div>` : ""}
        </header>
        ${!app ? `<section class="card"><div class="muted">${esc(t("push.noApp"))}</div></section>` : ""}
        ${app && state.push.exportText !== null ? `<section class="card stack">
          <div class="row" style="justify-content:space-between;align-items:center">
            <strong>${esc(state.push.exportKind === "agc" ? t("push.exportAgc") : t("push.exportEnv"))}</strong>
            <div class="row" style="gap:8px">
              <button class="btn primary" id="push-export-copy">${esc(t("privacy.copyPath"))}</button>
              <button class="btn" id="push-export-close">${esc(t("push.close"))}</button>
            </div>
          </div>
          <textarea class="mono small" rows="2" readonly style="width:100%">${esc(state.push.exportText)}</textarea>
        </section>` : ""}
        ${app && editSpec ? `<section class="card stack">
          <div class="row" style="justify-content:space-between;align-items:center">
            <strong>${esc(chName(editSpec))}</strong>
            ${consoleLink(editSpec, "small")}
          </div>
          <div class="muted small">${esc(chNote(editSpec))}</div>
          <form id="push-edit-form" class="stack" style="gap:10px">
            ${editSpec.fields.map((f) => {
              const label = zh() ? f.label_zh : f.label_en;
              const st = statusMap[editSpec.id];
              const isSecret = f.kind === "secret";
              const isFile = f.kind === "file";
              const hasVal = !!st && !st.missing.includes(f.key);
              const val = isSecret || isFile ? "" : (state.push.editPublic[f.key] || "");
              const ph = (isSecret || isFile) && hasVal ? t("push.secretPh") : (f.placeholder || "");
              if (isFile) {
                return `<label class="field"><span>${esc(label)}${f.optional ? ` <em class="muted small">(${esc(t("apps.optional"))})</em>` : ""}</span><textarea name="pf_${esc(f.key)}" rows="4" placeholder="${esc(ph)}" spellcheck="false">${esc(val)}</textarea></label>`;
              }
              return `<label class="field"><span>${esc(label)}${f.optional ? ` <em class="muted small">(${esc(t("apps.optional"))})</em>` : ""}</span><input type="${isSecret ? "password" : "text"}" name="pf_${esc(f.key)}" value="${esc(val)}" placeholder="${esc(ph)}" spellcheck="false" autocomplete="off"></label>`;
            }).join("")}
            <div class="row" style="gap:8px;justify-content:space-between">
              <div class="row" style="gap:8px">
                <button class="btn primary">${esc(t("push.save"))}</button>
                <button type="button" class="btn" id="push-edit-cancel">${esc(t("cr.cancel"))}</button>
              </div>
              ${statusMap[editSpec.id]?.configured ? `<button type="button" class="btn ghost" id="push-edit-del">${esc(t("push.delete"))}</button>` : ""}
            </div>
          </form>
        </section>` : ""}
        ${app && testSpec ? `<section class="card stack">
          <div class="row" style="justify-content:space-between;align-items:center">
            <strong>${esc(t("push.testTitle", { name: chName(testSpec) }))}</strong>
            <button type="button" class="btn" id="push-test-close">${esc(t("push.close"))}</button>
          </div>
          <form id="push-test-form" class="stack" style="gap:10px">
            <label class="field"><span>${esc(t("push.token"))}</span><input type="password" autocomplete="off" name="token" required placeholder="${esc(t("push.tokenPh"))}" spellcheck="false" autocomplete="off"></label>
            <div class="grid2">
              <label class="field"><span>${esc(t("push.msgTitle"))}</span><input type="text" name="title" value="AppRecch Push Test"></label>
              <label class="field"><span>${esc(t("push.msgBody"))}</span><input type="text" name="body" value="${esc(app.name)} 推送通道联调测试"></label>
            </div>
            ${testSpec.supports_validation ? `<label class="chk small"><input type="checkbox" name="validate_only"><span>${esc(t("push.validateOnly"))}</span></label>` : ""}
            <div class="row" style="gap:8px">
              <button class="btn primary" ${state.push.testBusy ? "disabled" : ""}>${esc(t(state.push.testBusy ? "push.sending" : "push.send"))}</button>
            </div>
          </form>
          ${state.push.testRes ? `<div class="notice ${state.push.testRes.ok ? "ok" : "err"} small">
            <div><strong>${esc(state.push.testRes.ok ? t("push.ok") : t("push.fail"))}</strong> (HTTP ${esc(state.push.testRes.status)})${state.push.testRes.message_id ? ` · ID: <span class="mono">${esc(state.push.testRes.message_id)}</span>` : ""}</div>
            <div class="mono" style="margin-top:4px;word-break:break-all">${esc(state.push.testRes.detail)}</div>
          </div>` : ""}
        </section>` : ""}
        ${app ? groups.map((g) => {
          const items = state.push.channels.filter((c) => c.platform === g.id);
          if (!items.length) return "";
          return `<section class="stack" style="gap:10px">
            <h2 class="small muted" style="margin:0;text-transform:uppercase;letter-spacing:.04em">${esc(g.title)}</h2>
            <div class="grid3">${items.map((c) => {
              const st = statusMap[c.id];
              const ok = !!st?.configured;
              return `<div class="card stack" style="gap:8px">
                <div class="row" style="justify-content:space-between;align-items:center;gap:6px">
                  <strong>${esc(chName(c))}</strong>
                  <span class="pill ${ok ? "ok" : "neutral"}">${esc(ok ? t("push.configured") : t("push.notSet"))}</span>
                </div>
                <div class="muted small" style="line-height:1.45">${esc(chNote(c))}</div>
                <div class="row" style="gap:6px;margin-top:auto;flex-wrap:wrap">
                  <button type="button" class="btn" data-push-edit="${esc(c.id)}">${esc(t("push.edit"))}</button>
                  ${ok ? `<button type="button" class="btn primary" data-push-test="${esc(c.id)}">${esc(t("push.test"))}</button>` : ""}
                  ${consoleLink(c, "btn ghost")}
                </div>
              </div>`;
            }).join("")}</div>
          </section>`;
        }).join("") : ""}
      </div>`;
  },
};

// ---------- wiring after each render ----------
let listingsTimer;
function wire(page) {
  const regions = $("[data-regions]");
  if (regions) regions.onclick = () => storefronts.open(regions.dataset.regions);
  if (page === "dashboard" || page === "detail") wireApproved();
  wirePolicies();
  if (page === "domains") domainCenter.wire();
  if (page === "settings") wirePrivacy();
  wireInspection();
  $("#start-local")?.addEventListener("click", () => startManual());
  wireSetup();
  $("#refresh")?.addEventListener("click", () => refreshStatus(currentApp(), null, true));
  document.querySelectorAll("[data-refresh-store]").forEach((b) =>
    b.addEventListener("click", () => refreshStatus(currentApp(), [b.dataset.refreshStore], true))
  );
  $("#add-first")?.addEventListener("click", (ev) => {
    ev.preventDefault();
    startAdd();
  });
  // A store chip of another app opens that app's store page.
  document.querySelectorAll("[data-use-app]").forEach((el) =>
    el.addEventListener("click", async (ev) => {
      if (el.dataset.useApp === state.lib.current) return;
      ev.preventDefault();
      state.lib = await invoke("set_current_app", { id: el.dataset.useApp });
      renderSidebar();
      location.hash = el.getAttribute("href");
    })
  );

  document.querySelectorAll("[data-edit-app]").forEach((el) =>
    el.addEventListener("click", (ev) => {
      ev.preventDefault();
      const a = state.lib.apps.find((x) => x.id === el.dataset.editApp);
      state.appEdit = a ? structuredClone(a) : null;
      if (location.hash !== "#apps") location.hash = "#apps";
      else render().then(() => $("#app-editor")?.scrollIntoView({ behavior: "smooth" }));
    })
  );

  if (page === "dashboard") {
    $$("[data-dash-filter]").forEach((b) =>
      b.addEventListener("click", () => {
        state.dashFilter = b.dataset.dashFilter;
        render();
      })
    );
    $$("[data-enable-store]").forEach((b) =>
      b.addEventListener("click", () => enableAppStores(currentApp(), [b.dataset.enableStore]))
    );
    $("#enable-all-stores")?.addEventListener("click", () => {
      const a = currentApp();
      enableAppStores(a, unaddedConfiguredStores(a));
    });
    $("#promise-ok")?.addEventListener("click", () => {
      localStorage.setItem("promiseSeen", "1");
      $("#promise")?.remove();
    });
    const app = currentApp();
    const configured = state.credStatus.some((c) => c.configured);
    if (app && configured && app.stores.length && !state.statusByApp[app.id] && !state.querying) refreshStatus(app);
  }

  if (page === "apps") {
    const saveLib = (lib) => {
      state.lib = lib;
      renderSidebar();
    };
    $("#app-add")?.addEventListener("click", () => startAdd());
    wireAddFlow();
    document.querySelectorAll("[data-refresh-app]").forEach((b) =>
      b.addEventListener("click", () => refreshStatus(state.lib.apps.find((a) => a.id === b.dataset.refreshApp), null, true))
    );
    $("#app-cancel")?.addEventListener("click", () => {
      state.appEdit = null;
      render();
    });
    wireMarketGroups($("#app-form"));
    // Keep typed values when the editor re-renders (icon change).
    const syncForm = () => {
      const f = $("#app-form");
      if (!f || !state.appEdit) return;
      const d = new FormData(f);
      for (const k of ["name", "android_package", "harmony_bundle", "ios_bundle_id", "macos_bundle_id", "privacy_url", "icp_number", "icp_entity", "copyright_number"]) state.appEdit[k] = d.get(k) || "";
      state.appEdit.clear_review = d.has("clear_review");
      state.appEdit.review_info = {
        login_type: d.get("rev_login_type") || "password",
        account: d.get("rev_account") || "",
        password: d.get("rev_password") || "",
        access_code: d.get("rev_access_code") || "",
        notes: d.get("rev_notes") || "",
      };
      state.appEdit.store_ids = {};
      for (const id of STORE_ID_FIELDS) {
        const v = (d.get("sid_" + id) || "").trim();
        if (v) state.appEdit.store_ids[id] = v;
      }
      state.appEdit.stores = d.getAll("stores");
      state.appEdit.hidden_sections = OPTIONAL_SECTIONS.filter(k => !d.getAll("section").includes(k));
      state.appEdit.accounts = {};
      for (const [k, v] of d.entries()) if (k.startsWith("acc_") && v && v !== "default") state.appEdit.accounts[k.slice(4)] = v;
    };
    $("#icon-input")?.addEventListener("change", async (ev) => {
      const file = ev.target.files[0];
      if (!file) return;
      syncForm();
      try {
        state.appEdit.icon = await iconFromFile(file);
      } catch {
        toast(t("apps.iconBad"));
      }
      render();
    });
    $("#icon-clear")?.addEventListener("click", () => {
      syncForm();
      state.appEdit.icon = null;
      render();
    });
    $("#app-form")?.addEventListener("submit", async (ev) => {
      ev.preventDefault();
      syncForm();
      try {
        const isNew = !state.appEdit.id;
        saveLib(await invoke("save_app", { app: state.appEdit }));
        delete state.statusByApp[state.appEdit.id];
        state.appEdit = null;
        toast(t("apps.saved"));
        if (isNew) location.hash = "#dashboard";
        else render();
      } catch (err) {
        toast(String(err).startsWith("invalid") ? t("apps.invalid") : errText(err));
      }
    });
    document.querySelectorAll("[data-use]").forEach((b) =>
      b.addEventListener("click", async () => {
        saveLib(await invoke("set_current_app", { id: b.dataset.use }));
        render();
      })
    );
    document.querySelectorAll("[data-del-app]").forEach((b) =>
      b.addEventListener("click", async () => {
        if (b.dataset.armed !== "1") {
          b.dataset.armed = "1";
          b.textContent = t("cr.confirmDelete");
          b.classList.add("danger");
          return;
        }
        saveLib(await invoke("delete_app", { id: b.dataset.delApp }));
        delete state.statusByApp[b.dataset.delApp];
        render();
      })
    );
  }

  if (page === "stores") {
    $$("[data-store-filter]").forEach((b) =>
      b.addEventListener("click", () => {
        state.storeFilter = b.dataset.storeFilter;
        render();
      })
    );
    const verify = async (id) => {
      state.credCheck[id] = "checking";
      render();
      try {
        const [set, account] = id.split("|");
        state.credCheck[id] = await invoke("verify_credentials", { set, account: account || null });
      } catch (err) {
        state.credCheck[id] = err;
      }
      render();
    };
    document.querySelectorAll("[data-edit]").forEach((b) =>
      b.addEventListener("click", async () => {
        state.editing = b.dataset.edit;
        const [set, account] = state.editing.split("|");
        state.editPublic = await invoke("credential_public_values", { set, account: account || null }).catch(() => ({}));
        render().then(() => $("#cred-panel input, #cred-panel textarea")?.focus());
      })
    );
    document.querySelectorAll("[data-verify]").forEach((b) => b.addEventListener("click", () => verify(b.dataset.verify)));
    document.querySelectorAll("[data-delete]").forEach((b) =>
      b.addEventListener("click", async () => {
        // Two clicks instead of a blocking confirm dialog.
        if (b.dataset.armed !== "1") {
          b.dataset.armed = "1";
          b.textContent = t("cr.confirmDelete");
          b.classList.add("danger");
          return;
        }
        try {
          await invoke("delete_credentials", { set: b.dataset.delete });
          delete state.credCheck[b.dataset.delete];
          toast(t("cr.deleted"));
        } catch (err) {
          toast(errText(err));
        }
        render();
      })
    );
    $("#check-all")?.addEventListener("click", () => {
      state.credStatus.filter((c) => c.configured).forEach((c) => verify(c.id));
      state.accounts.filter((a) => a.configured).forEach((a) => verify(a.set + "|" + a.id));
    });
    document.querySelectorAll("[data-add-account]").forEach((b) =>
      b.addEventListener("click", async () => {
        const set = b.dataset.addAccount;
        try {
          const a = await invoke("add_account", { set, label: "" });
          await loadCreds();
          state.editing = set + "|" + a.id;
          render().then(() => $("#cred-panel input")?.focus());
        } catch (err) {
          toast(errText(err));
        }
      })
    );
    document.querySelectorAll("[data-del-account]").forEach((b) =>
      b.addEventListener("click", async () => {
        if (b.dataset.armed !== "1") {
          b.dataset.armed = "1";
          b.textContent = t("cr.confirmDelete");
          b.classList.add("danger");
          return;
        }
        const [set, id] = b.dataset.delAccount.split("|");
        try {
          await invoke("remove_account", { set, id });
          delete state.credCheck[b.dataset.delAccount];
          toast(t("cr.deleted"));
        } catch (err) {
          toast(errText(err));
        }
        render();
      })
    );
    $("#cred-cancel")?.addEventListener("click", () => {
      state.editing = null;
      render();
    });
    $("#cred-form")?.addEventListener("submit", async (e) => {
      e.preventDefault();
      const form = e.target;
      const values = Object.fromEntries(new FormData(form).entries());
      const label = values.__label;
      delete values.__label;
      try {
        if (form.dataset.account && label !== undefined) await invoke("rename_account", { set: form.dataset.set, id: form.dataset.account, label });
        const btn = form.querySelector("button[type=submit], button:not([type])");
        if (btn) (btn.disabled = true), (btn.dataset.text = btn.textContent), (btn.textContent = t("cfg.verifying"));
        const session = form.querySelector("[data-session]").checked;
        const save = (force) => invoke("save_credentials", { set: form.dataset.set, values, account: form.dataset.account || null, force, session });
        let how;
        try {
          how = await save(false);
        } catch (err) {
          const msg = String(err?.message || err);
          if (msg.startsWith("unreachable") && (await askYes(t("cr.unreachableAsk")))) how = await save(true);
          else throw msg.startsWith("rejected") ? new Error(t("cr.rejected", { why: msg.replace(/^rejected:\s*/, "") })) : err;
        } finally {
          if (btn) (btn.disabled = false), (btn.textContent = btn.dataset.text);
        }
        form.reset();
        const setId = form.dataset.set;
        const account = form.dataset.account || null;
        const id = account ? setId + "|" + account : setId;
        state.editing = null;
        toast(t(session ? "priv.session" : how === "verified" ? "cr.savedVerified" : how === "forced" ? "cr.savedForced" : "cr.saved"));
        await loadCreds();
        await verify(id);
        const cur = currentApp();
        const toAdd = (SET_STORES[setId] || []).filter(
          (x) => cur && !cur.stores.includes(x) && findStore(x)?.available && storeMatchesApp(x, cur)
        );
        if (cur && toAdd.length) {
          const names = toAdd.map((x) => storeName(findStore(x)) || x).join(zh() ? "、" : ", ");
          if (await askYes(t("cr.addToAppAsk", { app: cur.name, stores: names }))) {
            await enableAppStores(cur, toAdd);
          }
        } else {
          for (const a of state.lib.apps) {
            const rows = (SET_STORES[setId] || []).filter((x) => a.stores.includes(x) && accountFor(a, setId) === account);
            if (rows.length) await refreshStatus(a, rows);
          }
        }
      } catch (err) {
        toast(errText(err));
      }
    });
    document.querySelectorAll("[data-panel]").forEach((b) =>
      b.addEventListener("click", () => {
        state.panel = state.panel === b.dataset.panel ? null : b.dataset.panel;
        render();
      })
    );
    document.querySelectorAll("[data-close]").forEach((b) =>
      b.addEventListener("click", () => {
        state.panel = null;
        state.cfg = null;
        render();
      })
    );
    // Config file: check first (saves nothing), then import on confirm.
    document.querySelectorAll("[data-cfg-mode]").forEach((b) =>
      b.addEventListener("click", () => {
        state.cfgMode = b.dataset.cfgMode;
        render();
      })
    );
    $("#cfg-copy")?.addEventListener("click", async () => {
      const text = $("#cfg-prompt").value;
      try {
        await navigator.clipboard.writeText(text);
      } catch {
        $("#cfg-prompt").select();
        document.execCommand("copy");
      }
      toast(t("cfg.copied"));
    });
    const pick = async (f) => {
      if (!f) return;
      if (f.size > 1048576) return toast(t("cfg.tooBig"));
      cfgLoad({ name: f.name, size: f.size, content: await f.text() });
    };
    $("#cfg-file")?.addEventListener("click", async e => {
      const dlg = window.__TAURI__?.dialog;
      if (!dlg?.open) return;
      e.preventDefault();
      try {
        const path = await dlg.open({multiple:false,filters:[{name:"JSON / TOML",extensions:["json","toml"]}]});
        if (path) await cfgLoad(await invoke("read_config_file", {path}));
      } catch(err) { toast(errText(err)); }
    });
    $("#cfg-file")?.addEventListener("change", (e) => pick(e.target.files[0]));
    const drop = $("#cfg-drop");
    if (drop) {
      drop.addEventListener("dragover", (e) => (e.preventDefault(), drop.classList.add("over")));
      drop.addEventListener("dragleave", () => drop.classList.remove("over"));
      drop.addEventListener("drop", (e) => {
        e.preventDefault();
        drop.classList.remove("over");
        pick(e.dataTransfer?.files?.[0]);
      });
    }

    $("#cfg-recheck")?.addEventListener("click", () => {
      state.cfg = { ...state.cfg, report: null };
      toast(t("cfg.recheckHint"));
      render().then(() => $("#cfg-drop")?.scrollIntoView({ block: "center" }));
    });
    $("#cfg-again")?.addEventListener("click", () => {
      state.cfg = null;
      render().then(() => $("#cfg-drop")?.scrollIntoView({ block: "center" }));
    });
    $$("[data-force]").forEach((b) =>
      b.addEventListener("click", () => cfgLive([b.dataset.force], true)),
    );
    $$("[data-retry]").forEach((b) => b.addEventListener("click", () => cfgLive([], true)));
    $$("[data-fill]").forEach((b) =>
      b.addEventListener("click", async () => {
        await loadCreds();
        const store = (SET_STORES[b.dataset.fill] || [b.dataset.fill])[0];
        openCred(store, null);
      }),
    );
    $("#cfg-undo")?.addEventListener("click", async () => {
      try {
        await invoke("undo_import");
        state.cfg = null;
        state.credCheck = {};
        await loadCreds();
        state.lib = await invoke("list_apps");
        renderSidebar();
        toast(t("cfg.undone"));
        render();
      } catch (err) {
        toast(errText(err));
      }
    });
    $("#cfg-finish")?.addEventListener("click", () => {
      state.cfg = null;
      state.panel = null;
      render();
    });
    $("#cfg-online")?.addEventListener("click", async e => {
      const c=state.cfg;
      if (!c) return;
      e.currentTarget.disabled=true;
      try {
        const result=await invoke("check_config_online",{content:c.content,sourcePath:c.file.path || null});
        if (state.cfg !== c) return;
        if (result.verdict !== "blocked") c.online=result.checked;
        else c.report=result;
      } catch(err) { toast(errText(err)); }
      await render();
    });
    $("#cfg-apply")?.addEventListener("click", () => cfgLive([],false));
    $("#cfg-template")?.addEventListener("click", async () => {
      try {
        const path = await invoke("save_config_template");
        $("#io-panel")?.insertAdjacentHTML("beforeend", `<div class="notice" role="status">${esc(t("cfg.templateSaved", { path }))}</div>`);
      } catch (err) {
        toast(errText(err));
      }
    });
  }

  if (page === "publish") {
    wireSubmit();
    const pubApp = currentApp();
    if (pubApp?.package_dir && (state.pkgDirScan.app !== pubApp.id || state.pkgDirScan.dir !== pubApp.package_dir)) {
      scanAppPackageDir(pubApp, state.pkgs.list.length === 0);
    }
    $("#pkg-dir-pick")?.addEventListener("click", async () => {
      const dlg = window.__TAURI__?.dialog;
      if (!dlg) return toast(t("need.tauri"));
      const picked = await dlg.open({ directory: true, multiple: false });
      const dir = Array.isArray(picked) ? picked[0] : picked;
      if (!dir || !pubApp) return;
      try {
        state.lib = await invoke("save_app", { app: { ...pubApp, package_dir: dir } });
        renderSidebar();
        await scanAppPackageDir(currentApp(), true);
      } catch (err) {
        toast(errText(err));
      }
    });
    $("#pkg-dir-scan")?.addEventListener("click", () => {
      if (pubApp) scanAppPackageDir(pubApp, true);
    });
    $("#pkg-dir-clear")?.addEventListener("click", async () => {
      if (!pubApp) return;
      try {
        state.lib = await invoke("save_app", { app: { ...pubApp, package_dir: "" } });
        state.pkgDirScan = { app: pubApp.id, dir: "", items: [], busy: false, error: null };
        syncScannedPkgsToStores(pubApp);
        renderSidebar();
        render();
      } catch (err) {
        toast(errText(err));
      }
    });
    document.querySelectorAll("[data-scan-toggle]").forEach((cb) =>
      cb.addEventListener("change", () => {
        const item = state.pkgDirScan.items[Number(cb.dataset.scanToggle)];
        if (!item) return;
        if (cb.checked) {
          state.pkgDirScan.excluded?.delete(item.path);
          if (!state.pkgs.list.some((x) => x.path === item.path)) {
            state.pkgs.list.push({ ...item, fromScan: true });
          }
        } else {
          state.pkgDirScan.excluded?.add(item.path);
          const idx = state.pkgs.list.findIndex((x) => x.path === item.path);
          if (idx >= 0) state.pkgs.list.splice(idx, 1);
        }
        if (pubApp) autoSkipStoresByPkg(pubApp, state.pkgs.list.filter((p) => p.info).map((p) => p.info));
        if (state.rel && Object.keys(state.rel.plans || {}).length) state.rel.stale = true;
        render();
      })
    );
    $("#pkg-pick")?.addEventListener("click", async () => {
      const dlg = window.__TAURI__?.dialog;
      if (!dlg) return toast(t("need.tauri"));
      const picked = await dlg.open({ multiple: true, filters: [{ name: "APK / AAB / HarmonyOS / IPA / PKG / MSIX", extensions: ["apk", "aab", "app", "hap", "ipa", "pkg", "msix", "msixbundle", "appx"] }] });
      if (picked) addPackages([].concat(picked));
    });
    document.querySelectorAll("[data-pkg-del]").forEach((b) =>
      b.addEventListener("click", () => {
        const [removed] = state.pkgs.list.splice(Number(b.dataset.pkgDel), 1);
        if (removed) state.pkgDirScan.excluded?.add(removed.path);
        if (state.rel && Object.keys(state.rel.plans || {}).length) state.rel.stale = true;
        render();
      })
    );
    document.querySelectorAll("[data-pkg-sign]").forEach((b) =>
      b.addEventListener("click", async () => {
        const x = state.pkgs.list[Number(b.dataset.pkgSign)].info;
        try {
          state.lib = await invoke("set_app_signing", { id: state.lib.current, platform: x.platform, fingerprint: x.cert_sha256 });
          toast(t("pkg.signSaved"));
        } catch (err) {
          toast(errText(err));
        }
        render();
      })
    );
    document.querySelectorAll("[data-store]").forEach((cb) =>
      cb.addEventListener("change", () => {
        if (!state.selected.manual) state.selected.manual = new Set();
        state.selected.manual.add(cb.dataset.store);
        cb.checked ? state.selected.set.add(cb.dataset.store) : state.selected.set.delete(cb.dataset.store);
        syncScannedPkgsToStores(pubApp);
        if (state.rel && Object.keys(state.rel.plans || {}).length) state.rel.stale = true;
        render();
      })
    );
  }

  if (page === "backup") {
    wireDests();
    wireLocalBackup();
  }

  if (page === "signing") {
    document.querySelectorAll("[data-sig-tab]").forEach((b) =>
      b.addEventListener("click", () => {
        state.sigTab = b.dataset.sigTab;
        render();
      })
    );
    const loadAppleSign = async () => {
      const epoch = clientEpoch;
      state.appleSign = { ...state.appleSign, busy: true, error: null };
      render();
      try {
        const data = await invoke("apple_signing_overview");
        if (epoch !== clientEpoch) return;
        state.appleSign = { ...state.appleSign, loaded: true, busy: false, error: null, data };
      } catch (err) {
        if (epoch !== clientEpoch) return;
        state.appleSign = { ...state.appleSign, busy: false, error: errText(err) };
      }
      render();
    };
    $("#apple-sign-load")?.addEventListener("click", loadAppleSign);
    if (state.privacy.network.refresh !== false && !state.privacy.network.offline && !state.privacy.locked &&
        state.sigTab === "apple" && isSetConfigured("apple") && !state.appleSign.loaded && !state.appleSign.busy && !state.appleSign.error) {
      loadAppleSign();
    }
    document.querySelectorAll("[data-apple-tab]").forEach((b) =>
      b.addEventListener("click", () => {
        state.appleSign.tab = b.dataset.appleTab;
        render();
      })
    );
    $("#apple-cert-form")?.addEventListener("submit", async (ev) => {
      ev.preventDefault();
      const d = new FormData(ev.currentTarget);
      toast(t("sg.appleLoading"));
      try {
        const res = await invoke("apple_cert_create", {
          certType: d.get("cert_type"),
          commonName: d.get("common_name") || "AppRecch Signing",
          password: d.get("password") || "",
        });
        toast(res.note || t("sg.appleCertCreated"));
        await loadAppleSign();
      } catch (err) {
        toast(errText(err));
      }
    });
    document.querySelectorAll("[data-apple-cert-revoke]").forEach((b) =>
      b.addEventListener("click", async () => {
        if (!(await askYes(t("sg.appleRevokeConfirm", { name: b.dataset.appleCertName || b.dataset.appleCertRevoke })))) return;
        try {
          await invoke("apple_cert_revoke", { certId: b.dataset.appleCertRevoke });
          await loadAppleSign();
        } catch (err) {
          toast(errText(err));
        }
      })
    );
    $("#apple-bundle-form")?.addEventListener("submit", async (ev) => {
      ev.preventDefault();
      const d = new FormData(ev.currentTarget);
      try {
        await invoke("apple_bundle_id_create", {
          name: d.get("name"),
          identifier: d.get("identifier"),
          platform: d.get("platform") || "IOS",
        });
        toast(t("sg.appleBundleCreated"));
        await loadAppleSign();
      } catch (err) {
        toast(errText(err));
      }
    });
    document.querySelectorAll("[data-apple-bundle-del]").forEach((b) =>
      b.addEventListener("click", async () => {
        if (!(await askYes(t("sg.appleBundleDelConfirm", { name: b.dataset.appleBundleName || b.dataset.appleBundleDel })))) return;
        try {
          await invoke("apple_bundle_id_delete", { bundleId: b.dataset.appleBundleDel });
          await loadAppleSign();
        } catch (err) {
          toast(errText(err));
        }
      })
    );
    const profForm = $("#apple-profile-form");
    if (profForm) {
      const PROFILE_CERT_TYPES = {
        IOS_APP_STORE: ["DISTRIBUTION", "IOS_DISTRIBUTION"],
        IOS_APP_ADHOC: ["DISTRIBUTION", "IOS_DISTRIBUTION"],
        IOS_APP_DEVELOPMENT: ["DEVELOPMENT", "IOS_DEVELOPMENT"],
        MAC_APP_STORE: ["DISTRIBUTION", "MAC_APP_DISTRIBUTION"],
        MAC_APP_DEVELOPMENT: ["DEVELOPMENT", "MAC_APP_DEVELOPMENT"],
      };
      const syncProfileCerts = () => {
        const typeSel = profForm.querySelector('select[name="profile_type"]');
        const certSel = profForm.querySelector('select[name="cert_id"]');
        const submitBtn = profForm.querySelector('button[type="submit"], button:not([type])');
        if (!typeSel || !certSel) return;
        const allowed = PROFILE_CERT_TYPES[typeSel.value] || null;
        const certs = (state.appleSign.data?.certificates || []).filter(
          (c) => !allowed || allowed.includes(c.certificate_type)
        );
        const prev = certSel.value;
        if (certs.length) {
          certSel.innerHTML = certs
            .map((c) => {
              const typeLbl = state.strings[`sg.appleCertType.${c.certificate_type}`] || c.certificate_type;
              return `<option value="${esc(c.id)}">${esc(c.display_name || c.name)} (${esc(typeLbl)})</option>`;
            })
            .join("");
          if (certs.some((c) => c.id === prev)) certSel.value = prev;
          certSel.disabled = false;
          if (submitBtn) submitBtn.disabled = false;
        } else {
          certSel.innerHTML = `<option value="">${esc(t("sg.appleNoMatchingCert"))}</option>`;
          certSel.disabled = true;
          if (submitBtn) submitBtn.disabled = true;
        }
      };
      profForm.querySelector('select[name="profile_type"]')?.addEventListener("change", syncProfileCerts);
      syncProfileCerts();
    }
    profForm?.addEventListener("submit", async (ev) => {
      ev.preventDefault();
      const d = new FormData(ev.currentTarget);
      const certId = d.get("cert_id");
      if (!certId) return toast(t("sg.appleNoMatchingCert"));
      const ptype = d.get("profile_type");
      const devIds = ptype.includes("DEVELOPMENT") || ptype.includes("ADHOC")
        ? (state.appleSign.data?.devices || []).filter((x) => x.status === "ENABLED").map((x) => x.id)
        : [];
      try {
        await invoke("apple_profile_create", {
          name: d.get("name"),
          profileType: ptype,
          bundleId: d.get("bundle_id"),
          certIds: [certId],
          deviceIds: devIds,
        });
        toast(t("sg.appleProfileSaved"));
        await loadAppleSign();
      } catch (err) {
        toast(errText(err));
      }
    });
    document.querySelectorAll("[data-apple-prof-dl]").forEach((b) =>
      b.addEventListener("click", async () => {
        try {
          await invoke("apple_profile_download", { profileId: b.dataset.appleProfDl });
          toast(t("sg.appleProfileSaved"));
          render();
        } catch (err) {
          toast(errText(err));
        }
      })
    );
    document.querySelectorAll("[data-apple-prof-del]").forEach((b) =>
      b.addEventListener("click", async () => {
        try {
          await invoke("apple_profile_delete", { profileId: b.dataset.appleProfDel });
          await loadAppleSign();
        } catch (err) {
          toast(errText(err));
        }
      })
    );
    $("#apple-dev-form")?.addEventListener("submit", async (ev) => {
      ev.preventDefault();
      const d = new FormData(ev.currentTarget);
      try {
        await invoke("apple_device_register", {
          name: d.get("name"),
          udid: d.get("udid"),
          platform: d.get("platform") || "IOS",
        });
        await loadAppleSign();
      } catch (err) {
        toast(errText(err));
      }
    });
    $("#harmony-csr-form")?.addEventListener("submit", async (ev) => {
      ev.preventDefault();
      const d = new FormData(ev.currentTarget);
      let outDir = "";
      const dlg = window.__TAURI__?.dialog;
      if (dlg) {
        const picked = await dlg.open({ directory: true, multiple: false });
        outDir = Array.isArray(picked) ? (picked[0] || "") : (picked || "");
      }
      try {
        state.harmonyCsr = await invoke("harmony_generate_csr", {
          outDir,
          commonName: d.get("common_name") || "harmony_release",
          org: d.get("org") || "",
        });
        render();
      } catch (err) {
        toast(errText(err));
      }
    });
    const take = async (name, bytes, path = null) => {
      const pending = state.sigPending = { name, bytes, path };
      try {
        pending.item = await invoke("signing_inspect", { name, bytes, path, password: null });
        if (state.sigPending !== pending) return;
        state.sigPending.askPassword = ["keystore", "pkcs12"].includes(state.sigPending.item.kind);
      } catch (err) {
        if (state.sigPending !== pending) return;
        if (String(err?.message || err).includes("needs_password")) state.sigPending.needsPassword = true;
        else {
          state.sigPending = null;
          return toast(errText(err));
        }
      }
      render().then(() => $("#sig-pending")?.scrollIntoView({ block: "center" }));
    };
    state.sigTake = take;
    $("#sig-file")?.addEventListener("change", async (e) => {
      const f = e.target.files[0];
      if (f) take(f.name, [...new Uint8Array(await f.arrayBuffer())]);
    });
    const drop = $("#sig-drop");
    drop?.addEventListener("dragover", (e) => (e.preventDefault(), drop.classList.add("over")));
    drop?.addEventListener("dragleave", () => drop.classList.remove("over"));
    drop?.addEventListener("drop", async (e) => {
      e.preventDefault();
      const f = e.dataTransfer?.files?.[0];
      if (f) take(f.name, [...new Uint8Array(await f.arrayBuffer())]);
    });
    $("#sig-cancel")?.addEventListener("click", () => ((state.sigPending = null), render()));
    $("#sig-form")?.addEventListener("submit", async (e) => {
      e.preventDefault();
      const d = new FormData(e.target);
      const p = state.sigPending;
      try {
        state.sigs = await invoke("signing_add", { name: p.name, bytes: p.bytes, path: p.path, password: d.get("password") || null, label: d.get("label") || null });
        state.sigPending = null;
        toast(t("sg.added"));
        render();
      } catch (err) {
        toast(errText(err));
      }
    });
    document.querySelectorAll("[data-copy-fp]").forEach((b) =>
      b.addEventListener("click", async () => {
        try {
          await navigator.clipboard.writeText(b.dataset.copyFp);
          toast(t("sg.copied"));
        } catch (err) {
          toast(errText(err));
        }
      })
    );
    document.querySelectorAll("[data-copy-text]").forEach((b) =>
      b.addEventListener("click", async () => {
        try {
          await navigator.clipboard.writeText(b.dataset.copyText);
          toast(t("sg.copiedText"));
        } catch (err) {
          toast(errText(err));
        }
      })
    );
    document.querySelectorAll("[data-sig-edit-pw]").forEach((b) =>
      b.addEventListener("click", async () => {
        const id = b.dataset.sigEditPw;
        state.sigPwEdit = id;
        render().then(() => $("#sig-pw-form input")?.focus());
      })
    );
    $("#sig-pw-cancel")?.addEventListener("click", () => ((state.sigPwEdit = null), render()));
    $("#sig-pw-form")?.addEventListener("submit", async (e) => {
      e.preventDefault();
      const id = e.target.dataset.sigPwSave;
      const password = new FormData(e.target).get("password") || "";
      try {
        state.sigs = await invoke("signing_set_password", { id, password });
        state.sigPwEdit = null;
        toast(t("sg.pwSaved"));
        render();
      } catch (err) {
        toast(errText(err));
      }
    });
    document.querySelectorAll("[data-sig-rename]").forEach((b) =>
      b.addEventListener("click", () => {
        const tr = b.closest("tr");
        const r = state.sigs.find((x) => x.id === b.dataset.sigRename);
        const th = tr.querySelector("th");
        th.innerHTML = `<form class="row" style="gap:6px" id="sig-rn"><input type="text" value="${esc(r.label)}" maxlength="60" aria-label="${esc(t("sg.label"))}" required><button class="btn sm primary">${esc(t("apps.save"))}</button></form>`;
        const f = $("#sig-rn", th);
        f.querySelector("input").focus();
        f.addEventListener("submit", async (ev) => {
          ev.preventDefault();
          try {
            state.sigs = await invoke("signing_rename", { id: r.id, label: f.querySelector("input").value });
            render();
          } catch (err) {
            toast(errText(err));
          }
        });
      })
    );
    document.querySelectorAll("[data-sig-del]").forEach((b) =>
      b.addEventListener("click", async () => {
        if (b.dataset.armed !== "1") {
          b.dataset.armed = "1";
          b.textContent = t("cr.confirmDelete");
          b.classList.add("danger");
          return;
        }
        try {
          state.sigs = await invoke("signing_remove", { id: b.dataset.sigDel });
          toast(t("cr.deleted"));
          render();
        } catch (err) {
          toast(errText(err));
        }
      })
    );
  }

  if (page === "listings") {
    $$("[data-li-tab]").forEach((b) =>
      b.addEventListener("click", () => {
        state.listingsTab = b.dataset.liTab;
        render();
      }),
    );
    if (state.listingsTab === "copy") {
      wireMeta();
      $("#short-desc")?.addEventListener("input", (e) => {
        setDesc(e.target.value);
        clearTimeout(listingsTimer);
        listingsTimer = setTimeout(async () => {
          const html = await pages.listings();
          const tmp = document.createElement("div");
          tmp.innerHTML = html;
          if ($("#li-rows") && $("#li-rows", tmp)) $("#li-rows").innerHTML = $("#li-rows", tmp).innerHTML;
        }, 120);
      });
    } else {
      wireMedia();
    }
  }

  if (page === "clients") {
    $("#client-add")?.addEventListener("click", () => {
      state.clientEdit = { id: "", name: "", note: "" };
      render().then(() => $("#client-form input[name=name]")?.focus());
    });
    $("#client-cancel")?.addEventListener("click", () => ((state.clientEdit = null), render()));
    document.querySelectorAll("[data-edit-client]").forEach((b) =>
      b.addEventListener("click", () => {
        const c = state.clients.clients.find((x) => x.id === b.dataset.editClient);
        state.clientEdit = { id: c.id, name: c.name, note: c.note };
        render().then(() => $("#client-form input[name=name]")?.focus());
      })
    );
    document.querySelectorAll("[data-use-client]").forEach((b) => b.addEventListener("click", () => switchClient(b.dataset.useClient)));
    document.querySelectorAll("[data-del-client]").forEach((b) =>
      b.addEventListener("click", async () => {
        if (b.dataset.armed !== "1") {
          b.dataset.armed = "1";
          b.textContent = t("client.confirmDelete");
          b.classList.add("danger");
          return;
        }
        try {
          const target=state.clients.clients.find(c=>c.id===b.dataset.delClient);
          if (!target || !(await askYes(clientName(target)+"\n"+t("client.deleteNote")))) return;
          const wasCurrent = b.dataset.delClient === state.clients.current;
          state.clients = await invoke("remove_client", { id: b.dataset.delClient });
          if (wasCurrent) await switchClient(state.clients.current);
          else (renderSidebar(), render());
        } catch (err) {
          toast(errText(err));
        }
      })
    );
    $("#client-form")?.addEventListener("submit", async (ev) => {
      ev.preventDefault();
      const d = new FormData(ev.target);
      const e = state.clientEdit;
      try {
        if (e.id) {
          state.clients = await invoke("update_client", { id: e.id, name: d.get("name") || "", note: d.get("note") || "" });
          state.clientEdit = null;
          renderSidebar();
          render();
        } else {
          state.clients = await invoke("add_client", { name: d.get("name") || "", note: d.get("note") || "" });
          state.clientEdit = null;
          toast(t("client.added"));
          location.hash = "#dashboard";
          await switchClient(state.clients.current);
        }
      } catch (err) {
        toast(errText(err));
      }
    });
  }

  if (page === "miniprogram") {
    const mp=state.mp, pageEpoch=clientEpoch;
    const active=()=>mp===state.mp && pageEpoch===clientEpoch;
    $$("[data-mp-mark]").forEach(select => {
      select.onchange = async () => {
        const {mpMark:id,index}=select.dataset, next=select.value;
        const item=state.mp.items.find(m=>m.id===id), event=item?.history?.[Number(index)];
        select.value="";
        const epoch=clientEpoch;
        if (!event || !next || !await askYes(`${item.name} · ${event.version}\n${t("act.markManual")} → ${t("status."+next)}\n${t("mp.manualNote")}`) || epoch!==clientEpoch) return;
        select.disabled=true;
        try {
          mp.items=await invoke("mp_mark",{id,version:event.version,at:event.at,from:event.state,state:next});
          if (active()) render();
        } catch(e) { select.disabled=false; if (active()) toast(errText(e)); }
      };
    });
    const openNew = () => {
      state.mp.edit = { id: "", name: "", platform: "wechat", app_id: "", project_dir: "", upload_dir: "", robot: 1 };
      state.mp.editInspect = null;
      render();
    };
    const inspectAndFill = async (dir) => {
      const editor=mp.edit, form=$("#mp-form");
      if (!active() || !editor || !form || !dir) return;
      const fields=form.elements, previous=mp.editInspect, platform=editor.platform;
      fields.project_dir.value=dir;
      editor.project_dir=dir;
      const ins = await invoke("mp_inspect_dir", { dir }).catch(() => null);
      if (!active() || editor!==mp.edit || form!==$("#mp-form") || fields.project_dir.value.trim()!==dir) return;
      mp.editInspect = ins;
      // Only replace auto-filled fields. A late scan must not clear a key,
      // overwrite typed text or change an existing project's identity.
      const hasKey=!!fields.private_key?.value;
      if (ins?.exists) {
        if (!editor.id && !hasKey && ins.platform) fields.platform.value=ins.platform;
        if (!fields.namedItem("name").value && ins.name) fields.namedItem("name").value=ins.name;
        if (!editor.id && (!fields.app_id.value || fields.app_id.value===previous?.app_id)) fields.app_id.value=ins.app_id || "";
        if (!fields.upload_dir.value || fields.upload_dir.value===previous?.upload_dir) {
          fields.upload_dir.value=ins.upload_dir && ins.upload_dir!==dir ? ins.upload_dir : "";
        }
      }
      for (const k of ["name","platform","app_id","upload_dir","robot"]) {
        if (fields.namedItem(k)) editor[k]=fields.namedItem(k).value;
      }
      editor.mcp_upload=!!fields.mcp_upload?.checked && editor.platform==="wechat";
      if (!hasKey && (platform!==editor.platform || document.activeElement===$("#mp-pick-dir") || !form.contains(document.activeElement))) render();
    };
    $("#mp-add")?.addEventListener("click", openNew);
    $("#mp-add-empty")?.addEventListener("click", openNew);
    $("#mp-refresh")?.addEventListener("click", async () => {
      state.mp.loaded = false;
      await render();
      toast(t("mp.refreshed"));
    });
    $("#mp-cancel")?.addEventListener("click", () => {
      state.mp.edit = null;
      state.mp.editInspect = null;
      render();
    });
    $("#mp-plat-select")?.addEventListener("change", (e) => {
      if (!state.mp.edit) return;
      const f = $("#mp-form");
      if (f) {
        const d = new FormData(f);
        state.mp.edit.name = String(d.get("name") || "");
        state.mp.edit.app_id = String(d.get("app_id") || "");
        state.mp.edit.project_dir = String(d.get("project_dir") || "");
        state.mp.edit.upload_dir = String(d.get("upload_dir") || "");
      }
      state.mp.edit.platform = e.target.value;
      render();
    });
    $("#mp-pick-dir")?.addEventListener("click", async () => {
      const dlg = window.__TAURI__?.dialog;
      if (!dlg?.open) return toast(t("need.tauri"));
      const editor=mp.edit;
      const picked = await dlg.open({ directory: true, multiple: false });
      if (active() && editor===mp.edit && typeof picked === "string" && picked) await inspectAndFill(picked);
    });
    $("#mp-dir-input")?.addEventListener("change", (e) => inspectAndFill(e.target.value.trim()));
    $("#mp-pick-key")?.addEventListener("click", async () => {
      const dlg = window.__TAURI__?.dialog;
      if (!dlg?.open) return toast(t("need.tauri"));
      const editor=mp.edit;
      const picked = await dlg.open({ directory: false, multiple: false });
      if (active() && editor===mp.edit && typeof picked === "string" && picked && $("#mp-key-input")) {
        $("#mp-key-input").value = picked;
      }
    });
    $("#mp-form")?.addEventListener("submit", async (e) => {
      e.preventDefault();
      const d = new FormData(e.target);
      const item = {
        id: state.mp.edit?.id || "",
        name: String(d.get("name") || "").trim(),
        platform: String(d.get("platform") || "wechat"),
        app_id: String(d.get("app_id") || "").trim(),
        project_dir: String(d.get("project_dir") || "").trim(),
        upload_dir: String(d.get("upload_dir") || "").trim(),
        robot: Math.min(30, Math.max(1, parseInt(String(d.get("robot") || "1"), 10) || 1)),
      };
      const privateKey = String(d.get("private_key") || "").trim() || null;
      if (!active() || mp.saving) return;
      mp.saving=true;
      try {
        mp.items = await invoke("mp_save", { item, privateKey, mcpUpload:d.has("mcp_upload") });
        if (!active()) return;
        delete mp.results[item.id];
        state.mp.edit = null;
        state.mp.editInspect = null;
        const b = $("#badge-mp");
        if (b) { b.hidden = !state.mp.items.length; b.textContent = String(state.mp.items.length); }
        toast(t("push.saved"));
        render();
      } catch (err) {
        if (active()) toast(errText(err));
      } finally { mp.saving=false; }
    });
    $$("[data-mp-edit]").forEach((b) =>
      b.addEventListener("click", () => {
        const m = state.mp.items.find((x) => x.id === b.dataset.mpEdit);
        if (!m) return;
        state.mp.edit = { id: m.id, name: m.name, platform: m.platform, app_id: m.app_id, project_dir: m.project_dir, upload_dir: m.upload_dir || "", robot: m.robot || 1, mcp_upload:m.mcp_upload };
        state.mp.editInspect = m.detected || null;
        render();
      })
    );
    $$("[data-mp-del]").forEach((b) =>
      b.addEventListener("click", async () => {
        const m = state.mp.items.find((x) => x.id === b.dataset.mpDel);
        if (!m || !(await askYes(t("mp.delAsk", { name: m.name }))) || !active()) return;
        try {
          mp.items = await invoke("mp_delete", { id: m.id });
          if (!active()) return;
          if (mp.edit?.id===m.id) { mp.edit=null; mp.editInspect=null; }
          delete mp.drafts[m.id];
          delete state.mp.results[m.id];
          const bEl = $("#badge-mp");
          if (bEl) { bEl.hidden = !state.mp.items.length; bEl.textContent = String(state.mp.items.length); }
          render();
        } catch (err) {
          toast(errText(err));
        }
      })
    );
    $$("[data-mp-ver]").forEach((inp) =>
      inp.addEventListener("input", () => {
        const id = inp.dataset.mpVer;
        state.mp.drafts[id] = { ...(state.mp.drafts[id] || {}), version: inp.value };
      })
    );
    $$("[data-mp-desc]").forEach((inp) =>
      inp.addEventListener("input", () => {
        const id = inp.dataset.mpDesc;
        state.mp.drafts[id] = { ...(state.mp.drafts[id] || {}), desc: inp.value };
      })
    );
    $$("[data-mp-bump]").forEach((b) =>
      b.addEventListener("click", () => {
        const id = b.dataset.mpBump;
        const inp = $(`[data-mp-ver="${id}"]`);
        if (!inp) return;
        const parts = (inp.value.trim() || "1.0.0").split(".");
        if (parts.length < 3) parts.push("1");
        else parts[parts.length - 1] = String((parseInt(parts[parts.length - 1], 10) || 0) + 1);
        inp.value = parts.join(".");
        state.mp.drafts[id] = { ...(state.mp.drafts[id] || {}), version: inp.value };
      })
    );
    $$("[data-mp-clear-res]").forEach((b) =>
      b.addEventListener("click", () => {
        delete state.mp.results[b.dataset.mpClearRes];
        render();
      })
    );
    $$("[data-mp-upload]").forEach((b) =>
      b.addEventListener("click", async () => {
        const id = b.dataset.mpUpload;
        const version = $(`[data-mp-ver="${id}"]`)?.value.trim() || "";
        const desc = $(`[data-mp-desc="${id}"]`)?.value.trim() || "";
        if (!version) return toast(t("mp.needVersion"));
        const epoch=clientEpoch, item=state.mp.items.find(m=>m.id===id);
        if (!item || state.mp.busyId || !await askYes(`${t("mp.uploadBtn")} · ${t("mp.plat."+item.platform)}\n${item.name} · ${version}\n${item.upload_dir || item.detected.upload_dir || item.project_dir}\n${desc}`) || epoch!==clientEpoch || state.mp.busyId) return;
        if (!active()) return;
        delete mp.results[id];
        mp.busyId = id;
        render();
        try {
          const res = await invoke("mp_upload", { id, version, desc });
          if (!active()) return;
          mp.results[id] = res;
          toast(res.ok ? t("mp.uploadOk", { v: res.version }) : t("mp.uploadFail"));
        } catch (err) {
          if (active()) toast(errText(err));
        } finally {
          mp.busyId=null;
          mp.loaded=false;
          if (active()) render();
        }
      })
    );
    $$("[data-mp-preview]").forEach((b) =>
      b.addEventListener("click", async () => {
        const id = b.dataset.mpPreview;
        const desc = $(`[data-mp-desc="${id}"]`)?.value.trim() || "";
        if (!active() || mp.busyId) return;
        delete mp.results[id];
        mp.busyId = id;
        render();
        try {
          const res = await invoke("mp_preview", { id, desc });
          if (!active()) return;
          mp.results[id] = res;
          toast(res.ok ? t("mp.previewReady") : t("mp.uploadFail"));
        } catch (err) {
          if (active()) toast(errText(err));
        } finally {
          mp.busyId=null;
          if (active()) render();
        }
      })
    );
  }

  if (page === "push") {
    const app = currentApp();
    const reloadPush = async () => {
      if (!app) return;
      try { state.push.statuses = await invoke("push_statuses", { app: app.id }); } catch {}
      await render();
    };
    $$("[data-push-edit]").forEach((b) =>
      b.addEventListener("click", async () => {
        if (!app) return;
        const ch = b.dataset.pushEdit;
        state.push.editing = ch;
        state.push.testChannel = null;
        state.push.testRes = null;
        try { state.push.editPublic = await invoke("push_public_values", { app: app.id, channel: ch }); } catch { state.push.editPublic = {}; }
        render();
      })
    );
    $$("[data-push-test]").forEach((b) =>
      b.addEventListener("click", () => {
        state.push.testChannel = b.dataset.pushTest;
        state.push.editing = null;
        state.push.testRes = null;
        render();
      })
    );
    $("#push-edit-cancel")?.addEventListener("click", () => { state.push.editing = null; render(); });
    $("#push-test-close")?.addEventListener("click", () => { state.push.testChannel = null; state.push.testRes = null; render(); });
    $("#push-export-close")?.addEventListener("click", () => { state.push.exportText = null; render(); });
    $("#push-export-env")?.addEventListener("click", async () => {
      if (!app) return;
      try {
        state.push.exportText = await invoke("push_export_env", { app: app.id });
        state.push.exportKind = "env";
        render();
      } catch (e) { toast(errText(e)); }
    });
    $("#push-export-agc")?.addEventListener("click", async () => {
      if (!app) return;
      try {
        state.push.exportText = await invoke("push_export_agc_json", { app: app.id });
        state.push.exportKind = "agc";
        render();
      } catch (e) { toast(errText(e)); }
    });
    $("#push-export-copy")?.addEventListener("click", async () => {
      if (state.push.exportText == null) return;
      try {
        await navigator.clipboard.writeText(state.push.exportText);
        toast(t("push.copied"));
      } catch (e) { toast(errText(e)); }
    });
    $("#push-edit-form")?.addEventListener("submit", async (ev) => {
      ev.preventDefault();
      if (!app || !state.push.editing) return;
      const d = new FormData(ev.target);
      const values = {};
      for (const [k, v] of d.entries()) if (k.startsWith("pf_")) values[k.slice(3)] = String(v);
      try {
        await invoke("push_save", { app: app.id, channel: state.push.editing, values });
        toast(t("push.saved"));
        state.push.editing = null;
        await reloadPush();
      } catch (e) { toast(errText(e)); }
    });
    $("#push-edit-del")?.addEventListener("click", async () => {
      if (!app || !state.push.editing) return;
      try {
        await invoke("push_delete", { app: app.id, channel: state.push.editing });
        toast(t("push.deleted"));
        state.push.editing = null;
        await reloadPush();
      } catch (e) { toast(errText(e)); }
    });
    $("#push-test-form")?.addEventListener("submit", async (ev) => {
      ev.preventDefault();
      if (!app || !state.push.testChannel) return;
      const d = new FormData(ev.target);
      state.push.testBusy = true;
      state.push.testRes = null;
      await render();
      try {
        state.push.testRes = await invoke("push_send_test", {
          app: app.id,
          channel: state.push.testChannel,
          req: {
            token: String(d.get("token") || "").trim(),
            title: String(d.get("title") || "").trim(),
            body: String(d.get("body") || "").trim(),
            validate_only: d.get("validate_only") === "on",
            click_url: null,
          },
        });
      } catch (e) {
        state.push.testRes = { ok: false, channel: state.push.testChannel, status: 0, message_id: null, detail: errText(e) };
      }
      state.push.testBusy = false;
      await render();
    });
  }

  if (page === "settings") {
    wireLicense($("#license-text")?.textContent);
    $("#upd-notes")?.addEventListener("click", () => showReleaseNotes());
    $("#upd-check")?.addEventListener("click", () => checkForUpdate(false));
    $("#upd-install")?.addEventListener("click", () => installAvailableUpdate());
    const saveWatch = () =>
      invoke("set_watch", { enabled: $("#watch-on").checked, minutes: Number($("#watch-min [aria-checked=true]")?.dataset.v || 30), lang: state.lang || "zh-CN" })
        .then(() => toast(t("watch.saved")))
        .catch((e) => { toast(errText(e)); render(); });
    $("#watch-on")?.addEventListener("change", saveWatch);
    $("#watch-min")?.addEventListener("click", (e) => {
      const b = e.target.closest("[data-v]");
      if (!b) return;
      for (const x of $("#watch-min").children) x.setAttribute("aria-checked", String(x === b));
      saveWatch();
    });
    $("#theme-pref")?.addEventListener("click", (e) => {
      const b = e.target.closest("[data-v]");
      if (b) {
        setThemePref(b.dataset.v);
        render();
      }
    });
    $("#lang-pref")?.addEventListener("click", (e) => {
      const b = e.target.closest("[data-v]");
      if (b) setLangPref(b.dataset.v);
    });
    $("#interval")?.addEventListener("click", (e) => {
      const b = e.target.closest("[data-v]");
      if (!b) return;
      localStorage.setItem("interval", b.dataset.v);
      render();
    });
  }

  if (page === "ai") {
    $("#ai-refresh")?.addEventListener("click", () => { state.mcpPlan = null; render(); });
    $("#cli-install")?.addEventListener("click", async (e) => {
      const dest=e.currentTarget.dataset.dest;
      if (dest && !await askYes(`${t("mcp.cliUpdate")}\n${dest}`)) return;
      try {
        toast(t("mcp.cliInstalled", { path: await invoke("install_cli") }));
        state.mcpPlan=null;
      } catch (err) {
        toast(errText(err));
      }
      render();
    });
    document.querySelectorAll("[data-mcp]").forEach((b) =>
      b.addEventListener("click", async () => {
        try {
          state.mcpPlan = await invoke("mcp_plan", { client: b.dataset.mcp });
        } catch (err) {
          return toast(errText(err));
        }
        render();
      })
    );
    $("#mcp-cancel")?.addEventListener("click", () => ((state.mcpPlan = null), render()));
    $("#mcp-apply")?.addEventListener("click", async () => {
      const p = state.mcpPlan;
      try {
        if (!p) return;
        $("#mcp-apply").disabled = true;
        const backup = await invoke("mcp_apply", { client: p.client, revision: p.revision });
        toast(backup ? t("mcp.doneBackup", { name: p.name, path: backup }) : t("mcp.done", { name: p.name }));
        state.mcpPlan = null;
      } catch (err) {
        toast(errText(err));
      }
      render();
    });
    document.querySelectorAll("[data-copy]").forEach((b) =>
      b.addEventListener("click", async () => {
        const text = $(`#snip-${b.dataset.copy}`).textContent;
        try {
          await navigator.clipboard.writeText(text);
          toast(t("set.copied"));
        } catch {
          const field = $(`#snip-${b.dataset.copy}`);
          const range = document.createRange();
          range.selectNodeContents(field);
          const selection = window.getSelection();
          selection.removeAllRanges();
          selection.addRange(range);
          toast(t("ai.manualCopy"));
        }
      })
    );
  }
}

// One control per distinct version. A manual note is never a store response.
function miniHistory(m,fmtTime) {
  const events=m.history || [];
  if (!events.length) return "";
  const seen=new Set();
  const rows=events.map((e,i)=>{
    const label=({uploaded:"mp.uploaded",failed:"mp.uploadFail"})[e.state] || "status."+e.state;
    const via=e.via==="manual" ? t("act.markManual") : e.via==="mcp" ? "MCP" : "AppRecch";
    const next=seen.has(e.version) ? [] : ({
      uploaded:["in_review"],in_review:["pending","rejected","withdrawn"],pending:["live"]
    })[e.state] || [];
    if(e.via==="manual" || e.state==="uploaded") seen.add(e.version);
    const color=({failed:"s-rejected",rejected:"s-rejected",unknown:"s-unknown",live:"s-live",uploaded:"s-live"})[e.state] || "s-pending";
    return `<div class="mp-event">
      <bdi class="mono">${esc(e.version)}</bdi>
      <span class="tag ${color}">${esc(t(label))}</span>
      <span class="muted">${esc(via)} · ${esc(fmtTime(e.at))}</span>
      ${next.length ? `<select data-mp-mark="${esc(m.id)}" data-index="${i}" aria-label="${esc(t("act.markManual")+" "+e.version)}">
        <option value="">${esc(t("act.markManual"))}</option>${next.map(s=>`<option value="${s}">${esc(t("status."+s))}</option>`).join("")}</select>` : ""}
    </div>`;
  });
  return `<section class="mp-history small">
    <div class="row"><strong>${esc(t("mp.history"))}</strong>
      ${events[0].state==="uploaded" ? `<a href="#" class="btn sm ext-link" data-open-url="${esc(m.versions_url)}">${esc(t("mp.goAudit"))} ↗</a>` : ""}</div>
    ${m.platform==="wechat" ? `<p class="muted">${esc(t("mp.route"))}</p>` : ""}
    ${events[0].state==="unknown" ? `<p class="bad">${esc(t("mp.uncertain"))}</p>` : ""}
    ${rows[0]}
    ${rows.length>1 ? `<details><summary>${esc(t("mp.history"))} (${rows.length})</summary>${rows.slice(1).join("")}</details>` : ""}
  </section>`;
}

// ---------- updater ----------
// The installed build carries its own localized notes, even for offline
// installs. Previewing a future release does not acknowledge that version.
function showReleaseNotes(automatic = false, preview = null) {
  const version = preview ? preview.version : state.info?.version;
  if (!version || state.upd.info?.mandatory || $("dialog[open]")) return;
  const notes = preview ? preview.body : state.strings["upd.notes." + version];
  const items = String(notes || "").split(/\r?\n/).map(s => s.trim()).filter(Boolean);
  if (!items.length) return;
  const key = "releaseNotes.seen." + version;
  if (automatic) {
    try { if (localStorage.getItem(key) === "1") return; } catch {}
  }
  const dialog = document.createElement("dialog");
  dialog.id = "release-notes";
  dialog.className = "modal";
  dialog.setAttribute("aria-labelledby","notes-title");
  dialog.innerHTML = `<div class="row"><span class="logo" aria-hidden="true">A</span>
      <bdi class="notes-version">AppRecch v${esc(version)}</bdi></div>
    <h2 id="notes-title">${esc(t("upd.whatsNew"))}</h2>
    <ul>${items.map(s => `<li>${esc(s)}</li>`).join("")}</ul>
    <footer class="row"><button type="button" class="btn primary" autofocus>${esc(t("promise.dismiss"))}</button></footer>`;
  const acknowledge = () => {
    if (!preview) {
      try { localStorage.setItem(key, "1"); } catch {}
    }
    dialog.close();
  };
  $("button",dialog).onclick = acknowledge;
  dialog.oncancel = e => { e.preventDefault(); acknowledge(); };
  dialog.onclose = () => dialog.remove();
  document.body.append(dialog);
  dialog.showModal();
}

function updateBannerHtml() {
  const info = state.upd.info;
  if (!info?.available) return "";
  const cur = info.current_version || state.info?.version || "";
  if (info.mandatory) {
    const notes = info.body ? `<div class="upd-force-notes">${esc(info.body)}</div>` : "";
    const err = state.upd.error ? `<div class="notice err small">${esc(state.upd.error)}</div>` : "";
    const bar = state.upd.installing
      ? `<div class="upd-force-progress"><div class="upd-force-bar" id="upd-force-bar" style="width:${state.upd.pct}%"></div></div>`
      : "";
    const btnText = state.upd.installing
      ? t("upd.installing", { pct: state.upd.pct })
      : state.upd.error
      ? t("upd.forceRetry")
      : t("upd.forceInstall", { v: info.version });
    return `<div class="upd-force-mask" id="upd-force-modal" role="dialog" aria-modal="true" aria-labelledby="upd-force-title">
      <div class="upd-force-card stack">
        <div class="row" style="align-items:center;gap:8px">
          <span class="upd-badge force">${esc(t("upd.forceTag"))}</span>
          <span class="muted small mono">v${esc(cur)} → v${esc(info.version)}</span>
        </div>
        <h2 id="upd-force-title" style="margin:0">${esc(t("upd.forceTitle", { v: info.version }))}</h2>
        <p class="sub" style="margin:0">${esc(t("upd.forceSub", { v: info.version, cur }))}</p>
        ${notes}
        ${bar}
        ${err}
        <div class="row" style="justify-content:flex-end;margin-top:4px">
          <button type="button" class="btn primary" id="upd-force-install" ${state.upd.installing ? "disabled" : ""}>${esc(btnText)}</button>
        </div>
      </div>
    </div>`;
  }
  if (state.upd.dismissed && state.upd.dismissedVersion === info.version) return "";
  return `<div class="upd-banner" id="upd-banner" role="status">
    <div class="upd-banner-text">
      <span class="upd-badge">${esc(t("upd.bannerTag"))}</span>
      <span>${esc(t("upd.bannerMsg", { v: info.version, cur }))}</span>
    </div>
    <div class="upd-banner-actions">
      ${info.body?.trim() ? `<button type="button" class="btn small" aria-haspopup="dialog" id="upd-preview">${esc(t("upd.whatsNew"))}</button>` : ""}
      <button type="button" class="btn primary small" id="upd-banner-install" ${state.upd.installing ? "disabled" : ""}>${esc(state.upd.installing ? t("upd.installing", { pct: state.upd.pct }) : t("upd.bannerInstall"))}</button>
      <button type="button" class="btn small" id="upd-banner-later" ${state.upd.installing ? "disabled" : ""}>${esc(t("upd.bannerLater"))}</button>
    </div>
  </div>`;
}

function wireUpdateBanner() {
  $("#upd-preview")?.addEventListener("click", () => showReleaseNotes(false, state.upd.info));
  $("#upd-banner-install")?.addEventListener("click", () => installAvailableUpdate());
  $("#upd-force-install")?.addEventListener("click", () => installAvailableUpdate());
  $("#upd-banner-later")?.addEventListener("click", () => {
    state.upd.dismissed = true;
    state.upd.dismissedVersion = state.upd.info?.version || null;
    $("#upd-banner")?.remove();
  });
}

async function checkForUpdate(silent = false) {
  if (silent && (state.privacy.network.offline || state.privacy.network.updates === false)) return;
  if (state.upd.busy || state.upd.installing) return;
  const prevDismissedVer = state.upd.dismissed ? state.upd.dismissedVersion : null;
  if (!silent) {
    state.upd = { busy: true, installing: false, info: null, error: null, pct: 0, dismissed: false, dismissedVersion: null };
    render();
  } else {
    state.upd.busy = true;
  }
  try {
    const info = await invoke("check_update", { automatic: silent });
    if (info?.available) {
      if (info.mandatory) $("#release-notes")?.close();
      const keepDismissed = silent && !info.mandatory && prevDismissedVer && prevDismissedVer === info.version;
      state.upd = {
        busy: false,
        installing: false,
        info,
        error: null,
        pct: 0,
        dismissed: Boolean(keepDismissed),
        dismissedVersion: keepDismissed ? prevDismissedVer : null,
      };
      if (!keepDismissed || !silent) render();
    } else if (!silent) {
      state.upd = { busy: false, installing: false, info, error: null, pct: 0, dismissed: false, dismissedVersion: null };
      render();
    } else {
      state.upd.busy = false;
      state.upd.info = info;
    }
  } catch (err) {
    if (!silent) {
      state.upd = { busy: false, installing: false, info: null, error: errText(err), pct: 0, dismissed: false, dismissedVersion: null };
      render();
    } else {
      state.upd.busy = false;
    }
  }
}

async function installAvailableUpdate() {
  if (state.upd.installing) return;
  state.upd = { ...state.upd, installing: true, error: null, pct: 0 };
  render();
  let unlisten = null;
  try {
    if (window.__TAURI__?.event?.listen) {
      unlisten = await window.__TAURI__.event.listen("update-progress", (ev) => {
        const { downloaded, total } = ev.payload || {};
        if (total && total > 0) {
          const pct = Math.min(100, Math.round((downloaded / total) * 100));
          if (pct !== state.upd.pct) {
            state.upd.pct = pct;
            const label = t("upd.installing", { pct });
            const btn = $("#upd-install");
            if (btn) btn.textContent = label;
            const bannerBtn = $("#upd-banner-install");
            if (bannerBtn) bannerBtn.textContent = label;
            const forceBtn = $("#upd-force-install");
            if (forceBtn) forceBtn.textContent = label;
            const forceBar = $("#upd-force-bar");
            if (forceBar) forceBar.style.width = `${pct}%`;
          }
        }
      });
    }
    await invoke("install_update");
  } catch (err) {
    const msg = errText(err);
    state.upd = { ...state.upd, installing: false, error: msg };
    render();
    toast(msg);
  } finally {
    if (unlisten) unlisten();
  }
}

// Only Apple's explicit pending-developer-release state is actionable. A
// cache entry is a hint, never sufficient authority for the release itself.
const approvedResults = new Map();
let approvedBusy = "";
function approvedSelection(app,row) {
  const s=row?.state, store=row?.store;
  if (!app || row?.error || !["app_store","mac_app_store"].includes(store) ||
      !app.stores.includes(store) || s?.raw_status!=="PENDING_DEVELOPER_RELEASE" ||
      s.status!=="pending" || !s.app_id || !s.version_name) return null;
  const bundle=(store==="mac_app_store" && app.macos_bundle_id?.trim()) || app.ios_bundle_id?.trim();
  if (!bundle || s.package!==bundle || s.store!==store) return null;
  return {client:state.clients.current,app:app.id,store,account:accountFor(app,"apple")||"default",
    bundle,apple_id:s.app_id,version:s.version_name,build:s.build_number || s.version_code?.toString() || null};
}
function approvedButton(app,row) {
  const target=approvedSelection(app,row);
  if(!target)return "";
  const key=JSON.stringify(target), result=approvedResults.get(key);
  if(result && Date.now()-result.time<900000) return `<div class="small wrap" role="status">${esc(t(result.message))}</div>`;
  const disabled=state.privacy.locked || state.privacy.network.offline || approvedBusy || state.querying;
  return `<div class="approved-actions"><button class="btn sm primary" data-approved="${target.store}" ${disabled?"disabled":""}>${esc(t(approvedBusy===key?"cr.checking":"approved.action"))}</button></div>`;
}
function wireApproved() {
  const app=currentApp();
  if(!app)return;
  for(const button of $$("[data-approved]")) {
    const store=button.dataset.approved;
    const selected=()=>approvedSelection(currentApp(),state.statusByApp[app.id]?.rows.find(r=>r.store===store));
    const target=selected();
    if(!target)continue;
    const key=JSON.stringify(target);
    button.onclick=async()=>{
      if(approvedBusy || state.querying || state.privacy.locked || state.privacy.network.offline || button.disabled)return;
      if(!button.isConnected || JSON.stringify(selected())!==key)return toast(t("approved.changed"));
      const epoch=clientEpoch;
      const active=()=>epoch===clientEpoch && currentApp()?.id===app.id;
      button.disabled=true;
      approvedBusy=key;
      button.textContent=t("cr.checking");
      let refresh=false;
      try {
        const sent=await invoke("release_approved_version",{target,lang:state.lang});
        if(sent && active()) {
          approvedResults.set(key,{time:Date.now(),message:"approved.sent"});
          toast(t("approved.sent"));
          refresh=true;
        }
      }catch(err) {
        if(active()) {
          const code=typeof err==="string" && err.startsWith("approved.")?err:"";
          if(code==="approved.uncertain" || code==="approved.recent")
            approvedResults.set(key,{time:Date.now(),message:code});
          refresh=["approved.changed","approved.uncertain","approved.recent"].includes(code);
          toast(code?t(code):errText(err));
        }
      }finally{
        if(approvedBusy===key)approvedBusy="";
        if(active() && refresh)await refreshStatus(app,[store],true);
        if((location.hash||"#dashboard")==="#dashboard" || location.hash.startsWith("#detail/"))render();
      }
    };
  }
}


// ---------- router ----------
let renderSequence = 0;
async function render() {
  const sequence = ++renderSequence;
  const epoch = clientEpoch;
  const [page, param] = (location.hash || "#dashboard").slice(1).split("/");
  const fn = pages[page] || pages.dashboard;
  const navPage = page === "publish" || page === "detail" ? "dashboard" : page;
  const hidden = currentApp()?.hidden_sections || [];
  document.querySelectorAll("#nav a").forEach(a => {
    const key = a.dataset.page;
    a.classList.toggle("active", key === navPage);
    a.style.display = key !== navPage && OPTIONAL_SECTIONS.includes(key) && hidden.includes(key) ? "none" : "";
  });
  const main = $("#main");
  try {
    const body = await fn(param);
    if (sequence !== renderSequence || epoch !== clientEpoch) return;
    const badges = [state.privacy.locked && "locked",state.privacy.network.offline && "offline",state.privacy.temporary.length && "session"].filter(Boolean);
    const status = badges.length && page !== "settings" ? `<div class="notice small"><a href="#settings/${badges.every(k => k === "offline") ? "network" : "vault"}">${badges.map(k=>esc(t("priv."+k))).join(" · ")}</a></div>` : "";
    const inspect = currentApp() && page === "dashboard" ? `<div class="row" style="justify-content:flex-end"><a href="#inspect">${esc(t("inspect.title"))} →</a></div>` : "";
    main.innerHTML = status + updateBannerHtml() + (page === "dashboard" ? domainCenter.banner() : "") + inspect + body;
    wireUpdateBanner();
    wire(page);
    updateNavBadges();
  } catch (e) {
    if (sequence !== renderSequence || epoch !== clientEpoch) return;
    main.innerHTML = `<div class="alert warn"><div class="t1">${esc(e.message || e)}</div></div>`;
  }
}

// A failing button must never look like nothing happened.
window.addEventListener("error", (e) => toast(t("err.ui") + " · " + (e.message || e.error)));
window.addEventListener("unhandledrejection", (e) => toast(t("err.ui") + " · " + errText(e.reason?.message ? e.reason.message : e.reason)));

async function boot() {
  applyTheme();
  if (window.matchMedia) {
    window.matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => {
      if ((localStorage.getItem("themePref") || "system") === "system") applyTheme();
    });
  }
  $("#theme-toggle")?.addEventListener("click", () => {
    setThemePref(resolvedTheme() === "dark" ? "light" : "dark");
    if ((location.hash || "").startsWith("#settings")) render();
  });
  state.languages = await fetchJson("locales/index.json");
  await loadLang(preferredLang());
  applyTheme();
  try {
    state.clients = await invoke("list_clients");
    let cache;
    [state.info, state.stores, state.lib, cache, state.listable] = await Promise.all([
      invoke("app_info"),
      invoke("list_stores"),
      invoke("list_apps"),
      invoke("cached_status"),
      invoke("listable_stores"),
    ]);
    for (const [id, c] of Object.entries(cache || {})) state.statusByApp[id] = fromCache(c);
    await loadCreds();
    await domainCenter.init();
    renderSidebar();
    if ($("#brand-ver")) $("#brand-ver").textContent = "v" + state.info.version;
    $("#brand-ver")?.addEventListener("click", () => showReleaseNotes());
    $("#foot-version").textContent = t("foot.version", { v: state.info.version });
    updateNavBadges();
  } catch (e) {
    $("#main").innerHTML = `<div class="alert warn"><div class="t1">${esc(e.message || e)}</div></div>`;
    return;
  }
  window.addEventListener("hashchange", () => {
    if (location.hash==="#miniprogram") state.mp.loaded=false;
    render();
  });
  window.addEventListener("focus", () => {
    if (location.hash==="#miniprogram" && !state.mp.edit && !state.mp.busyId && !$("dialog[open]")) {
      state.mp.loaded=false;
      render();
    }
  });
  await render();
  showReleaseNotes(true);
  // Each launch shows the cached state at once, then asks the stores again.
  refreshStatus(currentApp());
  // Check for a newer AppRecch release on launch and every 1 hour thereafter.
  setTimeout(() => checkForUpdate(true), 1500);
  setInterval(() => checkForUpdate(true), 60 * 60 * 1000);
}

boot();
