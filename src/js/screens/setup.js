import { api } from "../api.js";
import { t } from "../i18n.js";
import { icon, brandMark } from "../icons.js";
import { errorToast, field, h, notice, selectInput, textInput } from "../ui.js";

const STEPS = ["stepBusiness", "stepVat", "stepAdmin", "stepTheme", "stepDemo"];

export function render(root, { onDone } = {}) {
  root.innerHTML = "";

  const data = {
    businessName: "",
    legalName: "",
    nif: "",
    address: "",
    postalCode: "",
    city: "",
    province: "",
    phone: "",
    email: "",
    vatRegime: "GENERAL",
    adminUsername: "",
    adminFullName: "",
    adminSecret: "",
    adminSecretKind: "PASSWORD",
    theme: "green",
    demoData: false,
  };

  let step = 0;
  let busy = false;

  const dots = h("div", { class: "steps", role: "progressbar", "aria-valuemin": "1", "aria-valuemax": String(STEPS.length) });
  const stepLabel = h("div", { class: "step-label" });
  const body = h("div");
  const footer = h("div", { class: "row", style: { marginTop: "22px" } });
  const errorBox = h("div", { role: "alert", "aria-live": "assertive" });

  const backBtn = h("button", { class: "btn", type: "button" }, t("common.back"));
  const nextBtn = h("button", { class: "btn btn-primary", type: "button" });
  footer.append(nextBtn, h("div", { class: "spacer" }), backBtn);

  const card = h(
    "div",
    { class: "card", style: { width: "min(920px, 100%)" } },
    h(
      "div",
      { class: "card-body", style: { padding: "28px 30px" } },
      h(
        "div",
        { class: "row", style: { marginBottom: "18px", gap: "12px" } },
        brandMark(38),
        h(
          "div",
          {},
          h("h2", { text: t("setup.title"), style: { fontSize: "20px" } }),
          h("div", { class: "muted", text: t("setup.subtitle"), style: { fontSize: "13px" } }),
        ),
      ),
      dots,
      stepLabel,
      body,
      errorBox,
      footer,
    ),
  );

  root.appendChild(card);

  function updateDots() {
    dots.innerHTML = "";
    STEPS.forEach((_, index) => {
      const dot = h("div", {
        class: `step-dot ${index < step ? "done" : ""} ${index === step ? "current" : ""}`,
      });
      dots.appendChild(dot);
    });
    stepLabel.textContent = `${t(`setup.${STEPS[step]}`)} · ${t("setup.stepOf", {
      n: step + 1,
      total: STEPS.length,
    })}`;
    dots.setAttribute("aria-valuenow", String(step + 1));
  }

  function businessStep() {
    const nameInput = textInput({
      value: data.businessName,
      placeholder: "Mi Carnicería",
      oninput: (e) => (data.businessName = e.target.value),
    });
    const legalInput = textInput({
      value: data.legalName,
      oninput: (e) => (data.legalName = e.target.value),
      required: true,
    });
    const nifInput = textInput({
      value: data.nif,
      placeholder: "B12345674",
      oninput: (e) => (data.nif = e.target.value),
      required: true,
    });
    const addressInput = textInput({
      value: data.address,
      oninput: (e) => (data.address = e.target.value),
      required: true,
    });
    const cpInput = textInput({
      value: data.postalCode,
      inputmode: "numeric",
      maxlength: "5",
      oninput: (e) => (data.postalCode = e.target.value),
      required: true,
    });
    const cityInput = textInput({
      value: data.city,
      oninput: (e) => (data.city = e.target.value),
      required: true,
    });
    const provinceInput = textInput({
      value: data.province,
      oninput: (e) => (data.province = e.target.value),
    });
    const phoneInput = textInput({
      value: data.phone,
      inputmode: "tel",
      oninput: (e) => (data.phone = e.target.value),
    });
    const emailInput = textInput({
      value: data.email,
      type: "email",
      oninput: (e) => (data.email = e.target.value),
    });

    return [
      h(
        "div",
        { class: "form-grid" },
        h("div", { class: "span-2" },
          field(t("setup.businessName"), nameInput, { hint: t("setup.businessNameHint") }),
        ),
        field(t("setup.legalName"), legalInput, { required: true }),
        field(t("common.nif"), nifInput, { required: true }),
        h("div", { class: "span-2" }, field(t("common.address"), addressInput, { required: true })),
        field(t("common.postalCode"), cpInput, { required: true }),
        field(t("common.city"), cityInput, { required: true }),
        field(t("common.province"), provinceInput),
        field(t("common.phone"), phoneInput),
        field(t("common.email"), emailInput),
      ),
    ];
  }

  function vatStep() {
    const choose = (value) => {
      data.vatRegime = value;
      renderStep();
    };
    const option = (value, title, hint, badgeTone) =>
      h(
        "button",
        {
          type: "button",
          class: `quick-action ${data.vatRegime === value ? "selected" : ""}`,
          style:
            data.vatRegime === value
              ? { borderColor: "var(--primary)", background: "var(--primary-soft)" }
              : null,
          onclick: () => choose(value),
        },
        h("div", { class: "row", style: { width: "100%" } },
          h("strong", { text: title }),
          h("div", { class: "spacer" }),
          data.vatRegime === value ? icon("check", 18) : null,
        ),
        h("span", { class: "muted", text: hint, style: { fontWeight: "400" } }),
      );
    return [
      h(
        "div",
        { class: "grid cols-2", style: { marginTop: "8px" } },
        option("GENERAL", t("setup.vatGeneral"), t("setup.vatGeneralHint")),
        option("RE", t("setup.vatRe"), t("setup.vatReHint")),
      ),
      notice("info", t("reports.informational"), "info"),
    ];
  }

  function adminStep() {
    const usernameInput = textInput({
      value: data.adminUsername,
      autocomplete: "off",
      oninput: (e) => (data.adminUsername = e.target.value),
      required: true,
    });
    const fullInput = textInput({
      value: data.adminFullName,
      oninput: (e) => (data.adminFullName = e.target.value),
    });
    const kindSelect = selectInput(
      [
        { value: "PASSWORD", label: t("setup.password") },
        { value: "PIN", label: t("setup.pin") },
      ],
      {
        value: data.adminSecretKind,
        onchange: (e) => {
          data.adminSecretKind = e.target.value;
          renderStep();
        },
      },
    );
    const secretInput = textInput({
      type: "password",
      value: data.adminSecret,
      autocomplete: "new-password",
      inputmode: data.adminSecretKind === "PIN" ? "numeric" : "text",
      maxlength: data.adminSecretKind === "PIN" ? "8" : "128",
      oninput: (e) => (data.adminSecret = e.target.value),
      required: true,
    });
    return [
      h(
        "div",
        { class: "form-grid" },
        field(t("users.username"), usernameInput, { required: true, hint: "Ej.: admin" }),
        field(t("users.fullName"), fullInput),
        field(t("setup.secretKind"), kindSelect),
        field(t("login.secret"), secretInput, {
          required: true,
          hint: data.adminSecretKind === "PIN" ? t("setup.pinHint") : t("setup.passwordHint"),
        }),
      ),
      notice("info", t("setup.adminHint"), "shield"),
    ];
  }

  function themeStep() {
    const card = (value, label, color) =>
      h(
        "button",
        {
          type: "button",
          class: "quick-action",
          style: {
            alignItems: "center",
            borderColor: data.theme === value ? color : "var(--border)",
            background: data.theme === value ? "var(--surface-2)" : "var(--surface)",
          },
          onclick: () => {
            data.theme = value;
            document.documentElement.dataset.theme = value;
            renderStep();
          },
        },
        h("span", {
          style: {
            width: "100%",
            height: "46px",
            borderRadius: "8px",
            background: color,
            display: "block",
          },
        }),
        h("span", { text: label, style: { width: "100%", textAlign: "center" } }),
        data.theme === value ? icon("check", 18) : null,
      );
    return [
      h(
        "div",
        { class: "grid cols-3", style: { marginTop: "8px" } },
        card("green", t("setup.themeGreen"), "#2E7D32"),
        card("blue", t("setup.themeBlue"), "#1565C0"),
        card("red", t("setup.themeRed"), "#C62828"),
      ),
      h("p", { class: "muted", text: t("setup.themeHint"), style: { marginTop: "14px" } }),
    ];
  }

  function demoStep() {
    const option = (value, title, hint) =>
      h(
        "button",
        {
          type: "button",
          class: "quick-action",
          style:
            data.demoData === value
              ? { borderColor: "var(--primary)", background: "var(--primary-soft)" }
              : null,
          onclick: () => {
            data.demoData = value;
            renderStep();
          },
        },
        h(
          "div",
          { class: "row", style: { width: "100%" } },
          icon(value ? "check" : "close", 18),
          h("strong", { text: title }),
        ),
        h("span", { class: "muted", text: hint, style: { fontWeight: "400" } }),
      );
    return [
      h(
        "div",
        { class: "grid cols-2" },
        option(true, t("setup.demoYes"), t("setup.demoHint")),
        option(false, t("setup.demoNo"), t("setup.bannerEmptyHint")),
      ),
      h("p", { class: "muted", text: t("setup.demoHint"), style: { marginTop: "14px" } }),
    ];
  }

  const RENDERERS = [businessStep, vatStep, adminStep, themeStep, demoStep];

  function renderStep() {
    body.innerHTML = "";
    for (const node of RENDERERS[step]()) body.appendChild(node);
    updateDots();
    backBtn.hidden = step === 0;
    nextBtn.textContent = step === STEPS.length - 1 ? t("setup.finish") : t("common.next");
    nextBtn.disabled = busy;
    errorBox.innerHTML = "";
    const first = body.querySelector("input, select, button");
    first?.focus();
  }

  function validateStep() {
    errorBox.innerHTML = "";
    if (step === 0) {
      if (!data.legalName.trim() || !data.nif.trim() || !data.address.trim() || !data.city.trim()) {
        errorBox.appendChild(notice("danger", t("setup.requiredBusiness")));
        return false;
      }
      if (!/^\d{5}$/.test(data.postalCode.trim())) {
        errorBox.appendChild(notice("danger", t("errors.postal")));
        return false;
      }
    }
    if (step === 2) {
      if (data.adminUsername.trim().length < 3) {
        errorBox.appendChild(notice("danger", t("users.username") + ": mínimo 3 caracteres."));
        return false;
      }
      if (data.adminSecretKind === "PIN") {
        if (!/^\d{4,8}$/.test(data.adminSecret)) {
          errorBox.appendChild(notice("danger", t("setup.pinHint")));
          return false;
        }
      } else if (data.adminSecret.length < 6) {
        errorBox.appendChild(notice("danger", t("setup.passwordHint")));
        return false;
      }
    }
    return true;
  }

  async function finish() {
    busy = true;
    nextBtn.disabled = true;
    nextBtn.textContent = t("common.working");
    try {
      const session = await api.completeSetup(data);
      await onDone(session);
    } catch (error) {
      errorBox.innerHTML = "";
      errorBox.appendChild(notice("danger", error.message));
      nextBtn.disabled = false;
      nextBtn.textContent = t("setup.finish");
    } finally {
      busy = false;
    }
  }

  nextBtn.addEventListener("click", async () => {
    if (!validateStep()) return;
    if (step === STEPS.length - 1) {
      await finish();
      return;
    }
    step += 1;
    renderStep();
  });

  backBtn.addEventListener("click", () => {
    if (step > 0) {
      step -= 1;
      renderStep();
    }
  });

  document.documentElement.dataset.theme = "green";
  renderStep();
}
