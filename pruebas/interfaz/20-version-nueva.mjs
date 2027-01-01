// sola: mide tiempos o usa la identidad de pruebas compartida.
import { spawn, execFileSync } from "node:child_process"; import { mkdirSync, copyFileSync, utimesSync, writeFileSync } from "node:fs";
const S = process.argv[2], dir = `${S}/t${Date.now()}`; mkdirSync(dir + "/B", { recursive: true }); writeFileSync(dir + "/B/x.txt", "x"); const exe = dir + "/ordena-prueba.exe"; copyFileSync(process.env.REFILE_EXE, exe); utimesSync(exe, new Date(Date.now() - 60000), new Date(Date.now() - 60000));
const wait = (ms) => new Promise((r) => setTimeout(r, ms)); const t = (n, ok) => console.log(ok ? "ok   " : "MAL  ", n);
const env = { ...process.env, REFILE_UNICA: "1", REFILE_DEMO: (dir + "/B").replaceAll("/", "\\"), REFILE_DATOS: (dir + "/d").replaceAll("/", "\\"), WEBVIEW2_USER_DATA_FOLDER: (dir + "/wv").replaceAll("/", "\\"), WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: "--remote-debugging-port=9911 --disable-features=CalculateNativeWinOcclusion" };
const ids = () => execFileSync("powershell", ["-NoProfile", "-Command", "(Get-Process ordena-prueba -ErrorAction SilentlyContinue).Id -join ','"], { encoding: "utf8" }).trim().split(",").filter(Boolean);
const up = async () => { try { return (await (await fetch("http://127.0.0.1:9911/json")).json()).some((x) => x.type === "page"); } catch { return false; } };
const go = (...a) => spawn(exe, a, { env, stdio: "ignore", detached: false });
go("--segundo-plano"); await wait(2500); const [first] = ids(); t("uno en marcha sin ventana", !!first && !(await up()));
go(); await wait(3500); let now = ids(); t("abrirlo otra vez, misma versión: enseña el mismo", now.length === 1 && now[0] === first && (await up()));
utimesSync(exe, new Date(), new Date()); go(); await wait(6000); now = ids(); t("con una versión más nueva: la sustituye y sale su ventana", now.length === 1 && now[0] !== first && (await up()));
// El portable está en marcha y abren el instalado, con la misma versión: se queda el instalado, y no al revés.
const inst = `${dir}/instalado`; mkdirSync(inst); copyFileSync(exe, `${inst}/ordena-prueba.exe`); writeFileSync(`${inst}/uninstall.exe`, ""); const where = () => execFileSync("powershell", ["-NoProfile", "-Command", "(Get-Process ordena-prueba -ErrorAction SilentlyContinue).Path -join ','"], { encoding: "utf8" }).trim();
const open = (e, ...a) => spawn(e, a, { env, stdio: "ignore" }); open(`${inst}/ordena-prueba.exe`.replaceAll("/", "\\")); await wait(6000); t("el instalado sustituye al portable", ids().length === 1 && where().includes("instalado") && (await up())); if (!where().includes("instalado")) console.log("     ", where());
go(); await wait(3500); t("y el portable no sustituye al instalado", ids().length === 1 && where().includes("instalado"));
for (const i of ids()) process.kill(+i); await wait(500); process.exit();
