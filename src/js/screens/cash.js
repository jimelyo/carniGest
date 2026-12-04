import { api } from "../api.js";
import { t } from "../i18n.js";
import { fmtDateTime, fmtMoney, fmtPercent, parseAmountToCents } from "../format.js";
import { icon } from "../icons.js";
import { store } from "../store.js";
import { printSale, zReportHtml } from "../ticket.js";
import {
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

export async function render(root) {
  root.innerHTML = "";
  const [status, closures] = await Promise.all([api.cashStatus(), api.cashClosures()]);
  const page = h("div", { class: "page" });
  page.appendChild(
    pageHeader(t("cash.title"), t("cash.subtitle"), [
      h(
        "button",
        { class: "btn", type: "button", onclick: () => render(root) },
        icon("refresh", 15),
        t("common.refresh"),
      ),
    ]),
  );

  if (status.open && status.session) {
    page.appendChild(renderOpenSession(status));
  } else {
    page.appendChild(renderClosedState());
  }

  page.appendChild(renderClosures(closures));
  root.appendChild(page);
  store.refreshCash().catch(() => {});

  // ------------------------------------------------------------------ abierta
  function renderOpenSession(current) {
    const session = current.session;
    const wrap = h("div");

    const metrics = h("div", { class: "grid cols-3" });
    metrics.append(
      metric(t("cash.openingFloat"), fmtMoney(session.openingFloatCents), `${t("cash.openedAt")} ${fmtDateTime(session.openedAt)}`),
      metric(t("cash.expectedCash"), fmtMoney(current.expectedCents), `${t("cash.openedBy")} ${session.userName}`, "accent"),
      metric(t("cash.state"), t("cash.open"), t("cash.open"), "blue"),
    );
    wrap.appendChild(metrics);

    const body = h("div");
    wrap.appendChild(
      h(
        "div",
        { class: "card", style: { marginTop: "16px" } },
        h(
          "div",
          { class: "card-head" },
          h("h2", { text: t("cash.movements") }),
          h("div", { class: "spacer" }),
          h(
            "button",
            { class: "btn btn-sm", type: "button", onclick: () => openMovementModal(session, () => render(root)) },
            icon("plus", 14),
            t("cash.addMovement"),
          ),
          h(
            "button",
            { class: "btn btn-sm btn-primary", type: "button", onclick: () => openCloseModal(session, current.expectedCents) },
            icon("check", 14),
            t("cash.closeCash"),
          ),
        ),
        body,
      ),
    );

    body.appendChild(loadingBlock());
    api
      .cashMovements(session.id)
      .then((movements) => {
        body.innerHTML = "";
        if (movements.length === 0) {
          body.appendChild(emptyState("cash", t("cash.noMovements"), t("cash.addMovement")));
        } else {
          const table = h("table", { class: "table compact" });
          table.appendChild(
            h(
              "thead",
              {},
              h(
                "tr",
                {},
                h("th", { text: t("common.date") }),
                h("th", { text: t("cash.reason") }),
                h("th", { text: t("header.user") }),
                h("th", { class: "num", text: t("common.amount") }),
              ),
            ),
          );
          const tbody = h("tbody");
          for (const movement of movements) {
            tbody.appendChild(
              h(
                "tr",
                {},
                h("td", { class: "muted", text: fmtDateTime(movement.createdAt) }),
                h("td", { text: movement.reason }),
                h("td", { text: movement.userName }),
                h("td", {
                  class: `num ${movement.kind === "IN" ? "success-text" : "danger-text"}`,
                  text: `${movement.kind === "IN" ? "+" : "−"}${fmtMoney(movement.amountCents)}`,
                }),
              ),
            );
          }
          table.appendChild(tbody);
          body.appendChild(table);
        }
      })
      .catch((error) => {
        body.innerHTML = "";
        body.appendChild(notice("danger", error.message));
      });

    return wrap;
  }

  // ------------------------------------------------------------------ cerrada
  function renderClosedState() {
    const wrap = h("div");
    wrap.appendChild(
      h(
        "div",
        { class: "card" },
        h(
          "div",
          { class: "card-head" },
          h("h2", { text: t("cash.openTitle") }),
          h("span", { class: "hint", text: t("cash.closed") }),
        ),
        h(
          "div",
          { class: "card-body", style: { maxWidth: "440px" } },
          notice("info", t("cash.openHint"), "cash"),
          field(t("cash.openingFloat"), Object.assign(numberInput({ placeholder: "0,00" }), { id: "opening-float" }), {
            required: true,
          }),
          h(
            "button",
            {
              class: "btn btn-primary btn-lg",
              type: "button",
              onclick: async () => {
                const input = document.getElementById("opening-float");
                const cents = parseAmountToCents(input.value);
                if (cents === null || cents < 0) {
                  toast(t("common.invalidAmount"), { type: "error" });
                  return;
                }
                try {
                  await api.openCash(cents);
                  toast(t("cash.openOk"), { type: "success" });
                  await store.refreshCash();
                  render(root);
                } catch (error) {
                  errorToast(error);
                }
              },
            },
            icon("cash", 16),
            t("cash.openAction"),
          ),
        ),
      ),
    );
    return wrap;
  }

  // ------------------------------------------------------------------ cierres
  function renderClosures(list) {
    const section = h("div", { class: "section" });
    section.appendChild(h("div", { class: "section-head" }, h("h2", { text: t("cash.closures") })));
    if (list.length === 0) {
      section.appendChild(h("div", { class: "card" }, emptyState("cash", t("cash.noClosures"), t("cash.openHint"))));
      return section;
    }
    section.appendChild(
      dataTable({
        rows: list,
        columns: [
          { key: "closedAt", label: t("common.date"), render: (row) => fmtDateTime(row.closedAt) },
          { key: "userName", label: t("header.user") },
          { key: "expectedCents", label: t("cash.expectedCash"), align: "right", render: (row) => fmtMoney(row.expectedCents) },
          { key: "countedCents", label: t("cash.countedCash"), align: "right", render: (row) => fmtMoney(row.countedCents) },
          {
            key: "differenceCents",
            label: t("cash.difference"),
            align: "right",
            render: (row) =>
              h("span", {
                class: row.differenceCents === 0 ? "" : "danger-text",
                text: fmtMoney(row.differenceCents),
              }),
          },
          {
            key: "actions",
            label: "",
            sortable: false,
            align: "right",
            render: (row) =>
              h(
                "button",
                {
                  class: "btn btn-sm",
                  type: "button",
                  onclick: () => showZ(row.id),
                },
                t("cash.viewZ"),
              ),
          },
        ],
      }),
    );
    return section;
  }

  // ------------------------------------------------------------------ modales
  function openMovementModal(session, onDone) {
    const kindSelect = selectInput([
      { value: "IN", label: t("cash.movementIn") },
      { value: "OUT", label: t("cash.movementOut") },
    ]);
    const amount = numberInput({ placeholder: "0,00" });
    const reason = textInput({ placeholder: t("cash.reason") });
    const modal = openModal({
      title: t("cash.addMovement"),
      width: "narrow",
      body: [
        field(t("common.amount"), amount, { required: true }),
        field(t("cash.reason"), reason, { required: true }),
        field(t("payment.method"), kindSelect),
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
            if (!reason.value.trim()) {
              toast(t("common.requiredField"), { type: "error" });
              return;
            }
            try {
              await api.addCashMovement(kindSelect.value, cents, reason.value.trim());
              modal.close();
              toast(t("common.saved"), { type: "success" });
              onDone?.();
            } catch (error) {
              errorToast(error);
            }
          },
        }),
      ],
    });
  }

  function openCloseModal(session, expected) {
    const counted = numberInput({ placeholder: "0,00" });
    const notes = textInput({ placeholder: t("common.optional") });
    const modal = openModal({
      title: t("cash.closeTitle"),
      subtitle: t("cash.closeHint"),
      width: "narrow",
      body: [
        h(
          "div",
          { class: "pay-summary" },
          h("div", { class: "row" }, h("span", { text: t("cash.openingFloat") }), h("span", { text: fmtMoney(session.openingFloatCents) })),
          h("div", { class: "row" }, h("span", { text: t("cash.expectedCash") }), h("span", { class: "total", text: fmtMoney(expected) })),
        ),
        field(t("cash.countedCash"), counted, { required: true }),
        field(t("common.notes"), notes),
        notice("warn", t("cash.closeHint"), "alert"),
      ],
      footer: [
        h("button", { class: "btn", type: "button", text: t("common.cancel"), onclick: () => modal.close() }),
        h("button", {
          class: "btn btn-danger",
          type: "button",
          text: t("cash.closeCash"),
          onclick: async () => {
            const cents = parseAmountToCents(counted.value);
            if (cents === null || cents < 0) {
              toast(t("common.invalidAmount"), { type: "error" });
              return;
            }
            const ok = await confirmAction({
              title: t("cash.closeTitle"),
              message: t("cash.closeConfirm"),
              danger: true,
            });
            if (!ok) return;
            try {
              const report = await api.closeCash(cents, notes.value.trim() || null);
              modal.close();
              toast(t("cash.closedOk"), { type: "success" });
              await store.refreshCash();
              render(root);
              showZReport(report.session.id);
            } catch (error) {
              errorToast(error);
            }
          },
        }),
      ],
    });
  }

  async function showZ(sessionId) {
    try {
      const report = await api.zReport(sessionId);
      showZReportModal(report);
    } catch (error) {
      errorToast(error);
    }
  }

  function showZReport(sessionId) {
    showZ(sessionId);
  }

  function showZReportModal(report) {
    const body = h("div");
    body.appendChild(
      h(
        "div",
        { class: "pay-summary" },
        h("div", { class: "row" }, h("span", { text: t("cash.ticketCount") }), h("span", { text: String(report.ticketCount) })),
        h("div", { class: "row" }, h("span", { text: t("cash.invoiceCount") }), h("span", { text: String(report.invoiceCount) })),
        h("div", { class: "row" }, h("span", { text: t("cash.creditNoteCount") }), h("span", { text: String(report.creditNoteCount) })),
        h("div", { class: "row" }, h("span", { text: t("cash.salesTotal") }), h("span", { class: "total", text: fmtMoney(report.totalCents) })),
        h("div", { class: "row" }, h("span", { text: t("cash.expectedCash") }), h("span", { text: fmtMoney(report.expectedCashCents) })),
        h("div", { class: "row" }, h("span", { text: t("cash.countedCash") }), h("span", { text: fmtMoney(report.session.countedCents) })),
        h("div", { class: "row" }, h("span", { text: t("cash.difference") }), h("span", { class: "total", text: fmtMoney(report.session.differenceCents) })),
      ),
    );
    const methods = h("table", { class: "table compact" });
    methods.appendChild(h("thead", {}, h("tr", {}, h("th", { text: t("payment.method") }), h("th", { class: "num", text: t("common.amount") }), h("th", { class: "num", text: t("common.count") }))));
    const mbody = h("tbody");
    for (const method of report.salesByMethod) {
      mbody.appendChild(
        h("tr", {}, h("td", { text: t(`payment.${method.method}`) }), h("td", { class: "num", text: fmtMoney(method.amountCents) }), h("td", { class: "num", text: String(method.count) })),
      );
    }
    methods.appendChild(mbody);
    body.appendChild(h("div", { class: "section" }, h("div", { class: "section-head" }, h("h2", { text: t("cash.salesByMethod") })), methods));

    const vat = h("table", { class: "table compact" });
    vat.appendChild(h("thead", {}, h("tr", {}, h("th", { text: t("common.vat") }), h("th", { class: "num", text: t("common.base") }), h("th", { class: "num", text: t("common.vat") }))));
    const vbody = h("tbody");
    for (const tax of report.vatBreakdown) {
      vbody.appendChild(
        h("tr", {}, h("td", { text: fmtPercent(tax.vatBps) }), h("td", { class: "num", text: fmtMoney(tax.baseCents) }), h("td", { class: "num", text: fmtMoney(tax.vatCents) })),
      );
    }
    vat.appendChild(vbody);
    body.appendChild(h("div", { class: "section" }, h("div", { class: "section-head" }, h("h2", { text: t("cash.vatBreakdown") })), vat));

    const modal = openModal({
      title: t("cash.zReportTitle", { date: fmtDateTime(report.session.closedAt) }),
      width: "wide",
      body,
      footer: [
        h("button", { class: "btn", type: "button", text: t("common.close"), onclick: () => modal.close() }),
        h(
          "button",
          { class: "btn btn-primary", type: "button", onclick: () => zReportHtml(report, store.settings) },
          icon("printer", 16),
          t("cash.printZ"),
        ),
      ],
    });
  }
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
