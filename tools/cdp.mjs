// Pequeño cliente CDP para evaluar JavaScript en la ventana de CarniGest.
// Uso: node tools/cdp.mjs "expresión JS"
const endpoint = process.env.CDP_ENDPOINT || "http://127.0.0.1:9222";
const expression = process.argv[2] || "1+1";

const targets = await (await fetch(`${endpoint}/json`)).json();
const page = targets.find((t) => t.type === "page");
if (!page) {
  console.error("No hay ninguna página disponible");
  process.exit(1);
}

const ws = new WebSocket(page.webSocketDebuggerUrl);
let id = 0;
const pending = new Map();

function send(method, params = {}) {
  return new Promise((resolve, reject) => {
    const messageId = ++id;
    pending.set(messageId, { resolve, reject });
    ws.send(JSON.stringify({ id: messageId, method, params }));
  });
}

ws.addEventListener("message", (event) => {
  const message = JSON.parse(event.data);
  if (message.id && pending.has(message.id)) {
    const { resolve, reject } = pending.get(message.id);
    pending.delete(message.id);
    if (message.error) reject(new Error(JSON.stringify(message.error)));
    else resolve(message.result);
  }
});

await new Promise((resolve, reject) => {
  ws.addEventListener("open", resolve, { once: true });
  ws.addEventListener("error", reject, { once: true });
});

await send("Runtime.enable");
const result = await send("Runtime.evaluate", {
  expression,
  awaitPromise: true,
  returnByValue: true,
  userGesture: true,
});

if (result.exceptionDetails) {
  console.error(
    "EXCEPCIÓN:",
    result.exceptionDetails.exception?.description ||
      result.exceptionDetails.text,
  );
  process.exit(2);
}
console.log(JSON.stringify(result.result.value, null, 2));
ws.close();
