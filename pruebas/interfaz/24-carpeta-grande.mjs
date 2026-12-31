// sola: mide tiempos o usa la identidad de pruebas compartida.
// Cuánto tarda una carpeta grande: leerla, pintar los nombres y tener los iconos. run37.mjs <S> [exe]
import { spawn } from "node:child_process"; import { mkdirSync, writeFileSync } from "node:fs"; import { connect } from "./conducir.mjs";
const S = process.argv[2], w = (p) => p.replaceAll("/", "\\"), wait = (ms) => new Promise((r) => setTimeout(r, ms)), dir = `${S}/t${Date.now()}`, root = `${dir}/Casa`;
mkdirSync(`${root}/grande`, { recursive: true }); mkdirSync(`${root}/vacia`); const ex = ["txt", "pdf", "png", "jpg", "mp4", "docx", "zip", "exe", "lnk", "js"]; for (let i = 0; i < 5000; i++) writeFileSync(`${root}/grande/archivo número ${(i * 7919) % 5000}.${ex[i % 10]}`, "x"); for (let i = 0; i < 300; i++) mkdirSync(`${root}/grande/carpeta ${i}`);
const p = spawn(process.argv[3] ?? process.env.REFILE_EXE, [w(`${root}/vacia`)], { stdio: "ignore", env: { ...process.env, REFILE_DEMO: w(root), REFILE_DATOS: w(`${dir}/d`), WEBVIEW2_USER_DATA_FOLDER: w(`${dir}/wv`), WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${process.env.PUERTO} --disable-features=CalculateNativeWinOcclusion` } });
const a = await connect(+process.env.PUERTO); await wait(1500);
await a.js(`window.medir = async (ruta) => { const inv = window.__TAURI__.core.invoke; let t = performance.now(); const r = await inv("list_dir", { path: ruta }); const leer = performance.now() - t;
  document.querySelector(".migas").click(); const i = document.querySelector(".migas input"); i.value = ruta; t = performance.now(); i.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
  const filas = () => [...document.querySelectorAll(".vista")].filter((v) => v.offsetParent).flatMap((v) => [...v.querySelectorAll(".archivo")]); 
  const esta = () => document.querySelector(".pestana[aria-selected=true]")?.title.toLowerCase() === ruta.toLowerCase() && filas().length > 5;
  while (!esta()) await new Promise((r) => setTimeout(r, 1)); const nombres = performance.now() - t; const pend = () => filas().slice(0, 25).filter((f) => { const m = f.querySelector("img"); return m && !(m.complete && m.naturalWidth); }).length; const ini = pend();
  while (pend() && performance.now() - t < 15000) await new Promise((r) => setTimeout(r, 2)); const iconos = performance.now() - t;
  const l = [...document.querySelectorAll(".lista")].find((x) => x.offsetParent); l.scrollTop = l.scrollHeight / 2; const t2 = performance.now(); await new Promise((r) => setTimeout(r, 30)); while (pend() && performance.now() - t2 < 15000) await new Promise((r) => setTimeout(r, 2));
  return { n: r.items.length, KB: Math.round(JSON.stringify(r).length / 1024), leer: Math.round(leer), nombres: Math.round(nombres), iconos: Math.round(iconos), pendientes: ini, bajar: Math.round(performance.now() - t2) }; }; 0`);
// Topes holgados: avisan si algo empeora de verdad, no si el equipo está ocupado.
for (const [r, most] of [[w(`${root}/grande`), 700], ["C:\\Windows\\System32", 500], ["C:\\Windows", 300], [w(`${root}/grande`), 500]]) {
  const x = await a.js(`medir(${JSON.stringify(r)})`); console.log(`      ${r.split("\\").pop()}: ${x.n} elementos, nombres ${x.nombres} ms, iconos ${x.iconos} ms, al bajar ${x.bajar} ms`);
  console.log(x.nombres < most && x.iconos < most * 2 && x.bajar < 600 ? "ok   " : "MAL  ", `${r.split("\\").pop()} sale al momento`);
}
console.log(a.errors.length ? "MAL  " : "ok   ", "sin errores en la consola", a.errors.slice(0, 3)); p.kill(); process.exit();
