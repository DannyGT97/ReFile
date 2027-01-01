import { connect } from "./conducir.mjs"; import { spawn } from "node:child_process"; import { mkdirSync, readFileSync } from "node:fs";
const S = process.argv[2], dir = `${S}/t${Date.now()}`, root = `${dir}/Bajadas`; mkdirSync(root, { recursive: true }); const w = (p) => p.replaceAll("/", "\\"), wait = (ms) => new Promise((r) => setTimeout(r, ms)); const t = (n, ok) => console.log(ok ? "ok   " : "MAL  ", n);
const start = () => spawn(process.env.REFILE_EXE, [], { env: { ...process.env, REFILE_DEMO: w(root), REFILE_DATOS: w(`${dir}/datos`), WEBVIEW2_USER_DATA_FOLDER: w(`${dir}/wv`), WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${process.env.PUERTO} --disable-features=CalculateNativeWinOcclusion` }, stdio: "inherit" });
let app = start(), a = await connect(); const dark = () => a.js("matchMedia('(prefers-color-scheme: dark)').matches"); const pick = async (id) => { await a.js(`document.querySelector('[data-key=t-${id}]').click()`); await wait(700); };
const on = () => a.js("document.querySelector('.tema input:checked').value"), cfg = () => JSON.parse(readFileSync(`${dir}/datos/ajustes.json`, "utf8")).theme;
const back = (x) => a.js(`document.documentElement.style.background='${x}'`), open = async () => { await a.until("document.querySelector('#fijos button')"); await a.js("[...document.querySelectorAll('#fijos button')].at(-1).click()"); await a.until("document.querySelector('.indice')"); await a.js("[...document.querySelectorAll('.indice button')].find(b=>b.innerText.trim()==='Apariencia').click()"); await a.until("document.querySelector('.temas')"); };
try {
  await open(); const windows = await dark(); t(`por defecto, el de Windows (${windows ? "oscuro" : "claro"})`, (await on()) === "system");
  await back("#1c1c1e"); await a.shot(`${S}/shots/r25-sistema.png`);
  await pick("light"); t("claro al momento", !(await dark()) && (await on()) === "light" && cfg() === "light"); await back("#f3f3f3"); await a.shot(`${S}/shots/r25-claro.png`);
  await pick("dark"); t("oscuro al momento", (await dark()) && cfg() === "dark"); await pick("system"); t("de vuelta al de Windows sin cerrar", (await dark()) === windows); await pick(windows ? "light" : "dark");
  app.kill(); await wait(1500); app = start(); a = await connect(); await a.until("document.querySelector('#fijos button')"); t("al volver a abrir se mantiene", (await dark()) !== windows);
  await open(); await pick("system"); t("vuelve al de Windows", (await dark()) === windows && cfg() === "system");
} catch (e) { console.log("FALLO", e.message.slice(0, 400)); } console.log("consola:", a.errors); app.kill(); process.exit();
