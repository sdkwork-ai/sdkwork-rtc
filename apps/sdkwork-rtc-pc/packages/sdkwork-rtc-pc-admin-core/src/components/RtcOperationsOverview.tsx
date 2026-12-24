import { useTranslation } from "react-i18next";

import { RtcSectionHeading } from "./RtcSectionHeading";

export interface RtcOperationsOverviewProps {
  roomsCount: number;
  sessionsCount: number;
  activeSessionsCount: number;
  artifactsCount: number;
  qualitySamplesCount: number;
  activeProfilesCount: number;
  healthyProfilesCount: number;
  totalProfilesCount: number;
  loading?: boolean;
  onNavigate: (path: string) => void;
}

interface MetricItem {
  key: string;
  label: string;
  value: string;
  hint: string;
  path: string;
}

/**
 * Operator overview for the RTC admin center.
 *
 * Mirrors the storage center overview pattern: a compact set of live KPI
 * cards that link into the operation surfaces, followed by provider readiness
 * panels. All counters come from the workspace's already-loaded list windows;
 * the overview adds no extra list requests.
 */
export function RtcOperationsOverview({
  roomsCount,
  sessionsCount,
  activeSessionsCount,
  artifactsCount,
  qualitySamplesCount,
  activeProfilesCount,
  healthyProfilesCount,
  totalProfilesCount,
  loading = false,
  onNavigate,
}: RtcOperationsOverviewProps) {
  const { t } = useTranslation();
  const metrics: MetricItem[] = [
    {
      key: "rooms",
      label: t("admin.rtc.overview.metric.rooms", "Call Rooms"),
      value: String(roomsCount),
      hint: t("admin.rtc.overview.metric.roomsHint", "Manage rooms and test calls"),
      path: "#/admin/rooms",
    },
    {
      key: "sessions",
      label: t("admin.rtc.overview.metric.sessions", "Live Sessions"),
      value: `${activeSessionsCount} / ${sessionsCount}`,
      hint: t("admin.rtc.overview.metric.sessionsHint", "Active / total loaded sessions"),
      path: "#/admin/media-sessions",
    },
    {
      key: "artifacts",
      label: t("admin.rtc.overview.metric.artifacts", "Recording Files"),
      value: String(artifactsCount),
      hint: t("admin.rtc.overview.metric.artifactsHint", "Recordings and Drive references"),
      path: "#/admin/media-artifacts",
    },
    {
      key: "quality",
      label: t("admin.rtc.overview.metric.quality", "Quality Monitoring"),
      value: String(qualitySamplesCount),
      hint: t("admin.rtc.overview.metric.qualityHint", "Quality samples and diagnostics"),
      path: "#/admin/quality-samples",
    },
    {
      key: "profiles",
      label: t("admin.rtc.overview.metric.profiles", "Provider Profiles"),
      value: `${activeProfilesCount}/${totalProfilesCount}`,
      hint: t("admin.rtc.overview.metric.profilesHint", "Active profiles · {{count}} healthy", {
        count: healthyProfilesCount,
      }),
      path: "#/admin/provider-profiles",
    },
  ];

  return (
    <section className="rtc-overview" aria-label={t("admin.rtc.overview.title", "Operations Overview")}>
      <RtcSectionHeading
        title={t("admin.rtc.overview.title", "Operations Overview")}
        description={t(
          "admin.rtc.overview.subtitle",
          "Live operations snapshot and provider readiness for this tenant.",
        )}
        actions={(
          <div className="rtc-overview-quick-actions">
            <button
              type="button"
              className="admin-btn-primary"
              onClick={() => onNavigate("#/admin/wizard")}
            >
              {t("admin.rtc.overview.quickSetup", "Provider Setup Wizard")}
            </button>
            <button type="button" onClick={() => onNavigate("#/admin/rooms")}>
              {t("admin.rtc.overview.quickRooms", "Open Rooms")}
            </button>
            <button type="button" onClick={() => onNavigate("#/admin/webhook-events")}>
              {t("admin.rtc.overview.quickWebhooks", "Webhook Events")}
            </button>
          </div>
        )}
      />
      <div className="rtc-overview-metrics" aria-busy={loading}>
        {metrics.map((metric) => (
          <button
            key={metric.key}
            type="button"
            className="rtc-overview-metric"
            onClick={() => onNavigate(metric.path)}
          >
            <span className="rtc-overview-metric-label">{metric.label}</span>
            <strong className="rtc-overview-metric-value">{loading ? "—" : metric.value}</strong>
            <span className="rtc-overview-metric-hint">{metric.hint}</span>
          </button>
        ))}
      </div>
    </section>
  );
}
