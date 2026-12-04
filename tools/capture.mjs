// Captura el estado actual de la página: node tools/capture.mjs salida.png
import fs from "node:fs";
const endpoint = process.env.CDP_ENDPOINT || "http://127.0.0.1:9222";
const output = process.argv[2] || "tools/capture.png";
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
const shot = await send("Page.captureScreenshot", { format: "png" });
fs.writeFileSync(output, Buffer.from(shot.data, "base64"));
console.log(output);
ws.close();
