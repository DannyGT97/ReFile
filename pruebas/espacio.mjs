/* Espacio de pruebas: node pruebas/espacio.mjs [parte del nombre…] [--conservar] [--juntas N]
Abre un ReFile aparte (carpetas, ajustes, registro y papelera filtrados, otra identidad), con la ventana fuera
de la pantalla y sin foco, pasa todo lo de pruebas/interfaz y borra lo suyo. No toca el ReFile instalado.
Con --conservar deja los datos, las capturas y la traza de tiempos para mirarlos. */
import { spawn, execFileSync } from "node:child_process";
import { mkdirSync, readdirSync, rmSync, existsSync, readFileSync, copyFileSync, realpathSync } from "node:fs";
import { tmpdir } from "node:os"; import { join, resolve } from "node:path"; import { fileURLToPath } from "node:url";
const here = fileURLToPath(new URL(".", import.meta.url)), project = resolve(here, ".."), args = process.argv.slice(2);
const keep = args.includes("--conservar"), at = args.indexOf("--juntas"), together = at < 0 ? 3 : +args.splice(at, 2)[1], wanted = args.filter((a) => !a.startsWith("--"));
console.log("Compilando la versión de pruebas"); execFileSync("cargo", ["build", "-p", "refile", "--bin", "refile", "--example", "recado"], { cwd: project, stdio: ["ignore", "ignore", "inherit"] });
// Con el nombre completo: en GitHub la carpeta temporal viene con el corto (RUNNER~1) y la papelera usa el otro.
const base = join(realpathSync.native(tmpdir()), `refile-espacio-${process.pid}`).replaceAll("\\", "/"); mkdirSync(`${base}/shots`, { recursive: true });
// Una copia: así se puede seguir compilando mientras se prueba.
const exe = `${base}/refile-prueba.exe`, errand = `${base}/recado.exe`; copyFileSync(`${project}/target/debug/refile.exe`, exe); copyFileSync(`${project}/target/debug/examples/recado.exe`, errand);
const all = readdirSync(`${here}/interfaz`).filter((f) => /^\d.*\.mjs$/.test(f)).sort().filter((f) => !wanted.length || wanted.some((w) => f.includes(w)));
// Las que miden o comparten la identidad de pruebas van solas: juntas se estorban.
const alone = (f) => /^\/\/ sola/m.test(readFileSync(`${here}/interfaz/${f}`, "utf8")); let bad = 0, port = 9500;
const ps = (code) => execFileSync("powershell", ["-NoProfile", "-Command", code], { encoding: "utf8" });
/** Cierra solo lo que ha salido de este espacio. */
const sweep = (n = process.pid) => ps(`Get-CimInstance Win32_Process | Where-Object { ($_.Name -eq 'refile-prueba.exe' -and $_.ExecutablePath -like '*\\refile-espacio-${n}\\*') -or ($_.Name -eq 'msedgewebview2.exe' -and $_.CommandLine -like '*refile-espacio-${n}[\\/]*') } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }`);
/** Lo que mandó a la papelera el espacio `n`: solo lo que salió de su carpeta. */
const unbin = (n = process.pid) => ps(`foreach ($i in @((New-Object -ComObject Shell.Application).Namespace(10).Items())) { if ($i.ExtendedProperty('System.Recycle.DeletedFrom') -like '*\\refile-espacio-${n}\\*') { $r = $i.Path; Remove-Item -LiteralPath (Join-Path (Split-Path $r) ((Split-Path $r -Leaf) -replace '^\\$R', '$I')) -Force; Remove-Item -LiteralPath $r -Recurse -Force } }`);
async function erase(dir) { for (let i = 0; i < 20 && existsSync(dir); i++) { try { rmSync(dir, { recursive: true, force: true }); } catch { await new Promise((r) => setTimeout(r, 500)); } } }
// Restos de otra pasada que se cortó a medias. Los de una que siga en marcha no se tocan.
for (const d of readdirSync(tmpdir())) { const n = /^refile-espacio-(\d+)$/.exec(d)?.[1]; if (!n || +n === process.pid) continue; try { process.kill(+n, 0); } catch { sweep(n); unbin(n); await erase(join(tmpdir(), d)); } }
const again = [];
function run(file, second = false) {
  const dir = `${base}/${file.slice(0, 2)}${second ? "b" : ""}`, start = Date.now(); mkdirSync(`${dir}/shots`, { recursive: true });
  return new Promise((done) => {
    let out = ""; const p = spawn(process.execPath, [`${here}/interfaz/${file}`, dir], { env: { ...process.env, PUERTO: String(++port), REFILE_IDIOMA: "es", REFILE_EXE: exe, REFILE_RECADO: errand, REFILE_TRAZA: `${dir}/traza.txt` } });
    p.stdout.on("data", (d) => (out += d)); p.stderr.on("data", (d) => (out += d)); const late = setTimeout(() => { out += "\nMAL   no acaba en 150 s"; p.kill(); }, 150000);
    p.on("close", (code) => { clearTimeout(late); const ok = (out.match(/^ok/gm) ?? []).length, wrong = !ok || code || /^\s*(MAL|FALLO)|Error:/m.test(out.replace(/fallo de prueba/g, "").replace(/'Error: \\n/g, "")); if (wrong) second ? bad++ : again.push(file);
      console.log(`${wrong ? (second ? "MAL  " : "duda ") : "ok   "} ${file.padEnd(28)} ${String(ok).padStart(3)} comprobaciones, ${((Date.now() - start) / 1000).toFixed(0)} s`); for (const l of out.split(/\r?\n/)) if (wrong ? l.trim() : /^ {6}/.test(l)) console.log(`      ${l.trim().slice(0, 400)}`); done(); });
  });
}
try {
  const queue = all.filter((f) => !alone(f)); await Promise.all(Array.from({ length: together }, async () => { while (queue.length) await run(queue.shift()); })); sweep();
  for (const f of all.filter(alone)) { await run(f); sweep(); }
  // Un equipo ocupado puede hacer fallar una prueba buena. Se repite sola una vez; si vuelve a fallar, es un fallo.
  if (again.length) console.log(`Se repiten: ${again.join(", ")}`); for (const f of again) { await run(f, true); sweep(); }
} finally {
  sweep(); try { execFileSync("reg", ["delete", "HKCU\\Software\\ReFilePrueba", "/f"], { stdio: "ignore" }); } catch {}
  unbin();
  if (keep) console.log(`Se queda en ${base}`); else await erase(base);
}
console.log(bad ? `${bad} de ${all.length} mal` : `Todo bien: ${all.length} grupos`); process.exit(bad ? 1 : 0);
