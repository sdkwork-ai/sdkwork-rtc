import { useTranslation } from "react-i18next";

import type { ProviderCredential } from "../types/providerCredential";

interface Props {
  credentials: ProviderCredential[];
  onRevoke: (credential: ProviderCredential) => void;
}

export function ProviderCredentialList({ credentials, onRevoke }: Props) {
  const { t } = useTranslation();
  return (
    <div className="provider-credential-list">
      <table>
        <thead>
          <tr>
            <th>{t("admin.rtc.credentials.col.role", "Role")}</th>
            <th>{t("admin.rtc.credentials.col.label", "Label")}</th>
            <th>{t("admin.rtc.credentials.col.status", "Status")}</th>
            <th>{t("admin.rtc.credentials.col.expires", "Expires")}</th>
            <th>{t("admin.rtc.credentials.col.actions", "Actions")}</th>
          </tr>
        </thead>
        <tbody>
          {credentials.length === 0 ? (
            <tr>
              <td colSpan={5} className="admin-empty-state">
                {t("admin.rtc.empty", "No records found.")}
              </td>
            </tr>
          ) : (
            credentials.map((cred) => (
              <tr key={cred.id}>
                <td className="admin-cell-primary">
                  {t(`admin.rtc.credentials.role.${cred.credentialRole}`, cred.credentialRole)}
                </td>
                <td>{cred.credentialLabel ?? "-"}</td>
                <td>
                  <span className={`admin-badge admin-badge-status-${cred.status}`}>
                    {t(`admin.rtc.status.${cred.status}`, cred.status)}
                  </span>
                </td>
                <td>{cred.expiresAt ?? "-"}</td>
                <td className="admin-cell-actions">
                  {cred.status === "active" && (
                    <button
                      type="button"
                      className="admin-action-btn"
                      onClick={() => onRevoke(cred)}
                    >
                      {t("admin.rtc.credentials.revoke", "Revoke")}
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
