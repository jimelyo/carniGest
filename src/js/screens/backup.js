import { api } from "../api.js";
import { t } from "../i18n.js";
import { fmtDateTime } from "../format.js";
import { icon } from "../icons.js";
import {
  confirmAction,
  dataTable,
  emptyState,
  errorToast,
  h,
  loadingBlock,
  notice,
  pageHeader,
  toast,
} from "../ui.js";

function formatBytes(bytes) {
  const value = Number(bytes || 0);
  if (value < 1024) return `${value} B`;
  if (value < 1024 * 1024) return `${(value / 1024).toFixed(1)} KB`;
  return `${(value / (1024 * 1024)).toFixed(1)} MB`;
}

export async function render(root) {
  root.innerHTML = "";
  const page = h("div", { class: "page" });
  page.appendChild(
    pageHeader(t("backup.title"), t("backup.subtitle"), [
      h(
        "button",
        {
          class: "btn",
          type: "button",
          onclick: async () => {
            try {
              const folder = await api.pickFolder();
              if (!folder) return;
              await api.backupNow(folder);
              toast(t("backup.created"), { type: "success" });
              reload();
            } catch (error) {
              errorToast(error);
            }
          },
        },
        icon("download", 15),
        t("backup.external"),
      ),
      h(
        "button",
        {
          class: "btn btn-primary",
          type: "button",
          onclick: async () => {
            try {
              await api.backupNow(null);
              toast(t("backup.created"), { type: "success" });
              reload();
            } catch (error) {
              errorToast(error);
            }
          },
        },
        icon("database", 15),
        t("backup.create"),
      ),
    ]),
  );

  const statusHost = h("div", { class: "grid cols-3" });
  const tableHost = h("div", { class: "section" });
  page.append(statusHost, tableHost);
  root.appendChild(page);

  async function reload() {
    tableHost.innerHTML = "";
    statusHost.innerHTML = "";
    const [status, backups] = await Promise.all([api.backupStatus(), api.backups()]);

    statusHost.append(
      summaryCard(t("backup.lastBackup"), status.lastBackupAt ? fmtDateTime(status.lastBackupAt) : t("backup.never")),
      summaryCard(t("backup.dir"), status.backupsDir),
      summaryCard(t("backup.keep"), `${status.keep} · ${formatBytes(status.diskBytes)}`),
    );
    if (status.daysSince === null || status.daysSince > 7) {
      page.insertBefore(notice("warn", t("backup.warning"), "alert"), statusHost);
    }

    tableHost.appendChild(h("div", { class: "section-head" }, h("h2", { text: t("backup.list") })));
    if (backups.length === 0) {
      tableHost.appendChild(h("div", { class: "card" }, emptyState("database", t("backup.empty"), t("backup.emptyHint"))));
      return;
    }
    tableHost.appendChild(
      dataTable({
        rows: backups,
        columns: [
          { key: "fileName", label: t("backup.fileName"), render: (row) => h("span", { class: "mono", text: row.fileName }) },
          { key: "sizeBytes", label: t("backup.size"), align: "right", render: (row) => formatBytes(row.sizeBytes) },
          { key: "modifiedAt", label: t("backup.modified"), render: (row) => fmtDateTime(row.modifiedAt) },
          {
            key: "actions",
            label: "",
            sortable: false,
            align: "right",
            render: (row) =>
              h(
                "button",
                {
                  class: "btn btn-sm btn-danger",
                  type: "button",
                  onclick: async () => {
                    const ok = await confirmAction({
                      title: t("backup.restore"),
                      message: t("backup.restoreConfirm"),
                      danger: true,
                    });
                    if (!ok) return;
                    try {
                      await api.restoreBackup(row.path);
                      toast(t("backup.restoreDone"), { type: "success" });
                      setTimeout(() => window.location.reload(), 800);
                    } catch (error) {
                      errorToast(error);
                    }
                  },
                },
                t("backup.restore"),
              ),
          },
        ],
      }),
    );
  }

  function summaryCard(label, value) {
    return h(
      "div",
      { class: "card card-pad" },
      h("div", { class: "metric-label", text: label }),
      h("div", { text: value, style: { fontWeight: "600", fontSize: "13px", marginTop: "6px", wordBreak: "break-all" } }),
    );
  }

  await reload();
  return () => {};
}
