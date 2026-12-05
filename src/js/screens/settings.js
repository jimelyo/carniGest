import { api } from "../api.js";
import { t } from "../i18n.js";
import { fmtMoney, fmtPercent } from "../format.js";
import { icon } from "../icons.js";
import { navigate } from "../router.js";
import { store } from "../store.js";
import { checkForUpdates } from "../updater.js";
import {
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

const TICKET_FONTS = {
  mono: "Cascadia Mono, Consolas, monospace",
  sans: "Segoe UI, system-ui, sans-serif",
  arial: "Arial, Helvetica, sans-serif",
  serif: "Georgia, Times New Roman, serif",
  courier: "Courier New, Courier, monospace",
};

const TABS = [
  { id: "business", label: "settings.tabBusiness" },
  { id: "sales", label: "settings.tabSales" },
  { id: "stock", label: "settings.tabStock" },
  { id: "appearance", label: "settings.tabAppearance" },
  { id: "security", label: "settings.tabSecurity" },
  { id: "backups", label: "settings.tabBackups" },
];

export async function render(root) {
  root.innerHTML = "";
  let active = "business";
  const settings = { ...store.settings };
  const vatRates = await api.vatRates();
  const paymentMethods = await api.paymentMethods();

  const page = h("div", { class: "page" });
  page.appendChild(pageHeader(t("settings.title"), t("settings.subtitle"), []));
  const tabs = h("div", { class: "tabs" });
  const host = h("div");
  page.append(tabs, host);
  root.appendChild(page);

  for (const tab of TABS) {
    tabs.appendChild(
      h(
        "button",
        {
          class: `tab ${tab.id === active ? "active" : ""}`,
          type: "button",
          dataset: { tab: tab.id },
          onclick: () => {
            active = tab.id;
            tabs.querySelectorAll(".tab").forEach((el) => el.classList.toggle("active", el.dataset.tab === tab.id));
            renderTab();
          },
        },
        t(tab.label),
      ),
    );
  }

  function save(patch, message = t("settings.saved")) {
    return api
      .saveSettings(patch)
      .then((updated) => {
        Object.assign(store.settings, updated);
        Object.assign(settings, updated);
        store.applyTheme();
        toast(message, { type: "success" });
      })
      .catch((error) => {
        errorToast(error);
        throw error;
      });
  }

  function input(key, opts = {}) {
    return textInput({
      value: settings[key] ?? "",
      oninput: (event) => (settings[key] = event.target.value),
      ...opts,
    });
  }

  function numberField(key, opts = {}) {
    return numberInput({
      value: settings[key] ?? "",
      oninput: (event) => (settings[key] = event.target.value),
      ...opts,
    });
  }

  function renderTab() {
    host.innerHTML = "";
    if (active === "business") return renderBusiness();
    if (active === "sales") return renderSales();
    if (active === "stock") return renderStock();
    if (active === "appearance") return renderAppearance();
    if (active === "security") return renderSecurity();
    if (active === "backups") return renderBackups();
  }

  function renderBusiness() {
    const card = h(
      "div",
      { class: "card" },
      h("div", { class: "card-head" }, h("h2", { text: t("settings.businessData") })),
      h(
        "div",
        { class: "card-body" },
        h(
          "div",
          { class: "form-grid" },
          field(t("settings.commercialName"), input("business_name"), { hint: t("settings.commercialHint") }),
          field(t("setup.legalName"), input("legal_name")),
          field(t("common.nif"), input("nif")),
          field(t("common.phone"), input("phone")),
          h("div", { class: "span-2" }, field(t("common.address"), input("address"))),
          field(t("common.postalCode"), input("postal_code")),
          field(t("common.city"), input("city")),
          field(t("common.province"), input("province")),
          field(t("common.email"), input("email")),
          field(
            t("settings.vatRegime"),
            selectInput(
              [
                { value: "GENERAL", label: t("setup.vatGeneral") },
                { value: "RE", label: t("setup.vatRe") },
              ],
              { value: settings.vat_regime, onchange: (e) => (settings.vat_regime = e.target.value) },
            ),
          ),
        ),
        h(
          "button",
          {
            class: "btn btn-primary",
            type: "button",
            onclick: () => save(pick(["business_name", "legal_name", "nif", "phone", "address", "postal_code", "city", "province", "email", "vat_regime"])),
          },
          t("settings.saveBusiness"),
        ),
      ),
    );
    host.appendChild(card);
  }

  function renderSales() {
    const footer = h("textarea", {
      class: "textarea",
      value: settings.ticket_footer || "",
      oninput: (event) => (settings.ticket_footer = event.target.value),
    });
    const discountPercent = numberInput({
      value: (Number(settings.cashier_discount_limit_bps || 0) / 100).toFixed(2).replace(".", ","),
      placeholder: "10",
    });
    const numbering = selectInput(
      [
        { value: "SEQUENTIAL", label: t("settings.numberingSequential") },
        { value: "YEAR", label: t("settings.numberingYear") },
        { value: "MONTH", label: t("settings.numberingMonth") },
        { value: "DATE", label: t("settings.numberingDate") },
      ],
      {
        value: settings.invoice_numbering || "SEQUENTIAL",
        onchange: (event) => {
          settings.invoice_numbering = event.target.value;
        },
      },
    );
    const ticketFont = selectInput(
      [
        { value: "mono", label: t("settings.fontMono") },
        { value: "sans", label: t("settings.fontSans") },
        { value: "arial", label: t("settings.fontArial") },
        { value: "serif", label: t("settings.fontSerif") },
        { value: "courier", label: t("settings.fontCourier") },
      ],
      {
        value: settings.ticket_font_family || "mono",
        onchange: (event) => {
          settings.ticket_font_family = event.target.value;
          updateTicketPreview();
        },
      },
    );
    const ticketSize = numberInput({
      value: String(settings.ticket_font_size || "10,5").replace(".", ","),
      placeholder: "10,5",
      oninput: (event) => {
        settings.ticket_font_size = event.target.value.replace(",", ".");
        updateTicketPreview();
      },
    });
    const ticketBold = h("input", {
      type: "checkbox",
      checked: settings.ticket_bold === "1",
      onchange: (event) => {
        settings.ticket_bold = event.target.checked ? "1" : "0";
        updateTicketPreview();
      },
    });
    const ticketPreview = h("div", {
      class: "ticket-font-preview",
      text: t("settings.ticketPreviewText"),
    });

    function updateTicketPreview() {
      const family = TICKET_FONTS[settings.ticket_font_family] || TICKET_FONTS.mono;
      const parsed = Number.parseFloat(String(settings.ticket_font_size || "10.5").replace(",", "."));
      const size = Number.isFinite(parsed) ? Math.min(18, Math.max(7, parsed)) : 10.5;
      ticketPreview.style.fontFamily = family;
      ticketPreview.style.fontSize = `${size}pt`;
      ticketPreview.style.fontWeight = settings.ticket_bold === "1" ? "700" : "400";
    }
    updateTicketPreview();
    const card = h(
      "div",
      { class: "card" },
      h("div", { class: "card-head" }, h("h2", { text: t("settings.tabSales") })),
      h(
        "div",
        { class: "card-body" },
        h(
          "div",
          { class: "form-grid" },
          h("div", { class: "span-2" }, field(t("settings.ticketFooter"), footer)),
          field(t("settings.ticketCopies"), numberField("ticket_copies")),
          field(t("settings.invoiceNumbering"), numbering, {
            hint: t("settings.invoiceNumberingHint"),
          }),
          field(t("settings.printer"), input("printer_name"), { hint: t("settings.printerHint") }),
          field(t("settings.eanPrefix"), input("ean_prefix"), { hint: t("settings.eanHint") }),
          field(t("settings.discountLimit") + " (%)", discountPercent, {
            hint: t("settings.discountHint"),
          }),
        ),
        h("div", { class: "divider" }),
        h("h3", {
          text: t("settings.ticketTypography"),
          style: { fontSize: "14px", marginBottom: "8px" },
        }),
        h(
          "div",
          { class: "form-grid" },
          field(t("settings.ticketFont"), ticketFont),
          field(t("settings.ticketFontSize"), ticketSize, {
            hint: t("settings.ticketFontSizeHint"),
          }),
          field(
            t("settings.ticketBold"),
            h("label", { class: "check" }, ticketBold, t("settings.ticketBoldOn")),
          ),
          h("div", { class: "span-2" }, field(t("settings.ticketPreview"), ticketPreview)),
        ),
        h(
          "button",
          {
            class: "btn btn-primary",
            type: "button",
            onclick: async () => {
              const patch = pick([
                "ticket_footer",
                "ticket_copies",
                "printer_name",
                "ean_prefix",
                "invoice_numbering",
                "ticket_font_family",
                "ticket_font_size",
                "ticket_bold",
              ]);
              const percent = Number(String(discountPercent.value).replace(",", "."));
              patch.cashier_discount_limit_bps = String(
                Math.round((Number.isFinite(percent) ? percent : 0) * 100),
              );
              await save(patch);
            },
          },
          t("common.save"),
        ),
        h("div", { class: "divider" }),
        h("h3", { text: t("settings.paymentMethods"), style: { fontSize: "14px", marginBottom: "8px" } }),
        h(
          "div",
          { class: "chips" },
          paymentMethods.map((method) =>
            h(
              "button",
              {
                class: `chip ${method.active ? "active" : ""}`,
                type: "button",
                onclick: async () => {
                  try {
                    await api.setPaymentMethodActive(method.code, !method.active);
                    method.active = !method.active;
                    renderTab();
                  } catch (error) {
                    errorToast(error);
                  }
                },
              },
              t(`payment.${method.code}`),
              method.active ? icon("check", 13) : null,
            ),
          ),
        ),
      ),
    );
    host.appendChild(card);
  }

  function renderStock() {
    const card = h(
      "div",
      { class: "card" },
      h("div", { class: "card-head" }, h("h2", { text: t("settings.tabStock") })),
      h(
        "div",
        { class: "card-body" },
        h(
          "div",
          { class: "form-grid" },
          field(
            t("settings.allowNegative"),
            selectInput(
              [
                { value: "warn", label: t("settings.negativeWarn") },
                { value: "block", label: t("settings.negativeBlock") },
              ],
              { value: settings.allow_negative_stock, onchange: (e) => (settings.allow_negative_stock = e.target.value) },
            ),
          ),
          field(t("settings.expiryDays"), numberField("expiry_alert_days")),
        ),
        h(
          "button",
          {
            class: "btn btn-primary",
            type: "button",
            onclick: () => save(pick(["allow_negative_stock", "expiry_alert_days"])),
          },
          t("common.save"),
        ),
        h("div", { class: "divider" }),
        h("h3", { text: t("settings.taxRates"), style: { fontSize: "14px", marginBottom: "8px" } }),
        h("div", { class: "table-wrap" }, vatTable(vatRates)),
        h(
          "button",
          { class: "btn btn-sm", type: "button", style: { marginTop: "10px" }, onclick: () => openVatEditor(null) },
          icon("plus", 14),
          t("settings.taxRates"),
        ),
        h("div", { class: "field-hint", style: { marginTop: "8px" }, text: t("settings.taxRatesHint") }),
      ),
    );
    host.appendChild(card);
  }

  function vatTable(rates) {
    const table = h("table", { class: "table compact" });
    table.appendChild(h("thead", {}, h("tr", {}, h("th", { text: t("common.vat") }), h("th", { class: "num", text: t("settings.reRates") }), h("th", { text: t("common.status") }), h("th", {}))));
    const tbody = h("tbody");
    for (const rate of rates) {
      tbody.appendChild(
        h(
          "tr",
          {},
          h("td", { text: `${rate.label} (${fmtPercent(rate.bps)})` }),
          h("td", { class: "num", text: fmtPercent(rate.reBps) }),
          h("td", { text: rate.active ? t("common.active") : t("common.inactive") }),
          h(
            "td",
            { class: "actions" },
            h(
              "button",
              { class: "btn btn-sm", type: "button", onclick: () => openVatEditor(rate) },
              t("common.edit"),
            ),
          ),
        ),
      );
    }
    table.appendChild(tbody);
    return table;
  }

  function openVatEditor(rate) {
    const bpsInput = numberInput({
      value: rate ? String(rate.bps / 100) : "",
      placeholder: "10",
      disabled: Boolean(rate),
    });
    const labelInput = textInput({ value: rate?.label || "" });
    const reInput = numberInput({ value: rate ? String(rate.reBps / 100) : "0", placeholder: "1,4" });
    const active = h("input", { type: "checkbox", checked: rate?.active ?? true });

    const modal = openModal({
      title: t("settings.taxRates"),
      width: "narrow",
      body: [
        field(t("common.vat") + " (%)", bpsInput, { required: !rate, hint: rate ? "%" : "%" }),
        field(t("common.name"), labelInput, { required: true }),
        field(t("settings.reRates") + " (%)", reInput),
        h("label", { class: "check" }, active, t("common.active")),
      ],
      footer: [
        h("button", { class: "btn", type: "button", text: t("common.cancel"), onclick: () => modal.close() }),
        h("button", {
          class: "btn btn-primary",
          type: "button",
          text: t("common.save"),
          onclick: async () => {
            const percent = Number(String(bpsInput.value).replace(",", "."));
            const rePercent = Number(String(reInput.value).replace(",", "."));
            if (!Number.isFinite(percent) || percent < 0 || percent > 100 || !labelInput.value.trim()) {
              toast(t("common.invalidNumber"), { type: "error" });
              return;
            }
            const bps = Math.round(percent * 100);
            const reBps = Math.round((Number.isFinite(rePercent) ? rePercent : 0) * 100);
            try {
              if (rate) {
                await api.saveVatRate(bps, labelInput.value.trim(), reBps, active.checked);
              } else {
                await api.addVatRate(bps, labelInput.value.trim(), reBps);
                await api.saveVatRate(bps, labelInput.value.trim(), reBps, active.checked);
              }
              modal.close();
              const updated = await api.vatRates();
              vatRates.splice(0, vatRates.length, ...updated);
              toast(t("common.saved"), { type: "success" });
              renderTab();
            } catch (error) {
              errorToast(error);
            }
          },
        }),
      ],
    });
  }

  function renderAppearance() {
    const themeCard = (value, label, color) =>
      h(
        "button",
        {
          class: "quick-action",
          type: "button",
          style: { alignItems: "center", borderColor: settings.theme === value ? color : "var(--border)" },
          onclick: async () => {
            settings.theme = value;
            document.documentElement.dataset.theme = value;
            await save({ theme: value });
            renderTab();
          },
        },
        h("span", { style: { width: "100%", height: "46px", borderRadius: "8px", background: color, display: "block" } }),
        h("span", { text: label, style: { width: "100%", textAlign: "center" } }),
        settings.theme === value ? icon("check", 18) : null,
      );

    const card = h(
      "div",
      { class: "card" },
      h("div", { class: "card-head" }, h("h2", { text: t("settings.tabAppearance") })),
      h(
        "div",
        { class: "card-body" },
        h("h3", { text: t("settings.theme"), style: { fontSize: "14px", marginBottom: "10px" } }),
        h(
          "div",
          { class: "grid cols-3", style: { maxWidth: "620px" } },
          themeCard("green", t("setup.themeGreen"), "#2E7D32"),
          themeCard("blue", t("setup.themeBlue"), "#1565C0"),
          themeCard("red", t("setup.themeRed"), "#C62828"),
        ),
        h("div", { class: "divider" }),
        field(
          t("settings.fontScale"),
          selectInput(
            [
              { value: "normal", label: t("settings.fontNormal") },
              { value: "large", label: t("settings.fontLarge") },
            ],
            {
              value: settings.font_scale,
              onchange: async (event) => {
                settings.font_scale = event.target.value;
                await save({ font_scale: event.target.value });
                renderTab();
              },
            },
          ),
        ),
      ),
    );
    host.appendChild(card);
  }

  function renderSecurity() {
    const current = textInput({ type: "password", autocomplete: "current-password" });
    const next = textInput({ type: "password", autocomplete: "new-password" });
    const repeat = textInput({ type: "password", autocomplete: "new-password" });
    const kind = selectInput([
      { value: "PASSWORD", label: t("setup.password") },
      { value: "PIN", label: t("setup.pin") },
    ]);

    const card = h(
      "div",
      { class: "card" },
      h("div", { class: "card-head" }, h("h2", { text: t("settings.changeSecret") })),
      h(
        "div",
        { class: "card-body" },
        h(
          "div",
          { class: "form-grid", style: { maxWidth: "640px" } },
          field(t("settings.currentSecret"), current),
          field(t("settings.secretKind"), kind),
          field(t("settings.newSecret"), next),
          field(t("settings.confirmSecret"), repeat),
        ),
        h(
          "button",
          {
            class: "btn btn-primary",
            type: "button",
            onclick: async () => {
              if (next.value !== repeat.value) {
                toast(t("settings.secretMismatch"), { type: "error" });
                return;
              }
              try {
                await api.changeSecret(current.value, next.value, kind.value);
                current.value = "";
                next.value = "";
                repeat.value = "";
                toast(t("settings.secretChanged"), { type: "success" });
              } catch (error) {
                errorToast(error);
              }
            },
          },
          t("common.save"),
        ),
        h("div", { class: "divider" }),
        h(
          "div",
          { class: "form-grid", style: { maxWidth: "640px" } },
          field(t("settings.inactivity"), numberField("inactivity_minutes"), { hint: t("settings.inactivityHint") }),
        ),
        h(
          "button",
          { class: "btn", type: "button", onclick: () => save(pick(["inactivity_minutes"])) },
          t("common.save"),
        ),
        h("div", { class: "divider" }),
        h(
          "div",
          { class: "row wrap" },
          h("button", { class: "btn", type: "button", onclick: () => navigate("users") }, icon("shield", 15), t("settings.usersLink")),
          h("button", { class: "btn", type: "button", onclick: () => navigate("audit") }, icon("clipboard", 15), t("settings.auditLink")),
        ),
      ),
    );
    host.appendChild(card);
  }

  function renderBackups() {
    const card = h(
      "div",
      { class: "card" },
      h("div", { class: "card-head" }, h("h2", { text: t("settings.backupAuto") })),
      h(
        "div",
        { class: "card-body" },
        h(
          "div",
          { class: "stack" },
          h(
            "label",
            { class: "check" },
            h("input", {
              type: "checkbox",
              checked: settings.auto_backup_on_close === "1",
              onchange: (event) => (settings.auto_backup_on_close = event.target.checked ? "1" : "0"),
            }),
            t("settings.backupOnClose"),
          ),
          h(
            "label",
            { class: "check" },
            h("input", {
              type: "checkbox",
              checked: settings.auto_backup_on_exit === "1",
              onchange: (event) => (settings.auto_backup_on_exit = event.target.checked ? "1" : "0"),
            }),
            t("settings.backupOnExit"),
          ),
          field(t("settings.backupKeep"), numberField("backups_to_keep"), { className: "" }),
        ),
        h(
          "div",
          { class: "row", style: { marginTop: "12px" } },
          h(
            "button",
            {
              class: "btn btn-primary",
              type: "button",
              onclick: () => save(pick(["auto_backup_on_close", "auto_backup_on_exit", "backups_to_keep"])),
            },
            t("common.save"),
          ),
          h("button", { class: "btn", type: "button", onclick: () => navigate("backup") }, icon("database", 15), t("settings.backupsLink")),
        ),
      ),
    );
    host.appendChild(card);

    const updateCard = h(
      "div",
      { class: "card" },
      h("div", { class: "card-head" }, h("h2", { text: t("updates.manualTitle") })),
      h(
        "div",
        { class: "card-body stack" },
        h("p", { class: "muted", text: `${t("updates.current")}: v${store.info?.version || "1.1.0"}` }),
        h("p", { class: "muted", text: t("updates.manualHint") }),
        h(
          "div",
          {},
          h(
            "button",
            {
              class: "btn btn-primary",
              type: "button",
              onclick: () => checkForUpdates({ silent: false }),
            },
            icon("download", 15),
            t("updates.check"),
          ),
        ),
      ),
    );
    host.appendChild(updateCard);

    const danger = h(
      "div",
      { class: "card" },
      h("div", { class: "card-head" }, h("h2", { text: t("settings.resetTitle") })),
      h(
        "div",
        { class: "card-body stack" },
        notice("danger", t("settings.resetWarning"), "alert"),
        h(
          "button",
          {
            class: "btn btn-danger",
            type: "button",
            onclick: () => openReset(),
          },
          icon("trash", 15),
          t("settings.resetButton"),
        ),
      ),
    );
    host.appendChild(danger);

    function openReset() {
      const confirmation = textInput({ placeholder: "REINICIAR", autocomplete: "off" });
      const modal = openModal({
        title: t("settings.resetConfirmTitle"),
        width: "narrow",
        body: [
          notice("danger", t("settings.resetWarning"), "alert"),
          h("p", { class: "muted", text: t("settings.resetKeep") }),
          field(t("settings.resetType"), confirmation, { hint: t("settings.resetTypeHint") }),
        ],
        footer: [
          h("button", { class: "btn", type: "button", text: t("common.cancel"), onclick: () => modal.close() }),
          h(
            "button",
            {
              class: "btn btn-danger",
              type: "button",
              onclick: async (event) => {
                if (confirmation.value.trim().toUpperCase() !== "REINICIAR") {
                  toast(t("settings.resetTypeHint"), { type: "error" });
                  return;
                }
                const button = event.currentTarget;
                button.disabled = true;
                try {
                  await api.resetAllData();
                  modal.close();
                  toast(t("settings.resetDone"), { type: "success" });
                  await store.load();
                  location.hash = "#/dashboard";
                  location.reload();
                } catch (error) {
                  errorToast(error);
                  button.disabled = false;
                }
              },
            },
            t("settings.resetButton"),
          ),
        ],
      });
      requestAnimationFrame(() => confirmation.focus());
    }
  }

  function pick(keys) {
    const patch = {};
    for (const key of keys) {
      patch[key] = String(settings[key] ?? "");
    }
    return patch;
  }

  renderTab();
  return () => {};
}
