import { api } from "../api.js";
import { t } from "../i18n.js";
import { fmtDate, fmtMoney, monthStartIso, parseAmountToCents, todayIso } from "../format.js";
import { icon } from "../icons.js";
import {
  badge,
  confirmAction,
  dataTable,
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

const CATEGORIES = ["alquiler", "suministros", "nominas", "mantenimiento", "otros"];

export async function render(root) {
  root.innerHTML = "";
  const state = { from: monthStartIso(), to: todayIso(), category: "all", rows: [], vatRates: [] };
  state.vatRates = (await api.vatRates()).filter((r) => r.active);

  const page = h("div", { class: "page" });
  page.appendChild(
    pageHeader(t("expenses.title"), t("expenses.subtitle"), [
      h(
        "button",
        { class: "btn btn-primary", type: "button", onclick: () => openForm() },
        icon("plus", 15),
        t("expenses.newExpense"),
      ),
    ]),
  );

  const fromInput = h("input", { class: "input", type: "date", value: state.from });
  const toInput = h("input", { class: "input", type: "date", value: state.to });
  const categoryFilter = selectInput([
    { value: "all", label: t("common.allF") },
    ...CATEGORIES.map((c) => ({ value: c, label: t(`expenses.categories.${c}`) })),
  ]);
  page.appendChild(
    h(
      "div",
      { class: "toolbar" },
      h("div", { class: "row" }, h("span", { class: "muted", text: t("common.from") }), fromInput),
      h("div", { class: "row" }, h("span", { class: "muted", text: t("common.to") }), toInput),
      categoryFilter,
      h("div", { class: "spacer" }),
      h("span", { class: "muted", id: "expenses-total" }),
    ),
  );
  const tableHost = h("div");
  page.appendChild(tableHost);
  root.appendChild(page);

  async function reload() {
    tableHost.innerHTML = "";
    tableHost.appendChild(loadingBlock());
    try {
      state.rows = await api.expenses(state.from, state.to, state.category);
      renderTable();
    } catch (error) {
      tableHost.innerHTML = "";
      tableHost.appendChild(notice("danger", error.message));
    }
  }

  function renderTable() {
    tableHost.innerHTML = "";
    const total = state.rows.reduce((sum, row) => sum + row.amountCents, 0);
    document.getElementById("expenses-total").textContent = `${t("expenses.total")}: ${fmtMoney(total)}`;
    if (state.rows.length === 0) {
      tableHost.appendChild(h("div", { class: "card" }, emptyState("receipt", t("expenses.empty"), t("expenses.emptyHint"))));
      return;
    }
    tableHost.appendChild(
      dataTable({
        rows: state.rows,
        columns: [
          { key: "expenseDate", label: t("common.date"), render: (row) => fmtDate(row.expenseDate) },
          {
            key: "concept",
            label: t("expenses.concept"),
            render: (row) =>
              h("div", {}, h("div", { text: row.concept, style: { fontWeight: "600" } }), h("div", { class: "muted", style: { fontSize: "11.5px" }, text: row.supplierName || "—" })),
          },
          { key: "category", label: t("expenses.category"), render: (row) => t(`expenses.categories.${row.category}`) },
          { key: "amountCents", label: t("common.amount"), align: "right", render: (row) => fmtMoney(row.amountCents) },
          { key: "vatBps", label: t("expenses.vat"), align: "right", render: (row) => `${row.vatBps / 100} %` },
          { key: "paymentMethod", label: t("payment.method"), render: (row) => (row.paymentMethod ? t(`payment.${row.paymentMethod}`) : "—") },
          {
            key: "cashMovementId",
            label: t("cash.title"),
            render: (row) => (row.cashMovementId ? badge(t("cash.movementOut"), "amber") : "—"),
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
                h("button", { class: "btn btn-sm", type: "button", onclick: () => openForm(row) }, t("common.edit")),
                h(
                  "button",
                  {
                    class: "btn btn-sm btn-icon",
                    type: "button",
                    title: t("common.delete"),
                    "aria-label": t("common.delete"),
                    onclick: async () => {
                      const ok = await confirmAction({ title: t("common.delete"), message: t("expenses.deleteConfirm"), danger: true });
                      if (!ok) return;
                      try {
                        await api.deleteExpense(row.id);
                        toast(t("common.deleted"), { type: "success" });
                        reload();
                      } catch (error) {
                        errorToast(error);
                      }
                    },
                  },
                  icon("trash", 15),
                ),
              ),
          },
        ],
      }),
    );
  }

  function openForm(existing = null) {
    const expense = existing || {
      expenseDate: todayIso(),
      concept: "",
      category: "otros",
      amountCents: 0,
      vatBps: 2100,
      supplierId: null,
      paymentMethod: "CASH",
      notes: "",
    };
    const date = h("input", { class: "input", type: "date", value: expense.expenseDate });
    const concept = textInput({ value: expense.concept });
    const category = selectInput(
      CATEGORIES.map((c) => ({ value: c, label: t(`expenses.categories.${c}`) })),
      { value: expense.category },
    );
    const amount = numberInput({
      value: expense.amountCents ? (expense.amountCents / 100).toFixed(2).replace(".", ",") : "",
      placeholder: "0,00",
    });
    const vat = selectInput(
      state.vatRates.map((r) => ({ value: String(r.bps), label: `${r.label} (${r.bps / 100} %)` })),
      { value: String(expense.vatBps) },
    );
    const method = selectInput([
      { value: "CASH", label: t("payment.CASH") },
      { value: "CARD", label: t("payment.CARD") },
      { value: "BIZUM", label: t("payment.BIZUM") },
    ], { value: expense.paymentMethod || "CASH" });
    const notes = textInput({ value: expense.notes || "", placeholder: t("common.optionalNotes") });
    const fromCash = h("input", { type: "checkbox" });

    const modal = openModal({
      title: existing ? t("expenses.editExpense") : t("expenses.newExpense"),
      width: "wide",
      body: [
        h(
          "div",
          { class: "form-grid" },
          field(t("common.date"), date, { required: true }),
          field(t("expenses.category"), category),
          h("div", { class: "span-2" }, field(t("expenses.concept"), concept, { required: true })),
          field(t("common.amount"), amount, { required: true, hint: t("expenses.amountHint") }),
          field(t("expenses.vat"), vat),
          field(t("payment.method"), method),
          field(t("common.notes"), notes),
          h("div", { class: "span-2" }, h("label", { class: "check" }, fromCash, t("expenses.payFromCash"))),
          h("div", { class: "span-2" }, h("div", { class: "field-hint", text: t("expenses.payFromCashHint") })),
        ),
      ],
      footer: [
        h("button", { class: "btn", type: "button", text: t("common.cancel"), onclick: () => modal.close() }),
        h("button", {
          class: "btn btn-primary",
          type: "button",
          text: t("common.save"),
          onclick: async () => {
            const cents = parseAmountToCents(amount.value);
            if (!cents || cents <= 0) {
              toast(t("common.invalidAmount"), { type: "error" });
              return;
            }
            if (!concept.value.trim()) {
              toast(t("common.requiredField"), { type: "error" });
              return;
            }
            try {
              await api.saveExpense({
                id: existing?.id ?? null,
                expenseDate: date.value,
                concept: concept.value.trim(),
                category: category.value,
                amountCents: cents,
                vatBps: Number(vat.value),
                supplierId: null,
                paymentMethod: method.value,
                payFromCash: fromCash.checked,
                notes: notes.value.trim() || null,
              });
              modal.close();
              toast(existing ? t("expenses.updated") : t("expenses.created"), { type: "success" });
              reload();
            } catch (error) {
              errorToast(error);
            }
          },
        }),
      ],
    });
  }

  fromInput.addEventListener("change", () => {
    state.from = fromInput.value;
    reload();
  });
  toInput.addEventListener("change", () => {
    state.to = toInput.value;
    reload();
  });
  categoryFilter.addEventListener("change", () => {
    state.category = categoryFilter.value;
    reload();
  });

  await reload();
  return () => {};
}

