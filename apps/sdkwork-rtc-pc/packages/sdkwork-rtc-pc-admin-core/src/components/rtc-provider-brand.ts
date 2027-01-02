import {
  RTC_PROVIDER_BRAND_ICONS,
  type RtcProviderBrandIcon,
} from './rtc-provider-brand-icons.generated';

/**
 * Brand identity for an RTC provider, resolved from its wire `providerKind`.
 *
 * Two outcomes exist and must stay distinguishable:
 *
 * - `brand`    the vendor publishes a vector mark (Agora, Alibaba Cloud,
 *              Huawei Cloud, Baidu, Zoom, Twilio, Amazon Chime, Azure
 *              Communication Services, Jitsi, LiveKit); the tile draws it in
 *              the brand colour.
 * - `monogram` the vendor has no mark in the CC0 icon set (Tencent Cloud
 *              TRTC, Volcengine, NetEase Yunxin, ZEGO, RongCloud, 100ms,
 *              Daily); borrowing an unrelated logo would be a false claim, so
 *              each gets its own deterministic monogram.
 *
 * Pure data + logic, no React: the tile component renders the result and the
 * rules are testable without a DOM.
 */
const BRAND_ICONS: Readonly<Record<string, RtcProviderBrandIcon>> = RTC_PROVIDER_BRAND_ICONS;

/**
 * Initials for vendors without a mark. Curated rather than derived, because
 * the provider codes do not read well as initials: `100ms` starts with a
 * digit and `aws-chime-sdk` would derive "AC".
 */
const KIND_MONOGRAMS: Readonly<Record<string, string>> = {
  tencent: 'TC',
  volcengine: 'VE',
  netease: 'NE',
  zego: 'ZG',
  rongcloud: 'RC',
  '100ms': 'HM',
  daily: 'DY',
};

export type ResolvedRtcProviderBrand =
  | { kind: 'brand'; icon: RtcProviderBrandIcon }
  | { kind: 'monogram'; monogram: string };

export function resolveRtcProviderBrand(providerKind: string): ResolvedRtcProviderBrand {
  const raw = providerKind.trim().toLowerCase();
  const icon = BRAND_ICONS[raw];
  if (icon) {
    return { kind: 'brand', icon };
  }
  return { kind: 'monogram', monogram: rtcProviderMonogram(raw) };
}

/** Monogram for a provider kind: curated when known, derived from its segments otherwise. */
export function rtcProviderMonogram(providerKind: string): string {
  const normalized = providerKind.trim().toLowerCase();
  const curated = KIND_MONOGRAMS[normalized];
  if (curated) {
    return curated;
  }
  const segments = normalized
    .split(/[^a-z0-9]+/i)
    .map((segment) => segment.trim())
    .filter(Boolean);
  const first = segments[0];
  if (!first) {
    return '?';
  }
  if (segments.length === 1) {
    return first.slice(0, 2).toUpperCase();
  }
  return segments
    .slice(0, 2)
    .map((segment) => segment.slice(0, 1))
    .join('')
    .toUpperCase();
}

/** The colour the mark is drawn in: brand colour, or the legible-on-white ink. */
export function rtcProviderBrandInk(icon: RtcProviderBrandIcon): string {
  return `#${icon.ink ?? icon.hex}`;
}

/** Kinds that ship an embedded mark. */
export function rtcProviderBrandKinds(): string[] {
  return Object.keys(BRAND_ICONS);
}
