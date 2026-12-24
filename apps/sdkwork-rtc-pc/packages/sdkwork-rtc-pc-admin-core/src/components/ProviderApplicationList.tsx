import { useTranslation } from "react-i18next";

import type { ProviderApplication } from "../types/providerApplication";

interface Props {
  applications: ProviderApplication[];
  onSelect: (app: ProviderApplication) => void;
  onActivate: (app: ProviderApplication) => void;
  onDisable: (app: ProviderApplication) => void;
}

export function ProviderApplicationList({ applications, onSelect, onActivate, onDisable }: Props) {
  const { t } = useTranslation();
  return (
    <div className="provider-application-list">
      <table>
        <thead>
          <tr>
            <th>{t("admin.rtc.applications.col.code", "Code")}</th>
            <th>{t("admin.rtc.applications.col.name", "Name")}</th>
            <th>{t("admin.rtc.applications.col.status", "Status")}</th>
            <th>{t("admin.rtc.applications.col.appId", "App ID")}</th>
            <th>{t("admin.rtc.applications.col.region", "Region")}</th>
            <th>{t("admin.rtc.applications.col.actions", "Actions")}</th>
          </tr>
        </thead>
        <tbody>
          {applications.length === 0 ? (
            <tr>
              <td colSpan={6} className="admin-empty-state">
                {t("admin.rtc.empty", "No records found.")}
              </td>
            </tr>
          ) : (
            applications.map((app) => (
              <tr key={app.id}>
                <td className="admin-mono">{app.code}</td>
                <td>{app.name}</td>
                <td>
                  <span className={`admin-badge admin-badge-status-${app.status}`}>
                    {t(`admin.rtc.status.${app.status}`, app.status)}
                  </span>
                </td>
                <td className="admin-mono">{app.providerApplicationId || "-"}</td>
                <td>{app.region ?? "-"}</td>
                <td className="admin-cell-actions">
                  <button
                    type="button"
                    className="admin-action-btn"
                    onClick={() => onSelect(app)}
                  >
                    {t("admin.rtc.applications.edit", "Edit")}
                  </button>
                  {app.status === "active" && (
                    <button
                      type="button"
                      className="admin-action-btn"
                      onClick={() => onDisable(app)}
                    >
                      {t("admin.rtc.applications.disable", "Disable")}
                    </button>
                  )}
                  {app.status === "disabled" && (
                    <button
                      type="button"
                      className="admin-action-btn"
                      onClick={() => onActivate(app)}
                    >
                      {t("admin.rtc.applications.activate", "Activate")}
                    </button>
                  )}
                </td>
              </tr>
            ))
          )}
        </tbody>
      </table>
    </div>
  );
}
