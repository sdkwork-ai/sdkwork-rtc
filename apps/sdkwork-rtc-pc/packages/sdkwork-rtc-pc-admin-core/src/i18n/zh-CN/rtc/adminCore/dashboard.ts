/**
 * RTC admin domain copy (zh-CN) — `dashboard` capability fragment.
 *
 * Flat `admin.rtc.*` keys shared with the Cloud Router host catalog; every
 * key must also exist in the matching en/zh fragment (host merge enforces
 * en/zh key parity).
 */
export const adminRtcDashboardZh = {
  "admin.rtc.dashboard.title": "供应商健康总览",
  "admin.rtc.dashboard.statProfiles": "配置",
  "admin.rtc.dashboard.statActive": "启用",
  "admin.rtc.dashboard.statHealthy": "健康",
  "admin.rtc.dashboard.defaultProfile": "默认配置",
  "admin.rtc.dashboard.lastVerified": "上次验证：{{date}}",
  "admin.rtc.dashboard.verifyNow": "立即验证",
  "admin.rtc.dashboard.degradedCount": "{{count}} 个降级配置",
  "admin.rtc.dashboard.unhealthyCount": "{{count}} 个不健康配置",
  "admin.rtc.dashboard.capabilitiesTitle": "能力矩阵",
  "admin.rtc.dashboard.col.provider": "供应商",
  "admin.rtc.dashboard.col.status": "状态",
  "admin.rtc.dashboard.col.actions": "操作",
  "admin.rtc.dashboard.col.audio": "音频",
  "admin.rtc.dashboard.col.video": "视频",
  "admin.rtc.dashboard.col.live": "直播",
  "admin.rtc.dashboard.col.screenShare": "屏幕共享",
  "admin.rtc.dashboard.col.recording": "录制",
  "admin.rtc.dashboard.col.webhook": "Webhook",
  "admin.rtc.dashboard.col.activeQuery": "主动查询",
  "admin.rtc.overview.title": "运营总览",
  "admin.rtc.overview.subtitle": "当前租户实时运营快照与供应商接入就绪状态。",
  "admin.rtc.overview.quickSetup": "供应商配置向导",
  "admin.rtc.overview.quickRooms": "打开通话房间",
  "admin.rtc.overview.quickWebhooks": "Webhook 事件",
  "admin.rtc.overview.metric.rooms": "通话房间",
  "admin.rtc.overview.metric.roomsHint": "管理通话房间与测试房间",
  "admin.rtc.overview.metric.sessions": "实时会话",
  "admin.rtc.overview.metric.sessionsHint": "进行中 / 已加载会话数",
  "admin.rtc.overview.metric.artifacts": "录制文件",
  "admin.rtc.overview.metric.artifactsHint": "录制文件与 Drive 引用",
  "admin.rtc.overview.metric.quality": "质量监控",
  "admin.rtc.overview.metric.qualityHint": "质量采样与异常诊断",
  "admin.rtc.overview.metric.profiles": "供应商配置",
  "admin.rtc.overview.metric.profilesHint": "已启用配置 · {{count}} 个健康",
} as const;
