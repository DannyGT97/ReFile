// sola: mide tiempos y usa la identidad de pruebas compartida.
// Lo que hace el usuario: cerrar todas las pestañas (y con ellas la ventana) y abrir otra carpeta desde Windows.
// Las peticiones van como las de Windows, hablando con el que está en marcha.
import { connect } from "./conducir.mjs"; import { spawn, execFileSync } from "node:child_process"; import { mkdirSync, writeFileSync, readFileSync } from "node:fs";
const S = process.argv[2], w = (p) => p.replaceAll("/", "\\"), wait = (ms) => new Promise((r) => setTimeout(r, ms)), t = (n, ok, x = "") => console.log(ok ? "ok   " : "MAL  ", n, x), PORT = +process.env.PUERTO;
const root = `${S}/Casa`; for (let k = 0; k < 14; k++) { mkdirSync(`${root}/c${k}`, { recursive: true }); for (let i = 0; i < 40; i++) writeFileSync(`${root}/c${k}/dentro de c${k} ${i}.txt`, "x"); } mkdirSync(`${S}/d`); writeFileSync(`${S}/d/ajustes.json`, '{"stay":true,"updates":false}');
const env = { ...process.env, REFILE_UNICA: "1", REFILE_INSTALADO: "1", REFILE_DEMO: w(root), REFILE_DATOS: w(`${S}/d`), WEBVIEW2_USER_DATA_FOLDER: w(`${S}/wv`), WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT} --disable-features=CalculateNativeWinOcclusion` };
const exe = process.env.REFILE_EXE, ask = (...k) => execFileSync(process.env.REFILE_RECADO, k.map((x) => (typeof x === "number" ? w(`${root}/c${x}`) : x)), { encoding: "utf8" }).trim().split(/\s+/).map(Number);
const pages = async () => (await (await fetch(`http://127.0.0.1:${PORT}/json`)).json()).filter((x) => x.type === "page").length, running = () => +execFileSync("powershell", ["-NoProfile", "-Command", `@(Get-Process refile-prueba -ErrorAction SilentlyContinue | Where-Object Path -eq '${w(exe)}').Count`], { encoding: "utf8" });
execFileSync(exe, ["--carpetas", "si"], { env }); spawn(exe, ["--segundo-plano"], { env, stdio: "ignore" });
const a = await connect(PORT); await wait(2500);
// Lo apunta la propia página, sin contar lo que tarda en preguntarle esta prueba.
await a.js(`window.visto = {}; setInterval(() => { if (document.hidden) return; for (const v of document.querySelectorAll(".vista")) if (v.offsetParent) { const m = /dentro de (c\\d+) /.exec(v.innerText); if (m) visto[m[1]] ??= Date.now(); } }, 5); 0`);
const see = async (k) => { for (let i = 0; i < 300; i++) { const x = await a.js(`window.visto?.c${k} ?? 0`); if (x) return x; await wait(20); } return Infinity; };
const tabs = () => a.js("[...document.querySelectorAll('.pestana')].map(p=>p.innerText.trim()+(p.ariaSelected==='true'?'*':''))"), closeAll = async () => { for (let i = 0; i < 20 && !(await a.js("document.hidden")); i++) { await a.js("document.querySelector('.pestana button')?.click()"); await wait(15); } };
// Con el equipo compilando, arrancar lo que hace la petición ya tarda: el tope se mide sobre eso.
const launch = () => { const s = Date.now(); execFileSync(process.env.REFILE_RECADO, []); return Date.now() - s; }, idle = () => [launch(), launch(), launch()].sort((x, y) => x - y)[2];
const times = []; let good = true, most = 0;
for (const [k, pause] of [[1, 3000], [2, 1000], [3, 300], [4, 100], [5, 0], [6, 0], [7, 600]]) {
  const limit = 450 + 7 * idle(); most = Math.max(most, limit); await closeAll(); await wait(pause); const start = Date.now(); const [ms] = ask(k); const seen = await see(k); times.push(`${Math.round(seen - start)} (${ms})`); await wait(250);
  const l = await tabs(); if (l.join() !== `c${k}*` || seen - start > limit) { good = false; console.log("      ", k, l, seen - start); }
}
console.log("      ms desde que se pide hasta que se ve (y lo que espera Windows), contando arrancar el que la pide:", times.join(", "), `| tope ${most}`);
t("tras cerrar todas las pestañas, abre la carpeta y solo esa", good); t("sin crear otra ventana", (await pages()) === 1 && !!(await a.js("!!window.visto"))); t("ni arrancar otro ReFile", running() === 1, running());
const calm = 300 + 5 * idle(), waits = ask(8, 9, 10); await see(10); t("Windows no espera", waits.every((x) => x < calm), waits.join(", ")); await wait(300); t("varias seguidas: una pestaña cada una", ["c7", "c8", "c9", "c10*"].every((x) => (globalThis.l ??= []).push(x)) && (await tabs()).join() === "c7,c8,c9,c10*", (await tabs()).join());
ask("--inicio"); await wait(500); t("Win+E: Inicio", (await tabs()).at(-1) === "Inicio*", (await tabs()).join());
await a.js("document.getElementById('v-cerrar').click()"); t("cerrada: oculta y sin nada cargado", await a.until("document.hidden && !document.querySelector('.archivo')", 8000).then(() => true, () => false)); await wait(400); const s = JSON.parse(readFileSync(`${S}/d/ajustes.json`, "utf8")).session; t("y recuerda las pestañas", s.tabs.length === 5, s.tabs.length);
ask(8); await see(8); await wait(300); t("al volver están las de antes, con la pedida delante", (await tabs()).join() === "c7,c8*,c9,c10,Inicio", (await tabs()).join()); 
// Recién enseñada todavía no hay pestaña: un clic en el lateral en ese momento tiene que valer.
await a.js("document.getElementById('v-cerrar').click()"); await a.until("document.hidden && !document.querySelector('.archivo')", 8000).catch(() => {}); await wait(400); await a.js("[...document.querySelectorAll('#fijos button')].at(-1).click()"); t("un clic en el lateral antes de que haya pestaña funciona", await a.until("document.querySelector('.indice')", 5000).then(() => true, () => false), (await tabs()).join());
t("sin errores en la consola", !a.errors.length, a.errors.join().slice(0, 300));
execFileSync(exe, ["--carpetas", "no"], { env }); process.exit();
