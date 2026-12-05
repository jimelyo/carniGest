import { api } from "./api.js";
import { t } from "./i18n.js";
import { brandMark, icon } from "./icons.js";
import { store } from "./store.js";
import { renderNav, renderRoute, navigate } from "./router.js";
import { initClock } from "./clock.js";
import { toast, errorToast, openModal, field, h, textInput } from "./ui.js";
import * as login from "./screens/login.js";
import * as setup from "./screens/setup.js";
import { checkForUpdates } from "./updater.js";

const screen = document.getElementById("screen");

function setText(id, value) {
  const el = document.getElementById(id);
  if (el) el.textContent = value;
}

function applyStaticTexts() {
  setText("brand-name", t("app.name"));
  setText("brand-tagline", t("app.tagline"));
  setText("app-offline", t("app.offline"));
  const mark = document.getElementById("brand-mark");
  if (mark && !mark.firstChild) mark.appendChild(brandMark(24));
  const logout = document.getElementById("btn-logout");
  if (logout) {
    logout.title = t("header.logout");
    logout.setAttribute("aria-label", t("header.logout"));
    logout.appendChild(icon("logout", 18));
  }
}

function showAuthMode(on) {
  document.body.classList.toggle("auth-mode", on);
}

async function boot() {
  applyStaticTexts();
  initClock();
  const logout = document.getElementById("btn-logout");
  logout?.addEventListener("click", doLogout);
  const switchBtn = document.getElementById("btn-switch");
  if (switchBtn) {
    switchBtn.title = t("header.quickSwitch");
    switchBtn.setAttribute("aria-label", t("header.quickSwitch"));
    switchBtn.appendChild(icon("users", 18));
    switchBtn.addEventListener("click", openSwitchModal);
  }
  document.getElementById("cash-chip")?.addEventListener("click", () => navigate("cash"));
  window.addEventListener("hashchange", () => renderRoute());
  store.on(updateShell);

  try {
    const needsSetup = await api.needsSetup();
    if (needsSetup) {
      showAuthMode(true);
      await setup.render(screen, { onDone: startAuthenticated });
      return;
    }
    const session = await api.session();
    if (!session) {
      showLogin();
      return;
    }
    store.session = session;
    await startAuthenticated();
  } catch (error) {
    console.error(error);
    screen.innerHTML = "";
    const box = document.createElement("div");
    box.className = "notice danger";
    box.textContent = error?.message || t("common.unexpectedError");
    screen.appendChild(box);
  }
}

function showLogin(message) {
  showAuthMode(true);
  screen.innerHTML = "";
  login.render(screen, {
    message,
    onSuccess: (session) => {
      store.session = session;
      startAuthenticated();
    },
  });
}

async function startAuthenticated() {
  showAuthMode(false);
  try {
    store.session = await api.session();
    await store.load();
  } catch (error) {
    errorToast(error);
    showLogin();
    return;
  }
  renderNav();
  updateShell();
  resetInactivity();
  if (!location.hash || location.hash === "#/") {
    navigate("dashboard", { replace: true });
  } else {
    await renderRoute();
  }
  setTimeout(() => checkForUpdates({ silent: true }), 2500);
}

async function doLogout() {
  try {
    await api.logout();
  } catch {
    /* la sesión se limpia igualmente */
  }
  store.session = null;
  store.cash = { open: false, session: null, expectedCents: 0 };
  showLogin();
}

function updateShell() {
  const session = store.session;
  if (!session) return;
  const name = session.fullName?.trim() || session.username;
  setText("user-name", name);
  setText("user-role", t(`roles.${session.role}`));
  const avatar = document.getElementById("user-avatar");
  if (avatar) {
    avatar.textContent = (name[0] || "?").toUpperCase();
    avatar.title = session.username;
  }
  const chip = document.getElementById("cash-chip");
  if (chip) {
    chip.classList.toggle("open", Boolean(store.cash?.open));
    chip.innerHTML = "";
    const dot = document.createElement("span");
    dot.className = "dot";
    chip.appendChild(dot);
    chip.appendChild(
      document.createTextNode(
        store.cash?.open
          ? `${t("header.cashOpen")} · ${store.cash.session?.userName ?? ""}`
          : t("header.cashClosed"),
      ),
    );
    chip.setAttribute(
      "aria-label",
      store.cash?.open ? t("header.cashOpen") : t("header.cashClosed"),
    );
  }
  document.title = `${store.businessName()} · ${t("app.name")}`;
  setText("business-name", store.businessName());
  setText("app-version", `${t("app.version")} ${store.info?.version ?? ""}`);
}

// Cambio rápido de cajero mediante PIN (RF-AUT-07).
function openSwitchModal() {
  const pin = textInput({
    type: "password",
    inputmode: "numeric",
    maxlength: "8",
    autocomplete: "off",
    style: { letterSpacing: "0.4em", fontSize: "22px", textAlign: "center" },
    placeholder: "••••",
  });
  const modal = openModal({
    title: t("header.quickSwitch"),
    width: "narrow",
    body: [h("p", { class: "muted", text: t("login.quickSwitchHint"), style: { marginBottom: "12px" } }), field(t("login.pin"), pin)],
    footer: [
      h("button", { class: "btn", type: "button", text: t("common.cancel"), onclick: () => modal.close() }),
      h("button", {
        class: "btn btn-primary",
        type: "button",
        text: t("login.submit"),
        onclick: async () => {
          try {
            const session = await api.switchByPin(pin.value.trim());
            modal.close();
            store.session = session;
            await store.load();
            renderNav();
            updateShell();
            await renderRoute();
            toast(`${t("login.welcome")}: ${session.fullName || session.username}`, { type: "success" });
          } catch (error) {
            errorToast(error);
          }
        },
      }),
    ],
  });
  requestAnimationFrame(() => pin.focus());
}

// Bloqueo automático por inactividad (RF-AUT-08).
let inactivityTimer = null;
function resetInactivity() {
  if (inactivityTimer) clearTimeout(inactivityTimer);
  const minutes = Number(store.settings?.inactivity_minutes || 0);
  if (!minutes || minutes <= 0) return;
  inactivityTimer = setTimeout(async () => {
    if (!store.session) return;
    try {
      await api.logout();
    } catch {
      /* ignorar */
    }
    store.session = null;
    showLogin(t("login.lockedByInactivity"));
  }, minutes * 60 * 1000);
}

for (const event of ["pointerdown", "keydown", "wheel"]) {
  window.addEventListener(event, () => {
    if (store.session) resetInactivity();
  }, { passive: true });
}

window.addEventListener("error", (event) => {
  console.error(event.error);
});
window.addEventListener("unhandledrejection", (event) => {
  console.error(event.reason);
});

export function refreshShell() {
  updateShell();
}

export function refreshCashChip() {
  store.refreshCash().then(updateShell).catch(() => {});
}

export { showLogin, startAuthenticated };

boot();
