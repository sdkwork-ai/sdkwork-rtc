import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import type { RtcMediaSession } from "../types/appApi";
import { createRtcMediaRuntime, type RtcMediaRuntimePort } from "../services/rtcMediaRuntime";
import type { RtcAppServices } from "../services/rtcAppServices";

export interface RtcRoomTestCallPageProps {
  services: RtcAppServices;
  roomId: string;
  participantId: string;
  peerParticipantId: string;
  displayName: string;
  autoJoin?: boolean;
  surface?: "pc" | "mobile";
  onParticipantIdChange: (value: string) => void;
  onBack?: () => void;
}

function isChineseLocale(): boolean {
  if (typeof navigator === "undefined") {
    return false;
  }
  return (navigator.language || "").toLowerCase().startsWith("zh");
}

function buildCopy() {
  if (isChineseLocale()) {
    return {
      title: "房间测试通话",
      roomId: "房间 ID",
      sessionId: "媒体会话",
      participantId: "本端参与者 ID",
      peerId: "对方参与者 ID",
      loading: "正在准备测试房间会话...",
      idle: "未加入",
      connected: "通话中",
      joining: "正在加入...",
      join: "加入测试通话",
      leave: "挂断并离开",
      muteAudio: "静音麦克风",
      unmuteAudio: "取消静音",
      muteVideo: "关闭摄像头",
      unmuteVideo: "开启摄像头",
      remotePlaceholder: "等待对方加入通话",
      localPlaceholder: "本地画面",
      hint: "请允许浏览器使用摄像头与麦克风权限。",
      back: "返回媒体会话",
      participantRequired: "参与者 ID 不能为空。",
      providerUnavailable: "请先在供应商管理中填写 App ID 并保存密钥，再重试测试通话。",
      joinFailed: "加入测试通话失败。",
      controlFailed: "媒体控制操作失败。",
      deviceLabel: "PC 端点",
      mobileLabel: "手机端点",
    };
  }
  return {
    title: "Room Test Call",
    roomId: "Room ID",
    sessionId: "Media Session",
    participantId: "Local Participant ID",
    peerId: "Peer Participant ID",
    loading: "Preparing the test room session...",
    idle: "Not joined",
    connected: "Connected",
    joining: "Joining...",
    join: "Join Test Call",
    leave: "Hang Up & Leave",
    muteAudio: "Mute Microphone",
    unmuteAudio: "Unmute Microphone",
    muteVideo: "Turn Camera Off",
    unmuteVideo: "Turn Camera On",
    remotePlaceholder: "Waiting for the peer to join the call",
    localPlaceholder: "Local preview",
    hint: "Allow camera and microphone access in the browser.",
    back: "Back to Media Sessions",
    participantRequired: "Participant ID is required.",
    providerUnavailable: "Configure a provider App ID and secret in Provider Management, then retry the test call.",
    joinFailed: "Failed to join the test call.",
    controlFailed: "Media control operation failed.",
    deviceLabel: "PC endpoint",
    mobileLabel: "Mobile endpoint",
  };
}

function createCommandIdempotencyKey(): string {
  const cryptoApi = globalThis.crypto;
  if (cryptoApi && typeof cryptoApi.randomUUID === "function") {
    return `rtc-room-test-${cryptoApi.randomUUID()}`;
  }
  return `rtc-room-test-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 10)}`;
}

/** Seeded provider rows carry placeholder App IDs until an operator configures them. */
function isPlaceholderProviderAppId(appId: string | undefined): boolean {
  const normalized = appId?.trim().toLowerCase() ?? "";
  return (
    normalized.length === 0 ||
    normalized.startsWith("seed-") ||
    normalized.startsWith("builtin-") ||
    normalized.startsWith("mock-")
  );
}

async function findActiveRoomMediaSession(
  services: RtcAppServices,
  roomId: string,
  providerProfileId: string,
): Promise<RtcMediaSession | null> {
  const matches: RtcMediaSession[] = [];
  for (const status of ["active", "preparing"] as const) {
    let cursor: string | undefined;
    for (let page = 0; page < 50; page += 1) {
      const response = await services.mediaSessions.list({
        pageSize: 200,
        cursor,
        search: roomId,
        status,
      });
      for (const session of response.items) {
        if (session.roomId !== roomId) {
          continue;
        }
        if (session.status !== status) {
          continue;
        }
        if (session.providerProfileId !== providerProfileId) {
          continue;
        }
        matches.push(session);
      }
      const next = response.nextCursor?.trim();
      if (!next) {
        break;
      }
      cursor = next;
    }
  }
  if (matches.length === 0) {
    return null;
  }
  matches.sort((left, right) => {
    const leftStarted = left.startedAt ? Date.parse(left.startedAt) : 0;
    const rightStarted = right.startedAt ? Date.parse(right.startedAt) : 0;
    if (rightStarted !== leftStarted) {
      return rightStarted - leftStarted;
    }
    return right.id.localeCompare(left.id);
  });
  return matches[0] ?? null;
}

async function resolveRoomMediaSession(
  services: RtcAppServices,
  roomId: string,
  providerProfileId: string,
): Promise<RtcMediaSession> {
  const existing = await findActiveRoomMediaSession(services, roomId, providerProfileId);
  if (existing) {
    return existing;
  }
  return services.mediaSessions.create(
    { roomId, mediaMode: "video", providerProfileId },
    { idempotencyKey: createCommandIdempotencyKey() },
  );
}

export function RtcRoomTestCallPage({
  services,
  roomId,
  participantId,
  peerParticipantId,
  displayName,
  autoJoin = false,
  surface = "mobile",
  onParticipantIdChange,
  onBack,
}: RtcRoomTestCallPageProps) {
  const copy = useMemo(() => buildCopy(), []);
  const runtimeFactory = useMemo(() => createRtcMediaRuntime, []);
  const [session, setSession] = useState<RtcMediaSession | null>(null);
  const [providerAppId, setProviderAppId] = useState<string | undefined>();
  const [providerKey, setProviderKey] = useState<string | undefined>();
  const [runtime, setRuntime] = useState<RtcMediaRuntimePort | null>(null);
  const [runtimeMessage, setRuntimeMessage] = useState<string | undefined>();
  const [loading, setLoading] = useState(true);
  const [joining, setJoining] = useState(false);
  const [connected, setConnected] = useState(false);
  const [audioMuted, setAudioMuted] = useState(false);
  const [videoMuted, setVideoMuted] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [reloadToken, setReloadToken] = useState(0);

  const localVideoRef = useRef<HTMLDivElement | null>(null);
  const remoteVideoRef = useRef<HTMLDivElement | null>(null);
  const runtimeRef = useRef<RtcMediaRuntimePort | null>(null);
  const joinInFlightRef = useRef(false);
  const autoJoinAttemptedRef = useRef(false);

  useEffect(() => {
    runtimeRef.current = runtime;
  }, [runtime]);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    setConnected(false);
    setAudioMuted(false);
    setVideoMuted(false);
    autoJoinAttemptedRef.current = false;
    const previousRuntime = runtimeRef.current;
    runtimeRef.current = null;
    if (previousRuntime) {
      void previousRuntime.leave().catch(() => undefined);
    }
    setRuntime(null);
    void (async () => {
      try {
        const profiles = await services.providerProfiles.listActive();
        const profile = services.providerProfiles.resolveDefaultProfile(profiles);
        const resolvedAppId = profile?.providerAppId?.trim();
        if (!profile || isPlaceholderProviderAppId(resolvedAppId)) {
          if (!cancelled) {
            setError(copy.providerUnavailable);
          }
          return;
        }
        const roomSession = await resolveRoomMediaSession(services, roomId, profile.id);
        if (cancelled) {
          return;
        }
        setProviderAppId(resolvedAppId);
        setProviderKey(profile.provider);
        setSession(roomSession);
        const mediaRuntime = await runtimeFactory();
        if (cancelled) {
          return;
        }
        setRuntime(mediaRuntime);
        setRuntimeMessage(mediaRuntime.getStatus().message);
      } catch (caught) {
        if (!cancelled) {
          const message = caught instanceof Error ? caught.message : copy.joinFailed;
          setError(message);
        }
      } finally {
        if (!cancelled) {
          setLoading(false);
        }
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [copy.joinFailed, copy.providerUnavailable, reloadToken, roomId, runtimeFactory, services]);

  useEffect(
    () => () => {
      const activeRuntime = runtimeRef.current;
      runtimeRef.current = null;
      void activeRuntime?.leave().catch(() => undefined);
    },
    [],
  );

  const handleJoin = useCallback(async () => {
    if (!session || !runtime || joinInFlightRef.current) {
      return;
    }
    const normalizedParticipantId = participantId.trim();
    if (!normalizedParticipantId) {
      setError(copy.participantRequired);
      return;
    }
    if (!providerAppId) {
      setError(copy.providerUnavailable);
      return;
    }
    joinInFlightRef.current = true;
    setJoining(true);
    setError(null);
    try {
      const token = await services.participantCredentials.issue(
        session.id,
        normalizedParticipantId,
        "join",
      );
      // Bind the preview containers before joining so provider bridges can
      // render local/remote video as soon as the tracks are published.
      await runtime.bindLocalVideoElement(localVideoRef.current);
      await runtime.bindRemoteVideoElement(peerParticipantId, remoteVideoRef.current);
      const status = await runtime.join({
        appId: providerAppId,
        sessionId: session.id,
        roomId: session.roomId,
        participantId: normalizedParticipantId,
        token,
        displayName,
        providerKey,
      });
      setRuntimeMessage(status.message);
      if (!status.connected) {
        setConnected(false);
        setError(status.message || copy.joinFailed);
        return;
      }
      setConnected(true);
      setAudioMuted(false);
      setVideoMuted(false);
      await runtime.bindLocalVideoElement(localVideoRef.current);
      await runtime.bindRemoteVideoElement(peerParticipantId, remoteVideoRef.current);
    } catch (caught) {
      setConnected(false);
      const message = caught instanceof Error ? caught.message : copy.joinFailed;
      setError(message);
    } finally {
      joinInFlightRef.current = false;
      setJoining(false);
    }
  }, [
    copy.joinFailed,
    copy.participantRequired,
    copy.providerUnavailable,
    displayName,
    participantId,
    peerParticipantId,
    providerAppId,
    providerKey,
    runtime,
    services.participantCredentials,
    session,
  ]);

  useEffect(() => {
    if (!autoJoin || autoJoinAttemptedRef.current) {
      return;
    }
    if (loading || !session || !runtime || !providerAppId) {
      return;
    }
    autoJoinAttemptedRef.current = true;
    void handleJoin();
  }, [autoJoin, handleJoin, loading, providerAppId, runtime, session]);

  const handleLeave = useCallback(async () => {
    const activeRuntime = runtime;
    if (!activeRuntime) {
      return;
    }
    setError(null);
    try {
      await activeRuntime.bindLocalVideoElement(null);
      await activeRuntime.bindRemoteVideoElement(null, null);
      await activeRuntime.leave();
      setRuntimeMessage(activeRuntime.getStatus().message);
    } catch (caught) {
      const message = caught instanceof Error ? caught.message : copy.controlFailed;
      setError(message);
    } finally {
      setConnected(false);
      setAudioMuted(false);
      setVideoMuted(false);
    }
  }, [copy.controlFailed, runtime]);

  const handleToggleAudio = useCallback(async () => {
    if (!runtime || !connected) {
      return;
    }
    const nextMuted = !audioMuted;
    setError(null);
    try {
      await runtime.muteAudio(nextMuted);
      setAudioMuted(nextMuted);
    } catch (caught) {
      const message = caught instanceof Error ? caught.message : copy.controlFailed;
      setError(message);
    }
  }, [audioMuted, connected, copy.controlFailed, runtime]);

  const handleToggleVideo = useCallback(async () => {
    if (!runtime || !connected) {
      return;
    }
    const nextMuted = !videoMuted;
    setError(null);
    try {
      await runtime.muteVideo(nextMuted);
      setVideoMuted(nextMuted);
      if (nextMuted) {
        await runtime.bindLocalVideoElement(null);
      } else {
        await runtime.bindLocalVideoElement(localVideoRef.current);
      }
    } catch (caught) {
      const message = caught instanceof Error ? caught.message : copy.controlFailed;
      setError(message);
    }
  }, [connected, copy.controlFailed, runtime, videoMuted]);

  return (
    <div className={`rtc-page rtc-room-call-page rtc-room-call-${surface}`}>
      <header className="rtc-room-call-header">
        <div>
          <h1>{copy.title}</h1>
          <p className="rtc-room-call-subtitle">
            <span>{surface === "mobile" ? copy.mobileLabel : copy.deviceLabel}</span>
            <span aria-hidden="true">·</span>
            <span>
              {copy.roomId}: <strong>{roomId}</strong>
            </span>
            {session ? (
              <>
                <span aria-hidden="true">·</span>
                <span>
                  {copy.sessionId}: <strong>{session.id}</strong>
                </span>
              </>
            ) : null}
          </p>
        </div>
        <div className="rtc-room-call-header-actions">
          <span
            className={`rtc-room-call-badge ${connected ? "is-connected" : "is-idle"}`}
            role="status"
          >
            {connected ? copy.connected : copy.idle}
          </span>
          {onBack ? (
            <button type="button" className="rtc-button-secondary" onClick={onBack}>
              {copy.back}
            </button>
          ) : null}
        </div>
      </header>

      {error ? (
        <div className="rtc-error" role="alert">
          {error}{" "}
          <button
            type="button"
            className="rtc-link-button"
            onClick={() => setReloadToken((value) => value + 1)}
          >
            {isChineseLocale() ? "重新加载房间" : "Reload room"}
          </button>
        </div>
      ) : null}

      {loading ? (
        <div className="rtc-room-call-loading" role="status">
          {copy.loading}
        </div>
      ) : (
        <>
          <div className="rtc-room-call-meta">
            <label>
              {copy.participantId}
              <input
                value={participantId}
                disabled={connected || joining}
                onChange={(event) => onParticipantIdChange(event.target.value)}
              />
            </label>
            <div className="rtc-room-call-peer">
              <span>{copy.peerId}</span>
              <strong>{peerParticipantId}</strong>
            </div>
          </div>

          <div className="rtc-room-call-stage">
            <div className="rtc-room-call-remote">
              <div ref={remoteVideoRef} className="rtc-room-call-video-surface" />
              {!connected ? (
                <div className="rtc-room-call-placeholder">
                  <strong>{copy.remotePlaceholder}</strong>
                  <span>{peerParticipantId}</span>
                </div>
              ) : null}
            </div>
            <div className="rtc-room-call-local">
              <div ref={localVideoRef} className="rtc-room-call-video-surface" />
              <span className="rtc-room-call-local-label">{copy.localPlaceholder}</span>
            </div>
          </div>

          {runtimeMessage ? <p className="rtc-runtime-message">{runtimeMessage}</p> : null}
          <p className="rtc-room-call-hint">{copy.hint}</p>

          <div className="rtc-room-call-controls">
            {connected ? (
              <>
                <button type="button" onClick={() => void handleToggleAudio()}>
                  {audioMuted ? copy.unmuteAudio : copy.muteAudio}
                </button>
                <button type="button" onClick={() => void handleToggleVideo()}>
                  {videoMuted ? copy.unmuteVideo : copy.muteVideo}
                </button>
                <button type="button" className="rtc-danger-button" onClick={() => void handleLeave()}>
                  {copy.leave}
                </button>
              </>
            ) : (
              <button
                type="button"
                className="primary"
                disabled={joining || !participantId.trim() || !providerAppId}
                onClick={() => void handleJoin()}
              >
                {joining ? copy.joining : copy.join}
              </button>
            )}
          </div>
        </>
      )}
    </div>
  );
}
