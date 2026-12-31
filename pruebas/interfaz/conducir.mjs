// Conduce la app real por el protocolo de depuración de WebView2.
import { writeFileSync } from "node:fs";
export async function connect(port = +process.env.PUERTO || 9333) {
  let page;
  for (let i = 0; i < 60 && !page; i++) {
    try { page = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find((t) => t.type === "page"); } catch {}
    if (!page) await new Promise((r) => setTimeout(r, 250));
  }
  if (!page) throw new Error("la app no abre");
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((r) => (ws.onopen = r));
  let n = 0; const wait = new Map(); const errors = [];
  ws.onmessage = ({ data }) => { const m = JSON.parse(data);
    if (m.id) { wait.get(m.id)(m); wait.delete(m.id); }
    else if (m.method === "Runtime.exceptionThrown") errors.push(m.params.exceptionDetails.exception?.description ?? m.params.exceptionDetails.text);
    else if (m.method === "Log.entryAdded" && m.params.entry.level === "error") errors.push(m.params.entry.text); };
  ws.onclose = () => { for (const f of wait.values()) f({ result: { exceptionDetails: { exception: { description: "la ventana se ha cerrado" } } } }); };
  const send = (method, params = {}) => new Promise((r) => { wait.set(++n, r); ws.send(JSON.stringify({ id: n, method, params })); });
  await send("Runtime.enable"); await send("Log.enable"); await send("Page.enable");
  const js = async (expression, userGesture = false) => { const r = await send("Runtime.evaluate", { expression, userGesture, awaitPromise: true, returnByValue: true }); if (r.result.exceptionDetails) throw new Error(r.result.exceptionDetails.exception?.description); return r.result.result.value; };
  const until = async (cond, ms = 20000) => { const t = Date.now(); while (Date.now() - t < ms) { if (await js(`!!(${cond})`)) return; await new Promise((r) => setTimeout(r, 80)); } throw new Error("no llega: " + cond + "\n" + (await js("document.body.innerText")).slice(0, 800)); };
  const click = async (text) => { await js(`(()=>{const b=[...document.querySelectorAll('button')].filter(b=>b.offsetParent&&!b.disabled).find(b=>b.innerText.trim().startsWith(${JSON.stringify(text)}));if(!b)throw new Error('sin botón: '+${JSON.stringify(text)});b.click()})()`); };
  const shot = async (file) => { await new Promise((r) => setTimeout(r, 250)); const r = await send("Page.captureScreenshot", { format: "png" }); writeFileSync(file, Buffer.from(r.result.data, "base64")); };
  return { js, until, click, shot, send, errors, close: () => ws.close() };
}
/** Espera a que no quede nadie en ese puerto: el navegador de dentro tarda un poco más en irse. */
export async function free(port) {
  for (let i = 0; i < 100; i++) { try { await fetch(`http://127.0.0.1:${port}/json`); } catch { return; } await new Promise((r) => setTimeout(r, 100)); }
}
