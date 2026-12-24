import { useTranslation } from "react-i18next";
import {
  RTC_ADMIN_NAVIGATION,
  buildRtcAdminNavigationPath,
  type RtcAdminNavigationGroupId,
} from "@sdkwork/rtc-h5-admin-core/navigation";

import { useHashPath } from "./AdminHeader";

/**
 * Grouped admin sidebar driven by the canonical RTC navigation model. Active
 * item is derived from the current hash route so deep links highlight correctly.
 */
export function AdminSidebar({ activeSection }: { activeSection: RtcAdminNavigationGroupId }) {
  const { t } = useTranslation();
  const hash = useHashPath();
  const activePath = hash.startsWith("/admin") ? hash : "";

  const isItemActive = (path: string): boolean => {
    if (!activePath) {
      return false;
    }
    return activePath === path || activePath.startsWith(`${path}/`);
  };

  return (
    <nav className="admin-sidebar admin-sidebar-mobile" aria-label="Admin menu">
      <div className="admin-sidebar-title">{t("admin.rtc.navigation.brand", "RTC Admin")}</div>
      {RTC_ADMIN_NAVIGATION.map((group) => (
        <div
          key={group.id}
          className={`admin-sidebar-group ${activeSection === group.id ? "active" : ""}`}
        >
          <div className="admin-sidebar-group-label">{t(group.groupKey)}</div>
          <ul className="admin-sidebar-items">
            {group.items.map((item) => {
              const path = buildRtcAdminNavigationPath(item.segment);
              const isActive = isItemActive(path);
              return (
                <li key={path}>
                  <a
                    href={`#${path}`}
                    className={isActive ? "active" : undefined}
                    aria-current={isActive ? "page" : undefined}
                  >
                    {t(item.labelKey)}
                  </a>
                </li>
              );
            })}
          </ul>
        </div>
      ))}
      <div className="admin-sidebar-footer">
        <a href="#/rtc/media-sessions">{t("admin.rtc.navigation.userApp", "User App")}</a>
      </div>
    </nav>
  );
}
