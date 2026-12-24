import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { toDataURL } from "qrcode";

import type { Room } from "../types/room";
import type { RtcMediaSession } from "../types/mediaSession";
import { formatDateTime, formatDurationMs } from "../utils/format";

/**
 * Room detail — room facts plus the media sessions that ran in this room
 * (call history drill-down for the room-centric management view).
 */

export interface RoomDetailPanelProps {
  room: Room;
  sessions: RtcMediaSession[];
  sessionsLoading?: boolean;
  /** Shareable PC/mobile test-call links for this room. */
  testCallUrls?: {
    pcUrl: string;
    mobileUrl: string;
  };
  onSelectSession: (session: RtcMediaSession) => void;
  onBack: () => void;
}

export function RoomDetailPanel({
  room,
  sessions,
  sessionsLoading,
  testCallUrls,
  onSelectSession,
  onBack,
}: RoomDetailPanelProps) {
  const { t } = useTranslation();
  const activeSessions = sessions.filter((session) => session.status === "active");
  const [mobileQrDataUrl, setMobileQrDataUrl] = useState<string | null>(null);
  const [mobileQrFailed, setMobileQrFailed] = useState(false);
  const [copiedMobileLink, setCopiedMobileLink] = useState(false);

  useEffect(() => {
    let active = true;
    setMobileQrDataUrl(null);
    setMobileQrFailed(false);
    setCopiedMobileLink(false);
    if (!testCallUrls?.mobileUrl) {
      return () => {
        active = false;
      };
    }
    void toDataURL(testCallUrls.mobileUrl, { margin: 1, width: 220 })
      .then((url) => {
        if (active) setMobileQrDataUrl(url);
      })
      .catch(() => {
        if (active) {
          setMobileQrDataUrl(null);
          setMobileQrFailed(true);
        }
      });
    return () => {
      active = false;
    };
  }, [testCallUrls?.mobileUrl]);

  const copyMobileLink = useCallback(async () => {
    if (!testCallUrls?.mobileUrl || typeof navigator === "undefined" || !navigator.clipboard) {
      return;
    }
    try {
      await navigator.clipboard.writeText(testCallUrls.mobileUrl);
      setCopiedMobileLink(true);
      window.setTimeout(() => setCopiedMobileLink(false), 2000);
    } catch {
      setCopiedMobileLink(false);
    }
  }, [testCallUrls?.mobileUrl]);

  return (
    <div className="admin-card">
      <div className="admin-card-header">
        <h2>{t("admin.rtc.roomDetail.title", "Room Details")}</h2>
        <div className="admin-card-actions">
          <button type="button" onClick={onBack}>
            {t("admin.rtc.back", "Back")}
          </button>
        </div>
      </div>

      <div className="admin-detail-grid">
        <div className="admin-detail-item">
          <span className="admin-detail-label">{t("admin.rtc.roomDetail.roomId", "Room ID")}</span>
          <span className="admin-detail-value admin-detail-mono">{room.id}</span>
        </div>
        <div className="admin-detail-item">
          <span className="admin-detail-label">{t("admin.rtc.roomDetail.titleLabel", "Title")}</span>
          <span className="admin-detail-value">{room.title}</span>
        </div>
        <div className="admin-detail-item">
          <span className="admin-detail-label">{t("admin.rtc.status", "Status")}</span>
          <span className="admin-detail-value">
            <span className={`admin-badge admin-badge-status-${room.status}`}>
              {t(`admin.rtc.status.${room.status}`, room.status)}
            </span>
          </span>
        </div>
        <div className="admin-detail-item">
          <span className="admin-detail-label">{t("admin.rtc.roomDetail.owner", "Owner")}</span>
          <span className="admin-detail-value">{room.ownerUserId}</span>
        </div>
        <div className="admin-detail-item">
          <span className="admin-detail-label">
            {t("admin.rtc.roomDetail.organization", "Organization")}
          </span>
          <span className="admin-detail-value">{room.organizationId}</span>
        </div>
        <div className="admin-detail-item">
          <span className="admin-detail-label">
            {t("admin.rtc.roomDetail.created", "Created")}
          </span>
          <span className="admin-detail-value">{formatDateTime(room.createdAt)}</span>
        </div>
      </div>

      {testCallUrls && (
        <div className="admin-section room-test-call-section">
          <h3>{t("admin.rtc.roomDetail.testCallTitle", "测试通话")}</h3>
          <p className="admin-muted">
            {t(
              "admin.rtc.roomDetail.testCallDesc",
              "在 PC 打开本房间后，用手机扫描右侧二维码即可加入同一房间进行视频通话测试。",
            )}
          </p>
          <div className="room-test-call-grid">
            <div className="room-test-call-card">
              <h4>{t("admin.rtc.roomDetail.pcChannel", "PC 端")}</h4>
              <a
                className="room-test-call-open"
                href={testCallUrls.pcUrl}
                target="_blank"
                rel="noopener noreferrer"
              >
                {t("admin.rtc.roomDetail.pcOpen", "在 PC 打开房间")}
              </a>
              <p className="admin-muted">
                {t(
                  "admin.rtc.roomDetail.pcOpenHint",
                  "在新标签页打开 RTC PC 端的房间测试通话页面，在 PC 端加入通话后即可用手机扫码加入。",
                )}
              </p>
            </div>
            <div className="room-test-call-card">
              <h4>{t("admin.rtc.roomDetail.mobileChannel", "手机端")}</h4>
              <div className="room-test-call-qr">
                {mobileQrDataUrl ? (
                  <img
                    src={mobileQrDataUrl}
                    alt={t("admin.rtc.roomDetail.mobileQrAlt", "手机扫码加入房间")}
                    width={180}
                    height={180}
                  />
                ) : mobileQrFailed ? (
                  <span className="admin-muted">
                    {t(
                      "admin.rtc.roomDetail.qrFailed",
                      "二维码生成失败，请复制下方的手机加入链接。",
                    )}
                  </span>
                ) : (
                  <span className="admin-muted">
                    {t("admin.rtc.roomDetail.qrGenerating", "二维码生成中...")}
                  </span>
                )}
              </div>
              <p className="admin-muted">
                {t(
                  "admin.rtc.roomDetail.mobileScanHint",
                  "使用手机相机或浏览器扫码，在手机端加入并与 PC 端视频通话。",
                )}
              </p>
              <div className="room-test-call-link-row">
                <input
                  readOnly
                  value={testCallUrls.mobileUrl}
                  aria-label={t("admin.rtc.roomDetail.mobileLink", "手机加入链接")}
                  onFocus={(event) => event.currentTarget.select()}
                />
                <button type="button" onClick={() => void copyMobileLink()}>
                  {copiedMobileLink
                    ? t("admin.rtc.roomDetail.copied", "已复制")
                    : t("admin.rtc.roomDetail.copyMobileLink", "复制链接")}
                </button>
              </div>
            </div>
          </div>
        </div>
      )}

      <div className="admin-section">
        <h3>
          {t("admin.rtc.roomDetail.sessions", "Room Sessions ({{count}})", {
            count: sessions.length,
          })}
        </h3>
        {sessionsLoading ? (
          <p className="admin-muted">{t("admin.rtc.roomDetail.loadingSessions", "Loading sessions...")}</p>
        ) : sessions.length === 0 ? (
          <p className="admin-muted">
            {t("admin.rtc.roomDetail.noSessions", "No media sessions recorded in this room.")}
          </p>
        ) : (
          <div className="admin-table-wrapper">
            <table className="admin-table">
              <thead>
                <tr>
                  <th>{t("admin.rtc.roomDetail.col.session", "Session")}</th>
                  <th>{t("admin.rtc.roomDetail.col.mode", "Mode")}</th>
                  <th>{t("admin.rtc.roomDetail.col.status", "Status")}</th>
                  <th>{t("admin.rtc.roomDetail.col.started", "Started")}</th>
                  <th>{t("admin.rtc.roomDetail.col.duration", "Duration")}</th>
                  <th>{t("admin.rtc.roomDetail.col.participants", "Participants")}</th>
                  <th>{t("admin.rtc.roomDetail.col.actions", "Actions")}</th>
                </tr>
              </thead>
              <tbody>
                {sessions.map((session) => (
                  <tr key={session.id}>
                    <td className="admin-cell-primary">{session.id}</td>
                    <td>
                      <span className={`admin-badge admin-badge-mode-${session.mediaMode}`}>
                        {t(`admin.rtc.mode.${session.mediaMode}`, session.mediaMode)}
                      </span>
                    </td>
                    <td>
                      <span className={`admin-badge admin-badge-status-${session.status}`}>
                        {t(`admin.rtc.sessions.status.${session.status}`, session.status)}
                      </span>
                    </td>
                    <td>{formatDateTime(session.startedAt)}</td>
                    <td>{formatDurationMs(session.durationMs)}</td>
                    <td>{session.participantCount ?? 0}</td>
                    <td>
                      <button className="admin-action-btn" onClick={() => onSelectSession(session)}>
                        {t("admin.rtc.view", "View")}
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
        {activeSessions.length > 0 && (
          <p className="admin-muted">
            {t("admin.rtc.roomDetail.activeSessions", "{{count}} session(s) currently active in this room.", {
              count: activeSessions.length,
            })}
          </p>
        )}
      </div>
    </div>
  );
}
