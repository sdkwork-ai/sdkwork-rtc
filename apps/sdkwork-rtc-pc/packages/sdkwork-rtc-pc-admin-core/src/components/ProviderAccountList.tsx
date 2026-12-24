import { useTranslation } from "react-i18next";

import type { ProviderAccount } from "../types/providerAccount";
import { RtcProviderBrandTile } from "./RtcProviderBrandTile";

interface Props {
  accounts: ProviderAccount[];
  onSelect: (account: ProviderAccount) => void;
  onActivate: (account: ProviderAccount) => void;
  onDisable: (account: ProviderAccount) => void;
}

export function ProviderAccountList({ accounts, onSelect, onActivate, onDisable }: Props) {
  const { t } = useTranslation();
  return (
    <div className="provider-account-list">
      <table>
        <thead>
          <tr>
            <th>{t("admin.rtc.accounts.col.provider", "Provider")}</th>
            <th>{t("admin.rtc.accounts.col.code", "Code")}</th>
            <th>{t("admin.rtc.accounts.col.name", "Name")}</th>
            <th>{t("admin.rtc.accounts.col.status", "Status")}</th>
            <th>{t("admin.rtc.accounts.col.environment", "Environment")}</th>
            <th>{t("admin.rtc.accounts.col.actions", "Actions")}</th>
          </tr>
        </thead>
        <tbody>
          {accounts.length === 0 ? (
            <tr>
              <td colSpan={6} className="admin-empty-state">
                {t("admin.rtc.empty", "No records found.")}
              </td>
            </tr>
          ) : (
            accounts.map((account) => (
              <tr key={account.id}>
                <td>
                  <div className="provider-catalog-identity">
                    <RtcProviderBrandTile providerKind={account.provider} size="sm" />
                    <span className="provider-catalog-name">{account.provider}</span>
                  </div>
                </td>
                <td className="admin-mono">{account.code}</td>
                <td>{account.name}</td>
                <td>
                  <span className={`admin-badge admin-badge-status-${account.status}`}>
                    {t(`admin.rtc.status.${account.status}`, account.status)}
                  </span>
                </td>
                <td>
                  <span className="admin-badge admin-badge-neutral">{account.environment}</span>
                </td>
                <td className="admin-cell-actions">
                  <button
                    type="button"
                    className="admin-action-btn"
                    onClick={() => onSelect(account)}
                  >
                    {t("admin.rtc.accounts.edit", "Edit")}
                  </button>
                  {account.status === "active" && (
                    <button
                      type="button"
                      className="admin-action-btn"
                      onClick={() => onDisable(account)}
                    >
                      {t("admin.rtc.accounts.disable", "Disable")}
                    </button>
                  )}
                  {account.status === "disabled" && (
                    <button
                      type="button"
                      className="admin-action-btn"
                      onClick={() => onActivate(account)}
                    >
                      {t("admin.rtc.accounts.activate", "Activate")}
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
