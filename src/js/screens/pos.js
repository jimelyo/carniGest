import { api } from "../api.js";
import { t } from "../i18n.js";
import {
  centsToInput,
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
import { navigate } from "../router.js";
import { store } from "../store.js";
import { printSale } from "../ticket.js";
import {
  confirmAction,
  dataTable,
  debounce,
  emptyState,
  errorToast,
  field,
  h,
  loadingBlock,
  notice,
  openModal,
  pageHeader,
  selectInput,
  textInput,
  toast,
} from "../ui.js";

export async function render(root) {
  root.innerHTML = "";
  const [products, categories, cash] = await Promise.all([
    api.posProducts(),
    api.categories(),
    api.cashStatus(),
  ]);

  const state = {
    products,
    categories: categories.filter((c) => c.active),
    cart: [],
    customer: null,
    notes: "",
    preview: null,
    previewError: null,
    payments: [],
    limitBps: store.num("cashier_discount_limit_bps", 1000),
    filter: { search: "", category: null, favorites: false },
    cashOpen: cash.open,
    invoiceRequested: false,
    busy: false,
  };

  const page = h("div", { class: "page" });
  page.appendChild(
    pageHeader(t("pos.title"), t("pos.subtitle"), [
      h(
        "button",
        { class: "btn btn-sm", type: "button", onclick: () => openDayTickets() },
        icon("receipt", 15),
        t("pos.dayTickets"),
      ),
      h(
        "button",
        { class: "btn btn-sm", type: "button", onclick: () => reprintLast() },
        icon("printer", 15),
        t("pos.reprint"),
      ),
      h(
        "button",
        { class: "btn btn-sm", type: "button", onclick: () => openParked() },
        icon("clock", 15),
        t("pos.parked"),
      ),
    ]),
  );

  // ------------------------------------------------------------------ layout
  const searchInput = textInput({
    placeholder: t("pos.searchPlaceholder"),
    autocomplete: "off",
    "aria-label": t("common.search"),
  });
  const searchWrap = h(
    "div",
    { class: "searchbar" },
    icon("search", 17),
    searchInput,
  );

  const favoritesBtn = h(
    "button",
    { class: "chip", type: "button" },
    icon("star", 14),
    t("pos.favorites"),
  );
  const productsBtn = h(
    "button",
    { class: "chip active", type: "button" },
    t("pos.allProducts"),
  );

  const categoryChips = h("div", { class: "pos-cats" });
  const grid = h("div", { class: "pos-grid" });

  const ticketPanel = h("aside", { class: "ticket-panel", "aria-label": t("pos.ticket") });
  const posLeft = h(
    "section",
    { class: "pos-left", "aria-label": t("products.title") },
    h("div", { class: "pos-toolbar" }, searchWrap, favoritesBtn, productsBtn),
    categoryChips,
    grid,
  );
  const pos = h("div", { class: "pos" }, posLeft, ticketPanel);
  page.appendChild(pos);
  root.appendChild(page);

  if (!state.cashOpen) {
    page.insertBefore(
      h(
        "div",
        { class: "notice warn", style: { marginBottom: "12px" } },
        icon("alert", 18),
        h("div", { class: "grow", text: t("pos.noOpenCash") }),
        h(
          "button",
          { class: "btn btn-primary btn-sm", type: "button", onclick: () => navigate("cash") },
          t("pos.openCashNow"),
        ),
      ),
      pos,
    );
  }

  // ------------------------------------------------------------------ filtros
  function renderCategories() {
    categoryChips.innerHTML = "";
    categoryChips.appendChild(
      chipButton(t("pos.allProducts"), state.filter.category === null, () => {
        state.filter.category = null;
        renderCategories();
        renderGrid();
      }),
    );
    for (const category of state.categories) {
      categoryChips.appendChild(
        chipButton(category.name, state.filter.category === category.id, () => {
          state.filter.category = category.id;
          renderCategories();
          renderGrid();
        }),
      );
    }
  }

  function chipButton(label, active, onClick) {
    return h(
      "button",
      { class: `chip ${active ? "active" : ""}`, type: "button", onclick: onClick },
      label,
    );
  }

  function filteredProducts() {
    const term = state.filter.search.trim().toLowerCase();
    return state.products.filter((product) => {
      if (!product.active) return false;
      if (state.filter.category && product.categoryId !== state.filter.category) return false;
      if (state.filter.favorites && !product.favorite) return false;
      if (term) {
        const haystack = `${product.name} ${product.internalCode} ${product.barcode || ""}`.toLowerCase();
        const normalized = haystack
          .normalize("NFD")
          .replace(/[\u0300-\u036f]/g, "");
        if (!normalized.includes(term.normalize("NFD").replace(/[\u0300-\u036f]/g, ""))) return false;
      }
      return true;
    });
  }

  function renderGrid() {
    grid.innerHTML = "";
    const list = filteredProducts();
    if (list.length === 0) {
      grid.appendChild(
        h("div", { style: { gridColumn: "1 / -1" } }, emptyState("search", t("pos.noResults"), t("common.noDataHint"))),
      );
      return;
    }
    for (const product of list) {
      const low = product.stockQty <= product.minStock;
      grid.appendChild(
        h(
          "button",
          {
            class: `pos-tile ${product.favorite ? "favorite" : ""}`,
            type: "button",
            onclick: () => addProduct(product),
            "aria-label": `${product.name} · ${fmtMoney(product.priceCents)}`,
          },
          h("span", { class: `tile-stock ${low ? "low" : ""}`, text: fmtQty(product.saleMode, product.stockQty) }),
          h("span", { class: "tile-name", text: product.name }),
          h(
            "span",
            { class: "tile-price" },
            fmtMoney(product.priceCents),
            h("span", { class: "tile-unit", text: product.saleMode === "WEIGHT" ? " /kg" : " /ud." }),
          ),
        ),
      );
    }
  }

  // ------------------------------------------------------------------ ticket
  function renderTicket() {
    const ready = state.preview;
    const lines = ready ? ready.lines : [];
    ticketPanel.innerHTML = "";

    ticketPanel.appendChild(
      h(
        "div",
        { class: "ticket-head" },
        h(
          "div",
          { class: "ticket-title" },
          h("span", { text: t("pos.ticket") }),
          h("span", { text: fmtDate(todayIso()) }),
        ),
        h(
          "div",
          { class: "ticket-meta" },
          h("span", {
            text:
              state.cart.length === 1
                ? t("pos.lineOne")
                : t("pos.lines", { n: state.cart.length }),
          }),
          h("span", {
            text: state.customer ? state.customer.name : t("pos.noCustomer"),
          }),
        ),
      ),
    );

    const linesWrap = h("div", { class: "ticket-lines" });
    if (state.cart.length === 0) {
      linesWrap.appendChild(h("div", { class: "ticket-empty", text: t("pos.ticketEmpty") }));
    } else {
      state.cart.forEach((line, index) => {
        const previewLine = lines[index];
        const total = previewLine ? previewLine.lineTotalCents : null;
        linesWrap.appendChild(
          h(
            "div",
            { class: "ticket-line" },
            h("div", { class: "tl-name", text: line.name }),
            h(
              "div",
              { class: "tl-detail" },
              fmtQty(line.saleMode, line.qty),
              " × ",
              fmtMoney(previewLine?.unitPriceCents ?? line.priceCents),
              previewLine?.discountBps
                ? ` · ${t("common.discount")} ${fmtPercent(previewLine.discountBps)}`
                : "",
            ),
            h("div", { class: "tl-price", text: total === null ? "…" : fmtMoney(total) }),
            h(
              "div",
              { class: "tl-actions" },
              iconButton("minus", t("common.remove"), () => changeQty(index, -1)),
              iconButton("plus", t("common.add"), () => changeQty(index, 1)),
              iconButton("euro", t("pos.discount"), () => editDiscount(index)),
              iconButton("trash", t("pos.removeLine"), () => removeLine(index)),
            ),
          ),
        );
      });
    }
    ticketPanel.appendChild(linesWrap);

    // Totales (siempre calculados por Rust).
    const totals = h("div", { class: "ticket-totals" });
    if (ready) {
      totals.appendChild(row(t("common.base"), fmtMoney(ready.baseTotalCents)));
      for (const tax of ready.taxes) {
        totals.appendChild(
          row(`${t("common.vat")} ${fmtPercent(tax.vatBps)}`, fmtMoney(tax.vatCents)),
        );
      }
      totals.appendChild(
        h(
          "div",
          { class: "row total" },
          h("span", { text: t("common.total") }),
          h("span", { text: fmtMoney(ready.totalCents) }),
        ),
      );
      if (ready.warnings?.length) {
        for (const warning of ready.warnings) {
          totals.appendChild(
            h("div", { class: "field-error", style: { marginTop: "2px" } }, icon("alert", 12), warning),
          );
        }
      }
    } else if (state.previewError) {
      totals.appendChild(h("div", { class: "field-error", text: state.previewError }));
    } else if (state.cart.length > 0) {
      totals.appendChild(h("div", { class: "muted", text: t("common.loading") }));
    } else {
      totals.appendChild(row(t("common.total"), fmtMoney(0)));
    }
    ticketPanel.appendChild(totals);

    // Acciones.
    const actions = h("div", { class: "ticket-actions" });
    actions.append(
      h(
        "button",
        {
          class: "btn",
          type: "button",
          onclick: () => openCustomer(),
        },
        icon("user", 15),
        state.customer ? state.customer.name : t("pos.customer"),
      ),
      h(
        "button",
        {
          class: "btn",
          type: "button",
          disabled: state.cart.length === 0,
          onclick: () => parkSale(),
        },
        icon("clock", 15),
        t("pos.park"),
      ),
      h(
        "button",
        {
          class: "btn btn-ghost",
          type: "button",
          disabled: state.cart.length === 0,
          onclick: () => clearCart(),
        },
        icon("close", 15),
        t("pos.cancel"),
      ),
      h(
        "button",
        {
          class: "btn",
          type: "button",
          disabled: state.cart.length === 0,
          onclick: () => openLastTicketOptions(),
        },
        icon("receipt", 15),
        t("pos.lastTicket"),
      ),
      h(
        "button",
        {
          class: "btn btn-primary btn-pay",
          type: "button",
          disabled: !state.cashOpen || state.cart.length === 0 || state.busy,
          onclick: () => openPayment(),
        },
        h("span", { text: t("pos.pay") }),
        h("span", { class: "amount", text: ready ? fmtMoney(ready.totalCents) : "" }),
      ),
    );
    ticketPanel.appendChild(actions);
  }

  function row(label, value) {
    return h("div", { class: "row" }, h("span", { text: label }), h("span", { text: value }));
  }

  function iconButton(name, label, onClick) {
    return h(
      "button",
      { class: "btn btn-icon btn-sm", type: "button", title: label, "aria-label": label, onclick: onClick },
      icon(name, 14),
    );
  }

  // ------------------------------------------------------------------ carrito
  const refreshPreview = debounce(async () => {
    if (state.cart.length === 0) {
      state.preview = null;
      state.previewError = null;
      renderTicket();
      return;
    }
    const token = ++previewToken;
    try {
      const result = await api.previewSale({
        customerId: state.customer?.id ?? null,
        notes: state.notes,
        lines: state.cart.map((line) => ({
          productId: line.productId,
          qty: line.qty,
          discountBps: line.discountBps,
        })),
        payments: [],
      });
      if (token !== previewToken) return;
      state.preview = result;
      state.previewError = null;
    } catch (error) {
      if (token !== previewToken) return;
      state.preview = null;
      state.previewError = error.message;
    }
    renderTicket();
  }, 60);
  let previewToken = 0;

  function addProduct(product) {
    if (!state.cashOpen) {
      toast(t("pos.noOpenCash"), { type: "warning" });
      return;
    }
    if (product.saleMode === "WEIGHT") {
      openWeightModal(product);
      return;
    }
    addLine(product, 1);
  }

  function addLine(product, qty) {
    const existing = state.cart.find(
      (line) => line.productId === product.id && line.discountBps === 0,
    );
    if (existing) existing.qty += qty;
    else
      state.cart.push({
        productId: product.id,
        name: product.name,
        saleMode: product.saleMode,
        priceCents: product.priceCents,
        qty,
        discountBps: 0,
      });
    refreshPreview();
    renderTicket();
  }

  function changeQty(index, direction) {
    const line = state.cart[index];
    if (!line) return;
    if (line.saleMode === "WEIGHT") {
      openWeightModal(null, line, index);
      return;
    }
    line.qty += direction;
    if (line.qty <= 0) state.cart.splice(index, 1);
    refreshPreview();
    renderTicket();
  }

  function removeLine(index) {
    state.cart.splice(index, 1);
    refreshPreview();
    renderTicket();
  }

  function clearCart() {
    confirmAction({
      title: t("pos.cancel"),
      message: t("pos.confirmCancel"),
      confirmText: t("common.accept"),
      danger: true,
    }).then((ok) => {
      if (!ok) return;
      state.cart = [];
      state.customer = null;
      state.notes = "";
      state.preview = null;
      renderTicket();
      searchInput.focus();
    });
  }

  // ------------------------------------------------------------------ teclado peso
  function openWeightModal(product, existingLine = null, lineIndex = -1) {
    const target = existingLine || product;
    let buffer = existingLine ? (existingLine.qty / 1000).toFixed(3).replace(".", ",") : "";
    const weightField = h("input", {
      class: "weight-input",
      type: "text",
      inputmode: "decimal",
      autocomplete: "off",
      value: buffer,
      "aria-label": t("pos.weight"),
    });
    const display = h(
      "div",
      { class: "weight-display" },
      weightField,
      h("span", { class: "unit", text: "kg" }),
    );
    const keypad = h("div", { class: "keypad" });

    const sync = () => {
      weightField.value = buffer;
    };
    weightField.addEventListener("input", () => {
      buffer = weightField.value;
    });

    const press = (key) => {
      if (key === "back") buffer = buffer.slice(0, -1);
      else if (key === "clear") buffer = "";
      else if (key === ",") {
        if (!buffer.includes(",")) buffer = (buffer || "0") + ",";
      } else if (/^\d$/.test(key)) {
        const decimals = buffer.split(",")[1];
        if (decimals && decimals.length >= 3) return;
        if (buffer === "0") buffer = key;
        else buffer += key;
      }
      sync();
      weightField.focus();
    };

    for (const key of ["7", "8", "9", "4", "5", "6", "1", "2", "3", ",", "0", "back"]) {
      keypad.appendChild(
        h(
          "button",
          {
            class: "key",
            type: "button",
            onclick: () => press(key),
            "aria-label": key === "back" ? t("common.delete") : key,
          },
          key === "back" ? icon("chevronRight", 20) : key,
        ),
      );
    }

    const quick = h(
      "div",
      { class: "row", style: { marginTop: "10px", flexWrap: "wrap" } },
      ...[0.25, 0.5, 0.75, 1, 1.5, 2].map((kg) =>
        h(
          "button",
          {
            class: "chip",
            type: "button",
            onclick: () => {
              buffer = String(kg).replace(".", ",");
              sync();
              weightField.focus();
            },
          },
          `${kg} kg`,
        ),
      ),
    );

    const modal = openModal({
      title: `${t("pos.weightTitle")} · ${target.name}`,
      subtitle: t("pos.weightHint"),
      width: "narrow",
      body: [display, keypad, quick],
      footer: [
        h("button", { class: "btn", type: "button", text: t("common.cancel"), onclick: () => modal.close() }),
        h("button", {
          class: "btn btn-primary",
          type: "button",
          text: t("pos.confirmWeight"),
          onclick: () => confirm(),
        }),
      ],
    });

    function confirm() {
      const grams = parseWeightToGrams(weightField.value || buffer);
      if (!grams || grams <= 0) {
        toast(t("common.invalidWeight"), { type: "error" });
        return;
      }
      if (existingLine && lineIndex >= 0) {
        existingLine.qty = grams;
      } else {
        addLine(product, grams);
      }
      modal.close();
      refreshPreview();
      renderTicket();
      searchInput.focus();
    }

    modal.dialog.addEventListener("keydown", (event) => {
      if (event.key === "Enter") {
        event.preventDefault();
        confirm();
      }
    });
    requestAnimationFrame(() => {
      weightField.focus();
      weightField.select();
    });
  }

  // ------------------------------------------------------------------ descuento
  function editDiscount(index) {
    const line = state.cart[index];
    const limit = state.preview?.discountLimitBps ?? state.limitBps;
    const input = textInput({
      value: line.discountBps ? String(line.discountBps / 100).replace(".", ",") : "",
      inputmode: "decimal",
      placeholder: "0",
    });
    const modal = openModal({
      title: t("pos.lineDiscount"),
      subtitle: `${line.name} · ${t("pos.discountLimit", { limit: fmtPercent(limit) })}`,
      width: "narrow",
      body: [field(t("common.discount"), input, { hint: t("pos.discountLimit", { limit: fmtPercent(limit) }) })],
      footer: [
        h("button", { class: "btn", type: "button", text: t("common.cancel"), onclick: () => modal.close() }),
        h("button", {
          class: "btn btn-primary",
          type: "button",
          text: t("common.apply"),
          onclick: () => {
            const raw = input.value.trim().replace(",", ".");
            const value = Number(raw || "0");
            if (!Number.isFinite(value) || value < 0 || value > 100) {
              toast(t("common.invalidNumber"), { type: "error" });
              return;
            }
            const bps = Math.round(value * 100);
            if (bps > limit) {
              toast(t("pos.discountLimit", { limit: fmtPercent(limit) }), { type: "error" });
              return;
            }
            line.discountBps = bps;
            modal.close();
            refreshPreview();
            renderTicket();
          },
        }),
      ],
    });
  }

  // ------------------------------------------------------------------ cliente
  async function openCustomer() {
    const body = h("div");
    const search = textInput({ placeholder: t("customers.searchPlaceholder"), autocomplete: "off" });
    const list = h("div", { style: { marginTop: "12px", maxHeight: "340px", overflowY: "auto" } });
    const modal = openModal({
      title: t("pos.selectCustomer"),
      width: "narrow",
      body: [search, list],
      footer: [
        h("button", {
          class: "btn",
          type: "button",
          text: t("pos.clearCustomer"),
          onclick: () => {
            state.customer = null;
            state.invoiceRequested = false;
            modal.close();
            renderTicket();
          },
        }),
        h("button", { class: "btn btn-primary", type: "button", text: t("common.close"), onclick: () => modal.close() }),
      ],
    });

    async function load(term = "") {
      list.innerHTML = "";
      list.appendChild(loadingBlock());
      try {
        const customers = await api.customers(term, false);
        list.innerHTML = "";
        if (customers.length === 0) {
          list.appendChild(emptyState("users", t("customers.empty"), t("customers.emptyHint")));
          return;
        }
        for (const customer of customers.slice(0, 30)) {
          list.appendChild(
            h(
              "button",
              {
                class: "alert-row",
                type: "button",
                style: { width: "100%", background: "transparent", border: 0, textAlign: "left", cursor: "pointer" },
                onclick: () => {
                  state.customer = customer;
                  modal.close();
                  renderTicket();
                },
              },
              icon("user", 16),
              h(
                "div",
                { class: "grow" },
                h("div", { text: customer.name, style: { fontWeight: "600" } }),
                h("div", {
                  class: "muted",
                  style: { fontSize: "12px" },
                  text: t("pos.customerCredit", {
                    balance: fmtMoney(customer.balanceCents),
                    limit: fmtMoney(customer.creditLimitCents),
                  }),
                }),
              ),
              customer.balanceCents > 0 ? h("span", { class: "badge badge-red", text: fmtMoney(customer.balanceCents) }) : null,
            ),
          );
        }
      } catch (error) {
        list.innerHTML = "";
        list.appendChild(notice("danger", error.message));
      }
    }

    search.addEventListener(
      "input",
      debounce(() => load(search.value), 200),
    );
    load();
  }

  // ------------------------------------------------------------------ cobro
  async function openPayment() {
    if (!state.preview) return;
    const total = state.preview.totalCents;
    const methods = (await api.paymentMethods().catch(() => [])).filter((m) => m.active);
    const available = methods.length
      ? methods.map((m) => m.code)
      : ["CASH", "CARD", "BIZUM"];

    const payments = [{ method: available.includes("CASH") ? "CASH" : available[0], amount: "" }];
    const summary = h("div", { class: "pay-summary" });
    const paymentsWrap = h("div", { class: "stack" });
    const errorBox = h("div");
    const invoiceCheck = h("input", { type: "checkbox", checked: state.invoiceRequested });

    const updateSummary = debounce(async () => {
      const payload = payments
        .filter((p) => p.method !== "CASH" && p.amount !== "")
        .map((p) => ({ method: p.method, amountCents: parseAmountToCents(p.amount) || 0 }));
      const cash = payments.find((p) => p.method === "CASH");
      if (cash) payload.push({ method: "CASH", amountCents: parseAmountToCents(cash.amount) || 0 });
      try {
        const preview = await api.previewSale({
          customerId: state.customer?.id ?? null,
          lines: state.cart.map((line) => ({
            productId: line.productId,
            qty: line.qty,
            discountBps: line.discountBps,
          })),
          payments: payload,
        });
        summary.innerHTML = "";
        summary.append(
          h("div", { class: "row" }, h("span", { text: t("pos.payTotal") }), h("span", { class: "total", text: fmtMoney(preview.totalCents) })),
          h("div", { class: "row" }, h("span", { text: t("pos.cashPart") }), h("span", { text: fmtMoney(preview.cashDueCents) })),
          h("div", { class: "row" }, h("span", { text: t("pos.change") }), h("span", { text: fmtMoney(preview.changeCents) })),
        );
        errorBox.innerHTML = "";
        if (preview.nonCashCents > preview.totalCents) {
          errorBox.appendChild(notice("danger", t("pos.paymentError")));
        }
      } catch (error) {
        errorBox.innerHTML = "";
        errorBox.appendChild(notice("danger", error.message));
      }
    }, 120);

    function renderPayments() {
      paymentsWrap.innerHTML = "";
      payments.forEach((payment, index) => {
        const methodSelect = selectInput(
          available.map((code) => ({ value: code, label: t(`payment.${code}`) })),
          {
            value: payment.method,
            onchange: (event) => {
              payment.method = event.target.value;
              renderPayments();
              updateSummary();
            },
          },
        );
        const amountInput = textInput({
          value: payment.amount,
          inputmode: "decimal",
          placeholder: payment.method === "CASH" ? t("pos.cashTendered") : "0,00",
          oninput: (event) => {
            payment.amount = event.target.value;
            updateSummary();
          },
        });
        paymentsWrap.appendChild(
          h(
            "div",
            { class: "row", style: { alignItems: "flex-end" } },
            h("div", { style: { flex: "1 1 140px" } }, field(t("payment.method"), methodSelect)),
            h(
              "div",
              { style: { flex: "1 1 120px" } },
              field(
                payment.method === "CASH" ? t("pos.cashTendered") : t("common.amount"),
                amountInput,
              ),
            ),
            payments.length > 1
              ? h(
                  "button",
                  {
                    class: "btn btn-icon",
                    type: "button",
                    title: t("common.remove"),
                    "aria-label": t("common.remove"),
                    onclick: () => {
                      payments.splice(index, 1);
                      renderPayments();
                      updateSummary();
                    },
                  },
                  icon("trash", 16),
                )
              : null,
          ),
        );
      });
      paymentsWrap.appendChild(
        h(
          "button",
          {
            class: "btn btn-sm",
            type: "button",
            onclick: () => {
              const next = available.find((code) => !payments.some((p) => p.method === code)) || "CARD";
              payments.push({ method: next, amount: "" });
              renderPayments();
              updateSummary();
            },
          },
          icon("plus", 14),
          t("payment.addPayment"),
        ),
      );
    }

    const modal = openModal({
      title: t("pos.payTitle"),
      subtitle: `${t("pos.ticket")} · ${t("pos.lines", { n: state.cart.length })}`,
      body: [
        summary,
        h("div", { class: "section-head", style: { marginBottom: "6px" } }, h("h2", { text: t("payment.detail") })),
        paymentsWrap,
        errorBox,
        state.customer
          ? h(
              "label",
              { class: "check", style: { marginTop: "8px" } },
              invoiceCheck,
              h("span", { text: t("pos.invoiceRequested") }),
            )
          : null,
      ],
      footer: [
        h("button", { class: "btn", type: "button", text: t("common.cancel"), onclick: () => modal.close() }),
        h(
          "button",
          { class: "btn btn-primary btn-lg", type: "button", onclick: () => doSale() },
          icon("check", 18),
          t("pos.confirmPay"),
        ),
      ],
    });

    renderPayments();
    updateSummary();

    async function doSale() {
      const payload = payments
        .filter((p) => p.amount !== "")
        .map((p) => ({ method: p.method, amountCents: parseAmountToCents(p.amount) || 0 }));
      let allowExpired = false;
      let allowNegative = false;
      if (state.preview?.warnings?.some((w) => w.includes("caducado"))) {
        allowExpired = await confirmAction({
          title: t("pos.expiredLot"),
          message: t("pos.confirmExpired"),
          danger: true,
        });
        if (!allowExpired) return;
      }
      if (state.preview?.warnings?.some((w) => w.includes("insuficiente"))) {
        allowNegative = await confirmAction({
          title: t("pos.insufficientStock"),
          message: t("pos.confirmNegative"),
          danger: true,
        });
        if (!allowNegative) return;
      }
      const invoiceRequested = invoiceCheck.checked;
      if (invoiceRequested && !state.customer) {
        toast(t("pos.invoiceNeedsCustomer"), { type: "warning" });
        return;
      }
      state.busy = true;
      try {
        const result = await api.createSale({
          customerId: state.customer?.id ?? null,
          notes: state.notes,
          lines: state.cart.map((line) => ({
            productId: line.productId,
            qty: line.qty,
            discountBps: line.discountBps,
          })),
          payments: payload,
          allowExpired,
          allowNegative,
          invoiceRequested,
        });
        modal.close();
        state.cart = [];
        state.customer = null;
        state.notes = "";
        state.preview = null;
        state.invoiceRequested = false;
        renderTicket();
        store.refreshCash().catch(() => {});
        showSaleSuccess(result);
        searchInput.focus();
      } catch (error) {
        errorToast(error);
      } finally {
        state.busy = false;
      }
    }
  }

  function showSaleSuccess(result) {
    const sale = result.sale;
    sale.changeCents = result.changeCents;
    const modal = openModal({
      title: t("pos.saleDone"),
      subtitle: sale.fullNumber,
      width: "narrow",
      body: [
        h(
          "div",
          { class: "pay-summary" },
          h("div", { class: "row" }, h("span", { text: t("common.total") }), h("span", { class: "total", text: fmtMoney(sale.totalCents) })),
          h("div", { class: "row" }, h("span", { text: t("pos.changeDue") }), h("span", { text: fmtMoney(result.changeCents) })),
        ),
        sale.lines.slice(0, 6).map((line) =>
          h(
            "div",
            { class: "row", style: { justifyContent: "space-between", padding: "3px 0" } },
            h("span", { text: line.productName }),
            h("span", { class: "money", text: fmtMoney(line.lineTotalCents) }),
          ),
        ),
        result.warnings?.length ? notice("warn", result.warnings.join(" · ")) : null,
      ],
      footer: [
        h("button", {
          class: "btn",
          type: "button",
          text: t("pos.noPrint"),
          onclick: () => {
            modal.close();
            searchInput.focus();
          },
        }),
        h(
          "button",
          {
            class: "btn btn-primary",
            type: "button",
            onclick: () => {
              printSale(sale, store.settings);
            },
          },
          icon("printer", 16),
          t("pos.printTicket"),
        ),
      ],
    });
  }

  // ------------------------------------------------------------------ aparcar
  function parkSale() {
    const labelInput = textInput({
      value: state.customer?.name || `${t("pos.ticket")} ${fmtDateTime(new Date().toISOString())}`,
      autocomplete: "off",
    });
    const modal = openModal({
      title: t("pos.parkTitle"),
      subtitle: t("pos.parkHint"),
      width: "narrow",
      body: [field(t("pos.parkLabel"), labelInput, { required: true })],
      footer: [
        h("button", { class: "btn", type: "button", text: t("common.cancel"), onclick: () => modal.close() }),
        h("button", {
          class: "btn btn-primary",
          type: "button",
          text: t("common.save"),
          onclick: async () => {
            if (!labelInput.value.trim()) {
              toast(t("common.requiredField"), { type: "error" });
              return;
            }
            try {
              await api.parkSale(
                labelInput.value.trim(),
                {
                  customerId: state.customer?.id ?? null,
                  customerName: state.customer?.name ?? null,
                  notes: state.notes,
                  lines: state.cart,
                },
                state.preview?.totalCents ?? 0,
              );
              modal.close();
              state.cart = [];
              state.customer = null;
              state.preview = null;
              renderTicket();
              toast(t("pos.park"), { type: "success" });
            } catch (error) {
              errorToast(error);
            }
          },
        }),
      ],
    });
  }

  async function openParked() {
    const body = h("div");
    const modal = openModal({ title: t("pos.parked"), width: "narrow", body });
    async function load() {
      body.innerHTML = "";
      body.appendChild(loadingBlock());
      try {
        const items = await api.parkedSales();
        body.innerHTML = "";
        if (items.length === 0) {
          body.appendChild(emptyState("clock", t("pos.noParked"), t("pos.parkHint")));
          return;
        }
        for (const item of items) {
          body.appendChild(
            h(
              "div",
              { class: "row", style: { padding: "10px 0", borderBottom: "1px solid var(--border)" } },
              h(
                "div",
                { class: "grow" },
                h("div", { text: item.label, style: { fontWeight: "600" } }),
                h("div", {
                  class: "muted",
                  style: { fontSize: "12px" },
                  text: `${fmtDateTime(item.createdAt)} · ${fmtMoney(item.totalCents)}` ,
                }),
              ),
              h(
                "button",
                {
                  class: "btn btn-sm btn-primary",
                  type: "button",
                  onclick: async () => {
                    try {
                      const payload = await api.resumeParked(item.id);
                      state.cart = payload.lines || [];
                      state.customer = payload.customerId
                        ? { id: payload.customerId, name: payload.customerName }
                        : null;
                      state.notes = payload.notes || "";
                      modal.close();
                      refreshPreview();
                      renderTicket();
                    } catch (error) {
                      errorToast(error);
                    }
                  },
                },
                t("pos.resume"),
              ),
              h(
                "button",
                {
                  class: "btn btn-sm btn-ghost",
                  type: "button",
                  title: t("pos.deleteParked"),
                  "aria-label": t("pos.deleteParked"),
                  onclick: async () => {
                    try {
                      await api.deleteParked(item.id);
                      load();
                    } catch (error) {
                      errorToast(error);
                    }
                  },
                },
                icon("trash", 15),
              ),
            ),
          );
        }
      } catch (error) {
        body.innerHTML = "";
        body.appendChild(notice("danger", error.message));
      }
    }
    load();
  }

  // ------------------------------------------------------------------ tickets del día
  async function openDayTickets() {
    const body = h("div");
    const modal = openModal({ title: t("pos.dayTickets"), width: "wide", body });
    body.appendChild(loadingBlock());
    try {
      const sales = await api.salesOfDay(todayIso());
      body.innerHTML = "";
      if (sales.length === 0) {
        body.appendChild(emptyState("receipt", t("dashboard.noSalesYet"), t("dashboard.noSalesHint")));
        return;
      }
      body.appendChild(
        dataTable({
          columns: [
            { key: "fullNumber", label: t("doc.number"), render: (row) => h("span", { class: "mono", text: row.fullNumber }) },
            { key: "createdAt", label: t("doc.time"), render: (row) => fmtDateTime(row.createdAt) },
            { key: "docType", label: t("pos.docType"), render: (row) => t(`doc.${row.docType === "TICKET" ? "ticket" : row.docType === "INVOICE" ? "invoice" : "creditNote"}`) },
            { key: "customerName", label: t("pos.customer"), render: (row) => row.customerName || "—" },
            { key: "totalCents", label: t("common.total"), align: "right", render: (row) => fmtMoney(row.totalCents) },
            {
              key: "actions",
              label: "",
              sortable: false,
              align: "right",
              render: (row) =>
                h(
                  "div",
                  { class: "row", style: { justifyContent: "flex-end" } },
                  h(
                    "button",
                    { class: "btn btn-sm", type: "button", onclick: () => printSale(row, store.settings) },
                    icon("printer", 14),
                  ),
                  h(
                    "button",
                    {
                      class: "btn btn-sm",
                      type: "button",
                      onclick: () => openSaleDetail(row),
                    },
                    t("common.view"),
                  ),
                ),
            },
          ],
          rows: sales,
          pageSize: 25,
        }),
      );
    } catch (error) {
      body.innerHTML = "";
      body.appendChild(notice("danger", error.message));
    }
  }

  function openSaleDetail(sale) {
    const body = h("div");
    body.appendChild(
      h(
        "div",
        { class: "stack", style: { marginBottom: "12px" } },
        h("div", { class: "row" }, h("strong", { text: sale.fullNumber }), h("span", { class: "muted", text: fmtDateTime(sale.createdAt) })),
        h("div", { class: "muted", text: `${sale.userName} · ${t(`doc.${sale.docType === "TICKET" ? "ticket" : sale.docType === "INVOICE" ? "invoice" : "creditNote"}`)}` }),
        sale.originalFullNumber ? h("div", { class: "muted", text: `${t("doc.original")}: ${sale.originalFullNumber}` }) : null,
      ),
    );
    const table = h("table", { class: "table" });
    table.appendChild(
      h("thead", {}, h("tr", {}, h("th", { text: t("doc.line") }), h("th", { class: "num", text: t("doc.qty") }), h("th", { class: "num", text: t("common.vat") }), h("th", { class: "num", text: t("common.total") }))),
    );
    const tbody = h("tbody");
    for (const line of sale.lines) {
      tbody.appendChild(
        h(
          "tr",
          {},
          h("td", {}, h("div", { text: line.productName }), line.lots.length ? h("div", { class: "muted", text: line.lots.map((l) => `${l.lotCode || "—"}: ${fmtQty(line.saleMode, Math.abs(l.qty))}`).join(" · "), style: { fontSize: "11px" } }) : null),
          h("td", { class: "num", text: fmtQty(line.saleMode, Math.abs(line.qty)) }),
          h("td", { class: "num", text: fmtPercent(line.vatBps) }),
          h("td", { class: "num", text: fmtMoney(line.lineTotalCents) }),
        ),
      );
    }
    table.appendChild(tbody);
    body.appendChild(table);
    body.appendChild(
      h(
        "div",
        { class: "pay-summary", style: { marginTop: "12px" } },
        h("div", { class: "row" }, h("span", { text: t("common.base") }), h("span", { text: fmtMoney(sale.baseTotalCents) })),
        h("div", { class: "row" }, h("span", { text: t("common.vat") }), h("span", { text: fmtMoney(sale.vatTotalCents) })),
        h("div", { class: "row" }, h("span", { class: "total", text: t("common.total") }), h("span", { class: "total", text: fmtMoney(sale.totalCents) })),
        sale.payments.map((payment) => h("div", { class: "row" }, h("span", { text: t(`payment.${payment.method}`) }), h("span", { text: fmtMoney(payment.amountCents) }))),
        h("div", { class: "row", style: { fontSize: "10px" } }, h("span", { text: t("doc.hash") }), h("span", { class: "mono", text: sale.hash.slice(0, 24) })),
      ),
    );

    const footer = [
      h("button", { class: "btn", type: "button", text: t("common.close"), onclick: () => modal.close() }),
      h(
        "button",
        { class: "btn", type: "button", onclick: () => printSale(sale, store.settings) },
        icon("printer", 15),
        t("common.print"),
      ),
    ];
    if (sale.docType !== "CREDIT_NOTE") {
      footer.push(
        h(
          "button",
          { class: "btn btn-danger", type: "button", onclick: () => openCreditNote(sale) },
          t("pos.creditNote"),
        ),
      );
    }
    if (sale.docType === "TICKET" && store.canManage()) {
      footer.push(
        h(
          "button",
          {
            class: "btn btn-primary",
            type: "button",
            onclick: () => openConvert(sale),
          },
          t("pos.convertInvoice"),
        ),
      );
    }
    var modal = openModal({ title: t("pos.saleDetail"), width: "wide", body, footer });
  }

  // ------------------------------------------------------------------ abono
  async function openCreditNote(sale) {
    const quantities = new Map();
    const rows = sale.lines.map((line) => {
      const input = textInput({
        value: "",
        inputmode: "decimal",
        placeholder: line.saleMode === "WEIGHT" ? "0,000" : "0",
        style: { width: "110px", textAlign: "right" },
      });
      quantities.set(line.id, { line, input });
      return h(
        "tr",
        {},
        h("td", {}, h("div", { text: line.productName }), h("div", { class: "muted", text: `${fmtQty(line.saleMode, Math.abs(line.qty))} · ${fmtMoney(line.lineTotalCents)}`, style: { fontSize: "11px" } })),
        h("td", { class: "num" }, h("span", { text: fmtQty(line.saleMode, Math.abs(line.qty)) })),
        h("td", { class: "num" }, h("div", { style: { display: "flex", justifyContent: "flex-end" } }, input)),
      );
    });
    const table = h("table", { class: "table compact" });
    table.appendChild(h("thead", {}, h("tr", {}, h("th", { text: t("doc.line") }), h("th", { class: "num", text: t("doc.qty") }), h("th", { class: "num", text: t("pos.creditNote") }))));
    table.appendChild(h("tbody", {}, rows));

    const methodSelect = selectInput(
      [
        { value: "CASH", label: t("payment.CASH") },
        { value: "CARD", label: t("payment.CARD") },
        { value: "BIZUM", label: t("payment.BIZUM") },

      ],
      { value: "CASH" },
    );
    const reasonInput = textInput({ placeholder: t("common.optionalNotes") });
    const needsSupervisor = store.session?.role === "CAJERO";
    const supervisorInput = needsSupervisor
      ? textInput({
          type: "password",
          inputmode: "numeric",
          autocomplete: "off",
          maxlength: "8",
          placeholder: t("pos.supervisorPin"),
        })
      : null;

    const modal = openModal({
      title: t("pos.creditNoteTitle", { number: sale.fullNumber }),
      subtitle: t("pos.creditNoteHint"),
      width: "wide",
      body: [
        table,
        h(
          "div",
          { class: "form-grid", style: { marginTop: "14px" } },
          field(t("pos.refundMethod"), methodSelect),
          field(t("pos.refundReason"), reasonInput),
        ),
        needsSupervisor
          ? field(t("pos.supervisorPin"), supervisorInput, { hint: t("pos.supervisorHint") })
          : null,
      ],
      footer: [
        h("button", { class: "btn", type: "button", text: t("common.cancel"), onclick: () => modal.close() }),
        h("button", {
          class: "btn btn-danger",
          type: "button",
          text: t("pos.confirmCreditNote"),
          onclick: async () => {
            const payload = [];
            for (const { line, input } of quantities.values()) {
              const raw = input.value.trim();
              if (!raw) continue;
              const qty = line.saleMode === "WEIGHT" ? parseWeightToGrams(raw) : Number.parseInt(raw, 10);
              if (!qty || qty <= 0) continue;
              if (qty > Math.abs(line.qty)) {
                toast(t("pos.creditNoteHint"), { type: "error" });
                return;
              }
              payload.push({ saleLineId: line.id, qty });
            }
            if (payload.length === 0) {
              toast(t("pos.creditNoteHint"), { type: "warning" });
              return;
            }
            try {
              const result = await api.creditNote({
                saleId: sale.id,
                lines: payload,
                method: methodSelect.value,
                reason: reasonInput.value.trim() || null,
                supervisorPin: supervisorInput?.value.trim() || null,
              });
              modal.close();
              store.refreshCash().catch(() => {});
              showDocumentResult(result.sale, t("pos.creditNoteDone"));
            } catch (error) {
              errorToast(error);
            }
          },
        }),
      ],
    });
  }

  // ------------------------------------------------------------------ convertir factura
  async function openConvert(sale) {
    const body = h("div");
    const list = h("div", { style: { maxHeight: "320px", overflowY: "auto" } });
    const modal = openModal({
      title: t("pos.convertInvoice"),
      subtitle: t("pos.convertHint"),
      width: "narrow",
      body: [body],
      footer: [h("button", { class: "btn", type: "button", text: t("common.close"), onclick: () => modal.close() })],
    });
    body.appendChild(loadingBlock());
    try {
      const customers = await api.customers("", false);
      body.innerHTML = "";
      body.appendChild(list);
      const eligible = customers.filter(
        (c) => c.nif && c.address && c.city && c.postalCode,
      );
      if (eligible.length === 0) {
        list.appendChild(notice("warn", t("pos.invoiceNeedsCustomer")));
        return;
      }
      for (const customer of eligible.slice(0, 40)) {
        list.appendChild(
          h(
            "button",
            {
              class: "alert-row",
              type: "button",
              style: { width: "100%", background: "transparent", border: 0, textAlign: "left", cursor: "pointer" },
              onclick: async () => {
                try {
                  const result = await api.convertTicket(sale.id, customer.id);
                  modal.close();
                  showDocumentResult(result.sale, t("pos.converted"));
                } catch (error) {
                  errorToast(error);
                }
              },
            },
            icon("user", 16),
            h(
              "div",
              { class: "grow" },
              h("div", { text: customer.name, style: { fontWeight: "600" } }),
              h("div", { class: "muted", text: customer.nif || "", style: { fontSize: "12px" } }),
            ),
            icon("chevronRight", 16),
          ),
        );
      }
    } catch (error) {
      body.innerHTML = "";
      body.appendChild(notice("danger", error.message));
    }
  }

  function showDocumentResult(sale, title) {
    const modal = openModal({
      title,
      subtitle: sale.fullNumber,
      width: "narrow",
      body: [
        h(
          "div",
          { class: "pay-summary" },
          h("div", { class: "row" }, h("span", { text: t("common.total") }), h("span", { class: "total", text: fmtMoney(sale.totalCents) })),
          h("div", { class: "row" }, h("span", { text: t("common.vat") }), h("span", { text: fmtMoney(sale.vatTotalCents) })),
        ),
        h("p", { class: "muted", text: t("pos.saleDetail") }),
      ],
      footer: [
        h("button", { class: "btn", type: "button", text: t("common.close"), onclick: () => modal.close() }),
        h(
          "button",
          {
            class: "btn btn-primary",
            type: "button",
            onclick: () => printSale(sale, store.settings),
          },
          icon("printer", 16),
          t("common.print"),
        ),
      ],
    });
  }

  async function reprintLast() {
    try {
      const sale = await api.lastSale();
      if (!sale) {
        toast(t("dashboard.noSalesYet"), { type: "warning" });
        return;
      }
      printSale(sale, store.settings);
    } catch (error) {
      errorToast(error);
    }
  }

  function openLastTicketOptions() {
    api
      .lastSale()
      .then((sale) => {
        if (!sale) {
          toast(t("dashboard.noSalesYet"), { type: "warning" });
          return;
        }
        openSaleDetail(sale);
      })
      .catch(errorToast);
  }

  // ------------------------------------------------------------------ eventos
  searchInput.addEventListener(
    "input",
    debounce(() => {
      state.filter.search = searchInput.value;
      renderGrid();
    }, 110),
  );
  searchInput.addEventListener("keydown", (event) => {
    if (event.key !== "Enter") return;
    const term = searchInput.value.trim();
    if (!term) return;
    const list = filteredProducts();
    const exact = list.find(
      (p) => p.barcode === term || p.internalCode.toLowerCase() === term.toLowerCase(),
    );
    const target = exact || (list.length === 1 ? list[0] : null);
    if (target) {
      addProduct(target);
      searchInput.value = "";
      state.filter.search = "";
      renderGrid();
    }
  });

  favoritesBtn.addEventListener("click", () => {
    state.filter.favorites = !state.filter.favorites;
    favoritesBtn.classList.toggle("active", state.filter.favorites);
    renderGrid();
  });
  productsBtn.addEventListener("click", () => {
    state.filter.favorites = false;
    favoritesBtn.classList.remove("active");
    renderGrid();
  });

  const keyHandler = (event) => {
    if (event.key === "F2") {
      event.preventDefault();
      searchInput.focus();
    } else if (event.key === "F4") {
      event.preventDefault();
      if (state.cart.length) openPayment();
    } else if (event.key === "F8") {
      event.preventDefault();
      if (state.cart.length) parkSale();
    } else if (event.key === "Escape") {
      const dialogs = document.querySelectorAll("dialog.modal[open]");
      if (dialogs.length === 0) searchInput.focus();
    }
  };
  window.addEventListener("keydown", keyHandler);

  renderCategories();
  renderGrid();
  renderTicket();
  requestAnimationFrame(() => searchInput.focus());

  return () => {
    window.removeEventListener("keydown", keyHandler);
  };
}

