// Captura una pantalla por CDP: node tools/shot.mjs <ruta> <salida.png>
import fs from "node:fs";

const endpoint = process.env.CDP_ENDPOINT || "http://127.0.0.1:9222";
const route = process.argv[2] || "dashboard";
const output = process.argv[3] || `tools/${route}.png`;
const targets = await (await fetch(`${endpoint}/json`)).json();
const page = targets.find((t) => t.type === "page");
if (!page) {
  console.error("No hay página CDP");
  process.exit(1);
}
const ws = new WebSocket(page.webSocketDebuggerUrl);
let id = 0;
const pending = new Map();
const errors = [];
ws.addEventListener("message", (event) => {
  const message = JSON.parse(event.data);
  if (message.id && pending.has(message.id)) {
    const { resolve, reject } = pending.get(message.id);
    pending.delete(message.id);
    if (message.error) reject(new Error(JSON.stringify(message.error)));
    else resolve(message.result);
    return;
  }
  if (message.method === "Runtime.exceptionThrown") {
    errors.push(message.params.exceptionDetails.exception?.description || message.params.exceptionDetails.text);
  }
  if (message.method === "Runtime.consoleAPICalled" && message.params.type === "error") {
    errors.push(message.params.args.map((a) => a.value ?? a.description ?? "").join(" "));
  }
});
const send = (method, params = {}) =>
  new Promise((resolve, reject) => {
    const messageId = ++id;
    pending.set(messageId, { resolve, reject });
    ws.send(JSON.stringify({ id: messageId, method, params }));
  });
await new Promise((resolve, reject) => {
  ws.addEventListener("open", resolve, { once: true });
  ws.addEventListener("error", reject, { once: true });
});
await send("Runtime.enable");
await send("Page.enable");
const evaluate = async (expression) => {
  const result = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true, userGesture: true });
  return result.result?.value;
};
await evaluate(`location.hash = '#/${route}'`);
await new Promise((r) => setTimeout(r, 2500));
const scroll = Number(process.argv[4] || 0);
if (scroll > 0) {
  await evaluate(`document.querySelector('#screen').scrollTop = ${scroll}`);
  await new Promise((r) => setTimeout(r, 400));
}
const info = await evaluate(`({
  hash: location.hash,
  h1: document.querySelector('#screen h1')?.textContent || null,
  innerWidth: window.innerWidth,
  innerHeight: window.innerHeight,
  scrollWidth: document.documentElement.scrollWidth,
  scrollHeight: document.documentElement.scrollHeight,
})`);
const shot = await send("Page.captureScreenshot", { format: "png", captureBeyondViewport: false });
fs.writeFileSync(output, Buffer.from(shot.data, "base64"));
console.log(JSON.stringify({ ...info, errors, output }, null, 2));
ws.close();
