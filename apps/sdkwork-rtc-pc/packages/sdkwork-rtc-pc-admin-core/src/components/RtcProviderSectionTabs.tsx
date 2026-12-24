import { useTranslation } from "react-i18next";

import {
  RTC_ADMIN_PROVIDER_SECTIONS,
  isRtcAdminProviderRoute,
  resolveRtcAdminProviderSection,
} from "../navigation/rtcAdminNavigation";

export interface RtcProviderSectionTabsProps {
  /** Workspace route (`/admin/...`), not the host hash path. */
  route: string;
  /** Workspace navigation callback (`#/admin/...`). */
  onNavigate: (path: string) => void;
}

/**
 * Internal tabs for the consolidated provider management entry.
 *
 * The sidebar exposes one provider item; these tabs provide access to every
 * provider setup step (catalog, accounts, applications, credentials, profiles,
 * routes, wizard) without crowding the global navigation.
 */
export function RtcProviderSectionTabs({ route, onNavigate }: RtcProviderSectionTabsProps) {
  const { t } = useTranslation();
  if (!isRtcAdminProviderRoute(route)) {
    return null;
  }
  const activeSection = resolveRtcAdminProviderSection(route);

  return (
    <nav
      className="rtc-provider-tabs"
      aria-label={t("admin.rtc.providerTabs.aria", "Provider management sections")}
    >
      {RTC_ADMIN_PROVIDER_SECTIONS.map((section) => {
        const path = `/admin/${section.segment}`;
        const active = activeSection?.segment === section.segment;
        return (
          <button
            key={section.segment}
            type="button"
            className={`rtc-provider-tab${active ? " is-active" : ""}`}
            aria-current={active ? "page" : undefined}
            onClick={() => onNavigate(`#${path}`)}
          >
            {t(section.labelKey, section.segment)}
          </button>
        );
      })}
    </nav>
  );
}
