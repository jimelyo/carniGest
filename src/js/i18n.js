import es from "../i18n/es.js";

const dictionaries = { es };
let current = "es";

export function setLanguage(lang) {
  if (dictionaries[lang]) current = lang;
  document.documentElement.lang = current;
}

export function t(key, vars = {}) {
  const parts = String(key).split(".");
  let value = dictionaries[current];
  for (const part of parts) {
    value = value?.[part];
    if (value === undefined) break;
  }
  if (value === undefined) {
    console.warn(`[i18n] Falta la clave: ${key}`);
    return key;
  }
  if (typeof value !== "string") return value;
  return value.replace(/\{(\w+)\}/g, (_, name) =>
    vars[name] !== undefined ? String(vars[name]) : `{${name}}`,
  );
}

export function tOr(key, fallback) {
  const value = t(key);
  return value === key ? fallback : value;
}

export function currentLanguage() {
  return current;
}
