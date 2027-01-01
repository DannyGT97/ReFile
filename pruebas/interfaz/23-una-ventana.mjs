// sola: mide tiempos o usa la identidad de pruebas compartida.
// Una sola ventana aunque lluevan peticiones; abrir y cerrar; la preparada.
import { spawn, execFileSync } from "node:child_process"; import { mkdirSync, writeFileSync } from "node:fs"; import { connect } from "./conducir.mjs";
const S = process.argv[2], w = (p) => p.replaceAll("/", "\\"), wait = (ms) => new Promise((r) => setTimeout(r, ms)), t = (n, ok) => console.log(ok ? "ok   " : "MAL  ", n), PORT = +process.env.PUERTO;
const dir = `${S}/t${Date.now()}`, root = `${dir}/Casa`; for (let k = 0; k < 8; k++) { mkdirSync(`${root}/c${k}`, { recursive: true }); writeFileSync(`${root}/c${k}/dentro de c${k}.txt`, "x"); }
mkdirSync(`${dir}/d`); writeFileSync(`${dir}/d/ajustes.json`, '{"stay":true,"updates":false}'); const exe = process.env.REFILE_EXE;
const env = { ...process.env, REFILE_UNICA: "1", REFILE_INSTALADO: "1", REFILE_DEMO: w(root), REFILE_DATOS: w(`${dir}/d`), WEBVIEW2_USER_DATA_FOLDER: w(`${dir}/wv`), WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT} --disable-features=CalculateNativeWinOcclusion` };
const go = (...a) => spawn(exe, a, { env, stdio: "ignore" }), pages = async () => { try { return (await (await fetch(`http://127.0.0.1:${PORT}/json`)).json()).filter((x) => x.type === "page").length; } catch { return 0; } };
const tabs = "[...document.querySelectorAll('.pestana')].map(p=>p.innerText.trim()+(p.ariaSelected==='true'?'*':''))", seen = async (a, k) => { const t0 = Date.now(); while (Date.now() - t0 < 8000) { if (await a.js(`[...document.querySelectorAll('.vista')].some(v=>v.offsetParent&&v.innerText.includes('dentro de c${k}.txt'))&&!document.hidden`).catch(() => false)) return Date.now() - t0; await wait(10); } return -1; };
execFileSync(exe, ["--carpetas", "si"], { env });
try {
  go("--segundo-plano"); await wait(1500); t("arrancado con Windows: aún sin ventana", (await pages()) === 0);
  for (let k = 0; k < 4; k++) go(w(`${root}/c${k}`)); let a = await connect(PORT); await wait(2500);
  let l = await a.js(tabs); console.log("     ", l.join(" | ")); t("cuatro carpetas a la vez: una ventana", (await pages()) === 1); t("y ninguna carpeta perdida", [0, 1, 2, 3].every((k) => l.some((x) => x.startsWith("c" + k))));
  await a.js("document.getElementById('v-cerrar').click()").catch(() => {}); await wait(2500); t("al cerrar queda una preparada", (await pages()) === 1); a = await connect(PORT); t("y oculta", await a.js("document.hidden"));
  const times = []; for (const k of [4, 5, 6]) { go(w(`${root}/c${k}`)); times.push(await seen(a, k)); await a.js("document.getElementById('v-cerrar').click()").catch(() => {}); await wait(2200); a = await connect(PORT); } console.log("      con una preparada:", times.join(", "), "ms"); t("abren", times.every((x) => x > 0));
  go(w(`${root}/c1`)); await seen(a, 1); await a.js("document.getElementById('v-cerrar').click()").catch(() => {}); go(w(`${root}/c7`)); await wait(150); go(w(`${root}/c2`)); await wait(3500); a = await connect(PORT); l = await a.js(tabs); console.log("     ", l.join(" | ")); t("abrir mientras se cierra: una, a la vista y con las dos", (await pages()) === 1 && !(await a.js("document.hidden")) && ["c7", "c2"].every((c) => l.some((x) => x.startsWith(c)))); console.log("consola:", a.errors);
  await a.js("document.getElementById('v-cerrar').click()").catch(() => {}); await wait(2500);
  console.log("      memoria (MB):", execFileSync("powershell", ["-NoProfile", "-Command", `$a=Get-CimInstance Win32_Process; $n='${dir.split("/").at(-1)}'; ($a | Where-Object { $_.Name -eq 'msedgewebview2.exe' -and $_.CommandLine -like "*$n*" } | ForEach-Object { (Get-Process -Id $_.ProcessId).PrivateMemorySize64 } | Measure-Object -Sum).Sum/1MB`], { encoding: "utf8" }).trim());
} catch (e) { console.log("FALLO", e.message.slice(0, 300)); }
execFileSync(exe, ["--carpetas", "no"], { env }); try { execFileSync("reg", ["delete", "HKCU\\Software\\ReFilePrueba", "/f"], { stdio: "ignore" }); } catch {}
process.exit();
