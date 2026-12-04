// Formatos españoles: moneda, peso, fecha y hora (RF-UI-03).
// Este módulo solo formatea y analiza texto; los cálculos viven en Rust.

const eur = new Intl.NumberFormat("es-ES", {
  style: "currency",
  currency: "EUR",
  minimumFractionDigits: 2,
  maximumFractionDigits: 2,
});

export function fmtMoney(cents) {
  const value = Number(cents || 0) / 100;
  return eur.format(value);
}

export function fmtMoneyPlain(cents) {
  const value = Number(cents || 0) / 100;
  return new Intl.NumberFormat("es-ES", {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  }).format(value);
}

export function fmtWeight(grams) {
  const value = Number(grams || 0) / 1000;
  return `${new Intl.NumberFormat("es-ES", {
    minimumFractionDigits: 3,
    maximumFractionDigits: 3,
  }).format(value)} kg`;
}

export function fmtQty(saleMode, qty) {
  return saleMode === "WEIGHT" ? fmtWeight(qty) : `${qty} ud.`;
}

export function fmtQtyShort(saleMode, qty) {
  return saleMode === "WEIGHT" ? fmtWeight(qty) : String(qty);
}

export function fmtPercent(bps) {
  return `${new Intl.NumberFormat("es-ES", { maximumFractionDigits: 2 }).format(
    Number(bps || 0) / 100,
  )} %`;
}

export function fmtDate(iso) {
  if (!iso) return "—";
  const d = new Date(iso.length === 10 ? `${iso}T00:00:00` : iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleDateString("es-ES", { day: "2-digit", month: "2-digit", year: "numeric" });
}

export function fmtTime(iso) {
  if (!iso) return "";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  return d.toLocaleTimeString("es-ES", { hour: "2-digit", minute: "2-digit", hour12: false });
}

export function fmtDateTime(iso) {
  if (!iso) return "—";
  return `${fmtDate(iso)} ${fmtTime(iso)}`;
}

export function todayIso() {
  const d = new Date();
  const pad = (n) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

export function addDaysIso(iso, days) {
  const d = new Date(`${iso}T00:00:00`);
  d.setDate(d.getDate() + days);
  return d.toISOString().slice(0, 10);
}

export function monthStartIso() {
  const d = new Date();
  const pad = (n) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-01`;
}

export function weekStartIso() {
  const d = new Date();
  const day = (d.getDay() + 6) % 7;
  d.setDate(d.getDate() - day);
  return d.toISOString().slice(0, 10);
}

export function quarterRangeIso() {
  const now = new Date();
  const q = Math.floor(now.getMonth() / 3);
  const start = new Date(now.getFullYear(), q * 3, 1);
  const end = new Date(now.getFullYear(), q * 3 + 3, 0);
  return [start.toISOString().slice(0, 10), end.toISOString().slice(0, 10)];
}

const AMOUNT_RE = /^-?\d{1,3}(\.\d{3})*(,\d{0,2})?$|^-?\d+(,\d{0,2})?$|^-?\d+(\.\d{0,2})?$/;

export function parseAmountToCents(text) {
  const raw = String(text ?? "").trim().replace(/\s|€/g, "");
  if (!raw) return null;
  if (!AMOUNT_RE.test(raw)) return null;
  let normalized = raw;
  if (raw.includes(",")) {
    normalized = raw.replace(/\./g, "").replace(",", ".");
  } else if (/\.\d{3}(\.|$)/.test(raw)) {
    normalized = raw.replace(/\./g, "");
  }
  const value = Number(normalized);
  if (!Number.isFinite(value)) return null;
  return Math.round(value * 100);
}

export function parseWeightToGrams(text) {
  const raw = String(text ?? "").trim().replace(/\s|kg/gi, "").replace(",", ".");
  if (!raw) return null;
  if (!/^\d+(\.\d{0,3})?$/.test(raw)) return null;
  const value = Number(raw);
  if (!Number.isFinite(value)) return null;
  return Math.round(value * 1000);
}

/** Formatea céntimos para un <input> editable: 1890 -> "18,90". */
export function centsToInput(cents) {
  return (Number(cents || 0) / 100).toFixed(2).replace(".", ",");
}

export function gramsToInput(grams) {
  return (Number(grams || 0) / 1000).toFixed(3).replace(".", ",");
}

export function initials(name) {
  const parts = String(name || "")
    .trim()
    .split(/\s+/)
    .filter(Boolean);
  if (parts.length === 0) return "?";
  return (parts[0][0] + (parts[1]?.[0] ?? "")).toUpperCase();
}

export function relativeDays(iso) {
  if (!iso) return "";
  const target = new Date(`${iso}T00:00:00`);
  const today = new Date(`${todayIso()}T00:00:00`);
  const diff = Math.round((target - today) / 86400000);
  return diff;
}
