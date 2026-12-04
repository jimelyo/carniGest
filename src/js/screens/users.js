import { api } from "../api.js";
import { t } from "../i18n.js";
import { fmtDate } from "../format.js";
import { icon } from "../icons.js";
import { store } from "../store.js";
import {
  badge,
  confirmAction,
  dataTable,
  emptyState,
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

const NAV_MODULES = [
  { id: "dashboard", key: "nav.home" },
  { id: "pos", key: "nav.pos" },
  { id: "cash", key: "nav.cash" },
  { id: "products", key: "nav.products" },
  { id: "stock", key: "nav.stock" },
  { id: "purchases", key: "nav.purchases" },
  { id: "suppliers", key: "nav.suppliers" },
  { id: "customers", key: "nav.customers" },
  { id: "invoices", key: "nav.invoices" },
  { id: "expenses", key: "nav.expenses" },
  { id: "reports", key: "nav.reports" },
  { id: "traceability", key: "nav.traceability" },
  { id: "users", key: "nav.users" },
  { id: "settings", key: "nav.settings" },
  { id: "audit", key: "nav.audit" },
  { id: "backup", key: "nav.backups" },
  { id: "verifactu", key: "nav.verifactu" },
];

const ROLE_SECTIONS = {
  ADMIN: NAV_MODULES.map((m) => m.id),
  ENCARGADO: [
    "dashboard",
    "pos",
    "cash",
    "products",
    "stock",
    "purchases",
    "suppliers",
    "customers",
    "invoices",
    "expenses",
    "reports",
    "traceability",
  ],
  CAJERO: ["dashboard", "pos", "cash", "stock", "customers", "traceability"],
};

export async function render(root) {
  root.innerHTML = "";
  const page = h("div", { class: "page" });
  page.appendChild(
    pageHeader(t("users.title"), t("users.subtitle"), [
      h(
        "button",
        { class: "btn btn-primary", type: "button", onclick: () => openForm() },
        icon("plus", 15),
        t("users.newUser"),
      ),
    ]),
  );
  const tableHost = h("div");
  page.appendChild(tableHost);
  root.appendChild(page);

  async function reload() {
    tableHost.innerHTML = "";
    tableHost.appendChild(loadingBlock());
    try {
      const users = await api.users();
      tableHost.innerHTML = "";
      if (users.length === 0) {
        tableHost.appendChild(h("div", { class: "card" }, emptyState("users", t("users.empty"), t("users.permissionsHint"))));
        return;
      }
      tableHost.appendChild(
        dataTable({
          rows: users,
          columns: [
            {
              key: "username",
              label: t("users.username"),
              render: (row) =>
                h(
                  "div",
                  {},
                  h("div", { text: row.username, style: { fontWeight: "600" } }),
                  h("div", { class: "muted", style: { fontSize: "11.5px" }, text: row.fullName || "—" }),
                ),
            },
            { key: "role", label: t("users.role"), render: (row) => badge(t(`roles.${row.role}`), row.role === "ADMIN" ? "green" : row.role === "ENCARGADO" ? "blue" : "gray") },
            { key: "navSections", label: t("users.modules"), render: (row) => `${(row.navSections || []).length}` },
            { key: "secretKind", label: t("users.secretKind"), render: (row) => (row.secretKind === "PIN" ? t("users.pin") : t("users.password")) },
            { key: "active", label: t("common.status"), render: (row) => (row.active ? t("common.active") : t("common.inactive")) },
            { key: "createdAt", label: t("common.created"), render: (row) => fmtDate(row.createdAt) },
            {
              key: "actions",
              label: "",
              sortable: false,
              align: "right",
              render: (row) =>
                h(
                  "div",
                  { class: "row", style: { justifyContent: "flex-end" } },
                  h("button", { class: "btn btn-sm", type: "button", onclick: () => openForm(row) }, t("common.edit")),
                  h("button", { class: "btn btn-sm", type: "button", onclick: () => openReset(row) }, t("users.resetSecret")),
                ),
            },
          ],
        }),
      );
    } catch (error) {
      tableHost.innerHTML = "";
      tableHost.appendChild(notice("danger", error.message));
    }
  }

  function openForm(existing = null) {
    const isEdit = Boolean(existing);
    const username = textInput({ value: existing?.username || "", autocomplete: "off" });
    const fullName = textInput({ value: existing?.fullName || "" });
    const role = selectInput(
      [
        { value: "ADMIN", label: t("roles.ADMIN") },
        { value: "ENCARGADO", label: t("roles.ENCARGADO") },
        { value: "CAJERO", label: t("roles.CAJERO") },
      ],
      { value: existing?.role || "CAJERO" },
    );
    const kind = selectInput(
      [
        { value: "PASSWORD", label: t("users.password") },
        { value: "PIN", label: t("users.pin") },
      ],
      { value: existing?.secretKind || "PASSWORD" },
    );
    const secret = textInput({ type: "password", autocomplete: "new-password" });
    const active = h("input", { type: "checkbox", checked: existing?.active ?? true });
    let selectedModules = new Set(
      Array.isArray(existing?.navSections) && existing.navSections.length
        ? existing.navSections
        : ROLE_SECTIONS[role.value],
    );
    const modulesHost = h("div", { class: "module-grid" });

    function renderModules() {
      modulesHost.innerHTML = "";
      const allowed = ROLE_SECTIONS[role.value] || [];
      const isAdmin = role.value === "ADMIN";
      for (const module of NAV_MODULES.filter((m) => allowed.includes(m.id))) {
        const checkbox = h("input", {
          type: "checkbox",
          checked: isAdmin || selectedModules.has(module.id),
          disabled: isAdmin,
          onchange: (event) => {
            if (event.target.checked) selectedModules.add(module.id);
            else selectedModules.delete(module.id);
          },
        });
        modulesHost.appendChild(
          h("label", { class: "check" }, checkbox, h("span", { text: t(module.key) })),
        );
      }
      if (!isAdmin) {
        modulesHost.appendChild(
          h(
            "div",
            { class: "row", style: { gap: "6px", gridColumn: "1 / -1" } },
            h(
              "button",
              {
                class: "btn btn-sm",
                type: "button",
                text: t("users.allModules"),
                onclick: () => {
                  selectedModules = new Set(allowed);
                  renderModules();
                },
              },
            ),
            h(
              "button",
              {
                class: "btn btn-sm",
                type: "button",
                text: t("users.noModules"),
                onclick: () => {
                  selectedModules = new Set(["dashboard"]);
                  renderModules();
                },
              },
            ),
          ),
        );
      }
    }
    role.addEventListener("change", () => {
      selectedModules = new Set(ROLE_SECTIONS[role.value] || []);
      renderModules();
    });
    renderModules();

    const modal = openModal({
      title: isEdit ? t("users.editUser") : t("users.newUser"),
      width: "wide",
      body: [
        h(
          "div",
          { class: "form-grid" },
          field(t("users.username"), username, { required: true }),
          field(t("users.fullName"), fullName),
          field(t("users.role"), role),
          field(t("users.secretKind"), kind),
          isEdit ? null : h("div", { class: "span-2" }, field(t("login.secret"), secret, { required: true, hint: t("setup.passwordHint") })),
          h("div", { class: "span-2" }, h("label", { class: "check" }, active, t("common.active"))),
          h(
            "div",
            { class: "span-2" },
            field(t("users.modules"), modulesHost, { hint: t("users.modulesHint") }),
          ),
        ),
        notice("info", t("users.permissionsHint"), "shield"),
      ],
      footer: [
        h("button", { class: "btn", type: "button", text: t("common.cancel"), onclick: () => modal.close() }),
        h("button", {
          class: "btn btn-primary",
          type: "button",
          text: t("common.save"),
          onclick: async () => {
            try {
              if (isEdit) {
                await api.updateUser({
                  id: existing.id,
                  fullName: fullName.value.trim(),
                  role: role.value,
                  active: active.checked,
                  navSections: role.value === "ADMIN" ? ROLE_SECTIONS.ADMIN : [...selectedModules],
                });
                toast(t("users.updated"), { type: "success" });
              } else {
                if (!username.value.trim() || !secret.value) {
                  toast(t("common.requiredField"), { type: "error" });
                  return;
                }
                await api.createUser({
                  username: username.value.trim(),
                  fullName: fullName.value.trim(),
                  role: role.value,
                  secret: secret.value,
                  secretKind: kind.value,
                  navSections: role.value === "ADMIN" ? ROLE_SECTIONS.ADMIN : [...selectedModules],
                });
                toast(t("users.created"), { type: "success" });
              }
              modal.close();
              reload();
            } catch (error) {
              errorToast(error);
            }
          },
        }),
      ],
    });
  }

  function openReset(user) {
    const kind = selectInput(
      [
        { value: user.secretKind || "PASSWORD", label: t("users.password") },
        { value: "PIN", label: t("users.pin") },
      ],
    );
    const secret = textInput({ type: "password", autocomplete: "new-password" });
    const modal = openModal({
      title: t("users.resetTitle", { name: user.username }),
      width: "narrow",
      body: [field(t("users.secretKind"), kind), field(t("login.secret"), secret, { required: true, hint: t("setup.passwordHint") })],
      footer: [
        h("button", { class: "btn", type: "button", text: t("common.cancel"), onclick: () => modal.close() }),
        h("button", {
          class: "btn btn-primary",
          type: "button",
          text: t("common.save"),
          onclick: async () => {
            try {
              await api.resetUserSecret(user.id, secret.value, kind.value);
              modal.close();
              toast(t("users.resetDone"), { type: "success" });
            } catch (error) {
              errorToast(error);
            }
          },
        }),
      ],
    });
  }

  await reload();
  return () => {};
}
