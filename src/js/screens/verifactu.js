import { api } from "../api.js";
import { t } from "../i18n.js";
import { fmtDateTime, fmtMoney } from "../format.js";
import { icon } from "../icons.js";
import { store } from "../store.js";
import {
  badge,
  checkbox,
  dataTable,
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

const STATUS_TONE = {
  PENDIENTE: "gray",
  ACEPTADO: "green",
  ACEPTADO_CON_ERRORES: "amber",
  RECHAZADO: "red",
  ERROR: "red",
};

const STATUS_KEY = {
  PENDIENTE: "verifactu.statusPending",
  ACEPTADO: "verifactu.statusAccepted",
  ACEPTADO_CON_ERRORES: "verifactu.statusAcceptedErrors",
  RECHAZADO: "verifactu.statusRejected",
  ERROR: "verifactu.statusError",
};

export async function render(root) {
  root.innerHTML = "";
  root.appendChild(loadingBlock());
  let status;
  let cfg;
  let records;
  try {
    [status, cfg, records] = await Promise.all([
      api.verifactuStatus(),
      api.verifactuSettings(),
      api.verifactuRecords(300),
    ]);
  } catch (error) {
    root.innerHTML = "";
    errorToast(error);
    return;
  }
  root.innerHTML = "";

  const page = h("div", { class: "page" });
  page.appendChild(
    pageHeader(t("verifactu.title"), t("verifactu.subtitle"), [
      h(
        "button",
        { class: "btn", type: "button", onclick: () => exportXml() },
        icon("download", 15),
        t("verifactu.exportXml"),
      ),
      h(
        "button",
        { class: "btn btn-primary", type: "button", onclick: () => openSend() },
        icon("upload", 15),
        t("verifactu.send"),
      ),
    ]),
  );
  root.appendChild(page);

  if (!status.enabled) {
    page.appendChild(notice("warning", t("verifactu.noticeDisabled"), "alert"));
  } else if (!status.declarationAt) {
    page.appendChild(notice("warning", t("verifactu.noticeNoDeclaration"), "alert"));
  } else if (!cfg.certPath) {
    page.appendChild(notice("info", t("verifactu.noticeNoCert"), "info"));
  } else if (status.environment === "test") {
    page.appendChild(notice("info", t("verifactu.noticeTest"), "info"));
  }

  page.appendChild(
    h(
      "div",
      { class: "grid cols-4" },
      metric(t("verifactu.metricTotal"), String(status.total), t("verifactu.metricTotalHint"), "blue"),
      metric(t("verifactu.metricPending"), String(status.pending), t("verifactu.metricPendingHint"), "amber"),
      metric(t("verifactu.metricAccepted"), String(status.accepted), t("verifactu.metricAcceptedHint"), "green"),
      metric(t("verifactu.metricRejected"), String(status.rejected), t("verifactu.metricRejectedHint"), "red"),
    ),
  );

  // ------------------------------------------------------------------ ajustes
  const enabled = checkbox(t("verifactu.enabled"), cfg.enabled);
  enabled.input.disabled = status.total > 0;
  const environment = selectInput(
    [
      { value: "test", label: t("verifactu.envTest") },
      { value: "production", label: t("verifactu.envProduction") },
    ],
    { value: cfg.environment },
  );
  environment.disabled = status.total > 0;
  const nif = textInput({
    value: cfg.nif || store.settings?.nif || "",
    placeholder: storedNif(),
    maxlength: "9",
  });
  nif.disabled = status.total > 0;
  const certPath = textInput({ value: cfg.certPath || "", readonly: true });
  const certType = selectInput(
    [
      { value: "personal", label: t("verifactu.certPersonal") },
      { value: "entity", label: t("verifactu.certEntity") },
    ],
    { value: cfg.certType },
  );
  const softwareNif = textInput({ value: cfg.softwareNif || "", maxlength: "9" });
  const softwareName = textInput({ value: cfg.softwareName || "CarniGest", maxlength: "30" });
  const softwareId = textInput({ value: cfg.softwareId || "CG", maxlength: "2" });
  const softwareVersion = textInput({ value: cfg.softwareVersion || "1.0.0", maxlength: "50" });
  const accept = checkbox(t("verifactu.declarationAccept"), !!status.declarationAt);
  accept.input.disabled = !!status.declarationAt;

  const pickCert = h(
    "button",
    {
      class: "btn btn-sm",
      type: "button",
      onclick: async () => {
        try {
          const path = await api.pickOpen([["Certificados", ["p12", "pfx"]]]);
          if (path) certPath.value = path;
        } catch (error) {
          errorToast(error);
        }
      },
    },
    icon("search", 14),
    t("verifactu.pickCert"),
  );

  const saveButton = h(
    "button",
    {
      class: "btn btn-primary",
      type: "button",
      onclick: async () => {
        saveButton.disabled = true;
        try {
          await api.saveVerifactuSettings({
            enabled: enabled.input.checked,
            environment: environment.value,
            nif: nif.value.trim(),
            certPath: certPath.value.trim(),
            certType: certType.value,
            softwareNif: softwareNif.value.trim(),
            softwareName: softwareName.value.trim(),
            softwareId: softwareId.value.trim(),
            softwareVersion: softwareVersion.value.trim(),
            acceptDeclaration: accept.input.checked,
          });
          toast(t("verifactu.saved"), { type: "success" });
          await render(root);
        } catch (error) {
          errorToast(error);
        } finally {
          saveButton.disabled = false;
        }
      },
    },
    t("common.save"),
  );

  page.appendChild(
    h(
      "section",
      { class: "card" },
      h("div", { class: "card-head" }, h("h2", { text: t("verifactu.configTitle") })),
      h(
        "div",
        { class: "card-body stack" },
        h(
          "div",
          { class: "form-grid" },
          field(t("verifactu.environment"), environment),
          field(t("verifactu.nif"), nif, { hint: t("verifactu.nifHint") }),
          field(t("verifactu.certPath"), h("div", { class: "row", style: { gap: "8px" } }, certPath, pickCert)),
          field(t("verifactu.certType"), certType),
          field(t("verifactu.softwareNif"), softwareNif),
          field(t("verifactu.softwareName"), softwareName),
          field(t("verifactu.softwareId"), softwareId, { hint: t("verifactu.softwareIdHint") }),
          field(t("verifactu.softwareVersion"), softwareVersion),
        ),
        h(
          "div",
          { class: "row", style: { justifyContent: "space-between", flexWrap: "wrap", gap: "12px" } },
          h(
            "div",
            { class: "stack", style: { gap: "6px" } },
            enabled.label,
            accept.label,
            h(
              "button",
              {
                class: "link-btn",
                type: "button",
                text: t("verifactu.declarationLink"),
                onclick: () => showDeclaration(),
              },
            ),
          ),
          h(
            "div",
            { class: "row", style: { gap: "8px" } },
            h(
              "button",
              { class: "btn", type: "button", onclick: () => verifyChain() },
              icon("shield", 15),
              t("verifactu.verifyChain"),
            ),
            saveButton,
          ),
        ),
        status.declarationAt
          ? h("div", {
              class: "field-hint",
              text: `${t("verifactu.declarationAccepted")} ${fmtDateTime(status.declarationAt)}`,
            })
          : null,
      ),
    ),
  );

  // ------------------------------------------------------------------ registros
  const columns = [
    { key: "numSerie", label: t("verifactu.recordNumber"), render: (r) => h("span", { class: "mono", text: r.numSerie }) },
    { key: "fechaExpedicion", label: t("verifactu.recordDate") },
    { key: "tipoFactura", label: t("verifactu.recordType") },
    { key: "importeTotalCents", label: t("verifactu.recordTotal"), align: "right", render: (r) => fmtMoney(r.importeTotalCents) },
    {
      key: "status",
      label: t("verifactu.recordStatus"),
      render: (r) => badge(t(STATUS_KEY[r.status] || "verifactu.statusPending"), STATUS_TONE[r.status] || "gray"),
    },
    {
      key: "huella",
      label: t("verifactu.recordHash"),
      render: (r) => h("span", { class: "mono", title: r.huella, text: `${r.huella.slice(0, 12)}…` }),
    },
    {
      key: "actions",
      label: "",
      sortable: false,
      align: "right",
      render: (r) =>
        h(
          "div",
          { class: "row", style: { gap: "6px", justifyContent: "flex-end" } },
          h(
            "button",
            { class: "btn btn-sm", type: "button", title: t("verifactu.qr"), onclick: () => showQr(r) },
            icon("printer", 14),
            "QR",
          ),
          h(
            "button",
            { class: "btn btn-sm", type: "button", title: t("verifactu.xml"), onclick: () => showXml(r) },
            "XML",
          ),
        ),
    },
  ];

  page.appendChild(
    h(
      "section",
      { class: "card" },
      h(
        "div",
        { class: "card-head" },
        h("h2", { text: t("verifactu.recordsTitle") }),
        h("span", { class: "muted", text: t("verifactu.recordsHint") }),
      ),
      h(
        "div",
        { class: "card-body" },
        dataTable({
          columns,
          rows: records,
          empty: h("div", { class: "muted", text: t("verifactu.noRecords") }),
        }),
      ),
    ),
  );

  // ------------------------------------------------------------------ acciones
  async function showQr(record) {
    try {
      const svg = await api.verifactuQr(record.saleId);
      const host = h("div", { class: "qr-box" });
      host.innerHTML = svg;
      const modal = openModal({
        title: `${t("verifactu.qr")} · ${record.numSerie}`,
        width: "narrow",
        body: [
          h("div", { class: "stack", style: { alignItems: "center" } }, host),
          h("p", { class: "muted", text: t("verifactu.qrHint") }),
          h("code", { class: "code-inline", text: record.qrUrl }),
        ],
        footer: [
          h("button", { class: "btn btn-primary", type: "button", text: t("common.close"), onclick: () => modal.close() }),
        ],
      });
    } catch (error) {
      errorToast(error);
    }
  }

  async function showXml(record) {
    try {
      const xml = await api.verifactuXml(record.saleId);
      const modal = openModal({
        title: `XML · ${record.numSerie}`,
        width: "wide",
        body: [h("pre", { class: "code-block", text: xml })],
        footer: [
          h("button", {
            class: "btn",
            type: "button",
            text: t("common.copy"),
            onclick: async () => {
              try {
                await navigator.clipboard.writeText(xml);
                toast(t("common.copied"), { type: "success" });
              } catch {
                toast(t("common.copyFailed"), { type: "error" });
              }
            },
          }),
          h("button", { class: "btn btn-primary", type: "button", text: t("common.close"), onclick: () => modal.close() }),
        ],
      });
    } catch (error) {
      errorToast(error);
    }
  }

  function openSend() {
    const password = textInput({ type: "password", autocomplete: "off", placeholder: t("verifactu.certPassword") });
    const modal = openModal({
      title: t("verifactu.sendTitle"),
      width: "narrow",
      body: [
        notice("info", t("verifactu.sendHint"), "info"),
        status.pending > 0
          ? h("p", { text: t("verifactu.pendingCount", { n: status.pending }) })
          : notice("success", t("verifactu.noPending"), "check"),
        field(t("verifactu.certPassword"), password),
      ],
      footer: [
        h("button", { class: "btn", type: "button", text: t("common.cancel"), onclick: () => modal.close() }),
        h(
          "button",
          {
            class: "btn btn-primary",
            type: "button",
            disabled: status.pending === 0,
            onclick: async (event) => {
              const button = event.currentTarget;
              button.disabled = true;
              button.textContent = t("verifactu.sending");
              try {
                const result = await api.verifactuSend(password.value || null);
                modal.close();
                showSendResult(result);
                setTimeout(() => render(root), 400);
              } catch (error) {
                errorToast(error);
                button.disabled = false;
                button.textContent = t("verifactu.sendNow");
              }
            },
          },
          t("verifactu.sendNow"),
        ),
      ],
    });
    requestAnimationFrame(() => password.focus());
  }

  function showSendResult(result) {
    const lines = result.lines || [];
    const modal = openModal({
      title: t("verifactu.sendResultTitle"),
      width: "wide",
      body: [
        notice(result.rejected > 0 ? "warning" : "success", result.message, result.rejected > 0 ? "alert" : "check"),
        result.csv ? h("p", { text: `${t("verifactu.csv")}: ${result.csv}` }) : null,
        lines.length
          ? dataTable({
              columns: [
                { key: "numSerie", label: t("verifactu.recordNumber") },
                { key: "status", label: t("verifactu.recordStatus") },
                { key: "code", label: t("verifactu.code"), render: (r) => r.code || "—" },
                { key: "message", label: t("verifactu.message"), render: (r) => r.message || "—" },
              ],
              rows: lines,
              pageSize: 20,
            })
          : null,
      ],
      footer: [
        h("button", { class: "btn btn-primary", type: "button", text: t("common.close"), onclick: () => modal.close() }),
      ],
    });
  }

  async function exportXml() {
    try {
      const path = await api.pickSave("carnigest-verifactu.xml", [["XML", ["xml"]]]);
      if (!path) return;
      const count = await api.verifactuExportXml(path);
      toast(t("verifactu.exported", { n: count }), { type: "success" });
    } catch (error) {
      errorToast(error);
    }
  }

  async function verifyChain() {
    try {
      const check = await api.verifactuVerifyChain();
      const modal = openModal({
        title: t("verifactu.verifyTitle"),
        width: "narrow",
        body: [notice(check.ok ? "success" : "danger", check.message, check.ok ? "check" : "alert")],
        footer: [
          h("button", { class: "btn btn-primary", type: "button", text: t("common.close"), onclick: () => modal.close() }),
        ],
      });
    } catch (error) {
      errorToast(error);
    }
  }

  function showDeclaration() {
    const paragraphs = t("verifactu.declarationText").split("\n").filter(Boolean);
    const modal = openModal({
      title: t("verifactu.declarationTitle"),
      width: "wide",
      body: [h("div", { class: "stack" }, ...paragraphs.map((text) => h("p", { text })))],
      footer: [
        h("button", { class: "btn btn-primary", type: "button", text: t("common.close"), onclick: () => modal.close() }),
      ],
    });
  }
}

function storedNif() {
  return store.settings?.nif || "B12345674";
}

function metric(label, value, hint, tone) {
  const toneClass = tone === "red" ? "danger" : tone === "amber" ? "" : "accent";
  return h(
    "div",
    { class: `card metric metric-link ${toneClass}` },
    h("span", { class: "metric-label", text: label }),
    h("span", { class: "metric-value", text: value }),
    h("span", { class: "metric-foot", text: hint }),
  );
}

