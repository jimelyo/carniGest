import { api } from "../api.js";
import { t } from "../i18n.js";
import { fmtDateTime, monthStartIso, todayIso } from "../format.js";
import { icon } from "../icons.js";
import {
  emptyState,
  errorToast,
  h,
  loadingBlock,
  notice,
  pageHeader,
  textInput,
  toast,
} from "../ui.js";

export async function render(root) {
  root.innerHTML = "";
  const state = { from: monthStartIso(), to: todayIso(), username: "", action: "", rows: [] };

  const page = h("div", { class: "page" });
  page.appendChild(
    pageHeader(t("audit.title"), t("audit.subtitle"), [
      h(
        "button",
        { class: "btn", type: "button", onclick: () => exportCsv() },
        icon("download", 15),
        t("audit.exportCsv"),
      ),
    ]),
  );
  page.appendChild(h("div", { class: "notice info" }, icon("lock", 18), h("div", { text: t("audit.immutable") })));

  const fromInput = h("input", { class: "input", type: "date", value: state.from });
  const toInput = h("input", { class: "input", type: "date", value: state.to });
  const userInput = textInput({ placeholder: t("audit.user") });
  const actionInput = textInput({ placeholder: t("audit.action") });
  page.appendChild(
    h(
      "div",
      { class: "toolbar" },
      fromInput,
      toInput,
      h("div", { class: "searchbar", style: { maxWidth: "220px" } }, icon("search", 17), userInput),
      h("div", { class: "searchbar", style: { maxWidth: "220px" } }, icon("search", 17), actionInput),
      h("div", { class: "spacer" }),
      h("span", { class: "muted", id: "audit-count" }),
    ),
  );
  const tableHost = h("div");
  page.appendChild(tableHost);
  root.appendChild(page);

  async function reload() {
    tableHost.innerHTML = "";
    tableHost.appendChild(loadingBlock());
    try {
      state.rows = await api.audit({
        from: state.from,
        to: state.to,
        username: state.username,
        action: state.action,
        limit: 500,
      });
      tableHost.innerHTML = "";
      document.getElementById("audit-count").textContent = t("common.rows", { n: state.rows.length });
      if (state.rows.length === 0) {
        tableHost.appendChild(h("div", { class: "card" }, emptyState("clipboard", t("audit.empty"), t("audit.immutable"))));
        return;
      }
      const table = h("table", { class: "table compact" });
      table.appendChild(
        h("thead", {}, h("tr", {}, h("th", { text: t("audit.date") }), h("th", { text: t("audit.user") }), h("th", { text: t("audit.action") }), h("th", { text: t("audit.entity") }), h("th", { text: t("audit.details") }))),
      );
      const tbody = h("tbody");
      for (const row of state.rows) {
        tbody.appendChild(
          h(
            "tr",
            {},
            h("td", { class: "muted nowrap", text: fmtDateTime(row.at) }),
            h("td", { text: row.username || "—" }),
            h("td", { text: t(`audit.actions.${row.action}`) }),
            h("td", { text: [row.entity, row.entityId].filter(Boolean).join(" #") || "—" }),
            h("td", { text: row.details || "—" }),
          ),
        );
      }
      table.appendChild(tbody);
      tableHost.appendChild(h("div", { class: "table-wrap" }, table));
    } catch (error) {
      tableHost.innerHTML = "";
      tableHost.appendChild(notice("danger", error.message));
    }
  }

  async function exportCsv() {
    try {
      const path = await api.pickSave("auditoria.csv", [["CSV", ["csv"]]]);
      if (!path) return;
      const rows = state.rows.map((row) => [
        row.at,
        row.username,
        t(`audit.actions.${row.action}`),
        row.entity || "",
        row.entityId || "",
        row.details || "",
      ]);
      await api.exportCsv(
        path,
        [t("audit.date"), t("audit.user"), t("audit.action"), t("audit.entity"), "ID", t("audit.details")],
        rows,
      );
      toast(t("common.exported"), { type: "success" });
    } catch (error) {
      errorToast(error);
    }
  }

  fromInput.addEventListener("change", () => {
    state.from = fromInput.value;
    reload();
  });
  toInput.addEventListener("change", () => {
    state.to = toInput.value;
    reload();
  });
  userInput.addEventListener("input", () => {
    state.username = userInput.value;
    reload();
  });
  actionInput.addEventListener("input", () => {
    state.action = actionInput.value;
    reload();
  });

  await reload();
  return () => {};
}
