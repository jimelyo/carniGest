import { api } from "../api.js";
import { t } from "../i18n.js";
import {
  centsToInput,
  fmtMoney,
  fmtPercent,
  gramsToInput,
  parseAmountToCents,
  parseWeightToGrams,
} from "../format.js";
import { icon } from "../icons.js";
import {
  badge,
  checkbox,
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

const ALLERGEN_CODES = [
  "gluten",
  "crustaceos",
  "huevos",
  "pescado",
  "cacahuetes",
  "soja",
  "lacteos",
  "frutos_secos",
  "apio",
  "mostaza",
  "sesamo",
  "sulfitos",
  "altramuces",
  "moluscos",
];

export async function render(root) {
  root.innerHTML = "";
  const state = {
    filter: { search: "", categoryId: null, status: "active", lowStock: false, favorites: false },
    categories: [],
    suppliers: [],
    vatRates: [],
    rows: [],
  };

  const [categories, suppliers, vatRates] = await Promise.all([
    api.categories(),
    api.suppliers(),
    api.vatRates(),
  ]);
  state.categories = categories;
  state.suppliers = suppliers;
  state.vatRates = vatRates;

  const page = h("div", { class: "page" });
  page.appendChild(
    pageHeader(t("products.title"), t("products.subtitle"), [
      h(
        "button",
        { class: "btn", type: "button", onclick: () => openCategories() },
        icon("layers", 15),
        t("products.categories"),
      ),
      h(
        "button",
        { class: "btn", type: "button", onclick: () => importCsv() },
        icon("upload", 15),
        t("products.importCsv"),
      ),
      h(
        "button",
        { class: "btn", type: "button", onclick: () => exportCsv() },
        icon("download", 15),
        t("products.exportCsv"),
      ),
      h(
        "button",
        { class: "btn btn-primary", type: "button", onclick: () => openProduct() },
        icon("plus", 15),
        t("products.newProduct"),
      ),
    ]),
  );

  // Filtros
  const search = textInput({ placeholder: t("products.searchPlaceholder"), autocomplete: "off" });
  const categorySelect = selectInput([
    { value: "", label: t("common.allF") },
    ...categories.map((c) => ({ value: String(c.id), label: c.name })),
  ]);
  const statusSelect = selectInput([
    { value: "active", label: t("common.active") },
    { value: "inactive", label: t("common.inactive") },
    { value: "all", label: t("common.all") },
  ]);
  const lowCheck = checkbox(t("products.filterLow"), false);
  const favCheck = checkbox(t("products.filterFavorites"), false);

  const toolbar = h(
    "div",
    { class: "toolbar" },
    h("div", { class: "searchbar" }, icon("search", 17), search),
    categorySelect,
    statusSelect,
    lowCheck.label,
    favCheck.label,
    h("div", { class: "spacer" }),
    h("span", { class: "muted", id: "products-count" }),
  );
  page.appendChild(toolbar);

  const tableHost = h("div");
  page.appendChild(tableHost);
  root.appendChild(page);

  const reload = async () => {
    tableHost.innerHTML = "";
    tableHost.appendChild(loadingBlock());
    try {
      state.rows = await api.products({
        search: state.filter.search,
        categoryId: state.filter.categoryId,
        status: state.filter.status,
        lowStock: state.filter.lowStock,
        favorites: state.filter.favorites,
      });
      renderTable();
    } catch (error) {
      tableHost.innerHTML = "";
      tableHost.appendChild(notice("danger", error.message));
    }
  };

  function renderTable() {
    tableHost.innerHTML = "";
    document.getElementById("products-count").textContent = t("products.totalProducts", {
      n: state.rows.length,
    });
    if (state.rows.length === 0) {
      tableHost.appendChild(
        h(
          "div",
          { class: "card" },
          emptyState("box", t("products.empty"), t("products.emptyHint"), h(
            "button",
            { class: "btn btn-primary", type: "button", onclick: () => openProduct() },
            icon("plus", 15),
            t("products.newProduct"),
          )),
        ),
      );
      return;
    }
    tableHost.appendChild(
      dataTable({
        rows: state.rows,
        columns: [
          {
            key: "internalCode",
            label: t("products.internalCode"),
            render: (row) => h("span", { class: "mono", text: row.internalCode }),
          },
          {
            key: "name",
            label: t("common.name"),
            render: (row) =>
              h(
                "div",
                {},
                h("div", { text: row.name, style: { fontWeight: "600" } }),
                h("div", {
                  class: "muted",
                  style: { fontSize: "11.5px" },
                  text: [row.categoryName, row.barcode].filter(Boolean).join(" · "),
                }),
              ),
          },
          {
            key: "saleMode",
            label: t("products.saleMode"),
            render: (row) => (row.saleMode === "WEIGHT" ? t("products.weight") : t("products.unit")),
          },
          {
            key: "priceCents",
            label: t("products.price"),
            align: "right",
            render: (row) =>
              h(
                "div",
                {},
                h("div", { class: "money", text: fmtMoney(row.priceCents) }),
                h("div", { class: "muted", style: { fontSize: "11px" }, text: fmtPercent(row.vatBps) }),
              ),
          },
          {
            key: "stockQty",
            label: t("products.stock"),
            align: "right",
            render: (row) =>
              h("span", {
                class: row.stockQty <= row.minStock ? "danger-text" : "",
                text:
                  row.saleMode === "WEIGHT"
                    ? `${gramsToInput(row.stockQty)} kg`
                    : `${row.stockQty} ud.`,
              }),
          },
          {
            key: "marginBps",
            label: t("products.margin"),
            align: "right",
            render: (row) => (row.marginBps === null ? "—" : fmtPercent(row.marginBps)),
          },
          {
            key: "active",
            label: t("common.status"),
            render: (row) =>
              h(
                "div",
                { class: "row", style: { gap: "6px" } },
                badge(row.active ? t("common.active") : t("common.inactive"), row.active ? "green" : "gray"),
                row.trackLots ? badge("Lotes", "blue") : null,
              ),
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
                  {
                    class: "btn btn-sm btn-icon",
                    type: "button",
                    title: t("products.favorite"),
                    "aria-label": t("products.favorite"),
                    onclick: async () => {
                      try {
                        await api.setProductFavorite(row.id, !row.favorite);
                        reload();
                      } catch (error) {
                        errorToast(error);
                      }
                    },
                  },
                  icon("star", 15),
                ),
                h(
                  "button",
                  {
                    class: "btn btn-sm btn-icon",
                    type: "button",
                    title: t("common.edit"),
                    "aria-label": t("common.edit"),
                    onclick: () => openProduct(row),
                  },
                  icon("edit", 15),
                ),
                h(
                  "button",
                  {
                    class: "btn btn-sm btn-icon",
                    type: "button",
                    title: row.active ? t("products.deactivate") : t("products.activate"),
                    "aria-label": row.active ? t("products.deactivate") : t("products.activate"),
                    onclick: async () => {
                      if (row.active) {
                        const ok = await confirmAction({
                          title: t("products.deactivate"),
                          message: t("products.deactivateConfirm"),
                          danger: true,
                        });
                        if (!ok) return;
                      }
                      try {
                        await api.setProductActive(row.id, !row.active);
                        reload();
                      } catch (error) {
                        errorToast(error);
                      }
                    },
                  },
                  icon(row.active ? "close" : "check", 15),
                ),
              ),
          },
        ],
      }),
    );
  }

  // ------------------------------------------------------------------ formulario
  async function openProduct(existing = null) {
    const isEdit = Boolean(existing);
    const product = existing || {
      internalCode: "",
      barcode: "",
      name: "",
      categoryId: null,
      saleMode: "UNIT",
      priceCents: 0,
      costCents: 0,
      vatBps: 1000,
      minStock: 0,
      allergens: "",
      trackLots: false,
      shelfLifeDays: null,
      defaultSupplierId: null,
      favorite: false,
      active: true,
    };
    const selectedAllergens = new Set(
      (product.allergens || "").split(",").map((a) => a.trim()).filter(Boolean),
    );

    const code = textInput({ value: product.internalCode, autocomplete: "off" });
    const barcode = textInput({ value: product.barcode || "" });
    const name = textInput({ value: product.name });
    const category = selectInput(
      [
        { value: "", label: t("common.none") },
        ...state.categories.map((c) => ({ value: String(c.id), label: c.name })),
      ],
      { value: product.categoryId ? String(product.categoryId) : "" },
    );
    const saleMode = selectInput(
      [
        { value: "UNIT", label: t("products.unit") },
        { value: "WEIGHT", label: t("products.weight") },
      ],
      { value: product.saleMode },
    );
    const price = numberInput({
      value: product.priceCents ? centsToInput(product.priceCents) : "",
      placeholder: "0,00",
    });
    const cost = numberInput({
      value: product.costCents ? centsToInput(product.costCents) : "",
      placeholder: "0,00",
    });
    const vat = selectInput(
      state.vatRates
        .filter((rate) => rate.active)
        .map((rate) => ({ value: String(rate.bps), label: `${rate.label} (${fmtPercent(rate.bps)})` })),
      { value: String(product.vatBps) },
    );
    const minStock = numberInput({
      value: product.minStock
        ? product.saleMode === "WEIGHT"
          ? gramsToInput(product.minStock)
          : String(product.minStock)
        : "",
      placeholder: "0",
    });
    const shelf = numberInput({
      value: product.shelfLifeDays ?? "",
      placeholder: "0",
    });
    const supplier = selectInput(
      [
        { value: "", label: t("common.none") },
        ...state.suppliers.map((s) => ({ value: String(s.id), label: s.name })),
      ],
      { value: product.defaultSupplierId ? String(product.defaultSupplierId) : "" },
    );
    const trackLots = checkbox(t("products.trackLots"), product.trackLots);
    const favorite = checkbox(t("products.favorite"), product.favorite);
    const active = checkbox(t("common.active"), product.active);
    const marginLabel = h("div", { class: "field-hint" });

    const allergensWrap = h("div", { class: "row wrap", style: { gap: "8px" } });
    for (const codeName of ALLERGEN_CODES) {
      const cb = h("input", {
        type: "checkbox",
        checked: selectedAllergens.has(codeName),
        onchange: (event) => {
          if (event.target.checked) selectedAllergens.add(codeName);
          else selectedAllergens.delete(codeName);
        },
      });
      allergensWrap.appendChild(h("label", { class: "chip", style: { cursor: "pointer" } }, cb, t(`allergens.${codeName}`)));
    }

    const updateMargin = debounce(async () => {
      const priceCents = parseAmountToCents(price.value) || 0;
      const costCents = parseAmountToCents(cost.value) || 0;
      try {
        const margin = await api.computeMargin(priceCents, costCents, Number(vat.value));
        marginLabel.textContent =
          margin === null
            ? t("products.marginHint")
            : `${t("products.margin")}: ${fmtPercent(margin)}`;
      } catch {
        marginLabel.textContent = "";
      }
    }, 180);
    price.addEventListener("input", updateMargin);
    cost.addEventListener("input", updateMargin);
    vat.addEventListener("change", updateMargin);
    updateMargin();

    const body = h(
      "div",
      {},
      h("fieldset", {}, h("legend", { text: t("common.details") }), h(
        "div",
        { class: "form-grid" },
        field(t("products.internalCode"), code, { required: true }),
        field(t("products.barcode"), barcode),
        h("div", { class: "span-2" }, field(t("common.name"), name, { required: true })),
        field(t("products.category"), category),
        field(t("products.saleMode"), saleMode),
        field(t("products.supplier"), supplier),
        h("div", { class: "row", style: { paddingTop: "20px" } }, favorite.label, active.label),
      )),
      h("div", { class: "divider" }),
      h("fieldset", {}, h("legend", { text: t("products.taxes") }), h(
        "div",
        { class: "form-grid" },
        field(t("products.price"), price, { required: true, hint: product.saleMode === "WEIGHT" ? t("products.pricePerKg") : t("products.pricePerUnit") }),
        field(t("products.cost"), cost),
        field(t("products.vatRate"), vat),
        field(t("products.minStock"), minStock, { hint: product.saleMode === "WEIGHT" ? "kg" : "ud." }),
        h("div", { class: "span-2" }, marginLabel),
      )),
      h("div", { class: "divider" }),
      h("fieldset", {}, h("legend", { text: t("stock.lots") }), h(
        "div",
        { class: "form-grid" },
        field(t("products.shelfLife"), shelf),
        h("div", { class: "row", style: { paddingTop: "20px" } }, trackLots.label),
        h("div", { class: "span-2" }, h("div", { class: "muted", text: t("products.trackLotsHint"), style: { fontSize: "12px", marginTop: "6px" } })),
      )),
      h("div", { class: "divider" }),
      h("fieldset", {}, h("legend", { text: t("products.allergens") }), allergensWrap, h("div", { class: "field-hint", text: t("products.allergensHint"), style: { marginTop: "8px" } })),
    );

    const modal = openModal({
      title: isEdit ? t("products.editProduct") : t("products.newProduct"),
      width: "wide",
      body,
      footer: [
        h("button", { class: "btn", type: "button", text: t("common.cancel"), onclick: () => modal.close() }),
        h("button", {
          class: "btn btn-primary",
          type: "button",
          text: t("common.save"),
          onclick: async () => {
            const priceCents = parseAmountToCents(price.value);
            const costCents = parseAmountToCents(cost.value);
            if (priceCents === null || priceCents < 0) {
              toast(t("products.priceError"), { type: "error" });
              return;
            }
            if (costCents === null || costCents < 0) {
              toast(t("common.invalidAmount"), { type: "error" });
              return;
            }
            let minStockValue = 0;
            const mode = saleMode.value;
            if (minStock.value.trim()) {
              if (mode === "WEIGHT") {
                const grams = parseWeightToGrams(minStock.value);
                if (grams === null || grams < 0) {
                  toast(t("common.invalidWeight"), { type: "error" });
                  return;
                }
                minStockValue = grams;
              } else {
                const units = Number.parseInt(minStock.value, 10);
                if (!Number.isFinite(units) || units < 0) {
                  toast(t("common.invalidNumber"), { type: "error" });
                  return;
                }
                minStockValue = units;
              }
            }
            const shelfValue = shelf.value.trim() ? Number.parseInt(shelf.value, 10) : null;
            const payload = {
              id: existing?.id ?? null,
              internalCode: code.value.trim(),
              barcode: barcode.value.trim() || null,
              name: name.value.trim(),
              categoryId: category.value ? Number(category.value) : null,
              saleMode: mode,
              priceCents,
              costCents,
              vatBps: Number(vat.value),
              minStock: minStockValue,
              allergens: [...selectedAllergens].join(","),
              trackLots: trackLots.input.checked,
              shelfLifeDays: Number.isFinite(shelfValue) ? shelfValue : null,
              defaultSupplierId: supplier.value ? Number(supplier.value) : null,
              favorite: favorite.input.checked,
              active: active.input.checked,
            };
            try {
              await api.saveProduct(payload);
              modal.close();
              toast(isEdit ? t("products.updated") : t("products.created"), { type: "success" });
              reload();
            } catch (error) {
              errorToast(error);
            }
          },
        }),
      ],
    });
  }

  // ------------------------------------------------------------------ categorías
  function openCategories() {
    const body = h("div");
    const modal = openModal({
      title: t("products.categories"),
      width: "wide",
      body,
      footer: [
        h("button", {
          class: "btn btn-primary",
          type: "button",
          text: t("products.newCategory"),
          onclick: () => editCategory(),
        }),
        h("button", { class: "btn", type: "button", text: t("common.close"), onclick: () => modal.close() }),
      ],
    });

    function editCategory(existing = null) {
      const nameInput = textInput({ value: existing?.name || "" });
      const orderInput = numberInput({ value: existing?.sortOrder ?? 0 });
      const colorInput = h("input", { type: "color", value: existing?.color || "#2E7D32", class: "input", style: { padding: "2px", height: "38px" } });
      const activeCheck = checkbox(t("common.active"), existing?.active ?? true);
      const inner = openModal({
        title: existing ? t("products.editCategory") : t("products.newCategory"),
        width: "narrow",
        body: [
          field(t("products.categoryName"), nameInput, { required: true }),
          field(t("products.categoryOrder"), orderInput),
          field(t("products.categoryColor"), colorInput),
          activeCheck.label,
        ],
        footer: [
          h("button", { class: "btn", type: "button", text: t("common.cancel"), onclick: () => inner.close() }),
          h("button", {
            class: "btn btn-primary",
            type: "button",
            text: t("common.save"),
            onclick: async () => {
              if (!nameInput.value.trim()) {
                toast(t("common.requiredField"), { type: "error" });
                return;
              }
              try {
                await api.saveCategory({
                  id: existing?.id ?? null,
                  name: nameInput.value.trim(),
                  sortOrder: Number(orderInput.value) || 0,
                  color: colorInput.value,
                  active: activeCheck.input.checked,
                });
                inner.close();
                modal.close();
                render(root);
              } catch (error) {
                errorToast(error);
              }
            },
          }),
        ],
      });
    }

    async function removeCategory(category) {
      const accepted = await confirmAction({
        title: t("products.deleteCategoryTitle"),
        message: t("products.deleteCategoryConfirm", { name: category.name }),
        confirmText: t("common.delete"),
        danger: true,
      });
      if (!accepted) return;
      try {
        await api.deleteCategory(category.id);
        toast(t("products.categoryDeleted"), { type: "success" });
        modal.close();
        render(root);
      } catch (error) {
        errorToast(error);
      }
    }

    function paint() {      body.innerHTML = "";
      body.appendChild(loadingBlock());
      api
        .categories()
        .then((categories) => {
          body.innerHTML = "";
          const table = h("table", { class: "table" });
          table.appendChild(
            h("thead", {}, h("tr", {}, h("th", { text: t("common.name") }), h("th", { class: "num", text: t("products.categoryOrder") }), h("th", { class: "num", text: t("products.title") }), h("th", { text: t("common.actions") }))),
          );
          const tbody = h("tbody");
          for (const category of categories) {
            tbody.appendChild(
              h(
                "tr",
                {},
                h("td", {}, h("span", { text: category.name }), category.active ? null : h("span", { class: "badge badge-gray", text: t("common.inactive"), style: { marginLeft: "8px" } })),
                h("td", { class: "num", text: String(category.sortOrder) }),
                h("td", { class: "num", text: String(category.productCount) }),
                h(
                  "td",
                  { class: "actions" },
                  h("button", { class: "btn btn-sm", type: "button", text: t("common.edit"), onclick: () => editCategory(category) }),
                  h("button", { class: "btn btn-sm btn-danger", type: "button", text: t("common.delete"), onclick: () => removeCategory(category) }),
                ),
              ),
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
    paint();
  }

  // ------------------------------------------------------------------ CSV
  async function exportCsv() {
    try {
      const path = await api.pickSave("productos.csv", [["CSV", ["csv"]]]);
      if (!path) return;
      const count = await api.exportProducts(path);
      toast(t("products.exportDone", { n: count }), { type: "success" });
    } catch (error) {
      errorToast(error);
    }
  }

  async function importCsv() {
    try {
      const path = await api.pickOpen([["CSV", ["csv"]]]);
      if (!path) return;
      const result = await api.importProducts(path);
      toast(
        t("products.importSummary", {
          created: result.created,
          updated: result.updated,
          skipped: result.skipped,
        }),
        { type: "success" },
      );
      if (result.errors?.length) {
        openModal({
          title: t("products.importDone"),
          body: h("ul", {}, result.errors.slice(0, 30).map((e) => h("li", { text: e }))),
        });
      }
      reload();
    } catch (error) {
      errorToast(error);
    }
  }

  search.addEventListener("input", debounce(() => {
    state.filter.search = search.value;
    reload();
  }, 220));
  categorySelect.addEventListener("change", () => {
    state.filter.categoryId = categorySelect.value ? Number(categorySelect.value) : null;
    reload();
  });
  statusSelect.addEventListener("change", () => {
    state.filter.status = statusSelect.value;
    reload();
  });
  lowCheck.input.addEventListener("change", () => {
    state.filter.lowStock = lowCheck.input.checked;
    reload();
  });
  favCheck.input.addEventListener("change", () => {
    state.filter.favorites = favCheck.input.checked;
    reload();
  });

  await reload();
  return () => {};
}
