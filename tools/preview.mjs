// Renderiza una vista previa del ticket con QR y la captura.
import fs from "node:fs";

const endpoint = process.env.CDP_ENDPOINT || "http://127.0.0.1:9222";
const saleId = Number(process.argv[2] || 1);
const output = process.argv[3] || "tools/ticket-preview.png";
const targets = await (await fetch(`${endpoint}/json`)).json();
const page = targets.find((t) => t.type === "page");
if (!page) process.exit(1);
const ws = new WebSocket(page.webSocketDebuggerUrl);
let id = 0;
const pending = new Map();
ws.addEventListener("message", (event) => {
  const message = JSON.parse(event.data);
  if (message.id && pending.has(message.id)) {
    const { resolve, reject } = pending.get(message.id);
    pending.delete(message.id);
    if (message.error) reject(new Error(JSON.stringify(message.error)));
    else resolve(message.result);
  }
});
const send = (method, params = {}) =>
  new Promise((resolve, reject) => {
    const messageId = ++id;
    pending.set(messageId, { resolve, reject });
    ws.send(JSON.stringify({ id: messageId, method, params }));
  });
await new Promise((resolve) => ws.addEventListener("open", resolve, { once: true }));
const expression = `(async () => {
  const m = await import('./js/ticket.js');
  const sale = await window.__TAURI_INTERNALS__.invoke('get_sale', { id: ${saleId} });
  const qr = await window.__TAURI_INTERNALS__.invoke('verifactu_qr_svg', { saleId: ${saleId} });
  const settings = await window.__TAURI_INTERNALS__.invoke('get_settings');
  const html = m.ticketHtml(sale, settings, qr);
  const host = document.createElement('div');
  host.id = 'ticket-preview';
  host.style.cssText = 'position:fixed;inset:0;background:#eef2f0;z-index:99999;overflow:auto;padding:20px;display:flex;justify-content:center;align-items:flex-start';
  const sheet = document.createElement('div');
  sheet.style.cssText = 'background:#fff;padding:10px';
  sheet.innerHTML = html;
  host.appendChild(sheet);
  document.body.appendChild(host);
  return 'ok';
})()`;
const result = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
if (result.exceptionDetails) {
  console.error(JSON.stringify(result.exceptionDetails, null, 2));
  process.exit(1);
}
await new Promise((r) => setTimeout(r, 600));
const shot = await send("Page.captureScreenshot", { format: "png" });
fs.writeFileSync(output, Buffer.from(shot.data, "base64"));
await send("Runtime.evaluate", { expression: "document.getElementById('ticket-preview')?.remove()" });
console.log(output);
ws.close();
