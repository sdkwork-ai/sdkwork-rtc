import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  RTC_ADMIN_NAVIGATION,
  buildRtcAdminNavigationPath,
  resolveRtcAdminNavigationGroup,
  type RtcAdminNavigationGroupId,
} from "@sdkwork/rtc-h5-admin-core/navigation";

export type AdminSectionKey = RtcAdminNavigationGroupId;

export interface AdminSectionDefinition {
  key: AdminSectionKey;
  groupKey: string;
  routes: string[];
}

const ADMIN_SECTIONS: AdminSectionDefinition[] = RTC_ADMIN_NAVIGATION.map((group) => ({
  key: group.id,
  groupKey: group.groupKey,
  routes: group.items.map((item) => buildRtcAdminNavigationPath(item.segment)),
}));

export function resolveAdminSection(pathname: string): AdminSectionKey {
  return resolveRtcAdminNavigationGroup(pathname);
}

export function useHashPath(): string {
  const [hash, setHash] = useState(() =>
    typeof window !== "undefined" ? window.location.hash.slice(1) : "",
  );
  useEffect(() => {
    const handleHashChange = () => setHash(window.location.hash.slice(1));
    window.addEventListener("hashchange", handleHashChange);
    return () => window.removeEventListener("hashchange", handleHashChange);
  }, []);
  return hash;
}

interface AdminHeaderProps {
  activeSection: AdminSectionKey;
  onSectionChange: (section: AdminSectionKey) => void;
}

/**
 * Admin header — brand "实时音视频中心" with section navigation. The header
 * is the entry point for the RTC administration surfaces (overview, live
 * operations, provider setup, and operations & delivery).
 */
export function AdminHeader({ activeSection, onSectionChange }: AdminHeaderProps) {
  const { t } = useTranslation();
  const hash = useHashPath();

  const handleSectionClick = useCallback(
    (section: AdminSectionKey) => {
      onSectionChange(section);
      const target = ADMIN_SECTIONS.find((item) => item.key === section)?.routes[0];
      if (target && !hash.startsWith(target)) {
        window.location.hash = target;
      }
    },
    [hash, onSectionChange],
  );

  return (
    <header className="admin-header">
      <div className="admin-header-brand">
        <span className="admin-header-logo" aria-hidden="true">
          RTC
        </span>
        <strong>{t("admin.rtc.navigation.brand", "RTC Admin")}</strong>
      </div>
      <nav className="admin-header-nav" aria-label="Admin sections">
        {ADMIN_SECTIONS.map((section) => (
          <button
            key={section.key}
            type="button"
            className={activeSection === section.key ? "active" : undefined}
            onClick={() => handleSectionClick(section.key)}
          >
            {t(section.groupKey)}
          </button>
        ))}
      </nav>
      <div className="admin-header-actions">
        <a href="#/rtc/media-sessions" className="admin-header-app-link">
          {t("admin.rtc.navigation.userApp", "User App")}
        </a>
      </div>
    </header>
  );
}

export { ADMIN_SECTIONS };
