// Componentes de interfaz reutilizables (sin frameworks ni dependencias).
import { icon } from "./icons.js";
import { t } from "./i18n.js";

// ---------------------------------------------------------------------------
// Construcción de DOM
// ---------------------------------------------------------------------------

export function h(tag, props = {}, ...children) {
  const el = document.createElement(tag);
  for (const [key, value] of Object.entries(props || {})) {
    if (value === null || value === undefined || value === false) continue;
    if (key === "class" || key === "className") el.className = value;
    else if (key === "text") el.textContent = value;
    else if (key === "dataset") Object.assign(el.dataset, value);
    else if (key === "style" && typeof value === "object") Object.assign(el.style, value);
    else if (key.startsWith("on") && typeof value === "function") {
      el.addEventListener(key.slice(2).toLowerCase(), value);
    } else if (key === "value") el.value = value;
    else if (key === "checked" || key === "disabled" || key === "selected") {
      el[key] = Boolean(value);
    } else if (key === "html") {
      el.innerHTML = value; // solo con contenido propio ya escapado
    } else {
      el.setAttribute(key, value === true ? "" : String(value));
    }
  }
  append(el, children);
  return el;
}

export function append(el, children) {
  for (const child of children.flat(Infinity)) {
    if (child === null || child === undefined || child === false) continue;
    el.appendChild(child instanceof Node ? child : document.createTextNode(String(child)));
  }
  return el;
}

export function clear(el) {
  while (el.firstChild) el.removeChild(el.firstChild);
  return el;
}

export function esc(value) {
  return String(value ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}

export const iconEl = icon;

// ---------------------------------------------------------------------------
// Avisos flotantes
// ---------------------------------------------------------------------------

export function toast(message, opts = {}) {
  const { type = "info", title = "", duration = 4200 } = opts;
  const container = document.getElementById("toasts");
  if (!container) return;
  const el = h(
    "div",
    { class: `toast ${type}`, role: "status" },
    icon(type === "success" ? "check" : type === "error" ? "alert" : type === "warning" ? "alert" : "info", 18),
    h(
      "div",
      {},
      title ? h("strong", { text: title }) : null,
      h("div", { class: "toast-msg", text: message }),
    ),
    h("button", {
      class: "btn btn-ghost btn-sm",
      type: "button",
      "aria-label": t("common.close"),
      onclick: () => el.remove(),
    }),
  );
  el.querySelector("button").appendChild(icon("close", 14));
  container.appendChild(el);
  if (duration > 0) {
    setTimeout(() => el.remove(), duration);
  }
}

export function errorToast(error) {
  toast(error?.message || t("common.unexpectedError"), { type: "error", title: t("common.error") });
}

// ---------------------------------------------------------------------------
// Diálogos
// ---------------------------------------------------------------------------

export function openModal({ title, subtitle, width = "", body, footer, onClose }) {
  const dialog = h("dialog", { class: `modal ${width}` });
  const head = h(
    "div",
    { class: "modal-head" },
    h("div", {}, h("h2", { text: title }), subtitle ? h("div", { class: "sub", text: subtitle }) : null),
    h(
      "button",
      {
        class: "btn btn-ghost btn-icon modal-close",
        type: "button",
        "aria-label": t("common.close"),
        onclick: () => close(),
      },
      icon("close", 18),
    ),
  );
  const bodyEl = h("div", { class: "modal-body" }, body);
  const footEl = footer ? h("div", { class: "modal-foot" }, footer) : null;
  dialog.append(head, bodyEl, footEl || "");
  document.getElementById("modal-root").appendChild(dialog);
  dialog.addEventListener("close", () => {
    dialog.remove();
    onClose?.();
  });
  dialog.showModal();
  requestAnimationFrame(() => {
    const first = dialog.querySelector("input, select, textarea, button.btn-primary, button");
    first?.focus();
  });
  function close() {
    if (dialog.open) dialog.close();
  }
  return { dialog, body: bodyEl, footer: footEl, close };
}

export function confirmAction({
  title,
  message,
  confirmText = t("common.confirm"),
  cancelText = t("common.cancel"),
  danger = false,
}) {
  return new Promise((resolve) => {
    let accepted = false;
    const modal = openModal({
      title,
      width: "narrow",
      body: h("p", { text: message, style: { lineHeight: "1.55" } }),
      footer: [
        h("button", {
          class: "btn",
          type: "button",
          text: cancelText,
          onclick: () => modal.close(),
        }),
        h("button", {
          class: `btn ${danger ? "btn-danger" : "btn-primary"}`,
          type: "button",
          text: confirmText,
          onclick: () => {
            accepted = true;
            modal.close();
          },
        }),
      ],
      onClose: () => resolve(accepted),
    });
  });
}

export function promptAmount({ title, message, value = "", confirmText }) {
  return new Promise((resolve) => {
    let result = null;
    const input = h("input", { class: "input", value, inputmode: "decimal", autocomplete: "off" });
    const modal = openModal({
      title,
      width: "narrow",
      body: [message ? h("p", { class: "muted", text: message, style: { marginBottom: "12px" } }) : null, input],
      footer: [
        h("button", { class: "btn", type: "button", text: t("common.cancel"), onclick: () => modal.close() }),
        h("button", {
          class: "btn btn-primary",
          type: "button",
          text: confirmText || t("common.accept"),
          onclick: () => {
            result = input.value;
            modal.close();
          },
        }),
      ],
      onClose: () => resolve(result),
    });
    input.addEventListener("keydown", (e) => {
      if (e.key === "Enter") {
        result = input.value;
        modal.close();
      }
    });
  });
}

// ---------------------------------------------------------------------------
// Formularios
// ---------------------------------------------------------------------------

export function field(labelText, control, opts = {}) {
  const { hint, error, required, className = "" } = opts;
  const id = control.id || `f-${Math.random().toString(36).slice(2, 8)}`;
  control.id = id;
  return h(
    "div",
    { class: `field ${className}` },
    h(
      "label",
      { for: id },
      labelText,
      required ? h("span", { class: "req", text: " *" }) : null,
    ),
    control,
    error ? h("div", { class: "field-error", text: error }) : null,
    hint ? h("div", { class: "field-hint", text: hint }) : null,
  );
}

export function textInput(props = {}) {
  return h("input", { class: "input", type: "text", ...props });
}

export function numberInput(props = {}) {
  return h("input", { class: "input", type: "text", inputmode: "decimal", ...props });
}

export function selectInput(options, props = {}) {
  const { value, ...rest } = props;
  const select = h("select", { class: "select", ...rest });
  for (const option of options) {
    select.appendChild(
      h("option", {
        value: option.value,
        text: option.label,
        selected: option.selected,
        disabled: option.disabled,
      }),
    );
  }
  if (value !== undefined && value !== null) {
    select.value = String(value);
  }
  return select;
}

export function textareaInput(props = {}) {
  return h("textarea", { class: "textarea", ...props });
}

export function checkbox(labelText, checked = false, props = {}) {
  const input = h("input", { type: "checkbox", checked, ...props });
  const label = h("label", { class: "check" }, input, h("span", { text: labelText }));
  return { input, label };
}

// ---------------------------------------------------------------------------
// Tablas
// ---------------------------------------------------------------------------

export function dataTable({
  columns,
  rows,
  empty,
  onRowClick,
  pageSize = 50,
  footer,
  rowClass,
}) {
  let page = 0;
  let sortKey = null;
  let sortDir = 1;
  const wrap = h("div", { class: "table-wrap" });
  const table = h("table", { class: "table" });
  const thead = h("thead");
  const tbody = h("tbody");
  table.append(thead, tbody);
  wrap.appendChild(table);

  const pager = h("div", { class: "pagination" });
  wrap.appendChild(pager);

  function sortedRows() {
    if (!sortKey) return rows;
    const col = columns.find((c) => c.key === sortKey);
    const value = col?.sortValue || ((row) => row[sortKey]);
    return [...rows].sort((a, b) => {
      const va = value(a);
      const vb = value(b);
      if (va === vb) return 0;
      if (va === null || va === undefined) return 1;
      if (vb === null || vb === undefined) return -1;
      return (va > vb ? 1 : -1) * sortDir;
    });
  }

  function render() {
    clear(thead);
    const tr = h("tr");
    for (const col of columns) {
      tr.appendChild(
        h(
          "th",
          {
            class: col.sortable === false ? "" : "sortable",
            style: col.width ? { width: col.width } : null,
            scope: "col",
            onclick: col.sortable === false ? null : () => {
              if (sortKey === col.key) sortDir = -sortDir;
              else {
                sortKey = col.key;
                sortDir = 1;
              }
              render();
            },
          },
          col.label,
          sortKey === col.key ? (sortDir > 0 ? " ▲" : " ▼") : "",
        ),
      );
    }
    thead.appendChild(tr);

    clear(tbody);
    const all = sortedRows();
    const pages = Math.max(1, Math.ceil(all.length / pageSize));
    page = Math.min(page, pages - 1);
    const slice = all.slice(page * pageSize, page * pageSize + pageSize);

    if (all.length === 0) {
      const td = h("td", { colspan: columns.length });
      td.appendChild(empty || emptyState("info", t("common.noData"), t("common.noDataHint")));
      tbody.appendChild(h("tr", {}, td));
    } else {
      for (const row of slice) {
        const tr = h("tr", {
          class: `${onRowClick ? "table-hover-row" : ""} ${rowClass ? rowClass(row) : ""}`,
          tabindex: onRowClick ? "0" : null,
          onclick: onRowClick ? () => onRowClick(row) : null,
          onkeydown: onRowClick
            ? (e) => {
                if (e.key === "Enter" || e.key === " ") onRowClick(row);
              }
            : null,
        });
        for (const col of columns) {
          const td = h("td", {
            class: `${col.align === "right" ? "num" : ""} ${col.className || ""}`,
          });
          const value = col.render ? col.render(row) : row[col.key];
          if (value instanceof Node) td.appendChild(value);
          else td.textContent = value ?? "";
          tr.appendChild(td);
        }
        tbody.appendChild(tr);
      }
    }

    clear(pager);
    if (all.length > pageSize) {
      pager.append(
        h("span", { text: t("common.pageOf", { page: page + 1, pages }) }),
        h("button", {
          class: "btn btn-sm",
          type: "button",
          text: t("common.previous"),
          disabled: page === 0,
          onclick: () => {
            page -= 1;
            render();
          },
        }),
        h("button", {
          class: "btn btn-sm",
          type: "button",
          text: t("common.next"),
          disabled: page >= pages - 1,
          onclick: () => {
            page += 1;
            render();
          },
        }),
      );
    } else {
      pager.appendChild(h("span", { text: t(all.length === 1 ? "common.rowOne" : "common.rows", { n: all.length }) }));
    }

    if (footer) {
      table.appendChild(footer);
    }
  }

  render();
  wrap.refresh = render;
  return wrap;
}

// ---------------------------------------------------------------------------
// Estados y piezas
// ---------------------------------------------------------------------------

export function badge(text, tone = "gray") {
  return h("span", { class: `badge badge-${tone}`, text });
}

export function statusBadge(status) {
  const map = {
    RECEIVED: ["badge-green", "compras.recibida"],
    DRAFT: ["badge-gray", "compras.borrador"],
    VOID: ["badge-red", "compras.anulada"],
    OPEN: ["badge-green", "caja.abierta"],
    CLOSED: ["badge-gray", "caja.cerrada"],
    TICKET: ["badge-blue", "doc.ticket"],
    INVOICE: ["badge-green", "doc.factura"],
    CREDIT_NOTE: ["badge-red", "doc.abono"],
  };
  const entry = map[status];
  if (!entry) return badge(status, "gray");
  return badge(t(entry[1]), entry[0].replace("badge-", ""));
}

export function emptyState(iconName, title, message, action) {
  return h(
    "div",
    { class: "empty" },
    icon(iconName, 42),
    h("h3", { text: title }),
    h("p", { text: message }),
    action ? h("div", { style: { marginTop: "14px" } }, action) : null,
  );
}

export function loadingBlock(text) {
  return h("div", { class: "loading" }, h("div", { class: "spinner" }), h("div", { text: text || t("common.loading") }));
}

export function notice(tone, message, iconName) {
  return h(
    "div",
    { class: `notice ${tone}` },
    icon(iconName || (tone === "danger" ? "alert" : tone === "warn" ? "alert" : "info"), 18),
    h("div", { text: message }),
  );
}

export function pageHeader(title, subtitle, actions) {
  return h(
    "div",
    { class: "page-head" },
    h("div", {}, h("h1", { text: title }), subtitle ? h("div", { class: "sub", text: subtitle }) : null),
    actions ? h("div", { class: "page-actions" }, actions) : null,
  );
}

export function moneyText(cents) {
  return h("span", { class: "money", text: formatMoney(cents) });
}

import { fmtMoney as formatMoney } from "./format.js";

export function progressNote(text) {
  return h("div", { class: "field-hint", text });
}

export function debounce(fn, ms = 200) {
  let timer = null;
  return (...args) => {
    clearTimeout(timer);
    timer = setTimeout(() => fn(...args), ms);
  };
}

/** Imprime un documento HTML ya escapado por quien lo construye. */
export function printDocument(html, mode = "ticket") {
  const root = document.getElementById("print-root");
  root.innerHTML = html;
  const className =
    mode === "ticket" ? "printing-ticket" : mode === "label" ? "printing-label" : "printing-report";
  document.body.classList.add(className);
  const cleanup = () => {
    document.body.classList.remove("printing-ticket", "printing-report", "printing-label");
    root.innerHTML = "";
    window.removeEventListener("afterprint", cleanup);
  };
  window.addEventListener("afterprint", cleanup);
  setTimeout(() => window.print(), 60);
}
