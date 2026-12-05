import { api } from "./api.js";
import { t } from "./i18n.js";
import { store } from "./store.js";
import { errorToast, h, notice, openModal, toast } from "./ui.js";

const LAST_CHECK_KEY = "carnigest.lastUpdateCheck";
const CHECK_INTERVAL_MS = 6 * 60 * 60 * 1000;
let checking = false;

/**
 * Comprueba GitHub Releases. En modo silencioso no muestra errores ni la
 * ausencia de actualizaciones, y se limita a una comprobación cada 6 horas.
 */
export async function checkForUpdates({ silent = false } = {}) {
  if (checking) return;
  if (silent) {
    if (store.session?.role !== "ADMIN") return;
    const last = Number(localStorage.getItem(LAST_CHECK_KEY) || 0);
    if (Date.now() - last < CHECK_INTERVAL_MS) return;
    if (document.querySelector("dialog[open]")) return;
  }

  checking = true;
  try {
    const update = await api.checkUpdate();
    localStorage.setItem(LAST_CHECK_KEY, String(Date.now()));
    if (update) {
      showUpdate(update);
    } else if (!silent) {
      toast(t("updates.latest"), { type: "success" });
    }
  } catch (error) {
    if (!silent) errorToast(error);
  } finally {
    checking = false;
  }
}

function showUpdate(update) {
  const notes = (update.notes || "").trim();
  const body = h(
    "div",
    { class: "stack" },
    notice("info", t("updates.available", { version: update.version }), "download"),
    h(
      "div",
      { class: "update-versions" },
      h("span", { text: `${t("updates.current")}: v${update.currentVersion}` }),
      h("span", { class: "badge badge-green", text: `v${update.version}` }),
    ),
    h("div", { class: "update-notes", text: notes || t("updates.noNotes") }),
  );

  const modal = openModal({
    title: t("updates.title"),
    width: "narrow",
    body,
    footer: [
      h("button", {
        class: "btn",
        type: "button",
        text: t("updates.later"),
        onclick: () => modal.close(),
      }),
      h(
        "button",
        {
          class: "btn btn-primary",
          type: "button",
          onclick: async (event) => {
            const button = event.currentTarget;
            button.disabled = true;
            modal.close();
            await install(update);
          },
        },
        t("updates.install"),
      ),
    ],
  });
}

async function install(update) {
  const progress = openModal({
    title: t("updates.installingTitle"),
    width: "narrow",
    body: h(
      "div",
      { class: "stack" },
      h("p", { text: t("updates.installing", { version: update.version }) }),
      h("div", { class: "update-progress" }, h("div", { class: "update-progress-bar" })),
      h("p", { class: "muted", text: t("updates.doNotClose") }),
    ),
  });
  try {
    await api.installUpdate();
    // En Windows el instalador cierra la aplicación y la vuelve a abrir.
    progress.close();
  } catch (error) {
    progress.close();
    errorToast(error);
  }
}
