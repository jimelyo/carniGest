import { api } from "../api.js";
import { t } from "../i18n.js";
import { icon, brandMark } from "../icons.js";
import { errorToast, field, h, notice, textInput } from "../ui.js";

export function render(root, { onSuccess, message } = {}) {
  root.innerHTML = "";
  const errorBox = h("div", { role: "alert", "aria-live": "assertive" });
  const secretInput = textInput({
    type: "password",
    autocomplete: "current-password",
    placeholder: t("login.secretPlaceholder"),
    required: true,
  });
  const userInput = textInput({
    autocomplete: "username",
    placeholder: t("login.usernamePlaceholder"),
    required: true,
  });

  const submit = h(
    "button",
    { class: "btn btn-primary btn-lg btn-block", type: "submit" },
    t("login.submit"),
  );

  const form = h(
    "form",
    { novalidate: true },
    field(t("login.username"), userInput, { required: true }),
    field(t("login.secret"), secretInput, { required: true }),
    message ? notice("warn", message) : null,
    errorBox,
    h("div", { style: { marginTop: "18px" } }, submit),
  );

  const pinForm = h("form", { novalidate: true, hidden: true });
  const pinInput = textInput({
    inputmode: "numeric",
    autocomplete: "off",
    maxlength: "8",
    placeholder: t("login.pin"),
    "aria-label": t("login.pin"),
    style: { letterSpacing: "0.5em", fontSize: "22px", textAlign: "center" },
  });
  const pinSubmit = h(
    "button",
    { class: "btn btn-primary btn-lg btn-block", type: "submit" },
    t("login.submit"),
  );
  pinForm.append(
    h("p", { class: "muted", text: t("login.quickSwitchHint"), style: { marginBottom: "12px" } }),
    field(t("login.pin"), pinInput, { required: true }),
    h("div", { style: { marginTop: "14px" } }, pinSubmit),
  );

  const toggle = h(
    "button",
    {
      class: "btn btn-ghost btn-block",
      type: "button",
      style: { marginTop: "10px" },
    },
    t("login.quickSwitch"),
  );
  const toggleBack = h(
    "button",
    { class: "btn btn-ghost btn-block", type: "button", style: { marginTop: "10px" }, hidden: true },
    t("login.title"),
  );

  const main = h(
    "div",
    { class: "auth-main" },
    h("h2", { text: t("login.title") }),
    h("p", { class: "sub", text: t("login.subtitle") }),
    form,
    pinForm,
    toggle,
    toggleBack,
  );

  const aside = h(
    "div",
    { class: "auth-aside" },
    h("div", { class: "row", style: { gap: "12px" } }, brandMark(40), h("strong", { text: t("app.name") })),
    h("h1", { text: t("app.tagline") }),
    h("p", { text: t("app.subtitle") }),
    h(
      "ul",
      { class: "auth-points" },
      h("li", {}, icon("wifiOff", 16), t("app.offline")),
      h("li", {}, icon("shield", 16), t("app.local")),
      h("li", {}, icon("scale", 16), t("pos.weightTitle")),
      h("li", {}, icon("search", 16), t("trace.title")),
    ),
  );

  root.appendChild(h("div", { class: "auth-shell", role: "main" }, aside, main));

  form.addEventListener("submit", async (event) => {
    event.preventDefault();
    errorBox.innerHTML = "";
    submit.disabled = true;
    submit.textContent = t("common.working");
    try {
      const session = await api.login(userInput.value.trim(), secretInput.value);
      await onSuccess(session);
    } catch (error) {
      errorBox.appendChild(notice("danger", error.message));
      secretInput.value = "";
      secretInput.focus();
    } finally {
      submit.disabled = false;
      submit.textContent = t("login.submit");
    }
  });

  pinForm.addEventListener("submit", async (event) => {
    event.preventDefault();
    errorBox.innerHTML = "";
    pinSubmit.disabled = true;
    try {
      const session = await api.switchByPin(pinInput.value.trim());
      await onSuccess(session);
    } catch (error) {
      errorBox.appendChild(notice("danger", error.message));
      pinInput.value = "";
    } finally {
      pinSubmit.disabled = false;
    }
  });

  toggle.addEventListener("click", () => {
    form.hidden = true;
    toggle.hidden = true;
    pinForm.hidden = false;
    toggleBack.hidden = false;
    pinInput.focus();
  });
  toggleBack.addEventListener("click", () => {
    form.hidden = false;
    toggle.hidden = false;
    pinForm.hidden = true;
    toggleBack.hidden = true;
    userInput.focus();
  });

  requestAnimationFrame(() => (userInput.value ? secretInput : userInput).focus());
}
