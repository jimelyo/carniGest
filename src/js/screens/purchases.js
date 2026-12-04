import { api } from "../api.js";
import { t } from "../i18n.js";
import {
  centsToInput,
  fmtDate,
  fmtMoney,
  fmtPercent,
  gramsToInput,
  parseAmountToCents,
  parseWeightToGrams,
  todayIso,
} from "../format.js";
import { icon } from "../icons.js";
import { store } from "../store.js";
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
  statusBadge,
  textInput,
  toast,
} from "../ui.js";

export async function render(root) {
  root.innerHTML = "";
  const state = {
    filter: { supplierId: null, status: "ALL" },
    rows: [],
    suppliers: [],
    products: [],
    vatRates: [],
  };
  const [suppliers, products, vatRates] = await Promise.all([
    api.suppliers(),
    api.products({ status: "active" }),
    api.vatRates(),
  ]);
  state.suppliers = suppliers.filter((s) => s.active);
  state.products = products.filter((p) => p.active);
  state.vatRates = vatRates.filter((r) => r.active);

  const page = h("div", { class: "page" });
  page.appendChild(
    pageHeader(t("purchases.title"), t("purchases.subtitle"), [
      h(
        "button",
        { class: "btn btn-primary", type: "button", onclick: () => openEditor() },
        icon("plus", 15),
        t("purchases.newPurchase"),
      ),
    ]),
  );

  const supplierFilter = selectInput([
    { value: "", label: t("common.all") },
    ...state.suppliers.map((s) => ({ value: String(s.id), label: s.name })),
  ]);
  const statusFilter = selectInput([
    { value: "ALL", label: t("common.all") },
    { value: "DRAFT", label: t("purchases.draft") },
    { value: "RECEIVED", label: t("purchases.received") },
    { value: "VOID", label: t("purchases.voided") },
  ]);
  page.appendChild(h("div", { class: "toolbar" }, supplierFilter, statusFilter, h("div", { class: "spacer" })));
  const tableHost = h("div");
  page.appendChild(tableHost);
  root.appendChild(page);

  async function reload() {
    tableHost.innerHTML = "";
    tableHost.appendChild(loadingBlock());
    try {
      state.rows = await api.purchases({
        supplierId: state.filter.supplierId,
        status: state.filter.status,
      });
      renderTable();
    } catch (error) {
      tableHost.innerHTML = "";
      tableHost.appendChild(notice("danger", error.message));
    }
  }

  function renderTable() {
    tableHost.innerHTML = "";
    if (state.rows.length === 0) {
      tableHost.appendChild(
        h(
          "div",
          { class: "card" },
          emptyState("truck", t("purchases.empty"), t("purchases.emptyHint"), h(
            "button",
            { class: "btn btn-primary", type: "button", onclick: () => openEditor() },
            icon("plus", 15),
            t("purchases.newPurchase"),
          )),
        ),
      );
      return;
    }
    tableHost.appendChild(
      dataTable({
        rows: state.rows,
        columns: [
          { key: "purchaseDate", label: t("common.date"), render: (row) => fmtDate(row.purchaseDate) },
          { key: "supplierName", label: t("purchases.supplier"), render: (row) => h("span", { text: row.supplierName, style: { fontWeight: "600" } }) },
          { key: "docNumber", label: t("purchases.docNumber"), render: (row) => h("span", { class: "mono", text: row.docNumber || "—" }) },
          { key: "totalCents", label: t("common.total"), align: "right", render: (row) => fmtMoney(row.totalCents) },
          { key: "status", label: t("common.status"), render: (row) => statusBadge(row.status) },
          {
            key: "paid",
            label: t("purchases.paid"),
            render: (row) =>
              row.status === "RECEIVED"
                ? badge(row.paid ? t("purchases.paid") : t("purchases.pending"), row.paid ? "green" : "amber")
                : "—",
          },
          {
            key: "actions",
            label: "",
            sortable: false,
            align: "right",
            render: (row) =>
              h(
                "div",
                { class: "row", style: { justifyContent: "flex-end" } },
                h("button", { class: "btn btn-sm", type: "button", onclick: () => openDetail(row.id) }, t("common.view")),
              ),
          },
        ],
      }),
    );
  }

  supplierFilter.addEventListener("change", () => {
    state.filter.supplierId = supplierFilter.value ? Number(supplierFilter.value) : null;
    reload();
  });
  statusFilter.addEventListener("change", () => {
    state.filter.status = statusFilter.value;
    reload();
  });

  // ------------------------------------------------------------------ detalle
  async function openDetail(id) {
    const body = h("div");
    const modal = openModal({ title: t("purchases.details"), width: "wide", body });
    body.appendChild(loadingBlock());
    try {
      const purchase = await api.purchase(id);
      body.innerHTML = "";
      body.appendChild(
        h(
          "div",
          { class: "stack" },
          h(
            "div",
            { class: "row wrap" },
            h("strong", { text: purchase.supplierName }),
            statusBadge(purchase.status),
            h("span", { class: "muted", text: `${t("purchases.docNumber")}: ${purchase.docNumber || "—"}` }),
            h("span", { class: "muted", text: fmtDate(purchase.purchaseDate) }),
          ),
          h("div", { class: "muted", text: `${t("purchases.createdBy")}: ${purchase.userName}` }),
        ),
      );
      const table = h("table", { class: "table compact" });
      table.appendChild(
        h("thead", {}, h("tr", {}, h("th", { text: t("purchases.product") }), h("th", { class: "num", text: t("purchases.qty") }), h("th", { class: "num", text: t("purchases.unitCost") }), h("th", { class: "num", text: t("purchases.vat") }), h("th", { class: "num", text: t("purchases.lineTotal") }), h("th", { text: t("purchases.lotCode") }))),
      );
      const tbody = h("tbody");
      for (const line of purchase.lines) {
        tbody.appendChild(
          h(
            "tr",
            {},
            h("td", { text: line.productName }),
            h("td", { class: "num", text: line.saleMode === "WEIGHT" ? `${gramsToInput(line.qty)} kg` : `${line.qty} ud.` }),
            h("td", { class: "num", text: fmtMoney(line.unitCostCents) }),
            h("td", { class: "num", text: fmtPercent(line.vatBps) }),
            h("td", { class: "num", text: fmtMoney(line.lineTotalCents) }),
            h("td", { class: "mono", text: line.lotCode || "—" }),
          ),
        );
      }
      table.appendChild(tbody);
      body.appendChild(h("div", { class: "table-wrap", style: { marginTop: "12px" } }, table));
      body.appendChild(
        h(
          "div",
          { class: "pay-summary", style: { marginTop: "12px" } },
          h("div", { class: "row" }, h("span", { text: t("purchases.net") }), h("span", { text: fmtMoney(purchase.totalCents - purchase.vatTotalCents - purchase.reTotalCents) })),
          h("div", { class: "row" }, h("span", { text: t("purchases.vatTotal") }), h("span", { text: fmtMoney(purchase.vatTotalCents) })),
          purchase.reTotalCents ? h("div", { class: "row" }, h("span", { text: t("purchases.reTotal") }), h("span", { text: fmtMoney(purchase.reTotalCents) })) : null,
          h("div", { class: "row" }, h("span", { class: "total", text: t("purchases.total") }), h("span", { class: "total", text: fmtMoney(purchase.totalCents) })),
        ),
      );

      const footer = [h("button", { class: "btn", type: "button", text: t("common.close"), onclick: () => modal.close() })];
      if (purchase.status === "DRAFT") {
        footer.push(
          h(
            "button",
            {
              class: "btn btn-primary",
              type: "button",
              onclick: async () => {
                const ok = await confirmAction({ title: t("purchases.receive"), message: t("purchases.receiveConfirm") });
                if (!ok) return;
                try {
                  await api.receivePurchase(purchase.id);
                  modal.close();
                  toast(t("purchases.receivedOk"), { type: "success" });
                  reload();
                } catch (error) {
                  errorToast(error);
                }
              },
            },
            t("purchases.receive"),
          ),
        );
      }
      if (purchase.status === "RECEIVED") {
        footer.push(
          h(
            "button",
            {
              class: "btn",
              type: "button",
              onclick: async () => {
                try {
                  await api.markPurchasePaid(purchase.id, !purchase.paid);
                  modal.close();
                  reload();
                } catch (error) {
                  errorToast(error);
                }
              },
            },
            purchase.paid ? t("purchases.markPending") : t("purchases.markPaid"),
          ),
          h(
            "button",
            {
              class: "btn btn-danger",
              type: "button",
              onclick: async () => {
                const ok = await confirmAction({ title: t("purchases.void"), message: t("purchases.voidConfirm"), danger: true });
                if (!ok) return;
                try {
                  await api.voidPurchase(purchase.id);
                  modal.close();
                  toast(t("purchases.voidedOk"), { type: "success" });
                  reload();
                } catch (error) {
                  errorToast(error);
                }
              },
            },
            t("purchases.void"),
          ),
        );
      }
      modal.footer?.remove();
      modal.dialog.appendChild(h("div", { class: "modal-foot" }, footer));
    } catch (error) {
      body.innerHTML = "";
      body.appendChild(notice("danger", error.message));
    }
  }

  // ------------------------------------------------------------------ editor
  function openEditor() {
    if (state.suppliers.length === 0) {
      toast(t("purchases.noSuppliers"), { type: "warning" });
      return;
    }
    if (state.products.length === 0) {
      toast(t("purchases.noProducts"), { type: "warning" });
      return;
    }
    const lines = [];
    const supplier = selectInput(
      state.suppliers.map((s) => ({ value: String(s.id), label: s.name })),
    );
    const docNumber = textInput({ placeholder: "A-2026/123" });
    const dateInput = h("input", { class: "input", type: "date", value: todayIso() });
    const paidCheck = h("input", { type: "checkbox" });
    const methodSelect = selectInput([
      { value: "CASH", label: t("payment.CASH") },
      { value: "CARD", label: t("payment.CARD") },
      { value: "BIZUM", label: t("payment.BIZUM") },
    ]);
    const notes = textInput({ placeholder: t("common.optionalNotes") });
    const linesHost = h("div", { class: "stack" });
    const totalsBox = h("div", { class: "pay-summary", style: { marginTop: "14px" } });

    const modal = openModal({
      title: t("purchases.newPurchase"),
      width: "wide",
      body: [
        h(
          "div",
          { class: "form-grid" },
          field(t("purchases.supplier"), supplier, { required: true }),
          field(t("purchases.docNumber"), docNumber),
          field(t("purchases.purchaseDate"), dateInput, { required: true }),
          field(t("payment.method"), methodSelect),
          field(t("common.notes"), notes, { className: "span-2" }),
          h("div", { class: "span-2 row" }, h("label", { class: "check" }, paidCheck, t("purchases.paid"))),
        ),
        h("div", { class: "divider" }),
        h("div", { class: "section-head" }, h("h2", { text: t("purchases.lines") }), h("div", { class: "spacer" }), h(
          "button",
          { class: "btn btn-sm", type: "button", onclick: () => addLine() },
          icon("plus", 14),
          t("purchases.addLine"),
        )),
        linesHost,
        totalsBox,
      ],
      footer: [
        h("button", { class: "btn", type: "button", text: t("common.cancel"), onclick: () => modal.close() }),
        h("button", {
          class: "btn",
          type: "button",
          text: t("purchases.saveDraft"),
          onclick: () => save(false),
        }),
        h("button", {
          class: "btn btn-primary",
          type: "button",
          text: t("purchases.saveAndReceive"),
          onclick: () => save(true),
        }),
      ],
    });

    function addLine() {
      const line = {
        productId: state.products[0]?.id,
        qty: "",
        cost: "",
        vat: String(state.products[0]?.vatBps ?? 1000),
        lotCode: "",
        expiry: "",
        origin: {
          birthCountry: "",
          rearingCountry: "",
          slaughterCountry: "",
          slaughterhouseNo: "",
          cuttingPlantNo: "",
          slaughterDate: "",
          packingDate: "",
        },
      };
      lines.push(line);
      renderLines();
      updatePreview();
    }

    function productFor(line) {
      return state.products.find((p) => p.id === line.productId);
    }

    function renderLines() {
      linesHost.innerHTML = "";
      if (lines.length === 0) {
        linesHost.appendChild(
          h(
            "div",
            { class: "muted", style: { padding: "12px 0" } },
            t("purchases.noLines"),
          ),
        );
        return;
      }
      lines.forEach((line, index) => {
        const product = productFor(line);
        const productSelect = selectInput(
          state.products.map((p) => ({
            value: String(p.id),
            label: `${p.name} (${p.internalCode})`,
          })),
          {
            value: String(line.productId),
            onchange: (event) => {
              line.productId = Number(event.target.value);
              const selected = state.products.find((p) => p.id === line.productId);
              if (selected) line.vat = String(selected.vatBps);
              renderLines();
              updatePreview();
            },
          },
        );
        const qtyInput = numberInput({
          value: line.qty,
          placeholder: product?.saleMode === "WEIGHT" ? "kg" : "ud.",
          oninput: (event) => {
            line.qty = event.target.value;
            updatePreview();
          },
        });
        const costInput = numberInput({
          value: line.cost,
          placeholder: "0,00",
          oninput: (event) => {
            line.cost = event.target.value;
            updatePreview();
          },
        });
        const vatSelect = selectInput(
          state.vatRates.map((rate) => ({ value: String(rate.bps), label: `${rate.label} (${fmtPercent(rate.bps)})` })),
          {
            value: line.vat,
            onchange: (event) => {
              line.vat = event.target.value;
              updatePreview();
            },
          },
        );
        const lotInput = textInput({
          value: line.lotCode,
          placeholder: t("purchases.lotCode"),
          oninput: (event) => (line.lotCode = event.target.value),
        });
        const expiryInput = h("input", {
          class: "input",
          type: "date",
          value: line.expiry,
          oninput: (event) => (line.expiry = event.target.value),
        });

        const originDetails = h("details", { style: { marginTop: "8px" } });
        originDetails.appendChild(h("summary", { class: "muted", text: t("purchases.origin"), style: { cursor: "pointer", fontSize: "12px" } }));
        const originGrid = h("div", { class: "form-grid", style: { marginTop: "8px" } });
        const originFields = [
          ["birthCountry", t("purchases.birthCountry")],
          ["rearingCountry", t("purchases.rearingCountry")],
          ["slaughterCountry", t("purchases.slaughterCountry")],
          ["slaughterhouseNo", t("purchases.slaughterhouse")],
          ["cuttingPlantNo", t("purchases.cuttingPlant")],
        ];
        for (const [key, label] of originFields) {
          const input = textInput({
            value: line.origin[key],
            oninput: (event) => (line.origin[key] = event.target.value),
          });
          originGrid.appendChild(field(label, input));
        }
        const slaughterDate = h("input", {
          class: "input",
          type: "date",
          value: line.origin.slaughterDate,
          oninput: (event) => (line.origin.slaughterDate = event.target.value),
        });
        const packingDate = h("input", {
          class: "input",
          type: "date",
          value: line.origin.packingDate,
          oninput: (event) => (line.origin.packingDate = event.target.value),
        });
        originGrid.appendChild(field(t("purchases.slaughterDate"), slaughterDate));
        originGrid.appendChild(field(t("purchases.packingDate"), packingDate));
        originDetails.appendChild(originGrid);

        linesHost.appendChild(
          h(
            "div",
            { class: "card", style: { padding: "12px", background: "var(--surface-2)" } },
            h(
              "div",
              { class: "row", style: { alignItems: "flex-end", flexWrap: "wrap" } },
              h("div", { style: { flex: "2 1 220px" } }, field(t("purchases.product"), productSelect)),
              h("div", { style: { flex: "1 1 110px" } }, field(t("purchases.qty"), qtyInput)),
              h("div", { style: { flex: "1 1 110px" } }, field(t("purchases.unitCost"), costInput)),
              h("div", { style: { flex: "1 1 130px" } }, field(t("purchases.vat"), vatSelect)),
              h(
                "button",
                {
                  class: "btn btn-icon",
                  type: "button",
                  title: t("purchases.deleteLine"),
                  "aria-label": t("purchases.deleteLine"),
                  onclick: () => {
                    lines.splice(index, 1);
                    renderLines();
                    updatePreview();
                  },
                },
                icon("trash", 16),
              ),
            ),
            product?.trackLots
              ? h(
                  "div",
                  { class: "form-grid", style: { marginTop: "6px" } },
                  field(t("purchases.lotCode"), lotInput, { required: true }),
                  field(t("purchases.expiry"), expiryInput),
                )
              : null,
            product?.trackLots ? originDetails : null,
          ),
        );
      });
    }

    const updatePreview = debounce(async () => {
      const payload = buildInput();
      if (!payload) return;
      try {
        const preview = await api.previewPurchase(payload);
        totalsBox.innerHTML = "";
        totalsBox.append(
          h("div", { class: "row" }, h("span", { text: t("purchases.net") }), h("span", { text: fmtMoney(preview.netTotalCents) })),
          h("div", { class: "row" }, h("span", { text: t("purchases.vatTotal") }), h("span", { text: fmtMoney(preview.vatTotalCents) })),
          h("div", { class: "row" }, h("span", { text: t("purchases.reTotal") }), h("span", { text: fmtMoney(preview.reTotalCents) })),
          h("div", { class: "row" }, h("span", { class: "total", text: t("purchases.totalPreview") }), h("span", { class: "total", text: fmtMoney(preview.totalCents) })),
        );
      } catch (error) {
        totalsBox.innerHTML = "";
        totalsBox.appendChild(h("div", { class: "field-error", text: error.message }));
      }
    }, 220);

    function buildInput() {
      if (!supplier.value) return null;
      const prepared = [];
      for (const line of lines) {
        const product = productFor(line);
        if (!product) continue;
        const rawQty = line.qty.trim();
        const rawCost = line.cost.trim();
        if (!rawQty || !rawCost) continue;
        const qty = product.saleMode === "WEIGHT" ? parseWeightToGrams(rawQty) : Number.parseInt(rawQty, 10);
        const cost = parseAmountToCents(rawCost);
        if (!qty || qty <= 0 || cost === null || cost < 0) continue;
        prepared.push({
          productId: line.productId,
          qty,
          unitCostCents: cost,
          vatBps: Number(line.vat),
          reBps: store.get("vat_regime") === "RE" ? state.vatRates.find((r) => r.bps === Number(line.vat))?.reBps ?? 0 : 0,
          lotCode: line.lotCode.trim() || null,
          expiryDate: line.expiry || null,
          origin: line.origin,
        });
      }
      if (prepared.length === 0) return null;
      return {
        supplierId: Number(supplier.value),
        docNumber: docNumber.value.trim(),
        purchaseDate: dateInput.value,
        notes: notes.value.trim() || null,
        paid: paidCheck.checked,
        paymentMethod: methodSelect.value,
        lines: prepared,
      };
    }

    async function save(receive) {
      const input = buildInput();
      if (!input) {
        toast(t("purchases.noLines"), { type: "warning" });
        return;
      }
      try {
        const id = await api.createPurchase(input);
        if (receive) {
          await api.receivePurchase(id);
          toast(t("purchases.receivedOk"), { type: "success" });
        } else {
          toast(t("common.saved"), { type: "success" });
        }
        modal.close();
        reload();
      } catch (error) {
        errorToast(error);
      }
    }

    addLine();
    renderLines();
  }

  await reload();
  return () => {};
}

