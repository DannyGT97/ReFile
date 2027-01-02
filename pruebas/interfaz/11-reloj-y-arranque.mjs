import { connect } from "./conducir.mjs"; import { spawn, execFileSync } from "node:child_process"; import { mkdirSync } from "node:fs";
const S = process.argv[2], dir = `${S}/t${Date.now()}`; mkdirSync(dir + "/B", { recursive: true }); const wait = (ms) => new Promise((r) => setTimeout(r, ms)); const t = (n, ok) => console.log(ok ? "ok   " : "MAL  ", n);
const env = { ...process.env, REFILE_INSTALADO: "1", REFILE_DEMO: (dir + "/B").replaceAll("/", "\\"), REFILE_DATOS: (dir + "/d").replaceAll("/", "\\"), WEBVIEW2_USER_DATA_FOLDER: (dir + "/wv").replaceAll("/", "\\"), WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${process.env.PUERTO} --disable-features=CalculateNativeWinOcclusion` };
let dead; const start = (...x) => { dead = false; const p = spawn(process.env.REFILE_EXE, x, { env, stdio: "inherit" }); p.on("exit", () => (dead = true)); return p; };
const RUN = "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run", OK = "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";
const reg = (...x) => { try { return execFileSync("reg", x, { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }); } catch { return ""; } };
const sw = (n) => `document.querySelectorAll('.ajustes .interruptor')[${n}]`; const open = (a) => a.js("[...document.querySelectorAll('#fijos button')][3].click()");
let app = start(); let a = await connect();
try {
  await a.until("document.querySelector('.pie')"); await open(a); await a.until("document.querySelector('.ajustes')");
  t("de inicio: arranque apagado, seguir junto al reloj encendido", await a.js(`!${sw(0)}.checked && ${sw(2)}.checked`));
  await a.js(`${sw(0)}.click()`); await wait(600); const line = reg("query", RUN, "/v", "ReFilePrueba"); t("iniciar con Windows queda registrado", line.includes(".exe\" --segundo-plano") && (await a.js(`${sw(0)}.checked`))); await a.shot(`${S}/shots/r13-ajustes.png`);
  reg("add", OK, "/v", "ReFilePrueba", "/t", "REG_BINARY", "/d", "030000000000000000000000", "/f"); await a.js("document.querySelectorAll('#navegar .icono')[3].click()"); await wait(500);
  t("avisa si Windows la tiene desactivada", await a.js("document.querySelector('.ajustes').innerText.includes('Windows lo tiene desactivado')")); reg("delete", OK, "/v", "ReFilePrueba", "/f");
  await a.js(`${sw(0)}.click()`); await wait(500); t("se quita", reg("query", RUN, "/v", "ReFilePrueba") === "");
  await a.js("document.getElementById('v-cerrar').click()").catch(() => {}); await wait(1500); t("cerrar la ventana: sigue en marcha", !dead); app.kill(); await wait(1200);
  app = start(); a = await connect(); await a.until("document.querySelector('.ajustes')"); t('vuelve a la pestaña de la última vez', true); await a.until("document.querySelector('.ajustes')"); await a.js(`${sw(2)}.click()`); await wait(500); t("se recuerda apagado", await a.js(`!${sw(2)}.checked`));
  a.js("document.getElementById('v-cerrar').click()").catch(() => {}); await wait(1500); t("con el ajuste apagado, cerrar la cierra del todo", dead);
  app = start("--segundo-plano"); await wait(25000); t("arrancada con Windows no se va sola", !dead);
} catch (e) { console.log("FALLO", e.message); await a.shot(`${S}/shots/fallo.png`).catch(() => {}); }
reg("delete", RUN, "/v", "ReFilePrueba", "/f"); reg("delete", OK, "/v", "ReFilePrueba", "/f"); app.kill(); console.log("consola:", a.errors); process.exit();
