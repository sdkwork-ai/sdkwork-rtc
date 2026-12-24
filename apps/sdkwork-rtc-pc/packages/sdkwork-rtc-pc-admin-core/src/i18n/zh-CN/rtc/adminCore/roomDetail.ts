/**
 * RTC admin domain copy (zh-CN) — `roomDetail` capability fragment.
 *
 * Flat `admin.rtc.*` keys shared with the Cloud Router host catalog; every
 * key must also exist in the matching en/zh fragment (host merge enforces
 * en/zh key parity).
 */
export const adminRtcRoomDetailZh = {
  "admin.rtc.roomDetail.title": "通话房间详情",
  "admin.rtc.roomDetail.loading": "正在加载房间 {{id}}...",
  "admin.rtc.roomDetail.roomId": "房间 ID",
  "admin.rtc.roomDetail.titleLabel": "标题",
  "admin.rtc.roomDetail.owner": "所有者",
  "admin.rtc.roomDetail.organization": "组织",
  "admin.rtc.roomDetail.created": "创建时间",
  "admin.rtc.roomDetail.sessions": "房间会话（{{count}}）",
  "admin.rtc.roomDetail.loadingSessions": "正在加载会话...",
  "admin.rtc.roomDetail.noSessions": "该房间暂无媒体会话记录。",
  "admin.rtc.roomDetail.col.session": "会话",
  "admin.rtc.roomDetail.col.mode": "模式",
  "admin.rtc.roomDetail.col.status": "状态",
  "admin.rtc.roomDetail.col.started": "开始时间",
  "admin.rtc.roomDetail.col.duration": "时长",
  "admin.rtc.roomDetail.col.participants": "参与人数",
  "admin.rtc.roomDetail.col.actions": "操作",
  "admin.rtc.roomDetail.activeSessions": "该房间当前有 {{count}} 个进行中的会话。",
  "admin.rtc.roomDetail.testCallTitle": "测试通话",
  "admin.rtc.roomDetail.testCallDesc":
    "在 PC 打开本房间后，用手机扫描二维码即可加入同一房间进行视频通话测试。",
  "admin.rtc.roomDetail.pcChannel": "PC 端",
  "admin.rtc.roomDetail.pcOpen": "在 PC 打开房间",
  "admin.rtc.roomDetail.pcOpenHint": "在新标签页打开 RTC PC 端的房间测试通话页面，在 PC 端加入通话后即可用手机扫码加入。",
  "admin.rtc.roomDetail.mobileChannel": "手机端",
  "admin.rtc.roomDetail.mobileQrAlt": "手机扫码加入房间",
  "admin.rtc.roomDetail.qrGenerating": "二维码生成中...",
  "admin.rtc.roomDetail.qrFailed": "二维码生成失败，请复制下方的手机加入链接。",
  "admin.rtc.roomDetail.mobileScanHint": "使用手机相机或浏览器扫码，在手机端加入并与 PC 端视频通话。",
  "admin.rtc.roomDetail.mobileLink": "手机加入链接",
  "admin.rtc.roomDetail.copyMobileLink": "复制链接",
  "admin.rtc.roomDetail.copied": "已复制",
} as const;
