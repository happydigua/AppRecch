// App availability is shared by platforms for the same Apple app. Keep this
// read on demand and in memory. A store review result says nothing about an
// individual storefront.
const storefronts = (() => {
  // Apple uses three-letter territory IDs, Intl.DisplayNames needs two.
  // UN M49 alpha-3/alpha-2 pairs, plus TW and Apple's Kosovo identifiers.
  const codes = new Map(`
    ABWAW AFGAF AGOAO AIAAI ALAAX ALBAL ANDAD AREAE ARGAR ARMAM ASMAS ATAAQ ATFTF ATGAG
    AUSAU AUTAT AZEAZ BDIBI BELBE BENBJ BESBQ BFABF BGDBD BGRBG BHRBH BHSBS BIHBA BLMBL
    BLRBY BLZBZ BMUBM BOLBO BRABR BRBBB BRNBN BTNBT BVTBV BWABW CAFCF CANCA CCKCC CHECH
    CHLCL CHNCN CIVCI CMRCM CODCD COGCG COKCK COLCO COMKM CPVCV CRICR CUBCU CUWCW CXRCX
    CYMKY CYPCY CZECZ DEUDE DJIDJ DMADM DNKDK DOMDO DZADZ ECUEC EGYEG ERIER ESHEH ESPES
    ESTEE ETHET FINFI FJIFJ FLKFK FRAFR FROFO FSMFM GABGA GBRGB GEOGE GGYGG GHAGH GIBGI
    GINGN GLPGP GMBGM GNBGW GNQGQ GRCGR GRDGD GRLGL GTMGT GUFGF GUMGU GUYGY HKGHK HMDHM
    HNDHN HRVHR HTIHT HUNHU IDNID IMNIM INDIN IOTIO IRLIE IRNIR IRQIQ ISLIS ISRIL ITAIT
    JAMJM JEYJE JORJO JPNJP KAZKZ KENKE KGZKG KHMKH KIRKI KNAKN KORKR KWTKW LAOLA LBNLB
    LBRLR LBYLY LCALC LIELI LKALK LSOLS LTULT LUXLU LVALV MACMO MAFMF MARMA MCOMC MDAMD
    MDGMG MDVMV MEXMX MHLMH MKDMK MLIML MLTMT MMRMM MNEME MNGMN MNPMP MOZMZ MRTMR MSRMS
    MTQMQ MUSMU MWIMW MYSMY MYTYT NAMNA NCLNC NERNE NFKNF NGANG NICNI NIUNU NLDNL NORNO
    NPLNP NRUNR NZLNZ OMNOM PAKPK PANPA PCNPN PERPE PHLPH PLWPW PNGPG POLPL PRIPR PRKKP
    PRTPT PRYPY PSEPS PYFPF QATQA REURE ROURO RUSRU RWARW SAUSA SDNSD SENSN SGPSG SGSGS
    SHNSH SJMSJ SLBSB SLESL SLVSV SMRSM SOMSO SPMPM SRBRS SSDSS STPST SURSR SVKSK SVNSI
    SWESE SWZSZ SXMSX SYCSC SYRSY TCATC TCDTD TGOTG THATH TJKTJ TKLTK TKMTM TLSTL TONTO
    TTOTT TUNTN TURTR TUVTV TWNTW TZATZ UGAUG UKRUA UMIUM URYUY USAUS UZBUZ VATVA VCTVC
    VENVE VGBVG VIRVI VNMVN VUTVU WLFWF WSMWS XKSXK XKXXK YEMYE ZAFZA ZMBZM ZWEZW
  `.trim().split(/\s+/).map(pair => [pair.slice(0,3), pair.slice(3)]));
  const groups = ["available", "preorder", "pending", "blocked", "unavailable", "selected", "unknown"];
  const text = key => t(key === "unknown" ? "status.unknown" : "regions." + key);
  function target(app, store) {
    if (!app?.stores.includes(store) || !["app_store","mac_app_store"].includes(store)) return null;
    const bundle = (store === "mac_app_store" && app.macos_bundle_id?.trim()) || app.ios_bundle_id?.trim();
    if (!bundle) return null;
    const row = state.statusByApp[app.id]?.rows.find(r => r.store === store);
    const current = !row?.error && row?.state?.package === bundle && row.state.store === store;
    return {client:state.clients.current, app:app.id, store, bundle, account:accountFor(app,"apple") || "default",
      apple_id:current ? row.state.app_id || null : null};
  }
  function button(app, store) {
    if (!target(app,store)) return "";
    const why = state.privacy.locked ? "priv.locked" : state.privacy.network.offline ? "priv.offline" : null;
    return `<div class="row regions-entry"><button type="button" class="btn sm" data-regions="${store}" aria-haspopup="dialog" ${why ? "disabled" : ""}>
      <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" aria-hidden="true"><circle cx="12" cy="12" r="9"/><ellipse cx="12" cy="12" rx="4" ry="9"/><path d="M3 12h18"/></svg>
      ${esc(t("regions.title"))}</button>${why ? `<span class="muted small">${esc(t(why))}</span>` : ""}</div>`;
  }
  function names(rows,lang) {
    let display;
    try { display = new Intl.DisplayNames([lang], {type:"region", fallback:"none"}); } catch {}
    return rows.map(r => {
      const short = codes.get(r.code) || (r.code.length===2 ? r.code : "");
      const name = (short && display?.of(short)) || r.code;
      return {...r, name, short, state:groups.includes(r.state) ? r.state : "unknown"};
    }).sort((a,b) => a.name.localeCompare(b.name,lang));
  }
  function list(rows,filter,search) {
    const q = search.trim().toLocaleLowerCase(state.lang);
    const code = search.trim().toUpperCase();
    const matchesCode = r => r.code === code || r.short === code;
    const exact = /^[A-Z]{2,3}$/.test(code) && rows.some(matchesCode);
    const items = rows.filter(r => (!filter || filter===r.state) && (exact ? matchesCode(r) :
      r.name.toLocaleLowerCase(state.lang).includes(q) || r.code.includes(code) || r.short.includes(code)));
    return items.map(r => {
      const color = ({available:"s-live", blocked:"s-rejected", pending:"s-pending", preorder:"s-in_review"})[r.state] || "s-unknown";
      const detail = [...r.reasons, ...(["pending","preorder"].includes(r.state) && r.release_date ? [r.release_date] : [])].join(" · ");
      return `<li><div><bdi>${esc(r.name)}</bdi> <bdi class="muted small">${esc(r.code)}</bdi>
        ${detail ? `<div class="small muted wrap"><bdi>${esc(detail)}</bdi></div>` : ""}</div>
        <span class="pill ${color}">${esc(text(r.state))}</span></li>`;
    }).join("") || `<li class="muted">${esc(t("regions.empty"))}</li>`;
  }
  function report(body, data) {
    const rows = names(data.regions,state.lang);
    const count = key => rows.filter(row => row.state===key).length;
    const filters = ["",...groups.filter(k => k==="available" || count(k))];
    body.innerHTML = `<div class="regions-filters">${filters.map(k =>
      `<button type="button" class="btn sm" data-filter="${k}" aria-pressed="${!k}">${esc(k ? text(k) : t("st.filter.all"))} <b>${k ? count(k) : rows.length}</b></button>`
    ).join("")}</div>
      <input type="search" class="regions-query" placeholder="${esc(t("regions.search"))}" aria-label="${esc(t("regions.search"))}" autocomplete="off">
      <ul class="regions-list" aria-live="polite"></ul>
      <div class="muted small">${typeof data.automatic==="boolean" ? esc(t(data.automatic?"regions.autoOn":"regions.autoOff")) : ""}
      <div>${esc(t("dash.updated",{time:new Date().toLocaleString(state.lang)}))}</div></div>`;
    const input = $("input",body), results=$("ul",body);
    const buttons = $$("[data-filter]",body);
    let filter = "";
    function draw() {
      results.innerHTML = list(rows, filter, input.value);
      results.scrollTop = 0;
    }
    for (const btn of buttons) btn.onclick = () => {
      filter=btn.dataset.filter;
      for (const other of buttons) other.setAttribute("aria-pressed",String(btn===other));
      draw();
    };
    input.oninput = draw;
    draw();
  }

  function open(store) {
    const app = currentApp(), selected = target(app,store);
    if (!selected || state.privacy.locked || state.privacy.network.offline || $("#regions-dialog")) return;
    const epoch = clientEpoch;
    const dialog = document.createElement("dialog");
    dialog.id="regions-dialog";
    dialog.className="modal";
    dialog.setAttribute("aria-labelledby","regions-title");
    dialog.innerHTML = `<header><div class="small muted wrap"><bdi>${esc(app.name)}</bdi> · ${esc(storeName(findStore(store)))}</div>
      <h2 id="regions-title">${esc(t("regions.title"))}</h2>
      <div class="small muted">${esc(t("regions.scope"))}</div></header>
      <section class="regions-body"></section>
      <footer class="row"><button type="button" class="btn" data-reload>${esc(t("dash.refresh"))}</button>
      <button type="button" autofocus class="btn primary" data-close>${esc(t("cfg.finish"))}</button></footer>`;
    const body=$(".regions-body",dialog), reload=$("[data-reload]",dialog);
    const close=()=>dialog.close();
    $("[data-close]",dialog).onclick=close;
    window.addEventListener("hashchange",close);
    dialog.onclose=()=>{window.removeEventListener("hashchange",close);dialog.remove();};
    document.body.append(dialog);
    dialog.showModal();
    const current = () => {
      if (!dialog.open) return false;
      if (epoch!==clientEpoch || state.privacy.locked || state.privacy.network.offline ||
          JSON.stringify(target(currentApp(),store))!==JSON.stringify(selected)) {
        close();
        return false;
      }
      return true;
    };
    async function load() {
      if (reload.disabled || !current()) return;
      reload.disabled=true;
      body.innerHTML=`<div role="status" class="muted">${esc(t("dash.querying"))}</div>`;
      try {
        const result=await invoke("apple_availability",{target:selected});
        if(current()) report(body,result);
      } catch (e) {
        if (!current()) return;
        const error=["regions.failed","regions.changed","approved.denied"].includes(e) ? t(e)
          : ["network_offline","vault_locked"].includes(e) ? errText(e) : t("regions.failed");
        body.innerHTML=`<div role="alert" class="notice err">${esc(error)}</div>`;
      } finally { reload.disabled=false; }
    }
    reload.onclick=load;
    load();
  }
  return {button,open};
})();
