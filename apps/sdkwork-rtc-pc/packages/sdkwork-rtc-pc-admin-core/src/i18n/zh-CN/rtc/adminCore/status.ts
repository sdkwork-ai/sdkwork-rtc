/**
 * RTC admin domain copy (zh-CN) — `status` capability fragment.
 *
 * Flat `admin.rtc.*` keys shared with the Cloud Router host catalog; every
 * key must also exist in the matching en/zh fragment (host merge enforces
 * en/zh key parity).
 */
export const adminRtcStatusZh = {
  "admin.rtc.status.active": "启用",
  "admin.rtc.status.archived": "已归档",
  "admin.rtc.status.disabled": "已停用",
  "admin.rtc.status.pending": "待处理",
  "admin.rtc.status.healthy": "健康",
  "admin.rtc.status.degraded": "降级",
  "admin.rtc.status.unhealthy": "异常",
  "admin.rtc.status.unknown": "未知",
  "admin.rtc.mode.audio": "音频",
  "admin.rtc.mode.video": "视频",
  "admin.rtc.mode.live": "直播",
  "admin.rtc.participantRole.host": "主持人",
  "admin.rtc.participantRole.guest": "嘉宾",
  "admin.rtc.participantRole.listener": "听众",
  "admin.rtc.participantState.joining": "加入中",
  "admin.rtc.participantState.joined": "已加入",
  "admin.rtc.participantState.left": "已离开",
  "admin.rtc.participantState.kicked": "已移出",
  "admin.rtc.participantState.timeout": "已超时",
} as const;
