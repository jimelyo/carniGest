import { t } from "./i18n.js";
import { icon } from "./icons.js";
import { store } from "./store.js";
import { loadingBlock, pageHeader, toast } from "./ui.js";

import * as dashboard from "./screens/dashboard.js";
import * as pos from "./screens/pos.js";
import * as cash from "./screens/cash.js";
import * as invoices from "./screens/invoices.js";
import * as products from "./screens/products.js";
import * as stock from "./screens/stock.js";
import * as purchases from "./screens/purchases.js";
import * as suppliers from "./screens/suppliers.js";
import * as customers from "./screens/customers.js";
import * as expenses from "./screens/expenses.js";
import * as reports from "./screens/reports.js";
import * as traceability from "./screens/traceability.js";
import * as settings from "./screens/settings.js";
import * as users from "./screens/users.js";
import * as audit from "./screens/audit.js";
import * as backup from "./screens/backup.js";
import * as verifactu from "./screens/verifactu.js";

export const ROUTES = [
  { id: "dashboard", titleKey: "nav.home", icon: "home", roles: ["ADMIN", "ENCARGADO", "CAJERO"], screen: dashboard, group: "salesGroup" },
  { id: "pos", titleKey: "nav.pos", icon: "pos", roles: ["ADMIN", "ENCARGADO", "CAJERO"], screen: pos, group: "salesGroup" },
  { id: "cash", titleKey: "nav.cash", icon: "cash", roles: ["ADMIN", "ENCARGADO", "CAJERO"], screen: cash, group: "salesGroup" },
  { id: "invoices", titleKey: "nav.invoices", icon: "receipt", roles: ["ADMIN", "ENCARGADO"], screen: invoices, group: "salesGroup" },
  { id: "products", titleKey: "nav.products", icon: "box", roles: ["ADMIN", "ENCARGADO"], screen: products, group: "stockGroup" },
  { id: "stock", titleKey: "nav.stock", icon: "layers", roles: ["ADMIN", "ENCARGADO", "CAJERO"], screen: stock, group: "stockGroup" },
  { id: "purchases", titleKey: "nav.purchases", icon: "truck", roles: ["ADMIN", "ENCARGADO"], screen: purchases, group: "stockGroup" },
  { id: "suppliers", titleKey: "nav.suppliers", icon: "package", roles: ["ADMIN", "ENCARGADO"], screen: suppliers, group: "stockGroup" },
  { id: "customers", titleKey: "nav.customers", icon: "users", roles: ["ADMIN", "ENCARGADO", "CAJERO"], screen: customers, group: "peopleGroup" },
  { id: "expenses", titleKey: "nav.expenses", icon: "receipt", roles: ["ADMIN", "ENCARGADO"], screen: expenses, group: "peopleGroup" },
  { id: "reports", titleKey: "nav.reports", icon: "chart", roles: ["ADMIN", "ENCARGADO"], screen: reports, group: "peopleGroup" },
  { id: "traceability", titleKey: "nav.traceability", icon: "search", roles: ["ADMIN", "ENCARGADO", "CAJERO"], screen: traceability, group: "peopleGroup" },
  { id: "settings", titleKey: "nav.settings", icon: "settings", roles: ["ADMIN"], screen: settings, group: "adminGroup" },
  { id: "users", titleKey: "nav.users", icon: "shield", roles: ["ADMIN"], screen: users, group: "adminGroup" },
  { id: "verifactu", titleKey: "nav.verifactu", icon: "receipt", roles: ["ADMIN"], screen: verifactu, group: "adminGroup" },
  { id: "audit", titleKey: "nav.audit", icon: "clipboard", roles: ["ADMIN"], screen: audit, group: "adminGroup" },
  { id: "backup", titleKey: "nav.backups", icon: "database", roles: ["ADMIN"], screen: backup, group: "adminGroup" },
];

let cleanup = null;
let currentId = null;
let navigating = false;

export function allowed(route) {
  const role = store.session?.role;
  if (!role) return false;
  if (route.id === "users" || route.id === "settings") return role === "ADMIN";
  if (role === "ADMIN") return true;
  // El rol sigue siendo el techo y la lista de módulos del usuario la selección efectiva.
  const modules = store.session?.navSections;
  if (!Array.isArray(modules)) return route.roles.includes(role);
  return route.roles.includes(role) && modules.includes(route.id);
}

export function canAccess(id) {
  const route = ROUTES.find((r) => r.id === id);
  return route ? allowed(route) : false;
}

export function renderNav() {
  const nav = document.getElementById("nav");
  nav.innerHTML = "";
  let lastGroup = null;
  for (const route of ROUTES) {
    if (!allowed(route)) continue;
    if (route.group !== lastGroup) {
      lastGroup = route.group;
      nav.appendChild(
        Object.assign(document.createElement("div"), {
          className: "nav-group-label",
          textContent: t(`nav.${route.group}`),
        }),
      );
    }
    const link = document.createElement("a");
    link.className = "nav-link";
    link.href = `#/${route.id}`;
    link.dataset.route = route.id;
    link.append(icon(route.icon, 18));
    const label = document.createElement("span");
    label.textContent = t(route.titleKey);
    link.appendChild(label);
    if (route.id === "stock") {
      const badge = document.createElement("span");
      badge.className = "nav-badge";
      badge.id = "nav-stock-badge";
      badge.hidden = true;
      link.appendChild(badge);
    }
    nav.appendChild(link);
  }
  setActiveNav(currentId || "dashboard");
}

export function setActiveNav(id) {
  document.querySelectorAll(".nav-link").forEach((link) => {
    const active = link.dataset.route === id;
    link.classList.toggle("active", active);
    if (active) link.setAttribute("aria-current", "page");
    else link.removeAttribute("aria-current");
  });
}

export function navigate(id, { replace = false } = {}) {
  const target = `#/${id}`;
  if (location.hash === target) {
    renderRoute();
    return;
  }
  if (replace) {
    history.replaceState(null, "", target);
    renderRoute();
  } else {
    location.hash = target;
  }
}

export async function renderRoute() {
  if (navigating) return;
  navigating = true;
  try {
    const raw = location.hash.replace(/^#\/?/, "");
    const [id] = raw.split("?");
    const route = ROUTES.find((r) => r.id === id) || ROUTES[0];
    if (!allowed(route)) {
      toast(t("common.notPermitted"), { type: "warning" });
      navigate("dashboard", { replace: true });
      return;
    }
    currentId = route.id;
    setActiveNav(route.id);
    const title = document.getElementById("topbar-title");
    if (title) title.textContent = t(route.titleKey);

    const main = document.getElementById("screen");
    if (cleanup) {
      try {
        cleanup();
      } catch (error) {
        console.warn("Error al limpiar la pantalla anterior", error);
      }
      cleanup = null;
    }
    main.innerHTML = "";
    main.scrollTop = 0;
    main.appendChild(loadingBlock());
    main.setAttribute("aria-busy", "true");

    const result = await route.screen.render(main);
    cleanup = typeof result === "function" ? result : null;
    main.setAttribute("aria-busy", "false");
    main.focus({ preventScroll: true });
  } catch (error) {
    console.error(error);
    const main = document.getElementById("screen");
    main.innerHTML = "";
    main.appendChild(
      pageHeader(t("common.error"), null, null),
    );
    main.appendChild(
      Object.assign(document.createElement("div"), {
        className: "notice danger",
        textContent: error?.message || t("common.unexpectedError"),
      }),
    );
  } finally {
    navigating = false;
  }
}

export function currentRoute() {
  return currentId;
}
