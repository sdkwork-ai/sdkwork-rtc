import { useTranslation } from "react-i18next";

import type { ProviderProfile } from "../types/providerProfile";
import { RtcProviderBrandTile } from "./RtcProviderBrandTile";

interface Props {
  profiles: ProviderProfile[];
  onSelect: (profile: ProviderProfile) => void;
  onActivate: (profile: ProviderProfile) => void;
  onDisable: (profile: ProviderProfile) => void;
  onVerify: (profile: ProviderProfile) => void;
}

export function ProviderProfileList({
  profiles,
  onSelect,
  onActivate,
  onDisable,
  onVerify,
}: Props) {
  const { t } = useTranslation();
  return (
    <div className="provider-profile-list">
      <table>
        <thead>
          <tr>
            <th>{t("admin.rtc.profiles.col.provider", "Provider")}</th>
            <th>{t("admin.rtc.profiles.col.code", "Code")}</th>
            <th>{t("admin.rtc.profiles.col.name", "Name")}</th>
            <th>{t("admin.rtc.profiles.col.status", "Status")}</th>
            <th>{t("admin.rtc.profiles.col.health", "Health")}</th>
            <th>{t("admin.rtc.profiles.col.default", "Default")}</th>
            <th>{t("admin.rtc.profiles.col.region", "Region")}</th>
            <th>{t("admin.rtc.profiles.col.actions", "Actions")}</th>
          </tr>
        </thead>
        <tbody>
          {profiles.length === 0 ? (
            <tr>
              <td colSpan={8} className="admin-empty-state">
                {t("admin.rtc.empty", "No records found.")}
              </td>
            </tr>
          ) : (
            profiles.map((profile) => (
              <tr key={profile.id}>
                <td>
                  <div className="provider-catalog-identity">
                    <RtcProviderBrandTile providerKind={profile.provider} size="sm" />
                    <span className="provider-catalog-name">{profile.provider}</span>
                  </div>
                </td>
                <td className="admin-mono">{profile.code}</td>
                <td>{profile.name}</td>
                <td>
                  <span className={`admin-badge admin-badge-status-${profile.status}`}>
                    {t(`admin.rtc.status.${profile.status}`, profile.status)}
                  </span>
                </td>
                <td>
                  <span className={`admin-badge admin-badge-status-${profile.healthStatus}`}>
                    {t(`admin.rtc.status.${profile.healthStatus}`, profile.healthStatus)}
                  </span>
                </td>
                <td>
                  {profile.isDefault
                    ? t("admin.rtc.yes", "Yes")
                    : t("admin.rtc.no", "No")}
                </td>
                <td>{profile.region ?? "-"}</td>
                <td className="admin-cell-actions">
                  <button
                    type="button"
                    className="admin-action-btn"
                    onClick={() => onSelect(profile)}
                  >
                    {t("admin.rtc.profiles.edit", "Edit")}
                  </button>
                  <button
                    type="button"
                    className="admin-action-btn"
                    onClick={() => onVerify(profile)}
                  >
                    {t("admin.rtc.profiles.verify", "Verify")}
                  </button>
                  {profile.status === "active" && (
                    <button
                      type="button"
                      className="admin-action-btn"
                      onClick={() => onDisable(profile)}
                    >
                      {t("admin.rtc.profiles.disable", "Disable")}
                    </button>
                  )}
                  {profile.status === "disabled" && (
                    <button
                      type="button"
                      className="admin-action-btn"
                      onClick={() => onActivate(profile)}
                    >
                      {t("admin.rtc.profiles.activate", "Activate")}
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
