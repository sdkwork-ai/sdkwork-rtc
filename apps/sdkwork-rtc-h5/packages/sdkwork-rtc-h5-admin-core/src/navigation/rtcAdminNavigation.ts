/**
 * Canonical RTC admin navigation model.
 *
 * Both the standalone RTC PC/H5 admin shells and the Cloud Router admin
 * contribution derive their sidebar groups, menu labels, route records and top
 * section navigation from this single structure so the information architecture
 * cannot drift between hosts.
 */
export type RtcAdminNavigationGroupId =
  | "overview"
  | "operations"
  | "media"
  | "provider"
  | "delivery";

export type RtcAdminNavigationIconKey =
  | "dashboard"
  | "rooms"
  | "sessions"
  | "artifacts"
  | "quality"
  | "providers"
  | "accounts"
  | "applications"
  | "credentials"
  | "profiles"
  | "routes"
  | "wizard"
  | "webhooks"
  | "queryJobs";

export interface RtcAdminNavigationItem {
  /** Route segment appended to the host admin prefix (`/admin` or `/admin/rtc`). */
  readonly segment: string;
  /** Flat i18n key resolved by the host catalog. */
  readonly labelKey: string;
  /** Semantic icon key mapped by each UI host. */
  readonly iconKey: RtcAdminNavigationIconKey;
}

export interface RtcAdminNavigationGroup {
  readonly id: RtcAdminNavigationGroupId;
  readonly groupKey: string;
  readonly items: readonly RtcAdminNavigationItem[];
}

export const RTC_ADMIN_DEFAULT_SEGMENT = "dashboard";

/**
 * Menu planning follows the operations lifecycle of an RTC tenant:
 * overview -> live operations -> provider setup -> operations & delivery.
 */
export const RTC_ADMIN_NAVIGATION: readonly RtcAdminNavigationGroup[] = [
  {
    id: "overview",
    groupKey: "admin.menu.rtc.overview",
    items: [
      {
        segment: "dashboard",
        labelKey: "admin.menu.rtc.dashboard",
        iconKey: "dashboard",
      },
    ],
  },
  {
    id: "operations",
    groupKey: "admin.menu.rtc.realtime",
    items: [
      {
        segment: "rooms",
        labelKey: "admin.menu.rtc.rooms",
        iconKey: "rooms",
      },
      {
        segment: "media-sessions",
        labelKey: "admin.menu.rtc.sessions",
        iconKey: "sessions",
      },
    ],
  },
  {
    id: "media",
    groupKey: "admin.menu.rtc.media",
    items: [
      {
        segment: "media-artifacts",
        labelKey: "admin.menu.rtc.artifacts",
        iconKey: "artifacts",
      },
      {
        segment: "quality-samples",
        labelKey: "admin.menu.rtc.quality",
        iconKey: "quality",
      },
    ],
  },
  {
    id: "provider",
    groupKey: "admin.menu.rtc.provider",
    items: [
      {
        segment: "providers",
        labelKey: "admin.menu.rtc.providers",
        iconKey: "providers",
      },
      {
        segment: "provider-accounts",
        labelKey: "admin.menu.rtc.providerAccounts",
        iconKey: "accounts",
      },
      {
        segment: "provider-applications",
        labelKey: "admin.menu.rtc.providerApplications",
        iconKey: "applications",
      },
      {
        segment: "provider-credentials",
        labelKey: "admin.menu.rtc.providerCredentials",
        iconKey: "credentials",
      },
      {
        segment: "provider-profiles",
        labelKey: "admin.menu.rtc.providerProfiles",
        iconKey: "profiles",
      },
      {
        segment: "provider-routes",
        labelKey: "admin.menu.rtc.providerRoutes",
        iconKey: "routes",
      },
      {
        segment: "wizard",
        labelKey: "admin.menu.rtc.wizard",
        iconKey: "wizard",
      },
    ],
  },
  {
    id: "delivery",
    groupKey: "admin.menu.rtc.system",
    items: [
      {
        segment: "webhook-events",
        labelKey: "admin.menu.rtc.webhookEvents",
        iconKey: "webhooks",
      },
      {
        segment: "query-jobs",
        labelKey: "admin.menu.rtc.queryJobs",
        iconKey: "queryJobs",
      },
    ],
  },
];

function normalizePathPrefix(prefix: string): string {
  const normalized = prefix.trim().replace(/^\/+|\/+$/gu, "");
  return normalized.length > 0 ? `/${normalized}` : "";
}

export function buildRtcAdminNavigationPath(
  segment: string,
  prefix = "/admin",
): string {
  const base = normalizePathPrefix(prefix);
  const cleanSegment = segment.trim().replace(/^\/+|\/+$/gu, "");
  return `${base}/${cleanSegment}`;
}

function isPathWithin(normalized: string, path: string): boolean {
  return normalized === path || normalized.startsWith(`${path}/`);
}

export function resolveRtcAdminNavigationGroup(
  pathname: string,
  prefix = "/admin",
): RtcAdminNavigationGroupId {
  const normalized = pathname.startsWith("#") ? pathname.slice(1) : pathname;
  let matched: { id: RtcAdminNavigationGroupId; length: number } | null = null;
  for (const group of RTC_ADMIN_NAVIGATION) {
    for (const item of group.items) {
      const itemPath = buildRtcAdminNavigationPath(item.segment, prefix);
      if (isPathWithin(normalized, itemPath) && (!matched || itemPath.length > matched.length)) {
        matched = { id: group.id, length: itemPath.length };
      }
    }
  }
  return matched?.id ?? "overview";
}

export function resolveRtcAdminNavigationItem(
  pathname: string,
  prefix = "/admin",
): RtcAdminNavigationItem | null {
  const normalized = pathname.startsWith("#") ? pathname.slice(1) : pathname;
  let matchedItem: RtcAdminNavigationItem | null = null;
  let matchedLength = -1;
  for (const group of RTC_ADMIN_NAVIGATION) {
    for (const item of group.items) {
      const itemPath = buildRtcAdminNavigationPath(item.segment, prefix);
      if (isPathWithin(normalized, itemPath) && itemPath.length > matchedLength) {
        matchedItem = item;
        matchedLength = itemPath.length;
      }
    }
  }
  return matchedItem;
}
