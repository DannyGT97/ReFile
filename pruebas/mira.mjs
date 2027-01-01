// Suelta: node pruebas/mira.mjs <carpeta de trabajo> — capturas de las pantallas con un fondo que hace de escritorio.
import { connect, free } from "./interfaz/conducir.mjs"; import { spawn, execFileSync } from "node:child_process"; import { mkdirSync, writeFileSync, rmSync } from "node:fs";
const S = process.argv[2], dark = process.argv[3] !== "claro", tag = dark ? "o" : "c", w = (p) => p.replaceAll("/", "\\"), wait = (ms) => new Promise((r) => setTimeout(r, ms)), root = `${S}/Descargas de prueba`;
rmSync(S, { recursive: true, force: true }); mkdirSync(`${S}/d`, { recursive: true }); execFileSync("python", [new URL("interfaz/desorden.py", import.meta.url).pathname.slice(1), root]);
writeFileSync(`${S}/d/ajustes.json`, JSON.stringify({ language: "es", updates: false, stay: false, theme: dark ? "dark" : "light", ...JSON.parse(process.argv[4] ?? "{}") }));
const p = spawn(process.env.REFILE_EXE, [w(root)], { stdio: "ignore", env: { ...process.env, REFILE_DEMO: w(root), REFILE_DATOS: w(`${S}/d`), WEBVIEW2_USER_DATA_FOLDER: w(`${S}/wv`), WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${process.env.PUERTO} --disable-features=CalculateNativeWinOcclusion` } });
const a = await connect(+process.env.PUERTO); await a.until("document.querySelector('.archivo')");
await a.js(`document.documentElement.style.background=${JSON.stringify(dark ? "linear-gradient(120deg,#111 20%,#454b57 45%,#15161a 60%,#3d3148 90%)" : "linear-gradient(120deg,#cfd8e8 20%,#fff 45%,#c9d4e6 60%,#e8d5ee 90%)")}`);
await a.send("Emulation.setDeviceMetricsOverride", { width: 1180, height: 700, deviceScaleFactor: 1, mobile: false }); await wait(500);
const shot = (n) => a.shot(`${S}/${tag}-${n}.png`), side = (n) => a.js(`document.querySelectorAll('#fijos button')[${n}].click()`);
await a.js("document.querySelectorAll('.archivo')[2].click()"); await shot("lista");
await a.js("document.querySelector('[title=\"Ordenar la lista por\"]').click()"); await shot("menu"); await a.js("document.querySelector('.menu').close()"); const view = (n) => a.js(`document.querySelector('[title=Vista]').click();document.querySelectorAll('.menu button')[${n}].click()`); await view(1); await wait(900); await shot("cuadricula"); await view(0);
await side(1); await wait(400); await shot("puntos"); await side(2); await wait(600); await shot("reglas"); await side(3); await wait(400); await a.js("document.querySelectorAll('.indice button')[1].click()"); await wait(400); await shot("apariencia");
await a.js("document.querySelector('#inicio button').click()"); await wait(500); await shot("inicio");
console.log(a.errors); a.close(); p.kill(); await free(+process.env.PUERTO); process.exit();
