import { useTranslation } from "react-i18next";
import {
  RTC_ADMIN_NAVIGATION,
  resolveRtcAdminNavigationItem,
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

  const activeItem = activePath ? resolveRtcAdminNavigationItem(activePath) : null;
  const isItemActive = (segment: string): boolean => activeItem?.segment === segment;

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
              const path = `/admin/${item.segment}`;
              const isActive = isItemActive(item.segment);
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
