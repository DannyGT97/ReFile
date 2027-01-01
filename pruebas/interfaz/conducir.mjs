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
/** Busca botones tapados, cortados o fuera de la ventana. Devuelve la lista de lo que esté mal. */
export const look = `(() => {
  const inside = document.querySelector(".menu") ?? [...document.querySelectorAll("dialog[open]")].at(-1) ?? document.body, out = [];
  const shown = (e) => { const r = e.getBoundingClientRect(), s = getComputedStyle(e); return r.width > 2 && r.height > 2 && s.visibility !== "hidden" && s.opacity !== "0" && r.bottom > 0 && r.top < innerHeight; };
  const name = (e) => (e.innerText || e.getAttribute("aria-label") || e.title || e.type || e.tagName).trim().replace(/\\s+/g, " ").slice(0, 40);
  const all = [...inside.querySelectorAll("button, input, select, a")].filter(shown);
  for (const e of all) {
    const r = e.getBoundingClientRect(); let box = r, p = e.parentElement; // lo que se ve de él, descontando lo que recortan los de fuera
    let [l, tp, rt, b] = [r.left, r.top, r.right, r.bottom], scrolls = false;
    for (; p; p = p.parentElement) { const s = getComputedStyle(p); if (s.overflowX !== "visible" || s.overflowY !== "visible") { const q = p.getBoundingClientRect(); if (/auto|scroll/.test(s.overflowY + s.overflowX)) scrolls = true; l = Math.max(l, q.left); tp = Math.max(tp, q.top); rt = Math.min(rt, q.right); b = Math.min(b, q.bottom); } }
    // Lo que pasa por debajo de una barra fija al desplazarse no está tapado: basta con desplazarse.
    for (const bar of e.closest(".vista")?.querySelectorAll(".mando, .titulos") ?? []) if (getComputedStyle(bar).position === "sticky" && !bar.contains(e)) { const q = bar.getBoundingClientRect(); scrolls = true; if (bar.matches(".mando")) b = Math.min(b, q.top); else if (q.top <= tp + 2) tp = Math.max(tp, q.bottom); }
    if (rt - l < 3 || b - tp < 3) { if (!scrolls) out.push("cortado del todo: " + name(e)); continue; }
    if (!scrolls && (r.right > innerWidth + 1 || r.left < -1 || r.bottom > innerHeight + 1)) out.push("se sale: " + name(e));
    // Se mira el centro y las cuatro esquinas de lo visible: ahí tiene que estar él y no otra cosa.
    const dx = Math.min(8, (rt - l) / 4), dy = Math.min(6, (b - tp) / 4);
    for (const [x, y] of [[(l + rt) / 2, (tp + b) / 2], [l + dx, tp + dy], [rt - dx, tp + dy], [l + dx, b - dy], [rt - dx, b - dy]]) { const hit = document.elementFromPoint(x, y); if (hit && hit !== e && !e.contains(hit) && !hit.contains(e) && !hit.closest("label")?.contains(e)) { out.push("tapado: " + name(e) + " por " + (hit.id || hit.className || hit.tagName)); break; } }
    if (e.tagName === "BUTTON" && e.scrollWidth > e.clientWidth + 2 && getComputedStyle(e).textOverflow !== "ellipsis" && ![...e.querySelectorAll("*")].some((x) => getComputedStyle(x).textOverflow === "ellipsis")) out.push("texto cortado: " + name(e));
  }
  const toast = document.getElementById("brindis"); if (!toast.hidden) { const q = toast.getBoundingClientRect(); for (const e of [...document.querySelectorAll(".mando button, .pie, .herramientas button")].filter(shown)) { const r = e.getBoundingClientRect(); if (r.left < q.right && r.right > q.left && r.top < q.bottom && r.bottom > q.top) out.push("el aviso pisa: " + name(e)); } }
  return [...new Set(out)]; })()`;
/** Lo que se queda corto pudiendo llenar el ancho de la pantalla: tarjetas, avisos y textos. */
export const narrow = `[...document.querySelectorAll(".ajustes > *, .tarjeta > .aviso, .cabeza > p, .solo, .solo > p, .ajuste .que > p")].filter((e) => e.offsetParent).filter((e) => { const p = e.parentElement, s = getComputedStyle(p); return p.clientWidth - parseFloat(s.paddingLeft) - parseFloat(s.paddingRight) - e.getBoundingClientRect().width > 2; }).map((e) => (e.className || e.tagName) + ": " + e.innerText.trim().slice(0, 40))`;
