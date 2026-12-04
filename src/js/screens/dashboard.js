import { api } from "../api.js";
import { t } from "../i18n.js";
import { fmtDate, fmtMoney, fmtQty, fmtTime } from "../format.js";
import { icon } from "../icons.js";
import { navigate } from "../router.js";
import { store } from "../store.js";
import { emptyState, errorToast, h, pageHeader, toast } from "../ui.js";

export async function render(root) {
  root.innerHTML = "";
  const [data, lowStock, expiring] = await Promise.all([
    api.dashboard(),
    api.lowStock().catch(() => []),
    api.expiringLots().catch(() => []),
  ]);

  const page = h("div", { class: "page" });

  page.appendChild(
    pageHeader(
      t("dashboard.title"),
      `${fmtDate(new Date().toISOString())} · ${data.businessName}`,
      [
        h(
          "button",
          { class: "btn btn-primary", type: "button", onclick: () => navigate("pos") },
          icon("pos", 16),
          t("dashboard.newSale"),
        ),
        store.canManage()
          ? h(
              "button",
              { class: "btn", type: "button", onclick: () => navigate("purchases") },
              icon("truck", 16),
              t("dashboard.newPurchase"),
            )
          : null,
      ],
    ),
  );

  const metrics = h("div", { class: "grid cols-4" });
  metrics.append(
    metric(t("dashboard.salesToday"), fmtMoney(data.todayTotalCents), t("dashboard.ticketsToday") + `: ${data.todayTicketCount}`, "accent"),
    metric(t("dashboard.ticketsToday"), String(data.todayTicketCount), t("dashboard.averageTicket") + `: ${fmtMoney(data.todayAverageCents)}`, "blue"),
    metric(
      t("dashboard.cashState"),
      data.cashOpen ? t("header.cashOpen") : t("header.cashClosed"),
      data.cashOpen ? t("dashboard.cashOpenSince", { time: fmtTime(data.cashOpenedAt) }) : t("cash.openHint"),
      data.cashOpen ? "" : "danger",
    ),
    metric(
      t("dashboard.lowStock"),
      String(data.lowStockCount),
      `${t("dashboard.expiring")}: ${data.expiringCount}`,
      data.lowStockCount > 0 ? "danger" : "",
    ),
  );
  page.appendChild(metrics);

  // Gráfico de 7 días (SVG/CSS propio, sin librerías).
  const max = Math.max(1, ...data.week.map((d) => d.totalCents));
  const chart = h("div", { class: "bar-chart", role: "img", "aria-label": t("dashboard.weekChart") });
  data.week.forEach((day, index) => {
    const height = Math.max(3, Math.round((day.totalCents / max) * 120));
    chart.appendChild(
      h(
        "div",
        { class: "bar-col" },
        h("div", { class: "bar-value", text: day.totalCents > 0 ? fmtMoney(day.totalCents) : "" }),
        h("div", {
          class: `bar ${index === data.week.length - 1 ? "today" : ""}`,
          style: { height: `${height}px` },
          title: `${fmtDate(day.date)}: ${fmtMoney(day.totalCents)}`,
        }),
        h("div", { class: "bar-label", text: new Date(`${day.date}T00:00:00`).toLocaleDateString("es-ES", { weekday: "short" }) }),
      ),
    );
  });

  const left = h(
    "div",
    { class: "card" },
    h(
      "div",
      { class: "card-head" },
      h("h2", { text: t("dashboard.weekChart") }),
    ),
    h("div", { class: "card-body" }, chart),
  );

  const alerts = h("div", { class: "card" });
  alerts.appendChild(
    h(
      "div",
      { class: "card-head" },
      h("h2", { text: t("dashboard.alerts") }),
      h(
        "button",
        { class: "btn btn-ghost btn-sm", type: "button", onclick: () => navigate("stock") },
        t("common.seeAll"),
      ),
    ),
  );
  const alertBody = h("div", { class: "card-body tight" });
  if (!data.lowStockCount && !data.expiringCount && !data.expiredCount) {
    alertBody.appendChild(emptyState("check", t("dashboard.noAlerts"), t("dashboard.noAlertsHint")));
  } else {
    if (data.expiredCount > 0) {
      alertBody.appendChild(
        alertRow("danger", t("stock.expired"), `${data.expiredCount} · ${t("dashboard.expired")}`, () => navigate("stock")),
      );
    }
    if (data.expiringCount > 0) {
      alertBody.appendChild(
        alertRow("warn", t("dashboard.expiring"), `${data.expiringCount} ${t("stock.lots")}`, () => navigate("stock")),
      );
    }
    if (data.lowStockCount > 0) {
      alertBody.appendChild(
        alertRow("danger", t("dashboard.lowStock"), `${data.lowStockCount} ${t("products.title")}`, () => navigate("stock")),
      );
    }
    for (const lot of expiring.slice(0, 4)) {
      alertBody.appendChild(
        h(
          "div",
          { class: "alert-row" },
          icon("clock", 16),
          h(
            "div",
            { class: "grow" },
            h("div", { text: lot.productName, style: { fontWeight: "600" } }),
            h("div", {
              class: "muted",
              text: `${t("stock.lotCode")} ${lot.code} · ${fmtDate(lot.expiryDate)}`,
              style: { fontSize: "12px" },
            }),
          ),
          h("span", { class: "badge badge-red", text: t("stock.soon", { days: lot.daysLeft ?? 0 }) }),
        ),
      );
    }
  }
  alerts.appendChild(alertBody);

  page.appendChild(h("div", { class: "grid cols-2", style: { marginTop: "16px" } }, left, alerts));

  // Accesos rápidos.
  const quick = h("div", { class: "quick-actions", style: { marginTop: "16px" } });
  const quickItems = [
    quickAction("pos", t("dashboard.newSale"), () => navigate("pos")),
    store.canManage() ? quickAction("truck", t("dashboard.newPurchase"), () => navigate("purchases")) : null,
    store.canManage() ? quickAction("layers", t("dashboard.adjustStock"), () => navigate("stock")) : null,
    !data.cashOpen ? quickAction("cash", t("dashboard.openCash"), () => navigate("cash")) : null,
  ];
  quick.append(...quickItems.filter(Boolean));
  page.appendChild(
    h(
      "div",
      { class: "section" },
      h("div", { class: "section-head" }, h("h2", { text: t("dashboard.quickActions") })),
      quick,
    ),
  );

  // Más vendidos.
  const top = h("div", { class: "section" }, h("div", { class: "section-head" }, h("h2", { text: t("dashboard.topProducts") })));
  if (data.topProducts.length === 0) {
    top.appendChild(
      h("div", { class: "card" }, emptyState("chart", t("dashboard.noSalesYet"), t("dashboard.noSalesHint"))),
    );
  } else {
    const table = h("table", { class: "table" });
    table.appendChild(
      h(
        "thead",
        {},
        h(
          "tr",
          {},
          h("th", { text: t("products.title") }),
          h("th", { class: "num", text: t("common.quantity") }),
          h("th", { class: "num", text: t("common.total") }),
        ),
      ),
    );
    const tbody = h("tbody");
    for (const item of data.topProducts) {
      tbody.appendChild(
        h(
          "tr",
          {},
          h("td", { text: item.name }),
          h("td", { class: "num", text: fmtQty(item.saleMode, item.qty) }),
          h("td", { class: "num", text: fmtMoney(item.totalCents) }),
        ),
      );
    }
    table.appendChild(tbody);
    top.appendChild(h("div", { class: "table-wrap" }, table));
  }
  page.appendChild(top);

  root.appendChild(page);
  return () => {};
}

function metric(label, value, foot, tone = "") {
  return h(
    "div",
    { class: `card metric ${tone}` },
    h("div", { class: "metric-label", text: label }),
    h("div", { class: "metric-value", text: value }),
    h("div", { class: "metric-foot", text: foot }),
  );
}

function alertRow(tone, title, detail, onClick) {
  return h(
    "button",
    {
      class: "alert-row",
      style: { width: "100%", background: "transparent", border: 0, textAlign: "left", cursor: "pointer" },
      type: "button",
      onclick: onClick,
    },
    icon(tone === "danger" ? "alert" : "clock", 16),
    h("div", { class: "grow" }, h("div", { text: title, style: { fontWeight: "600" } }), h("div", { class: "muted", text: detail, style: { fontSize: "12px" } })),
    icon("chevronRight", 16),
  );
}

function quickAction(iconName, label, onClick) {
  return h(
    "button",
    { class: "quick-action", type: "button", onclick: onClick },
    icon(iconName, 20),
    h("span", { text: label }),
  );
}
