// sola: mide tiempos o usa la identidad de pruebas compartida.
// Pedir una carpeta que ya está entre las pestañas guardadas, también con archivo.
import { spawn } from "node:child_process"; import { mkdirSync, writeFileSync } from "node:fs"; import { connect } from "./conducir.mjs";
const S = process.argv[2], w = (p) => p.replaceAll("/", "\\"), wait = (ms) => new Promise((r) => setTimeout(r, ms));
const dir = `${S}/t${Date.now()}`, root = `${dir}/Casa`; for (const d of ["uno", "dos"]) { mkdirSync(`${root}/${d}`, { recursive: true }); for (let i = 0; i < 300; i++) writeFileSync(`${root}/${d}/${d} ${i}.txt`, "x"); }
mkdirSync(`${dir}/d`); const session = { tabs: ["uno", "dos"].map((n) => ({ loc: { type: "dir", path: w(`${root}/${n}`) } })), active: 1 };
const env = { ...process.env, REFILE_UNICA: "1", REFILE_DEMO: w(root), REFILE_DATOS: w(`${dir}/d`), WEBVIEW2_USER_DATA_FOLDER: w(`${dir}/wv`), WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${process.env.PUERTO} --disable-features=CalculateNativeWinOcclusion` };
const look = "JSON.stringify({pestañas:[...document.querySelectorAll('.pestana')].map(p=>p.innerText.trim()+(p.ariaSelected==='true'?'*':'')),marcado:[...document.querySelectorAll('.vista')].filter(v=>v.offsetParent).flatMap(v=>[...v.querySelectorAll('.archivo[aria-selected=true] .nombre')].map(e=>e.innerText)),filas:[...document.querySelectorAll('.vista')].filter(v=>v.offsetParent).flatMap(v=>[...v.querySelectorAll('.archivo .nombre')].slice(0,2).map(e=>e.innerText))})";
for (const arg of [w(`${root}/uno`), "/select," + w(`${root}/uno/uno 250.txt`)]) {
  writeFileSync(`${dir}/d/ajustes.json`, JSON.stringify({ stay: false, session }));
  const p = spawn(process.env.REFILE_EXE, [arg], { env, stdio: "ignore" }); const a = await connect(+process.env.PUERTO); await wait(2500); const r = JSON.parse(await a.js(look)), pick = arg.startsWith("/select,"); console.log(r["pestañas"][0] === "uno*" && r["pestañas"].length === 2 && r.marcado.join() === (pick ? "uno 250.txt" : "") && !a.errors.length ? "ok   " : "MAL  ", pick ? "y con un archivo, lo marca" : "pedir una carpeta que ya estaba guardada abre esa pestaña", JSON.stringify(r));
  a.close(); p.kill(); await wait(900);
} process.exit();
