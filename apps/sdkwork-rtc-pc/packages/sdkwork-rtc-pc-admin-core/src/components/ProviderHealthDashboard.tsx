import { useTranslation } from "react-i18next";

import type { ProviderProfile } from "../types/providerProfile";
import type { ProviderConfigSchema } from "../types/providerSchema";
import { RtcProviderBrandTile } from "./RtcProviderBrandTile";

interface Props {
  profiles: ProviderProfile[];
  schemas: ProviderConfigSchema[];
  onVerify: (profile: ProviderProfile) => void;
  onRefresh: () => void;
}

interface ProviderStatus {
  provider: string;
  displayName: string;
  totalProfiles: number;
  activeProfiles: number;
  healthyProfiles: number;
  degradedProfiles: number;
  unhealthyProfiles: number;
  defaultProfile?: ProviderProfile;
}

export function ProviderHealthDashboard({ profiles, schemas, onVerify, onRefresh }: Props) {
  const { t } = useTranslation();
  const providerStatuses = buildProviderStatuses(profiles, schemas);

  return (
    <div className="provider-health-dashboard">
      <div className="dashboard-header">
        <h2>{t("admin.rtc.dashboard.title", "Provider Health Dashboard")}</h2>
        <button
          type="button"
          className="admin-action-btn"
          onClick={onRefresh}
        >
          {t("admin.rtc.refresh", "Refresh")}
        </button>
      </div>

      <div className="provider-health-list">
        <table>
          <thead>
            <tr>
              <th>{t("admin.rtc.dashboard.col.provider", "Provider")}</th>
              <th>{t("admin.rtc.dashboard.col.status", "Status")}</th>
              <th>{t("admin.rtc.dashboard.statProfiles", "Profiles")}</th>
              <th>{t("admin.rtc.dashboard.statActive", "Active")}</th>
              <th>{t("admin.rtc.dashboard.statHealthy", "Healthy")}</th>
              <th>{t("admin.rtc.dashboard.defaultProfile", "Default Profile")}</th>
              <th>{t("admin.rtc.dashboard.col.actions", "Actions")}</th>
            </tr>
          </thead>
          <tbody>
            {providerStatuses.length === 0 && (
              <tr>
                <td colSpan={7} className="admin-empty-state">
                  {t("admin.rtc.empty", "No records found.")}
                </td>
              </tr>
            )}
            {providerStatuses.map((status) => {
              const overallHealth = getOverallHealth(status);
              return (
                <tr key={status.provider}>
                  <td>
                    <div className="provider-catalog-identity">
                      <RtcProviderBrandTile providerKind={status.provider} />
                      <div className="provider-catalog-identity-text">
                        <span className="provider-catalog-name">{status.displayName}</span>
                        <code className="provider-catalog-code">{status.provider}</code>
                      </div>
                    </div>
                  </td>
                  <td>
                    <span className={`health-badge ${overallHealth}`}>
                      {t(`admin.rtc.status.${overallHealth}`, overallHealth)}
                    </span>
                    {status.degradedProfiles > 0 && (
                      <div className="warning">
                        {t("admin.rtc.dashboard.degradedCount", "{{count}} degraded profile(s)", {
                          count: status.degradedProfiles,
                        })}
                      </div>
                    )}
                    {status.unhealthyProfiles > 0 && (
                      <div className="error">
                        {t("admin.rtc.dashboard.unhealthyCount", "{{count}} unhealthy profile(s)", {
                          count: status.unhealthyProfiles,
                        })}
                      </div>
                    )}
                  </td>
                  <td>{status.totalProfiles}</td>
                  <td>{status.activeProfiles}</td>
                  <td>{status.healthyProfiles}</td>
                  <td>
                    {status.defaultProfile ? (
                      <div className="provider-health-default">
                        <span className="provider-catalog-name">{status.defaultProfile.name}</span>
                        <span className={`health-status ${status.defaultProfile.healthStatus}`}>
                          {t(
                            `admin.rtc.status.${status.defaultProfile.healthStatus}`,
                            status.defaultProfile.healthStatus,
                          )}
                        </span>
                        {status.defaultProfile.lastVerifiedAt && (
                          <span className="last-verified">
                            {t("admin.rtc.dashboard.lastVerified", "Last verified: {{date}}", {
                              date: new Date(status.defaultProfile.lastVerifiedAt).toLocaleString(),
                            })}
                          </span>
                        )}
                      </div>
                    ) : (
                      "—"
                    )}
                  </td>
                  <td>
                    {status.defaultProfile ? (
                      <button
                        type="button"
                        className="admin-action-btn"
                        onClick={() => onVerify(status.defaultProfile!)}
                      >
                        {t("admin.rtc.dashboard.verifyNow", "Verify Now")}
                      </button>
                    ) : (
                      "—"
                    )}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>

      <div className="capabilities-matrix">
        <h3>{t("admin.rtc.dashboard.capabilitiesTitle", "Capabilities Matrix")}</h3>
        <div className="provider-table-scroll">
          <table>
            <thead>
              <tr>
                <th>{t("admin.rtc.dashboard.col.provider", "Provider")}</th>
                <th>{t("admin.rtc.dashboard.col.audio", "Audio")}</th>
                <th>{t("admin.rtc.dashboard.col.video", "Video")}</th>
                <th>{t("admin.rtc.dashboard.col.live", "Live")}</th>
                <th>{t("admin.rtc.dashboard.col.screenShare", "Screen Share")}</th>
                <th>{t("admin.rtc.dashboard.col.recording", "Recording")}</th>
                <th>{t("admin.rtc.dashboard.col.webhook", "Webhook")}</th>
                <th>{t("admin.rtc.dashboard.col.activeQuery", "Active Query")}</th>
              </tr>
            </thead>
            <tbody>
              {providerStatuses.map((status) => {
                const caps = status.defaultProfile?.capabilities;
                return (
                  <tr key={status.provider}>
                    <td>{status.displayName}</td>
                    <td>{caps?.audio ? "✅" : "❌"}</td>
                    <td>{caps?.video ? "✅" : "❌"}</td>
                    <td>{caps?.live ? "✅" : "❌"}</td>
                    <td>{caps?.screenShare ? "✅" : "❌"}</td>
                    <td>{caps?.recording ? "✅" : "❌"}</td>
                    <td>{caps?.webhook ? "✅" : "❌"}</td>
                    <td>{caps?.activeQuery ? "✅" : "❌"}</td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
}

function buildProviderStatuses(
  profiles: ProviderProfile[],
  schemas: ProviderConfigSchema[]
): ProviderStatus[] {
  const providerMap = new Map<string, ProviderProfile[]>();
  for (const profile of profiles) {
    if (!providerMap.has(profile.provider)) {
      providerMap.set(profile.provider, []);
    }
    providerMap.get(profile.provider)!.push(profile);
  }

  return Array.from(providerMap.entries()).map(([provider, providerProfiles]) => {
    const schema = schemas.find((s) => s.provider === provider);
    const activeProfiles = providerProfiles.filter((p) => p.status === "active");
    return {
      provider,
      displayName: schema?.displayName ?? provider,
      totalProfiles: providerProfiles.length,
      activeProfiles: activeProfiles.length,
      healthyProfiles: activeProfiles.filter((p) => p.healthStatus === "healthy").length,
      degradedProfiles: activeProfiles.filter((p) => p.healthStatus === "degraded").length,
      unhealthyProfiles: activeProfiles.filter((p) => p.healthStatus === "unhealthy").length,
      defaultProfile: providerProfiles.find((p) => p.isDefault && p.status === "active"),
    };
  });
}

function getOverallHealth(status: ProviderStatus): string {
  if (status.unhealthyProfiles > 0) return "unhealthy";
  if (status.degradedProfiles > 0) return "degraded";
  if (status.healthyProfiles > 0) return "healthy";
  return "unknown";
}
