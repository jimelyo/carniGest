import { api } from "../api.js";
import { t } from "../i18n.js";
import {
  fmtDate,
  fmtDateTime,
  fmtMoney,
  fmtPercent,
  fmtQty,
  parseAmountToCents,
  parseWeightToGrams,
  todayIso,
} from "../format.js";
import { icon } from "../icons.js";
import { store } from "../store.js";
import { printSale, draftInvoiceHtml } from "../ticket.js";
import {
  badge,
  errorToast,
  field,
  h,
  loadingBlock,
  notice,
  openModal,
  pageHeader,
  printDocument,
  selectInput,
  textInput,
  textareaInput,
  toast,
} from "../ui.js";

const FISCAL_TONE = {
  SIN_REGISTRO: "gray",
  PENDIENTE: "amber",
  ACEPTADO: "green",
  ACEPTADO_CON_ERRORES: "amber",
  RECHAZADO: "red",
  ERROR: "red",
};

const filterState = { from: "", to: "", search: "" };

export async function render(root) {
  root.innerHTML = "";
  root.appendChild(loadingBlock());
  let invoices;
  let drafts;
  let customers;
  let products;
  let methods;
  let cash;
  try {
    [invoices, drafts, customers, products, methods, cash] = await Promise.all([
      api.invoices(filterState),
      api.invoiceDrafts(),
      api.customers(null, false),
      api.products({}),
      api.paymentMethods(),
      api.cashStatus(),
    ]);
  } catch (error) {
    root.innerHTML = "";
    errorToast(error);
    return;
  }
  root.innerHTML = "";

  const page = h("div", { class: "page" });
  page.appendChild(
    pageHeader(t("invoices.title"), t("invoices.subtitle"), [
      h(
        "button",
        { class: "btn", type: "button", onclick: () => openConvert() },
        icon("receipt", 15),
        t("invoices.convert"),
      ),
      h(
        "button",
        { class: "btn btn-primary", type: "button", onclick: () => openEditor(null) },
        icon("plus", 15),
        t("invoices.new"),
      ),
    ]),
  );
  root.appendChild(page);

  if (!cash.open) {
    page.appendChild(notice("warning", t("invoices.cashClosed"), "alert"));
  }

  // ------------------------------------------------------------------ filtros
  const fromInput = h("input", { class: "input", type: "date", value: filterState.from });
  const toInput = h("input", { class: "input", type: "date", value: filterState.to });
  const searchInput = textInput({
    value: filterState.search,
    placeholder: t("invoices.filterSearch"),
    onkeydown: (event) => {
      if (event.key === "Enter") applyFilter();
    },
  });
  page.appendChild(
    h(
      "div",
      { class: "toolbar" },
      h("span", { class: "muted", text: t("invoices.filterFrom") }),
      fromInput,
      h("span", { class: "muted", text: t("invoices.filterTo") }),
      toInput,
      h("div", { class: "searchbar" }, icon("search", 16), searchInput),
      h(
        "button",
        { class: "btn", type: "button", onclick: () => applyFilter() },
        t("invoices.filterApply"),
      ),
      h(
        "button",
        {
          class: "btn btn-ghost",
          type: "button",
          onclick: () => {
            filterState.from = "";
            filterState.to = "";
            filterState.search = "";
            fromInput.value = "";
            toInput.value = "";
            searchInput.value = "";
            render(root);
          },
        },
        t("invoices.filterClear"),
      ),
    ),
  );

  function applyFilter() {
    filterState.from = fromInput.value;
    filterState.to = toInput.value;
    filterState.search = searchInput.value.trim();
    render(root);
  }

  // ------------------------------------------------------------------ facturas
  page.appendChild(
    h(
      "section",
      { class: "card" },
      h(
        "div",
        { class: "card-head" },
        h("h2", { text: t("invoices.title") }),
        h("span", { class: "hint", text: invoices.length === 1 ? t("common.rowOne") : t("common.rows", { n: invoices.length }) }),
      ),
      h(
        "div",
        { class: "card-body" },
        invoicesTable(invoices),
      ),
    ),
  );

  // ------------------------------------------------------------------ borradores
  if (drafts.length > 0) {
    page.appendChild(
      h(
        "section",
        { class: "card" },
        h(
          "div",
          { class: "card-head" },
          h("h2", { text: t("invoices.drafts") }),
          h("span", { class: "hint", text: t("invoices.draftsHint") }),
        ),
        h(
          "div",
          { class: "card-body" },
          h(
            "table",
            { class: "table" },
            h(
              "thead",
              {},
              h(
                "tr",
                {},
                h("th", { text: t("invoices.customer") }),
                h("th", { text: t("invoices.draftTotal"), class: "r" }),
                h("th", { text: t("invoices.draftUpdated") }),
                h("th", { text: "" }),
              ),
            ),
            h(
              "tbody",
              {},
              ...drafts.map((draft) =>
                h(
                  "tr",
                  {},
                  h("td", { text: draft.customerName }),
                  h("td", { class: "r", text: fmtMoney(draft.totalCents) }),
                  h("td", { text: fmtDateTime(draft.updatedAt) }),
                  h(
                    "td",
                    { class: "r" },
                    h(
                      "div",
                      { class: "row", style: { gap: "6px", justifyContent: "flex-end" } },
                      h(
                        "button",
                        {
                          class: "btn btn-sm",
                          type: "button",
                          title: t("invoices.printPdfHint"),
                          onclick: () => viewDraft(draft),
                        },
                        icon("eye", 14),
                        t("invoices.view"),
                      ),
                      h(
                        "button",
                        {
                          class: "btn btn-sm",
                          type: "button",
                          title: t("invoices.printPdfHint"),
                          onclick: () => printDraft(draft),
                        },
                        icon("printer", 14),
                        t("invoices.printPdf"),
                      ),
                      h(
                        "button",
                        { class: "btn btn-sm", type: "button", onclick: () => openEditor(draft) },
                        icon("edit", 14),
                        t("invoices.edit"),
                      ),
                      h(
                        "button",
                        {
                          class: "btn btn-sm btn-ghost",
                          type: "button",
                          onclick: async () => {
                            try {
                              await api.deleteInvoiceDraft(draft.id);
                              toast(t("common.deleted"), { type: "success" });
                              await render(root);
                            } catch (error) {
                              errorToast(error);
                            }
                          },
                        },
                        icon("trash", 14),
                      ),
                    ),
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }

  function invoicesTable(rows) {
    if (!rows.length) {
      return h(
        "div",
        { class: "empty" },
        icon("receipt", 44),
        h("h3", { text: t("invoices.noInvoices") }),
        h("p", { text: t("invoices.noInvoicesHint") }),
      );
    }
    return h(
      "table",
      { class: "table" },
      h(
        "thead",
        {},
        h(
          "tr",
          {},
          h("th", { text: t("invoices.number") }),
          h("th", { text: t("invoices.date") }),
          h("th", { text: t("invoices.customer") }),
          h("th", { text: t("invoices.base"), class: "r" }),
          h("th", { text: t("invoices.vat"), class: "r" }),
          h("th", { text: t("invoices.total"), class: "r" }),
          h("th", { text: t("invoices.fiscal") }),
          h("th", { text: "" }),
        ),
      ),
      h(
        "tbody",
        {},
        ...rows.map((row) =>
          h(
            "tr",
            {},
            h("td", {}, h("span", { class: "mono", text: row.fullNumber })),
            h("td", { text: fmtDate(row.createdAt) }),
            h(
              "td",
              {},
              h("div", { text: row.customerName || "—" }),
              row.customerNif ? h("div", { class: "small muted", text: row.customerNif }) : null,
            ),
            h("td", { class: "r", text: fmtMoney(row.baseCents) }),
            h("td", { class: "r", text: fmtMoney(row.vatCents) }),
            h("td", { class: "r", text: fmtMoney(row.totalCents) }),
            h(
              "td",
              {},
              badge(
                t(`invoices.fiscalStatus.${row.fiscalStatus}`),
                FISCAL_TONE[row.fiscalStatus] || "gray",
              ),
            ),
            h(
              "td",
              { class: "r" },
              h(
                "button",
                { class: "btn btn-sm", type: "button", onclick: () => openDetail(row.id) },
                icon("eye", 14),
                t("invoices.view"),
              ),
            ),
          ),
        ),
      ),
    );
  }

  // ------------------------------------------------------------------ borrador: ver / imprimir
  async function draftDataFromDraft(draft) {
    const customer = customers.find((c) => c.id === draft.customerId);
    const preview = await api.previewSale({
      docType: "INVOICE",
      customerId: draft.customerId,
      notes: draft.notes,
      lines: draft.lines,
      payments: [],
    });
    return makeDraftData({
      customer,
      preview,
      paymentMethod: draft.paymentMethod,
      notes: draft.notes,
      createdAt: draft.updatedAt,
    });
  }

  async function viewDraft(draft) {
    try {
      const data = await draftDataFromDraft(draft);
      const html = draftInvoiceHtml(data, store.settings);
      const host = h("div", { class: "draft-preview" });
      host.innerHTML = html;
      const modal = openModal({
        title: t("invoices.draftTitle"),
        width: "wide",
        body: [notice("info", t("invoices.printPdfHint"), "printer"), host],
        footer: [
          h("button", { class: "btn", type: "button", text: t("common.close"), onclick: () => modal.close() }),
          h(
            "button",
            {
              class: "btn",
              type: "button",
              onclick: () => {
                modal.close();
                openEditor(draft);
              },
            },
            icon("edit", 15),
            t("invoices.edit"),
          ),
          h(
            "button",
            {
              class: "btn btn-primary",
              type: "button",
              onclick: () => printDocument(html, "report"),
            },
            icon("printer", 15),
            t("invoices.printPdf"),
          ),
        ],
      });
    } catch (error) {
      errorToast(error);
    }
  }

  async function printDraft(draft) {
    try {
      const data = await draftDataFromDraft(draft);
      printDocument(draftInvoiceHtml(data, store.settings), "report");
    } catch (error) {
      errorToast(error);
    }
  }

  // ------------------------------------------------------------------ detalle
  async function openDetail(id) {
    try {
      const detail = await api.invoice(id);
      const sale = detail.sale;
      const modal = openModal({
        title: `${t("invoices.detailTitle")} ${sale.fullNumber}`,
        subtitle: `${fmtDateTime(sale.createdAt)} · ${sale.userName}`,
        width: "wide",
        body: [
          h(
            "div",
            { class: "grid cols-2", style: { gap: "16px" } },
            h(
              "div",
              { class: "stack" },
              h("strong", { text: sale.customerName || "—" }),
              sale.customerNif ? h("span", { class: "muted", text: `NIF: ${sale.customerNif}` }) : null,
              sale.customerAddress ? h("span", { class: "muted", text: sale.customerAddress }) : null,
              h(
                "span",
                { class: "muted", text: `${sale.customerPostalCode || ""} ${sale.customerCity || ""}`.trim() },
              ),
            ),
            h(
              "div",
              { class: "stack", style: { alignItems: "flex-end" } },
              badge(
                t(`invoices.fiscalStatus.${detail.fiscalStatus}`),
                FISCAL_TONE[detail.fiscalStatus] || "gray",
              ),
              detail.fiscalCode ? h("span", { class: "muted", text: detail.fiscalCode }) : null,
              h("span", { class: "muted", text: `Base ${fmtMoney(sale.baseTotalCents)} · IVA ${fmtMoney(sale.vatTotalCents)}` }),
              h("strong", { class: "total", text: fmtMoney(sale.totalCents) }),
            ),
          ),
          h("div", { class: "sep" }),
          h(
            "table",
            { class: "table" },
            h(
              "thead",
              {},
              h(
                "tr",
                {},
                h("th", { text: t("invoices.product") }),
                h("th", { text: t("invoices.quantity"), class: "r" }),
                h("th", { text: t("invoices.price"), class: "r" }),
                h("th", { text: t("invoices.total"), class: "r" }),
              ),
            ),
            h(
              "tbody",
              {},
              ...sale.lines.map((line) =>
                h(
                  "tr",
                  {},
                  h("td", { text: line.productName }),
                  h("td", {
                    class: "r",
                    text:
                      line.saleMode === "WEIGHT"
                        ? fmtQty("WEIGHT", line.qty)
                        : `${line.qty} ud.`,
                  }),
                  h("td", {
                    class: "r",
                    text:
                      line.saleMode === "WEIGHT"
                        ? `${fmtMoney(line.unitPriceCents)}/kg`
                        : fmtMoney(line.unitPriceCents),
                  }),
                  h("td", { class: "r", text: fmtMoney(line.lineTotalCents) }),
                ),
              ),
            ),
          ),
          sale.notes ? h("p", { class: "muted", text: sale.notes }) : null,
          notice("info", t("invoices.immutable"), "info"),
        ],
        footer: [
          h("button", { class: "btn", type: "button", text: t("common.close"), onclick: () => modal.close() }),
          h(
            "button",
            { class: "btn", type: "button", onclick: () => duplicateInvoice(sale) },
            icon("receipt", 15),
            t("invoices.duplicate"),
          ),
          h(
            "button",
            {
              class: "btn btn-primary",
              type: "button",
              onclick: () => printSale(sale, store.settings, { invoice: true }),
            },
            icon("printer", 15),
            t("invoices.print"),
          ),
        ],
      });
    } catch (error) {
      errorToast(error);
    }
  }

  async function duplicateInvoice(sale) {
    try {
      const method = Math.max(
        0,
        methods.findIndex((m) => m.code === (sale.payments[0]?.method || "CASH")),
      );
      const draft = await api.saveInvoiceDraft({
        id: null,
        customerId: sale.customerId,
        paymentMethod: methods[method]?.code || "CASH",
        notes: sale.notes,
        lines: sale.lines.map((line) => ({
          productId: line.productId,
          qty: line.qty,
          discountBps: line.discountBps,
          unitPriceCents: line.unitPriceCents,
        })),
      });
      document.querySelectorAll("dialog[open]").forEach((d) => d.close());
      await openEditor(draft);
    } catch (error) {
      errorToast(error);
    }
  }

  // ------------------------------------------------------------------ convertir
  async function openConvert() {
    const dateInput = h("input", { class: "input", type: "date", value: todayIso() });
    const customerSelect = selectInput(customerOptions(customers), { value: "" });
    const ticketsHost = h("div");
    let selected = null;

    const modal = openModal({
      title: t("invoices.convertTitle"),
      width: "wide",
      body: [
        notice("info", t("invoices.convertHint"), "info"),
        h(
          "div",
          { class: "form-grid" },
          field(t("invoices.convertDate"), dateInput),
          field(t("invoices.customerLabel"), customerSelect),
        ),
        h(
          "div",
          { class: "row", style: { gap: "8px" } },
          h(
            "button",
            { class: "btn", type: "button", onclick: () => loadTickets() },
            icon("search", 15),
            t("invoices.searchTickets"),
          ),
          h("span", { class: "muted", text: selected ? t("invoices.selected") : "" }),
        ),
        ticketsHost,
      ],
      footer: [
        h("button", { class: "btn", type: "button", text: t("common.cancel"), onclick: () => modal.close() }),
        h(
          "button",
          {
            class: "btn btn-primary",
            type: "button",
            text: t("invoices.convertNow"),
            onclick: async () => {
              if (!selected) {
                toast(t("invoices.select"), { type: "warning" });
                return;
              }
              if (!customerSelect.value) {
                toast(t("invoices.customerRequired"), { type: "warning" });
                return;
              }
              try {
                const result = await api.convertTicket(selected.id, Number(customerSelect.value));
                modal.close();
                showIssued(result.sale, t("invoices.converted"));
                await render(root);
              } catch (error) {
                errorToast(error);
              }
            },
          },
          t("invoices.convertNow"),
        ),
      ],
    });

    async function loadTickets() {
      ticketsHost.innerHTML = "";
      try {
        const tickets = await api.convertibleTickets(dateInput.value);
        if (!tickets.length) {
          ticketsHost.appendChild(notice("info", t("invoices.noTickets"), "info"));
          return;
        }
        ticketsHost.appendChild(
          h(
            "table",
            { class: "table" },
            h(
              "thead",
              {},
              h(
                "tr",
                {},
                h("th", { text: t("invoices.number") }),
                h("th", { text: t("invoices.date") }),
                h("th", { text: t("invoices.total"), class: "r" }),
                h("th", { text: "" }),
              ),
            ),
            h(
              "tbody",
              {},
              ...tickets.map((ticket) =>
                h(
                  "tr",
                  { class: selected?.id === ticket.id ? "selected-row" : "" },
                  h("td", {}, h("span", { class: "mono", text: ticket.fullNumber })),
                  h("td", { text: fmtDateTime(ticket.createdAt) }),
                  h("td", { class: "r", text: fmtMoney(ticket.totalCents) }),
                  h(
                    "td",
                    { class: "r" },
                    h(
                      "button",
                      {
                        class: "btn btn-sm",
                        type: "button",
                        onclick: () => {
                          selected = ticket;
                          loadTickets();
                        },
                      },
                      t("invoices.select"),
                    ),
                  ),
                ),
              ),
            ),
          ),
        );
      } catch (error) {
        errorToast(error);
      }
    }
    await loadTickets();
  }

  function showIssued(sale, title) {
    const modal = openModal({
      title,
      subtitle: sale.fullNumber,
      width: "narrow",
      body: [
        h("p", { text: `${t("invoices.customer")}: ${sale.customerName || "—"}` }),
        h("p", { class: "total", text: fmtMoney(sale.totalCents) }),
      ],
      footer: [
        h("button", { class: "btn", type: "button", text: t("common.close"), onclick: () => modal.close() }),
        h(
          "button",
          {
            class: "btn btn-primary",
            type: "button",
            onclick: () => printSale(sale, store.settings, { invoice: true }),
          },
          icon("printer", 15),
          t("invoices.print"),
        ),
      ],
    });
  }

  // ------------------------------------------------------------------ editor
  async function openEditor(draft) {
    root.innerHTML = "";
    const isEdit = Boolean(draft);
    const lines = draft
      ? draft.lines.map((line) => {
          const product = products.find((p) => p.id === line.productId);
          return {
            productId: line.productId,
            name: product?.name || `#${line.productId}`,
            saleMode: product?.saleMode || "UNIT",
            qty: line.qty,
            unitPriceCents: line.unitPriceCents ?? product?.priceCents ?? 0,
            discountBps: line.discountBps || 0,
          };
        })
      : [];
    let draftId = draft?.id || null;
    let selectedCustomerId = draft?.customerId ? String(draft.customerId) : "";
    let paymentMethod = draft?.paymentMethod || "CASH";
    let notes = draft?.notes || "";
    let previewTimer = null;

    const editor = h("div", { class: "page" });
    editor.appendChild(
      pageHeader(
        isEdit ? t("invoices.editTitle") : t("invoices.newTitle"),
        t("invoices.subtitle"),
        [
          h(
            "button",
            { class: "btn", type: "button", onclick: () => render(root) },
            t("invoices.back"),
          ),
        ],
      ),
    );
    root.appendChild(editor);

    const customerSelect = selectInput(customerOptions(customers), {
      value: selectedCustomerId,
      onchange: (event) => {
        selectedCustomerId = event.target.value;
        updateCustomerHint();
        schedulePreview();
      },
    });
    const methodSelect = selectInput(methodOptions(methods), {
      value: paymentMethod,
      onchange: (event) => {
        paymentMethod = event.target.value;
      },
    });
    const notesInput = textareaInput({
      value: notes,
      rows: 2,
      oninput: (event) => {
        notes = event.target.value;
      },
    });
    const customerHint = h("div", { class: "field-hint" });

    editor.appendChild(
      h(
        "section",
        { class: "card" },
        h("div", { class: "card-head" }, h("h2", { text: t("invoices.customerLabel") })),
        h(
          "div",
          { class: "card-body" },
          h(
            "div",
            { class: "form-grid" },
            field(
              t("invoices.customer"),
              h(
                "div",
                { class: "row", style: { gap: "8px", alignItems: "center" } },
                customerSelect,
                h(
                  "button",
                  {
                    class: "btn btn-sm",
                    type: "button",
                    onclick: () => openCustomerForm(),
                  },
                  icon("plus", 14),
                  t("invoices.newCustomer"),
                ),
              ),
            ),
            field(t("invoices.paymentMethod"), methodSelect),
            field(t("invoices.notes"), notesInput),
          ),
          customerHint,
        ),
      ),
    );

    // Línea nueva
    const productSelect = selectInput(
      [{ value: "", label: t("invoices.product") }, ...products.filter((p) => p.active !== false).map((p) => ({
        value: String(p.id),
        label: `${p.name} · ${fmtMoney(p.priceCents)}${p.saleMode === "WEIGHT" ? "/kg" : ""}`,
      }))],
      { value: "" },
    );
    const qtyInput = h("input", { class: "input", inputmode: "decimal", placeholder: "0,000" });
    const priceInput = h("input", { class: "input", inputmode: "decimal", placeholder: "0,00" });
    const discountInput = h("input", {
      class: "input",
      inputmode: "decimal",
      placeholder: "0",
      value: "0",
    });
    productSelect.addEventListener("change", () => {
      const product = products.find((p) => String(p.id) === productSelect.value);
      if (product) {
        priceInput.value = fmtMoney(product.priceCents).replace(/\s*€/u, "");
        qtyInput.placeholder = product.saleMode === "WEIGHT" ? "kg" : "ud.";
      }
    });

    const addButton = h(
      "button",
      {
        class: "btn btn-primary",
        type: "button",
        onclick: () => {
          const product = products.find((p) => String(p.id) === productSelect.value);
          if (!product) {
            toast(t("invoices.product"), { type: "warning" });
            return;
          }
          const qty =
            product.saleMode === "WEIGHT"
              ? parseWeightToGrams(qtyInput.value)
              : Number.parseInt(qtyInput.value, 10);
          if (!qty || qty <= 0) {
            toast(t("common.invalidNumber"), { type: "error" });
            return;
          }
          const price = priceInput.value.trim()
            ? parseAmountToCents(priceInput.value)
            : product.priceCents;
          const discount = Number.parseFloat((discountInput.value || "0").replace(",", ".")) || 0;
          lines.push({
            productId: product.id,
            name: product.name,
            saleMode: product.saleMode,
            qty,
            unitPriceCents: price,
            discountBps: Math.round(discount * 100),
          });
          qtyInput.value = "";
          discountInput.value = "0";
          renderLines();
        },
      },
      icon("plus", 15),
      t("invoices.addLine"),
    );

    editor.appendChild(
      h(
        "section",
        { class: "card" },
        h("div", { class: "card-head" }, h("h2", { text: t("invoices.product") })),
        h(
          "div",
          { class: "card-body" },
          h(
            "div",
            { class: "form-grid cols-4" },
            field(t("invoices.product"), productSelect),
            field(t("invoices.quantity"), qtyInput),
            field(t("invoices.price"), priceInput),
            field(t("invoices.discount"), discountInput),
          ),
          h("div", { class: "row", style: { justifyContent: "flex-end" } }, addButton),
        ),
      ),
    );

    const linesHost = h("div");
    const totalsHost = h("div", { class: "totals" });
    const warningHost = h("div");
    editor.appendChild(
      h(
        "section",
        { class: "card" },
        h("div", { class: "card-head" }, h("h2", { text: t("invoices.totals") })),
        h("div", { class: "card-body" }, linesHost, h("div", { class: "sep" }), warningHost, totalsHost),
      ),
    );

    const saveButton = h(
      "button",
      { class: "btn", type: "button", onclick: async () => { try { await persistDraft(); } catch (error) { errorToast(error); } } },
      t("invoices.saveDraft"),
    );
    const issueButton = h(
      "button",
      { class: "btn btn-primary", type: "button" },
      icon("check", 15),
      t("invoices.issueNow"),
    );
    issueButton.addEventListener("click", async () => {
      issueButton.disabled = true;
      issueButton.textContent = t("invoices.issuing");
      try {
        const id = await persistDraft();
        const result = await api.issueInvoiceDraft(id);
        showIssued(result.sale, t("invoices.issued"));
        await render(root);
      } catch (error) {
        errorToast(error);
      } finally {
        issueButton.disabled = false;
        issueButton.textContent = t("invoices.issueNow");
      }
    });
    const printButton = h(
      "button",
      { class: "btn", type: "button", title: t("invoices.printPdfHint") },
      icon("printer", 15),
      t("invoices.printPdf"),
    );
    printButton.addEventListener("click", async () => {
      try {
        const data = await buildEditorDraft();
        printDocument(draftInvoiceHtml(data, store.settings), "report");
      } catch (error) {
        errorToast(error);
      }
    });
    editor.appendChild(
      h(
        "div",
        { class: "row", style: { justifyContent: "flex-end", gap: "8px" } },
        printButton,
        saveButton,
        issueButton,
      ),
    );

    renderLines();
    updateCustomerHint();
    schedulePreview();

    function updateCustomerHint() {
      const customer = customers.find((c) => String(c.id) === selectedCustomerId);
      const complete =
        customer &&
        customer.nif?.trim() &&
        customer.address?.trim() &&
        customer.city?.trim() &&
        customer.postalCode?.trim();
      customerHint.textContent = customer
        ? complete
          ? `${customer.nif} · ${customer.address}, ${customer.postalCode} ${customer.city}`
          : t("invoices.customerIncomplete")
        : "";
      customerHint.className = customer && !complete ? "field-hint error" : "field-hint";
    }

    function refreshCustomerSelect(selectedId) {
      customerSelect.replaceChildren(
        ...customerOptions(customers).map((option) =>
          h("option", { value: option.value, text: option.label }),
        ),
      );
      customerSelect.value = selectedId || "";
    }

    function openCustomerForm() {
      const name = textInput({ placeholder: t("common.name") });
      const nif = textInput({ placeholder: "B12345674", maxlength: "9" });
      const phone = textInput({ placeholder: t("common.phone") });
      const email = textInput({ placeholder: t("common.email"), type: "email" });
      const address = textInput({ placeholder: t("common.address") });
      const postal = textInput({ placeholder: t("common.postalCode"), maxlength: "5" });
      const city = textInput({ placeholder: t("common.city") });
      const province = textInput({ placeholder: t("common.province") });
      const rgpd = h("input", { type: "checkbox" });

      const modal = openModal({
        title: t("customers.newCustomer"),
        subtitle: t("invoices.customerIncomplete"),
        width: "wide",
        body: [
          h(
            "div",
            { class: "form-grid" },
            h("div", { class: "span-2" }, field(t("common.name"), name, { required: true })),
            field(t("common.nif"), nif, { required: true }),
            field(t("common.phone"), phone),
            field(t("common.email"), email),
            field(t("common.address"), address, { required: true }),
            field(t("common.postalCode"), postal, { required: true }),
            field(t("common.city"), city, { required: true }),
            field(t("common.province"), province),
            h(
              "div",
              { class: "span-2" },
              h("label", { class: "check" }, rgpd, t("customers.consent")),
            ),
          ),
          h("div", { class: "field-hint", text: t("customers.consentHint") }),
        ],
        footer: [
          h("button", { class: "btn", type: "button", text: t("common.cancel"), onclick: () => modal.close() }),
          h(
            "button",
            {
              class: "btn btn-primary",
              type: "button",
              onclick: async (event) => {
                const button = event.currentTarget;
                if (
                  !name.value.trim() ||
                  !nif.value.trim() ||
                  !address.value.trim() ||
                  !postal.value.trim() ||
                  !city.value.trim()
                ) {
                  toast(t("invoices.customerIncomplete"), { type: "warning" });
                  return;
                }
                button.disabled = true;
                try {
                  const created = await api.saveCustomer({
                    id: null,
                    name: name.value.trim(),
                    nif: nif.value.trim(),
                    phone: phone.value.trim() || null,
                    email: email.value.trim() || null,
                    address: address.value.trim(),
                    city: city.value.trim(),
                    postalCode: postal.value.trim(),
                    province: province.value.trim() || null,
                    notes: null,
                    rgpdConsent: rgpd.checked,
                    creditLimitCents: 0,
                    active: true,
                  });
                  customers.push(created);
                  selectedCustomerId = String(created.id);
                  refreshCustomerSelect(selectedCustomerId);
                  updateCustomerHint();
                  schedulePreview();
                  modal.close();
                  toast(t("customers.created"), { type: "success" });
                } catch (error) {
                  errorToast(error);
                } finally {
                  button.disabled = false;
                }
              },
            },
            t("common.save"),
          ),
        ],
      });
      requestAnimationFrame(() => name.focus());
    }

    function renderLines() {
      linesHost.innerHTML = "";
      if (!lines.length) {
        linesHost.appendChild(h("p", { class: "muted", text: t("invoices.linesEmpty") }));
        totalsHost.innerHTML = "";
        schedulePreview();
        return;
      }
      const table = h(
        "table",
        { class: "table" },
        h(
          "thead",
          {},
          h(
            "tr",
            {},
            h("th", { text: t("invoices.product") }),
            h("th", { text: t("invoices.quantity"), class: "r" }),
            h("th", { text: t("invoices.price"), class: "r" }),
            h("th", { text: t("invoices.discount"), class: "r" }),
            h("th", { text: t("invoices.lineTotal"), class: "r" }),
            h("th", { text: "" }),
          ),
        ),
        h(
          "tbody",
          {},
          ...lines.map((line, index) =>
            h(
              "tr",
              {},
              h("td", { text: line.name }),
              h(
                "td",
                { class: "r" },
                h("input", {
                  class: "input input-xs",
                  value:
                    line.saleMode === "WEIGHT"
                      ? (line.qty / 1000).toFixed(3).replace(".", ",")
                      : String(line.qty),
                  onchange: (event) => {
                    const value =
                      line.saleMode === "WEIGHT"
                        ? parseWeightToGrams(event.target.value)
                        : Number.parseInt(event.target.value, 10);
                    if (value && value > 0) {
                      line.qty = value;
                      schedulePreview();
                    }
                  },
                }),
              ),
              h(
                "td",
                { class: "r" },
                h("input", {
                  class: "input input-xs",
                  value: (line.unitPriceCents / 100).toFixed(2).replace(".", ","),
                  onchange: (event) => {
                    const value = parseAmountToCents(event.target.value);
                    if (value >= 0) {
                      line.unitPriceCents = value;
                      schedulePreview();
                    }
                  },
                }),
              ),
              h(
                "td",
                { class: "r" },
                h("input", {
                  class: "input input-xs",
                  value: String((line.discountBps || 0) / 100).replace(".", ","),
                  onchange: (event) => {
                    const value = Number.parseFloat(event.target.value.replace(",", ".")) || 0;
                    line.discountBps = Math.round(value * 100);
                    schedulePreview();
                  },
                }),
              ),
              h("td", { class: "r line-total", dataset: { index } }, "—"),
              h(
                "td",
                { class: "r" },
                h(
                  "button",
                  {
                    class: "btn btn-sm btn-ghost",
                    type: "button",
                    onclick: () => {
                      lines.splice(index, 1);
                      renderLines();
                    },
                  },
                  icon("trash", 14),
                ),
              ),
            ),
          ),
        ),
      );
      linesHost.appendChild(table);
      schedulePreview();
    }

    function schedulePreview() {
      clearTimeout(previewTimer);
      previewTimer = setTimeout(updatePreview, 250);
    }

    async function updatePreview() {
      if (!lines.length) {
        totalsHost.innerHTML = "";
        warningHost.innerHTML = "";
        return;
      }
      try {
        const preview = await api.previewSale({
          docType: "INVOICE",
          customerId: selectedCustomerId ? Number(selectedCustomerId) : null,
          notes,
          lines: lines.map(({ productId, qty, unitPriceCents, discountBps }) => ({
            productId,
            qty,
            unitPriceCents,
            discountBps,
          })),
          payments: [],
        });
        totalsHost.innerHTML = "";
        totalsHost.append(
          row(t("invoices.base"), fmtMoney(preview.baseTotalCents)),
          row(t("invoices.vat"), fmtMoney(preview.vatTotalCents)),
          row(t("invoices.total"), fmtMoney(preview.totalCents), true),
        );
        linesHost.querySelectorAll(".line-total").forEach((cell, index) => {
          const line = preview.lines?.[index];
          if (line) cell.textContent = fmtMoney(line.lineTotalCents);
        });
        warningHost.innerHTML = "";
        for (const warning of preview.warnings || []) {
          warningHost.appendChild(notice("warning", warning, "alert"));
        }
      } catch (error) {
        warningHost.innerHTML = "";
        warningHost.appendChild(notice("danger", error.message, "alert"));
      }
    }

    async function buildEditorDraft() {
      if (!selectedCustomerId) {
        throw new Error(t("invoices.customerRequired"));
      }
      if (!lines.length) {
        throw new Error(t("invoices.linesEmpty"));
      }
      const customer = customers.find((c) => String(c.id) === selectedCustomerId);
      const preview = await api.previewSale({
        docType: "INVOICE",
        customerId: Number(selectedCustomerId),
        notes,
        lines: lines.map(({ productId, qty, unitPriceCents, discountBps }) => ({
          productId,
          qty,
          unitPriceCents,
          discountBps,
        })),
        payments: [],
      });
      return makeDraftData({
        customer,
        preview,
        paymentMethod,
        notes,
        createdAt: new Date().toISOString(),
      });
    }

    async function persistDraft() {
      if (!selectedCustomerId) {
        throw new Error(t("invoices.customerRequired"));
      }
      if (!lines.length) {
        throw new Error(t("invoices.linesEmpty"));
      }
      const draftResult = await api.saveInvoiceDraft({
        id: draftId,
        customerId: Number(selectedCustomerId),
        paymentMethod,
        notes: notes.trim() || null,
        lines: lines.map(({ productId, qty, unitPriceCents, discountBps }) => ({
          productId,
          qty,
          unitPriceCents,
          discountBps,
        })),
      });
      draftId = draftResult.id;
      toast(t("invoices.draftSaved"), { type: "success" });
      return draftId;
    }
  }
}

function row(label, value, strong = false) {
  return h(
    "div",
    { class: "row", style: { justifyContent: "space-between" } },
    h("span", { text: label }),
    h("strong", { text: value, class: strong ? "total" : "" }),
  );
}

function makeDraftData({ customer, preview, paymentMethod, notes, createdAt }) {
  return {
    customerName: customer?.name || "",
    customerNif: customer?.nif || "",
    customerAddress: customer?.address || "",
    customerCity: customer?.city || "",
    customerPostalCode: customer?.postalCode || "",
    customerProvince: customer?.province || "",
    createdAt: createdAt || new Date().toISOString(),
    paymentMethod: paymentMethod || "CASH",
    notes: notes || "",
    lines: (preview.lines || []).map((line) => ({
      productName: line.productName,
      saleMode: line.saleMode,
      qty: line.qty,
      unitPriceCents: line.unitPriceCents,
      discountBps: line.discountBps,
      lineTotalCents: line.lineTotalCents,
    })),
    taxes: preview.taxes || [],
    baseTotalCents: preview.baseTotalCents,
    vatTotalCents: preview.vatTotalCents,
    totalCents: preview.totalCents,
  };
}

function customerOptions(customers) {
  return [
    { value: "", label: t("invoices.customerRequired") },
    ...customers.map((customer) => ({
      value: String(customer.id),
      label: `${customer.name}${customer.nif ? ` · ${customer.nif}` : ""}`,
    })),
  ];
}

function methodOptions(methods) {
  return methods
    .filter((method) => method.active !== false)
    .map((method) => ({ value: method.code, label: t(`payment.${method.code}`) }));
}







