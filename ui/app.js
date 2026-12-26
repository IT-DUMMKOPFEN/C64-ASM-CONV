"use strict";

const TAURI = window.__TAURI__;
const invoke = (cmd, args) => TAURI.core.invoke(cmd, args);
const $ = (id) => document.getElementById(id);
const NAMES = { acme: "ACME", tass: "64tass", kick: "Kick Assembler" };
const LINE = 18;      // height of an editor line, see style.css
const PAD = 6;
const BIG = 12000;    // more lines are shown without colours

function store(key, value) {
  try {
    if (value === undefined) return localStorage.getItem("c64asmconv." + key);
    localStorage.setItem("c64asmconv." + key, value);
  } catch (e) { /* not available */ }
  return null;
}

const state = {
  lang: store("lang") || ((navigator.language || "de").startsWith("de") ? "de" : "en"),
  theme: store("theme") || "night",
  name: "", path: null,
  result: null, file: 0,
  show: { error: true, warn: true, info: true },
  verdict: null,
  run: 0,             // number of the newest translation
  hist: null,         // id of the current history entry
  checked: null,
  opts: { header: store("header") !== "0", follow: store("follow") !== "0", plain: store("plain") === "1" },
  mark: { src: 0, dst: 0 },
};

// ------------------------------------------------------------------ texts
function t(key, vars) {
  let s = I18N[state.lang][key] ?? key;
  if (vars) for (const k in vars) s = s.split("{" + k + "}").join(vars[k]);
  return s;
}
/** Messages from Rust are "Deutsch / English", split in the middle. */
function msg(m) {
  const p = String(m && m.message ? m.message : m).split(" / ");
  if (p.length < 2) return p[0];
  const half = p.length >> 1;
  return (state.lang === "de" ? p.slice(0, half) : p.slice(half)).join(" / ");
}
const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));
const hex = (v) => "$" + v.toString(16).toUpperCase().padStart(4, "0");
const num = (n) => n.toLocaleString(state.lang === "de" ? "de-DE" : "en-US");

function status(text, kind) {
  $("status").textContent = text;
  $("status").className = kind || "";
}
const fail = (e) => status(msg(e), "err");

function applyLang() {
  document.documentElement.lang = state.lang;
  document.querySelectorAll("[data-i18n]").forEach((e) => { e.textContent = t(e.dataset.i18n); });
  $("btn-lang").textContent = state.lang === "de" ? "EN" : "DE";
  $("btn-swap").title = t("swap");
  $("btn-swap").setAttribute("aria-label", t("swap"));
  applyTheme();
  showDetected(!$("detected").classList.contains("hidden"));
  showNotes();
  showVerdict();
  showFeet();
}
function applyTheme() {
  document.documentElement.dataset.theme = state.theme;
  $("btn-theme").textContent = t(state.theme === "day" ? "night" : "day");
}

// ------------------------------------------------------------------ editors
const text = $("text");
const parts = (id) => ({ box: $(id), gutter: $(id).querySelector(".gutter"), hl: $(id).querySelector(".hl"), mark: $(id).querySelector(".mark") });
const src = parts("src"), dst = parts("dst");

function paint(ed, s, dialect) {
  const n = s.split("\n").length;
  if (ed.lines !== n) {
    ed.lines = n;
    let g = "";
    for (let i = 1; i <= n; i++) g += i + "\n";
    ed.gutter.textContent = g;
  }
  const big = n > BIG;
  ed.box.classList.toggle("plain", big && ed === src);
  if (big) ed.hl.textContent = s + "\n";
  else ed.hl.innerHTML = HL.text(s, dialect) + "\n";
}
function mark(ed, line) {
  ed.mark.innerHTML = line > 0 ? `<div style="top:${(line - 1) * LINE}px"></div>` : "";
}
function reveal(ed, line) {
  const y = (line - 1) * LINE + PAD, b = ed.box;
  if (y < b.scrollTop + LINE || y > b.scrollTop + b.clientHeight - 3 * LINE) b.scrollTop = Math.max(0, y - b.clientHeight / 3);
  b.scrollLeft = 0;
}
const cursorLine = () => text.value.slice(0, text.selectionStart).split("\n").length;

/** Mark the matching line on the other side. */
function follow() {
  const f = state.result && state.result.files[state.file];
  const line = cursorLine();
  mark(src, line);
  if (!f || f.source !== state.result.files[0].source) return mark(dst, 0);
  const i = f.map.indexOf(line);
  mark(dst, i + 1);
  if (i >= 0) reveal(dst, i + 1);
}
function keepVisible() {
  // the text field is as large as its content, so the box has to scroll
  const b = src.box, y = (cursorLine() - 1) * LINE + PAD;
  if (y < b.scrollTop) b.scrollTop = y - PAD;
  else if (y + LINE > b.scrollTop + b.clientHeight - 14) b.scrollTop = y + LINE - b.clientHeight + 20;
}

// ------------------------------------------------------------------ translate
function job() {
  return {
    name: state.name || "source.asm", path: state.path, text: text.value,
    from: $("from").value, to: $("to").value,
    tass_plain: state.opts.plain, header: state.opts.header, follow: state.opts.follow, lang: state.lang,
  };
}

let timer = 0;
function changed(delay) {
  clearTimeout(timer);
  state.checked = null;
  state.verdict = null;
  showVerdict();
  $("empty").classList.toggle("hidden", text.value !== "");
  paint(src, text.value, $("from").value);
  timer = setTimeout(translate, delay ?? Math.min(900, 120 + src.lines / 8));
}

async function translate() {
  clearTimeout(timer);
  const run = ++state.run;
  if (!text.value.trim()) {
    state.result = null;
    showResult();
    return;
  }
  if ($("from").value === $("to").value) {
    state.result = null;
    showResult();
    status(t("same"), "err");
    return;
  }
  try {
    const r = await invoke("convert", { job: job() });
    if (run !== state.run) return;
    state.result = r;
    if (state.file >= r.files.length) state.file = 0;
    showResult();
    status(t("done", { ms: num(r.ms) }), "ok");
    remember();
  } catch (e) {
    if (run === state.run) fail(e);
  }
}

function showResult() {
  const r = state.result, has = !!r;
  for (const b of ["btn-verify", "btn-copy", "btn-save"]) $(b).disabled = !has;
  const sel = $("files");
  sel.classList.toggle("hidden", !has || r.files.length < 2);
  if (has) sel.innerHTML = r.files.map((f, i) => `<option value="${i}">${esc(f.name)}</option>`).join("");
  sel.value = state.file;
  paint(dst, has ? r.files[state.file].text.replace(/\n$/, "") : "", $("to").value);
  mark(dst, 0);
  showNotes();
  showFeet();
}

function showFeet() {
  const r = state.result;
  $("src-name").textContent = text.value ? state.path || state.name || t("unnamed") : "";
  $("src-lines").textContent = text.value ? (r && r.files.length > 1 ? t("lines_all", { n: num(r.lines), f: r.files.length }) : t("lines", { n: num(src.lines || 0) })) : "";
  $("command").textContent = r ? r.command : "";
  $("dst-lines").textContent = r ? t("lines", { n: num(dst.lines || 0) }) : "";
}

const LEVELS = [["error", "error"], ["warn", "warn"], ["info", "infol"]];
function showNotes() {
  const m = state.result ? state.result.messages : [];
  $("filters").innerHTML = LEVELS.map(([l, k]) => {
    const n = m.filter((x) => x.level === l).length;
    return n ? `<button data-level="${l}" class="${state.show[l] ? "" : "off"}" aria-pressed="${state.show[l]}"><span class="${l}">${t(k)}</span> ${n}</button>` : "";
  }).join("");
  const rows = m.map((x, i) => [x, i]).filter(([x]) => state.show[x.level])
    .sort((a, b) => LEVELS.findIndex((l) => l[0] === a[0].level) - LEVELS.findIndex((l) => l[0] === b[0].level) || a[1] - b[1]).slice(0, 600);
  const label = Object.fromEntries(LEVELS);
  $("messages").innerHTML = rows.length
    ? rows.map(([x, i]) => `<li data-i="${i}"><span class="lv ${x.level}">${t(label[x.level])}</span><span class="where" title="${esc(x.source)}">${esc(x.source.split("/").pop())}:${x.line}</span><span>${esc(x[state.lang])}</span></li>`).join("")
    : `<li class="none">${t(state.result ? "no_notes" : "no_source")}</li>`;
}

function jump(i) {
  const m = state.result.messages[i];
  if (m.file < state.result.files.length && state.file !== m.file) {
    state.file = m.file;
    showResult();
  }
  if (m.file === 0) {
    mark(src, m.line);
    reveal(src, m.line);
  }
  const f = state.result.files[state.file];
  let k = f.map.indexOf(m.line);
  if (k < 0) k = f.map.findIndex((x) => x > m.line);
  if (k >= 0) {
    mark(dst, k + 1);
    reveal(dst, k + 1);
  }
}

// ------------------------------------------------------------------ files
function setSource(s, dialect) {
  state.name = s.name;
  state.path = s.path || null;
  state.file = 0;
  state.hist = null;
  text.value = s.text;
  src.box.scrollTop = dst.box.scrollTop = 0;
  if (dialect) setFrom(dialect);
  showDetected(!!dialect && s.detected !== false);
  changed(0);
}
function setFrom(d) {
  const old = $("from").value;
  $("from").value = d;
  if ($("to").value === d) $("to").value = old !== d ? old : d === "acme" ? "tass" : "acme";
  store("to", $("to").value);
}
function showDetected(on) {
  $("detected").classList.toggle("hidden", !on);
  $("detected").textContent = "✓ " + t("detected");
}

async function openFile(path) {
  try {
    const s = path ? await invoke("load_source", { path }) : await invoke("open_source");
    if (!s) return;
    setSource(s, s.dialect);
    status(t("loaded", { p: s.path }));
  } catch (e) { fail(e); }
}

async function save() {
  try {
    let r = await invoke("save_result", { job: job(), target: null, overwrite: false });
    if (!r) return;
    if (r.exists.length) {
      const yes = await ask(`<h2>${t("exists")}</h2><p>${r.exists.map((p) => `<code>${esc(p)}</code>`).join("<br>")}</p>`, t("overwrite"));
      if (!yes) return;
      r = await invoke("save_result", { job: job(), target: r.paths[0], overwrite: true });
    }
    status(t("saved", { p: r.paths.join(", ") }), "ok");
  } catch (e) { fail(e); }
}

async function copy() {
  const s = state.result.files[state.file].text;
  try {
    await navigator.clipboard.writeText(s);
  } catch (e) {
    const a = document.createElement("textarea");
    a.value = s;
    a.style.position = "fixed";
    document.body.append(a);
    a.select();
    document.execCommand("copy");
    a.remove();
  }
  status(t("copied"), "ok");
}

function swap() {
  const r = state.result, from = $("from").value, to = $("to").value;
  if (!r) {
    $("from").value = to;
    $("to").value = from;
    changed(0);
    return;
  }
  // the header comment belongs to the old direction
  const s = r.files[0].text.replace(/^(;|\/\/) C64-ASM-CONV:.*\n(;|\/\/).*\n\n/, "");
  const multi = r.files.length > 1;
  $("from").value = to;
  $("to").value = from;
  // included files are not on the disk in the new language
  setSource({ name: r.files[0].name, path: multi ? null : state.path && state.path.replace(/[^/\\]*$/, r.files[0].name), text: s });
  showDetected(false);
}

// ------------------------------------------------------------------ check
async function verify() {
  const run = state.run;
  state.verdict = "wait";
  showVerdict();
  $("btn-verify").disabled = true;
  try {
    const v = await invoke("verify", { job: job() });
    if (run !== state.run) return;
    state.verdict = v;
    if (v.source.ok && v.result.ok) {
      state.checked = v.equal;
      remember(true);
    }
  } catch (e) {
    state.verdict = null;
    fail(e);
  } finally {
    $("btn-verify").disabled = !state.result;
    showVerdict();
  }
}

function showVerdict() {
  const v = state.verdict, box = $("verdict");
  box.className = "verdict";
  if (!v) { box.textContent = ""; return; }
  if (v === "wait") { box.classList.add("wait"); box.textContent = t("v_wait"); return; }
  const a = NAMES[$("from").value], b = NAMES[$("to").value];
  let s, btn = "";
  if (v.source.missing || v.result.missing) {
    s = t("v_missing", { t: v.source.missing ? a : b });
    btn = `<button class="small" data-act="setup">${t("v_setup")}</button>`;
  } else if (!v.source.ok || !v.result.ok) {
    s = "✗ " + (v.source.ok ? t("v_dst", { t: b }) : t("v_src", { t: a }));
    btn = `<button class="small" data-act="log">${t("v_log")}</button>`;
  } else if (v.equal) {
    s = t(v.padding ? "v_pad" : "v_ok", { n: num(v.source.size - 2), a: hex(v.source.start) });
  } else {
    s = t("v_diff", { d: num(v.diffs), a: hex(v.first_diff) });
  }
  box.classList.add(v.equal ? "ok" : "bad");
  box.innerHTML = `<span>${esc(s)}</span>${btn}`;
}

// ------------------------------------------------------------------ history
let histTimer = 0;
function remember(now) {
  clearTimeout(histTimer);
  if (!state.result) return;
  const r = state.result, body = text.value;
  if (body.length > 3e6) return;
  if (!state.hist) state.hist = Date.now().toString(36) + Math.random().toString(36).slice(2, 8);
  const count = (l) => r.messages.filter((m) => m.level === l).length;
  const entry = {
    id: state.hist, time: Date.now(), name: state.name, path: state.path, from: $("from").value, to: $("to").value,
    lines: r.lines, errors: count("error"), warnings: count("warn"), checked: state.checked,
  };
  histTimer = setTimeout(() => invoke("history_put", { entry, text: body }).catch(() => {}), now ? 0 : 1500);
}

async function showHistory(list) {
  try {
    const v = list || await invoke("history_list");
    const rows = v.map((e) => {
      const d = new Date(e.time).toLocaleString(state.lang === "de" ? "de-DE" : "en-GB", { dateStyle: "short", timeStyle: "short" });
      const x = [d, t("lines", { n: num(e.lines) })];
      if (e.errors) x.push(`<span class="error">${t("n_todo", { n: e.errors })}</span>`);
      if (e.warnings) x.push(`<span class="warn">${t("n_warn", { n: e.warnings })}</span>`);
      if (e.checked === true) x.push(`<span style="color:var(--ok)">✓ ${t("ok_checked")}</span>`);
      if (e.checked === false) x.push(`<span class="error">✗ ${t("bad_checked")}</span>`);
      return `<div data-id="${esc(e.id)}"><span><b>${esc(e.name || t("unnamed"))}</b><small>${NAMES[e.from]} → ${NAMES[e.to]} · ${x.join(" · ")}</small></span>
        <button class="small" data-act="open">${t("hist_open")}</button><button class="small" data-act="del">${t("hist_del")}</button></div>`;
    }).join("");
    modal(`<h2>${t("hist_head")}</h2><p class="hint">${t("hist_hint")}</p>` +
      (v.length ? `<div class="hist">${rows}</div><div class="right-align"><button data-act="clear">${t("hist_clear")}</button></div>` : `<p>${t("hist_empty")}</p>`));
    $("modal-body").onclick = async (ev) => {
      const act = ev.target.dataset && ev.target.dataset.act;
      if (!act) return;
      try {
        if (act === "clear") {
          if (ev.target.dataset.sure) { state.hist = null; showHistory(await invoke("history_remove", { id: "" })); }
          else { ev.target.dataset.sure = "1"; ev.target.textContent = t("hist_sure"); }
          return;
        }
        const e = v.find((x) => x.id === ev.target.closest("[data-id]").dataset.id);
        if (act === "del") {
          if (state.hist === e.id) state.hist = null;
          return showHistory(await invoke("history_remove", { id: e.id }));
        }
        const s = await invoke("history_text", { id: e.id });
        closeModal();
        $("from").value = e.from;
        $("to").value = e.to;
        setSource({ name: e.name, path: e.path, text: s });
        state.hist = e.id;
      } catch (err) { closeModal(); fail(err); }
    };
  } catch (e) { fail(e); }
}

// ------------------------------------------------------------------ dialogs
let modalDone = null, modalFocus = null;
function modal(html) {
  $("modal-body").onclick = null;
  $("modal-body").innerHTML = html;
  if ($("modal").classList.contains("hidden")) modalFocus = document.activeElement;
  $("modal").classList.remove("hidden");
  document.querySelector(".modal-box").scrollTop = 0;
  $("modal-close").focus();
}
function closeModal(answer) {
  $("modal").classList.add("hidden");
  const d = modalDone;
  modalDone = null;
  if (d) d(answer === true);
  if (modalFocus) modalFocus.focus();
}
function ask(html, yes) {
  modal(`${html}<div class="right-align"><button id="m-no">${t("cancel")}</button><button id="m-yes" class="primary">${yes}</button></div>`);
  $("m-no").onclick = () => closeModal();
  $("m-yes").onclick = () => closeModal(true);
  return new Promise((r) => { modalDone = r; });
}

// ------------------------------------------------------------------ KickAss
/** Is this the ACME or 64tass that comes with the app? */
const builtIn = (p) => /asmconv-(acme|64tass)(\.exe)?$/i.test(p || "");
/** Show in the open guide what is found already. */
async function kickState(tools) {
  if (!document.querySelector("#modal-body .kick-state")) return;
  try {
    const v = tools || await invoke("get_tools");
    const own = document.querySelector('#modal-body [data-kind="asm"]') ? await invoke("installed_tools") : {};
    const use = (k) => !k ? "" : !builtIn(v[k]) ? `<button class="small" data-use="${k}" data-path="">${t("use_built")}</button>`
      : own[k] ? `<button class="small" data-use="${k}" data-path="${esc(own[k])}">${t("use_own", { p: esc(own[k]) })}</button>` : "";
    const row = (ok, a, b, k) => `<div class="${ok ? "yes" : "no"}">${ok ? "✓" : "○"} ${t(ok ? a : b)}${ok ? (builtIn(ok) ? ` ${t("built")}` : ` <code>${esc(ok)}</code>`) : ""} ${use(k)}</div>`;
    document.querySelectorAll("#modal-body .kick-state").forEach((e) => {
      e.innerHTML = e.dataset.kind === "asm"
        ? row(v.acme, "a_ok", "a_no", "acme") + row(v.tass, "s_ok", "s_no", "tass") + `<button class="small" data-rescan="1">${t("rescan")}</button>`
        : row(v.kickass, "k_ok", "k_no") + row(v.java, "j_ok", "j_no");
    });
  } catch (e) { fail(e); }
}
async function setKick(path) {
  try {
    const v = await invoke("get_tools");
    v.kickass = path;
    const r = await invoke("set_tools", { tools: v });
    status(t("k_saved", { p: r.kickass }), "ok");
    if ($("p-kickass")) $("p-kickass").value = r.kickass;
    kickState(r);
  } catch (e) { fail(e); }
}
const OS = /Windows/.test(navigator.userAgent) ? "win" : /Mac/.test(navigator.userAgent) ? "mac" : "linux";
/** Dialog with the setup guides and their buttons. */
function guide(html) {
  modal(html);
  $("modal-body").onclick = async (e) => {
    const d = e.target.dataset || {};
    if (e.target.id === "m-ok") return closeModal();
    if (d.lang) { $("btn-lang").click(); return showWelcome(); }
    try {
      if (d.rescan) await kickState();
      if (d.use) {
        const v = await invoke("get_tools");
        v[d.use] = d.path;
        await kickState(await invoke("set_tools", { tools: v }));
      }
      if (d.copy) {
        await navigator.clipboard.writeText(e.target.previousElementSibling.textContent);
        status(t("copied_cmd"), "ok");
        e.target.textContent = "✓";
        setTimeout(() => { e.target.textContent = "⧉"; }, 1200);
      }
      if (d.page) await invoke("open_page", { page: d.page });
      if (d.kick) {
        const p = await invoke("pick_tool", { jar: true });
        if (p) setKick(p);
      }
    } catch (err) { fail(err); }
  };
  document.querySelectorAll(`#modal-body details[data-os="${OS}"]`).forEach((x) => { x.open = true; });
  kickState();
}
const showInstall = () => {
  showHelp();
  const x = $("own");
  if (x) x.scrollIntoView();
};
const showHelp = () => guide(t("help_html"));
const showWelcome = () => guide(t("welcome_html") + `<div class="right-align"><button data-lang="1">${state.lang === "de" ? "English" : "Deutsch"}</button><button id="m-ok" class="primary">${t("start")}</button></div>`);

async function showSettings() {
  let tools;
  try { tools = await invoke("get_tools"); } catch (e) { return fail(e); }
  const rows = [["acme", "ACME"], ["tass", "64tass"], ["kickass", "KickAss.jar"], ["java", "Java"]];
  const o = state.opts;
  modal(`<h2>${t("set_head")}</h2><h3>${t("set_opts")}</h3>
    <label class="check"><input type="checkbox" id="o-header" ${o.header ? "checked" : ""}> <span>${t("opt_header")}</span></label>
    <label class="check"><input type="checkbox" id="o-follow" ${o.follow ? "checked" : ""}> <span>${t("opt_follow")}</span></label>
    <label class="check"><input type="checkbox" id="o-plain" ${o.plain ? "checked" : ""}> <span>${t("opt_plain")}</span></label>
    <h3>${t("set_tools")}</h3><p class="hint">${t("set_hint")}</p>
    ${rows.map(([k, n]) => `<div class="row"><label for="p-${k}">${n}</label><input type="text" id="p-${k}" spellcheck="false" value="${builtIn(tools[k]) ? "" : esc(tools[k])}" placeholder="${k === "acme" || k === "tass" ? t("built") : ""}"><button data-pick="${k}">${t("pick")}</button></div>`).join("")}
    <div class="right-align"><button id="m-inst">${t("inst")}</button><button id="m-ok" class="primary">${t("close")}</button></div>`);
  $("m-inst").onclick = async () => { await put(); showInstall(); };
  const put = async () => {
    try {
      const v = {};
      for (const [k] of rows) v[k] = $("p-" + k).value.trim();
      const r = await invoke("set_tools", { tools: v });
      for (const [k] of rows) if ($("p-" + k)) $("p-" + k).value = builtIn(r[k]) ? "" : r[k];
    } catch (e) { fail(e); }
  };
  for (const [k] of rows) $("p-" + k).onchange = put;
  for (const k of ["header", "follow", "plain"]) {
    $("o-" + k).onchange = (e) => {
      o[k] = e.target.checked;
      store(k, o[k] ? "1" : "0");
      if (text.value) changed(0);
    };
  }
  $("modal-body").onclick = async (e) => {
    if (e.target.id === "m-ok") return closeModal();
    const k = e.target.dataset && e.target.dataset.pick;
    if (!k) return;
    try {
      const p = await invoke("pick_tool", { jar: k === "kickass" });
      if (p) { $("p-" + k).value = p; put(); }
    } catch (err) { fail(err); }
  };
}

// ------------------------------------------------------------------ events
text.addEventListener("input", (e) => {
  // a pasted source: find out what it is
  if (e.inputType === "insertFromPaste" && !state.path) detectNow();
  changed();
  keepVisible();
});
async function detectNow() {
  const d = await invoke("detect", { text: text.value }).catch(() => null);
  if (d && d !== $("from").value) { setFrom(d); changed(0); }
  showDetected(!!d);
}
text.addEventListener("keydown", (e) => {
  if (e.key === "Tab" && !e.shiftKey && !e.ctrlKey && !e.altKey && !e.metaKey) {
    e.preventDefault();
    document.execCommand("insertText", false, "\t");
  }
});
for (const ev of ["keyup", "click"]) text.addEventListener(ev, () => { follow(); if (ev === "keyup") keepVisible(); });

$("btn-open").onclick = () => openFile();
$("btn-new").onclick = () => { setSource({ name: "", path: null, text: "" }); showDetected(false); status(t("ready")); text.focus(); };
$("btn-save").onclick = save;
$("btn-copy").onclick = copy;
$("btn-swap").onclick = swap;
$("btn-verify").onclick = verify;
$("btn-history").onclick = () => showHistory();
$("btn-settings").onclick = showSettings;
$("btn-help").onclick = showHelp;
$("btn-info").onclick = () => modal(t("info_html"));
$("btn-theme").onclick = () => { state.theme = state.theme === "day" ? "night" : "day"; store("theme", state.theme); applyTheme(); };
$("btn-lang").onclick = () => {
  state.lang = state.lang === "de" ? "en" : "de";
  store("lang", state.lang);
  applyLang();
  if (text.value) translate();   // comments in the result change too
};
$("from").onchange = () => { showDetected(false); state.hist = null; changed(0); };
$("to").onchange = () => { store("to", $("to").value); state.hist = null; state.file = 0; changed(0); };
$("files").onchange = (e) => { state.file = +e.target.value; dst.box.scrollTop = 0; showResult(); };
$("filters").onclick = (e) => {
  const b = e.target.closest("[data-level]");
  if (b) { state.show[b.dataset.level] = !state.show[b.dataset.level]; showNotes(); }
};
$("messages").onclick = (e) => { const l = e.target.closest("[data-i]"); if (l) jump(+l.dataset.i); };
$("verdict").onclick = (e) => {
  const a = e.target.dataset.act;
  if (a === "setup") showSettings();
  if (a === "log") {
    const v = state.verdict, bad = v.source.ok ? v.result : v.source;
    modal(`<h2>${NAMES[v.source.ok ? $("to").value : $("from").value]}</h2><pre>${esc(bad.log || "–")}</pre>`);
  }
};
$("modal-close").onclick = () => closeModal();
$("modal").onmousedown = (e) => { if (e.target === $("modal")) closeModal(); };
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && !$("modal").classList.contains("hidden")) return closeModal();
  if (e.key === "F1") { e.preventDefault(); return showHelp(); }
  if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
  const k = e.key.toLowerCase();
  if (k === "o") { e.preventDefault(); openFile(); }
  if (k === "s" && state.result) { e.preventDefault(); save(); }
});
if (TAURI.event) {
  const on = (n, f) => TAURI.event.listen(n, f);
  on("tauri://drag-enter", () => $("drop").classList.remove("hidden"));
  on("tauri://drag-leave", () => $("drop").classList.add("hidden"));
  on("tauri://drag-drop", (e) => {
    $("drop").classList.add("hidden");
    const p = e.payload && e.payload.paths && e.payload.paths[0];
    if (p && /\.jar$/i.test(p)) setKick(p);
    else if (p) openFile(p);
  });
}

// ------------------------------------------------------------------ start
const to = store("to");
$("to").value = NAMES[to] ? to : "tass";
if ($("to").value === "acme") $("from").value = "tass";
applyLang();
paint(src, "", "acme");
showResult();
status(t("ready"));
if (!store("welcome")) {
  store("welcome", "1");
  showWelcome();
}
