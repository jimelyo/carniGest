import { api } from "../api.js";
import { t } from "../i18n.js";
import { fmtDate, fmtMoney, todayIso } from "../format.js";
import { icon } from "../icons.js";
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
  textInput,
  toast,
} from "../ui.js";

export async function render(root) {
  root.innerHTML = "";
  const state = { search: "", rows: [] };

  const page = h("div", { class: "page" });
  page.appendChild(
    pageHeader(t("suppliers.title"), t("suppliers.subtitle"), [
      h(
        "button",
        { class: "btn btn-primary", type: "button", onclick: () => openForm() },
        icon("plus", 15),
        t("suppliers.newSupplier"),
      ),
    ]),
  );
  const search = textInput({ placeholder: t("suppliers.searchPlaceholder"), autocomplete: "off" });
  page.appendChild(h("div", { class: "toolbar" }, h("div", { class: "searchbar" }, icon("search", 17), search)));
  const tableHost = h("div");
  page.appendChild(tableHost);
  root.appendChild(page);

  async function reload() {
    tableHost.innerHTML = "";
    tableHost.appendChild(loadingBlock());
    try {
      state.rows = await api.suppliers(state.search);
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
        h("div", { class: "card" }, emptyState("package", t("suppliers.empty"), t("suppliers.emptyHint"), h(
          "button",
          { class: "btn btn-primary", type: "button", onclick: () => openForm() },
          icon("plus", 15),
          t("suppliers.newSupplier"),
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
          { key: "purchaseCount", label: t("suppliers.purchaseCount"), align: "right" },
          { key: "totalPurchasedCents", label: t("suppliers.totalPurchased"), align: "right", render: (row) => fmtMoney(row.totalPurchasedCents) },
          { key: "email", label: t("common.email"), render: (row) => row.email || "—" },
          {
            key: "active",
            label: t("common.status"),
            render: (row) => (row.active ? "Activo" : "Inactivo"),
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
                h("button", { class: "btn btn-sm", type: "button", onclick: () => openSummary(row) }, t("common.view")),
                h("button", { class: "btn btn-sm", type: "button", onclick: () => openForm(row) }, t("common.edit")),
              ),
          },
        ],
      }),
    );
  }

  function openForm(existing = null) {
    const supplier = existing || {
      name: "",
      nif: "",
      phone: "",
      email: "",
      address: "",
      city: "",
      postalCode: "",
      province: "",
      notes: "",
      active: true,
    };
    const name = textInput({ value: supplier.name });
    const nif = textInput({ value: supplier.nif || "" });
    const phone = textInput({ value: supplier.phone || "" });
    const email = textInput({ value: supplier.email || "", type: "email" });
    const address = textInput({ value: supplier.address || "" });
    const city = textInput({ value: supplier.city || "" });
    const postal = textInput({ value: supplier.postalCode || "" });
    const province = textInput({ value: supplier.province || "" });
    const notes = h("textarea", { class: "textarea", value: supplier.notes || "" });
    const active = h("input", { type: "checkbox", checked: supplier.active });

    const modal = openModal({
      title: existing ? t("suppliers.editSupplier") : t("suppliers.newSupplier"),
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
          h("div", { class: "span-2" }, h("label", { class: "check" }, active, t("common.active"))),
        ),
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
              await api.saveSupplier({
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
                active: active.checked,
              });
              modal.close();
              toast(existing ? t("suppliers.updated") : t("suppliers.created"), { type: "success" });
              reload();
            } catch (error) {
              errorToast(error);
            }
          },
        }),
      ],
    });
  }

  async function openSummary(supplier) {
    const body = h("div");
    const modal = openModal({ title: t("suppliers.summaryTitle", { name: supplier.name }), width: "wide", body });
    body.appendChild(loadingBlock());
    try {
      const from = `${new Date().getFullYear()}-01-01`;
      const summary = await api.supplierSummary(supplier.id, from, todayIso());
      const purchases = await api.purchases({ supplierId: supplier.id, status: "ALL" });
      body.innerHTML = "";
      body.appendChild(
        h(
          "div",
          { class: "grid cols-3", style: { marginBottom: "12px" } },
          summaryCard(t("suppliers.purchaseCount"), String(summary.purchaseCount)),
          summaryCard(t("suppliers.totalPurchased"), fmtMoney(summary.purchasesCents)),
          summaryCard(t("suppliers.pending"), fmtMoney(summary.pendingCents)),
        ),
      );
      const table = h("table", { class: "table compact" });
      table.appendChild(h("thead", {}, h("tr", {}, h("th", { text: t("common.date") }), h("th", { text: t("purchases.docNumber") }), h("th", { text: t("common.status") }), h("th", { class: "num", text: t("common.total") }))));
      const tbody = h("tbody");
      for (const purchase of purchases) {
        tbody.appendChild(
          h("tr", {}, h("td", { text: fmtDate(purchase.purchaseDate) }), h("td", { class: "mono", text: purchase.docNumber || "—" }), h("td", { text: purchase.status }), h("td", { class: "num", text: fmtMoney(purchase.totalCents) })),
        );
      }
      table.appendChild(tbody);
      body.appendChild(table);
    } catch (error) {
      body.innerHTML = "";
      body.appendChild(notice("danger", error.message));
    }
  }

  function summaryCard(label, value) {
    return h(
      "div",
      { class: "card card-pad" },
      h("div", { class: "metric-label", text: label }),
      h("div", { class: "metric-value", text: value, style: { fontSize: "var(--text-xl)", marginTop: "4px" } }),
    );
  }

  search.addEventListener("input", debounce(() => {
    state.search = search.value;
    reload();
  }, 220));

  await reload();
  return () => {};
}
