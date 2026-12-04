import { api } from "../api.js";
import { t } from "../i18n.js";
import { fmtDate, fmtDateTime, fmtMoney, parseAmountToCents } from "../format.js";
import { icon } from "../icons.js";
import { store } from "../store.js";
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
  numberInput,
  openModal,
  pageHeader,
  selectInput,
  textInput,
  toast,
} from "../ui.js";

export async function render(root) {
  root.innerHTML = "";
  const state = { search: "", onlyDebt: false, rows: [] };

  const page = h("div", { class: "page" });
  page.appendChild(
    pageHeader(t("customers.title"), t("customers.subtitle"), [
      h(
        "button",
        { class: "btn btn-primary", type: "button", onclick: () => openForm() },
        icon("plus", 15),
        t("customers.newCustomer"),
      ),
    ]),
  );
  const search = textInput({ placeholder: t("customers.searchPlaceholder"), autocomplete: "off" });
  const debtCheck = h("input", { type: "checkbox" });
  page.appendChild(
    h(
      "div",
      { class: "toolbar" },
      h("div", { class: "searchbar" }, icon("search", 17), search),
      h("label", { class: "check" }, debtCheck, t("customers.onlyDebt")),
    ),
  );
  const tableHost = h("div");
  page.appendChild(tableHost);
  root.appendChild(page);

  async function reload() {
    tableHost.innerHTML = "";
    tableHost.appendChild(loadingBlock());
    try {
      state.rows = await api.customers(state.search, state.onlyDebt);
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
        h("div", { class: "card" }, emptyState("users", t("customers.empty"), t("customers.emptyHint"), h(
          "button",
          { class: "btn btn-primary", type: "button", onclick: () => openForm() },
          icon("plus", 15),
          t("customers.newCustomer"),
        ))),
      );
      return;
    }
    tableHost.appendChild(
      dataTable({
        rows: state.rows,
        columns: [
          {
            key: "name",
            label: t("common.name"),
            render: (row) =>
              h(
                "div",
                {},
                h("div", { text: row.name, style: { fontWeight: "600" } }),
                h("div", { class: "muted", style: { fontSize: "11.5px" }, text: [row.nif, row.phone].filter(Boolean).join(" · ") }),
              ),
          },
          {
            key: "balanceCents",
            label: t("customers.balance"),
            align: "right",
            render: (row) => h("span", { class: row.balanceCents > 0 ? "danger-text" : "", text: fmtMoney(row.balanceCents) }),
          },
          { key: "creditLimitCents", label: t("customers.creditLimit"), align: "right", render: (row) => (row.creditLimitCents > 0 ? fmtMoney(row.creditLimitCents) : "—") },
          {
            key: "rgpdConsent",
            label: "RGPD",
            render: (row) => (row.rgpdConsent ? t("common.yes") : t("common.no")),
          },
          { key: "active", label: t("common.status"), render: (row) => (row.anonymizedAt ? "Anonimizado" : row.active ? t("common.active") : t("common.inactive")) },
          {
            key: "actions",
            label: "",
            sortable: false,
            align: "right",
            render: (row) =>
              h(
                "div",
                { class: "row", style: { justifyContent: "flex-end" } },
                h("button", { class: "btn btn-sm", type: "button", onclick: () => openAccount(row) }, t("customers.ledger")),
                h("button", { class: "btn btn-sm", type: "button", onclick: () => openForm(row) }, t("common.edit")),
              ),
          },
        ],
      }),
    );
  }

  // ------------------------------------------------------------------ ficha
  function openForm(existing = null) {
    const customer = existing || {
      name: "",
      nif: "",
      phone: "",
      email: "",
      address: "",
      city: "",
      postalCode: "",
      province: "",
      notes: "",
      rgpdConsent: false,
      creditLimitCents: 0,
      active: true,
    };
    const name = textInput({ value: customer.name });
    const nif = textInput({ value: customer.nif || "" });
    const phone = textInput({ value: customer.phone || "" });
    const email = textInput({ value: customer.email || "", type: "email" });
    const address = textInput({ value: customer.address || "" });
    const city = textInput({ value: customer.city || "" });
    const postal = textInput({ value: customer.postalCode || "" });
    const province = textInput({ value: customer.province || "" });
    const notes = h("textarea", { class: "textarea", value: customer.notes || "" });
    const rgpd = h("input", { type: "checkbox", checked: customer.rgpdConsent });
    const active = h("input", { type: "checkbox", checked: customer.active });
    const credit = numberInput({
      value: customer.creditLimitCents ? (customer.creditLimitCents / 100).toFixed(2).replace(".", ",") : "",
      placeholder: "0,00",
      disabled: !store.isAdmin(),
    });

    const modal = openModal({
      title: existing ? t("customers.editCustomer") : t("customers.newCustomer"),
      width: "wide",
      body: [
        h(
          "div",
          { class: "form-grid" },
          h("div", { class: "span-2" }, field(t("common.name"), name, { required: true })),
          field(t("common.nif"), nif),
          field(t("common.phone"), phone),
          field(t("common.email"), email),
          field(t("common.city"), city),
          h("div", { class: "span-2" }, field(t("common.address"), address)),
          field(t("common.postalCode"), postal),
          field(t("common.province"), province),
          h("div", { class: "span-2" }, field(t("common.notes"), notes)),
          field(t("customers.creditLimit"), credit, {
            hint: store.isAdmin() ? t("customers.creditHint") : t("customers.creditHint"),
          }),
          h("div", { class: "row", style: { paddingTop: "20px" } }, h("label", { class: "check" }, rgpd, t("customers.consent")), h("label", { class: "check" }, active, t("common.active"))),
        ),
        h("div", { class: "field-hint", style: { marginTop: "8px" }, text: t("customers.consentHint") }),
      ],
      footer: [
        h("button", { class: "btn", type: "button", text: t("common.cancel"), onclick: () => modal.close() }),
        h("button", {
          class: "btn btn-primary",
          type: "button",
          text: t("common.save"),
          onclick: async () => {
            if (!name.value.trim()) {
              toast(t("common.requiredField"), { type: "error" });
              return;
            }
            try {
              await api.saveCustomer({
                id: existing?.id ?? null,
                name: name.value.trim(),
                nif: nif.value.trim() || null,
                phone: phone.value.trim() || null,
                email: email.value.trim() || null,
                address: address.value.trim() || null,
                city: city.value.trim() || null,
                postalCode: postal.value.trim() || null,
                province: province.value.trim() || null,
                notes: notes.value.trim() || null,
                rgpdConsent: rgpd.checked,
                creditLimitCents: store.isAdmin() ? parseAmountToCents(credit.value) || 0 : existing?.creditLimitCents || 0,
                active: active.checked,
              });
              modal.close();
              toast(existing ? t("customers.updated") : t("customers.created"), { type: "success" });
              reload();
            } catch (error) {
              errorToast(error);
            }
          },
        }),
      ],
    });
  }

  // ------------------------------------------------------------------ cuenta
  async function openAccount(customer) {
    const body = h("div");
    const modal = openModal({ title: t("customers.ledgerTitle", { name: customer.name }), width: "wide", body });
    body.appendChild(loadingBlock());
    try {
      const [ledger, purchases] = await Promise.all([
        api.customerLedger(customer.id),
        api.customerPurchases(customer.id),
      ]);
      body.innerHTML = "";
      body.appendChild(
        h(
          "div",
          { class: "grid cols-3", style: { marginBottom: "12px" } },
          summaryCard(t("customers.balance"), fmtMoney(customer.balanceCents), customer.balanceCents > 0 ? "danger" : ""),
          summaryCard(t("customers.creditLimit"), fmtMoney(customer.creditLimitCents)),
          summaryCard(t("customers.purchases"), String(purchases.length)),
        ),
      );

      const tabs = h("div", { class: "tabs" });
      const tabLedger = h("button", { class: "tab active", type: "button" }, t("customers.ledger"));
      const tabPurchases = h("button", { class: "tab", type: "button" }, t("customers.purchases"));
      tabs.append(tabLedger, tabPurchases);
      body.appendChild(tabs);

      const ledgerHost = h("div");
      const purchasesHost = h("div", { hidden: true });
      body.append(ledgerHost, purchasesHost);

      const ledgerTable = h("table", { class: "table compact" });
      ledgerTable.appendChild(h("thead", {}, h("tr", {}, h("th", { text: t("common.date") }), h("th", { text: t("common.status") }), h("th", { text: t("common.notes") }), h("th", { class: "num", text: t("common.amount") }))));
      const lbody = h("tbody");
      for (const entry of ledger) {
        lbody.appendChild(
          h(
            "tr",
            {},
            h("td", { class: "muted", text: fmtDateTime(entry.createdAt) }),
            h("td", { text: t(`customers.${entry.kind === "SALE" ? "sale" : entry.kind === "PAYMENT" ? "paymentEntry" : entry.kind === "REFUND" ? "refund" : "adjustment"}`) }),
            h("td", { text: [entry.method ? t(`payment.${entry.method}`) : "", entry.notes || ""].filter(Boolean).join(" · ") || "—" }),
            h("td", { class: `num ${entry.amountCents > 0 ? "danger-text" : "success-text"}`, text: fmtMoney(entry.amountCents) }),
          ),
        );
      }
      if (ledger.length === 0) {
        lbody.appendChild(h("tr", {}, h("td", { colspan: 4 }, emptyState("receipt", t("customers.noLedger"), t("customers.noPurchases")))));
      }
      ledgerTable.appendChild(lbody);
      ledgerHost.appendChild(ledgerTable);

      const purchaseTable = h("table", { class: "table compact" });
      purchaseTable.appendChild(h("thead", {}, h("tr", {}, h("th", { text: t("doc.number") }), h("th", { text: t("common.date") }), h("th", { class: "num", text: t("common.total") }))));
      const pbody = h("tbody");
      for (const purchase of purchases) {
        pbody.appendChild(
          h("tr", {}, h("td", { class: "mono", text: purchase.fullNumber }), h("td", { text: fmtDate(purchase.createdAt) }), h("td", { class: "num", text: fmtMoney(purchase.totalCents) })),
        );
      }
      if (purchases.length === 0) {
        pbody.appendChild(h("tr", {}, h("td", { colspan: 3 }, emptyState("receipt", t("customers.noPurchases"), t("customers.noPurchases")))));
      }
      purchaseTable.appendChild(pbody);
      purchasesHost.appendChild(purchaseTable);

      tabLedger.addEventListener("click", () => {
        tabLedger.classList.add("active");
        tabPurchases.classList.remove("active");
        ledgerHost.hidden = false;
        purchasesHost.hidden = true;
      });
      tabPurchases.addEventListener("click", () => {
        tabPurchases.classList.add("active");
        tabLedger.classList.remove("active");
        ledgerHost.hidden = true;
        purchasesHost.hidden = false;
      });

      const footer = [
        h("button", { class: "btn", type: "button", text: t("common.close"), onclick: () => modal.close() }),
      ];
      if (customer.balanceCents > 0) {
        footer.push(
          h(
            "button",
            {
              class: "btn btn-primary",
              type: "button",
              onclick: () => openPayment(customer, () => {
                modal.close();
                reload();
              }),
            },
            t("customers.payment"),
          ),
        );
      }
      if (store.isAdmin()) {
        footer.push(
          h(
            "button",
            {
              class: "btn",
              type: "button",
              onclick: async () => {
                try {
                  const path = await api.pickSave(`cliente-${customer.id}.json`, [["JSON", ["json"]]]);
                  if (!path) return;
                  await api.exportCustomerData(path, customer.id);
                  toast(t("common.savedFile"), { type: "success" });
                } catch (error) {
                  errorToast(error);
                }
              },
            },
            icon("download", 15),
            t("customers.exportData"),
          ),
        );
      }
      if (store.isAdmin() && !customer.anonymizedAt) {
        footer.push(
          h(
            "button",
            {
              class: "btn btn-danger",
              type: "button",
              onclick: async () => {
                if (customer.balanceCents !== 0) {
                  toast(t("customers.mustBeZero"), { type: "warning" });
                  return;
                }
                const ok = await confirmAction({ title: t("customers.anonymize"), message: t("customers.anonymizeConfirm"), danger: true });
                if (!ok) return;
                try {
                  await api.anonymizeCustomer(customer.id);
                  modal.close();
                  toast(t("customers.anonymized"), { type: "success" });
                  reload();
                } catch (error) {
                  errorToast(error);
                }
              },
            },
            t("customers.anonymize"),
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

  function summaryCard(label, value, tone = "") {
    return h(
      "div",
      { class: `card card-pad ${tone === "danger" ? "metric danger" : ""}` },
      h("div", { class: "metric-label", text: label }),
      h("div", { class: "metric-value", text: value, style: { fontSize: "var(--text-xl)", marginTop: "4px" } }),
    );
  }

  function openPayment(customer, onDone) {
    const amount = numberInput({ value: (customer.balanceCents / 100).toFixed(2).replace(".", ",") });
    const method = selectInput([
      { value: "CASH", label: t("payment.CASH") },
      { value: "CARD", label: t("payment.CARD") },
      { value: "BIZUM", label: t("payment.BIZUM") },
    ]);
    const notes = textInput({ placeholder: t("common.optionalNotes") });
    const modal = openModal({
      title: t("customers.paymentTitle", { name: customer.name }),
      width: "narrow",
      body: [
        h("div", { class: "pay-summary" }, h("div", { class: "row" }, h("span", { text: t("customers.balance") }), h("span", { class: "total", text: fmtMoney(customer.balanceCents) }))),
        field(t("customers.paymentAmount"), amount, { required: true }),
        field(t("customers.paymentMethod"), method),
        field(t("common.notes"), notes),
      ],
      footer: [
        h("button", { class: "btn", type: "button", text: t("common.cancel"), onclick: () => modal.close() }),
        h("button", {
          class: "btn btn-primary",
          type: "button",
          text: t("payment.register"),
          onclick: async () => {
            const cents = parseAmountToCents(amount.value);
            if (!cents || cents <= 0) {
              toast(t("common.invalidAmount"), { type: "error" });
              return;
            }
            try {
              await api.customerPayment(customer.id, cents, method.value, notes.value.trim() || null);
              modal.close();
              toast(t("customers.paymentDone"), { type: "success" });
              onDone?.();
            } catch (error) {
              errorToast(error);
            }
          },
        }),
      ],
    });
  }

  search.addEventListener("input", debounce(() => {
    state.search = search.value;
    reload();
  }, 220));
  debtCheck.addEventListener("change", () => {
    state.onlyDebt = debtCheck.checked;
    reload();
  });

  await reload();
  return () => {};
}

