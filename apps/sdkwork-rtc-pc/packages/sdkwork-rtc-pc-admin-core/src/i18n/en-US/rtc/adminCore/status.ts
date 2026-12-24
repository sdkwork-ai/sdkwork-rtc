/**
 * RTC admin domain copy (en-US) — `status` capability fragment.
 *
 * Flat `admin.rtc.*` keys shared with the Cloud Router host catalog; every
 * key must also exist in the matching en/zh fragment (host merge enforces
 * en/zh key parity).
 */
export const adminRtcStatusEn = {
  "admin.rtc.status.active": "Active",
  "admin.rtc.status.archived": "Archived",
  "admin.rtc.status.disabled": "Disabled",
  "admin.rtc.status.pending": "Pending",
  "admin.rtc.status.healthy": "Healthy",
  "admin.rtc.status.degraded": "Degraded",
  "admin.rtc.status.unhealthy": "Unhealthy",
  "admin.rtc.status.unknown": "Unknown",
  "admin.rtc.mode.audio": "Audio",
  "admin.rtc.mode.video": "Video",
  "admin.rtc.mode.live": "Live",
  "admin.rtc.participantRole.host": "Host",
  "admin.rtc.participantRole.guest": "Guest",
  "admin.rtc.participantRole.listener": "Listener",
  "admin.rtc.participantState.joining": "Joining",
  "admin.rtc.participantState.joined": "Joined",
  "admin.rtc.participantState.left": "Left",
  "admin.rtc.participantState.kicked": "Removed",
  "admin.rtc.participantState.timeout": "Timed out",
} as const;
