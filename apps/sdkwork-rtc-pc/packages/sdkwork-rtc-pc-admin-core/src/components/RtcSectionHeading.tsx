import type { ReactNode } from "react";

export interface RtcSectionHeadingProps {
  title: string;
  description?: string;
  actions?: ReactNode;
}

/**
 * One-line section heading mirroring the storage center heading pattern:
 * compact title, divider, single-line description (full text in title),
 * and optional page actions on the trailing edge.
 */
export function RtcSectionHeading({
  title,
  description,
  actions,
}: RtcSectionHeadingProps) {
  return (
    <header className="rtc-section-heading">
      <div className="rtc-section-heading-main">
        <h1 className="rtc-section-heading-title">{title}</h1>
        {description ? (
          <>
            <span className="rtc-section-heading-divider" aria-hidden="true" />
            <p className="rtc-section-heading-description" title={description}>
              {description}
            </p>
          </>
        ) : null}
      </div>
      {actions ? <div className="rtc-section-heading-actions">{actions}</div> : null}
    </header>
  );
}
