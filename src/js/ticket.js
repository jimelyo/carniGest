// Documentos imprimibles: ticket 80 mm, factura A4 y cierre Z.
import { fmtDate, fmtDateTime, fmtMoney, fmtPercent, fmtQty, fmtTime } from "./format.js";
import { esc, printDocument } from "./ui.js";
import { t } from "./i18n.js";
import { api } from "./api.js";

const TICKET_FONTS = {
  mono: "Cascadia Mono, Consolas, monospace",
  sans: "Segoe UI, system-ui, sans-serif",
  arial: "Arial, Helvetica, sans-serif",
  serif: "Georgia, Times New Roman, serif",
  courier: "Courier New, Courier, monospace",
};

function ticketTypography(settings) {
  const family = TICKET_FONTS[settings.ticket_font_family] || TICKET_FONTS.mono;
  const parsed = Number.parseFloat(String(settings.ticket_font_size ?? "").replace(",", "."));
  const size = Number.isFinite(parsed) ? Math.min(18, Math.max(7, parsed)) : 10.5;
  const weight = settings.ticket_bold === "1" ? 700 : 400;
  return `--ticket-font:${family};--ticket-size:${size}pt;--ticket-weight:${weight}`;
}

export function businessLines(settings) {
  const name = settings.business_name?.trim() || t("app.name");
  const address = [settings.address, `${settings.postal_code || ""} ${settings.city || ""}`.trim()]
    .filter(Boolean)
    .join(" · ");
  return {
    name,
    legal: settings.legal_name || "",
    nif: settings.nif || "",
    address,
    phone: settings.phone || "",
    email: settings.email || "",
    regime: settings.vat_regime || "GENERAL",
    footer: settings.ticket_footer || t("doc.footer"),
  };
}

function docTitle(docType) {
  if (docType === "INVOICE") return t("doc.legalInvoice");
  if (docType === "CREDIT_NOTE") return t("doc.legalCredit");
  return t("doc.legalSimplified");
}

function methodLabel(code) {
  return t(`payment.${code}`);
}

export function ticketHtml(sale, settings, qrSvg = null) {
  const biz = businessLines(settings);
  const isCredit = sale.docType === "CREDIT_NOTE";
  const showVat = biz.regime !== "RE";

  const lines = sale.lines
    .map((line) => {
      const qty = line.saleMode === "WEIGHT" ? fmtQty("WEIGHT", Math.abs(line.qty)) : `${Math.abs(line.qty)} ud.`;
      const unit = line.saleMode === "WEIGHT" ? `${fmtMoney(line.unitPriceCents)}/kg` : fmtMoney(line.unitPriceCents);
      const discount = line.discountBps > 0 ? `<div class="small">${t("common.discount")} ${fmtPercent(line.discountBps)}</div>` : "";
      return `<tr>
        <td>${esc(line.productName)}${discount}<div class="small">${qty} × ${unit}</div></td>
        <td class="r">${fmtMoney(line.lineTotalCents)}</td>
      </tr>`;
    })
    .join("");

  const vat = showVat
    ? `<div class="sep"></div>${sale.taxes
        .map(
          (tax) =>
            `<div class="small">${t("common.base")} ${fmtPercent(tax.vatBps)}: ${fmtMoney(tax.baseCents)} · ${t("common.vat")}: ${fmtMoney(tax.vatCents)}</div>`,
        )
        .join("")}`
    : `<div class="small">${t("doc.reNote")}</div>`;

  const payments = sale.payments
    .map(
      (payment) =>
        `<div class="small">${esc(methodLabel(payment.method))}: ${fmtMoney(payment.amountCents)}</div>`,
    )
    .join("");

  const customer = sale.customerName
    ? `<div class="small">${t("doc.customer")}: ${esc(sale.customerName)}</div>${
        sale.customerNif ? `<div class="small">NIF: ${esc(sale.customerNif)}</div>` : ""
      }`
    : "";

  const original = sale.originalFullNumber
    ? `<div class="small">${t("doc.original")}: ${esc(sale.originalFullNumber)}</div>`
    : "";

  return `<div class="print-ticket" style="${ticketTypography(settings)}">
    <div class="center biz">${esc(biz.name)}</div>
    <div class="center small">${esc(biz.legal)}${biz.legal ? " · " : ""}NIF ${esc(biz.nif)}</div>
    <div class="center small">${esc(biz.address)}</div>
    <div class="center small">${esc(biz.phone)}</div>
    <div class="sep"></div>
    <div class="center"><strong>${docTitle(sale.docType)}</strong></div>
    <div class="small">${t("doc.number")}: ${esc(sale.fullNumber)}</div>
    <div class="small">${t("doc.date")}: ${fmtDate(sale.createdAt)} ${fmtTime(sale.createdAt)}</div>
    <div class="small">${t("doc.seller")}: ${esc(sale.userName)}</div>
    ${customer}
    ${original}
    <div class="sep"></div>
    <table>${lines}</table>
    <div class="sep"></div>
    <div class="rowline ticket-total" style="display:flex;justify-content:space-between">
      <span>${t("doc.total")}</span><span>${fmtMoney(sale.totalCents)}</span>
    </div>
    ${vat}
    <div class="sep"></div>
    ${payments}
    ${sale.changeCents > 0 ? `<div class="small">${t("doc.change")}: ${fmtMoney(sale.changeCents)}</div>` : ""}
    <div class="sep"></div>
    <div class="center small">${esc(biz.footer)}</div>
    ${qrBlock(qrSvg)}
    <div class="center small">${t("doc.hash")}: ${esc(sale.hash.slice(0, 16))}…</div>
    <div class="center small">${esc(biz.name)} · ${t("app.name")}</div>
  </div>`;
}

export function invoiceHtml(sale, settings, qrSvg = null) {
  const biz = businessLines(settings);
  const isCredit = sale.docType === "CREDIT_NOTE";
  const rows = sale.lines
    .map(
      (line) => `<tr>
      <td>${esc(line.productName)}</td>
      <td class="r">${line.saleMode === "WEIGHT" ? fmtQty("WEIGHT", Math.abs(line.qty)) : `${Math.abs(line.qty)} ud.`}</td>
      <td class="r">${fmtMoney(line.unitPriceCents)}</td>
      <td class="r">${line.discountBps > 0 ? fmtPercent(line.discountBps) : "—"}</td>
      <td class="r">${fmtPercent(line.vatBps)}</td>
      <td class="r">${fmtMoney(line.lineTotalCents)}</td>
    </tr>`,
    )
    .join("");

  const vatRows = sale.taxes
    .map(
      (tax) => `<tr><td>${fmtPercent(tax.vatBps)}</td><td class="r">${fmtMoney(tax.baseCents)}</td><td class="r">${fmtMoney(tax.vatCents)}</td></tr>`,
    )
    .join("");

  return `<div class="print-invoice">
    <header>
      <div>
        <h1>${esc(biz.name)}</h1>
        <div>${esc(biz.legal)}</div>
        <div>NIF: ${esc(biz.nif)}</div>
        <div>${esc(biz.address)}</div>
        <div>${esc(biz.phone)} ${esc(biz.email)}</div>
      </div>
      <div style="text-align:right">
        <div style="font-size:14pt;font-weight:700">${docTitle(sale.docType)}</div>
        <div>${t("doc.number")}: ${esc(sale.fullNumber)}</div>
        <div>${t("doc.date")}: ${fmtDate(sale.createdAt)}</div>
        ${sale.originalFullNumber ? `<div>${t("doc.original")}: ${esc(sale.originalFullNumber)}</div>` : ""}
      </div>
    </header>
    <div class="two">
      <div class="box">
        <strong>${t("doc.customer")}</strong><br />
        ${esc(sale.customerName || "—")}<br />
        NIF: ${esc(sale.customerNif || "—")}<br />
        ${esc(sale.customerAddress || "")}<br />
        ${esc(`${sale.customerPostalCode || ""} ${sale.customerCity || ""}`.trim())}<br />
        ${esc(sale.customerProvince || "")}
      </div>
      <div class="box">
        <strong>${t("doc.payment")}</strong><br />
        ${sale.payments.map((p) => `${esc(methodLabel(p.method))}: ${fmtMoney(p.amountCents)}`).join("<br />")}
        ${isCredit ? `<div style="margin-top:6px">${t("doc.original")}: ${esc(sale.originalFullNumber || "")}</div>` : ""}
      </div>
    </div>
    <table>
      <thead>
        <tr>
          <th>${t("doc.line")}</th>
          <th class="r">${t("doc.qty")}</th>
          <th class="r">${t("doc.price")}</th>
          <th class="r">${t("common.discount")}</th>
          <th class="r">${t("common.vat")}</th>
          <th class="r">${t("doc.total")}</th>
        </tr>
      </thead>
      <tbody>${rows}</tbody>
    </table>
    <div class="two" style="margin-top:14px">
      <div>
        <table>
          <thead><tr><th>${t("common.vat")}</th><th class="r">${t("common.base")}</th><th class="r">${t("common.vat")}</th></tr></thead>
          <tbody>${vatRows}</tbody>
        </table>
      </div>
      <div class="totals">
        <div><span>${t("common.base")}</span><span>${fmtMoney(sale.baseTotalCents)}</span></div>
        <div><span>${t("common.vat")}</span><span>${fmtMoney(sale.vatTotalCents)}</span></div>
        <div class="grand"><span>${t("doc.totalWithVat")}</span><span>${fmtMoney(sale.totalCents)}</span></div>
      </div>
    </div>
    <div class="invoice-qr">${qrBlock(qrSvg)}</div>
    <p style="font-size:8pt;color:#666;margin-top:18px">${esc(biz.footer)} · ${t("doc.hash")}: ${esc(sale.hash)}</p>
  </div>`;
}

export async function printSale(sale, settings, { invoice = false } = {}) {
  let qrSvg = null;
  try {
    qrSvg = await api.verifactuQr(sale.id);
  } catch {
    qrSvg = null;
  }
  const html =
    invoice || sale.docType === "INVOICE"
      ? invoiceHtml(sale, settings, qrSvg)
      : ticketHtml(sale, settings, qrSvg);
  printDocument(html, "ticket");
}

function qrBlock(svg) {
  if (!svg) return `<div class="ticket-verifactu">${esc(t("verifactu.ticketLegend"))}</div>`;
  return `<div class="ticket-qr">${svg}<div class="ticket-qr-legend">${esc(t("verifactu.ticketLegend"))}</div></div>`;
}

/**
 * Factura en estado de borrador: se puede imprimir o guardar como PDF, pero no
 * lleva número, QR ni registro fiscal. Se marca claramente como BORRADOR.
 */
export function draftInvoiceHtml(draft, settings) {
  const biz = businessLines(settings);
  const rows = (draft.lines || [])
    .map((line) => {
      const qty =
        line.saleMode === "WEIGHT"
          ? fmtQty("WEIGHT", Math.abs(line.qty))
          : `${Math.abs(line.qty)} ud.`;
      const price =
        line.saleMode === "WEIGHT"
          ? `${fmtMoney(line.unitPriceCents)}/kg`
          : fmtMoney(line.unitPriceCents);
      return `<tr>
        <td>${esc(line.productName)}${line.discountBps > 0 ? `<div class="small">Dto. ${fmtPercent(line.discountBps)}</div>` : ""}</td>
        <td class="r">${qty}</td>
        <td class="r">${price}</td>
        <td class="r">${fmtMoney(line.lineTotalCents)}</td>
      </tr>`;
    })
    .join("");
  const taxes = (draft.taxes || [])
    .map(
      (tax) =>
        `<div class="small">Base ${fmtPercent(tax.vatBps)}: ${fmtMoney(tax.baseCents)} · IVA: ${fmtMoney(tax.vatCents)}</div>`,
    )
    .join("");
  const customer = draft.customerName
    ? `<div><strong>${esc(draft.customerName)}</strong></div>
       ${draft.customerNif ? `<div>NIF: ${esc(draft.customerNif)}</div>` : ""}
       ${draft.customerAddress ? `<div>${esc(draft.customerAddress)}</div>` : ""}
       <div>${esc(`${draft.customerPostalCode || ""} ${draft.customerCity || ""}`.trim())}</div>`
    : `<div class="muted">${t("invoices.customerRequired")}</div>`;

  return `<div class="print-invoice draft">
    <div class="draft-banner">${esc(t("invoices.draftBanner"))}</div>
    <header>
      <div>
        <h1>${esc(biz.name)}</h1>
        <div>${esc(biz.legal)}</div>
        <div>NIF ${esc(biz.nif)}</div>
        <div>${esc(biz.address)}</div>
        <div>${esc(biz.phone)}</div>
      </div>
      <div class="r">
        <h2>${esc(t("invoices.draftTitle"))}</h2>
        <div>${t("invoices.date")}: ${fmtDate(draft.createdAt)}</div>
        <div>${t("invoices.paymentMethod")}: ${esc(methodLabel(draft.paymentMethod || "CASH"))}</div>
      </div>
    </header>
    <div class="two">
      <div class="box">
        <div class="small">${t("invoices.customer")}</div>
        ${customer}
      </div>
      <div class="box">
        <div class="small">${t("invoices.notes")}</div>
        <div>${esc(draft.notes || "—")}</div>
      </div>
    </div>
    <table>
      <thead><tr><th>${t("invoices.product")}</th><th class="r">${t("invoices.quantity")}</th><th class="r">${t("invoices.price")}</th><th class="r">${t("invoices.total")}</th></tr></thead>
      <tbody>${rows}</tbody>
    </table>
    <div class="totals">
      <div><span>${t("invoices.base")}</span><span>${fmtMoney(draft.baseTotalCents)}</span></div>
      <div><span>${t("invoices.vat")}</span><span>${fmtMoney(draft.vatTotalCents)}</span></div>
      <div class="grand"><span>${t("invoices.total")}</span><span>${fmtMoney(draft.totalCents)}</span></div>
    </div>
    <div class="small">${taxes}</div>
    <p class="draft-footer">${esc(t("invoices.draftFooter"))}</p>
  </div>`;
}

/** Etiqueta de producto para báscula/impresora de etiquetas (RF-ETQ-01). */
export function labelHtml({ product, qty, amountCents, lotCode, expiry, packingDate }, settings) {
  const biz = businessLines(settings);
  const allergens = (product.allergens || "")
    .split(",")
    .map((code) => code.trim())
    .filter(Boolean)
    .map((code) => t(`allergens.${code}`))
    .join(", ");
  const unit = product.saleMode === "WEIGHT" ? "/kg" : "/ud.";
  return `<div class="print-label">
    <div class="label-biz">${esc(biz.name)}</div>
    <div class="label-name">${esc(product.name)}</div>
    <div class="label-price">${fmtMoney(product.priceCents)}${unit}</div>
    <div class="label-grid">
      <div><span>${t("pos.weight")}</span><strong>${product.saleMode === "WEIGHT" ? fmtQty("WEIGHT", qty) : `${qty} ud.`}</strong></div>
      <div><span>${t("common.total")}</span><strong>${fmtMoney(amountCents)}</strong></div>
    </div>
    <div class="label-meta">
      ${lotCode ? `<div>${t("stock.lotCode")}: ${esc(lotCode)}</div>` : ""}
      ${packingDate ? `<div>${t("stock.packing")}: ${fmtDate(packingDate)}</div>` : ""}
      ${expiry ? `<div>${t("stock.expiry")}: ${fmtDate(expiry)}</div>` : ""}
      ${allergens ? `<div>${t("products.allergens")}: ${esc(allergens)}</div>` : ""}
    </div>
    <div class="label-barcode">${esc(product.barcode || product.internalCode)}</div>
  </div>`;
}

export function printLabel(data, settings) {
  printDocument(labelHtml(data, settings), "label");
}

export function zReportHtml(report, settings) {
  const biz = businessLines(settings);
  const methods = report.salesByMethod
    .map((m) => `<tr><td>${esc(methodLabel(m.method))}</td><td class="r">${fmtMoney(m.amountCents)}</td><td class="r">${m.count}</td></tr>`)
    .join("");
  const vat = report.vatBreakdown
    .map((v) => `<tr><td>${fmtPercent(v.vatBps)}</td><td class="r">${fmtMoney(v.baseCents)}</td><td class="r">${fmtMoney(v.vatCents)}</td></tr>`)
    .join("");
  const movements = report.movements
    .map((m) => `<tr><td>${esc(m.reason)}</td><td class="r">${m.kind === "IN" ? "+" : "−"}${fmtMoney(m.amountCents)}</td></tr>`)
    .join("");

  const content = `<div class="print-ticket" style="${ticketTypography(settings)}">
    <div class="center biz">${esc(biz.name)}</div>
    <div class="center small">${esc(biz.legal)} · NIF ${esc(biz.nif)}</div>
    <div class="sep"></div>
    <div class="center"><strong>${t("cash.zReport")}</strong></div>
    <div class="small">${t("doc.date")}: ${fmtDateTime(report.session.closedAt || new Date().toISOString())}</div>
    <div class="small">${t("cash.openedBy")}: ${esc(report.session.userName)}</div>
    <div class="small">${t("cash.openingFloat")}: ${fmtMoney(report.session.openingFloatCents)}</div>
    <div class="sep"></div>
    <div class="small">${t("cash.ticketCount")}: ${report.ticketCount} · ${t("cash.invoiceCount")}: ${report.invoiceCount} · ${t("cash.creditNoteCount")}: ${report.creditNoteCount}</div>
    <div class="small">${t("cash.salesTotal")}: ${fmtMoney(report.totalCents)}</div>
    <div class="sep"></div>
    <table>${methods}</table>
    <div class="sep"></div>
    <table>${vat}</table>
    <div class="sep"></div>
    <table>${movements}</table>
    <div class="sep"></div>
    <div class="small">${t("cash.cashIn")}: ${fmtMoney(report.cashInCents)}</div>
    <div class="small">${t("cash.cashOut")}: ${fmtMoney(report.cashOutCents)}</div>
    <div class="small">${t("cash.expectedCash")}: ${fmtMoney(report.expectedCashCents)}</div>
    <div class="small">${t("cash.countedCash")}: ${fmtMoney(report.session.countedCents || 0)}</div>
    <div class="tot">${t("cash.difference")}: ${fmtMoney(report.session.differenceCents || 0)}</div>
    <div class="sep"></div>
    <div class="center small">${esc(biz.footer)}</div>
  </div>`;
  printDocument(content, "ticket");
}

export function reportHtml({ title, subtitle, meta = [], columns, rows, totals = [] }, settings) {
  const biz = businessLines(settings);
  const head = columns.map((c) => `<th class="${c.align === "right" ? "r" : ""}">${esc(c.label)}</th>`).join("");
  const body = rows
    .map(
      (row) =>
        `<tr>${row
          .map((cell, index) => `<td class="${columns[index]?.align === "right" ? "r" : ""}">${esc(cell)}</td>`)
          .join("")}</tr>`,
    )
    .join("");
  const foot = totals.length
    ? `<tfoot><tr>${totals
        .map((cell, index) => `<td class="${columns[index]?.align === "right" ? "r" : ""}">${esc(cell)}</td>`)
        .join("")}</tr></tfoot>`
    : "";

  const html = `<div class="print-report">
    <h1>${esc(biz.name)}</h1>
    <div class="sub">${esc(biz.legal)} · NIF ${esc(biz.nif)} · ${esc(biz.address)}</div>
    <h2 style="font-size:13pt;margin:8px 0 2px">${esc(title)}</h2>
    <div class="meta">${meta.map((m) => `<span>${esc(m)}</span>`).join("")}</div>
    <table><thead><tr>${head}</tr></thead><tbody>${body}</tbody>${foot}</table>
    <p style="font-size:8pt;color:#666;margin-top:12px">${t("reports.informational")} · ${fmtDateTime(new Date().toISOString())}</p>
  </div>`;
  printDocument(html, "report");
}

