import { api } from "./api.js";
import { t } from "./i18n.js";

// Estado compartido de la interfaz (sesión, ajustes y caja).
export const store = {
  session: null,
  settings: {},
  cash: { open: false, session: null, expectedCents: 0 },
  info: null,
  listeners: new Set(),

  on(fn) {
    this.listeners.add(fn);
    return () => this.listeners.delete(fn);
  },

  emit() {
    for (const fn of this.listeners) fn(this);
  },

  async load() {
    this.info = await api.appInfo();
    this.settings = await api.settings();
    this.session = this.info.session;
    this.applyTheme();
    try {
      this.cash = await api.cashStatus();
    } catch {
      this.cash = { open: false, session: null, expectedCents: 0 };
    }
    this.emit();
  },

  async refreshCash() {
    this.cash = await api.cashStatus();
    this.emit();
    return this.cash;
  },

  applyTheme() {
    const theme = this.settings.theme;
    document.documentElement.dataset.theme = ["green", "blue", "red"].includes(theme)
      ? theme
      : "green";
    document.documentElement.dataset.font =
      this.settings.font_scale === "large" ? "large" : "normal";
  },

  isAdmin() {
    return this.session?.role === "ADMIN";
  },

  canManage() {
    return this.session?.role === "ADMIN" || this.session?.role === "ENCARGADO";
  },

  businessName() {
    return this.settings.business_name?.trim() || t("app.defaultBusinessName");
  },

  get(key, fallback = "") {
    const value = this.settings[key];
    return value === undefined || value === "" ? fallback : value;
  },

  num(key, fallback = 0) {
    const value = Number(this.settings[key]);
    return Number.isFinite(value) ? value : fallback;
  },

  bool(key, fallback = false) {
    const value = this.settings[key];
    if (value === undefined) return fallback;
    return value === "1" || value === "true";
  },
};
