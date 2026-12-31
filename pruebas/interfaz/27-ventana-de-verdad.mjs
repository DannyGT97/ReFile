// sola: usa la identidad de pruebas compartida.
// La ventana de verdad, sin atajos de prueba, en un escritorio de Windows aparte que nadie ve: que se vea al abrir,
// que se oculte al cerrar y que vuelva a verse, muchas veces.
import { connect } from "./conducir.mjs"; import { spawn, execFileSync } from "node:child_process"; import { mkdirSync, writeFileSync } from "node:fs";
const S = process.argv[2], w = (p) => p.replaceAll("/", "\\"), wait = (ms) => new Promise((r) => setTimeout(r, ms)), t = (n, ok, x = "") => console.log(ok ? "ok   " : "MAL  ", n, x), desk = `refile-${process.pid}`, helper = process.env.REFILE_RECADO, exe = process.env.REFILE_EXE;
// El Windows de GitHub no abre el navegador de dentro en otro escritorio; allí lo mira apertura.ps1 en la pantalla.
if (process.env.GITHUB_ACTIONS) { console.log("ok    en GitHub lo comprueba apertura.ps1"); process.exit(); }
const root = `${S}/Casa`; for (let k = 0; k < 9; k++) { mkdirSync(`${root}/c${k}`, { recursive: true }); writeFileSync(`${root}/c${k}/dentro de c${k}.txt`, "x"); } mkdirSync(`${S}/d`); writeFileSync(`${S}/d/ajustes.json`, '{"stay":true,"updates":false}');
const env = { ...process.env, REFILE_VISIBLE: "1", REFILE_UNICA: "1", REFILE_INSTALADO: "1", REFILE_DEMO: w(root), REFILE_DATOS: w(`${S}/d`), WEBVIEW2_USER_DATA_FOLDER: w(`${S}/wv`), WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${process.env.PUERTO}` };
const see = () => execFileSync(helper, ["--mira", desk], { encoding: "utf8" }).trim().split(/\s+/).filter(Boolean), until = async (what) => { let v; for (let i = 0; i < 60; i++) { v = see(); if (v.join() === what) return [true, v.join()]; await wait(50); } return [false, v.join()]; };
// Quien la pide tiene que estar en el mismo escritorio: Windows no cruza recados entre dos.
const ask = (k) => execFileSync(helper, ["--escritorio", desk, w(helper), k === "inicio" ? "--inicio" : w(`${root}/c${k}`)]);
execFileSync(exe, ["--carpetas", "si"], { env }); spawn(helper, ["--escritorio", desk, w(exe), "--segundo-plano"], { env, stdio: "ignore" });
const a = await connect(+process.env.PUERTO); await wait(1500); t("preparada y oculta", (await until("oculta"))[0], see().join());
for (const [k, how] of [[1, "x"], [2, "pestañas"], [3, "x"], [4, "pestañas"], ["inicio", "x"], [5, "x"]]) {
  ask(k); let [ok, v] = await until("visible"); t(`${k}: se ve`, ok, v); if (k !== "inicio") { await wait(250); t(`${k}: y enseña su carpeta`, await a.js(`[...document.querySelectorAll('.vista')].some(v=>v.offsetParent&&v.innerText.includes('dentro de c${k}.txt'))`)); }
  await a.js(how === "x" ? "document.getElementById('v-cerrar').click()" : "(async()=>{for(let i=0;i<20&&document.querySelector('.pestana button');i++){document.querySelector('.pestana button').click();await new Promise(r=>setTimeout(r,10))}})()"); [ok, v] = await until("oculta"); t(`${k}: al cerrar ${how === "x" ? "la ventana" : "todas las pestañas"}, se oculta`, ok, v); await wait(k === 3 ? 0 : 300);
}
// Pedirla justo mientras se cierra, varias veces.
for (let i = 0; i < 5; i++) { a.js("document.getElementById('v-cerrar').click()"); await wait(i * 15); ask(6); } await wait(400); t("pedida mientras se cierra: acaba a la vista", (await until("visible"))[0], see().join()); t("y sigue habiendo una sola", see().length === 1);
t("sin errores en la consola", !a.errors.length, a.errors.join().slice(0, 300)); execFileSync(exe, ["--carpetas", "no"], { env }); process.exit();
