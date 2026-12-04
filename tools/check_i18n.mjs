import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

const root = path.resolve(process.argv[2] || ".");
const srcDir = path.join(root, "src");

// Copia el diccionario a .mjs para poder importarlo desde Node.
const dictPath = path.join(srcDir, "i18n", "es.js");
const temp = path.join(root, "tools", "_es.mjs");
fs.writeFileSync(temp, fs.readFileSync(dictPath, "utf8"));
const { default: dict } = await import(pathToFileURL(temp).href);
fs.unlinkSync(temp);

const keys = new Set();
(function flatten(obj, prefix) {
  for (const [k, v] of Object.entries(obj)) {
    const full = prefix ? `${prefix}.${k}` : k;
    if (v && typeof v === "object") flatten(v, full);
    else keys.add(full);
  }
})(dict, "");

const files = [];
(function walk(dir) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) walk(full);
    else if (entry.name.endsWith(".js")) files.push(full);
  }
})(path.join(srcDir, "js"));

const missing = new Map();
const staticRe = /\bt\(\s*["']([a-zA-Z0-9_.]+)["']/g;
for (const file of files) {
  const text = fs.readFileSync(file, "utf8");
  let match;
  while ((match = staticRe.exec(text))) {
    const key = match[1];
    if (!keys.has(key)) {
      if (!missing.has(key)) missing.set(key, new Set());
      missing.get(key).add(path.relative(root, file));
    }
  }
}

const dynamic = [];
const dynRe = /\bt\(\s*`([^`]*)`/g;
for (const file of files) {
  const text = fs.readFileSync(file, "utf8");
  let match;
  while ((match = dynRe.exec(text))) {
    dynamic.push({ pattern: match[1], file: path.relative(root, file) });
  }
}

console.log(`Claves en el diccionario: ${keys.size}`);
console.log(`Claves estáticas usadas sin definir: ${missing.size}`);
for (const [key, where] of [...missing.entries()].sort()) {
  console.log(`  - ${key}  (${[...where].join(", ")})`);
}
console.log(`\nClaves dinámicas (revisar manualmente): ${dynamic.length}`);
for (const item of dynamic) console.log(`  - ${item.pattern}  (${item.file})`);
