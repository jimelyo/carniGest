import { api } from "../api.js";
import { t } from "../i18n.js";
import {
  fmtDate,
  fmtDateTime,
  fmtMoney,
  fmtPercent,
  fmtQty,
  monthStartIso,
  quarterRangeIso,
  todayIso,
  weekStartIso,
} from "../format.js";
import { icon } from "../icons.js";
import { store } from "../store.js";
import { reportHtml } from "../ticket.js";
import {
  dataTable,
  emptyState,
  errorToast,
  h,
  loadingBlock,
  notice,
  openModal,
  pageHeader,
  selectInput,
  toast,
} from "../ui.js";

const TABS = [
  { id: "sales", label: "reports.tabSales", icon: "chart" },
  { id: "products", label: "reports.tabProducts", icon: "box" },
  { id: "categories", label: "reports.tabCategories", icon: "layers" },
  { id: "payments", label: "reports.tabPayments", icon: "cash" },
  { id: "vat", label: "reports.tabVat", icon: "euro" },
  { id: "margin", label: "reports.tabMargin", icon: "chart", adminOnly: true },
  { id: "waste", label: "reports.tabWaste", icon: "receipt" },
  { id: "stock", label: "reports.tabStock", icon: "package" },
  { id: "receivables", label: "reports.tabReceivables", icon: "users" },
  { id: "payables", label: "reports.tabPayables", icon: "truck" },
];

export async function render(root) {
  root.innerHTML = "";
  const state = {
    from: monthStartIso(),
    to: todayIso(),
    tab: "sales",
    group: "day",
    data: null,
  };

  const page = h("div", { class: "page" });
  page.appendChild(pageHeader(t("reports.title"), t("reports.subtitle"), [
    h(
      "button",
      { class: "btn", type: "button", onclick: () => verifyChain() },
      icon("shield", 15),
      t("doc.verifyChain"),
    ),
  ]));

  const fromInput = h("input", { class: "input", type: "date", value: state.from });
  const toInput = h("input", { class: "input", type: "date", value: state.to });
  const groupSelect = selectInput(
    [
      { value: "day", label: t("reports.day") },
      { value: "week", label: t("reports.week") },
      { value: "month", label: t("reports.month") },
    ],
    { value: state.group },
  );

  const shortcuts = h("div", { class: "chips" });
  const ranges = [
    ["today", () => [todayIso(), todayIso()]],
    ["yesterday", () => {
      const d = new Date();
      d.setDate(d.getDate() - 1);
      const iso = d.toISOString().slice(0, 10);
      return [iso, iso];
    }],
    ["thisWeek", () => [weekStartIso(), todayIso()]],
    ["thisMonth", () => [monthStartIso(), todayIso()]],
    ["thisQuarter", () => quarterRangeIso()],
  ];
  for (const [key, compute] of ranges) {
    shortcuts.appendChild(
      h(
        "button",
        {
          class: "chip",
          type: "button",
          onclick: () => {
            const [from, to] = compute();
            state.from = from;
            state.to = to;
            fromInput.value = from;
            toInput.value = to;
            reload();
          },
        },
        t(`common.${key}`),
      ),
    );
  }

  const toolbar = h(
    "div",
    { class: "toolbar" },
    shortcuts,
    h("div", { class: "row" }, h("span", { class: "muted", text: t("common.from") }), fromInput),
    h("div", { class: "row" }, h("span", { class: "muted", text: t("common.to") }), toInput),
    groupSelect,
    h("div", { class: "spacer" }),
    h(
      "button",
      { class: "btn btn-sm", type: "button", onclick: () => exportCsv() },
      icon("download", 14),
      t("reports.exportReport"),
    ),
    h(
      "button",
      { class: "btn btn-sm", type: "button", onclick: () => printReport() },
      icon("printer", 14),
      t("reports.printReport"),
    ),
  );
  page.appendChild(toolbar);

  const tabs = h("div", { class: "tabs" });
  for (const tab of TABS) {
    if (tab.adminOnly && !store.isAdmin()) continue;
    tabs.appendChild(
      h(
        "button",
        {
          class: `tab ${state.tab === tab.id ? "active" : ""}`,
          type: "button",
          dataset: { tab: tab.id },
          onclick: () => {
            state.tab = tab.id;
            tabs.querySelectorAll(".tab").forEach((el) => el.classList.toggle("active", el.dataset.tab === tab.id));
            groupSelect.hidden = tab.id !== "sales";
            reload();
          },
        },
        t(tab.label),
      ),
    );
  }
  page.appendChild(tabs);
  groupSelect.hidden = state.tab !== "sales";

  const host = h("div");
  page.appendChild(host);
  root.appendChild(page);

  let exportData = { title: "", columns: [], rows: [], totals: [] };

  async function reload() {
    host.innerHTML = "";
    host.appendChild(loadingBlock());
    try {
      switch (state.tab) {
        case "sales":
          renderSales(await api.reportSales(state.from, state.to, state.group));
          break;
        case "products":
          renderProductRows(await api.reportProducts(state.from, state.to));
          break;
        case "categories":
          renderCategories(await api.reportCategories(state.from, state.to));
          break;
        case "payments":
          renderPayments(await api.reportPayments(state.from, state.to));
          break;
        case "vat":
          renderVat(await api.reportVat(state.from, state.to));
          break;
        case "margin":
          renderMargin(await api.reportMargin(state.from, state.to));
          break;
        case "waste":
          renderWaste(await api.reportWaste(state.from, state.to));
          break;
        case "stock":
          renderStock(await api.reportStock());
          break;
        case "receivables":
          renderReceivables(await api.receivables());
          break;
        case "payables":
          renderPayables(await api.reportPayables());
          break;
        default:
          break;
      }
    } catch (error) {
      host.innerHTML = "";
      host.appendChild(notice("danger", error.message));
    }
  }

  function setExport(title, columns, rows, totals = []) {
    exportData = { title, columns, rows, totals };
  }

  function renderSales(rows) {
  host.innerHTML = "";
    const total = rows.reduce((sum, row) => sum + row.totalCents, 0);
    const tickets = rows.reduce((sum, row) => sum + row.tickets, 0);
    const columns = [
      { key: "period", label: t("reports.period"), render: (row) => (row.period?.length === 10 ? fmtDate(row.period) : row.period) },
      { key: "tickets", label: t("reports.tickets"), align: "right" },
      { key: "invoices", label: t("reports.invoices"), align: "right" },
      { key: "creditNotes", label: t("reports.creditNotes"), align: "right" },
      { key: "totalCents", label: t("reports.totalSales"), align: "right", render: (row) => fmtMoney(row.totalCents) },
      { key: "averageCents", label: t("reports.average"), align: "right", render: (row) => fmtMoney(row.averageCents) },
    ];
    if (rows.length === 0) {
      host.appendChild(h("div", { class: "card" }, emptyState("chart", t("reports.noData"), t("reports.noData"))));
      return;
    }
    host.appendChild(
      dataTable({
        rows,
        columns,
        footer: h(
          "tfoot",
          {},
          h(
            "tr",
            {},
            h("td", { text: t("common.total") }),
            h("td", { class: "num", text: String(tickets) }),
            h("td", {}),
            h("td", {}),
            h("td", { class: "num", text: fmtMoney(total) }),
            h("td", {}),
          ),
        ),
      }),
    );
    setExport(
      t("reports.tabSales"),
      [t("reports.period"), t("reports.tickets"), t("reports.invoices"), t("reports.creditNotes"), t("reports.totalSales"), t("reports.average")],
      rows.map((row) => [row.period?.length === 10 ? fmtDate(row.period) : row.period, String(row.tickets), String(row.invoices), String(row.creditNotes), fmtMoney(row.totalCents), fmtMoney(row.averageCents)]),
    );
  }

  function renderProductRows(rows) {
  host.innerHTML = "";
    if (rows.length === 0) {
      host.appendChild(h("div", { class: "card" }, emptyState("box", t("reports.noData"), t("reports.noData"))));
      return;
    }
    host.appendChild(
      dataTable({
        rows,
        columns: [
          { key: "name", label: t("reports.product") },
          { key: "saleMode", label: t("products.saleMode"), render: (row) => (row.saleMode === "WEIGHT" ? t("products.weight") : t("products.unit")) },
          { key: "qty", label: t("reports.qty"), align: "right", render: (row) => fmtQty(row.saleMode, row.qty) },
          { key: "netCents", label: t("reports.net"), align: "right", render: (row) => fmtMoney(row.netCents) },
          { key: "totalCents", label: t("reports.amount"), align: "right", render: (row) => fmtMoney(row.totalCents) },
        ],
      }),
    );
    setExport(
      t("reports.tabProducts"),
      [t("reports.product"), t("reports.qty"), t("reports.net"), t("reports.amount")],
      rows.map((row) => [row.name, fmtQty(row.saleMode, row.qty), fmtMoney(row.netCents), fmtMoney(row.totalCents)]),
    );
  }

  function renderCategories(rows) {
  host.innerHTML = "";
    if (rows.length === 0) {
      host.appendChild(h("div", { class: "card" }, emptyState("layers", t("reports.noData"), t("reports.noData"))));
      return;
    }
    host.appendChild(
      dataTable({
        rows,
        columns: [
          { key: "category", label: t("reports.category") },
          { key: "qty", label: t("reports.qty"), align: "right" },
          { key: "totalCents", label: t("reports.amount"), align: "right", render: (row) => fmtMoney(row.totalCents) },
        ],
      }),
    );
    setExport(
      t("reports.tabCategories"),
      [t("reports.category"), t("reports.qty"), t("reports.amount")],
      rows.map((row) => [row.category, String(row.qty), fmtMoney(row.totalCents)]),
    );
  }

  function renderPayments(rows) {
  host.innerHTML = "";
    if (rows.length === 0) {
      host.appendChild(h("div", { class: "card" }, emptyState("cash", t("reports.noData"), t("reports.noData"))));
      return;
    }
    host.appendChild(
      dataTable({
        rows,
        columns: [
          { key: "method", label: t("reports.method"), render: (row) => t(`payment.${row.method}`) },
          { key: "amountCents", label: t("reports.amount"), align: "right", render: (row) => fmtMoney(row.amountCents) },
          { key: "count", label: t("common.count"), align: "right" },
        ],
      }),
    );
    setExport(
      t("reports.tabPayments"),
      [t("reports.method"), t("reports.amount"), t("common.count")],
      rows.map((row) => [t(`payment.${row.method}`), fmtMoney(row.amountCents), String(row.count)]),
    );
  }

  function renderVat(data) {
  host.innerHTML = "";
    const body = h("div");
    const outTable = h("table", { class: "table compact" });
    outTable.appendChild(h("thead", {}, h("tr", {}, h("th", { text: t("reports.vatRate") }), h("th", { class: "num", text: t("reports.base") }), h("th", { class: "num", text: t("reports.quota") }))));
    const obody = h("tbody");
    for (const row of data.outputs) {
      obody.appendChild(h("tr", {}, h("td", { text: fmtPercent(row.vatBps) }), h("td", { class: "num", text: fmtMoney(row.baseCents) }), h("td", { class: "num", text: fmtMoney(row.vatCents) })));
    }
    outTable.appendChild(obody);
    body.appendChild(h("div", { class: "section" }, h("div", { class: "section-head" }, h("h2", { text: t("reports.outputVat") })), outTable));

    const inTable = h("table", { class: "table compact" });
    inTable.appendChild(h("thead", {}, h("tr", {}, h("th", { text: t("reports.vatRate") }), h("th", { class: "num", text: t("reports.base") }), h("th", { class: "num", text: t("reports.quota") }))));
    const ibody = h("tbody");
    for (const row of data.inputs) {
      ibody.appendChild(h("tr", {}, h("td", { text: fmtPercent(row.vatBps) }), h("td", { class: "num", text: fmtMoney(row.baseCents) }), h("td", { class: "num", text: fmtMoney(row.vatCents) })));
    }
    inTable.appendChild(ibody);
    body.appendChild(h("div", { class: "section" }, h("div", { class: "section-head" }, h("h2", { text: t("reports.inputVat") })), inTable));

    body.appendChild(
      h(
        "div",
        { class: "pay-summary", style: { marginTop: "16px", maxWidth: "420px" } },
        h("div", { class: "row" }, h("span", { text: t("reports.outputVat") }), h("span", { text: fmtMoney(data.totalOutputCents) })),
        h("div", { class: "row" }, h("span", { text: t("reports.inputVat") }), h("span", { text: fmtMoney(data.totalInputCents) })),
        h("div", { class: "row" }, h("span", { class: "total", text: t("reports.balance") }), h("span", { class: "total", text: fmtMoney(data.balanceCents) })),
      ),
    );
    body.appendChild(notice("info", t("reports.informational"), "info"));
    host.appendChild(body);

    setExport(
      t("reports.tabVat"),
      [t("reports.vatRate"), t("reports.base"), t("reports.quota"), t("common.status")],
      [
        ...data.outputs.map((row) => [fmtPercent(row.vatBps), fmtMoney(row.baseCents), fmtMoney(row.vatCents), t("reports.outputVat")]),
        ...data.inputs.map((row) => [fmtPercent(row.vatBps), fmtMoney(row.baseCents), fmtMoney(row.vatCents), t("reports.inputVat")]),
      ],
    );
  }

  function renderMargin(data) {
  host.innerHTML = "";
    if (!data.products.length) {
      host.appendChild(h("div", { class: "card" }, emptyState("chart", t("reports.noData"), t("reports.noData"))));
      return;
    }
    host.appendChild(
      dataTable({
        rows: data.products,
        columns: [
          { key: "name", label: t("reports.product") },
          { key: "revenueCents", label: t("reports.revenue"), align: "right", render: (row) => fmtMoney(row.revenueCents) },
          { key: "costCents", label: t("reports.cost"), align: "right", render: (row) => fmtMoney(row.costCents) },
          { key: "marginCents", label: t("reports.margin"), align: "right", render: (row) => fmtMoney(row.marginCents) },
          { key: "marginBps", label: "%", align: "right", render: (row) => fmtPercent(row.marginBps) },
        ],
        footer: h(
          "tfoot",
          {},
          h("tr", {}, h("td", { text: t("reports.globalMargin") }), h("td", { class: "num", text: fmtMoney(data.totalRevenueCents) }), h("td", { class: "num", text: fmtMoney(data.totalCostCents) }), h("td", { class: "num", text: fmtMoney(data.totalMarginCents) }), h("td", { class: "num", text: fmtPercent(data.marginBps) })),
        ),
      }),
    );
    setExport(
      t("reports.tabMargin"),
      [t("reports.product"), t("reports.revenue"), t("reports.cost"), t("reports.margin"), "%"],
      data.products.map((row) => [row.name, fmtMoney(row.revenueCents), fmtMoney(row.costCents), fmtMoney(row.marginCents), fmtPercent(row.marginBps)]),
      ["", fmtMoney(data.totalRevenueCents), fmtMoney(data.totalCostCents), fmtMoney(data.totalMarginCents), fmtPercent(data.marginBps)],
    );
  }

  function renderWaste(rows) {
  host.innerHTML = "";
    if (rows.length === 0) {
      host.appendChild(h("div", { class: "card" }, emptyState("receipt", t("reports.noData"), t("reports.noData"))));
      return;
    }
    host.appendChild(
      dataTable({
        rows,
        columns: [
          { key: "reason", label: t("reports.wasteReason") },
          { key: "count", label: t("common.count"), align: "right" },
          { key: "qty", label: t("reports.wasteQty"), align: "right" },
        ],
      }),
    );
    setExport(
      t("reports.tabWaste"),
      [t("reports.wasteReason"), t("common.count"), t("reports.wasteQty")],
      rows.map((row) => [row.reason, String(row.count), String(row.qty)]),
    );
  }

  function renderStock(data) {
  host.innerHTML = "";
    if (!data.rows.length) {
      host.appendChild(h("div", { class: "card" }, emptyState("package", t("reports.noData"), t("reports.noData"))));
      return;
    }
    host.appendChild(
      dataTable({
        rows: data.rows,
        columns: [
          { key: "name", label: t("reports.product") },
          { key: "stockQty", label: t("stock.current"), align: "right", render: (row) => fmtQty(row.saleMode, row.stockQty) },
          { key: "costCents", label: t("reports.cost"), align: "right", render: (row) => fmtMoney(row.costCents) },
          { key: "valueCents", label: t("reports.stockValue"), align: "right", render: (row) => fmtMoney(row.valueCents) },
        ],
      }),
    );
    host.insertBefore(
      h(
        "div",
        { class: "grid cols-3", style: { marginBottom: "12px" } },
        summaryCard(t("reports.stockValue"), fmtMoney(data.costCents)),
        summaryCard(t("reports.stockRetail"), fmtMoney(data.retailCents)),
        summaryCard(t("products.totalProducts", { n: data.totalProducts }), t("reports.units")),
      ),
      host.firstChild,
    );
    setExport(
      t("reports.tabStock"),
      [t("reports.product"), t("stock.current"), t("reports.cost"), t("reports.stockValue")],
      data.rows.map((row) => [row.name, fmtQty(row.saleMode, row.stockQty), fmtMoney(row.costCents), fmtMoney(row.valueCents)]),
    );
  }

  function renderReceivables(rows) {
  host.innerHTML = "";
    if (rows.length === 0) {
      host.appendChild(h("div", { class: "card" }, emptyState("users", t("customers.noDebt"), t("customers.noDebt"))));
      return;
    }
    host.appendChild(
      dataTable({
        rows,
        columns: [
          { key: "name", label: t("reports.customer") },
          { key: "phone", label: t("common.phone"), render: (row) => row.phone || "—" },
          { key: "balanceCents", label: t("reports.debt"), align: "right", render: (row) => h("span", { class: "danger-text", text: fmtMoney(row.balanceCents) }) },
          { key: "creditLimitCents", label: t("customers.creditLimit"), align: "right", render: (row) => fmtMoney(row.creditLimitCents) },
        ],
      }),
    );
    setExport(
      t("reports.tabReceivables"),
      [t("reports.customer"), t("common.phone"), t("reports.debt"), t("customers.creditLimit")],
      rows.map((row) => [row.name, row.phone || "", fmtMoney(row.balanceCents), fmtMoney(row.creditLimitCents)]),
    );
  }

  function renderPayables(rows) {
  host.innerHTML = "";
    if (rows.length === 0) {
      host.appendChild(h("div", { class: "card" }, emptyState("truck", t("purchases.noPending"), t("purchases.noPending"))));
      return;
    }
    host.appendChild(
      dataTable({
        rows,
        columns: [
          { key: "purchaseDate", label: t("common.date"), render: (row) => fmtDate(row.purchaseDate) },
          { key: "supplierName", label: t("reports.supplier") },
          { key: "docNumber", label: t("purchases.docNumber"), render: (row) => h("span", { class: "mono", text: row.docNumber || "—" }) },
          { key: "totalCents", label: t("reports.pending"), align: "right", render: (row) => fmtMoney(row.totalCents) },
        ],
      }),
    );
    setExport(
      t("reports.tabPayables"),
      [t("common.date"), t("reports.supplier"), t("purchases.docNumber"), t("reports.pending")],
      rows.map((row) => [fmtDate(row.purchaseDate), row.supplierName, row.docNumber || "", fmtMoney(row.totalCents)]),
    );
  }

  function summaryCard(label, value) {
    return h(
      "div",
      { class: "card card-pad" },
      h("div", { class: "metric-label", text: label }),
      h("div", { class: "metric-value", text: value, style: { fontSize: "var(--text-xl)", marginTop: "4px" } }),
    );
  }

  async function exportCsv() {
    if (!exportData.columns.length) return;
    try {
      const path = await api.pickSave(`${exportData.title.replace(/\s+/g, "-").toLowerCase()}.csv`, [["CSV", ["csv"]]]);
      if (!path) return;
      await api.exportCsv(path, exportData.columns, exportData.rows);
      toast(t("common.exported"), { type: "success" });
    } catch (error) {
      errorToast(error);
    }
  }

  async function verifyChain() {
    try {
      const check = await api.verifyChain();
      const modal = openModal({
        title: t("doc.chainTitle"),
        width: "narrow",
        body: [
          notice(check.brokenAt ? "danger" : "success", check.message),
          h("p", {
            class: "muted",
            text:
              check.totalDocuments === 1
                ? t("doc.chainDetailOne")
                : t("doc.chainDetail", { n: check.totalDocuments }),
          }),
          check.brokenAt
            ? h("p", { class: "mono", text: `${t("doc.number")}: ${check.brokenReference}` })
            : null,
        ],
        footer: [
          h("button", { class: "btn btn-primary", type: "button", text: t("common.close"), onclick: () => modal.close() }),
        ],
      });
    } catch (error) {
      errorToast(error);
    }
  }

  function printReport() {
    reportHtml(
      {
        title: exportData.title || t("reports.title"),
        meta: [`${t("common.from")} ${fmtDate(state.from)}`, `${t("common.to")} ${fmtDate(state.to)}`],
        columns: exportData.columns.map((label, index) => ({
          label,
          align: index === 0 ? "left" : "right",
        })),
        rows: exportData.rows,
      },
      store.settings,
    );
  }

  fromInput.addEventListener("change", () => {
    state.from = fromInput.value;
    reload();
  });
  toInput.addEventListener("change", () => {
    state.to = toInput.value;
    reload();
  });
  groupSelect.addEventListener("change", () => {
    state.group = groupSelect.value;
    reload();
  });

  await reload();
  return () => {};
}

