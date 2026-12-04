import { api } from "../api.js";
import { t } from "../i18n.js";
import { fmtDate, fmtDateTime, fmtMoney, fmtQty } from "../format.js";
import { icon } from "../icons.js";
import { store } from "../store.js";
import { reportHtml } from "../ticket.js";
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

  const page = h("div", { class: "page" });
  page.appendChild(pageHeader(t("trace.title"), t("trace.subtitle"), []));

  const grid = h("div", { class: "grid cols-2" });
  page.appendChild(grid);

  // ---------------------------------------------------------------- hacia delante
  const lotSearch = textInput({ placeholder: t("trace.searchPlaceholder"), autocomplete: "off" });
  const lotResults = h("div", { class: "stack", style: { marginTop: "10px" } });
  const lotDetail = h("div", { class: "stack", style: { marginTop: "12px" } });
  let currentLot = null;
  let currentSale = null;

  const forwardCard = h(
    "div",
    { class: "card" },
    h(
      "div",
      { class: "card-head" },
      h("h2", { text: t("trace.forward") }),
      h("span", { class: "hint", text: t("trace.searchLabel") }),
    ),
    h(
      "div",
      { class: "card-body" },
      h("div", { class: "searchbar" }, icon("search", 17), lotSearch),
      lotResults,
      lotDetail,
    ),
  );
  grid.appendChild(forwardCard);

  // ---------------------------------------------------------------- hacia atrás
  const saleSearch = textInput({ placeholder: t("trace.saleSearchPlaceholder"), autocomplete: "off" });
  const saleDetail = h("div", { class: "stack", style: { marginTop: "12px" } });
  const backwardCard = h(
    "div",
    { class: "card" },
    h(
      "div",
      { class: "card-head" },
      h("h2", { text: t("trace.backward") }),
      h("span", { class: "hint", text: t("trace.saleSearch") }),
    ),
    h(
      "div",
      { class: "card-body" },
      h(
        "div",
        { class: "row" },
        h("div", { class: "searchbar" }, icon("receipt", 17), saleSearch),
        h(
          "button",
          {
            class: "btn btn-primary",
            type: "button",
            onclick: () => loadSale(),
          },
          t("common.search"),
        ),
      ),
      saleDetail,
    ),
  );
  grid.appendChild(backwardCard);

  root.appendChild(page);

  // ---------------------------------------------------------------- búsqueda lotes
  async function searchLots() {
    const term = lotSearch.value.trim();
    if (!term) return;
    lotResults.innerHTML = "";
    lotResults.appendChild(loadingBlock());
    lotDetail.innerHTML = "";
    try {
      const lots = await api.searchLots(term);
      lotResults.innerHTML = "";
      if (lots.length === 0) {
        lotResults.appendChild(notice("info", t("trace.notFound")));
        return;
      }
      for (const lot of lots.slice(0, 10)) {
        lotResults.appendChild(
          h(
            "button",
            {
              class: "alert-row",
              type: "button",
              style: { width: "100%", background: "transparent", border: 0, textAlign: "left", cursor: "pointer" },
              onclick: () => loadForward(lot.lotId),
            },
            icon("layers", 16),
            h(
              "div",
              { class: "grow" },
              h("div", { text: `${lot.code} · ${lot.productName}`, style: { fontWeight: "600" } }),
              h("div", {
                class: "muted",
                style: { fontSize: "12px" },
                text: `${t("trace.expiry")}: ${lot.expiryDate ? fmtDate(lot.expiryDate) : "—"} · ${t("trace.remaining")}: ${lot.qtyRemaining}`,
              }),
            ),
            icon("chevronRight", 16),
          ),
        );
      }
    } catch (error) {
      lotResults.innerHTML = "";
      lotResults.appendChild(notice("danger", error.message));
    }
  }

  async function loadForward(lotId) {
    lotDetail.innerHTML = "";
    lotDetail.appendChild(loadingBlock());
    try {
      const data = await api.traceForward(lotId);
      currentLot = data;
      lotDetail.innerHTML = "";
      const lot = data.lot;
      lotDetail.appendChild(
        h(
          "div",
          { class: "card", style: { background: "var(--surface-2)" } },
          h(
            "div",
            { class: "card-body" },
            h("h3", { text: `${t("trace.lot")} ${lot.code}`, style: { fontSize: "15px" } }),
            h("div", { class: "muted", text: `${lot.productName} · ${t("trace.supplier")}: ${lot.supplierName || "—"}` }),
            h(
              "div",
              { class: "grid cols-2", style: { marginTop: "10px" } },
              info(t("trace.received"), fmtDate(lot.receivedAt)),
              info(t("trace.expiry"), lot.expiryDate ? fmtDate(lot.expiryDate) : "—"),
              info(t("trace.remaining"), String(lot.qtyRemaining)),
              info(t("trace.origin"), [lot.origin.birthCountry, lot.origin.rearingCountry, lot.origin.slaughterCountry].filter(Boolean).join(" / ") || "—"),
            ),
          ),
        ),
      );

      lotDetail.appendChild(h("h3", { text: t("trace.sales"), style: { fontSize: "14px" } }));
      if (data.sales.length === 0) {
        lotDetail.appendChild(notice("info", t("trace.noSales")));
      } else {
        const table = h("table", { class: "table compact" });
        table.appendChild(h("thead", {}, h("tr", {}, h("th", { text: t("trace.ticket") }), h("th", { text: t("trace.date") }), h("th", { class: "num", text: t("trace.qty") }), h("th", { class: "num", text: t("common.total") }))));
        const tbody = h("tbody");
        for (const sale of data.sales) {
          tbody.appendChild(
            h("tr", {}, h("td", { class: "mono", text: sale.fullNumber }), h("td", { text: fmtDateTime(sale.createdAt) }), h("td", { class: "num", text: String(sale.qty) }), h("td", { class: "num", text: fmtMoney(sale.totalCents) })),
          );
        }
        table.appendChild(tbody);
        lotDetail.appendChild(table);
      }
      lotDetail.appendChild(
        h(
          "div",
          { class: "row", style: { gap: "8px" } },
          h(
            "button",
            {
              class: "btn btn-sm",
              type: "button",
              onclick: () => {
                reportHtml(
                  {
                    title: `${t("trace.forward")} · ${lot.code}`,
                    meta: [`${t("trace.product")}: ${lot.productName}`, `${t("trace.supplier")}: ${lot.supplierName || "—"}`],
                    columns: [
                      { label: t("trace.ticket"), align: "left" },
                      { label: t("trace.date"), align: "left" },
                      { label: t("trace.qty"), align: "right" },
                    ],
                    rows: data.sales.map((sale) => [sale.fullNumber, fmtDateTime(sale.createdAt), String(sale.qty)]),
                  },
                  store.settings,
                );
              },
            },
            icon("printer", 14),
            t("trace.exportReport"),
          ),
          h(
            "button",
            {
              class: "btn btn-sm",
              type: "button",
              onclick: async () => {
                try {
                  const path = await api.pickSave(`trazabilidad-${lot.code}.csv`, [["CSV", ["csv"]]]);
                  if (!path) return;
                  await api.exportCsv(
                    path,
                    [t("trace.ticket"), t("trace.date"), t("common.quantity"), t("common.total")],
                    data.sales.map((sale) => [sale.fullNumber, fmtDateTime(sale.createdAt), String(sale.qty), fmtMoney(sale.totalCents)]),
                  );
                  toast(t("common.exported"), { type: "success" });
                } catch (error) {
                  errorToast(error);
                }
              },
            },
            icon("download", 14),
            t("common.exportCsv"),
          ),
        ),
      );
    } catch (error) {
      lotDetail.innerHTML = "";
      lotDetail.appendChild(notice("danger", error.message));
    }
  }

  function info(label, value) {
    return h(
      "div",
      {},
      h("div", { class: "metric-label", text: label }),
      h("div", { text: value, style: { fontWeight: "600", fontSize: "13px" } }),
    );
  }

  // ---------------------------------------------------------------- búsqueda venta
  async function loadSale() {
    const term = saleSearch.value.trim();
    if (!term) return;
    saleDetail.innerHTML = "";
    saleDetail.appendChild(loadingBlock());
    try {
      const sale = await api.findSaleByNumber(term);
      const data = await api.traceBackward(sale.id);
      saleDetail.innerHTML = "";
      saleDetail.appendChild(
        h(
          "div",
          { class: "card", style: { background: "var(--surface-2)" } },
          h(
            "div",
            { class: "card-body" },
            h("h3", { text: `${data.sale.fullNumber}`, style: { fontSize: "15px" } }),
            h("div", { class: "muted", text: `${fmtDateTime(data.sale.createdAt)} · ${fmtMoney(data.sale.totalCents)}` }),
          ),
        ),
      );
      if (data.lines.length === 0) {
        saleDetail.appendChild(notice("info", t("trace.noLines")));
        return;
      }
      const table = h("table", { class: "table compact" });
      table.appendChild(h("thead", {}, h("tr", {}, h("th", { text: t("trace.product") }), h("th", { class: "num", text: t("trace.qty") }), h("th", { text: t("trace.lot") }), h("th", { text: t("trace.supplier") }), h("th", { text: t("trace.origin") }))));
      const tbody = h("tbody");
      for (const line of data.lines) {
        tbody.appendChild(
          h(
            "tr",
            {},
            h("td", { text: line.productName }),
            h("td", { class: "num", text: fmtQty(line.saleMode, Math.abs(line.qty)) }),
            h("td", { class: "mono", text: line.lotCode || "—" }),
            h("td", { text: line.supplierName || "—" }),
            h("td", { text: [line.origin?.slaughterCountry, line.origin?.birthCountry].filter(Boolean).join(" / ") || "—" }),
          ),
        );
      }
      table.appendChild(tbody);
      saleDetail.appendChild(table);
      saleDetail.appendChild(
        h(
          "button",
          {
            class: "btn btn-sm",
            type: "button",
            onclick: () =>
              reportHtml(
                {
                  title: `${t("trace.backward")} · ${data.sale.fullNumber}`,
                  meta: [fmtDateTime(data.sale.createdAt)],
                  columns: [
                    { label: t("trace.product"), align: "left" },
                    { label: t("trace.qty"), align: "right" },
                    { label: t("trace.lot"), align: "left" },
                    { label: t("trace.supplier"), align: "left" },
                  ],
                  rows: data.lines.map((line) => [line.productName, fmtQty(line.saleMode, Math.abs(line.qty)), line.lotCode || "—", line.supplierName || "—"]),
                },
                store.settings,
              ),
          },
          icon("printer", 14),
          t("trace.exportReport"),
        ),
      );
    } catch (error) {
      saleDetail.innerHTML = "";
      saleDetail.appendChild(notice("danger", error.message));
    }
  }

  lotSearch.addEventListener("keydown", (event) => {
    if (event.key === "Enter") searchLots();
  });
  lotSearch.addEventListener("input", () => {
    if (!lotSearch.value.trim()) {
      lotResults.innerHTML = "";
      lotDetail.innerHTML = "";
    }
  });
  saleSearch.addEventListener("keydown", (event) => {
    if (event.key === "Enter") loadSale();
  });

  return () => {};
}
