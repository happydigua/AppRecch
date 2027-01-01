// Kept in the current webview only. No inventory or target is written to
// web storage. All mutations go through the customer-scoped core commands.
"use strict";
const domainCenter = (() => {
  const providers = {
    cloudflare: ["Cloudflare", "https://dash.cloudflare.com/"],
    aws: ["AWS ACM", "https://console.aws.amazon.com/acm/"],
    azure: ["Azure", "https://portal.azure.com/"],
    gcp: ["Google Cloud", "https://console.cloud.google.com/"],
    alibaba: ["Alibaba Cloud", "https://yundun.console.aliyun.com/"],
    tencent: ["Tencent Cloud", "https://console.cloud.tencent.com/ssl"],
    vercel: ["Vercel", "https://vercel.com/dashboard"],
    netlify: ["Netlify", "https://app.netlify.com/"],
    caddy: ["Caddy", "https://caddyserver.com/docs/automatic-https"],
    certbot: ["Certbot", "https://certbot.eff.org/"],
  };
  const fresh = () => ({ rows: [], settings: { days: [], notify: false }, q: "", filter: "all", busy: "", error: "", expanded: new Set() });
  let ui = fresh();
  let serial = 0;
  const T = (key, args) => esc(t("tls." + key, args));
  const label = (key) => esc(t(key));
  const cli = () => state.clients.current;
  const isPage = () => location.hash.split("/")[0] === "#domains";
  const offline = () => state.privacy.network.offline;
  const paused = () => offline() || state.privacy.network.refresh === false;
  const message = (err) => typeof err === "string" && (err.startsWith("tls.") || err === "priv.locked") ? t(err) : errText(err);
  const file = r => r.target.role === "file";
  const cert = r => file(r) ? r.local : r.latest?.cert;
  const date = v => v == null ? "—" : esc(new Date(v * 1000).toLocaleString(state.lang, { dateStyle: "medium", timeStyle: "short", calendar: "gregory" }));
  const options = (items, selected) => Object.entries(items).map(([v, text]) =>
    `<option value="${esc(v)}" ${selected === v ? "selected" : ""}>${text}</option>`).join("");
  const apps = r => state.lib.apps.filter(a => r.target.apps.includes(a.id));
  const fmtHost = (host, port) => (host.includes(":") ? "["+host+"]" : host) + (port && port !== 443 ? ":"+port : "");
  const endpoint = r => fmtHost(r.target.host, r.target.port);
  const rowRef = r => ({ id:r?.id || "", rev:r?.rev || "" });
  const count = () => state.privacy.locked ? 0 : ui.rows.filter(r => r.severity > 0).length;
  const notify = () => count() ? T("attention",{n:count()}) : "";
  const banner = () => {
    if (!count()) return "";
    const top=ui.rows.find(r=>r.severity);
    const related=apps(top).map(a=>esc(a.name)).join(" · ");
    return `<a href="#domains" class="tls-banner"><b>${T("title")}</b><span>${notify()} · <bdi>${esc(endpoint(top))}</bdi> · ${label(top.issues[0])}${related?" · "+related:""}</span><span>→</span></a>`;
  };
  const invokeFor = (cmd,args={}) => invoke(cmd,{client:cli(),...args});
  const action = data => invokeFor("domains_action",{action:data});
  function reset() {
    serial++;
    ui = fresh();
    $("#tls-dialog")?.remove();
    $(".tls-banner")?.remove();
    $("#tls-center")?.remove();
  }
  async function load() {
    if (state.privacy.locked) { reset(); return; }
    const ticket = ++serial;
    try {
      const data = await action({op:"list"});
      if (ticket === serial && Array.isArray(data?.rows)) Object.assign(ui, data, {error:""});
    } catch(err) {
      if (ticket === serial) {
        ui.rows = [];
        ui.error = message(err);
      }
    }
  }
  async function init() {
    await load();
    window.__TAURI__?.event?.listen("domains-changed", async () => {
      if (ui.busy || state.privacy.locked) return;
      await load();
      updateNavBadges();
      if (isPage() && !$("#tls-dialog")) draw();
      if ((location.hash || "#dashboard") === "#dashboard") {
        $(".tls-banner")?.remove();
        $("#main")?.insertAdjacentHTML("afterbegin",banner());
      }
    });
  }
  const kind = role => role === "cdn" ? "CDN" : T(role);
  const purpose = p => ({api:"API",cdn:"CDN",webhook:"Webhook",web:label("det.website")})[p] || T(p);
  const purposes = () => Object.fromEntries(["web","api","login","pay","privacy","support","cdn","webhook","download","other"].map(k=>[k,purpose(k)]));
  const button = (act,title,style="",disabled=false) =>
    `<button type="button" class="btn ${style}" data-tls="${act}" ${disabled ? "disabled":""}>${title}</button>`;
  function status(r) {
    if (r.issues.length) return r.issues.map(code => `<span class="tls-chip tls-s${Number(r.severity)}">${label(code)}</span>`).join(" ");
    if (file(r)) return `<span class="tls-chip">${T("file")}</span>`;
    return r.latest?.verified ? `<span class="tls-chip tls-good">${T("ok")}</span>` :
      `<span class="tls-chip">${T("unchecked")}</span>`;
  }
  function facts(pairs) {
    return `<dl class="tls-facts">${pairs.filter(([,value])=>value!=="" && value!=null).map(([key,value])=>
      `<div><dt>${key}</dt><dd>${value}</dd></div>`).join("")}</dl>`;
  }
  function block(c) {
    return facts([
      [T("issuer"),esc(c.issuer) || "—"],
      [label("sg.colExp"),date(c.start)+" → "+date(c.end)],
      ["SAN",`<bdi dir="ltr">${esc(c.names.join(" · ")) || "—"}</bdi>`],
      [label("sg.colFp"),`<code dir="ltr">${esc(c.fingerprint)}</code>`],
    ]);
  }
  function detail(r) {
    const h=r.target, c=cert(r), last=r.latest, prev=r.previous || (r.previous_file?{cert:r.previous_file}:null), provider=providers[h.provider];
    const yes=b=>label(b?"sup.yes":"sup.no");
    const appsText=apps(r).map(a=>`<bdi>${esc(a.name)}</bdi>`).join(" · ");
    const managed=h.managed ? T("managed") : T("manual");
    return `<div class="tls-details">
      ${!file(r) ? `<div class="small muted">${T("scope")}</div>` : ""}
      ${facts([[label("nav.apps"),appsText],[T("purpose"),purpose(h.purpose)],
        [T("origin"),h.origin?`<bdi dir="ltr">${esc(h.origin)}</bdi>`:""],
        [T("registration"),esc(h.registration)],
        [T("renew"),!file(r)?managed:""],
        [T("checked"),!file(r) ? date(r.checked):""],
        [T("lastGood"),!file(r)?date(r.last_good):""],
        [T("watch"),h.watch ? paused()?label("priv.disabled"):date(r.next_check):""]
      ])}
      ${r.error && last ? `<p class="tls-caution">${T("cached")} · ${date(last.at)}</p>` : ""}
      ${last ? facts([[T("matches"),yes(last.name_ok)],[T("trusted"),yes(last.chain_ok)],[T("handshakeOk"),yes(last.verified)]]) : ""}
      ${c ? block(c) : ""}
      ${prev ? `<section class="tls-change"><strong>${T("changed")}</strong>${prev.at?" · "+date(prev.at):""}
        <p>${date(prev.cert.end)} → ${date(c.end)}</p>
        <code dir="ltr">${esc(prev.cert.fingerprint)}</code> → <code dir="ltr">${esc(c.fingerprint)}</code></section>`:""}
      ${!file(r) && r.local ? `<h3>${T("file")} · ${r.error?T("cached"):!c?T("unchecked"):c.fingerprint===r.local.fingerprint?T("same"):T("different")}</h3>${block(r.local)}` : ""}
      <div class="row tls-actions">
        ${button("edit",label("apps.edit"),"sm")}
        ${file(r)?button("replace",T("replace"),"sm"):button("compare",T("compare"),"sm")}
        ${!file(r)&&r.local?button("detach",T("detach"),"sm"):""}
        ${provider ? `<button class="btn sm" data-open-url="${esc(provider[1])}" ${offline()||!state.privacy.network.links?"disabled":""}>${esc(provider[0])} ↗</button>` : ""}
        ${button("remove",label("cr.delete"),"sm danger")}
      </div></div>`;
  }
  function timeLeft(r, c) {
    if (r.remaining == null) return "—";
    if (r.remaining <= 0) return label("sg.expired");
    if (r.remaining === 1 && c && typeof Intl.RelativeTimeFormat === "function") {
      const seconds = Math.max(1, c.end - Date.now() / 1000);
      const [unit, size] = seconds >= 7200 ? ["hour",3600] : seconds >= 60 ? ["minute",60] : ["second",1];
      return esc(new Intl.RelativeTimeFormat(state.lang).format(Math.max(1, Math.round(seconds / size)),unit));
    }
    return esc(t("sg.daysLeft",{n:r.remaining}));
  }
  function row(r) {
    const h=r.target, c=cert(r), p=providers[h.provider], list=apps(r);
    const days=timeLeft(r,c);
    const info=[file(r) ? "" : kind(h.role),p?esc(p[0]):"",h.origin?`<bdi dir="ltr">${esc(h.origin)}</bdi>`:purpose(h.purpose),
      h.watch?(paused()?label("priv.disabled"):T("monitoring")):""].filter(Boolean).join(" · ");
    return `<article class="tls-record" data-id="${esc(r.id)}">
      <div class="tls-line">
        <div class="tls-host"><strong dir="ltr">${esc(endpoint(r))}</strong>
          <span class="small muted">${info}</span>
          ${list.length?`<span class="small">${list.map(a=>`<bdi>${esc(a.name)}</bdi>`).join(" · ")}</span>`:""}
        </div>
        <div class="tls-results">${status(r)}${(r.previous || r.previous_file) && !r.error ? `<small>${T("changed")}</small>`:""}</div>
        <div class="tls-dates">
          ${r.error && c ? `<span>${T("cached")} · ${label("sg.colExp")}</span>` : `<b>${days}</b>`}
          <span class="muted small">${c ? date(c.end) : ""}</span>
          ${h.registration ? `<span class="small">${T("registration")} · <bdi>${esc(h.registration)}</bdi></span>` : ""}
        </div>
        <div class="tls-actions">${!file(r)?button("check",label("li.check"),"sm",offline()||!!ui.busy):""}
        <button type="button" aria-expanded="${ui.expanded.has(r.id)}" class="btn sm" data-tls="more">${label("act.details")} ${ui.expanded.has(r.id)?"⌃":"⌄"}</button></div>
      </div>${ui.expanded.has(r.id)?detail(r):""}</article>`;
  }
  function visible() {
    const q=ui.q.trim().toLowerCase();
    return ui.rows.filter(r=>{
      if(ui.filter==="risk" && !r.severity || ui.filter==="current" && !r.target.apps.includes(state.lib.current))return false;
      if(ui.filter==="file" && !file(r) || ui.filter==="unchecked" && (file(r)||r.checked))return false;
      return !q || [endpoint(r), r.target.origin, r.target.provider, ...apps(r).map(a=>a.name),...(cert(r)?.names||[])].join(" ").toLowerCase().includes(q);
    });
  }
  function summary(){
    const all=ui.rows;
    const stats=[
      [T("hosts"),new Set(all.filter(r=>!file(r)).map(r=>r.target.host)).size],
      [label("sg.kind.certificate"),new Set(all.flatMap(r=>[cert(r)?.fingerprint,r.local?.fingerprint]).filter(Boolean)).size],
      [T("monitoring"),paused()?0:all.filter(r=>r.target.watch).length],
      [T("risk"),count()],
    ];
    return stats.map(([name,n],i)=>`<div class="${i===3&&n?"tls-caution":""}"><span>${name}</span><b>${n}</b></div>`).join("");
  }
  function draw() {
    const container=$("#tls-rows");
    if(!container){updateNavBadges();return;}
    $("#tls-summary").innerHTML=summary();
    const rows=visible();
    container.innerHTML=rows.length?rows.map(row).join(""):`<div class="tls-empty muted">${T("empty")}</div>`;
    const bulk=$('[data-tls="all"]');
    bulk.disabled=offline()||!!ui.busy||!rows.some(r=>!file(r));
    $("#tls-running").textContent=ui.busy;
    $("#tls-stop").hidden=!ui.busy;
    $("#tls-empty").hidden=ui.rows.length>0;
    $("#tls-list").hidden=!ui.rows.length;
    $("#tls-exports").hidden=!ui.rows.length;
    $("#tls-feedback").textContent=ui.error;
    updateNavBadges();
  }
  async function page() {
    await load();
    if(state.privacy.locked)return `<div class="card"><h1>${T("title")}</h1><a href="#settings/vault">${label("priv.unlock")} →</a></div>`;
    return `<div id="tls-center">
      <header class="head">
        <div><h1>${T("title")}</h1><span class="muted small">${label("client.label")} · ${esc(clientName(currentClient()))}</span></div>
        <div class="tls-actions">${button("prefs",T("reminders"))}${button("add","+ "+T("add"),"primary")}</div>
      </header>
      <div id="tls-summary" class="card"></div>
      <div class="tls-tools">
        <div class="tls-actions">${button("bulk",T("bulk"),"sm")}${button("file",T("openFile"),"sm")}</div>
        <div class="tls-actions" id="tls-exports">${button("calendar",T("calendar"),"sm")}${button("report",T("report"),"sm")}</div>
      </div>
      <div id="tls-feedback" class="tls-caution" role="alert"></div>
      <div class="tls-actions"><span class="small" id="tls-running" role="status"></span><button type="button" class="btn sm" id="tls-stop" data-tls="stop" hidden>${label("cr.cancel")}</button></div>
      <div class="card tls-empty" id="tls-empty">
        <svg width="54" height="54" viewBox="0 0 48 48" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><circle cx="20" cy="21" r="16"/><path d="M4 21h32M20 5Q5 21 20 37Q35 21 20 5Z"/><path d="M22 23l10-4 10 4v7q0 9-10 13-10-4-10-13Z" fill="var(--panel)"/><path d="m27 30 4 4 6-7"/></svg>
        <h2>${T("intro")}</h2>
        <form id="tls-quick" class="tls-actions">
          <input type="text" name="host" autocomplete="off" required maxlength="1024" dir="ltr" placeholder="api.example.com" aria-label="${T("host")}">
          <button class="btn primary" ${offline()?"disabled":""}>${T("quick")}</button>
        </form>
      </div>
      <section id="tls-list">
        <div class="tls-tools">
          <input type="search" id="tls-search" placeholder="${T("search")}" aria-label="${T("search")}" value="${esc(ui.q)}">
          <select id="tls-filter" aria-label="${label("col.status")}">${options({all:label("st.filter.all"),risk:T("risk"),unchecked:T("unchecked"),current:label("nav.currentApp"),file:T("file")},ui.filter)}</select>
          ${button("all",label("cr.checkAll"),"primary",true)}
        </div>
        <div class="card" id="tls-rows"></div>
      </section>
      <footer class="muted small">${T("scope")} ${T("private")}</footer>
    </div>`;
  }

  function field(title,control){return `<label class="field">${title}${control}</label>`}
  function box(name,title,checked=false,value="1") {
    return `<label class="check"><input type="checkbox" name="${name}" value="${esc(value)}" ${checked?"checked":""}><span>${title}</span></label>`;
  }
  function appBoxes(ids){
    if(!state.lib.apps.length)return "";
    return `<fieldset><legend>${label("nav.apps")}</legend><div class="tls-select">${state.lib.apps.map(a=>box("apps",esc(a.name),ids.includes(a.id),a.id)).join("")}</div></fieldset>`;
  }
  function update(data){
    if(!data)return;
    serial++;
    Object.assign(ui,data,{error:""});
    draw();
  }
  function dialog(title,body,onSubmit,submit=label("push.save")){
    const d=document.createElement("dialog");
    d.className="modal";
    d.id="tls-dialog";
    d.innerHTML=`<form autocomplete="off">
      <h2>${title}</h2>${body}
      <div class="tls-caution" role="alert"></div>
      <div class="tls-actions tls-footer">${button("cancel",label("cr.cancel"))}<button type="submit" class="btn primary">${submit}</button></div>
    </form>`;
    document.body.append(d);
    const form=$("form",d);
    $('[data-tls="cancel"]',d).onclick=()=>d.close();
    d.onclose=()=>d.remove();
    const owner=ui;
    form.onsubmit=async e=>{
      e.preventDefault();
      const btn=$('button[type="submit"]',form);
      const alert=$('[role="alert"]',form);
      alert.textContent="";
      btn.disabled=true;
      try{
        const data=await onSubmit(new FormData(form),form,btn);
        if(ui!==owner || data===false)return;
        d.close();
        ui.q="";ui.filter="all";
        $("#tls-search").value="";
        $("#tls-filter").value="all";
        update(data);
        toast(t("cr.saved"));
      }catch(error){if(owner===ui)alert.textContent=message(error)}
      finally{btn.disabled=!!$("#tls-preview:not([hidden])",form) && !$('[name="selected"]:checked',form)}
    };
    d.showModal();
    return form;
  }
  function edit(r){
    const h=r?.target||{host:"",port:443,role:"service",origin:"",purpose:"web",provider:"",registration:"",apps:state.lib.current?[state.lib.current]:[]};
    const local=h.role==="file";
    const net=local?"":`<div class="tls-pair">
      ${field(T("host"),`<input name="host" dir="ltr" placeholder="api.example.com" required maxlength="1024" value="${esc(h.host)}">`)}
      ${field(T("port"),`<input type="number" name="port" dir="ltr" min="1" max="65535" required value="${esc(h.port)}">`)}
      </div>${field(T("role"),`<select name="role">${options({service:kind("service"),cdn:"CDN",origin:kind("origin")},h.role)}</select>`)}
      <div id="tls-origin">${field(T("originHint"),`<input name="origin" dir="ltr" placeholder="origin.example.com" maxlength="1024" value="${esc(h.origin)}">`)}</div>
      <div class="tls-pair even">
      ${field(T("provider"),`<select name="provider">${options({"":"—",...Object.fromEntries(Object.entries(providers).map(([k,v])=>[k,v[0]]))},h.provider)}</select>`)}
      ${field(T("registration")+" (UTC)",`<input name="registration" type="date" min="1970-01-01" max="9998-12-31" value="${esc(h.registration)}">`)}</div>
      ${box("managed",T("managed"),h.managed)}
      ${box("watch",T("watch"),h.watch)}
      <div class="muted small">${T("scope")} ${paused()?label("priv.disabled"):""}</div>`;
    const form=dialog(r?label("apps.edit"):T("add"),`${net}
      ${field(T("purpose"),`<select name="purpose">${options(purposes(),h.purpose)}</select>`)}
      ${appBoxes(h.apps)}`,async data=>{
      const target=local?{...h}:{
        role:data.get("role"),origin:data.get("role")==="origin"?data.get("origin").trim():"",
        host:data.get("host").trim(),port:Number(data.get("port")),provider:data.get("provider"),
        registration:data.get("registration"),watch:data.has("watch"),managed:data.has("managed")
      };
      target.apps=data.getAll("apps");
      target.purpose=data.get("purpose");
      if(r && !local && ["host","port","role","origin"].some(k=>h[k]!==target[k]) && !await askYes(t("tls.reset")))return false;
      if(!form.isConnected)return false;
      return action({op:"save",...rowRef(r),target});
    });
    if(!local){
      const role=$('[name="role"]',form);
      role.onchange=()=>{
        $("#tls-origin",form).hidden=role.value!=="origin";
        $('[name="origin"]',form).required=role.value==="origin";
      };
      role.onchange();
    }
  }
  function prefs(){
    dialog(T("reminders"),`${box("notify",T("notify"),ui.settings.notify)}
      ${field(T("days"),`<input name="days" dir="ltr" required value="${esc(ui.settings.days.join(", "))}" maxlength="48">`)}
      <div class="small muted">${T("rules")}</div>`,data=>{
      const days=data.get("days").trim().split(/[,，،\s]+/).map(Number);
      if(days.length>8 || days.some(n=>!Number.isInteger(n)||n<1||n>365)) throw "tls.invalid";
      return action({op:"settings",settings:{notify:data.has("notify"),days}});
    });
  }
  function suggested(){
    const hosts=[];
    for(const app of state.lib.apps){
      try{
        const url=new URL(app.privacy_url);
        if(["https:","http:"].includes(url.protocol)&&!url.username&&!url.password)hosts.push(url.host);
      }catch{}
    }
    return [...new Set(hosts)];
  }
  function bulk(){
    const candidates=suggested();
    let preview=null;
    const form=dialog(T("bulk"),`<div id="tls-input">
      ${field(T("oneLine"),'<textarea name="hosts" dir="ltr" rows="6" required maxlength="131072" placeholder="example.com&#10;api.example.com:8443"></textarea>')}
      <input type="file" id="tls-text-file" accept=".txt,.csv" aria-label="${T("bulk")}">
      ${candidates.length?button("suggest",T("suggest"),"sm"):""}
      </div>
      <div id="tls-preview" hidden></div>${appBoxes([])}
      <div class="small muted">${T("private")}</div>`,async (data,node,btn)=>{
      if(!preview){
        const hosts=data.get("hosts").split(/\r?\n/);
        if(!hosts.length||hosts.length>500)throw "tls.invalid";
        preview=await invokeFor("domains_preview",{hosts});
        const output=$("#tls-preview",node);
        output.hidden=false;
        $("#tls-input",node).hidden=true;
        $('[name="hosts"]',node).disabled=true;
        output.innerHTML=`<div class="tls-select">${preview.map((h,i)=>h.invalid_line?
          `<span class="bad">${T("invalidLine",{n:h.invalid_line})}</span>`:h.exists?
          `<span class="muted"><bdi>${esc(fmtHost(h.host,h.port))}</bdi> · ${T("duplicate")}</span>`:
          box("selected",`<bdi dir="ltr">${esc(fmtHost(h.host,h.port))}</bdi>`,true,String(i))).join("")}</div>`;
        output.insertAdjacentHTML("beforeend",button("back",label("add.back"),"sm"));
        $('[data-tls="back"]',output).onclick=()=>{
          preview=null;output.replaceChildren();output.hidden=true;
          $("#tls-input",node).hidden=false;
          $('[name="hosts"]',node).disabled=false;
          btn.disabled=false;btn.textContent=t("tls.preview");
        };
        btn.textContent=t("cr.importDo");
        output.onchange=()=>{btn.disabled=!$('[name="selected"]:checked',output)};
        return false;
      }
      const hosts=data.getAll("selected").map(i=>fmtHost(preview[i].host,preview[i].port));
      if(!hosts.length)throw "tls.invalid";
      return action({op:"import",hosts,apps:data.getAll("apps")});
    },T("preview"));
    const boxArea=$('[name="hosts"]',form);
    const suggest=$('[data-tls="suggest"]',form);
    if(suggest)suggest.onclick=()=>{boxArea.value=[boxArea.value,...candidates].filter(Boolean).join("\n")};
    $("#tls-text-file",form).onchange=async e=>{
      const f=e.target.files[0];
      if(!f)return;
      try {
        if(f.size>131072 || !/\.(csv|txt)$/i.test(f.name))throw "tls.invalid";
        const text=await f.text();
        if(/-----BEGIN |[\0]/.test(text))throw "tls.invalid";
        boxArea.value=text.trim();
      }catch{$('[role="alert"]',form).textContent=t("tls.invalid")}
    };
  }
  async function runChecks(rows,confirm) {
    if(offline()||ui.busy||!rows.length)return;
    const owner=ui;
    if(confirm && !await askYes(t("tls.confirm",{n:rows.length})))return;
    if(owner!==ui || ui.busy)return;
    ui.stop=false;
    let stale=false;
    try{
      for (let i=0;i<rows.length && !ui.stop && owner===ui;i++){
        const r=rows[i];
        ui.busy=`${t("cr.checking")} ${i+1} / ${rows.length} · ${endpoint(r)}`;
        draw();
        try{
          const view=await action({op:"check",...rowRef(r)});
          if(owner===ui) update(view);
        }catch(err){
          if(err!=="tls.stale" || owner!==ui)throw err;
          stale=true;
        }
      }
      if(stale && owner===ui){
        await load();
        if(owner===ui)toast(t("tls.stale"));
      }
    }finally{if(owner===ui){ui.busy="";draw()}}
  }
  async function handle(act,r,dropped=null){
    const owner=ui;
    switch(act){
      case "add":return edit();
      case "edit":return edit(r);
      case "bulk":return bulk();
      case "prefs":return prefs();
      case "more":
        if(ui.expanded.has(r.id))ui.expanded.delete(r.id);else ui.expanded.add(r.id);
        draw();return;
      case "stop":ui.stop=true;return;
      case "all":return runChecks(visible().filter(r=>!file(r)),true);
      case "check":return runChecks([r],false);
      case "remove":
        if(owner===ui && await askYes(t("tls.delete",{host:endpoint(r)})) && owner===ui) {
          const result=await action({op:"remove",...rowRef(r)});
          if(owner===ui)update(result);
        }
        return;
      case "detach":{
        const result=await action({op:"detach",...rowRef(r)});
        if(owner===ui)update(result);
        return;
      }
      case "compare":
      case "replace":
      case "file":{
        if(act==="replace" && (!await askYes(t("tls.replaceAsk",{host:endpoint(r)})) || owner!==ui))return;
        const view=await invokeFor("domains_file",{...rowRef(r),dropped});
        if(view && owner===ui){
          const saved=view.rows.find(item=>item.id===r?.id || !ui.rows.some(old=>old.id===item.id));
          if(saved)ui.expanded.add(saved.id);
          ui.q="";ui.filter="all";
          update(view);
          if(isPage())await render();
        }
        return;
      }
      case "calendar":
      case "report":
        if(act==="report" && !await askYes(t("tls.exportPrivacy")))return;
        if(owner===ui && await invokeFor("domains_export",{calendar:act==="calendar"}))toast(t("cr.saved"));
        return;
    }
  }
  function wire(){
    const center=$("#tls-center");
    if(!center)return;
    draw();
    $("#tls-search").oninput=e=>{ui.q=e.target.value;draw()};
    $("#tls-filter").onchange=e=>{ui.filter=e.target.value;draw()};
    center.addEventListener("click",async e=>{
      const b=e.target.closest("[data-tls]");
      if(!b)return;
      const id=b.closest("[data-id]")?.dataset.id;
      const owner=ui;
      try{await handle(b.dataset.tls,owner.rows.find(r=>r.id===id))}
      catch(err){if(owner===ui)toast(message(err))}
    });
    $("#tls-quick").onsubmit=async e=>{
      e.preventDefault();
      if(offline()||ui.busy)return;
      const owner=ui;
      const btn=$("button",e.target);
      btn.disabled=true;
      try{
        const hosts=[new FormData(e.target).get("host")];
        const [expected]=await invokeFor("domains_preview",{hosts});
        if(owner!==ui)return;
        if(expected.invalid_line)throw "tls.invalid";
        if(expected.exists)throw "tls.duplicate";
        const view=await action({op:"import",hosts,apps:[]});
        if(owner!==ui)return;
        const added=view.rows.find(r=>r.target.role==="service" && r.target.host===expected.host && r.target.port===expected.port);
        update(view);
        e.target.reset();
        if(added)await runChecks([added],false);
      }catch(err){if(owner===ui)toast(message(err))}
      finally{btn.disabled=false}
    };
  }
  async function drop(paths) {
    if (state.privacy.locked || $("#tls-dialog")) return;
    if (paths.length!==1 || !/\.(cer|crt|der|pem)$/i.test(paths[0])) return toast(t("tls.invalidFile"));
    const owner=ui;
    try { await handle("file",null,paths[0]); }
    catch (err) { if(owner===ui)toast(message(err)); }
  }
  return {page, wire, reset, init, load, banner, count, drop};
})();
