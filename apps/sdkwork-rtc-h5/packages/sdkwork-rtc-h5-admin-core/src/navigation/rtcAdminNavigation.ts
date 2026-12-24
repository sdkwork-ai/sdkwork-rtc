/**
 * Canonical RTC admin navigation model.
 *
 * Both the standalone RTC PC/H5 admin shells and the Cloud Router admin
 * contribution derive their sidebar groups, menu labels, route records and top
 * section navigation from this single structure so the information architecture
 * cannot drift between hosts.
 *
 * Provider setup is intentionally one sidebar entry with internal section tabs:
 * the seven provider surfaces are steps of one delivery workflow, so splitting
 * them into seven permanent sidebar items buried the daily operations entries.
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

export interface RtcAdminProviderSection {
  readonly segment: string;
  readonly labelKey: string;
  /**
   * Additional routes grouped under this tab (advanced sub-pages opened from
   * the tab body). They keep the tab active without adding another tab.
   */
  readonly relatedSegments?: readonly string[];
}

/**
 * Ordered tabs rendered inside the consolidated provider management page.
 * The first entry is the landing tab; the rest are child route segments of
 * the single `providers` sidebar item.
 */
export const RTC_ADMIN_PROVIDER_SECTIONS: readonly RtcAdminProviderSection[] = [
  {
    segment: "providers",
    labelKey: "admin.rtc.providerTabs.catalog",
  },
  {
    segment: "provider-profiles",
    labelKey: "admin.rtc.providerTabs.configuration",
    relatedSegments: ["provider-routes"],
  },
  {
    segment: "provider-accounts",
    labelKey: "admin.rtc.providerTabs.accounts",
    relatedSegments: ["provider-applications", "provider-credentials"],
  },
];

/**
 * Routes that still belong to the single provider management sidebar entry.
 * The wizard is a focused flow launched from the page header, so it has no
 * tab but keeps the provider entry active.
 */
export const RTC_ADMIN_PROVIDER_CHILD_SEGMENTS: readonly string[] = [
  "provider-accounts",
  "provider-applications",
  "provider-credentials",
  "provider-profiles",
  "provider-routes",
  "wizard",
];

export interface RtcAdminNavigationItem {
  /** Route segment appended to the host admin prefix (`/admin` or `/admin/rtc`). */
  readonly segment: string;
  /** Flat i18n key resolved by the host catalog. */
  readonly labelKey: string;
  /** Semantic icon key mapped by each UI host. */
  readonly iconKey: RtcAdminNavigationIconKey;
  /**
   * Additional route segments that belong to this sidebar item even though
   * they are rendered as internal tabs instead of separate sidebar entries.
   */
  readonly childSegments?: readonly string[];
}

export interface RtcAdminNavigationGroup {
  readonly id: RtcAdminNavigationGroupId;
  readonly groupKey: string;
  readonly items: readonly RtcAdminNavigationItem[];
}

export const RTC_ADMIN_DEFAULT_SEGMENT = "dashboard";

/**
 * Menu planning follows the operations lifecycle of an RTC tenant:
 * overview -> live operations -> media & quality -> provider management ->
 * operations & delivery. Provider setup is a single entry whose internal tabs
 * cover catalog, account, application, credential, profile, route, and wizard.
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
        childSegments: RTC_ADMIN_PROVIDER_CHILD_SEGMENTS,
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

function navigationItemSegments(item: RtcAdminNavigationItem): readonly string[] {
  return [item.segment, ...(item.childSegments ?? [])];
}

export function resolveRtcAdminNavigationGroup(
  pathname: string,
  prefix = "/admin",
): RtcAdminNavigationGroupId {
  const normalized = pathname.startsWith("#") ? pathname.slice(1) : pathname;
  let matched: { id: RtcAdminNavigationGroupId; length: number } | null = null;
  for (const group of RTC_ADMIN_NAVIGATION) {
    for (const item of group.items) {
      for (const segment of navigationItemSegments(item)) {
        const itemPath = buildRtcAdminNavigationPath(segment, prefix);
        if (isPathWithin(normalized, itemPath) && (!matched || itemPath.length > matched.length)) {
          matched = { id: group.id, length: itemPath.length };
        }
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
      for (const segment of navigationItemSegments(item)) {
        const itemPath = buildRtcAdminNavigationPath(segment, prefix);
        if (isPathWithin(normalized, itemPath) && itemPath.length > matchedLength) {
          matchedItem = item;
          matchedLength = itemPath.length;
        }
      }
    }
  }
  return matchedItem;
}

export function isRtcAdminProviderRoute(
  pathname: string,
  prefix = "/admin",
): boolean {
  const normalized = pathname.startsWith("#") ? pathname.slice(1) : pathname;
  return RTC_ADMIN_PROVIDER_SECTIONS.some((section) => {
    const segments = [section.segment, ...(section.relatedSegments ?? [])];
    return segments.some((segment) =>
      isPathWithin(normalized, buildRtcAdminNavigationPath(segment, prefix)),
    );
  });
}

/** Resolves which provider tab owns the current workspace route. */
export function resolveRtcAdminProviderSection(
  pathname: string,
  prefix = "/admin",
): RtcAdminProviderSection | null {
  const normalized = pathname.startsWith("#") ? pathname.slice(1) : pathname;
  let matched: RtcAdminProviderSection | null = null;
  let matchedLength = -1;
  for (const section of RTC_ADMIN_PROVIDER_SECTIONS) {
    const segments = [section.segment, ...(section.relatedSegments ?? [])];
    for (const segment of segments) {
      const path = buildRtcAdminNavigationPath(segment, prefix);
      if (isPathWithin(normalized, path) && path.length > matchedLength) {
        matched = section;
        matchedLength = path.length;
      }
    }
  }
  return matched;
}
