import { resolveRtcProviderBrand, rtcProviderBrandInk } from './rtc-provider-brand';

/**
 * Brand identity for an RTC provider row.
 *
 * Mirrors the storage center's provider brand tile: a 36px white rounded
 * square holding the vendor's mark in its own brand colour. Marks are inert
 * SVG paths from the CC0 `simple-icons` set (see
 * `apps/sdkwork-cloudrouter-pc/scripts/generate-provider-brand-icons.mjs --set
 * rtc`), so there is no per-row network request and no `<img>` failure mode.
 * Providers without a published mark fall back to their own monogram instead
 * of borrowing another vendor's logo.
 */
export type RtcProviderBrandTileProps = {
  providerKind: string;
  size?: 'sm' | 'md';
};

export function RtcProviderBrandTile({ providerKind, size = 'md' }: RtcProviderBrandTileProps) {
  const brand = resolveRtcProviderBrand(providerKind);
  const isBleed = brand.kind === 'brand' && brand.icon.bleed === true;
  const sizeClass = size === 'sm' ? 'rtc-provider-brand-tile-sm' : 'rtc-provider-brand-tile-md';

  if (brand.kind === 'brand') {
    return (
      <span
        aria-hidden="true"
        className={`rtc-provider-brand-tile ${sizeClass}${isBleed ? ' rtc-provider-brand-tile-bleed' : ''}`}
        data-rtc-provider-brand="brand"
        data-rtc-provider-kind={providerKind}
      >
        <svg
          className="rtc-provider-brand-glyph"
          fill="currentColor"
          role="presentation"
          style={{ color: rtcProviderBrandInk(brand.icon) }}
          viewBox="0 0 24 24"
          xmlns="http://www.w3.org/2000/svg"
        >
          <path d={brand.icon.path} />
        </svg>
      </span>
    );
  }

  return (
    <span
      aria-hidden="true"
      className={`rtc-provider-brand-tile ${sizeClass}`}
      data-rtc-provider-brand="monogram"
      data-rtc-provider-kind={providerKind}
    >
      <span className="rtc-provider-brand-monogram">{brand.monogram}</span>
    </span>
  );
}
