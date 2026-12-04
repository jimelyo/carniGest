// Auditoría visual y de errores de todas las pantallas mediante CDP.
// Uso: node tools/qa.mjs [carpeta-salida]
import fs from "node:fs";
import path from "node:path";

const endpoint = process.env.CDP_ENDPOINT || "http://127.0.0.1:9222";
const outDir = process.argv[2] || "tools/qa";
fs.mkdirSync(outDir, { recursive: true });

const targets = await (await fetch(`${endpoint}/json`)).json();
const page = targets.find((t) => t.type === "page");
if (!page) {
  console.error("No hay página CDP");
  process.exit(1);
}

const ws = new WebSocket(page.webSocketDebuggerUrl);
let id = 0;
const pending = new Map();
const consoleErrors = [];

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
    const detail = message.params.exceptionDetails;
    consoleErrors.push(detail.exception?.description || detail.text);
  }
  if (message.method === "Runtime.consoleAPICalled" && message.params.type === "error") {
    consoleErrors.push(
      message.params.args.map((a) => a.value ?? a.description ?? "").join(" "),
    );
  }
});

function send(method, params = {}) {
  return new Promise((resolve, reject) => {
    const messageId = ++id;
    pending.set(messageId, { resolve, reject });
    ws.send(JSON.stringify({ id: messageId, method, params }));
  });
}

await new Promise((resolve, reject) => {
  ws.addEventListener("open", resolve, { once: true });
  ws.addEventListener("error", reject, { once: true });
});

await send("Runtime.enable");
await send("Page.enable");

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function evaluate(expression) {
  const result = await send("Runtime.evaluate", {
    expression,
    awaitPromise: true,
    returnByValue: true,
    userGesture: true,
  });
  if (result.exceptionDetails) {
    return { __exception: result.exceptionDetails.exception?.description || "error" };
  }
  return result.result.value;
}

const routes = [
  "dashboard",
  "pos",
  "cash",
  "products",
  "stock",
  "purchases",
  "suppliers",
  "customers",
  "expenses",
  "reports",
  "traceability",
  "settings",
  "users",
  "audit",
  "backup",
];

const summary = [];
for (const route of routes) {
  consoleErrors.length = 0;
  await evaluate(`location.hash = '#/${route}'`);
  await sleep(1800);
  const info = await evaluate(`(() => ({
    route: location.hash,
    h1: document.querySelector('#screen h1')?.textContent || null,
    errorNotice: document.querySelector('#screen .notice.danger')?.textContent?.trim() || null,
    overflowX: document.documentElement.scrollWidth > window.innerWidth,
    scrollWidth: document.documentElement.scrollWidth,
    innerWidth: window.innerWidth,
    rows: document.querySelectorAll('#screen table tbody tr').length,
  }))()`);
  const shot = await send("Page.captureScreenshot", { format: "png" });
  const file = path.join(outDir, `${route}.png`);
  fs.writeFileSync(file, Buffer.from(shot.data, "base64"));
  summary.push({
    route,
    ...info,
    errors: [...consoleErrors],
    screenshot: file,
  });
}

console.log(JSON.stringify(summary, null, 2));
ws.close();
