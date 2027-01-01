import { connect } from "./conducir.mjs"; import { spawn, execFileSync } from "node:child_process"; import { mkdirSync, writeFileSync, existsSync, readdirSync, renameSync, openSync, writeSync, closeSync } from "node:fs"; import http from "node:http";
const S = process.argv[2], PORT = 9333, dir = `${S}/t${Date.now()}`, root = `${dir}/Bajadas`; mkdirSync(root, { recursive: true });
const win = (p) => p.replaceAll("/", "\\"), wait = (ms) => new Promise((r) => setTimeout(r, ms)); const year = new Date().getFullYear();
const t = (n, ok) => console.log(ok ? "ok   " : "MAL  ", n);
writeFileSync(root + "/vieja.png", "antes");
const env = { ...process.env, REFILE_DEMO: win(root), REFILE_DATOS: win(`${dir}/datos`), WEBVIEW2_USER_DATA_FOLDER: win(`${dir}/wv`), WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT} --disable-features=CalculateNativeWinOcclusion` };
const app = spawn(process.env.REFILE_EXE, [], { env, stdio: "inherit" }); const a = await connect(PORT);
const moved = async (n, to, from = Date.now(), max = 20000) => { while (Date.now() - from < max) { if (existsSync(`${root}/${to}/${n}`)) return (Date.now() - from) / 1000; await wait(25); } return null; };
const img = `Imágenes/${year}`;
let edge;
const png = Buffer.alloc(300000, 7);
const srv = http.createServer((q, r) => { const n = q.url.slice(1); if (!/\.png$/.test(n)) { r.setHeader("content-type", "text/html"); return r.end("<p>hola"); }
  r.writeHead(200, { "content-type": "image/png", "content-disposition": `attachment; filename="${n}"`, "content-length": png.length });
  if (n.startsWith("lenta")) { r.write(png.subarray(0, 100000)); setTimeout(() => { r.end(png.subarray(100000)); }, 4000); } else r.end(png); }).listen(9555, "127.0.0.1");
try {
  await a.until("document.querySelector('.archivo')"); await a.js("[...document.querySelectorAll('#fijos button')][2].click()"); await a.until("document.querySelector('.interruptor')");
  await a.js("document.querySelector('.interruptor').click()"); await wait(1500);
  await a.js("[...document.querySelectorAll('#lado button')].find(b=>b.innerText.trim()==='Demostración').click()"); await wait(1000);
  writeFileSync(root + "/suelta.png", "x"); let s = await moved("suelta.png", img); t(`llegada sin pistas: ${s} s`, s && s < 4.5);
  writeFileSync(root + "/marcada.png", "x"); writeFileSync(root + "/marcada.png:Zone.Identifier", "[ZoneTransfer]\r\nZoneId=3"); s = await moved("marcada.png", img); t(`con marca del navegador: ${s} s`, s && s < 2.5);
  // Escritura larga con el archivo abierto
  const f = openSync(root + "/larga.png", "w"); for (let i = 0; i < 12; i++) { writeSync(f, "trozo"); await wait(500); } t("abierta 6 s: no se toca", existsSync(root + "/larga.png")); closeSync(f); s = await moved("larga.png", img); t(`tras cerrarla: ${s} s`, s != null);
  // Navegador de verdad, sin ventana y con perfil propio
  mkdirSync(`${dir}/edge/Default`, { recursive: true }); writeFileSync(`${dir}/edge/Default/Preferences`, JSON.stringify({ download: { default_directory: win(root), prompt_for_download: false }, savefile: { default_directory: win(root) } }));
  edge = spawn("C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe", ["--headless=new", `--user-data-dir=${win(dir + "/edge")}`, "--remote-debugging-port=9444", "--no-first-run", "http://127.0.0.1:9555/"], { stdio: "ignore" });
  const b = await connect(9444); await wait(1000);
  for (const n of ["rapida.png", "lenta.png"]) {
    await b.send("Page.navigate", { url: `http://127.0.0.1:9555/${n}.html` }); await wait(800);
    await b.js(`{const l=document.createElement('a');l.href='/${n}';l.download='';document.body.append(l);l.click()}`, true);
    let first = null, partial = false, zone = null; const t0 = Date.now(); let ok = null;
    while (Date.now() - t0 < 25000) { const l = readdirSync(root); if (l.some((x) => /crdownload$/.test(x))) partial = true;
      if (!first && l.includes(n)) { first = Date.now(); } if (l.includes(n)) zone ??= existsSync(`${root}/${n}:Zone.Identifier`);
      if (existsSync(`${root}/${img}/${n}`)) { ok = (Date.now() - (first ?? t0)) / 1000; break; } await wait(15); }
    t(`Edge ${n}: ${ok} s después de terminar (provisional visto: ${partial}, marca: ${zone})`, ok != null && ok < 4);
  }
  t("la vieja sigue", existsSync(root + "/vieja.png")); console.log("quedan", readdirSync(root));
  await wait(600); t("avisa", await a.js("document.getElementById('brindis').innerText.includes('lenta.png')"));
} catch (e) { console.log("FALLO", e.message, readdirSync(root)); }
console.log("consola:", a.errors); edge?.kill(); app.kill(); srv.close(); process.exit();
