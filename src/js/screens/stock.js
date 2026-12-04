import { api } from "../api.js";
import { t } from "../i18n.js";
import {
  fmtDate,
  fmtDateTime,
  fmtMoney,
  fmtQty,
  gramsToInput,
  parseWeightToGrams,
} from "../format.js";
import { icon } from "../icons.js";
import { store } from "../store.js";
import { printLabel } from "../ticket.js";
import {
  badge,
  confirmAction,
  dataTable,
  debounce,
  emptyState,
  errorToast,
  field,
  h,
  loadingBlock,
  notice,
  numberInput,
  openModal,
  pageHeader,
  selectInput,
  textInput,
  toast,
} from "../ui.js";

export async function render(root) {
  root.innerHTML = "";
  const state = {
    filter: { search: "", categoryId: null, lowStock: false, includeInactive: false },
    rows: [],
    categories: [],
    vat: {},
  };
  const [categories, valuation, expiring] = await Promise.all([
    api.categories(),
    api.stockValuation(),
    api.expiringLots(),
  ]);
  state.categories = categories;

  const page = h("div", { class: "page" });
  page.appendChild(
    pageHeader(t("stock.title"), t("stock.subtitle"), [
      store.canManage()
        ? h(
            "button",
            { class: "btn", type: "button", onclick: () => openWasteList() },
            icon("receipt", 15),
            t("stock.waste"),
          )
        : null,
      store.canManage()
        ? h(
            "button",
            { class: "btn btn-primary", type: "button", onclick: () => openInventory() },
            icon("clipboard", 15),
            t("stock.inventory"),
          )
        : null,
    ]),
  );

  const metrics = h("div", { class: "grid cols-3" });
  metrics.append(
    metric(t("stock.costValue"), fmtMoney(valuation.costCents), t("stock.valueTitle")),
    metric(t("stock.retailValue"), fmtMoney(valuation.retailCents), t("products.price"), "blue"),
    metric(t("dashboard.expiring"), String(expiring.length), t("stock.expiringTitle"), expiring.length ? "danger" : ""),
  );
  page.appendChild(metrics);

  // Filtros
  const search = textInput({ placeholder: t("stock.searchPlaceholder"), autocomplete: "off" });
  const categorySelect = selectInput([
    { value: "", label: t("common.allF") },
    ...categories.map((c) => ({ value: String(c.id), label: c.name })),
  ]);
  const lowCheck = h("input", { type: "checkbox" });
  const inactiveCheck = h("input", { type: "checkbox" });
  const toolbar = h(
    "div",
    { class: "toolbar", style: { marginTop: "16px" } },
    h("div", { class: "searchbar" }, icon("search", 17), search),
    categorySelect,
    h("label", { class: "check" }, lowCheck, t("stock.filterLow")),
    h("label", { class: "check" }, inactiveCheck, t("stock.includeInactive")),
  );
  page.appendChild(toolbar);

  const tableHost = h("div");
  page.appendChild(tableHost);
  root.appendChild(page);

  async function reload() {
    tableHost.innerHTML = "";
    tableHost.appendChild(loadingBlock());
    try {
      state.rows = await api.stock(state.filter);
      renderTable();
    } catch (error) {
      tableHost.innerHTML = "";
      tableHost.appendChild(notice("danger", error.message));
    }
  }

  function renderTable() {
    tableHost.innerHTML = "";
    if (state.rows.length === 0) {
      tableHost.appendChild(h("div", { class: "card" }, emptyState("layers", t("stock.empty"), t("stock.emptyHint"))));
      return;
    }
    tableHost.appendChild(
      dataTable({
        rows: state.rows,
        columns: [
          {
            key: "name",
            label: t("products.title"),
            render: (row) =>
              h(
                "div",
                {},
                h("div", { text: row.name, style: { fontWeight: "600" } }),
                h("div", { class: "muted", style: { fontSize: "11.5px" }, text: `${row.internalCode} · ${row.categoryName || "—"}` }),
              ),
          },
          {
            key: "stockQty",
            label: t("stock.current"),
            align: "right",
            render: (row) =>
              h("span", {
                class: row.low ? "danger-text" : "",
                style: { fontWeight: row.low ? "700" : "500" },
                text: fmtQty(row.saleMode, row.stockQty),
              }),
          },
          { key: "minStock", label: t("stock.min"), align: "right", render: (row) => fmtQty(row.saleMode, row.minStock) },
          { key: "valueCents", label: t("stock.valueTitle"), align: "right", render: (row) => fmtMoney(row.valueCents) },
          {
            key: "low",
            label: t("common.status"),
            render: (row) => (row.low ? badge(t("products.low"), "red") : badge(t("common.active"), "green")),
          },
          {
            key: "actions",
            label: "",
            sortable: false,
            align: "right",
            render: (row) =>
              h(
                "div",
                { class: "row", style: { justifyContent: "flex-end", gap: "2px" } },
                h(
                  "button",
                  { class: "btn btn-sm", type: "button", onclick: () => openLots(row) },
                  t("stock.lots"),
                ),
                store.canManage()
                  ? h(
                      "button",
                      { class: "btn btn-sm", type: "button", onclick: () => openAdjust(row) },
                      t("stock.adjust"),
                    )
                  : null,
              ),
          },
        ],
      }),
    );
  }

  // ------------------------------------------------------------------ ajuste
  function openAdjust(row) {
    const input = numberInput({
      value: row.saleMode === "WEIGHT" ? gramsToInput(row.stockQty) : String(row.stockQty),
    });
    const reason = textInput({ placeholder: t("stock.adjustReasonPlaceholder") });
    const modal = openModal({
      title: t("stock.adjustTitle", { product: row.name }),
      subtitle: t("stock.adjustHint"),
      width: "narrow",
      body: [
        h(
          "div",
          { class: "pay-summary" },
          h("div", { class: "row" }, h("span", { text: t("stock.currentStock") }), h("span", { class: "total", text: fmtQty(row.saleMode, row.stockQty) })),
        ),
        field(t("stock.newStock"), input, { hint: row.saleMode === "WEIGHT" ? "kg" : "ud." }),
        field(t("stock.reason"), reason, { required: true }),
      ],
      footer: [
        h("button", { class: "btn", type: "button", text: t("common.cancel"), onclick: () => modal.close() }),
        h("button", {
          class: "btn btn-primary",
          type: "button",
          text: t("common.save"),
          onclick: async () => {
            const grams = row.saleMode === "WEIGHT" ? parseWeightToGrams(input.value) : Number.parseInt(input.value, 10);
            if (grams === null || !Number.isFinite(grams) || grams < 0) {
              toast(row.saleMode === "WEIGHT" ? t("common.invalidWeight") : t("common.invalidNumber"), { type: "error" });
              return;
            }
            if (!reason.value.trim()) {
              toast(t("stock.reasonRequired"), { type: "error" });
              return;
            }
            try {
              await api.adjustStock(row.productId, grams, reason.value.trim());
              modal.close();
              toast(t("stock.adjusted"), { type: "success" });
              reload();
            } catch (error) {
              errorToast(error);
            }
          },
        }),
      ],
    });
  }

  // ------------------------------------------------------------------ merma
  async function openWaste(row) {
    const lots = await api.lots(row.productId, true).catch(() => []);
    const qty = numberInput({ placeholder: row.saleMode === "WEIGHT" ? "0,000" : "0" });
    const reason = selectInput([
      { value: "caducidad", label: t("stock.wasteReasons.caducidad") },
      { value: "rotura", label: t("stock.wasteReasons.rotura") },
      { value: "despiece", label: t("stock.wasteReasons.despiece") },
      { value: "consumo", label: t("stock.wasteReasons.consumo") },
      { value: "otros", label: t("stock.wasteReasons.otros") },
    ]);
    const lot = selectInput([
      { value: "", label: t("common.none") },
      ...lots.map((l) => ({ value: String(l.id), label: `${l.code} · ${fmtQty(row.saleMode, l.qtyRemaining)}` })),
    ]);
    const modal = openModal({
      title: t("stock.wasteTitle", { product: row.name }),
      width: "narrow",
      body: [
        field(t("stock.wasteQty"), qty, { required: true }),
        field(t("stock.wasteReason"), reason),
        field(t("stock.lotCode"), lot),
      ],
      footer: [
        h("button", { class: "btn", type: "button", text: t("common.cancel"), onclick: () => modal.close() }),
        h("button", {
          class: "btn btn-danger",
          type: "button",
          text: t("stock.waste"),
          onclick: async () => {
            const value = row.saleMode === "WEIGHT" ? parseWeightToGrams(qty.value) : Number.parseInt(qty.value, 10);
            if (!value || value <= 0) {
              toast(t("common.invalidNumber"), { type: "error" });
              return;
            }
            try {
              await api.registerWaste(row.productId, value, reason.value, lot.value ? Number(lot.value) : null);
              modal.close();
              toast(t("stock.wasteRecorded"), { type: "success" });
              reload();
            } catch (error) {
              errorToast(error);
            }
          },
        }),
      ],
    });
  }

  function openWasteList() {
    const body = h("div");
    const modal = openModal({ title: t("stock.wasteList"), width: "wide", body });
    body.appendChild(loadingBlock());
    api
      .stockMovements(null, 200)
      .then((movements) => {
        body.innerHTML = "";
        const waste = movements.filter((m) => m.kind === "WASTE");
        if (waste.length === 0) {
          body.appendChild(emptyState("receipt", t("stock.noMovements"), t("stock.wasteTitle", { product: "—" })));
          return;
        }
        const table = h("table", { class: "table compact" });
        table.appendChild(h("thead", {}, h("tr", {}, h("th", { text: t("common.date") }), h("th", { text: t("products.title") }), h("th", { text: t("stock.wasteReason") }), h("th", { class: "num", text: t("common.quantity") }))));
        const tbody = h("tbody");
        for (const movement of waste) {
          tbody.appendChild(
            h("tr", {}, h("td", { class: "muted", text: fmtDateTime(movement.createdAt) }), h("td", { text: movement.productName }), h("td", { text: movement.reason || "—" }), h("td", { class: "num danger-text", text: String(movement.qtyDelta) })),
          );
        }
        table.appendChild(tbody);
        body.appendChild(table);
      })
      .catch((error) => {
        body.innerHTML = "";
        body.appendChild(notice("danger", error.message));
      });
  }

  // ------------------------------------------------------------------ lotes
  async function openLots(row) {
    const body = h("div");
    const modal = openModal({
      title: t("stock.lotsTitle", { product: row.name }),
      width: "wide",
      body,
    });
    body.appendChild(loadingBlock());
    try {
      const lots = await api.lots(row.productId, false);
      body.innerHTML = "";
      if (lots.length === 0) {
        body.appendChild(emptyState("layers", t("stock.empty"), t("stock.emptyHint")));
        return;
      }
      body.appendChild(
        dataTable({
          rows: lots,
          columns: [
            { key: "code", label: t("stock.lotCode"), render: (l) => h("span", { class: "mono", text: l.code }) },
            { key: "receivedAt", label: t("trace.received"), render: (l) => fmtDate(l.receivedAt) },
            {
              key: "expiryDate",
              label: t("stock.expiry"),
              render: (l) => {
                if (!l.expiryDate) return "—";
                const expired = l.expiryDate < new Date().toISOString().slice(0, 10);
                return h("span", { class: expired ? "danger-text" : "", text: fmtDate(l.expiryDate) });
              },
            },
            { key: "qtyInitial", label: t("stock.initial"), align: "right", render: (l) => fmtQty(row.saleMode, l.qtyInitial) },
            { key: "qtyRemaining", label: t("stock.remaining"), align: "right", render: (l) => fmtQty(row.saleMode, l.qtyRemaining) },
            { key: "supplierName", label: t("stock.supplier"), render: (l) => l.supplierName || "—" },
            { key: "origin", label: t("trace.origin"), render: (l) => [l.origin?.slaughterCountry, l.origin?.birthCountry].filter(Boolean).join(" / ") || "—" },
            {
              key: "actions",
              label: "",
              sortable: false,
              align: "right",
              render: (l) =>
                h(
                  "button",
                  {
                    class: "btn btn-sm",
                    type: "button",
                    onclick: () => openLabel(row, l),
                  },
                  icon("printer", 14),
                  t("stock.label"),
                ),
            },
          ],
          pageSize: 25,
        }),
      );
    } catch (error) {
      body.innerHTML = "";
      body.appendChild(notice("danger", error.message));
    }
  }

  // ------------------------------------------------------------------ etiqueta
  async function openLabel(row, lot) {
    let product;
    try {
      product = await api.product(row.productId);
    } catch (error) {
      errorToast(error);
      return;
    }
    const qtyInput = numberInput({
      value: row.saleMode === "WEIGHT" ? "0,500" : "1",
      placeholder: row.saleMode === "WEIGHT" ? "kg" : "ud.",
    });
    const packing = h("input", { class: "input", type: "date", value: new Date().toISOString().slice(0, 10) });
    const modal = openModal({
      title: t("stock.labelTitle", { product: row.name }),
      width: "narrow",
      body: [
        field(t("pos.weight"), qtyInput, { hint: row.saleMode === "WEIGHT" ? "kg" : "ud." }),
        field(t("stock.packing"), packing),
        h("div", { class: "field-hint", text: `${t("stock.lotCode")}: ${lot.code}` }),
      ],
      footer: [
        h("button", { class: "btn", type: "button", text: t("common.cancel"), onclick: () => modal.close() }),
        h("button", {
          class: "btn btn-primary",
          type: "button",
          text: t("common.print"),
          onclick: async () => {
            const qty =
              row.saleMode === "WEIGHT"
                ? parseWeightToGrams(qtyInput.value)
                : Number.parseInt(qtyInput.value, 10);
            if (!qty || qty <= 0) {
              toast(t("common.invalidNumber"), { type: "error" });
              return;
            }
            try {
              const preview = await api.previewSale({
                customerId: null,
                notes: null,
                lines: [{ productId: row.productId, qty, discountBps: 0 }],
                payments: [],
              });
              const amount = preview.lines?.[0]?.lineTotalCents ?? 0;
              modal.close();
              printLabel(
                {
                  product,
                  qty,
                  amountCents: amount,
                  lotCode: lot.code,
                  expiry: lot.expiryDate,
                  packingDate: packing.value,
                },
                store.settings,
              );
            } catch (error) {
              errorToast(error);
            }
          },
        }),
      ],
    });
  }

  // ------------------------------------------------------------------ inventario
  async function openInventory() {
    const categorySelect = selectInput([
      { value: "", label: t("common.allF") },
      ...state.categories.map((c) => ({ value: String(c.id), label: c.name })),
    ]);
    const body = h("div");
    const modal = openModal({
      title: t("stock.inventoryTitle"),
      subtitle: t("stock.inventoryHint"),
      width: "wide",
      body: [h("div", { class: "toolbar" }, categorySelect), body],
      footer: [
        h("button", { class: "btn", type: "button", text: t("common.cancel"), onclick: () => modal.close() }),
        h("button", {
          class: "btn btn-primary",
          type: "button",
          text: t("stock.confirmInventory"),
          onclick: async () => {
            const counts = [];
            body.querySelectorAll("input[data-product]").forEach((input) => {
              if (input.value.trim() === "") return;
              const row = state.rows.find((r) => r.productId === Number(input.dataset.product));
              const value =
                row?.saleMode === "WEIGHT" ? parseWeightToGrams(input.value) : Number.parseInt(input.value, 10);
              if (value !== null && Number.isFinite(value) && value >= 0) {
                counts.push({ productId: Number(input.dataset.product), countedQty: value });
              }
            });
            if (counts.length === 0) {
              toast(t("stock.sheetHint"), { type: "warning" });
              return;
            }
            const ok = await confirmAction({
              title: t("stock.confirmInventory"),
              message: t("stock.inventoryHint"),
              danger: true,
            });
            if (!ok) return;
            try {
              const adjusted = await api.confirmInventory(counts);
              modal.close();
              toast(t("stock.inventoryDone", { n: adjusted }), { type: "success" });
              reload();
            } catch (error) {
              errorToast(error);
            }
          },
        }),
      ],
    });

    async function loadSheet() {
      body.innerHTML = "";
      body.appendChild(loadingBlock());
      try {
        const rows = await api.inventorySheet(categorySelect.value ? Number(categorySelect.value) : null);
        body.innerHTML = "";
        const table = h("table", { class: "table compact" });
        table.appendChild(h("thead", {}, h("tr", {}, h("th", { text: t("products.title") }), h("th", { class: "num", text: t("stock.current") }), h("th", { class: "num", text: t("stock.counted") }))));
        const tbody = h("tbody");
        for (const row of rows) {
          const input = numberInput({ placeholder: row.saleMode === "WEIGHT" ? "kg" : "ud.", style: { width: "110px" } });
          input.dataset.product = String(row.productId);
          tbody.appendChild(
            h("tr", {}, h("td", {}, h("div", { text: row.name }), h("div", { class: "muted", text: row.internalCode, style: { fontSize: "11px" } })), h("td", { class: "num", text: fmtQty(row.saleMode, row.stockQty) }), h("td", { class: "num" }, input)),
          );
        }
        table.appendChild(tbody);
        body.appendChild(table);
      } catch (error) {
        body.innerHTML = "";
        body.appendChild(notice("danger", error.message));
      }
    }
    categorySelect.addEventListener("change", loadSheet);
    loadSheet();
  }

  // ------------------------------------------------------------------ movimientos
  const movementsSection = h("div", { class: "section" });
  movementsSection.appendChild(h("div", { class: "section-head" }, h("h2", { text: t("stock.movements") })));
  const movementsHost = h("div");
  movementsSection.appendChild(movementsHost);
  page.appendChild(movementsSection);

  api
    .stockMovements(null, 60)
    .then((movements) => {
      movementsHost.innerHTML = "";
      if (movements.length === 0) {
        movementsHost.appendChild(h("div", { class: "card" }, emptyState("layers", t("stock.noMovements"), t("stock.emptyHint"))));
        return;
      }
      movementsHost.appendChild(
        dataTable({
          rows: movements,
          pageSize: 20,
          columns: [
            { key: "createdAt", label: t("common.date"), render: (m) => fmtDateTime(m.createdAt) },
            { key: "productName", label: t("products.title") },
            { key: "kind", label: t("common.status"), render: (m) => t(`stock.movementKinds.${m.kind}`) },
            { key: "lotCode", label: t("stock.lotCode"), render: (m) => m.lotCode || "—" },
            { key: "reason", label: t("stock.reason"), render: (m) => m.reason || "—" },
            {
              key: "qtyDelta",
              label: t("common.quantity"),
              align: "right",
              render: (m) =>
                h("span", { class: m.qtyDelta >= 0 ? "success-text" : "danger-text", text: `${m.qtyDelta > 0 ? "+" : ""}${m.qtyDelta}` }),
            },
          ],
        }),
      );
    })
    .catch(() => {});

  // ------------------------------------------------------------------ vencimientos
  if (expiring.length > 0) {
    const section = h("div", { class: "section" });
    section.appendChild(h("div", { class: "section-head" }, h("h2", { text: t("stock.expiringTitle") })));
    section.appendChild(
      dataTable({
        rows: expiring,
        pageSize: 15,
        columns: [
          { key: "productName", label: t("products.title") },
          { key: "code", label: t("stock.lotCode"), render: (row) => h("span", { class: "mono", text: row.code }) },
          { key: "expiryDate", label: t("stock.expiry"), render: (row) => fmtDate(row.expiryDate) },
          { key: "qtyRemaining", label: t("stock.remaining"), align: "right" },
          {
            key: "daysLeft",
            label: t("common.status"),
            render: (row) =>
              row.daysLeft < 0
                ? badge(t("stock.expired"), "red")
                : badge(t("stock.soon", { days: row.daysLeft }), "amber"),
          },
        ],
      }),
    );
    page.appendChild(section);
  }

  search.addEventListener("input", debounce(() => {
    state.filter.search = search.value;
    reload();
  }, 200));
  categorySelect.addEventListener("change", () => {
    state.filter.categoryId = categorySelect.value ? Number(categorySelect.value) : null;
    reload();
  });
  lowCheck.addEventListener("change", () => {
    state.filter.lowStock = lowCheck.checked;
    reload();
  });
  inactiveCheck.addEventListener("change", () => {
    state.filter.includeInactive = inactiveCheck.checked;
    reload();
  });

  await reload();
  return () => {};
}

function metric(label, value, foot, tone = "") {
  return h(
    "div",
    { class: `card metric ${tone}` },
    h("div", { class: "metric-label", text: label }),
    h("div", { class: "metric-value", text: value, style: { fontSize: "var(--text-2xl)" } }),
    h("div", { class: "metric-foot", text: foot }),
  );
}
