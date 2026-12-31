// Dice lo que se ve en un ReFile abierto con el puerto de depuración: node pruebas/ventana.mjs <puerto>
const port = process.argv[2];
let page;
for (let i = 0; i < 60 && !page; i++) {
  try { page = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find((t) => t.type === "page"); } catch {}
  if (!page) await new Promise((r) => setTimeout(r, 500));
}
if (!page) { console.log("sin ventana"); process.exit(1); }
await new Promise((r) => setTimeout(r, 2500));
const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((r) => (ws.onopen = r));
ws.onmessage = ({ data }) => { console.log(JSON.parse(data).result.result.value); process.exit(); };
ws.send(JSON.stringify({ id: 1, method: "Runtime.evaluate", params: { returnByValue: true, expression: "[...document.querySelectorAll('.pestana')].map(p=>p.innerText.trim()).join(' | ')+' >> '+(document.querySelector('.migas')?.innerText??'').replace(/\\s+/g,' ')+' >> '+[...document.querySelectorAll('.archivo[aria-selected=true] .nombre')].map(e=>e.innerText).join()" } }));
