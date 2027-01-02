// Interfaz de ReFile. Todo nombre de archivo se pinta como texto, nunca como HTML.
const raw = window.__TAURI__.core.invoke;
const { listen } = window.__TAURI__.event;
const win = window.__TAURI__.window.getCurrentWindow();

const $ = (id) => document.getElementById(id);

// ── Idioma ───────────────────────────────────────────────
// Se traduce solo el texto escrito aquí, nunca lo que se pinta: un archivo puede llamarse «Papelera».
const lang = await raw("language");
const { default: words, engine } = lang === "en" ? await import("./en.js") : {};
const fill = (s, args) => s.replace(/\{(\d)\}/g, (_, i) => args[i]);
/** tr("texto") o tr`texto con ${huecos}`. */
function tr(text, ...args) {
  const key = Array.isArray(text) ? text.reduce((a, part, i) => `${a}{${i - 1}}${part}`) : text;
  return fill(words?.[key] ?? key, args);
}
const patterns = Object.entries(engine ?? {}).sort((a, b) => b[0].length - a[0].length).map(([es, en]) =>
  [new RegExp(`^${es.replace(/[.*+?^$()|[\]\\/]/g, "\\$&").replace(/\{(\d)\}/g, "([^]*?)")}$`), en]);
/** Traduce un mensaje del motor, también lo que lleve dentro. */
function said(text) {
  if (!words || typeof text !== "string") return text;
  if (engine[text]) return engine[text];
  for (const [es, en] of patterns) {
    const m = es.exec(text);
    if (m) return fill(en, m.slice(1).map(said));
  }
  return text;
}
/** Lo que el motor explica con palabras dentro de una respuesta. */
function explained(x) {
  if (Array.isArray(x)) for (const i of x) explained(i);
  else if (x && typeof x === "object") for (const [k, v] of Object.entries(x)) typeof v === "string" ? ["why", "reason", "refuse", "error", "label"].includes(k) && (x[k] = said(v)) : explained(v);
  return x;
}
const WORDY = new Set(["analyze", "apply", "restore", "undo", "undo_tidied", "paste", "transfer_to", "recycle_spares", "bin_restore", "bin_erase", "update_state", "update_check", "format_drives"]);
const invoke = !words ? raw : async (command, args) => {
  let r;
  try { r = await raw(command, args); } catch (e) { throw said(e); }
  if (command === "list_dir" && r.refuse) r.refuse = said(r.refuse);
  if (command === "pick_folder" && r) r[1] = said(r[1]);
  return WORDY.has(command) ? explained(r) : r;
};
const LOCALE = words ? (navigator.language.startsWith("en") ? navigator.language : "en-US") : "es-ES";
document.documentElement.lang = lang;
if (words) {
  for (const el of document.querySelectorAll("[title], [aria-label]")) for (const a of ["title", "aria-label"]) if (el.hasAttribute(a)) el.setAttribute(a, tr(el.getAttribute(a)));
  for (const el of document.querySelectorAll("nav h2, #avance-que, dialog button")) if (el.textContent) el.textContent = tr(el.textContent);
}

function h(tag, props = {}, ...kids) {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(props ?? {})) {
    if (v == null || v === false) continue;
    if (k.startsWith("on")) el.addEventListener(k.slice(2), v);
    else if (k in el && k !== "list") el[k] = v;
    else el.setAttribute(k, v === true ? "" : v);
  }
  el.append(...kids.flat(Infinity).filter((x) => x != null && x !== false));
  return el;
}

const ICONS = {
  atras: "M20 12H4M11 5l-7 7 7 7", adelante: "M4 12h16M13 5l7 7-7 7", subir: "M12 20V4M5 11l7-7 7 7", bajar: "M12 4v16M5 13l7 7 7-7",
  recargar: "M20 12a8 8 0 1 1-2.5-5.8M20 3v5h-5", quitar: "M5 5l14 14M19 5L5 19", mas: "M12 5v14M5 12h14", menos: "M4 12h16",
  cuadro: "M5 5h14v14H5z", flecha: "M9 5l7 7-7 7", asc: "M5 15l7-7 7 7", desc: "M5 9l7 7 7-7",
  lateral: "M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM9 4v16",
  carpeta: "M3 7a2 2 0 0 1 2-2h4l2 3h8a2 2 0 0 1 2 2v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z", casa: "M4 11l8-7 8 7v8a1 1 0 0 1-1 1h-4v-6H9v6H5a1 1 0 0 1-1-1z",
  disco: "M5 6h14l2 8v4H3v-4zM3 14h18M17 16h.01", reloj: "M4 12a8 8 0 1 0 2.5-5.8M4 3v5h5M12 8v4l3 2", reglas: "M4 7h9M17 7h3M4 17h3M11 17h9M15 5v4M9 15v4",
  ordenar: "M4 6h10M4 12h7M4 18h4M17 8v11M13.500 15.500l3.500 3.500 3.500-3.500", fuera: "M14 4h6v6M20 4l-9 9M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5",
  escritorio: "M3 5h18v11H3zM8 20h8M12 16v4", descargas: "M12 4v11M7 11l5 5 5-5M4 20h16", documento: "M6 3h8l4 4v14H6zM14 3v4h4M9 12h6M9 16h6",
  imagen: "M4 5h16v14H4zM4 16l5-5 4 4 2-2 5 5M15 9h.01", musica: "M9 18V6l10-2v12M9 18a2.500 2.500 0 1 1-5 0 2.500 2.500 0 0 1 5 0zM19 16a2.500 2.500 0 1 1-5 0 2.500 2.500 0 0 1 5 0z",
  video: "M3 6h12v12H3zM15 10l6-3v10l-6-3z", nueva: "M12 8v8M8 12h8M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z", renombrar: "M4 8h9M4 16h9M4 8v8M17 4v16M15 4h4M15 20h4M20 8v8",
  papelera: "M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v5M14 11v5", detalles: "M4 6h16M4 12h16M4 18h16", cuadricula: "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z",
  panel: "M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM15 4v16",
  cortar: "M8.500 8.500L20 20M8.500 15.500L20 4M8.500 6a2.500 2.500 0 1 1-5 0 2.500 2.500 0 0 1 5 0zM8.500 18a2.500 2.500 0 1 1-5 0 2.500 2.500 0 0 1 5 0z",
  pegar: "M9 5H6v16h12V5h-3M9 3h6v4H9zM12 11v6M9.500 14.500L12 17l2.500-2.500", ruta: "M9 15l6-6M10 6l2-2a4.200 4.200 0 0 1 6 6l-2 2M14 18l-2 2a4.200 4.200 0 0 1-6-6l2-2",
  ajustes: "M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6zM19.400 13.500l1.600 1.300-2 3.400-2-.800a7 7 0 0 1-2 1.200L14.700 21h-4l-.400-2.400a7 7 0 0 1-2-1.200l-2 .800-2-3.400 1.700-1.300a7 7 0 0 1 0-3l-1.700-1.300 2-3.400 2 .800a7 7 0 0 1 2-1.200L10.700 3h4l.300 2.400a7 7 0 0 1 2 1.200l2-.800 2 3.400-1.600 1.300a7 7 0 0 1 0 3z",
  caja: "M4 7h16v13H4zM3 4h18v3H3zM10 11h4", sacar: "M4 14v6h16v-6M12 15V4M7 9l5-5 5 5", mapa: "M4 4h16v16H4zM4 13h9M13 4v16M13 9h7", repetidos: "M8 8h12v12H8zM4 16V4h12",
  dos: "M4 5h16v14H4zM12 5v14", anclar: "M9 4h6l-1 6 3 3H7l3-3zM12 13v7", info: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 11v5M12 8h.01", ojo: "M2 12s4-7 10-7 10 7 10 7-4 7-10 7S2 12 2 12zM12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6z",
  deshacer: "M9 14L4 9l5-5M4 9h10a6 6 0 0 1 0 12h-3", terminal: "M3 5h18v14H3zM7 9l3 3-3 3M12 15h5",
  orden: "M7 20V4M3 8l4-4 4 4M17 4v16M13 16l4 4 4-4", buscar: "M10.500 4a6.500 6.500 0 1 0 0 13 6.500 6.500 0 0 0 0-13zM15.300 15.300L20 20",
  tema: "M12 3a9 9 0 1 0 0 18zM12 3a9 9 0 0 1 0 18M12 8h7.500M12 12h9M12 16h7.500",
  teclado: "M3 6h18v12H3zM7 10h.01M11 10h.01M15 10h.01M18 10h.01M8 14h8",
  copiar: "M9 9h11v11H9zM5 15H4V4h11v1", escudo: "M12 3l8 3v6c0 5-3.500 8-8 9-4.500-1-8-4-8-9V6zM9 9l6 6M15 9l-6 6", quieto: "M6 4h12v16l-6-4-6 4z",
};
const NS = "http://www.w3.org/2000/svg";
function draw(cls, ...paths) {
  const svg = document.createElementNS(NS, "svg");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("aria-hidden", "true");
  svg.setAttribute("class", cls);
  for (const [d, c] of paths) {
    const p = document.createElementNS(NS, "path");
    p.setAttribute("d", d);
    if (c) p.setAttribute("class", c);
    svg.append(p);
  }
  return svg;
}
const glyph = (name) => draw("", [ICONS[name]]);
const icon = (name, label, onclick, disabled = false) =>
  h("button", { className: "icono", title: label, "aria-label": label, onclick, disabled, type: "button" }, glyph(name));
const tool = (name, label, onclick, disabled = false, cls = "") =>
  h("button", { className: `herramienta ${cls}`, onclick, disabled }, glyph(name), label);

const KINDS = [
  ["imagen", tr("Imagen"), "jpg jpeg png gif webp bmp heic heif avif tif tiff svg psd ico"], ["video", tr("Vídeo"), "mp4 mkv mov avi webm wmv m4v"],
  ["audio", tr("Audio"), "mp3 wav flac m4a aac ogg opus"], ["doc", tr("Documento"), "pdf doc docx odt rtf txt md epub ppt pptx"],
  ["hojac", tr("Hoja de cálculo"), "xls xlsx xlsm ods csv tsv"], ["zip", tr("Comprimido"), "zip rar 7z tar gz xz iso"], ["app", tr("Aplicación"), "exe msi msix bat ps1 dll sys"],
  ["codigo", tr("Código"), "js ts jsx tsx json xml yaml yml html htm css py rs c h cpp cs java go php rb sh sql ipynb toml ini lua"],
].map(([k, label, v]) => [k, label, new Set(v.split(" "))]);
const extOf = (name) => (name.lastIndexOf(".") > 0 ? name.split(".").pop().toLowerCase() : "");
const kindOf = (name) => KINDS.find(([, , set]) => set.has(extOf(name)));
const typeOf = (it) => (it.dir ? tr("Carpeta") : [kindOf(it.name)?.[1] ?? tr("Archivo"), extOf(it.name).toUpperCase()].filter(Boolean)[words ? "reverse" : "slice"]().join(" ")); // «Imagen PNG», «PNG Image»
const folderIcon = () => draw("ico", ["M2 6a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2z", "atras"], ["M2 10h20v8a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2z", "delante"]);
const thumb = (kind, side, path) => `http://miniatura.localhost/${kind}/${side}/${encodeURIComponent(path)}`;
/** Enseña `el` y lo cambia por esa imagen cuando llegue; si no llega, se queda. */
const arrived = new Set();
function later(el, src, className) {
  const img = h("img", { className, alt: "", draggable: false, onload: () => { arrived.add(src); el.replaceWith(img); }, onerror: () => { arrived.delete(src); if (img.isConnected) img.replaceWith(el); }, src });
  return arrived.has(src) ? img : el; // ya vista: sin pasar otra vez por el genérico
}
/** El icono de su clase, que sale al momento. Los que traen el suyo lo cambian después. */
function fileIcon(path, isDir, own = true) {
  const ext = extOf(base(path));
  const plain = h("img", { className: "sys", alt: "", draggable: false, src: isDir ? "http://miniatura.localhost/c/32/" : `http://miniatura.localhost/g/32/${encodeURIComponent(ext)}`, onerror: () => plain.replaceWith(isDir ? folderIcon() : glyph("documento")) });
  return (isDir ? own : ["exe", "lnk", "ico", "url", "cur", "msc"].includes(ext)) ? later(plain, thumb("i", 32, path), "sys") : plain;
}

const nf = new Intl.NumberFormat(LOCALE, { maximumFractionDigits: 1, useGrouping: "always" });
const num = (n) => nf.format(n);
const size = (b) => {
  const u = ["B", "KB", "MB", "GB", "TB"];
  let i = 0;
  while (b >= 1024 && i < 4) { b /= 1024; i++; }
  return `${nf.format(i < 2 ? Math.round(b) : b)} ${u[i]}`;
};
const plural = (n, one, many) => `${num(n)} ${n === 1 ? one : many}`;
const files = (n) => plural(n, tr("archivo"), tr("archivos"));
const day = new Intl.DateTimeFormat(LOCALE, { dateStyle: "medium" });
const hour = new Intl.DateTimeFormat(LOCALE, { timeStyle: "short" });
const short = new Intl.DateTimeFormat(LOCALE, { dateStyle: "short", timeStyle: "short" });
const base = (p) => p.replace(/\\+$/, "").split("\\").pop() || p;
// «Downloads» en el disco, «Descargas» para el usuario: el mismo nombre que en el lateral.
const known = new Map();
const label = (p) => known.get(p.replace(/\\+$/, "").toLowerCase()) ?? base(p);
const byName = new Intl.Collator(lang, { numeric: true, sensitivity: "base" }).compare;
const sum = (a) => a.reduce((t, x) => t + x.size, 0);

const ago = (ms) => {
  const m = (Date.now() - ms) / 60000;
  if (m < 0 || m >= 7 * 1440) return short.format(ms);
  if (m < 1) return tr("ahora mismo");
  if (m < 60) return tr`hace ${Math.floor(m)} min`;
  return m < 1440 ? tr`hace ${Math.floor(m / 60)} h` : tr`hace ${Math.floor(m / 1440)} d`;
};

let toastTimer;
/** Mensaje breve abajo. `act` es un botón opcional: [texto, qué hace]. */
function toast(text, act) {
  $("brindis").replaceChildren(h("span", {}, String(text)), ...(act ? [h("button", { className: "boton", onclick: () => { $("brindis").hidden = true; act[1](); } }, act[0])] : []));
  $("brindis").hidden = false;
  $("brindis").classList.toggle("con-boton", !!act);
  // Por encima de la barra de botones de abajo, si la hay: tapados no se pueden pulsar.
  const bars = [...document.querySelectorAll(".vista > .mando, .vista > .pie")].filter((b) => b.offsetParent).map((b) => b.getBoundingClientRect().top);
  $("brindis").style.bottom = `${innerHeight - Math.min(innerHeight - 16, ...bars) + 10}px`;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => ($("brindis").hidden = true), act ? 9000 : 5000);
}

function ask(title, body, yes, no = tr("Cancelar")) {
  $("pregunta-titulo").textContent = title;
  $("pregunta-texto").replaceChildren(...[body].flat());
  $("pregunta-si").textContent = yes;
  $("pregunta-no").textContent = no;
  const d = $("pregunta");
  d.returnValue = "no";
  d.showModal();
  return new Promise((ok) => d.addEventListener("close", () => ok(d.returnValue === "si"), { once: true }));
}

/** Pregunta con varias salidas. Devuelve el valor de la elegida, o null si se cancela. */
function choose(title, body, options) {
  const d = h("dialog", { className: "opciones", "aria-label": title });
  const close = (value) => () => d.close(value);
  d.append(h("h2", {}, title), h("div", { className: "cosas" }, body), h("div", { className: "fila" }, h("button", { className: "boton", onclick: close("") }, tr("Cancelar")), h("span", { className: "hueco" }),
    options.map(([value, text], i) => h("button", { className: i ? "boton" : "boton principal", autofocus: !i, onclick: close(value) }, text))));
  document.body.append(d);
  d.showModal();
  return new Promise((ok) => d.addEventListener("close", () => { d.remove(); ok(d.returnValue || null); }, { once: true }));
}

// Operaciones largas: ventana con avance y botón de cancelar.
listen("avance", ({ payload: [what, done, total] }) => {
  $("avance-que").textContent = said(what);
  const bar = $("avance-barra");
  if (total) { bar.max = total; bar.value = done; } else bar.removeAttribute("value");
  const bytes = what.startsWith("Copiando");
  const f = bytes ? size : num;
  $("avance-num").textContent = total ? tr`${f(done)} de ${f(total)}` : files(done);
});
$("pregunta-no").addEventListener("click", () => $("pregunta").close("no"));
$("avance").addEventListener("cancel", (e) => e.preventDefault());
$("avance-parar").addEventListener("click", () => { $("avance-parar").disabled = true; invoke("cancel"); });
async function busy(title, stoppable, command, args) {
  $("avance-que").textContent = title;
  $("avance-num").textContent = "";
  $("avance-barra").removeAttribute("value");
  $("avance-parar").disabled = false;
  $("avance-parar").hidden = !stoppable;
  $("avance").showModal();
  try { return await invoke(command, args); } finally { $("avance").close(); }
}

// Algo se ha colocado solo: se avisa y se refresca lo que esté a la vista.
listen("ordenado", ({ payload: { root, moved, point } }) => {
  const [from, to] = moved[0];
  const back = async () => {
    try { const r = await invoke("undo_tidied", { points: [point] }); toast(r.failed.length ? tr`${files(r.failed.length)} sin poder volver. Mira las Reglas de ${label(root)}` : tr`${files(r.restored)} de vuelta en ${label(root)}`); } catch (e) { toast(e); }
    returned();
  };
  toast(moved.length === 1 ? tr`${base(from)} se ha colocado en ${label(root)} › ${to.split("\\").slice(0, -1).join(" › ")}` : tr`${files(moved.length)} de ${label(root)} se han colocado solos`, [tr("Deshacer"), back]);
  for (const t of panes()) if (t.shows && (t.loc?.type === "points" || (t.loc?.type === "dir" && sameDir(t.loc.path, root)))) t.shows();
});
/** Algo ha vuelto a su sitio: carpetas y puntos de restauración a la vista han cambiado. */
const returned = () => { for (const t of panes()) if (t.shows && ["points", "dir"].includes(t.loc?.type)) t.shows(); };
listen("devuelto", returned);
// Windows, o uno de nuestros avisos, pide enseñar un sitio.
async function visitBound() {
  for (const p of await invoke("bound")) {
    const loc = p.type === "dir" ? dir(p.path) : { type: p.type };
    const open = tabs.find((t) => !t.second && !t.asleep?.second && (p.type === "dir" ? t.loc?.type === "dir" && sameDir(t.loc.path, p.path) : t.loc?.type === p.type));
    const tab = open ?? (await newTab(loc));
    if (open) { activate(open); await open.waking; }
    if (p.pick?.length) await tab.update?.(p.pick);
  }
}
let started;
// De uno en uno: el archivo que hay que marcar llega cuando su carpeta puede estar aún abriéndose.
let visiting = new Promise((r) => (started = r));
const hearing = listen("ir", () => (visiting = visiting.then(visitBound).catch(toast)));
// Los fallos de la interfaz también quedan en el registro.
addEventListener("error", (e) => invoke("note", { text: `${e.message} (${e.filename}:${e.lineno})` }));
addEventListener("unhandledrejection", (e) => invoke("note", { text: String(e.reason?.stack ?? e.reason) }));

// ── Pestañas y paneles ───────────────────────────────────
// Una pestaña es un panel que puede llevar otro al lado (`second`, cuyo `owner` es la pestaña).
// `active` es el panel con el foco. Todos siguen montados aunque no se vean, y así conservan su estado.
const tabs = [];
const closed = [];
let active = null;
const top = (p) => p?.owner ?? p;
const panes = () => tabs.flatMap((t) => (t.second ? [t, t.second] : [t]));

function makePane(owner = null) {
  const pane = { owner, loc: null, back: [], fwd: [], title: "", glyph: "carpeta", node: h("div", { className: "vista", role: "tabpanel" }) };
  const focus = () => { if (active !== pane && top(active) === top(pane)) { active = top(pane).last = pane; chrome(); } };
  pane.node.addEventListener("mousedown", focus, true);
  pane.node.addEventListener("focusin", focus);
  return pane;
}
function newTab(loc, at = tabs.length) {
  const tab = makePane();
  tab.box = h("div", { className: "hojas" }, tab.node);
  tabs.splice(at, 0, tab);
  $("main").append(tab.box);
  activate(tab);
  return go(tab, loc).then(() => tab);
}
function activate(pane) {
  active = pane.owner ? pane : pane.last ?? pane;
  for (const t of tabs) t.box.hidden = t !== top(pane);
  chrome();
  active.node.querySelector(".lista")?.focus();
  if (top(pane).asleep) wake(top(pane));
}
/** Una pestaña de la última vez: se ve su nombre, pero no se lee hasta que se pulsa. */
function sleepingTab(loc, second) {
  const tab = makePane();
  tab.box = h("div", { className: "hojas", hidden: true }, tab.node);
  Object.assign(tab, { loc, asleep: { loc, second } }, nameOf(loc));
  tabs.push(tab);
  $("main").append(tab.box);
}
function wake(tab) {
  const { loc, second } = tab.asleep;
  tab.asleep = tab.loc = null; // como una recién abierta: si ya no existe, acaba en Inicio
  tab.waking = go(tab, loc).then(() => second && split(tab, second));
}
const nameOf = (loc) => loc.type === "dir" ? { title: label(loc.path), glyph: "carpeta" }
  : { home: { title: tr("Inicio"), glyph: "casa" }, points: { title: tr("Puntos de restauración"), glyph: "reloj" }, rules: { title: tr("Reglas"), glyph: "reglas" }, bin: { title: tr("Papelera"), glyph: "papelera" }, settings: { title: tr("Ajustes"), glyph: "ajustes" } }[loc.type];
function closeTab(pane) {
  const tab = top(pane);
  const i = tabs.indexOf(tab);
  if (tab.loc) closed.push({ loc: tab.loc, second: tab.second?.loc ?? tab.asleep?.second, at: i });
  tabs.splice(i, 1);
  tab.box.remove();
  if (!tabs.length) { newTab(HOME); return win.close(); }
  if (tab === top(active)) activate(tabs[Math.min(i, tabs.length - 1)]); else chrome();
}
function closeMany(keep) {
  for (const t of tabs.filter((t) => !keep(t))) closeTab(t);
}
async function reopen() {
  const c = closed.pop();
  if (!c) return toast(tr("No hay pestañas cerradas que recuperar"));
  const t = await newTab(c.loc, Math.min(c.at, tabs.length));
  if (c.second) await split(t, c.second);
}
/** Otra igual al lado: mismo sitio, historial, desplazamiento y segundo panel. */
async function duplicate(pane) {
  const from = top(pane);
  // Antes de abrir la otra: una lista oculta no sabe decir por dónde iba.
  const scroll = new Map([from, from.second].filter(Boolean).map((p) => [p, p.node.querySelector(".lista")?.scrollTop]));
  const copy = (a, b) => {
    b.back = [...a.back];
    b.fwd = [...a.fwd];
    const list = b.node.querySelector(".lista");
    if (list) list.scrollTop = scroll.get(a) ?? 0;
  };
  const tab = await newTab(from.loc, tabs.indexOf(from) + 1);
  copy(from, tab);
  if (from.second) { await split(tab, from.second.loc); copy(from.second, tab.second); }
  else if (from.asleep?.second) await split(tab, from.asleep.second);
  chrome();
}
async function split(tab, loc) {
  tab.second = makePane(tab);
  tab.box.append(tab.second.node);
  await go(tab.second, loc);
  if (top(active) === tab) activate(tab.second);
}
/** Pone o quita el segundo panel. Al quitarlo se queda el que tiene el foco. */
async function toggleSplit() {
  const tab = top(active);
  if (!tab.second) return split(tab, tab.loc.type === "dir" ? tab.loc : HOME);
  const { second } = tab;
  const keep = active === second && second.loc;
  tab.second = tab.last = null;
  second.node.remove();
  if (keep) await go(tab, keep);
  activate(tab);
}
const otherPane = (pane) => { const t = top(pane); return t.second ? (pane === t ? t.second : t) : null; };

/** Cambia lo que enseña un panel. `parts` son los hijos de la vista. */
function show(tab, title, glyphName, ...parts) {
  Object.assign(tab, { title, glyph: glyphName, filter: null, shows: null, update: null, redo: null, news: null, step: null, drives: null });
  tab.node.replaceChildren(...parts.flat().filter(Boolean));
  if (top(tab) === top(active)) chrome();
}

const dir = (path) => ({ type: "dir", path });
const HOME = { type: "home" }, POINTS = { type: "points" }, RULES = { type: "rules" }, BIN = { type: "bin" }, SETTINGS = { type: "settings" };
const same = (a, b) => a?.type === b?.type && a?.path === b?.path && a?.page === b?.page && (a?.at ?? 0) === (b?.at ?? 0);
const settingsOf = (page) => ({ type: "settings", page });
const usageOf = (path, at = path) => ({ type: "usage", path, at });
const repeatedOf = (path) => ({ type: "repeated", path });
// Pedirlo desde un menú enseña lo último que se midió y, mientras se mira, mide de nuevo por detrás.
const seeUsage = (tab, path) => go(tab, { ...usageOf(path), fresh: true });
const seeRepeated = (tab, path) => { repeats.delete(path); return go(tab, repeatedOf(path)); };

// ── Comprimidos ──────────────────────────────────────────
const ARCHIVE = /\.(zip|rar|7z|cbz|cbr|cb7|zip\.001|7z\.001|tar|tgz|txz|tbz2|tzst|tar\.(gz|xz|bz2|zst))$/i;
const isArchive = (name) => ARCHIVE.test(name);
const isDisc = (name) => /\.iso$/i.test(name);
/** Ejecuta algo que puede necesitar la contraseña de un comprimido: la pide y repite. */
async function withKey(run) {
  for (;;) {
    try { return await run(); } catch (e) {
      const m = /^#clave (mal|falta) (.*)$/s.exec(e);
      if (!m) throw e;
      if (!(await askKey(m[2], m[1] === "mal"))) throw tr("Sin la contraseña no se puede abrir");
    }
  }
}
async function askKey(file, wrong) {
  for (;;) {
    const input = h("input", { type: "password", "aria-label": tr("Contraseña"), autocomplete: "off" });
    const wait = ask(tr`${base(file)} tiene contraseña`, [h("p", {}, wrong ? tr("Esa no es. Prueba otra vez.") : tr("Escríbela para ver lo que hay dentro. ReFile la olvida al cerrarse.")), input], tr("Abrir"));
    input.focus();
    if (!(await wait) || !input.value) return false;
    try { await invoke("unlock", { file, password: input.value }); return true; } catch (e) { if (!/^#clave/.test(e)) throw e; wrong = true; }
  }
}
async function extract(file, items, dest, folder) {
  try {
    const r = await withKey(() => busy(tr("Preparando la extracción"), true, "extract", { file, items, dest, folder }));
    toast(tr`${files(r.files)} en ${folder ? base(r.made[0]) : label(dest)}, ${size(r.bytes)}. Ctrl+Z lo deshace`);
    await refreshAll();
    return r.made;
  } catch (e) { toast(e); }
}
async function compress(items, format) {
  try {
    const made = await busy(tr("Preparando la compresión"), true, "compress", { items, format });
    toast(tr`${base(made)} creado`);
    await refreshAll();
    for (const p of panes()) if (p.loc?.type === "dir" && sameDir(p.loc.path, parentOf(made))) p.update?.([made]);
  } catch (e) { toast(e); }
}
async function openDisc(pane, path) {
  try { const root = await invoke("mount", { path }); await sidebar(); await go(pane, dir(root)); toast(tr("Es de solo lectura. Se expulsa al salir de ReFile, o con clic derecho en el lateral")); } catch (e) { toast(e); }
}
async function eject(letter) {
  await invoke("eject", { letter });
  for (const p of panes()) if (p.loc?.path?.toUpperCase().startsWith(`${letter}:`)) await go(p, HOME, "stay");
  await sidebar();
  chrome();
}

/** Va a un sitio dentro del panel. `mode`: undefined apunta en el historial; "stay" no. */
async function go(tab, loc, mode, pick) {
  if (!tab) return newTab(loc); // recién enseñada, aún no hay ninguna pestaña
  // Manda lo último que se ha pedido, aunque lo anterior tarde más en cargar. Poner al día lo que se ve no cuenta
  // como pedir nada: no estorba a quien ya va a otro sitio.
  if (mode && tab.going && same(tab.loc, loc) && !same(tab.going, loc)) return false;
  const turn = (tab.turn = (tab.turn ?? 0) + 1), late = () => tab.turn !== turn;
  tab.going = loc;
  let data;
  const load = {
    dir: () => withKey(() => invoke("list_dir", { path: loc.path })), points: () => invoke("rescues"), rules: loadRules, home: () => invoke("places"), format: () => invoke("format_drives"), bin: () => invoke("bin_list"), settings: async () => ({ ...(await invoke("get_settings")), folders: await invoke("folders_state") }),
    usage: async () => ((await invoke("usage_known", { root: loc.path })) ? invoke : (c, a) => busy(tr("Midiendo carpetas"), true, c, a))("usage", { root: loc.path, path: loc.at, again: !!loc.fresh || mode === "again" }), repeated: () => findRepeated(loc.path),
  };
  try { data = await load[loc.type](); } catch (e) {
    if (late()) return false;
    tab.going = null;
    toast(e);
    if (!tab.loc && loc.type !== "home") return go(tab, HOME);
    return false;
  }
  if (late()) return false;
  tab.going = tab.asleep = null;
  if (loc.type === "dir") loc = dir(data.path);
  if (loc.type === "usage") loc = usageOf(loc.path, data.view.path);
  if (!mode && tab.loc && !same(tab.loc, loc)) { tab.back.push(tab.loc); tab.fwd = []; }
  tab.loc = loc;
  await { dir: explorer, points, bin: binView, rules, home, format: formatView, settings, usage: usageView, repeated: repeatedView }[loc.type](tab, data, pick);
  return true;
}
/** Actualizar: en el mapa del disco es medir otra vez, y en repetidos, buscar otra vez. */
function reloadActive() {
  if (active.loc.type === "repeated") repeats.delete(active.loc.path);
  return go(active, active.loc, active.loc.type === "usage" ? "again" : "stay");
}
async function step(from, to) {
  const tab = active;
  if (!tab[from].length) return;
  const old = tab.loc;
  if (await go(tab, tab[from].at(-1), "stay")) { tab[from].pop(); tab[to].push(old); }
  chrome();
}
const parentOf = (path) => { const p = path.replace(/\\+$/, "").split("\\"); return p.length < 2 ? null : p.length === 2 ? `${p[0]}\\` : p.slice(0, -1).join("\\"); };
const isDrive = (path) => /^[a-z]:\\?$/i.test(path);
/** Clic normal: aquí. Con Ctrl o el botón central: en otra pestaña. Botón derecho: menú. */
const link = (loc, pinned, disc) => ({
  onclick: (e) => (e.ctrlKey ? newTab(loc) : go(active, loc)),
  onauxclick: (e) => e.button === 1 && newTab(loc),
  oncontextmenu: (e) => menu(e, [
    [tr("Abrir en pestaña nueva"), "mas", () => newTab(loc)],
    [tr("Abrir en el otro panel"), "dos", () => { const t = top(active); return t.second ? go(otherPane(active), loc) : split(t, loc); }],
    ...(loc.type !== "dir" ? [] : ["-", pinned != null && [pinned ? tr("Desanclar") : tr("Anclar en el lateral"), "anclar", () => pin(loc.path, !pinned)],
      [tr("Ver qué ocupa espacio"), "mapa", () => seeUsage(active, loc.path)], [tr("Buscar archivos repetidos"), "repetidos", () => seeRepeated(active, loc.path)], disc && [tr("Expulsar la imagen"), "sacar", () => eject(disc)], "-",
      [tr("Ver en el Explorador de Windows"), "fuera", () => invoke("reveal", { path: loc.path }).catch(toast)], [tr("Propiedades"), "info", () => invoke("properties", { path: loc.path }).catch(toast)],
      ...(isDrive(loc.path) && !disc ? ["-", [tr("Formatear"), "disco", () => newTab(formatOf(loc.path[0]))]] : [])]),
  ]),
  ...(loc.type === "dir" ? { "data-drop": loc.path } : {}),
});

// ── Menú contextual ──────────────────────────────────────
/** `items`: [texto, icono, acción, atajo, apagado] o "-" para separar. Lo que sea falso se salta. */
function menu(e, items) {
  e.preventDefault();
  e.stopPropagation();
  document.querySelector(".menu")?.close();
  const clean = items.filter(Boolean).filter((x, i, all) => x !== "-" || (i && i < all.length - 1 && all[i - 1] !== "-"));
  const before = document.activeElement;
  const box = h("div", { className: "menu", role: "menu" }, clean.map((x) => x === "-" ? h("hr") : h("button", { role: "menuitem", disabled: !!x[4], onclick: () => { box.close(); x[2](); } },
    glyph(x[1]), h("span", {}, x[0]), x[3] && h("kbd", {}, x[3]))));
  const away = (ev) => box.contains(ev.target) || box.close();
  box.close = () => { box.remove(); for (const t of ["mousedown", "wheel"]) document.removeEventListener(t, away, true); for (const t of ["blur", "resize"]) removeEventListener(t, box.close); if (before?.isConnected) before.focus(); };
  box.addEventListener("keydown", (k) => {
    const all = [...box.querySelectorAll("button:enabled")];
    const d = { ArrowDown: 1, ArrowUp: -1 }[k.key];
    if (d) all[(all.indexOf(document.activeElement) + d + all.length) % all.length].focus();
    else if (k.key === "Escape" || k.key === "Tab") box.close();
    else if (k.key !== "Enter" && k.key !== " ") return;
    k.stopPropagation();
    if (k.key !== "Enter" && k.key !== " ") k.preventDefault();
  });
  document.body.append(box);
  box.style.left = `${Math.max(4, Math.min(e.clientX, innerWidth - box.offsetWidth - 6))}px`;
  box.style.top = `${Math.max(4, Math.min(e.clientY, innerHeight - box.offsetHeight - 6))}px`;
  box.querySelector("button:enabled")?.focus();
  for (const t of ["mousedown", "wheel"]) document.addEventListener(t, away, true);
  for (const t of ["blur", "resize"]) addEventListener(t, box.close);
}

function tabMenu(e, t) {
  const i = tabs.indexOf(t);
  menu(e, [
    [tr("Duplicar pestaña"), "copiar", () => duplicate(t), tr("Ctrl+Mayús+D")], [tr("Pestaña nueva"), "mas", () => newTab(HOME, i + 1)], "-",
    [tr("Cerrar"), "quitar", () => closeTab(t), "Ctrl+W"], [tr("Cerrar las demás"), "quitar", () => closeMany((x) => x === t), "", tabs.length < 2],
    [tr("Cerrar las de la derecha"), "quitar", () => closeMany((x) => tabs.indexOf(x) <= i), "", i === tabs.length - 1], "-",
    [tr("Reabrir la última cerrada"), "reloj", reopen, tr("Ctrl+Mayús+T"), !closed.length],
  ]);
}

/** Pestañas, barra de ruta y lateral: todo lo que depende del panel activo. */
function chrome() {
  $("pestanas").replaceChildren(...tabs.map((t) => h("div", {
    className: "pestana", role: "tab", tabIndex: t === top(active) ? 0 : -1, "aria-selected": String(t === top(active)), title: (t.last ?? t).loc?.path ?? t.title,
    "data-drop": (t.last ?? t).loc?.path,
    onmousedown: (e) => { if (e.button === 0 && !e.target.closest("button")) { if (t !== top(active)) activate(t); reorder(t); } if (e.button === 1) e.preventDefault(); },
    onauxclick: (e) => e.button === 1 && closeTab(t), oncontextmenu: (e) => tabMenu(e, t),
  }, glyph(t.second ? "dos" : t.glyph), h("span", {}, t.second ? `${t.title} | ${t.second.title}` : t.title), icon("quitar", tr("Cerrar pestaña"), () => closeTab(t)))));
  const { loc } = active;
  const up = loc?.type === "dir" && parentOf(loc.path);
  const { second } = top(active);
  $("navegar").replaceChildren(
    icon("atras", tr("Atrás (Alt+Izquierda)"), () => step("back", "fwd"), !active.back.length),
    icon("adelante", tr("Adelante (Alt+Derecha)"), () => step("fwd", "back"), !active.fwd.length),
    icon("subir", tr("Subir un nivel (Alt+Arriba)"), () => go(active, dir(up)), !up),
    icon("recargar", tr("Actualizar (F5)"), reloadActive),
    h("div", { className: "pildora" }, crumbs(loc), active.filter, active.filter && glyph("buscar")),
    Object.assign(icon("dos", second ? tr("Quitar el segundo panel (F3)") : tr("Dos paneles (F3)"), toggleSplit), { ariaPressed: String(!!second) }));
  for (const p of panes()) p.node.classList.toggle("sin-foco", !!second && p !== active);
  fitCrumbs();
  for (const b of document.querySelectorAll("#lado button")) b.setAttribute("aria-current", String(b.dataset.loc === JSON.stringify({ rules: RULES, settings: SETTINGS }[loc?.type] ?? loc)));
  keepSession();
}

/** Mover una pestaña arrastrándola sobre las demás. */
function reorder(t) {
  const over = (e) => {
    const el = document.elementFromPoint(e.clientX, e.clientY)?.closest(".pestana");
    const to = el ? [...$("pestanas").children].indexOf(el) : -1;
    const from = tabs.indexOf(t);
    if (to < 0 || to === from) return;
    // Solo al pasar de la mitad de la otra, o con anchos distintos irían y vendrían sin parar.
    const r = el.getBoundingClientRect();
    if (to > from ? e.clientX < r.left + r.width / 2 : e.clientX > r.left + r.width / 2) return;
    tabs.splice(to, 0, tabs.splice(from, 1)[0]);
    chrome();
  };
  const end = () => { removeEventListener("mousemove", over); removeEventListener("mouseup", end); };
  addEventListener("mousemove", over);
  addEventListener("mouseup", end);
}

let sessionTimer;
let sessionText = "";
/** Guarda las pestañas abiertas para la próxima vez. */
function keepSession() {
  clearTimeout(sessionTimer);
  sessionTimer = setTimeout(() => {
    if (active) saveSession();
  }, 300);
}
function saveSession() {
  // Medir o comparar un disco entero al abrir sería una mala sorpresa: se guarda su carpeta.
  const calm = (l) => (l && !["usage", "repeated"].includes(l.type) ? l : l ? dir(l.path) : null);
  const session = { tabs: tabs.filter((t) => t.loc).map((t) => ({ loc: calm(t.loc), second: calm(t.second?.loc ?? t.asleep?.second) })), active: tabs.indexOf(top(active)) };
  const text = JSON.stringify(session);
  return text === sessionText ? null : invoke("save_session", { session }).then(() => { sessionText = text; }, () => {});
}

/** Si la ruta no cabe se pliega por la izquierda: lo importante es dónde estás. */
function fitCrumbs() {
  const box = document.querySelector(".migas");
  if (box.querySelector("input")) return;
  const parts = [...box.querySelectorAll("button")].slice(1, -1);
  const gap = h("span", { className: "tenue" }, "…");
  for (const b of parts) {
    if (box.scrollWidth <= box.clientWidth && box.lastChild.scrollWidth <= box.lastChild.clientWidth) break;
    if (!gap.isConnected) b.before(gap);
    else b.previousSibling.remove();
    b.remove();
  }
}
addEventListener("resize", () => document.querySelector(".migas input") || chrome());

function crumbs(loc) {
  const box = h("div", { className: "migas" }, h("button", { ...link(HOME), title: tr("Inicio"), "aria-label": tr("Inicio") }, glyph("casa")));
  if (loc?.type === "settings") {
    box.append(glyph("flecha"), h("button", link(SETTINGS), tr("Ajustes")), glyph("flecha"), h("button", link(loc), sectionOf(loc).name));
    return box;
  }
  if (loc?.type !== "dir") { box.append(glyph("flecha"), h("button", {}, active.title)); return box; }
  const parts = loc.path.split("\\").filter(Boolean);
  parts.forEach((p, i) => box.append(glyph("flecha"), h("button", link(dir(i ? parts.slice(0, i + 1).join("\\") : `${p}\\`)), p)));
  box.title = tr("Haz clic en el hueco para escribir una ruta");
  box.addEventListener("click", (e) => {
    if (e.target !== box) return;
    const input = h("input", { type: "text", value: loc.path, "aria-label": tr("Ruta"),
      onkeydown: (k) => { if (k.key === "Enter") go(active, dir(input.value.trim())); if (k.key === "Escape") input.blur(); },
      onblur: () => input.isConnected && chrome() });
    box.replaceChildren(input);
    input.select();
  });
  return box;
}

const FOLDER_GLYPH = { Descargas: "descargas", Escritorio: "escritorio", Documentos: "documento", Imágenes: "imagen", Vídeos: "video", Música: "musica" };
let pins = [];
const pin = async (path, on) => {
  try { await invoke("pin", { path, on }); await sidebar(); chrome(); toast(on ? tr`${label(path)} anclada` : tr`${label(path)} desanclada`); } catch (e) { toast(e); }
};
let discs = null; // los del lateral, para saber si han cambiado
const marks = (p) => p.volumes.map((v) => `${v.letter}|${v.label}|${v.filesystem}|${v.total}`);
/** Han conectado o quitado algo: se pone al día lo que enseña discos. */
async function drivesChanged() {
  if (document.hidden) return; // al volver a verse se mira de todas formas
  const before = discs, p = await invoke("places").catch(() => null);
  for (const t of panes()) t.drives?.();
  if (!p || !before || marks(p).join() === before.join()) return;
  await sidebar();
  const now = new Set(p.volumes.map((v) => v.letter)), gone = before.map((m) => m[0]).filter((l) => !now.has(l));
  for (const t of panes()) {
    if (t.loc?.type === "home") await go(t, t.loc, "stay");
    else if (gone.includes(t.loc?.path?.[0]?.toUpperCase()) && /^[a-z]:/i.test(t.loc.path)) { const [l] = t.loc.path; if (await go(t, HOME, "stay")) toast(tr`${`${l.toUpperCase()}:`} ya no está conectado`); }
  }
  if (active) chrome();
}
listen("discos", () => drivesChanged().catch(() => {}));
async function sidebar() {
  const p = await invoke("places");
  discs = marks(p);
  pins = p.pins.map((f) => f.path);
  for (const f of p.folders) known.set(f.path.toLowerCase(), tr(f.name));
  const entry = (name, label, loc, pinned, ...extra) => h("button", { ...link(loc, pinned, p.discs.find((l) => loc.path === `${l}:\\`)), "data-loc": JSON.stringify(loc), title: loc.path ?? label }, glyph(name), h("span", {}, label), extra);
  $("inicio").replaceChildren(entry("casa", tr("Inicio"), HOME));
  $("carpetas").replaceChildren(...p.folders.map((f) => entry(FOLDER_GLYPH[f.name] ?? "carpeta", tr(f.name), dir(f.path))), ...p.pins.map((f) => entry("carpeta", f.name, dir(f.path), true)));
  $("discos").replaceChildren(...p.volumes.map((v) => entry("disco", `${v.label || tr("Disco local")} (${v.letter}:)`, dir(`${v.letter}:\\`), null,
    h("progress", { max: v.total, value: v.total - v.free, "aria-label": tr`${size(v.free)} libres` }))));
  $("fijos").replaceChildren(entry("papelera", tr("Papelera"), BIN), entry("reloj", tr("Puntos de restauración"), POINTS), entry("reglas", tr("Reglas"), RULES), entry("ajustes", tr("Ajustes"), SETTINGS));
  markNews();
  return p;
}

function home(tab, p) {
  show(tab, tr("Inicio"), "casa", h("div", { className: "cabeza" }, h("h1", {}, tr("Inicio"))),
    h("div", { className: "cuerpo" }, h("h2", {}, tr("Carpetas")),
      h("div", { className: "unidades" }, [...p.folders, ...p.pins].map((f) => h("button", { className: "unidad", ...link(dir(f.path)), title: f.path }, glyph(FOLDER_GLYPH[f.name] ?? "carpeta"), h("span", {}, p.pins.includes(f) ? f.name : tr(f.name))))),
      h("h2", {}, tr("Discos")),
      h("div", { className: "unidades" }, p.volumes.map((v) => h("button", { className: "unidad", ...link(dir(`${v.letter}:\\`)) }, glyph("disco"), h("span", {}, `${v.label || tr("Disco local")} (${v.letter}:)`),
        h("progress", { max: v.total || 1, value: v.total - v.free, "aria-label": tr("Espacio ocupado") }), h("small", {}, tr`${size(v.free)} libres de ${size(v.total)}`)))),
      h("div", { className: "fila bajo-discos" }, h("button", { className: "boton", onclick: () => go(tab, formatOf()) }, tr("Formatear un disco")))));
}

// ── Formatear ────────────────────────────────────────────
// Lo único de ReFile sin vuelta atrás: se enseña qué disco es y hay que escribir su nombre.
const formatOf = (letter) => ({ type: "format", page: letter?.toUpperCase() });
let formatting = null; // { name, letter, percent }: sigue aunque se cambie de pantalla
listen("formato", ({ payload }) => { if (formatting?.letter === payload.letter) { formatting.percent = payload.percent; for (const p of panes()) if (p.loc?.type === "format") p.step?.(); } });

function formatView(tab, all) {
  const title = tr("Formatear un disco");
  let it = all.find((x) => x.drive.letter === tab.loc.page) ?? all.find((x) => !x.refuse) ?? all[0];
  const named = (x) => `${x.drive.label || tr("Disco local")} (${x.drive.letter}:)`;
  const disk = h("select", { id: "f-disco", "aria-label": tr("Disco"), onchange: () => { it = all[disk.value]; draw(); } }, all.map((x, i) => h("option", { value: i, selected: x === it }, `${named(x)}, ${size(x.drive.total)}`)));
  const fs = h("select", { id: "f-sistema", "aria-label": tr("Formato"), onchange: () => modes() }), name = h("input", { id: "f-nombre", type: "text", "aria-label": tr("Nombre"), autocomplete: "off", spellcheck: false });
  const how = h("select", { id: "f-modo", "aria-label": tr("Modo") }, h("option", { value: "" }, tr("Rápido")), h("option", { value: "1" }, tr("Completo")));
  // A los discos virtuales Windows no les hace un NTFS completo: no se ofrece.
  const modes = () => { const full = how.lastElementChild; full.disabled = it.drive.thin && fs.value === "NTFS"; if (full.disabled) how.value = ""; };
  const copy = h("select", { id: "f-copia", "aria-label": tr("Copia antes de formatear"), onchange: () => warn() });
  const loss = h("p", { className: "aviso mal" });
  const warn = () => loss.replaceChildren(h("b", {}, tr("Se borrará todo lo que hay en este disco.")), " ", copy.value ? tr("Antes se copia y se comprueba archivo por archivo: si falla uno solo, no se formatea. La copia queda en Puntos de restauración.") : tr("No pasa por la papelera: ni Ctrl+Z ni los puntos de restauración pueden recuperarlo."));
  const typed = h("input", { id: "f-confirmar", type: "text", "aria-label": tr("Nombre del disco para confirmar"), autocomplete: "off", spellcheck: false, oninput: check });
  const body = h("div", { className: "cuerpo ajustes" }), act = h("button", { className: "boton principal grave", onclick: start }), said_ = h("div", { role: "status" });
  const say = (text, bad) => said_.replaceChildren(h("span", { className: bad ? "ojo" : "tenue" }, text));
  function check() {
    act.disabled = !!formatting || !!it.refuse || typed.value.trim() !== it.password;
    if (!formatting && !said_.querySelector(".ojo")) say(act.disabled && !it.refuse ? tr("Falta confirmar el nombre del disco, al final.") : "");
  }
  function step() {
    for (const e of [disk, fs, name, how, copy, typed]) e.disabled = !!formatting;
    if (formatting) said_.replaceChildren(h("span", {}, tr`Formateando ${formatting.name}. `, h("span", { className: "tenue" }, formatting.percent ? tr`${num(formatting.percent)} %. No desconectes el disco.` : tr("Windows te pedirá permiso de administrador."))), h("progress", { max: 100, value: formatting.percent || null, "aria-label": tr("Avance del formateo") }));
    check();
  }
  function draw() {
    const { drive } = it, kind = it.external ? tr("Externo") : tr("Interno");
    act.textContent = tr`Formatear ${`${drive.letter}:`}`;
    fs.replaceChildren(...it.choices.map((c) => h("option", { value: c }, c)));
    name.value = drive.label;
    how.value = typed.value = "";
    modes();
    const full_ = drive.filesystem && it.holds.length > 0; // vacío o sin formato no hay nada que copiar
    copy.replaceChildren(...(full_ ? it.rooms : []).map((x) => h("option", { value: x.letter }, tr`En ${`${x.label || tr("Disco local")} (${x.letter}:)`}`)), h("option", { value: "" }, tr("Sin copia")));
    if (full_ && it.rooms[0]?.same_device) copy.value = "";
    warn();
    body.replaceChildren(...[h("header", {}, h("h1", {}, title), h("p", { className: "tenue" }, tr("Borra un disco entero y lo deja listo para usar. Lo hace Windows, y antes pide permiso de administrador."))),
      card(tr("Qué disco"), line(drive.model || tr("Disco sin nombre"), tr`${kind}, de ${size(drive.total)}. ${drive.filesystem ? tr`Tiene ${size(drive.used)} ocupados.` : tr("Está sin formato.")}`, disk),
        it.holds.length > 0 && line(tr("Lo que hay dentro"), it.holds.join(", ") + (it.more > 0 ? tr` y ${num(it.more)} más` : "")),
        it.refuse && h("p", { className: "aviso mal" }, tr`No se puede formatear. ${it.refuse}.`),
        !it.refuse && !it.external && h("p", { className: "aviso" }, tr("Es un disco interno de este PC: asegúrate de que no lo usa ningún programa ni juego instalado.")),
        drive.neighbours.length > 0 && h("p", { className: "aviso" }, tr`En el mismo aparato está ${drive.neighbours.map((l) => `${l}:`).join(", ")}, que no se toca.`)),
      !it.refuse && card(tr("Cómo queda"), line(tr("Formato"), tr("NTFS es el de Windows. exFAT sirve también en Mac, teles y consolas."), fs), line(tr("Nombre"), tr("Como se verá en el lateral."), name),
        line(tr("Modo"), tr("El rápido tarda unos segundos. El completo revisa todo el disco y puede tardar horas."), how)),
      !it.refuse && full_ && card(tr("Por si acaso"), line(tr("Copia antes de formatear"), it.rooms.length ? tr`Guarda lo que hay (${size(drive.used)}) en otro disco, para poder devolverlo. Tarda según lo que ocupe.` : tr`No hay otro disco con ${size(drive.used)} libres para guardarla.`, copy)),
      !it.refuse && card(tr("Confirmación"), loss,
        line(tr`Escribe ${it.password}`, tr("Así no se formatea uno por otro."), typed))].filter(Boolean));
    say("");
    step();
  }
  async function start() {
    if (act.disabled) return;
    const { drive } = it, root = `${drive.letter}:`, here = named(it), asked = { drive, filesystem: fs.value, label: name.value, full: !!how.value, typed: typed.value, copy: null }, to = copy.value;
    formatting = { name: here, letter: drive.letter, percent: 0 };
    step();
    for (const p of panes()) if (p.loc?.path?.toUpperCase().startsWith(root)) await go(p, HOME, "stay");
    try {
      if (to) asked.copy = await busy(tr("Copiando el disco"), true, "rescue_drive", { drive, to, typed: asked.typed });
      asked.force = false;
      await invoke("format_drive", asked).catch(async (e) => {
        if (e !== "#enuso") throw e;
        const go_ = await ask(tr`Hay algo usando ${here}`, [h("p", {}, tr("Puede ser un programa, una carpeta abierta en otra ventana o el buscador de Windows. Lo mejor es cerrarlo y volver a probar.")), h("p", {}, tr("Si sigues, lo que esté abierto dejará de funcionar y lo que no se haya guardado se pierde."))], tr("Formatear igualmente"));
        if (!go_) throw tr("No se ha formateado: el disco está en uso");
        return invoke("format_drive", { ...asked, force: true });
      });
      formatting = null;
      toast(tr`${root} está formateado y listo para usar`);
      await sidebar();
      for (const p of panes()) if (["home", "format"].includes(p.loc?.type)) await go(p, p.loc, "stay");
      chrome();
    } catch (e) {
      formatting = null;
      if (tab.step !== step) return toast(e);
      say(`${e}.`, true);
      step();
    }
  }
  show(tab, title, "disco", body, h("div", { className: "mando" }, said_, act));
  tab.step = step;
  // Conectan o quitan un disco con esta pantalla abierta: se vuelve a leer, sin perder el que se estaba mirando.
  const ids = (l) => l.map((x) => `${x.drive.letter}|${x.drive.device}|${x.drive.volume}|${x.drive.total}|${x.drive.filesystem}`).join();
  tab.drives = async () => {
    const now = formatting ? null : await invoke("format_drives").catch(() => null);
    if (now && !formatting && tab.step === step && ids(now) !== ids(all)) go(tab, formatOf(it.drive.letter), "stay");
  };
  draw();
}

// ── Copiar, mover y deshacer ─────────────────────────────
/** Pone al día todos los paneles que enseñan carpetas. */
const refreshAll = () => Promise.all(panes().map((p) => p.update?.()));

/** Qué hacer con los nombres que ya existen en el destino. Null si se cancela. */
async function clashOf(list, dest) {
  if (!list.length) return "keep";
  const one = list.length === 1 && !list[0].dirs && list[0];
  const dirs = list.filter((t) => t.dirs).length;
  const side = (title, a, b) => h("div", {}, h("b", {}, title), h("p", {}, size(a.size)), h("p", {}, short.format(a.mtime_ms), a.mtime_ms > b.mtime_ms && h("span", { className: "tenue" }, tr(" (más reciente)"))));
  const body = [
    one ? h("div", { className: "careo" }, side(tr("El que llega"), one.new, one.old), side(tr`El de ${label(dest)}`, one.old, one.new)) : list.length > 1 && h("ul", {}, list.slice(0, 100).map((t) => h("li", { className: "ruta" }, t.name)), list.length > 100 && h("li", { className: "tenue" }, tr`Y ${num(list.length - 100)} más`)),
    dirs > 0 && h("p", {}, tr("Al reemplazar u omitir, las carpetas con el mismo nombre se juntan, y lo que elijas vale también para lo que haya dentro.")),
    h("p", { className: "tenue" }, tr("Lo que reemplaces irá a la papelera. Ctrl+Z lo devuelve.")),
  ];
  return choose(list.length === 1 ? tr`${list[0].name} ya existe en ${label(dest)}` : tr`${plural(list.length, tr("nombre ya existe"), tr("nombres ya existen"))} en ${label(dest)}`, body.filter(Boolean),
    [["keep", tr("Conservar ambos")], ["replace", tr("Reemplazar")], ["skip", list.length === 1 && !dirs ? tr("Omitir") : tr("Omitir los repetidos")]]);
}
async function carry(command, args) {
  try {
    const clash = await clashOf(await invoke("taken", { items: args.items ?? null, dest: args.dest }), args.dest);
    if (!clash) return;
    const r = await busy(tr("Preparando la copia"), true, command, { ...args, clash });
    const what = plural(r.made.length, tr("elemento"), tr("elementos"));
    const moved = args.moving || (command === "paste" && !r.bytes && r.made.length);
    const notes = [r.replaced.length && tr`${files(r.replaced.length)} de antes en la papelera`, r.skipped && plural(r.skipped, tr("omitido"), tr("omitidos")), r.finished.length ? tr("Los originales están en la papelera") : moved && tr("Ctrl+Z lo devuelve")].filter(Boolean);
    toast(r.cancelled ? tr`Cancelado. Se habían completado ${files(r.files)}.` : !r.made.length ? tr`No se ha movido ni copiado nada${r.skipped ? `: ${plural(r.skipped, tr("omitido"), tr("omitidos"))}` : ""}`
      : tr`${what} en ${label(args.dest)}${r.bytes ? `, ${size(r.bytes)}` : ""}${notes.map((n) => `. ${n}`).join("")}`);
    if (r.failed.length) await ask(tr`${plural(r.failed.length, tr("elemento no se ha"), tr("elementos no se han"))} podido pegar del todo`, h("ul", {}, r.failed.slice(0, 200).map((f) => h("li", { className: "ruta" }, tr`${f.path}: ${f.why}`))), tr("Entendido"), tr("Cerrar"));
  } catch (e) { toast(e); }
  refreshAll();
}
async function undo(redo) {
  try {
    const r = await busy(redo ? tr("Rehaciendo") : tr("Deshaciendo"), false, "undo", { redo });
    if (!r) toast(redo ? tr("No hay nada que rehacer") : tr("No hay nada que deshacer. Lo ordenado en una carpeta se deshace en sus Reglas"));
    else if (r.failed.length) await ask(tr`${r.label}: no se ha podido ${redo ? tr("rehacer") : tr("deshacer")} todo`, h("ul", {}, r.failed.slice(0, 200).map((f) => h("li", { className: "ruta" }, tr`${f.path}: ${f.why}`))), tr("Entendido"), tr("Cerrar"));
    else toast(tr`${redo ? tr("Rehecho") : tr("Deshecho")}: ${r.label.toLowerCase()}`);
  } catch (e) { toast(e); }
  refreshAll();
}

// ── Arrastrar ────────────────────────────────────────────
const drive = (p) => p.slice(0, 2).toUpperCase();
const inside = (a, b) => sameDir(a, b) || a.toLowerCase().startsWith(`${b.replace(/\\+$/, "").toLowerCase()}\\`);
let justDragged = false;

/** Qué pasaría al soltar ahí: null si no se puede. Mismo disco, mueve; otro, copia. Ctrl copia y Mayús mueve. */
function dropPlan(paths, x, y, keys = {}, source = null) {
  const el = document.elementFromPoint(x, y)?.closest("[data-drop]");
  const dest = el?.dataset.drop;
  const archive = el?.dataset.archive;
  if (!dest || paths.some((p) => inside(dest, p)) || (source && (archive || inside(dest, source)))) return null;
  if (source || archive) return { el, dest, archive, source, moving: false };
  const moving = keys.ctrlKey ? false : keys.shiftKey ? true : paths.every((p) => drive(p) === drive(dest));
  if (moving && paths.every((p) => sameDir(parentOf(p) ?? "", dest))) return null;
  return { el, dest, moving };
}
function hint(plan) {
  for (const el of document.querySelectorAll(".soltar")) if (el !== plan?.el) el.classList.remove("soltar");
  plan?.el.classList.add("soltar");
}
/** Lleva a cabo lo que decía el plan. */
function perform(plan, paths) {
  if (plan.source) return extract(plan.source, paths, plan.dest, false);
  if (plan.archive) return addInside(plan.archive, plan.dest, paths);
  return carry("transfer_to", { items: paths, dest: plan.dest, moving: plan.moving });
}
async function addInside(file, into, items) {
  try { const n = await busy(tr("Actualizando el comprimido"), true, "archive_add", { file, into, items }); toast(tr`${plural(n, tr("elemento añadido"), tr("elementos añadidos"))} a ${base(file)}. Ctrl+Z lo deshace`); } catch (e) { toast(e); }
  refreshAll();
}
function startDrag(paths, first, source) {
  const ghost = h("div", { className: "fantasma" });
  document.body.append(ghost);
  let last = first;
  const move = (e) => {
    // Al salir de la ventana sigue Windows, para poder soltarlo en otros programas.
    if (!source && e.type === "mousemove" && (e.clientX < 0 || e.clientY < 0 || e.clientX >= innerWidth || e.clientY >= innerHeight)) {
      stop();
      return invoke("drag_out", { paths }).catch(toast);
    }
    last = e.clientX == null ? { clientX: last.clientX, clientY: last.clientY, ctrlKey: e.ctrlKey, shiftKey: e.shiftKey } : e;
    const plan = dropPlan(paths, last.clientX, last.clientY, last, source);
    ghost.style.left = `${last.clientX + 14}px`;
    ghost.style.top = `${last.clientY + 12}px`;
    ghost.textContent = plan ? tr`${plan.source ? tr("Extraer") : plan.archive ? tr("Añadir") : plan.moving ? tr("Mover") : tr("Copiar")} ${paths.length > 1 ? num(paths.length) : base(paths[0])} a ${label(plan.dest)}` : paths.length > 1 ? plural(paths.length, tr("elemento"), tr("elementos")) : base(paths[0]);
    hint(plan);
  };
  const stop = () => {
    ghost.remove();
    hint(null);
    removeEventListener("mousemove", move);
    removeEventListener("mouseup", drop);
    removeEventListener("keydown", key, true);
    removeEventListener("keyup", key, true);
    justDragged = true;
    setTimeout(() => (justDragged = false));
  };
  const drop = (e) => { const plan = dropPlan(paths, e.clientX, e.clientY, e, source); stop(); if (plan) perform(plan, paths); };
  const key = (e) => { if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); stop(); } else move(e); };
  addEventListener("mousemove", move);
  addEventListener("mouseup", drop);
  addEventListener("keydown", key, true);
  addEventListener("keyup", key, true);
  move(first);
}
// Archivos que llegan arrastrados desde otro programa.
let incoming = [];
const spot = ({ x, y }) => [x / devicePixelRatio, y / devicePixelRatio];
listen("tauri://drag-enter", ({ payload }) => { incoming = payload.paths; });
listen("tauri://drag-over", ({ payload }) => hint(dropPlan(incoming, ...spot(payload.position))));
listen("tauri://drag-leave", () => hint(null));
listen("tauri://drag-drop", ({ payload }) => {
  const plan = document.querySelector("dialog[open]") ? null : dropPlan(payload.paths, ...spot(payload.position));
  hint(null);
  if (plan && payload.paths.length) perform(plan, payload.paths);
});

// ── Vista previa (Espacio) ───────────────────────────────
function peek(current, move, enter, real = async (it) => it.path) {
  const box = $("vistazo");
  let turn = 0;
  const draw = async () => {
    const it = current();
    if (!it) return box.close();
    const mine = ++turn;
    const kind = it.dir ? "" : kindOf(it.name)?.[0] ?? "";
    const path = it.dir ? it.path : await real(it).catch((e) => (toast(e), it.path));
    if (mine !== turn) return;
    const picture = () => h("img", { alt: "", src: thumb("t", kind === "imagen" || kind === "video" || kind === "doc" ? 1400 : 256, path), onerror: (e) => e.target.replaceWith(it.dir ? folderIcon() : glyph("documento")) });
    $("vistazo-nombre").textContent = it.name;
    $("vistazo-datos").textContent = [typeOf(it), !it.dir && size(it.size), short.format(it.mtime_ms)].filter(Boolean).join(", ");
    let body = picture();
    if (!it.dir && it.size && !["imagen", "video", "audio", "zip", "app"].includes(kind) && extOf(it.name) !== "pdf") {
      const text = await invoke("read_text", { path }).catch(() => null);
      if (text != null) body = h("pre", { tabIndex: 0 }, text);
    }
    if (mine === turn && box.open) $("vistazo-cuerpo").replaceChildren(body);
  };
  // En el documento y no en el cuadro: al cambiar de archivo el foco se pierde con lo que había dentro.
  const keys = (e) => {
    const d = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[e.key];
    if (e.key === " " || e.key === "Escape") box.close();
    else if (e.key === "Enter") { box.close(); enter(current()); }
    else if (d) { move(d); draw(); }
    else return;
    e.preventDefault();
    e.stopPropagation();
  };
  box.onclick = (e) => e.target === box && box.close();
  document.addEventListener("keydown", keys, true);
  box.addEventListener("close", () => { document.removeEventListener("keydown", keys, true); $("vistazo-cuerpo").replaceChildren(); }, { once: true });
  box.showModal();
  draw();
}

// ── Cambiar varios nombres ───────────────────────────────
async function renameMany(items) {
  const input = (value, type = "text") => h("input", { type, value, oninput: preview });
  const pattern = input(tr("{nombre}")), find = input(""), swap = input(""), from = input("1", "number");
  const list = h("div", { className: "cambios" });
  const digits = () => String(items.length + Math.max(0, +from.value || 0) - 1).length;
  const names = () => items.map((it, i) => {
    const cut = !it.dir && extOf(it.name) ? it.name.lastIndexOf(".") : it.name.length;
    const d = new Date(it.mtime_ms);
    const stem = find.value ? it.name.slice(0, cut).replaceAll(find.value, swap.value) : it.name.slice(0, cut);
    const values = { nombre: stem, n: String((+from.value || 0) + i).padStart(digits(), "0"), fecha: `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}` };
    return pattern.value.replace(/\{(nombre|name|n|fecha|date)\}/g, (_, k) => values[{ name: "nombre", date: "fecha" }[k] ?? k]) + it.name.slice(cut);
  });
  function preview() {
    const to = names();
    const count = new Map();
    for (const n of to) count.set(n.toLowerCase(), (count.get(n.toLowerCase()) ?? 0) + 1);
    list.replaceChildren(...items.slice(0, 200).map((it, i) => h("div", { className: count.get(to[i].toLowerCase()) > 1 ? "ojo" : "" }, h("span", { className: "tenue" }, it.name), h("span", {}, to[i]))));
    $("pregunta-si").disabled = [...count.values()].some((n) => n > 1) || !to.some((n, i) => n !== items[i].name);
  }
  const row = (text, ...x) => [h("label", {}, text), h("div", { className: "fila" }, x)];
  const wait = ask(tr`Cambiar ${num(items.length)} nombres`, h("div", { className: "lote" }, row(tr("Nombre"), pattern), h("small", { className: "tenue" }, tr("{nombre} es el actual, {n} un número y {fecha} la de modificación. La extensión no cambia.")),
    row(tr("Buscar"), find), row(tr("Cambiar por"), swap), row(tr("Empezar en"), from), list), tr("Cambiar nombres"));
  preview();
  const ok = await wait;
  $("pregunta-si").disabled = false;
  if (!ok) return;
  try { await invoke("rename", { items: items.map((it, i) => [it.path, names()[i]]) }); toast(tr`${num(items.length)} nombres cambiados`); } catch (e) { toast(e); }
  refreshAll();
}

// ── Explorador ───────────────────────────────────────────
const SHAPES = { detalles: { cell: 0, row: 30 }, cuadricula: { cell: 168, row: 168 } };
const look = { view: "detalles", panel: true, sort: { col: "name", up: true } };
const HEADS = [["name", tr("Nombre")], ["mtime_ms", tr("Modificado")], ["type", tr("Tipo")], ["size", tr("Tamaño")]];
/** Tamaños de carpeta ya calculados; `null` mientras se calculan. */
const weights = new Map();

function prompt(title, value, yes) {
  const input = h("input", { type: "text", value, "aria-label": title });
  // Al renombrar se marca el nombre y no la extensión.
  setTimeout(() => { input.focus(); input.setSelectionRange(0, extOf(value) ? value.lastIndexOf(".") : value.length); });
  return ask(title, input, yes).then((ok) => (ok && input.value.trim() && input.value !== value ? input.value : null));
}

function explorer(tab, data, pick) {
  const box = data.archive; // dentro de un comprimido: { file, inner, refused, locked }
  const editable = box && /\.(zip|7z|cbz|cb7)$/i.test(box.file) && !box.locked;
  // Vienen ya en orden, y `n` lo recuerda: así ordenar por nombre es comparar números.
  const load = (d) => {
    const at = `${d.path.replace(/\\+$/, "")}\\`;
    const all = d.items.map(([name, marks, size, mtime_ms], n) => ({ name, path: at + name, dir: !!(marks & 1), hidden: !!(marks & 2), own: !!(marks & 4), size, mtime_ms, n }));
    if (box) for (const i of all) if (i.dir) weights.set(i.path, i.size);
    return all;
  };
  let items = load(data);
  let found = null; // resultados de buscar en las subcarpetas
  let searchTurn = 0;
  let shown = [];
  let cursor = -1;
  let anchor = -1;
  const chosen = new Set();
  const cells = new Map(); // filas ya pintadas, para no volver a pedir iconos al desplazarse
  const list = h("div", { className: "lista", tabIndex: 0, role: "listbox", ariaMultiSelectable: "true", "aria-label": tr`Contenido de ${label(data.path)}`, "data-drop": (!box || editable) && data.path, "data-archive": editable && box.file });
  const spacer = h("div");
  const foot = h("div", { className: "pie" });
  const notice = h("div", { className: "por-que fila", hidden: true });
  const heads = h("div", { className: "columnas" });
  const side = h("aside", { className: "ficha-lateral", "aria-label": tr("Detalles") });
  const filter = h("input", { className: "filtro", type: "search", placeholder: tr("Filtrar o buscar"), title: tr("Escribe para filtrar esta carpeta. Pulsa Intro para buscar también en las subcarpetas"), "aria-label": tr("Filtrar o buscar"),
    oninput: () => { endSearch(); refresh(); }, onkeydown: (e) => {
      if (e.key === "Enter") search();
      else if (e.key === "Escape") { filter.value = ""; endSearch(); refresh(); list.focus(); }
      else if (e.key === "ArrowDown") { e.preventDefault(); list.focus(); select(0); }
    } });
  /** Copia temporal de algo de dentro del comprimido, para verlo o abrirlo. */
  const outside = (it) => withKey(() => invoke("peek_inside", { path: it.path }));
  const launch = (path) => invoke("open_path", { path }).catch(toast);
  const enter = (it) => {
    if (it.dir) return go(tab, dir(it.path));
    if (box) return outside(it).then((p) => { launch(p); toast(tr("Es una copia temporal: lo que cambies no se guarda en el comprimido")); }, toast);
    if (isArchive(it.name)) return go(tab, dir(it.path));
    return isDisc(it.name) ? openDisc(tab, it.path) : launch(it.path);
  };
  const picked = () => [...chosen].sort((a, b) => a - b).map((i) => shown[i]);
  const paths = () => picked().map((i) => i.path);
  const columns = () => (look.view === "detalles" ? 1 : Math.max(1, Math.floor((list.clientWidth - 16) / SHAPES.cuadricula.cell)));
  const weight = (it) => (it.dir ? weights.get(it.path) : it.size);
  const weightText = (it) => (!it.dir ? size(it.size) : !weights.has(it.path) ? "" : weights.get(it.path) == null ? tr("Calculando") : size(weights.get(it.path)));

  // Windows no conoce las carpetas de dentro de un comprimido: se les pone la nuestra.
  const symbol = (it) => (box && it.dir ? folderIcon() : fileIcon(it.path, it.dir, it.own));
  function cell(i) {
    const it = shown[i];
    const grid = look.view === "cuadricula";
    const picture = grid ? later(symbol(it), thumb("t", 256, it.path), "mini") : symbol(it);
    const where = found && parentOf(it.path).slice(data.path.replace(/\\+$/, "").length + 1);
    const el = h("div", { className: `${grid ? "ficha-mini" : "archivo"}${it.hidden ? " oculto" : ""}`, role: "option", title: found ? it.path : it.name, "data-drop": it.dir && (!box || editable) && it.path, "data-archive": it.dir && editable && box.file },
      picture, h("span", { className: "nombre" }, it.name, where && h("span", { className: "tenue" }, tr`  en ${where}`)),
      !grid && [h("span", { className: "d", title: short.format(it.mtime_ms) }, ago(it.mtime_ms)), h("span", { className: "d clase" }, typeOf(it)), h("span", { className: "d tam" }, weightText(it))]);
    el.dataset.i = i;
    return el;
  }
  // Solo existen las filas visibles: una carpeta con 100.000 archivos va igual de suelta.
  function paint() {
    if (!list.clientHeight) return;
    const { row, cell: width } = SHAPES[look.view];
    const cols = columns();
    const first = Math.max(0, Math.floor(list.scrollTop / row) - 3) * cols;
    const last = Math.min(shown.length, first + (Math.ceil(list.clientHeight / row) + 6) * cols);
    spacer.style.height = `${Math.ceil(shown.length / cols) * row + 8}px`;
    for (const [i, el] of cells) if (i < first || i >= last) { el.remove(); cells.delete(i); }
    for (let i = first; i < last; i++) {
      let el = cells.get(i);
      if (!el) { el = cell(i); cells.set(i, el); list.append(el); }
      el.style.top = `${Math.floor(i / cols) * row + 4}px`;
      el.style.left = width ? `${8 + (i % cols) * width}px` : "";
      el.setAttribute("aria-selected", String(chosen.has(i)));
    }
  }
  function reveal(i) {
    const { row } = SHAPES[look.view];
    const y = Math.floor(i / columns()) * row;
    if (y < list.scrollTop) list.scrollTop = y;
    else if (y + row + 8 > list.scrollTop + list.clientHeight) list.scrollTop = y + row + 8 - list.clientHeight;
  }
  function select(i, { add = false, range = false } = {}) {
    if (!shown.length) return;
    i = Math.max(0, Math.min(shown.length - 1, i));
    if (!add) chosen.clear();
    if (range && anchor >= 0) for (let k = Math.min(anchor, i); k <= Math.max(anchor, i); k++) chosen.add(k);
    else { add && chosen.has(i) ? chosen.delete(i) : chosen.add(i); anchor = i; }
    cursor = i;
    reveal(i);
    changed();
  }
  function changed() {
    paint();
    const sel = picked();
    const heavy = sel.reduce((t, s) => t + (weight(s) ?? 0), 0);
    foot.textContent = `${plural(shown.length, tr("elemento"), tr("elementos"))}${sel.length ? `, ${plural(sel.length, tr("seleccionado"), tr("seleccionados"))}${heavy ? ` (${size(heavy)})` : ""}` : ""}`;
    renameTool.disabled = !sel.length;
    for (const b of [...onSome, trash, ...onPick]) b.disabled = !sel.length;
    side.hidden = !look.panel;
    if (!look.panel) return;
    const it = sel.length === 1 ? sel[0] : null;
    const group = sel.length ? sel : shown;
    const loose = group.filter((i) => !i.dir);
    const facts = it
      ? [[tr("Tipo"), typeOf(it)], [tr("Tamaño"), weightText(it) || h("button", { className: "boton", onclick: () => weigh([it]) }, tr("Calcular"))], [tr("Modificado"), short.format(it.mtime_ms)], [tr("Ubicación"), parentOf(it.path) ?? data.path]]
      : [[tr("Carpetas"), num(group.length - loose.length)], [tr("Archivos"), num(loose.length)], [tr("Tamaño"), size(sum(loose))]];
    side.replaceChildren(
      ...(it ? [h("div", { className: "marco" }, h("img", { alt: "", src: thumb("t", 256, it.path), onerror: (e) => e.target.replaceWith(it.dir ? folderIcon() : glyph("documento")) }))] : []),
      h("h2", { className: "ruta" }, it ? it.name : sel.length ? plural(sel.length, tr("elemento"), tr("elementos")) : label(data.path)),
      h("dl", {}, facts.flatMap(([k, v]) => [h("dt", {}, k), h("dd", { className: "ruta" }, v)])));
  }
  function refresh() {
    const q = found ? "" : filter.value.toLowerCase();
    const { col, up } = look.sort;
    const names = found ? (a, b) => byName(a.name, b.name) : (a, b) => a.n - b.n;
    if (col === "type") { // hay pocas clases: se ordenan ellas y luego se comparan números
      const all = found ?? items, kinds = new Map();
      for (const i of all) kinds.set((i.type = typeOf(i)), 0);
      [...kinds.keys()].sort(byName).forEach((k, n) => kinds.set(k, n));
      for (const i of all) i.rank = kinds.get(i.type);
    }
    const by = col === "name" ? names : col === "type" ? (a, b) => a.rank - b.rank : col === "size" ? (a, b) => (weight(a) ?? -1) - (weight(b) ?? -1) : (a, b) => a[col] - b[col];
    shown = (found ?? items).filter((i) => !q || i.name.toLowerCase().includes(q)).sort((a, b) => b.dir - a.dir || (up ? 1 : -1) * by(a, b) || names(a, b));
    chosen.clear();
    cells.clear();
    cursor = anchor = -1;
    list.replaceChildren(spacer);
    if (!shown.length) list.append(h("p", { className: "vacio" }, found ? tr("No hay nada con ese nombre en esta carpeta ni en sus subcarpetas.") : filter.value ? tr("Nada coincide en esta carpeta. Pulsa Intro para buscar en las subcarpetas.") : tr("Esta carpeta está vacía.")));
    list.scrollTop = 0;
    heads.hidden = look.view !== "detalles";
    heads.replaceChildren(...HEADS.map(([c, text]) => h("button", { "data-col": c, "aria-pressed": String(col === c),
      onclick: () => { look.sort = { col: c, up: col === c ? !up : c === "name" || c === "type" }; refresh(); } }, text, col === c && glyph(up ? "asc" : "desc"))));
    views.firstChild.replaceWith(glyph(look.view));
    panel.setAttribute("aria-pressed", String(look.panel));
    changed();
  }
  /** Repinta sin perder selección ni desplazamiento. `also` son rutas que marcar. */
  function repaint(also) {
    const keep = new Set((also ?? paths()).map((p) => p.toLowerCase()));
    const y = list.scrollTop;
    refresh();
    list.scrollTop = y;
    if (keep.size) shown.forEach((it, i) => { if (keep.has(it.path.toLowerCase())) { chosen.add(i); cursor = anchor = i; } });
    if (also && cursor >= 0) reveal(cursor);
    changed();
  }
  /** Vuelve a leer la carpeta. */
  async function update(also) {
    if (found) return search(true);
    let fresh;
    try { fresh = await invoke("list_dir", { path: data.path }); } catch { return; }
    if (tab.update !== update || found) return;
    data = fresh;
    tab.stamp = fresh.stamp;
    items = load(fresh);
    repaint(also);
  }

  // Buscar en las subcarpetas
  function endSearch() {
    searchTurn++;
    if (found || !notice.hidden) { found = null; notice.hidden = true; invoke("stop_search"); }
  }
  async function search(quiet) {
    const text = filter.value.trim();
    if (!text) return;
    const turn = ++searchTurn;
    if (!quiet) {
      notice.replaceChildren(h("span", {}, tr`Buscando «${text}» en ${label(data.path)} y sus subcarpetas`), h("button", { className: "boton", onclick: () => invoke("stop_search") }, tr("Parar")));
      notice.hidden = false;
    }
    const result = await invoke("search", { root: data.path, text }).catch((e) => (toast(e), []));
    if (turn !== searchTurn) return;
    found = result;
    notice.replaceChildren(h("span", {}, tr`${plural(result.length, tr("resultado"), tr("resultados"))} de «${text}» en ${label(data.path)} y sus subcarpetas${result.length >= 5000 ? tr(". Hay más: afina la búsqueda") : ""}`),
      h("button", { className: "boton", onclick: () => { filter.value = ""; endSearch(); refresh(); } }, tr("Volver a la carpeta")));
    quiet ? repaint() : refresh();
  }
  async function weigh(which) {
    const dirs = which.filter((i) => i.dir);
    const redo = () => { for (const [i, el] of cells) if (shown[i].dir) { el.remove(); cells.delete(i); } changed(); };
    for (const d of dirs) weights.set(d.path, null);
    redo();
    for (const d of dirs) { const w = await invoke("measure", { path: d.path }).catch(() => null); w ? weights.set(d.path, w.bytes) : weights.delete(d.path); redo(); }
  }

  // Acciones
  const create = async () => {
    const name = await prompt(tr("Carpeta nueva"), tr("Carpeta nueva "), tr("Crear"));
    if (name) invoke("new_folder", { dir: data.path, name }).then((p) => { toast(tr("Carpeta creada")); update([p]); }, toast);
  };
  /** Cambio dentro del comprimido. */
  const alter = (command, args, text) => busy(tr("Actualizando el comprimido"), true, command, { file: box.file, ...args }).then(() => toast(tr`${text}. Ctrl+Z lo deshace`), toast).then(refreshAll);
  const rename = async () => {
    const sel = picked();
    if (box) {
      if (!editable || sel.length !== 1) return toast(editable ? tr("Dentro de un comprimido, los nombres se cambian de uno en uno") : tr("Este comprimido no se puede cambiar por dentro"));
      const name = await prompt(tr("Cambiar nombre"), sel[0].name, tr("Cambiar nombre"));
      return name && alter("archive_rename", { item: sel[0].path, name }, tr("Nombre cambiado"));
    }
    if (sel.length > 1) return renameMany(sel);
    const name = await prompt(tr("Cambiar nombre"), sel[0].name, tr("Cambiar nombre"));
    if (name) invoke("rename", { items: [[sel[0].path, name]] }).then(() => { toast(tr("Nombre cambiado")); update([`${parentOf(sel[0].path)}\\${name}`]); refreshAll(); }, toast);
  };
  const recycle = () => {
    const sel = paths();
    if (box) return editable ? alter("archive_remove", { items: sel }, tr`${plural(sel.length, tr("elemento quitado"), tr("elementos quitados"))} de ${base(box.file)}`) : toast(tr("Este comprimido no se puede cambiar por dentro"));
    invoke("recycle", { paths: sel }).then(() => toast(tr`${plural(sel.length, tr("elemento enviado"), tr("elementos enviados"))} a la papelera. Ctrl+Z lo recupera`), toast).then(refreshAll);
  };
  const clip = (cut) => { const sel = paths(); if (box) return toast(tr("Para sacarlos, arrástralos a otra carpeta o usa «Extraer»")); if (sel.length) invoke("clip_files", { paths: sel, cut }).then(() => toast(tr`${plural(sel.length, tr("elemento"), tr("elementos"))} para ${cut ? tr("mover") : tr("copiar")}: pega donde quieras`), toast); };
  const paste = () => (!box ? carry("paste", { dest: data.path }) : editable ? addInside(box.file, data.path, null) : toast(tr("Este comprimido no se puede cambiar por dentro")));
  const beside = box && parentOf(box.file);
  const takeAll = () => extract(box.file, [], beside, true).then((made) => made && go(tab, dir(made[0])));
  const takeSome = () => extract(box.file, paths(), beside, false);
  const copyPath = () => navigator.clipboard.writeText(paths().join("\r\n")).then(() => toast(chosen.size > 1 ? tr("Rutas copiadas") : tr("Ruta copiada")), () => toast(tr("Windows no ha dejado copiar la ruta")));
  const sendOther = (moving) => () => carry("transfer_to", { items: paths(), dest: otherPane(tab).loc.path, moving });

  function itemMenu(e) {
    const sel = picked();
    const one = sel.length === 1 ? sel[0] : null;
    const other = otherPane(tab)?.loc;
    if (box) return menu(e, [
      one && [tr("Abrir"), one.dir ? "carpeta" : "documento", () => enter(one), tr("Intro")], one && [tr("Vista previa"), "ojo", look_, tr("Espacio")], "-",
      [tr`Extraer en ${label(beside)}`, "sacar", takeSome], other?.type === "dir" && !isArchive(other.path) && [tr("Extraer en el otro panel"), "dos", () => extract(box.file, paths(), other.path, false)], "-",
      one && [tr("Cambiar nombre"), "renombrar", rename, "F2", !editable], [tr("Quitar del comprimido"), "papelera", recycle, tr("Supr"), !editable],
    ]);
    const packed = one && !one.dir && isArchive(one.name);
    const pinned = one?.dir && pins.some((p) => sameDir(p, one.path));
    menu(e, [
      one && [tr("Abrir"), one.dir ? "carpeta" : "documento", () => enter(one), tr("Intro")],
      packed && [tr("Extraer en una carpeta"), "sacar", () => extract(one.path, [], parentOf(one.path), true)], packed && [tr("Extraer aquí"), "sacar", () => extract(one.path, [], parentOf(one.path), false)],
      one && !one.dir && (packed || isDisc(one.name)) && [tr("Abrir con su programa"), "fuera", () => launch(one.path)],
      one && !one.dir && [tr("Abrir con"), "fuera", () => invoke("open_with", { path: one.path }).catch(toast)],
      one && [tr("Vista previa"), "ojo", look_, tr("Espacio")],
      one?.dir && [tr("Abrir en pestaña nueva"), "mas", () => newTab(dir(one.path))],
      one?.dir && [tr("Abrir en el otro panel"), "dos", () => (otherPane(tab) ? go(otherPane(tab), dir(one.path)) : split(top(tab), dir(one.path)))],
      found && one && [tr("Ir a su carpeta"), "carpeta", () => go(tab, dir(parentOf(one.path)), undefined, [one.path])], "-",
      [tr("Cortar"), "cortar", () => clip(true), "Ctrl+X"], [tr("Copiar"), "copiar", () => clip(false), "Ctrl+C"],
      !found && [tr("Duplicar aquí"), "copiar", () => carry("transfer_to", { items: paths(), dest: data.path, moving: false })],
      other?.type === "dir" && !sameDir(other.path, data.path) && [tr("Copiar al otro panel"), "dos", sendOther(false)],
      other?.type === "dir" && !sameDir(other.path, data.path) && [tr("Mover al otro panel"), "dos", sendOther(true)], "-",
      [tr("Cambiar nombre"), "renombrar", rename, "F2"], [tr("Enviar a la papelera"), "papelera", recycle, tr("Supr")], "-",
      [tr("Comprimir en ZIP"), "caja", () => compress(paths(), "zip")], [tr("Comprimir en 7z"), "caja", () => compress(paths(), "7z")], "-",
      one?.dir && [tr("Ver qué ocupa espacio"), "mapa", () => seeUsage(tab, one.path)],
      sel.some((i) => i.dir) && [tr("Calcular tamaño"), "disco", () => weigh(sel)],
      one?.dir && [pinned ? tr("Desanclar del lateral") : tr("Anclar en el lateral"), "anclar", () => pin(one.path, !pinned)],
      [tr("Copiar ruta"), "ruta", copyPath],
      one && [tr("Ver en el Explorador de Windows"), "fuera", () => invoke("reveal", { path: one.path }).catch(toast)],
      one && [tr("Propiedades"), "info", () => invoke("properties", { path: one.path }).catch(toast)],
    ]);
  }
  const folderMenu = (e) => box ? menu(e, [[tr("Extraer todo"), "sacar", takeAll], [tr("Pegar"), "pegar", paste, "Ctrl+V", !editable], [tr("Deshacer"), "deshacer", () => undo(false), "Ctrl+Z"], [tr("Seleccionar todo"), "detalles", selectAll, "Ctrl+A"]]) : menu(e, [
    [tr("Carpeta nueva"), "nueva", create, tr("Ctrl+Mayús+N")], [tr("Pegar"), "pegar", paste, "Ctrl+V"], [tr("Deshacer"), "deshacer", () => undo(false), "Ctrl+Z"], "-",
    [tr("Ordenar esta carpeta"), "ordenar", () => analyze(tab, data.path), "", !!data.refuse], [tr("Sus reglas"), "reglas", () => go(tab, rulesOf(data.path)), "", !!data.refuse], "-",
    [tr("Ver qué ocupa espacio"), "mapa", () => seeUsage(tab, data.path)], [tr("Buscar archivos repetidos"), "repetidos", () => seeRepeated(tab, data.path)],
    [tr("Calcular tamaño de las carpetas"), "disco", () => weigh(shown), "", !shown.some((i) => i.dir)],
    [tr("Seleccionar todo"), "detalles", selectAll, "Ctrl+A"], [tr("Actualizar"), "recargar", () => update(), "F5"], "-",
    [tr("Abrir terminal aquí"), "terminal", () => invoke("terminal", { path: data.path }).catch(toast)],
    [pins.some((p) => sameDir(p, data.path)) ? tr("Desanclar del lateral") : tr("Anclar en el lateral"), "anclar", () => pin(data.path, !pins.some((p) => sameDir(p, data.path)))],
    [tr("Propiedades"), "info", () => invoke("properties", { path: data.path }).catch(toast)],
  ]);
  const selectAll = () => { shown.forEach((_, i) => chosen.add(i)); changed(); };
  const look_ = () => peek(() => shown[cursor], (d) => select(cursor + d), enter, box ? outside : undefined);

  const onSome = [icon("cortar", tr("Cortar (Ctrl+X)"), () => clip(true)), icon("copiar", tr("Copiar (Ctrl+C)"), () => clip(false))];
  const onPick = box ? [tool("sacar", tr("Extraer selección"), takeSome)] : [];
  const renameTool = icon("renombrar", tr("Cambiar nombre (F2)"), rename);
  const trash = icon("papelera", box ? tr("Quitar del comprimido (Supr)") : tr("Enviar a la papelera (Supr)"), recycle);
  // Botones que abren su lista debajo, con lo que hay puesto marcado.
  const drop = (name, text, items) => { const b = icon(name, text, () => { const r = b.getBoundingClientRect(); menu({ preventDefault() {}, stopPropagation() {}, clientX: r.left, clientY: r.bottom + 4 }, items()); }); b.classList.add("lista-abajo"); b.setAttribute("aria-haspopup", "menu"); b.append(glyph("desc")); return b; };
  const views = drop(look.view, tr("Vista"), () => [["detalles", tr("Detalles")], ["cuadricula", tr("Cuadrícula")]].map(([v, text]) => [text, v, () => { look.view = v; repaint(); }, look.view === v && "✓"]));
  const panel = icon("panel", tr("Panel de detalles"), () => { look.panel = !look.panel; panel.setAttribute("aria-pressed", String(look.panel)); changed(); });
  const sortBy = (col, up) => () => { look.sort = { col, up }; repaint(); };
  const order = drop("orden", tr("Ordenar la lista por"), () => [...HEADS.map(([c, text], i) => [text, ["renombrar", "reloj", "documento", "disco"][i], sortBy(c, c === "name" || c === "type"), c === look.sort.col && "✓"]), "-",
    [tr("Ascendente"), "subir", sortBy(look.sort.col, true), look.sort.up && "✓"], [tr("Descendente"), "bajar", sortBy(look.sort.col, false), !look.sort.up && "✓"]]);

  const at = (e) => { const i = e.target.closest("[data-i]")?.dataset.i; return i == null ? null : +i; };
  list.addEventListener("scroll", paint);
  list.addEventListener("mousedown", (e) => {
    const i = at(e);
    if (e.button !== 0 || i == null || e.ctrlKey || e.shiftKey) return;
    const move = (m) => {
      if (Math.hypot(m.clientX - e.clientX, m.clientY - e.clientY) < 6) return;
      end();
      if (!chosen.has(i)) select(i);
      startDrag(paths(), m, box?.file);
    };
    const end = () => { removeEventListener("mousemove", move); removeEventListener("mouseup", end); };
    addEventListener("mousemove", move);
    addEventListener("mouseup", end);
  });
  list.addEventListener("click", (e) => { if (justDragged) return; const i = at(e); if (i != null) select(i, { add: e.ctrlKey, range: e.shiftKey }); else { chosen.clear(); changed(); } });
  list.addEventListener("dblclick", (e) => at(e) != null && enter(shown[at(e)]));
  list.addEventListener("auxclick", (e) => { const it = shown[at(e)]; if (e.button === 1 && it?.dir) newTab(dir(it.path)); });
  list.addEventListener("contextmenu", (e) => { const i = at(e); if (i == null) { chosen.clear(); changed(); return folderMenu(e); } if (!chosen.has(i)) select(i); itemMenu(e); });
  list.addEventListener("keydown", (e) => {
    if (e.altKey) return;
    if (e.ctrlKey) {
      if (e.shiftKey) return;
      const act = { a: selectAll, c: () => clip(false), x: () => clip(true), v: paste }[e.key.toLowerCase()];
      if (act) { e.preventDefault(); act(); }
      return;
    }
    const cols = columns();
    const page = Math.max(1, Math.floor(list.clientHeight / SHAPES[look.view].row)) * cols;
    const to = { ArrowDown: cursor < 0 ? 0 : cursor + cols, ArrowUp: cursor - cols, ArrowRight: cols > 1 ? cursor + 1 : null, ArrowLeft: cols > 1 ? cursor - 1 : null,
      PageDown: cursor + page, PageUp: cursor - page, Home: 0, End: shown.length - 1 }[e.key];
    if (to != null) { e.preventDefault(); select(to, { range: e.shiftKey }); }
    else if (e.key === "Enter" && chosen.size === 1) enter(picked()[0]);
    else if (e.key === " " && chosen.size) { e.preventDefault(); look_(); }
    else if (e.key === "F2" && chosen.size) rename();
    else if (e.key === "Delete" && chosen.size) recycle();
    else if (e.key === "ContextMenu" || (e.key === "F10" && e.shiftKey)) { const r = (cells.get(cursor) ?? list).getBoundingClientRect(); const where = { preventDefault: () => e.preventDefault(), stopPropagation() {}, clientX: r.left + 40, clientY: r.top + 20 }; chosen.size ? itemMenu(where) : folderMenu(where); }
    else if (e.key === "Backspace" && parentOf(data.path)) go(tab, dir(parentOf(data.path)));
    else if (e.key.length === 1 && e.key !== " ") filter.focus();
  });

  show(tab, label(data.path), "carpeta",
    h("div", { className: "herramientas" }, box ? [tool("sacar", tr("Extraer todo"), takeAll, false, "fuerte"), onPick] : [tool("ordenar", tr("Ordenar esta carpeta"), () => analyze(tab, data.path), !!data.refuse, "fuerte"),
      tool("reglas", tr("Sus reglas"), () => go(tab, rulesOf(data.path)), !!data.refuse)], h("i"),
      !box && [icon("nueva", tr("Carpeta nueva"), create), onSome], icon("pegar", tr("Pegar (Ctrl+V)"), paste), renameTool, trash, icon("deshacer", tr("Deshacer (Ctrl+Z)"), () => undo(false)),
      h("span", { className: "hueco" }), order, views, h("i"), panel),
    box ? h("p", { className: "por-que" }, tr`Estás dentro de ${base(box.file)}.`, editable ? tr(" Puedes añadir, quitar y cambiar nombres sin extraerlo.") : box.locked ? tr(" Tiene contraseña: se pedirá al abrir o extraer algo.") : tr(" Se puede abrir y extraer, pero no cambiar."),
      box.refused ? tr` ${plural(box.refused, tr("elemento no se muestra"), tr("elementos no se muestran"))} por ser enlaces o rutas peligrosas.` : "")
      : data.refuse && h("p", { className: "por-que" }, tr`Esta carpeta no se puede ordenar. ${data.refuse}.`), notice,
    h("div", { className: "partido" }, h("div", { className: "contenido" }, heads, list), side), foot);
  Object.assign(tab, { filter, update, shows: update, stamp: data.stamp, create: box ? null : create });
  new ResizeObserver(paint).observe(list);
  refresh();
  if (pick) repaint(pick);
  if (tab === active) { chrome(); if (!document.querySelector("dialog[open]")) list.focus(); }
}

// Lo que cambien otros programas aparece solo: se mira la fecha de las carpetas a la vista.
async function lookAround() {
  if (document.hidden || document.querySelector("dialog[open], .menu, .fantasma")) return;
  const seen = panes().filter((p) => top(p) === top(active) && p.update && p.loc?.type === "dir");
  if (!seen.length) return;
  const now = await invoke("stamps", { paths: seen.map((p) => p.loc.path) }).catch(() => []);
  seen.forEach((p, i) => { if (now[i] && p.stamp && now[i] !== p.stamp) { p.stamp = now[i]; p.update?.(); } });
}
setInterval(lookAround, 2000);
// La ventana puede llevar horas preparada y oculta: al salir, que no enseñe lo de entonces.
document.addEventListener("visibilitychange", () => { if (!document.hidden) { lookAround(); sidebar().then(() => active && chrome()); } });

// ── Uso del disco ────────────────────────────────────────
/** Reparte rectángulos proporcionales lo más cuadrados posible. `items` va de mayor a menor. */
function squarify(items, x, y, w, h_) {
  const out = [];
  let total = items.reduce((t, i) => t + i.bytes, 0);
  let i = 0;
  while (i < items.length && total > 0 && w > 0 && h_ > 0) {
    const side = Math.min(w, h_), scale = (w * h_) / total;
    let row = [], sum = 0, worst = Infinity;
    for (let k = i; k < items.length; k++) {
      const s = sum + items[k].bytes * scale;
      const big = items[i].bytes * scale, small = Math.max(items[k].bytes * scale, 1e-9);
      const ratio = Math.max((side * side * big) / (s * s), (s * s) / (side * side * small));
      if (ratio > worst) break;
      [worst, sum] = [ratio, s];
      row.push(items[k]);
    }
    const thick = sum / side;
    let at = 0;
    for (const it of row) {
      const len = (it.bytes * scale) / thick;
      out.push(w >= h_ ? { it, x, y: y + at, w: thick, h: len } : { it, x: x + at, y, w: len, h: thick });
      at += len;
    }
    if (w >= h_) { x += thick; w -= thick; } else { y += thick; h_ -= thick; }
    total -= row.reduce((t, r) => t + r.bytes, 0);
    i += row.length;
  }
  return out;
}
const share = (part, all) => (all ? `${nf.format((100 * part) / all)} %` : "");

const FAMILIES = { datos: tr("Datos de juegos y programas"), imagen: tr("Imágenes"), audio: tr("Audio"), doc: tr("Documentos"), video: tr("Vídeos"), codigo: tr("Código y compilación"), zip: tr("Comprimidos y discos virtuales"), app: tr("Programas"), otro: tr("Otros") };
function usageView(tab, r) {
  const { view, volume } = r;
  const root = tab.loc.path;
  const open = (path) => go(tab, usageOf(root, path));
  const again = () => go(tab, tab.loc, "again");
  const used = volume ? volume.total - volume.free : view.bytes;
  const unseen = volume ? Math.max(0, used - view.bytes) : 0;
  const parts = [...view.parts];
  if (view.rest[0]) parts.push({ name: tr`${num(view.rest[0])} elementos más pequeños`, bytes: view.rest[1], inner: [], other: true });
  if (unseen > used / 200) parts.push({ name: tr("Reservado o sin permiso para verlo"), bytes: unseen, inner: [], other: true });
  parts.sort((a, b) => b.bytes - a.bytes);
  const whole = parts.reduce((t, p) => t + p.bytes, 0);

  const bin = async (p) => {
    try { await invoke("recycle", { paths: [p.path] }); await invoke("usage_forget", { path: p.path, bytes: p.bytes }); toast(tr`${p.name} enviado a la papelera. El espacio se libera al vaciarla`); redo(); } catch (e) { toast(e); }
  };
  /** Repinta con los números de ahora sin perder el punto de la lista. */
  async function redo() {
    const fresh = await invoke("usage", { root, path: view.path, again: false }).catch(() => null);
    if (!fresh || tab.redo !== redo) return;
    const y = list.scrollTop;
    tab.loc = usageOf(root, fresh.view.path);
    usageView(tab, fresh);
    const l = tab.node.querySelector(".medidas");
    if (l) l.scrollTop = y;
  }
  const act = (p) => (e) => p.path && menu(e, [
    p.id != null && [tr("Ver qué ocupa dentro"), "mapa", () => open(p.path)],
    p.id != null ? [tr("Abrir en pestaña nueva"), "mas", () => newTab(dir(p.path))] : [tr("Ir a su carpeta"), "carpeta", () => go(tab, dir(parentOf(p.path)), undefined, [p.path])],
    [tr("Ver en el Explorador de Windows"), "fuera", () => invoke("reveal", { path: p.path }).catch(toast)], "-", [tr("Enviar a la papelera"), "papelera", () => bin(p)],
  ]);
  const enter = (p) => (p.id != null ? open(p.path) : p.path && go(tab, dir(parentOf(p.path)), undefined, [p.path]));

  // Mapa: el área es el tamaño y el color, el tipo de archivo. Las carpetas son cajas con lo suyo dentro.
  // La lista de al lado dice lo mismo con números, y lo señalado se marca en los dos sitios.
  const HEAD = 20;
  const map = h("div", { className: "mapa", role: "img", "aria-label": tr("Mapa de tamaños. Los mismos datos están en la lista") });
  const foot = h("div", { className: "pie ruta" });
  const rows = new Map();
  let lit = null;
  const about = (p, all) => (p.path ? `${p.path}, ${size(p.bytes)}${p.id != null ? tr` en ${files(p.files)}` : ""}${all ? `, ${share(p.bytes, all)}` : ""}` : `${p.name}, ${size(p.bytes)}`);
  function light(p) {
    if (p === lit) return;
    for (const el of tab.node.querySelectorAll(".senalado")) el.classList.remove("senalado");
    lit = p;
    foot.textContent = about(p ?? { path: view.path, bytes: view.bytes, files: view.files, id: view.id });
    if (!p) return;
    rows.get(p)?.classList.add("senalado");
    for (const el of map.querySelectorAll(".pieza")) if (el._it === p) el.classList.add("senalado");
  }
  /** Carpeta que no se abre en el mapa: se ve de qué está hecha. Al pulsar se entra en ella. */
  function blend(el, mix, x, y, w, h_) {
    if (w < 1 || h_ < 1) return;
    for (const c of squarify(mix.map(([family, bytes]) => ({ family, bytes })), x, y, w, h_)) {
      if (c.w < 1 || c.h < 1) continue;
      const b = h("div", { className: `mezcla k-${c.it.family}` }, c.w > 90 && c.h > 40 && [h("span", {}, size(c.it.bytes)), h("span", { className: "nom" }, FAMILIES[c.it.family])]);
      Object.assign(b.style, { left: `${c.x + 0.5}px`, top: `${c.y + 0.5}px`, width: `${Math.max(1, c.w - 1)}px`, height: `${Math.max(1, c.h - 1)}px` });
      el.append(b);
    }
  }
  function tile(p, r, depth, all) {
    const el = h("div", { className: `pieza ${p.other ? "resto" : p.id != null ? "caja" : `archivo-mapa k-${p.family}`}` });
    el._it = p; // «part» ya significa otra cosa en el navegador
    Object.assign(el.style, { left: `${r.x}px`, top: `${r.y}px`, width: `${r.w}px`, height: `${r.h}px` });
    const wide = r.w > 46 && r.h > 21;
    if (p.id == null && !p.other) {
      // El tamaño primero: en una pieza pequeña dice más que un nombre cortado.
      if (wide) el.append(h("span", {}, size(p.bytes)), r.h > 38 ? h("span", { className: "nom" }, p.name) : "");
      return el;
    }
    // Una carpeta que casi solo contiene otra no aporta un marco más: se juntan en un rótulo.
    let deep = p;
    const names = [p.name];
    for (let one; (one = deep.inner?.find((i) => i.id != null && i.bytes >= 0.93 * deep.bytes && i.inner?.length)); ) { deep = one; names.push(one.name); }
    if (wide) el.append(h("header", {}, h("b", {}, names.join(" › ")), r.w > 120 && h("span", {}, size(p.bytes)), r.w > 180 && h("span", { className: "tenue" }, share(p.bytes, all))));
    if (p.other) return el;
    const top = wide ? HEAD : 2;
    const pad = depth ? 2 : 3;
    const room = [pad, top, r.w - 2 * pad - 2, r.h - top - pad - 1];
    const drawn = depth < 3 && deep.inner?.length && r.w > (depth ? 44 : 70) && r.h > (depth ? 46 : 48);
    if (drawn) {
      const inside = deep.inner.filter((i) => i.bytes > 0);
      const rest = deep.bytes - inside.reduce((t, i) => t + i.bytes, 0);
      if (rest > deep.bytes / 100) {
        // Lo que no cabe uno a uno: se sabe de qué familias es restando lo que sí se dibuja.
        const left = new Map(deep.mix);
        for (const i of inside) for (const [f, b] of i.id == null ? [[i.family, i.bytes]] : i.mix) left.set(f, (left.get(f) ?? 0) - b);
        inside.push({ bytes: rest, blend: [...left].filter((x) => x[1] > 0).sort((a, b) => b[1] - a[1]) });
      }
      inside.sort((a, b) => b.bytes - a.bytes);
      for (const c of squarify(inside, ...room)) if (c.w > 3 && c.h > 3) c.it.blend ? blend(el, c.it.blend, c.x, c.y, c.w, c.h) : el.append(tile(c.it, { x: c.x + 0.5, y: c.y + 0.5, w: c.w - 1, h: c.h - 1 }, depth + 1, deep.bytes));
    } else blend(el, p.mix, ...(r.w > 12 && r.h > 12 ? room : [0, 0, r.w - 2, r.h - 2]));
    return el;
  }
  function paint() {
    const [w, hgt] = [map.clientWidth, map.clientHeight];
    if (!w || !hgt) return;
    map.replaceChildren(...squarify(parts.filter((p) => p.bytes > 0), 0, 0, w, hgt).filter((t) => t.w > 3 && t.h > 3).map((t) => tile(t.it, { x: t.x + 1, y: t.y + 1, w: t.w - 2, h: t.h - 2 }, 0, whole)));
    lit = undefined;
    light(null);
  }
  const partAt = (e) => e.target.closest(".pieza")?._it ?? null;
  map.addEventListener("mousemove", (e) => light(partAt(e)));
  map.addEventListener("mouseleave", () => light(null));
  map.addEventListener("click", (e) => partAt(e) && enter(partAt(e)));
  map.addEventListener("auxclick", (e) => { const p = partAt(e); if (e.button === 1 && p?.id != null) newTab(dir(p.path)); });
  map.addEventListener("contextmenu", (e) => { const p = partAt(e); p?.path ? act(p)(e) : e.preventDefault(); });
  new ResizeObserver(paint).observe(map);

  // Leyenda: solo las familias que hay aquí. Al señalar una se apagan las demás.
  const here = new Map(view.mix);
  const legend = h("div", { className: "leyenda" }, Object.entries(FAMILIES).filter(([k]) => here.has(k)).map(([k, text]) =>
    h("span", { className: `k-${k}`, title: size(here.get(k)), onmouseenter: () => { for (const el of map.querySelectorAll(".archivo-mapa, .mezcla")) el.classList.toggle("apagado", !el.classList.contains(`k-${k}`)); }, onmouseleave: () => { for (const el of map.querySelectorAll(".apagado")) el.classList.remove("apagado"); } }, h("i"), text)));

  // La barra se compara con el mayor de la lista, para que se distingan; el porcentaje, con el total.
  const line = (p, image, name, bytes, all, on, most, count) => {
    const bar = h("i");
    bar.style.width = `${most ? (100 * bytes) / most : 0}%`;
    const el = h("button", { className: "medida", ...on, title: p.path ?? name, onmouseenter: () => light(p), onmouseleave: () => light(null) }, image, h("span", { className: "nombre" }, name),
      h("span", { className: "n" }, size(bytes)), h("span", { className: "tira" }, bar), h("span", { className: "n menor" }, share(bytes, all)), h("span", { className: "n menor" }, count ?? ""));
    rows.set(p, el);
    return el;
  };
  const dot = (k) => h("span", { className: `punto-tipo k-${k}` }, h("i"));
  const lists = {
    carpetas: () => parts.map((p) => line(p, p.other ? glyph("quieto") : p.id != null ? folderIcon() : fileIcon(p.path), p.name, p.bytes, whole, { onclick: () => enter(p), oncontextmenu: act(p) }, parts[0].bytes, p.id != null ? num(p.files) : "")),
    grandes: () => r.biggest.map((b) => ({ ...b, name: base(b.path), files: 1 })).map((b) => line(b, fileIcon(b.path), b.name, b.bytes, view.id ? 0 : view.bytes, { onclick: () => go(tab, dir(parentOf(b.path)), undefined, [b.path]), oncontextmenu: act(b) }, r.biggest[0].bytes)),
    tipos: () => [...view.mix.map(([k, bytes]) => line({ name: FAMILIES[k], bytes }, dot(k), FAMILIES[k], bytes, view.bytes, {}, view.mix[0][1])),
      h("p", { className: "nota tenue" }, tr`Extensiones que más ocupan en ${label(root)}`),
      ...r.kinds.map((k) => line({ name: k.ext ? `.${k.ext}` : tr("Sin extensión"), bytes: k.bytes }, dot(k.family), k.ext ? k.ext.toUpperCase() : tr("Sin extensión"), k.bytes, 0, {}, r.kinds[0].bytes, num(k.files)))],
  };
  const list = h("div", { className: "medidas" });
  const pickers = h("div", { className: "conmutador", role: "tablist" }, [["carpetas", tr("Contenido")], ["grandes", tr("Más grandes")], ["tipos", tr("Por tipo")]].map(([k, text]) => h("button", { role: "tab", "data-lista": k, onclick: () => pickList(k) }, text)));
  function pickList(k) { tab.usageList = k; rows.clear(); list.replaceChildren(...lists[k]()); list.scrollTop = 0; for (const b of pickers.children) b.setAttribute("aria-selected", String(b.dataset.lista === k)); }

  // El reparto entre lista y mapa se arrastra.
  const left = h("div", { className: "uso-lista" }, pickers, list);
  left.style.width = look.usageWidth ? `${look.usageWidth}px` : "clamp(370px, 36%, 470px)";
  const handle = h("div", { className: "tirador", onmousedown: (e) => {
    e.preventDefault();
    const [x, w] = [e.clientX, left.offsetWidth];
    const move = (m) => { look.usageWidth = Math.max(290, Math.min(left.parentNode.offsetWidth - 240, w + m.clientX - x)); left.style.width = `${look.usageWidth}px`; };
    const end = () => { removeEventListener("mousemove", move); removeEventListener("mouseup", end); };
    addEventListener("mousemove", move);
    addEventListener("mouseup", end);
  } });

  const state = h("span", { className: "tenue estado-uso", title: tr("Se actualiza solo cuando cambia el espacio del disco"), "data-measuring": r.measuring }, r.measuring ? tr("Actualizando") : r.seconds < 90 ? tr("Al día") : tr`Medido hace ${num(Math.round(r.seconds / 60))} min`);
  const bar = volume && h("progress", { max: volume.total, value: used, "aria-label": tr("Espacio ocupado") });
  show(tab, tr`Uso de ${label(root)}`, "mapa",
    h("div", { className: "herramientas" }, h("div", { className: "rastro" }, view.trail.map(([path, name], i) => [i > 0 && glyph("flecha"), h("button", { disabled: path === view.path, onclick: () => open(path) }, i ? name : label(root))])),
      h("span", { className: "tenue resumen-uso" }, volume ? tr`${size(used)} ocupados y ${size(volume.free)} libres` : tr`${size(view.bytes)} en ${files(view.files)}`), bar, h("span", { className: "hueco" }),
      icon("carpeta", tr("Abrir la carpeta"), () => go(tab, dir(view.path))), state, icon("repetidos", tr("Buscar repetidos aquí"), () => seeRepeated(tab, view.path)), icon("recargar", tr("Medir otra vez"), again)),
    r.denied > 0 && !view.id && h("p", { className: "por-que" }, tr`${plural(r.denied, tr("carpeta no se ha podido leer"), tr("carpetas no se han podido leer"))} por permisos.`),
    h("div", { className: "uso" }, left, handle, h("div", { className: "uso-mapa" }, map, legend)), foot);
  Object.assign(tab, { redo, state, turn: r.turn });
  if (r.measuring) { clearTimeout(soon); soon = setTimeout(watchUsage, 300); }
  pickList(tab.usageList ?? "carpetas");
}

// El mapa se pone al día solo: lo borrado desaparece enseguida, y si cambia el espacio libre se vuelve a medir.
let soon;
async function watchUsage() {
  let working = false;
  if (document.hidden || document.querySelector("dialog[open], .menu")) return;
  for (const p of panes().filter((p) => top(p) === top(active) && p.redo)) {
    const { redo, state } = p;
    const now = await invoke("usage_tick", { root: p.loc.path, path: p.loc.at }).catch(() => null);
    if (!now || p.redo !== redo) continue;
    if (now.measuring) { state.textContent = tr("Actualizando"); state.dataset.measuring = ""; working = true; }
    if (now.turn !== p.turn) await redo();
    else if (!now.measuring && "measuring" in state.dataset) { state.textContent = tr("Al día"); delete state.dataset.measuring; }
  }
  // Mientras se mide se pregunta más a menudo: el resultado se pinta en cuanto está.
  clearTimeout(soon);
  if (working) soon = setTimeout(watchUsage, 300);
}
setInterval(watchUsage, 2000);

// ── Repetidos ────────────────────────────────────────────
const repeats = new Map();
async function findRepeated(path, again) {
  if (again || !repeats.has(path)) repeats.set(path, await busy(tr("Mirando carpetas"), true, "repeated", { root: path }));
  return repeats.get(path);
}
function repeatedView(tab, r) {
  const root = tab.loc.path;
  const out = new Set(); // lo que irá a la papelera
  const LIMIT_GROUPS = 300;
  const seen = r.groups.slice(0, LIMIT_GROUPS);
  const boxes = new Map();
  const waste = r.groups.reduce((t, g) => t + g.bytes * (g.paths.length - 1), 0);
  const sizeOf = new Map(seen.flatMap((g) => g.paths.map((p) => [p, g.bytes])));
  const go_ = h("button", { className: "boton principal", onclick: send });
  const count = () => { const bytes = [...out].reduce((t, p) => t + sizeOf.get(p), 0); go_.textContent = out.size ? tr`Enviar ${num(out.size)} a la papelera (${size(bytes)})` : tr("Nada marcado"); go_.disabled = !out.size; };
  const mark = (g, p, on) => {
    if (on && g.paths.every((x) => x === p || out.has(x))) { boxes.get(p).checked = false; return toast(tr("Tiene que quedar al menos uno de cada")); }
    on ? out.add(p) : out.delete(p);
    boxes.get(p).checked = on;
    count();
  };
  const markAll = () => { for (const g of seen) for (const [i, p] of g.paths.entries()) i ? mark(g, p, true) : out.has(p) && mark(g, p, false); };
  const none = () => { for (const p of [...out]) { out.delete(p); boxes.get(p).checked = false; } count(); };
  async function send() {
    const groups = seen.map((g) => ({ keep: g.paths.find((p) => !out.has(p)), extra: g.paths.filter((p) => out.has(p)) })).filter((g) => g.extra.length);
    if (!(await ask(tr`Enviar ${num(out.size)} copias a la papelera`, h("p", {}, tr("De cada archivo se queda al menos uno, y antes se comprueba otra vez que son idénticos. Ctrl+Z las recupera.")), tr("Enviar a la papelera")))) return;
    try {
      const s = await busy(tr("Comprobando las copias"), true, "recycle_spares", { groups });
      const gone = new Set(s.sent);
      r.groups = r.groups.map((g) => ({ ...g, paths: g.paths.filter((p) => !gone.has(p)) })).filter((g) => g.paths.length > 1);
      toast(tr`${plural(s.sent.length, tr("copia enviada"), tr("copias enviadas"))} a la papelera`);
      if (s.failed.length) await ask(tr("Algunas se han quedado"), h("ul", {}, s.failed.map((f) => h("li", { className: "ruta" }, tr`${f.path}: ${f.why}`))), tr("Entendido"), tr("Cerrar"));
      repeatedView(tab, r);
    } catch (e) { toast(e); }
  }
  show(tab, tr`Repetidos en ${label(root)}`, "repetidos",
    h("div", { className: "herramientas" }, tool("carpeta", tr("Abrir la carpeta"), () => go(tab, dir(root))), tool("mapa", tr("Ver qué ocupa espacio"), () => seeUsage(tab, root)),
      tool("recargar", tr("Buscar otra vez"), async () => { try { await findRepeated(root, true); go(tab, tab.loc, "stay"); } catch (e) { toast(e); } })),
    h("div", { className: "cabeza" }, h("h1", {}, tr`Repetidos en ${label(root)}`),
      h("p", {}, r.groups.length ? tr`${plural(r.groups.length, tr("archivo tiene"), tr("archivos tienen"))} copias idénticas. Quitándolas se liberarían ${size(waste)}.` : tr("No hay archivos repetidos de más de 64 KB.")),
      h("p", { className: "tenue" }, tr`No se mira dentro de proyectos, programas ni carpetas de Windows, porque ahí cada copia hace falta.${r.skipped ? tr` Se han saltado ${num(r.skipped)}.` : ""}`)),
    h("div", { className: "cuerpo" }, seen.map((g) => h("section", { className: "copias" }, h("p", {}, h("b", {}, base(g.paths[0])), h("span", { className: "tenue" }, tr`${num(g.paths.length)} iguales de ${size(g.bytes)}`)),
      g.paths.map((p, i) => { const b = h("input", { type: "checkbox", onchange: (e) => mark(g, p, e.target.checked) }); boxes.set(p, b); return h("label", { oncontextmenu: (e) => menu(e, [[tr("Ir a su carpeta"), "carpeta", () => newTab(dir(parentOf(p)))], [tr("Ver en el Explorador de Windows"), "fuera", () => invoke("reveal", { path: p }).catch(toast)]]) }, b, fileIcon(p), h("span", { className: "ruta" }, p), !i && h("span", { className: "tenue" }, tr("la más antigua"))); }))),
      r.groups.length > LIMIT_GROUPS && h("p", { className: "nota tenue" }, tr`Se enseñan los ${num(LIMIT_GROUPS)} que más ocupan.`)),
    r.groups.length > 0 && h("div", { className: "mando" }, h("div", {}, h("div", { className: "fila" }, h("button", { className: "boton", onclick: markAll }, tr("Marcar las copias y dejar la más antigua")), h("button", { className: "boton", onclick: none }, tr("Desmarcar todo")))), go_));
  count();
}

// ── Propuesta ────────────────────────────────────────────
const options = { recursive: false, duplicates: true };

async function analyze(tab, path) {
  let p;
  try { p = await busy(tr("Mirando la carpeta"), true, "analyze", { path, ...options }); } catch (e) { return toast(e); }
  if (p.cancelled) return toast(tr("Análisis cancelado. No se ha movido nada."));
  proposal(tab, p);
}

function proposal(tab, p) {
  const chosen = new Set(p.ops.map((o) => o.id));
  const groups = new Map();
  for (const o of p.ops) {
    const k = o.quarantine ? "" : o.folder;
    if (!groups.has(k)) groups.set(k, []);
    groups.get(k).push(o);
  }
  const keys = [...groups.keys()].sort((a, b) => !a - !b || byName(a, b));
  const again = (key) => (e) => { options[key] = e.target.checked; analyze(tab, p.root); };

  const target = h("select", { "aria-label": tr("Disco de la copia"), onchange: update },
    p.backups.map((b) => h("option", { value: b.letter }, tr`${b.label || tr("Disco")} (${b.letter}:), ${size(b.free)} libres`)));
  const wants = h("input", { type: "checkbox", checked: p.backups.some((b) => !b.same_disk), disabled: !p.backups.length, onchange: update });
  const note = h("p", { className: "tenue" });
  const go_ = h("button", { className: "boton principal", onclick: apply });

  function update() {
    const sel = p.ops.filter((o) => chosen.has(o.id));
    const b = p.backups.find((x) => x.letter === target.value);
    const total = sum(sel);
    target.disabled = !wants.checked;
    let full = false;
    if (!p.backups.length) note.textContent = tr("No hay otro disco para la copia. Podrás volver atrás, salvo que se estropee este disco.");
    else if (!wants.checked) note.textContent = tr("Sin copia podrás volver atrás, salvo que se estropee el disco o borres después un archivo.");
    else if (b.free < total + 512 * 1024 ** 2) { full = true; note.textContent = tr("La copia no cabe en ese disco. Elige otro o quita archivos."); }
    else note.textContent = tr`Se copian y comprueban ${size(total)} antes de mover nada.${b.same_disk ? tr(" Ojo: es el mismo disco físico, no protege si se avería.") : ""}`;
    go_.textContent = sel.length ? tr`Mover ${files(sel.length)}` : p.ops.length ? tr("Nada seleccionado") : tr("Nada que mover");
    go_.disabled = !sel.length || full;
  }

  async function apply() {
    let r;
    try {
      r = await busy(tr("Guardando el punto de restauración"), true, "apply", { plan: p.id, ops: [...chosen], backup: wants.checked ? target.value : null });
    } catch (e) { return toast(e); }
    result(tab, p, r);
  }

  const drawer = keys.map((k) => divider(p.root, k, groups.get(k), chosen, update));
  const moving = p.ops.filter((o) => !o.quarantine).length;
  const quarantined = p.ops.length - moving;
  const folders = keys.filter(Boolean).length;
  const text = p.ops.length
    ? [moving && tr`${files(moving)} ${moving === 1 ? tr("irá") : tr("irán")} a ${plural(folders, tr("carpeta"), tr("carpetas"))}`,
       quarantined && tr`${files(quarantined)} a la cuarentena`].filter(Boolean).join(tr(" y ")) + `. ${p.kept.length ? tr`${plural(p.kept.length, tr("elemento se queda"), tr("elementos se quedan"))} como está${p.kept.length === 1 ? "" : "n"}.` : ""}`
    : tr("No hay nada que mover: todo está en su sitio o ninguna regla lo reconoce.");
  // Cambiar una regla no recoloca lo que ya está en subcarpetas si no se mira dentro.
  const deeper = !p.ops.length && !options.recursive && h("div", { className: "aviso fila" }, h("span", {}, tr("¿Has cambiado alguna regla? Para recolocar lo que ya está ordenado hay que mirar dentro de las subcarpetas.")), h("button", { className: "boton", onclick: () => { options.recursive = true; analyze(tab, p.root); } }, tr("Mirar dentro")));

  show(tab, tr`Ordenar ${label(p.root)}`, "ordenar",
    h("div", { className: "herramientas" }, tool("atras", tr("Volver sin mover nada"), () => go(tab, dir(p.root), "stay")), h("i"),
      h("label", { className: "marca" }, h("input", { type: "checkbox", checked: options.recursive, onchange: again("recursive") }), tr("Mirar también dentro de las subcarpetas")),
      h("label", { className: "marca" }, h("input", { type: "checkbox", checked: options.duplicates, onchange: again("duplicates") }), tr("Buscar archivos repetidos"))),
    h("div", { className: "cabeza" }, h("h1", {}, tr`Ordenar ${label(p.root)}`), h("p", {}, text, tr(" Todavía no se ha tocado nada.")),
      h("div", { className: p.rules_on ? "fila" : "aviso fila" },
        h("span", { className: p.rules_on ? "tenue" : "" }, p.rules_on ? (p.own_rules ? tr`Con las reglas de ${label(p.root)}.` : tr`Con las reglas de «${OTHERS}»: ${label(p.root)} no tiene propias.`) : tr`${p.own_rules ? tr`Las reglas de ${label(p.root)}` : tr`Las reglas de «${OTHERS}»`} están apagadas, así que no se clasifica ningún archivo.`),
        h("button", { className: "boton", onclick: () => go(tab, rulesOf(p.root)) }, tr("Ver sus reglas"))), deeper),
    h("div", { className: "cuerpo" }, drawer, p.kept.length ? stay(p.root, p.kept) : null),
    h("div", { className: "mando" },
      h("div", {}, h("div", { className: "fila" }, h("label", { className: "marca" }, wants, tr("Hacer antes una copia en")), target), note), go_));
  update();
}

function sheet(cls, box, image, title, sample, count, bytes, rows) {
  const detail = h("div", { className: "detalle", hidden: true });
  const arrow = h("button", { className: "flecha", "aria-expanded": "false", "aria-label": tr`Ver ${title}` }, glyph("flecha"));
  const toggle = () => {
    detail.hidden = !detail.hidden;
    if (!detail.hidden && !detail.children.length) detail.append(...rows());
    arrow.setAttribute("aria-expanded", String(!detail.hidden));
  };
  return h("section", { className: `grupo ${cls}` },
    h("div", { className: "tapa", onclick: (e) => e.target !== box && toggle() }, box, arrow, image, h("b", {}, title),
      h("span", { className: "muestra" }, sample), h("span", { className: "n" }, count), h("span", { className: "n" }, bytes)), detail);
}

const LIMIT = 2000;
const more = (n) => (n > LIMIT ? [h("div", { className: "sin" }, h("span"), h("span", {}, tr`Y ${num(n - LIMIT)} más`))] : []);

function divider(root, folder, ops, chosen, changed) {
  const boxes = new Map();
  const all = h("input", { type: "checkbox", checked: true, "aria-label": tr("Seleccionar todos"), onchange: () => {
    for (const o of ops) { all.checked ? chosen.add(o.id) : chosen.delete(o.id); if (boxes.has(o.id)) boxes.get(o.id).checked = all.checked; }
    changed();
  } });
  const one = (o) => (e) => {
    e.target.checked ? chosen.add(o.id) : chosen.delete(o.id);
    const n = ops.filter((x) => chosen.has(x.id)).length;
    all.checked = n === ops.length;
    all.indeterminate = n > 0 && n < ops.length;
    changed();
  };
  const rows = () => [...ops.slice(0, LIMIT).map((o) => {
    const box = h("input", { type: "checkbox", checked: chosen.has(o.id), onchange: one(o) });
    boxes.set(o.id, box);
    return h("label", {}, box, fileIcon(`${root}\\${o.from}`), h("span", {}, o.from), h("span", { className: "tenue" }, o.renamed ? tr`Pasa a llamarse ${o.name}` : o.quarantine ? o.reason : tr`Regla «${o.reason}»`), h("span", { className: "n" }, size(o.size)));
  }), ...more(ops.length)];
  return sheet(folder ? "" : "cuarentena", all, folder ? folderIcon() : glyph("escudo"), folder ? folder.split("\\").join(" › ") : tr("Cuarentena"),
    ops.slice(0, 6).map((o) => base(o.from)).join(", "), files(ops.length), size(sum(ops)), rows);
}

function stay(root, kept) {
  return sheet("quietos", h("span"), glyph("quieto"), tr("Se quedan como están"), kept.slice(0, 6).map((k) => base(k.rel)).join(", "), plural(kept.length, tr("elemento"), tr("elementos")), "",
    () => [...kept.slice(0, LIMIT).map((k) => h("div", { className: "sin" }, fileIcon(`${root}\\${k.rel}`, k.is_dir), h("span", {}, k.rel), h("span", { className: "tenue" }, k.reason), h("span", { className: "n" }, k.is_dir ? "" : size(k.size)))), ...more(kept.length)]);
}

const problems = (title, list) => list.length > 0 && h("section", {}, h("h2", {}, title),
  h("div", { className: "detalle" }, list.slice(0, LIMIT).map((s) => h("div", { className: "sin" }, glyph("documento"), h("span", { className: "ruta" }, s.path), h("span", { className: "tenue" }, s.why), h("span")))));

function result(tab, p, r) {
  const undo = h("button", { className: "boton", onclick: () => restore(tab, r.id) }, tr("Deshacer la limpieza"));
  show(tab, tr("Limpieza terminada"), "ordenar",
    h("div", { className: "cabeza" },
      h("h1", {}, r.cancelled ? tr`Cancelado tras mover ${files(r.moved)}` : tr`${files(r.moved)} en su sitio`),
      r.missing.length
        ? h("p", { className: "aviso mal" }, tr`No se localizan ${files(r.missing.length)}: ${r.missing.join(", ")}. Otro programa los ha movido durante la limpieza.`)
        : h("p", {}, r.moved ? tr("Comprobado uno a uno: no falta ninguno. Puedes deshacerlo ahora o más tarde desde sus Reglas.") : tr("No se ha movido nada.")),
      r.emptied.length > 0 && h("p", { className: "tenue" }, tr`${plural(r.emptied.length, tr("carpeta vacía quitada"), tr("carpetas vacías quitadas"))}: ${r.emptied.slice(0, 5).join(", ")}${r.emptied.length > 5 ? "…" : ""}. Si deshaces la limpieza, vuelven.`),
      h("div", { className: "fila" }, h("button", { className: "boton principal", onclick: () => go(tab, dir(p.root), "stay") }, tr`Ver ${label(p.root)}`), r.moved > 0 && undo)),
    h("div", { className: "cuerpo" }, problems(tr`${files(r.skipped.length)} sin mover`, r.skipped)));
}

// ── Papelera ─────────────────────────────────────────────
function binView(tab, list) {
  const chosen = new Set();
  const until = Math.max(0, ...list.map((t) => t.deleted_ms));
  const sums = (some) => some.reduce((t, i) => t + i.size, 0);
  const again = () => tab.loc.type === "bin" && go(tab, BIN, "stay");
  const rows = h("div", { className: "borrados" });
  const count = h("span", { className: "tenue" });
  const picked = () => list.filter((t) => chosen.has(t.id));
  const all = h("input", { type: "checkbox", "aria-label": tr("Seleccionar todos"), onchange: () => { for (const t of visible()) all.checked ? chosen.add(t.id) : chosen.delete(t.id); draw(); } });
  const filter = h("input", { className: "filtro", type: "search", placeholder: tr("Filtrar la papelera"), "aria-label": tr("Filtrar la papelera"), oninput: () => draw() });
  const visible = () => { const q = filter.value.trim().toLowerCase(); return q ? list.filter((t) => t.from.toLowerCase().includes(q)) : list; };
  const end = async (command, args, done) => {
    try {
      const r = await busy(command === "bin_restore" ? tr("Devolviendo a su sitio") : tr("Borrando para siempre"), true, command, args);
      toast(done(r));
      if (r.failed.length) await ask(tr`${plural(r.failed.length, tr("elemento no se ha"), tr("elementos no se han"))} podido ${command === "bin_restore" ? tr("restaurar") : tr("borrar")}`, h("ul", {}, r.failed.slice(0, 200).map((f) => h("li", { className: "ruta" }, tr`${f.path}: ${f.why}`))), tr("Entendido"), tr("Cerrar"));
    } catch (e) { toast(e); }
    refreshAll();
  };
  const restore = (some) => end("bin_restore", { ids: some.map((t) => t.id) }, (r) => tr`${plural(r.done, tr("elemento ha vuelto"), tr("elementos han vuelto"))} a su sitio${r.renamed ? tr`, ${num(r.renamed)} con otro nombre porque el suyo estaba ocupado` : ""}`);
  const erase = async (some) => {
    const what = some ? plural(some.length, tr("elemento"), tr("elementos")) : tr("todo lo que hay en la papelera");
    if (await ask(some ? tr("Borrar para siempre") : tr("Vaciar la papelera"), h("p", {}, tr`Se borrará ${what} (${size(sums(some ?? list))}). No se puede deshacer.`), some ? tr("Borrar para siempre") : tr("Vaciar papelera")))
      end("bin_erase", { ids: some?.map((t) => t.id) ?? null, until }, (r) => tr`${plural(r.done, tr("elemento borrado"), tr("elementos borrados"))}: ${size(r.bytes)} libres`);
  };
  const back = h("button", { className: "boton principal", onclick: () => restore(picked()) }, tr("Restaurar"));
  const gone = h("button", { className: "boton", onclick: () => erase(picked()) }, tr("Borrar para siempre"));
  function draw() {
    const now = visible();
    rows.replaceChildren(...now.slice(0, LIMIT).map((t) => h("label", { className: "borrado", title: t.from, oncontextmenu: (e) => menu(e, [[tr("Restaurar"), "deshacer", () => restore([t])], [tr("Borrar para siempre"), "papelera", () => erase([t])]]) },
      h("input", { type: "checkbox", checked: chosen.has(t.id), onchange: (e) => { e.target.checked ? chosen.add(t.id) : chosen.delete(t.id); update(); } }),
      t.dir ? folderIcon() : fileIcon(t.from), h("span", { className: "nombre" }, t.name), h("span", { className: "tenue nombre de" }, parentOf(t.from) ?? ""), h("span", { className: "tenue" }, ago(t.deleted_ms)), h("span", { className: "n" }, size(t.size)))),
      ...(now.length > LIMIT ? [h("p", { className: "tenue" }, tr`Y ${num(now.length - LIMIT)} más: usa el filtro para llegar a ellos`)] : []), ...(list.length && !now.length ? [h("p", { className: "vacio" }, tr("Nada coincide."))] : []));
    update();
  }
  function update() {
    const some = picked(), now = visible(), on = now.filter((t) => chosen.has(t.id)).length;
    all.checked = on > 0 && on === now.length;
    all.indeterminate = on > 0 && on < now.length;
    count.textContent = some.length ? `${plural(some.length, tr("seleccionado"), tr("seleccionados"))}, ${size(sums(some))}` : tr("Marca lo que quieras restaurar o borrar");
    back.disabled = gone.disabled = !some.length;
  }
  show(tab, tr("Papelera"), "papelera",
    h("div", { className: "cabeza" }, h("div", { className: "fila" }, h("h1", {}, tr("Papelera")), h("span", { className: "hueco" }), list.length > 0 && h("button", { className: "boton", onclick: () => erase(null) }, tr("Vaciar papelera"))),
      h("p", { className: "tenue" }, list.length ? tr`${plural(list.length, tr("elemento"), tr("elementos"))}, ${size(sums(list))}. Es la misma papelera de Windows.` : tr("Es la misma papelera de Windows."))),
    list.length > 0 && h("div", { className: "borrado titulos" }, all, h("span"), h("span", {}, tr("Nombre")), h("span", { className: "de" }, tr("Estaba en")), h("span", {}, tr("Borrado")), h("span", { className: "n" }, tr("Tamaño"))),
    h("div", { className: "cuerpo" }, list.length ? rows : h("p", { className: "vacio" }, tr("La papelera está vacía."))),
    list.length > 0 && h("div", { className: "mando" }, count, h("div", { className: "fila" }, gone, back)));
  Object.assign(tab, { filter: list.length ? filter : null, update: again });
  if (top(tab) === top(active)) chrome();
  draw();
}

// ── Puntos de restauración ───────────────────────────────
/** Copias de discos hechas antes de formatearlos. Lo ordenado en una carpeta se deshace en sus reglas. */
function points(tab, copies) {
  const named = (c) => `${c.drive.label || tr("Disco local")} (${c.drive.letter}:)`;
  const again = () => tab.loc?.type === "points" && go(tab, tab.loc, "stay");
  const back = async (c) => {
    let volumes;
    try { volumes = (await invoke("format_drives")).filter((x) => x.drive.filesystem && [2, 3].includes(x.drive.kind) && !x.drive.read_only); } catch (e) { return toast(e); }
    const to = h("select", { id: "f-destino" }, volumes.map((x) => h("option", { value: x.drive.letter, selected: x.drive.letter === c.drive.letter }, `${x.drive.label || tr("Disco local")} (${x.drive.letter}:)`)));
    if (!(await ask(tr`Devolver lo de ${named(c)}`, [h("p", {}, tr`${files(c.files)} (${size(c.bytes)}) se copiarán al disco que elijas. Lo que ya haya no se toca, y la copia se queda donde está.`), h("div", { className: "lote" }, h("label", { htmlFor: to.id }, tr("Devolver a")), to)], tr("Devolver")))) return;
    try {
      const r = await busy(tr("Devolviendo el disco"), true, "rescue_back", { dir: c.dir, to: to.value });
      toast(r.failed.length ? tr`${files(r.failed.length)} no han podido volver` : tr`Todo está de vuelta en ${`${to.value}:`}`);
      if (r.failed.length) await ask(tr("No han podido volver"), h("ul", {}, r.failed.slice(0, 200).map((f) => h("li", { className: "ruta" }, tr`${f.path}: ${f.why}`))), tr("Entendido"), tr("Cerrar"));
    } catch (e) { toast(e); }
  };
  const drop = async (c) => {
    if (!(await ask(tr("Borrar la copia del disco"), h("p", {}, tr`La copia de ${named(c)} (${size(c.bytes)}) irá a la papelera de Windows. Sin ella, lo que había en el disco no se puede recuperar.`), tr("Borrar copia")))) return;
    try { await busy(tr("Enviando a la papelera"), false, "rescue_drop", { dir: c.dir }); toast(tr("Copia enviada a la papelera")); } catch (e) { toast(e); }
    again();
  };
  const items = copies.map((c) => h("article", { className: "punto" },
    h("time", {}, day.format(c.created_ms), h("span", {}, hour.format(c.created_ms))),
    h("div", {}, h("p", { className: "ruta" }, named(c), h("span", { className: "tenue" }, c.drive.model ? ` ${c.drive.model}` : "")), h("p", { className: "ruta tenue" }, c.dir), h("p", { className: "tenue" }, tr`${files(c.files)}, ${size(c.bytes)}.`),
      h("p", { className: c.done ? "" : "ojo" }, c.done ? tr("Entera y comprobada") : tr("A medias: no sirve para recuperar el disco"))),
    h("div", { className: "acciones" }, c.done && h("button", { className: "boton principal", onclick: () => back(c) }, tr("Devolver")), h("button", { className: "boton", onclick: () => newTab(dir(c.dir)) }, tr("Abrir copia")), h("button", { className: "boton", onclick: () => drop(c) }, tr("Borrar copia")))));
  show(tab, tr("Puntos de restauración"), "reloj",
    h("div", { className: "cabeza" }, h("h1", {}, tr("Puntos de restauración")), h("p", { className: "tenue" }, tr("Aquí se mostrarán las copias previas al formateo de un disco."))),
    h("div", { className: "cuerpo" }, items));
  tab.shows = () => document.querySelector("dialog[open]") || go(tab, POINTS, "stay");
}

async function restore(tab, id) {
  let chain;
  try { chain = await invoke("restore_chain", { id }); } catch (e) { return toast(e); }
  if (!chain.length) return toast(tr("Esta limpieza ya está deshecha."));
  const total = chain.reduce((t, c) => t + c.moved + c.quarantined, 0);
  const own = chain.at(-1);
  const body = [own.auto ? h("p", {}, tr`${files(total)} ${total === 1 ? "volverá" : "volverán"} a ${label(own.root)} y no se ${total === 1 ? "moverá" : "moverán"} solo${total === 1 ? "" : "s"} otra vez.`) : h("p", {}, tr`${files(total)} volverán a donde estaban antes del ${day.format(own.created_ms)} a las ${hour.format(own.created_ms)}.`)];
  if (chain.length > 1) body.push(h("p", {}, tr("Para llegar ahí también se deshacen las limpiezas posteriores de la misma carpeta:")),
    h("ul", {}, chain.slice(0, -1).map((c) => h("li", {}, `${short.format(c.created_ms)}, ${c.root}`))));
  if (!(await ask(tr`Volver atrás en ${label(own.root)}`, body, tr("Volver atrás")))) return;
  let r;
  try { r = await busy(tr("Devolviendo archivos a su sitio"), false, "restore", { id }); } catch (e) { return toast(e); }
  show(tab, tr("De vuelta"), "reloj",
    h("div", { className: "cabeza" }, h("h1", {}, tr`${files(r.restored)} de vuelta`),
      h("p", {}, r.failed.length ? tr("Algunos no han podido volver. Corrige lo que se indica y repítelo desde las Reglas de la carpeta.") : tr("Todo está como antes de la limpieza."),
        r.from_backup ? tr` ${files(r.from_backup)} ${r.from_backup === 1 ? "se ha" : "se han"} recuperado de la copia de seguridad.` : ""),
      h("div", { className: "fila" }, h("button", { className: "boton principal", onclick: () => go(tab, dir(own.root)) }, tr`Ver ${label(own.root)}`), h("button", { className: "boton", onclick: () => go(tab, rulesOf(own.root)) }, tr("Ver sus reglas")))),
    h("div", { className: "cuerpo" }, problems(tr("No han podido volver"), r.failed), problems(tr("Han vuelto con otro nombre o necesitan revisión"), r.renamed)));
}

// ── Reglas ───────────────────────────────────────────────
// Cada carpeta tiene las suyas. El borrador es común a todas las pestañas y no se pierde al salir.
const OTHERS = tr("Cualquier otra carpeta");
const rulesOf = (path) => ({ type: "rules", path });
const sameDir = (a, b) => a.replace(/\\+$/, "").toLowerCase() === b.replace(/\\+$/, "").toLowerCase();
let draft = null;
const dirty = () => draft && JSON.stringify(draft.book) !== draft.saved;

async function loadRules() {
  if (dirty()) return;
  try {
    const book = await invoke("get_rules");
    draft = { book, saved: JSON.stringify(book) };
  } catch (e) {
    toast(e);
    draft = { book: { version: 2, folders: [], others: await invoke("default_rules") }, saved: "" };
  }
}

/** Filas para volver atrás: toda la carpeta de una vez, y lo que ReFile guarda de ella. */
function pastRows(tab, name, p, again) {
  const act = (run) => async () => { try { await run(); } catch (e) { toast(e); } again(); };
  const back = async () => {
    const all = tr`Todo lo ordenado desde el ${day.format(p.since_ms)} (${files(p.files)})`, once = tr`Solo la última vez, ${short.format(p.last_ms)} (${files(p.last_files)})`;
    const how = h("select", { id: "hasta-donde", "aria-label": tr("Hasta dónde volver") }, h("option", { value: "" }, all), p.last_files < p.files && h("option", { value: "1" }, once));
    if (!(await ask(tr`Dejar ${name} como estaba`, [h("p", {}, tr("Cada archivo vuelve al sitio y al nombre que tenía. Lo que hayas creado o cambiado después no se toca, y ReFile no volverá a mover solo lo que devuelva.")), how], tr("Devolver")))) return;
    const r = await busy(tr("Devolviendo archivos a su sitio"), false, "undo_folder", { root: p.root, last: !!how.value });
    returned();
    toast(tr`${files(r.restored)} de vuelta en ${name}`);
    const bad = [...r.failed, ...r.renamed];
    if (bad.length) await ask(r.failed.length ? tr("Algunos no han podido volver") : tr("Han vuelto con otro nombre o necesitan revisión"), h("ul", {}, bad.slice(0, 200).map((f) => h("li", { className: "ruta" }, tr`${f.path}: ${f.why}`))), tr("Entendido"), tr("Cerrar"));
  };
  const empty = async () => {
    if (await ask(tr("Vaciar la cuarentena"), [h("p", {}, tr`${files(p.quarantine_files)} (${size(p.quarantine_size)}) irán a la papelera de Windows. El espacio se libera cuando la vacíes.`), h("p", {}, tr("Si después vuelves atrás, esos archivos tendrás que recuperarlos antes de la papelera. El resto volverá igual."))], tr("Vaciar cuarentena"))) {
      await busy(tr("Enviando a la papelera"), false, "discard", { ids: p.with_quarantine, what: "quarantine" });
      toast(tr("Cuarentena vaciada: los archivos están en la papelera"));
    }
  };
  const drop = async () => {
    if (await ask(tr("Borrar la copia de seguridad"), [h("p", {}, tr`La copia (${size(p.backup_size)}) irá a la papelera de Windows. El espacio se libera cuando la vacíes.`), h("p", {}, tr("Tus archivos no se tocan. Podrás volver atrás igualmente, salvo que se estropee el disco o borres alguno."))], tr("Borrar copia"))) {
      await busy(tr("Enviando a la papelera"), false, "discard", { ids: p.with_backup, what: "backup" });
      toast(tr("Copia enviada a la papelera"));
    }
  };
  return [
    p.files > 0 && line(tr("Dejarla como estaba"), tr`ReFile ha colocado ${files(p.files)} desde el ${day.format(p.since_ms)}.${p.stuck ? tr` ${num(p.stuck)} no se han podido devolver: los moviste o borraste después.` : ""}`, h("button", { className: "boton", onclick: act(back) }, tr("Volver atrás"))),
    p.quarantine_files > 0 && line(tr("En cuarentena"), tr`${files(p.quarantine_files)}, ${size(p.quarantine_size)}`, h("button", { className: "boton", onclick: () => newTab(dir(p.quarantine)) }, tr("Abrir cuarentena")), h("button", { className: "boton", onclick: act(empty) }, tr("Vaciar cuarentena"))),
    p.backup_size > 0 && line(tr("Copia de seguridad"), tr`Ocupa ${size(p.backup_size)} en otro disco.`, h("button", { className: "boton", onclick: act(drop) }, tr("Borrar copia"))),
  ].filter(Boolean);
}

async function rules(tab, _data, openAt = -1) {
  const { book } = draft;
  // Sin carpeta elegida se entra por la primera.
  if (tab.loc.path === undefined) tab.loc = rulesOf(book.folders[0]?.path ?? null);
  const { path } = tab.loc;
  const own = path != null && book.folders.find((f) => sameDir(f.path, path));
  const name = path == null ? OTHERS : label(path);
  const list = own ? own.rules : path == null ? book.others : null;
  const redraw = (i = -1) => { const y = tab.node.querySelector(".cuerpo")?.scrollTop ?? 0; rules(tab, null, i).then(() => { const c = tab.node.querySelector(".cuerpo"); if (c) c.scrollTop = y; }); };
  const choose = (p) => go(tab, rulesOf(p), "stay");
  const create = async (p) => { if (!book.folders.some((f) => sameDir(f.path, p))) book.folders.push({ path: p, auto: false, rules: await invoke("default_rules") }); choose(p); };
  const add = async () => {
    try {
      const r = await invoke("pick_folder");
      if (r) r[1] ? toast(tr`${label(r[0])} no se puede ordenar. ${r[1]}.`) : create(r[0]);
    } catch (e) { toast(e); }
  };
  // Lo ordenado en esta carpeta, junto: se pide aparte para que las reglas salgan al momento.
  const past = h("div", { className: "tarjeta", hidden: true }), others = h("span", { className: "elegir mas-carpetas" });
  invoke("folder_pasts").then((all) => {
    for (const p of all) if (!book.folders.some((f) => sameDir(f.path, p.root)) && !(path != null && sameDir(path, p.root))) others.append(chip(p.root, label(p.root), folderIcon()));
    const mine = path != null && all.find((p) => sameDir(p.root, path));
    if (mine) { past.replaceChildren(...pastRows(tab, name, mine, () => redraw(openAt))); past.hidden = false; }
  }, toast);
  const chip = (p, label, image) => h("button", { className: "ficha-carpeta", "aria-pressed": String(p == null ? path == null : path != null && sameDir(p, path)), title: p ?? tr("Carpetas sin reglas propias"), onclick: () => choose(p) }, image, label, book.folders.some((f) => f.auto && p != null && sameDir(f.path, p)) && h("span", { className: "tenue" }, tr("auto")));
  const picker = h("div", { className: "herramientas elegir" }, h("span", { className: "tenue" }, tr("Reglas de:")),
    book.folders.map((f) => chip(f.path, label(f.path), folderIcon())), path != null && !own && chip(path, name, folderIcon()), others,
    chip(null, OTHERS, glyph("cuadricula")), tool("mas", tr("Añadir carpeta"), add));

  if (!list) {
    return show(tab, tr("Reglas"), "reglas", picker, h("div", { className: "cabeza" }, h("h1", {}, tr`Reglas de ${name}`),
      h("p", {}, tr`${name} no tiene reglas propias. Mientras tanto, al ordenarla se usan las de «${OTHERS}».`),
      h("div", { className: "fila" }, h("button", { className: "boton principal", onclick: () => create(path) }, tr`Crear reglas para ${name}`), h("button", { className: "boton", onclick: () => choose(null) }, tr`Ver las de «${OTHERS}»`)), past));
  }

  const words = (s) => s.split(/[,;]+/).map((x) => x.trim()).filter(Boolean);
  const target = (a) => ({ move: () => a.folder.split(/[\\/]+/).filter(Boolean).join(" › "), quarantine: () => tr("A la cuarentena"), keep: () => tr("Se quedan donde están") })[a.type]();
  const conditions = (r) => [r.extensions.length && r.extensions.join(", "), r.name_contains.length && tr`nombre con ${r.name_contains.join(tr(" o "))}`,
    r.min_age_days != null && tr`más de ${plural(r.min_age_days, tr("día"), tr("días"))}`, r.min_size_mb != null && tr`más de ${num(r.min_size_mb)} MB`].filter(Boolean).join("; ") || tr("sin condiciones");

  const item = (r, i) => {
    const move = (d) => () => { [list[i], list[i + d]] = [list[i + d], list[i]]; redraw(); };
    const field = (label, input, hint) => [h("label", { htmlFor: `${label}${i}` }, label), Object.assign(input, { id: `${label}${i}` }), hint && h("small", {}, hint)];
    const text = (value, set) => h("input", { type: "text", value, oninput: (e) => set(e.target.value) });
    const number = (key) => h("input", { type: "number", min: 0, className: "corto", value: r[key] ?? "", oninput: (e) => (r[key] = e.target.value === "" ? null : Math.max(0, Math.trunc(+e.target.value))) });
    const form = i === openAt && h("div", { className: "ficha" },
      field(tr("Nombre"), text(r.name, (v) => (r.name = v))),
      field(tr("Extensiones"), text(r.extensions.join(", "), (v) => (r.extensions = words(v))), tr("Separadas por comas, por ejemplo: jpg, png")),
      field(tr("El nombre contiene"), text(r.name_contains.join(", "), (v) => (r.name_contains = words(v))), tr("Basta con que aparezca una. Vacío: cualquier nombre")),
      field(tr("Días sin cambios"), number("min_age_days")), field(tr("Tamaño mínimo (MB)"), number("min_size_mb")),
      field(tr("Qué hacer"), h("select", { onchange: (e) => { r.action = e.target.value === "move" ? { type: "move", folder: r.name } : { type: e.target.value }; redraw(i); } },
        [["move", tr("Mover a una carpeta")], ["quarantine", tr("Mandar a la cuarentena")], ["keep", tr("Dejar donde está")]].map(([v, t]) => h("option", { value: v, selected: v === r.action.type }, t)))),
      r.action.type === "move" && field(tr("Carpeta"), text(r.action.folder, (v) => (r.action.folder = v)), (path == null ? tr("Dentro de la carpeta que ordenas") : tr`Dentro de ${name}`) + tr(". Puedes usar {año}, {mes} y {ext}")));
    return h("div", { className: `regla${r.enabled ? "" : " apagada"}` }, h("div", { className: "linea" },
      h("input", { type: "checkbox", checked: r.enabled, "aria-label": tr`Usar la regla ${r.name}`, onchange: (e) => { r.enabled = e.target.checked; redraw(openAt); } }),
      h("button", { className: "txt", "aria-expanded": String(i === openAt), onclick: () => redraw(i === openAt ? -1 : i) }, h("span", {}, r.name), h("span", { className: "tenue", title: conditions(r) }, conditions(r)),
        h("span", { className: "destino", title: target(r.action) }, r.action.type === "move" && folderIcon(), target(r.action))),
      h("div", { className: "orden" }, icon("subir", tr("Subir"), move(-1), !i), icon("bajar", tr("Bajar"), move(1), i === list.length - 1),
        icon("quitar", tr("Quitar"), () => { list.splice(i, 1); redraw(); }))), form);
  };

  // Un caso real con las reglas que hay ahora mismo: se entiende mejor que cualquier explicación.
  const today = new Date();
  const usable = list.filter((r) => r.enabled && r.action.type === "move" && r.min_age_days == null && r.min_size_mb == null && r.extensions.length);
  const pick = usable.find((r) => r.extensions.includes("pdf")) ?? usable[0];
  const place = path == null ? tr("La carpeta") : name;
  const example = () => {
    const ext = pick.extensions.includes("pdf") ? "pdf" : pick.extensions[0];
    const file = `${pick.name_contains[0] ?? (ext === "pdf" ? tr("factura") : tr("ejemplo"))}.${ext}`;
    const folder = pick.action.folder.replace(/\{(año|year)\}/g, today.getFullYear()).replace(/\{(mes|month)\}/g, String(today.getMonth() + 1).padStart(2, "0")).replaceAll("{ext}", ext.toUpperCase());
    const route = (...parts) => h("span", { className: "camino" }, folderIcon(), h("b", {}, [place, ...parts].join(" › ")));
    return h("div", { className: "ejemplo" }, h("span", { className: "tenue" }, tr("Por ejemplo:")), route(file), h("span", { className: "tenue" }, tr("pasa a")), route(...folder.split(/[\\/]+/).filter(Boolean), file));
  };
  const on = list.filter((r) => r.enabled).length;
  const all = h("input", { type: "checkbox", checked: on > 0 && on === list.length, title: tr("Encender o apagar todas"), "aria-label": tr("Encender o apagar todas las reglas"),
    onchange: (e) => { for (const r of list) r.enabled = e.target.checked; redraw(openAt); } });
  all.indeterminate = on > 0 && on < list.length;
  const factory = async () => { list.splice(0, list.length, ...(await invoke("default_rules"))); redraw(); };
  const pending = h("p", { className: "tenue" });
  const check = () => { pending.textContent = dirty() ? tr("Hay cambios sin guardar: hasta que los guardes, ReFile usa las reglas de antes.") : ""; };
  /** `true` si se guardó. */
  const save = async () => {
    try { const book = await invoke("save_rules", { rules: draft.book }); draft = { book, saved: JSON.stringify(book) }; } catch (e) { toast(e); return false; }
    toast(tr("Reglas guardadas"));
    await rules(tab);
    return true;
  };
  const remove = async () => {
    if (!(await ask(tr`Quitar las reglas de ${name}`, h("p", {}, tr`Al ordenar ${name} se usarán las de «${OTHERS}». La carpeta y sus archivos no se tocan.`), tr("Quitar reglas")))) return;
    book.folders.splice(book.folders.indexOf(own), 1);
    choose(book.folders[0]?.path ?? null);
  };
  const saveAndAsk = async () => {
    if (!(await save()) || path == null || !on) return;
    if (await ask(tr("Reglas guardadas"), h("p", {}, tr`Guardar no mueve nada. ¿Quieres ordenar ahora lo que ya hay en ${name}? Verás la propuesta antes.`), tr`Ordenar ${name}`, tr("Ahora no"))) tidy();
  };
  // El interruptor actúa en el momento: no hay que acordarse de guardar.
  const setAuto = async (e) => {
    own.auto = e.target.checked;
    if (!(await save())) { own.auto = !own.auto; return redraw(); }
    toast(own.auto ? tr`Lo nuevo que llegue a ${name} se colocará solo` : tr`${name} ya no se ordena sola`);
  };
  const autoBox = own && h("div", { className: "solo" },
    h("label", { className: "marca" }, h("input", { type: "checkbox", className: "interruptor", role: "switch", checked: own.auto, onchange: setAuto }), h("b", {}, tr("Auto ordenado"))),
    h("p", { className: "tenue" }, own.auto
      ? tr("Activado. Lo que descargas se coloca al segundo de terminar; lo que otro programa sigue escribiendo espera un poco más. ReFile tiene que estar en marcha, aunque sea sin ventana: en Ajustes eliges si se inicia con Windows.")
      : tr`Apagado: solo se ordena cuando tú lo pides. Si lo enciendes, lo nuevo que llegue se colocará sin preguntar. Lo que ya hay no se toca, y todo se puede devolver.`),
    own.auto && h("div", { className: "fila" }, h("button", { className: "boton", onclick: () => go(tab, settingsOf("general")) }, tr("Ir a Ajustes"))));
  const tidy = async () => { if ((!dirty() || (await save())) && (await go(tab, dir(path)))) analyze(tab, path); };

  show(tab, tr("Reglas"), "reglas", picker,
    h("div", { className: "cabeza" },
      h("div", { className: "fila" }, h("h1", {}, path == null ? OTHERS : tr`Reglas de ${name}`), h("span", { className: "hueco" }),
        path != null && [h("button", { className: "boton", onclick: remove }, tr("Quitar sus reglas")), h("button", { className: "boton", onclick: tidy }, dirty() ? tr`Guardar y ordenar ${name}` : tr`Ordenar ${name}`)]),
      h("p", {}, path == null ? tr("Se usan al ordenar una carpeta que no tenga reglas propias.") : tr`Solo se usan al ordenar ${name}. Las demás carpetas no se tocan.`),
      path != null && h("p", { className: "tenue ruta" }, path),
      autoBox,
      past,
      pick && example(),
      !on && h("div", { className: "aviso fila" }, h("span", {}, list.length ? tr("Estas reglas están todas apagadas: ReFile no clasificará ningún archivo.") : tr("No hay ninguna regla: ReFile no clasificará ningún archivo.")), h("button", { className: "boton", onclick: factory }, tr("Volver a las de fábrica")))),
    h("div", { className: "cuerpo", oninput: check },
      h("div", { className: "regla titulos" }, h("div", { className: "linea" }, all, h("div", { className: "txt" }, h("span", {}, tr("Regla")), h("span", {}, tr("Qué archivos")), h("span", {}, path == null ? tr("Adónde van, dentro de la carpeta") : tr`Adónde van, dentro de ${name}`)), h("div", { className: "orden" }))),
      list.map(item),
      h("p", { className: "nota tenue" }, tr("Si un archivo encaja en varias, manda la de más arriba. Si no encaja en ninguna, se queda donde está."))),
    h("div", { className: "mando" },
      h("div", {}, h("div", { className: "fila" },
        h("button", { className: "boton", onclick: () => { list.unshift({ name: tr("Regla nueva"), enabled: true, extensions: [], name_contains: [], min_age_days: null, min_size_mb: null, action: { type: "move", folder: tr("Carpeta nueva") } }); rules(tab, null, 0); } }, tr("Añadir regla")),
        h("button", { className: "boton", onclick: factory }, tr("Volver a las de fábrica"))), pending),
      h("button", { className: "boton principal", onclick: saveAndAsk }, tr("Guardar reglas"))));
  check();
}

// ── Ajustes ──────────────────────────────────────────────
// Secciones arriba y, debajo, tarjetas con una fila por ajuste.
const SECTIONS = [
  { id: "general", icon: "ajustes", name: tr("General"), text: tr("Cómo se abre ReFile y qué hace al cerrar la ventana."), draw: generalSettings },
  { id: "look", icon: "tema", name: tr("Apariencia"), text: tr("Los colores, la transparencia y el idioma de ReFile."), draw: lookSettings },
  { id: "auto", icon: "ordenar", name: tr("Auto ordenado"), text: tr("Qué carpetas colocan solas lo que les va llegando."), draw: autoSettings },
  { id: "updates", icon: "descargas", name: tr("Actualizaciones"), text: tr("Versiones nuevas, desde las releases de GitHub."), draw: updateSettings },
  { id: "keys", icon: "teclado", name: tr("Atajos de teclado"), text: tr("Todo lo que se puede hacer sin ratón."), draw: keySettings },
  { id: "about", icon: "info", name: tr("Acerca de"), text: tr("Versión, autoría y licencia."), draw: aboutSettings },
];
const sectionOf = (loc) => SECTIONS.find((s) => s.id === loc.page) ?? SECTIONS[0];
const openPage = (name) => () => invoke("open_page", { page: name }).catch(toast);

async function settings(tab, now) {
  await loadRules();
  const here = sectionOf(tab.loc);
  // Se rehace entera al cambiar algo: el foco y el desplazamiento vuelven a donde estaban.
  const old = tab.node.querySelector(".ajustes");
  const key = tab.node.contains(document.activeElement) && document.activeElement.dataset.key;
  const y = old?.dataset.page === here.id ? old.scrollTop : 0;
  const body = h("div", { className: "cuerpo ajustes", "data-page": here.id });
  const reload = () => tab.loc.type === "settings" && go(tab, tab.loc, "stay");
  body.append(h("header", {}, h("h1", {}, here.name), h("p", { className: "tenue" }, here.text)), ...here.draw(tab, now, reload).filter(Boolean));
  show(tab, tr("Ajustes"), "ajustes", h("div", { className: "con-indice" },
    h("nav", { className: "indice", "aria-label": tr("Secciones de Ajustes") }, SECTIONS.map((s) => h("button", {
      "data-key": `i-${s.id}`, "aria-current": String(s === here), className: s.id === "updates" && news.phase === "ready" ? "novedad" : "", ...link(settingsOf(s.id)),
      onclick: (e) => (e.ctrlKey ? newTab(settingsOf(s.id)) : go(tab, settingsOf(s.id))) }, glyph(s.icon), h("span", {}, s.name)))), body));
  body.scrollTop = y;
  if (here.id === "updates") tab.news = reload;
  if (key) tab.node.querySelector(`[data-key="${CSS.escape(key)}"]`)?.focus({ preventScroll: true });
}

const card = (title, ...rows) => h("section", { className: "bloque" }, title && h("h2", {}, title), h("div", { className: "tarjeta" }, rows));
/** Una fila: de qué va a la izquierda y su control a la derecha. */
const line = (title, text, ...controls) => h("div", { className: "ajuste" }, h("div", { className: "que" }, h("b", {}, title), text && h("p", { className: "tenue" }, text)), controls);
/** Fila con interruptor: vale pulsar en cualquier parte del texto. */
const toggle = (key, title, text, checked, onchange, disabled = false) => h("label", { className: "ajuste" }, h("div", { className: "que" }, h("b", {}, title), h("p", { className: "tenue" }, text)),
  h("input", { type: "checkbox", className: "interruptor", role: "switch", "data-key": key, checked, onchange, disabled }));
/** Guarda un interruptor al momento y vuelve a leer cómo ha quedado. */
const saver = (reload) => (command, on, off) => async (e) => {
  const want = e.target.checked;
  try { await invoke(command, { on: want }); toast(want ? on : off); } catch (x) { toast(x); }
  reload();
};

const toInstalled = () => invoke("open_installed").catch(toast);

function generalSettings(tab, now, reload) {
  const set = saver(reload);
  const f = now.folders;
  return [
    card(tr("Al arrancar"),
      (!f.portable || now.autostart) && toggle("autostart", tr("Iniciar con Windows"), tr("Arranca sin ventana, junto al reloj, para seguir ordenando tus carpetas."), now.autostart, set("set_autostart", tr("ReFile se iniciará con Windows"), tr("ReFile ya no se iniciará con Windows"))),
      now.autostart && now.blocked && h("div", { className: "aviso fila" }, h("span", {}, tr("Windows lo tiene desactivado en sus aplicaciones de inicio, así que no arrancará.")), h("button", { className: "boton", onclick: openPage("inicio") }, tr("Activarlo en Windows"))),
      toggle("remember", tr("Abrir con las pestañas de la última vez"), tr("Al abrir la ventana vuelven las carpetas que tenías abiertas."), now.remember, set("set_remember", tr("Se recordarán las pestañas"), tr("Ya no se recordarán las pestañas")))),
    card(tr("Al cerrar la ventana"),
      toggle("stay", tr("Seguir junto al reloj"), now.stay ? tr("Para cerrarlo del todo, clic derecho en su icono y «Salir».") : tr("Se cierra del todo, y las carpetas dejan de ordenarse solas hasta que lo abras."), now.stay, set("set_stay", tr("Al cerrar la ventana, ReFile seguirá junto al reloj"), tr("Al cerrar la ventana, ReFile se cerrará del todo"))),
      now.stay && line(tr("Tener el icono siempre a la vista"), tr("Windows esconde los iconos nuevos tras la flecha del reloj."), h("button", { className: "boton", onclick: openPage("iconos") }, tr("Elegir iconos")))),
    // Un programa suelto se puede mover o borrar: lo que depende de dónde está no se ofrece en el portable. Solo
    // sale si ya estaba encendido, para poder apagarlo.
    f.portable && card(tr("ReFile portable"), line(tr("Este es el portable, no el instalado"), f.installed
      ? tr`Está abierto desde ${f.portable}. Tienes otro instalado en este PC, que además puede iniciarse con Windows y abrir sus carpetas.`
      : tr`Está abierto desde ${f.portable}. Para iniciarse con Windows o abrir sus carpetas hay que instalarlo.`,
    f.installed ? h("button", { className: "boton principal", "data-key": "instalado", onclick: toInstalled }, tr("Pasar al instalado")) : h("button", { className: "boton", "data-key": "instalador", onclick: openPage("versiones") }, tr("Ver el instalador")))),
    (!f.portable || f.open || f.menu) && card(tr("En lugar del Explorador"),
      (!f.portable || f.open) && toggle("folders", tr("Abrir las carpetas y Win+E con ReFile"), f.other && !f.open ? tr`Ahora las abre ${f.other}. Para usar ReFile, quítaselo antes en sus ajustes.` : tr("También la papelera y «Este equipo» del escritorio. El Explorador sigue en tu PC: al apagarlo aquí o desinstalar ReFile, todo vuelve a él. Si ReFile se queda junto al reloj, guarda una ventana preparada para abrir al momento, que ocupa unos 70 MB."),
      f.open, set("set_folders", tr("Windows abrirá las carpetas con ReFile"), tr("Las carpetas vuelven al Explorador de Windows")), !f.open && !!f.other),
      (!f.portable || f.menu) && toggle("menu", tr("«Abrir con ReFile» en el clic derecho"), tr("Sale al pulsar «Mostrar más opciones», o con Mayús y clic derecho. En el primer menú, Windows 11 solo admite programas con certificado."), f.menu, set("set_folder_menu", tr("Añadido al clic derecho del Explorador"), tr("Quitado del clic derecho del Explorador")))),
  ];
}

/** Cuánto tapa el color de la ventana lo que Windows enseña detrás. */
/** `seen`: si Windows tiene encendidos sus efectos; sin ellos no hay nada que dejar ver. */
const paintGlass = (v, seen = true) => document.documentElement.style.setProperty("--cristal", seen ? v / 100 : 0);

function lookSettings(_tab, now, reload) {
  const said_ = h("output", { className: "cuanto", htmlFor: "cristal" }), tell = (v) => { said_.textContent = +v ? tr`${num(+v)} %` : tr("Ninguna"); };
  let saved = now.glass;
  const keep = async (v) => { try { await invoke("set_glass", { glass: v }); saved = v; } catch (x) { toast(x); } };
  const glass = h("input", { type: "range", id: "cristal", min: 0, max: 100, step: 5, value: now.glass, disabled: !now.see_through, "aria-label": tr("Transparencia"), "data-key": "cristal",
    oninput: () => { const v = +glass.value; paintGlass(v); tell(v); if (v && !saved) keep(v); }, onchange: () => keep(+glass.value) });
  tell(now.glass);
  const pick = (theme) => async () => { try { await invoke("set_theme", { theme }); } catch (x) { toast(x); } reload(); };
  return [h("section", { className: "bloque" }, h("h2", { id: "tema" }, tr("Tema")),
    h("div", { className: "temas", role: "radiogroup", "aria-labelledby": "tema" }, [["system", tr("El de Windows"), tr("Cambia cuando cambia Windows")], ["light", tr("Claro"), tr("Siempre claro")], ["dark", tr("Oscuro"), tr("Siempre oscuro")]].map(([id, name, text]) =>
      h("label", { className: "tema" }, h("span", { className: `mini-tema de-${id}`, "aria-hidden": "true" }, h("i"), h("i"), h("i")),
        h("span", { className: "que" }, h("input", { type: "radio", name: "tema", value: id, checked: now.theme === id, "data-key": `t-${id}`, onchange: pick(id) }), h("b", {}, name)), h("small", { className: "tenue" }, text))))),
    card(tr("Ventana"), line(tr("Transparencia"), tr("Cuánto se ve lo que hay detrás de la ventana."), glass, said_),
      !now.see_through && h("div", { className: "aviso fila" }, h("span", {}, tr("Ahora mismo Windows no muestra transparencias: están apagadas, el equipo ahorra batería o la gráfica no puede.")), h("button", { className: "boton", onclick: openPage("colores") }, tr("Verlo en Windows")))),
    card(tr("Idioma"), line(tr("Idioma de ReFile"), tr("Con el de Windows, castellano si tu Windows está en castellano, e inglés en los demás casos."),
      h("select", { "aria-label": tr("Idioma"), "data-key": "idioma", onchange: async (e) => { try { await invoke("set_language", { language: e.target.value }); location.reload(); } catch (x) { toast(x); } } },
        [["system", tr("El de Windows")], ["es", null], ["en", null]].map(([id, name]) => h("option", { value: id, selected: now.language === id }, name ?? { es: "Castellano", en: "English" }[id])))))];
}

function autoSettings(tab, now, reload) {
  const { folders } = draft.book;
  // Se guarda sobre lo último guardado: lo que haya a medias en Reglas sigue a medias.
  const change = (path) => async (e) => {
    const auto = e.target.checked;
    try {
      const book = JSON.parse(draft.saved);
      const own = book.folders.find((f) => sameDir(f.path, path));
      if (!own) throw tr("Guarda antes las reglas de esa carpeta");
      own.auto = auto;
      draft.saved = JSON.stringify(await invoke("save_rules", { rules: book }));
      draft.book.folders.find((f) => sameDir(f.path, path)).auto = auto;
      toast(auto ? tr`Lo nuevo que llegue a ${label(path)} se colocará solo` : tr`${label(path)} ya no se ordena sola`);
    } catch (x) { toast(String(x)); }
    reload();
  };
  return [
    card(tr("Carpetas con reglas propias"),
      folders.map((f) => h("div", { className: "ajuste" }, folderIcon(), h("div", { className: "que" }, h("b", {}, label(f.path)), h("p", { className: "tenue ruta" }, f.path)),
        h("button", { className: "boton", "data-key": `r-${f.path}`, onclick: () => go(tab, rulesOf(f.path)) }, tr("Ver reglas")),
        h("input", { type: "checkbox", className: "interruptor", role: "switch", "aria-label": tr`Auto ordenado de ${label(f.path)}`, "data-key": `a-${f.path}`, checked: f.auto, disabled: !draft.saved, onchange: change(f.path) }))),
      !folders.length && line(tr("Ninguna carpeta tiene reglas propias"), tr("Créalas y después podrás activarla aquí.")),
      line(tr("Otra carpeta"), tr("Añádela en Reglas y dale las suyas."), h("button", { className: "boton", "data-key": "reglas", onclick: () => go(tab, RULES) }, tr("Ir a Reglas")))),
    card(tr("Avisos"), toggle("notify", tr("Avisar con una notificación"), tr("Cuando se coloca algo y no estás mirando ReFile. Desde el aviso puedes deshacerlo."), now.notify, saver(reload)("set_notify", tr("Te avisará cuando coloque algo"), tr("Ya no avisará")))),
    h("p", { className: "tenue" }, tr("Solo se coloca lo que llega nuevo. Lo que ya había no se toca, y todo se puede devolver desde las Reglas de la carpeta.")),
  ];
}

function updateSettings(tab, now, reload) {
  const { phase, version, notes, error, percent, checked_ms, able } = news;
  const working = phase === "checking" || phase === "downloading";
  const title = !able ? tr("Esta copia no puede actualizarse sola") : {
    idle: tr`ReFile ${now.version}`, checking: tr("Buscando en GitHub"), latest: tr("Tienes la última versión"), unpublished: tr`ReFile ${now.version}`, downloading: tr`Descargando ReFile ${version}`, ready: tr`ReFile ${version} está lista`, failed: tr("No se ha podido actualizar"),
  }[phase];
  const text = !able ? tr("Se compiló sin la clave que comprueba las descargas.") : {
    idle: tr("Aún no se ha buscado desde que se abrió."), checking: tr("Tardará unos segundos."), latest: tr`ReFile ${now.version}`, unpublished: tr("Todavía no hay ninguna versión publicada en GitHub."), downloading: percent == null ? tr("Empezando la descarga.") : `${percent} %`,
    ready: tr`Tienes la ${now.version}. Al actualizar, ReFile se cierra y se vuelve a abrir solo.`, failed: error,
  }[phase];
  const pick = async (e) => {
    try { await invoke("set_channel", { channel: e.target.value }); invoke("update_check").catch(toast); } catch (x) { toast(x); }
    reload();
  };
  const risky = now.channel === "experimental", ahead = !risky && now.version.includes("-");
  const restart = async (e) => { e.target.disabled = true; try { await invoke("update_install"); } catch (x) { toast(x); reload(); } };
  return [
    card(null,
      h("div", { className: "ajuste destacado", role: "status" }, h("img", { src: "logo.svg", alt: "" }), h("div", { className: "que" }, h("b", {}, title), h("p", { className: phase === "failed" ? "mal" : "tenue" }, text), checked_ms && !working && h("p", { className: "tenue" }, tr`Última búsqueda: ${short.format(checked_ms)}`)),
        phase === "ready" ? h("button", { className: "boton principal", "data-key": "buscar", onclick: restart }, tr("Actualizar y reiniciar")) : h("button", { className: "boton", "data-key": "buscar", disabled: working || !able, onclick: () => invoke("update_check").catch(toast) }, tr("Buscar ahora"))),
      phase === "downloading" && h("progress", { max: 100, value: percent ?? 0, "aria-label": tr("Descarga") }),
      phase === "ready" && notes && h("div", { className: "novedades" }, h("b", {}, tr("Novedades")), h("p", { className: "tenue" }, notes))),
    card(tr("Actualización automática"),
      toggle("updates", tr("Actualizar ReFile solo"), tr("Busca una vez al día y descarga la versión nueva. Se instala con la ventana cerrada y sin nada en marcha."), now.updates && able, saver(reload)("set_updates", tr("ReFile buscará versiones nuevas cada día"), tr("ReFile solo buscará versiones nuevas cuando se lo pidas")), !able),
      line(tr("Canal"), ahead ? tr`Tienes la ${now.version}, de prueba. Se cambiará por la próxima estable.` : risky ? tr("Recibes lo último antes que nadie, aún a medias: puede fallar.") : tr("Recibes solo versiones probadas del todo."),
        h("select", { "aria-label": tr("Canal"), "data-key": "canal", disabled: !able, onchange: pick }, [["stable", tr("Estable")], ["experimental", tr("Experimental")]].map(([id, name]) => h("option", { value: id, selected: now.channel === id }, name)))),
      line(tr("Todas las versiones"), tr("Qué ha cambiado en cada una."), h("button", { className: "boton", onclick: openPage("versiones") }, tr("Ver en GitHub")))),
    h("p", { className: "tenue" }, tr("Buscar versiones es lo único para lo que ReFile usa Internet. Solo acepta descargas con la firma de su autor.")),
  ];
}

function keySettings() {
  const keys = (title, list) => card(title, list.map(([what, ...combos]) => h("div", { className: "ajuste atajo" }, h("span", { className: "que" }, what), h("span", { className: "teclas" }, combos.map((c, i) => [i > 0 && h("span", { className: "tenue" }, tr("o")), c.split("+").map((k) => h("kbd", {}, k))])))));
  return [
    keys(tr("Pestañas y paneles"), [[tr("Pestaña nueva"), "Ctrl+T"], [tr("Cerrar la pestaña"), "Ctrl+W"], [tr("Duplicar la pestaña"), tr("Ctrl+Mayús+D")], [tr("Reabrir la última cerrada"), tr("Ctrl+Mayús+T")], [tr("Pasar a la siguiente"), "Ctrl+Tab"], [tr("Ir a una pestaña por su número"), tr("Ctrl+1 a 9")], [tr("Dos paneles"), "F3"], [tr("Cambiar de panel"), "F6"]]),
    keys(tr("Moverse"), [[tr("Escribir una ruta"), "Ctrl+L"], [tr("Filtrar o buscar (con Intro, también en subcarpetas)"), "Ctrl+F"], [tr("Atrás y adelante"), "Alt+←", "Alt+→"], [tr("Subir un nivel"), "Alt+↑", tr("Retroceso")], [tr("Actualizar"), "F5"]]),
    keys(tr("Archivos"), [[tr("Vista previa"), tr("Espacio")], [tr("Cambiar el nombre, también de varios"), "F2"], [tr("Carpeta nueva"), tr("Ctrl+Mayús+N")], [tr("Enviar a la papelera"), tr("Supr")], [tr("Deshacer"), "Ctrl+Z"], [tr("Rehacer"), "Ctrl+Y"], [tr("Copiar en vez de mover al arrastrar"), "Ctrl"]]),
  ];
}

function aboutSettings(_tab, now) {
  return [
    card(null, h("div", { className: "ajuste destacado" }, h("img", { src: "logo.svg", alt: "" }), h("div", { className: "que" }, h("b", {}, now.folders.portable ? tr`ReFile ${now.version}, portable` : tr`ReFile ${now.version}`), h("p", { className: "tenue" }, "© 2026 DannyGT97")), h("button", { className: "boton", onclick: openPage("proyecto") }, tr("Ver en GitHub")))),
    card(tr("Si algo falla"),
      line(tr("Registro de errores"), tr("Se guarda solo en tu PC. Puede contener nombres de tus archivos: revísalo antes de enviárselo a alguien."), h("button", { className: "boton", onclick: () => invoke("open_log").catch(toast) }, tr("Abrir registro")))),
    card(tr("Licencia"),
      line("GPL v3", tr("Programa libre, sin ninguna garantía. Puedes usarlo, modificarlo y repartirlo si publicas tu código y mencionas a DannyGT97."), h("button", { className: "boton", onclick: openPage("licencia") }, tr("Leer la licencia"))),
      line(tr("Agradecimientos"), tr("La interfaz está inspirada en RustyFiles, de gelenmedya."))),
  ];
}

// ── Versiones nuevas ─────────────────────────────────────
let news = await invoke("update_state");
function markNews() { $("fijos").lastElementChild?.classList.toggle("novedad", news.phase === "ready"); }
listen("actualizacion", ({ payload }) => {
  if (payload.phase === "ready" && news.phase !== "ready") toast(tr`ReFile ${payload.version} está lista. Actualiza cuando quieras en Ajustes`);
  news = payload;
  for (const p of panes()) if (p.loc?.type === "settings") p.news?.();
  markNews();
});

// ── Ventana y teclado ────────────────────────────────────
for (const [id, name, act] of [["plegar", "lateral", () => document.body.classList.toggle("plegado")], ["nueva", "mas", () => newTab(HOME)],
  ["v-min", "menos", () => win.minimize()], ["v-max", "cuadro", () => win.toggleMaximize()], ["v-cerrar", "quitar", () => win.close()]]) {
  $(id).append(glyph(name));
  $(id).onclick = act;
}
document.addEventListener("contextmenu", (e) => !e.target.closest("input") && e.preventDefault());
document.addEventListener("keydown", (e) => {
  if (document.querySelector("dialog[open]")) return;
  const key = `${e.ctrlKey ? "Ctrl+" : ""}${e.altKey ? "Alt+" : ""}${e.shiftKey ? "Shift+" : ""}${e.key.length === 1 ? e.key.toLowerCase() : e.key}`;
  const turn = (d) => activate(tabs[(tabs.indexOf(top(active)) + d + tabs.length) % tabs.length]);
  const typing = e.target.closest?.("input, textarea");
  const act = {
    "Ctrl+Shift+d": () => duplicate(active), "Ctrl+Shift+t": reopen, F3: toggleSplit, F6: () => otherPane(active) && activate(otherPane(active)),
    "Ctrl+z": typing ? null : () => undo(false), "Ctrl+y": typing ? null : () => undo(true), "Ctrl+Shift+z": typing ? null : () => undo(true), "Ctrl+Shift+n": () => active.create?.(),
    "Ctrl+t": () => newTab(active.loc), "Ctrl+w": () => closeTab(active), "Ctrl+Tab": () => turn(1), "Ctrl+Shift+Tab": () => turn(-1),
    "Alt+ArrowLeft": () => step("back", "fwd"), "Alt+ArrowRight": () => step("fwd", "back"),
    "Alt+ArrowUp": () => active.loc.type === "dir" && parentOf(active.loc.path) && go(active, dir(parentOf(active.loc.path))),
    F5: reloadActive, "Ctrl+r": reloadActive, "Ctrl+f": () => active.filter?.focus(),
    "Ctrl+l": () => document.querySelector(".migas")?.click(),
  }[key];
  const nth = e.ctrlKey && !e.shiftKey && !e.altKey && /^[1-9]$/.test(e.key) && tabs[e.key === "9" ? tabs.length - 1 : e.key - 1];
  if (act || nth) { e.preventDefault(); act ? act() : activate(nth); }
});

// La ventana no se enseña hasta que hay algo que ver; si un disco tarda en despertar, no se le espera.
const atMost = (ms, work) => Promise.race([work, new Promise((r) => setTimeout(r, ms))]);
let side = sidebar();
const [{ session, glass, see_through }] = await Promise.all([invoke("get_settings"), hearing, atMost(200, side)]);
paintGlass(glass, see_through);
// Se pueden encender o apagar en Windows con ReFile abierto: se mira al volver a él.
addEventListener("focus", () => invoke("get_settings").then((s) => paintGlass(s.glass, s.see_through), () => {}));
// Vuelven las pestañas de la última vez; si no hay, la primera carpeta anclada. Lo que se haya pedido
// ver va lo primero: las demás se leen al pulsarlas.
const valid = (l) => l && (l.type === "dir" ? typeof l.path === "string" : ["home", "points", "rules", "bin", "settings"].includes(l.type));
let last; // la sesión con la que se ha puesto la ventana
function layOut(session) {
  const saved = (Array.isArray(session?.tabs) ? session.tabs : []).filter((t) => valid(t?.loc)).slice(0, 50);
  // Solo «Inicio» es lo que queda al cerrarlas todas: no hace falta conservarla si se pide una carpeta.
  last = { active: session?.active, empty: saved.length === 1 && saved[0].loc.type === "home" && !valid(saved[0].second) };
  if (!last.empty) for (const t of saved) sleepingTab(t.loc, valid(t.second) ? t.second : null);
}
/** Si no se ha pedido ver nada en concreto, por donde se iba. */
async function land() {
  if (active) return;
  if (tabs.length) { activate(tabs[last.active] ?? tabs[0]); return active.waking; }
  const { folders } = await side;
  if (active) return; // mientras tanto han pulsado algo
  await newTab(last.empty || !folders.length ? HOME : dir(folders[0].path));
}
/** La ventana se ha cerrado, pero espera oculta: se queda como recién abierta, sin nada cargado. */
async function stow() {
  if (await invoke("window_open")) return;
  clearTimeout(sessionTimer);
  if (active) await saveSession();
  for (const d of document.querySelectorAll("dialog[open]")) d.close();
  document.querySelector(".menu")?.close?.();
  $("brindis").hidden = true;
  const { session } = await invoke("get_settings");
  active = null;
  for (const t of tabs.splice(0)) t.box.remove();
  layOut(session);
  $("pestanas").replaceChildren();
  $("navegar").replaceChildren();
}
listen("guardada", () => (visiting = visiting.then(stow).catch(toast)));
listen("vuelve", () => (visiting = visiting.then(async () => { await visitBound(); await land(); }).catch(toast)));
layOut(session);
// Si se está preparando para luego, no se lee ninguna carpeta: aún no se sabe cuál hará falta.
const first = visitBound().then(async () => { if (await invoke("window_open")) await land(); });
await atMost(400, first);
// Pintado de verdad en la ventana, que la primera vez tarda bastante más que montar la página.
const painted = new Promise((r) => new PerformanceObserver((l) => l.getEntriesByName("first-contentful-paint").length && r()).observe({ type: "paint", buffered: true }));
const frame = () => new Promise(requestAnimationFrame);
await atMost(700, painted.then(frame).then(frame));
invoke("ready");
// Con los dos en el mismo PC es fácil abrir el que no es: que se sepa.
invoke("folders_state").then((f) => f.installed && !document.hidden && toast(tr("Has abierto el ReFile portable, y tienes otro instalado"), [tr("Pasar al instalado"), toInstalled]), () => {});
first.finally(started);
// Los nombres de las carpetas conocidas llegan con el lateral.
await side;
for (const t of panes()) if (t.loc?.type === "dir") t.title = label(t.loc.path);
if (active) chrome();
