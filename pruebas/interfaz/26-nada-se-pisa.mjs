// Ninguna pantalla puede tener botones tapados o cortados, en varios tamaños, idiomas y con un aviso puesto.
import { connect, free } from "./conducir.mjs"; import { spawn, execFileSync } from "node:child_process"; import { mkdirSync, writeFileSync, copyFileSync } from "node:fs";
const S = process.argv[2], w = (p) => p.replaceAll("/", "\\"), wait = (ms) => new Promise((r) => setTimeout(r, ms)), t = (n, ok, x = "") => console.log(ok ? "ok   " : "MAL  ", n, x), root = `${S}/Descargas de prueba`;
execFileSync("python", [new URL("desorden.py", import.meta.url).pathname.slice(1), root]); writeFileSync(`${root}/grande.bin`, Buffer.alloc(300000, 7)); mkdirSync(`${root}/una carpeta con un nombre larguísimo para que no quepa en ningún sitio y haya que recortarla`, { recursive: true }); copyFileSync(`${root}/grande.bin`, `${root}/una carpeta con un nombre larguísimo para que no quepa en ningún sitio y haya que recortarla/otra copia.bin`); mkdirSync(`${S}/d`);
const look = `(() => {
  const inside = [...document.querySelectorAll("dialog[open]")].at(-1) ?? document.body, out = [];
  const shown = (e) => { const r = e.getBoundingClientRect(), s = getComputedStyle(e); return r.width > 2 && r.height > 2 && s.visibility !== "hidden" && s.opacity !== "0" && r.bottom > 0 && r.top < innerHeight; };
  const name = (e) => (e.innerText || e.getAttribute("aria-label") || e.title || e.type || e.tagName).trim().replace(/\\s+/g, " ").slice(0, 40);
  const all = [...inside.querySelectorAll("button, input, select, a")].filter(shown);
  for (const e of all) {
    const r = e.getBoundingClientRect(); let box = r, p = e.parentElement; // lo que se ve de él, descontando lo que recortan los de fuera
    let [l, tp, rt, b] = [r.left, r.top, r.right, r.bottom], scrolls = false;
    for (; p; p = p.parentElement) { const s = getComputedStyle(p); if (s.overflowX !== "visible" || s.overflowY !== "visible") { const q = p.getBoundingClientRect(); if (/auto|scroll/.test(s.overflowY + s.overflowX)) scrolls = true; l = Math.max(l, q.left); tp = Math.max(tp, q.top); rt = Math.min(rt, q.right); b = Math.min(b, q.bottom); } }
    // Lo que pasa por debajo de una barra fija al desplazarse no está tapado: basta con desplazarse.
    for (const bar of e.closest(".vista")?.querySelectorAll(".mando, .titulos") ?? []) if (getComputedStyle(bar).position === "sticky" && !bar.contains(e)) { const q = bar.getBoundingClientRect(); scrolls = true; if (bar.matches(".mando")) b = Math.min(b, q.top); else if (q.top <= tp + 2) tp = Math.max(tp, q.bottom); }
    if (rt - l < 3 || b - tp < 3) { if (!scrolls) out.push("cortado del todo: " + name(e)); continue; }
    if (!scrolls && (r.right > innerWidth + 1 || r.left < -1 || r.bottom > innerHeight + 1)) out.push("se sale: " + name(e));
    // Se mira el centro y las cuatro esquinas de lo visible: ahí tiene que estar él y no otra cosa.
    const dx = Math.min(8, (rt - l) / 4), dy = Math.min(6, (b - tp) / 4);
    for (const [x, y] of [[(l + rt) / 2, (tp + b) / 2], [l + dx, tp + dy], [rt - dx, tp + dy], [l + dx, b - dy], [rt - dx, b - dy]]) { const hit = document.elementFromPoint(x, y); if (hit && hit !== e && !e.contains(hit) && !hit.contains(e) && !hit.closest("label")?.contains(e)) { out.push("tapado: " + name(e) + " por " + (hit.id || hit.className || hit.tagName)); break; } }
    if (e.tagName === "BUTTON" && e.scrollWidth > e.clientWidth + 2 && getComputedStyle(e).textOverflow !== "ellipsis" && ![...e.querySelectorAll("*")].some((x) => getComputedStyle(x).textOverflow === "ellipsis")) out.push("texto cortado: " + name(e));
  }
  const toast = document.getElementById("brindis"); if (!toast.hidden) { const q = toast.getBoundingClientRect(); for (const e of [...document.querySelectorAll(".mando button, .pie, .herramientas button")].filter(shown)) { const r = e.getBoundingClientRect(); if (r.left < q.right && r.right > q.left && r.top < q.bottom && r.bottom > q.top) out.push("el aviso pisa: " + name(e)); } }
  return [...new Set(out)]; })()`;
const click = (text) => `[...document.querySelectorAll('button')].filter(b=>b.offsetParent&&!b.disabled).find(b=>b.innerText.trim().startsWith(${JSON.stringify(text)}))?.click()`;
let bad = 0, seen = 0;
for (const lang of ["es", "en"]) {
  const L = (es, en) => (lang === "es" ? es : en); writeFileSync(`${S}/d/ajustes.json`, JSON.stringify({ language: lang, updates: false, stay: false }));
  const p = spawn(process.env.REFILE_EXE, [w(root)], { stdio: "ignore", env: { ...process.env, REFILE_DEMO: w(root), REFILE_DATOS: w(`${S}/d`), WEBVIEW2_USER_DATA_FOLDER: w(`${S}/wv`), WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${process.env.PUERTO} --disable-features=CalculateNativeWinOcclusion` } });
  const a = await connect(+process.env.PUERTO); await a.until("document.querySelector('.archivo')"); await wait(400);
  const go = (loc) => a.js(`document.querySelector('[data-loc=${JSON.stringify(JSON.stringify(loc)).replaceAll("'", "\\'")}]')?.click()`), side = (n) => a.js(`document.querySelectorAll('#fijos button')[${n}].click()`), home = () => a.js("[...document.querySelectorAll('#carpetas button')][0].click()");
  const screens = [["Inicio", () => a.js("document.querySelector('#inicio button').click()")], ["Carpeta", home], ["Cuadrícula", () => a.js(`document.querySelector('.herramientas [title^=${L("Cuadr", "Grid")}]')?.click()`)], ["Dos paneles", async () => { await a.js(`document.querySelector('.herramientas [title^=${L("Detalles", "Details")}]')?.click()`); await a.js("document.querySelector('#navegar > :last-child').click()"); }], ["Un panel", () => a.js("document.querySelector('#navegar > :last-child').click()")],
    ["Papelera", () => side(0)], ["Puntos de restauración", () => side(1)], ["Reglas", () => side(2)], ...[0, 1, 2, 3, 4, 5].map((i) => [`Ajustes ${i + 1}`, async () => { await side(3); await wait(250); await a.js(`document.querySelectorAll('.indice button')[${i}]?.click()`); }]),
    ["Propuesta", async () => { await home(); await wait(400); await a.js(click(L("Ordenar esta carpeta", "Tidy this folder"))); await a.until("document.querySelector('.mando')").catch(() => {}); }],
    ["Uso del disco", async () => { await home(); await wait(400); await a.js("document.querySelector('.vista:not([hidden]) .lista').dispatchEvent(new MouseEvent('contextmenu',{bubbles:true,cancelable:true,clientX:700,clientY:480}))"); await wait(200); await a.js(click(L("Ver qué ocupa espacio", "See what is using space"))); await a.until("document.querySelector('.mapa')").catch(() => {}); }],
    ["Repetidos", async () => { await a.js(click(L("Buscar archivos repetidos", "Find duplicate files"))); await wait(200); if (!(await a.js("!!document.querySelector('.copias')"))) { await home(); await wait(400); await a.js("document.querySelector('.vista:not([hidden]) .lista').dispatchEvent(new MouseEvent('contextmenu',{bubbles:true,cancelable:true,clientX:700,clientY:480}))"); await wait(200); await a.js(click(L("Buscar archivos repetidos", "Find duplicate files"))); } await a.until("document.querySelector('.copias')").catch(() => {}); }]];
  for (const [name, open] of screens) {
    await open(); await wait(450); if (["Propuesta", "Uso del disco", "Repetidos"].includes(name)) t(`${lang}: se llega a ${name}`, await a.js(`!!document.querySelector('${{ Propuesta: ".mando", "Uso del disco": ".mapa", Repetidos: ".copias" }[name]}')`));
    for (const [x, y] of [[760, 520], [1000, 660], [1180, 760], [1900, 1000]]) {
      await a.send("Emulation.setDeviceMetricsOverride", { width: x, height: y, deviceScaleFactor: 1, mobile: false }); await wait(140);
      if (x === 760 && lang === "es") await a.shot(`${S}/shots/pequeña-${name.replaceAll(" ", "-")}.png`);
      for (const notice of [false, true]) {
        // El aviso de verdad, el mismo que sale al dejar sin ninguna copia un archivo; en las demás pantallas, el de un atajo sin efecto.
        if (notice) await a.js(name === "Repetidos" ? "(()=>{const s=document.querySelector('.copias');for(const b of s.querySelectorAll('input'))if(!b.checked)b.click()})()" : "document.dispatchEvent(new KeyboardEvent('keydown',{key:'t',ctrlKey:true,shiftKey:true,bubbles:true}))");
        await wait(60); seen++; const wrong = await a.js(look); if (wrong.length) { bad++; console.log(`MAL   ${lang} ${name} ${x}x${y}${notice ? " con aviso" : ""}: ${wrong.slice(0, 5).join(" | ")}`); await a.shot(`${S}/shots/${lang}-${name.replaceAll(" ", "-")}-${x}${notice ? "-aviso" : ""}.png`); }
      }
      await a.js("document.getElementById('brindis').hidden=true");
    }
    await a.send("Emulation.clearDeviceMetricsOverride");
  }
  // Y que esta prueba sabe verlo: con el aviso donde estaba antes, tiene que protestar.
  await a.send("Emulation.setDeviceMetricsOverride", { width: 1180, height: 760, deviceScaleFactor: 1, mobile: false }); await a.js("(()=>{const s=document.querySelector('.copias');for(const b of s.querySelectorAll('input')){b.checked=false;b.click()}document.getElementById('brindis').style.bottom='26px'})()"); await wait(80);
  t(`${lang}: un aviso encima de los botones se detecta`, (await a.js(look)).some((x) => x.startsWith("el aviso pisa")));
  t(`${lang}: sin errores en la consola`, !a.errors.length, a.errors.join().slice(0, 300)); a.close(); p.kill(); await free(+process.env.PUERTO);
}
t(`${seen} vistas miradas y ningún botón tapado ni cortado`, !bad); process.exit();
