import type { RtcClient } from "@sdkwork/rtc-sdk";

import {
  importRtcProviderPackageModule,
  normalizeRtcProviderKey,
} from "./rtcProviderPackageImport";

export interface RtcMediaRuntimeJoinInput {
  appId: string;
  sessionId: string;
  roomId: string;
  participantId: string;
  token: string;
  displayName: string;
  providerKey?: string;
}

export interface RtcMediaRuntimeStatus {
  connected: boolean;
  providerKey: string;
  message?: string;
}

export interface RtcMediaRuntimePort {
  join(input: RtcMediaRuntimeJoinInput): Promise<RtcMediaRuntimeStatus>;
  leave(): Promise<void>;
  getStatus(): RtcMediaRuntimeStatus;
  bindLocalVideoElement(element: HTMLElement | null): Promise<void>;
  bindRemoteVideoElement(
    remoteUserId: string | null | undefined,
    element: HTMLElement | null,
  ): Promise<void>;
  muteAudio(muted: boolean): Promise<void>;
  muteVideo(muted: boolean): Promise<void>;
}

interface VolcengineVideoEngine {
  on?(event: string, handler: (event: unknown) => void): void;
  off?(event: string, handler?: (event: unknown) => void): void;
  subscribeStream?(userId: string, mediaType: number): Promise<void>;
  play?(userId?: string, mediaType?: unknown, streamIndex?: number, playerId?: string): Promise<void>;
  setLocalVideoPlayer(
    streamIndex: number,
    options?: {
      playerId?: string;
      renderDom?: HTMLElement;
      renderMode?: number;
    },
  ): HTMLVideoElement | undefined;
  setRemoteVideoPlayer?(
    streamIndex: number,
    options?: {
      userId?: string;
      playerId?: string;
      renderDom?: HTMLElement;
      renderMode?: number;
    },
  ): HTMLVideoElement | undefined;
  stop?(userId?: string, mediaType?: unknown, streamIndex?: number, playerId?: string): void;
}

interface VolcengineNativeClient {
  engine?: VolcengineVideoEngine;
}

interface TencentVideoConfig {
  view?: HTMLElement;
}

interface TencentTrtc {
  on?(event: string, handler: (event: unknown) => void): void;
  off?(event: string, handler?: (event: unknown) => void): void;
  startLocalVideo?(config?: TencentVideoConfig): Promise<void>;
  startRemoteVideo?(config: {
    userId: string;
    streamType: "main" | "sub";
    view?: HTMLElement | string | null;
  }): Promise<void>;
  stopRemoteVideo?(config: { userId: string; streamType?: "main" | "sub" }): Promise<void>;
}

interface TencentNativeClient {
  trtc?: TencentTrtc;
}

interface RemoteVideoAvailableEvent {
  userId?: unknown;
  streamType?: unknown;
}

interface RemoteStreamPublishedEvent {
  userId?: unknown;
  mediaType?: unknown;
}

const LOCAL_VIDEO_PLAYER_ID = "sdkwork-rtc-room-local-video-preview";
const REMOTE_VIDEO_PLAYER_ID = "sdkwork-rtc-room-remote-video-preview";
const VOLCENGINE_MAIN_STREAM_INDEX = 0;
const VOLCENGINE_RENDER_MODE_HIDDEN = 0;
const VOLCENGINE_NATIVE_CLIENT_EXTENSION_KEY = "volcengine.native-client";
const TENCENT_NATIVE_CLIENT_EXTENSION_KEY = "tencent.native-client";
const VOLCENGINE_MEDIA_TYPE_AUDIO_AND_VIDEO = 3;
const VOLCENGINE_MEDIA_TYPE_VIDEO = 2;
const VOLCENGINE_EVENT_USER_PUBLISH_STREAM = "onUserPublishStream";
const TENCENT_EVENT_REMOTE_VIDEO_AVAILABLE = "remote-video-available";
const SUPPORTED_WEB_RUNTIME_PROVIDERS = new Set(["volcengine", "tencent"]);

async function publishDefaultLocalTracks(client: RtcClient, participantId: string): Promise<void> {
  await client.publish({
    trackId: `${participantId}:audio`,
    kind: "audio",
  });
  await client.publish({
    trackId: `${participantId}:video`,
    kind: "video",
  });
}

function readStringField(value: unknown, key: string): string | undefined {
  if (!value || typeof value !== "object") {
    return undefined;
  }
  const field = (value as Record<string, unknown>)[key];
  return typeof field === "string" && field.trim().length > 0 ? field.trim() : undefined;
}

function readNumberField(value: unknown, key: string): number | undefined {
  if (!value || typeof value !== "object") {
    return undefined;
  }
  const field = (value as Record<string, unknown>)[key];
  return typeof field === "number" ? field : undefined;
}

export async function createRtcMediaRuntime(): Promise<RtcMediaRuntimePort> {
  let connected = false;
  let activeProviderKey = "volcengine";
  let message = "RTC media runtime is ready for credential-backed join.";
  let rtcClient: RtcClient | null = null;
  let localVideoElement: HTMLElement | null = null;
  let remoteVideoElement: HTMLElement | null = null;
  let remoteVideoUserId: string | null = null;
  let localVideoBound = false;
  let localVideoBoundElement: HTMLElement | null = null;
  let remoteVideoBound = false;
  let remoteVideoBoundUserId: string | null = null;
  let remoteVideoBoundElement: HTMLElement | null = null;
  let tencentTrtc: TencentTrtc | null = null;
  let tencentRemoteVideoHandler: ((event: unknown) => void) | null = null;
  let tencentRemoteStreamType: "main" | "sub" = "main";
  let volcengineRemoteStreamHandler: ((event: unknown) => void) | null = null;
  let volcengineEngine: VolcengineVideoEngine | null = null;

  const getVolcengineEngine = (client: RtcClient | null): VolcengineVideoEngine | undefined => {
    try {
      if (!client?.supportsProviderExtension(VOLCENGINE_NATIVE_CLIENT_EXTENSION_KEY)) {
        return undefined;
      }
      const nativeClient = client.unwrap() as VolcengineNativeClient | undefined;
      return nativeClient?.engine;
    } catch {
      return undefined;
    }
  };

  const getTencentTrtc = (client: RtcClient | null): TencentTrtc | undefined => {
    try {
      if (!client?.supportsProviderExtension(TENCENT_NATIVE_CLIENT_EXTENSION_KEY)) {
        return undefined;
      }
      const nativeClient = client.unwrap() as TencentNativeClient | undefined;
      return nativeClient?.trtc;
    } catch {
      return undefined;
    }
  };

  const detachProviderListeners = (): void => {
    if (volcengineEngine && volcengineRemoteStreamHandler) {
      try {
        volcengineEngine.off?.(VOLCENGINE_EVENT_USER_PUBLISH_STREAM, volcengineRemoteStreamHandler);
      } catch {
        // Listener teardown is best-effort; leave must continue.
      }
    }
    volcengineEngine = null;
    volcengineRemoteStreamHandler = null;
    if (tencentTrtc && tencentRemoteVideoHandler) {
      try {
        tencentTrtc.off?.(TENCENT_EVENT_REMOTE_VIDEO_AVAILABLE, tencentRemoteVideoHandler);
      } catch {
        // Listener teardown is best-effort; leave must continue.
      }
    }
    tencentTrtc = null;
    tencentRemoteVideoHandler = null;
    tencentRemoteStreamType = "main";
  };

  const unbindLocalVideo = async (): Promise<void> => {
    if (!localVideoBound) {
      return;
    }
    localVideoBound = false;
    localVideoBoundElement = null;
    if (tencentTrtc) {
      // The Tencent Web bridge stops local video through muteVideo/leave.
      return;
    }
    const engine = getVolcengineEngine(rtcClient);
    if (!engine) {
      return;
    }
    try {
      engine.stop?.(
        undefined,
        undefined,
        VOLCENGINE_MAIN_STREAM_INDEX,
        LOCAL_VIDEO_PLAYER_ID,
      );
    } catch {
      // Local preview teardown is best-effort; leave must continue.
    }
    try {
      engine.setLocalVideoPlayer(VOLCENGINE_MAIN_STREAM_INDEX, {
        playerId: LOCAL_VIDEO_PLAYER_ID,
      });
    } catch {
      // Local preview teardown is best-effort; leave must continue.
    }
  };

  const unbindRemoteVideo = async (): Promise<void> => {
    if (!remoteVideoBound) {
      return;
    }
    const userId = remoteVideoBoundUserId ?? remoteVideoUserId;
    remoteVideoBound = false;
    remoteVideoBoundUserId = null;
    remoteVideoBoundElement = null;
    if (tencentTrtc) {
      if (userId && tencentTrtc.stopRemoteVideo) {
        try {
          await tencentTrtc.stopRemoteVideo({ userId, streamType: tencentRemoteStreamType });
        } catch {
          // Remote preview teardown is best-effort; leave must continue.
        }
      }
      return;
    }
    const engine = getVolcengineEngine(rtcClient);
    if (!engine) {
      return;
    }
    try {
      engine.stop?.(
        userId ?? undefined,
        undefined,
        VOLCENGINE_MAIN_STREAM_INDEX,
        REMOTE_VIDEO_PLAYER_ID,
      );
    } catch {
      // Remote preview teardown is best-effort; leave must continue.
    }
    try {
      engine.setRemoteVideoPlayer?.(VOLCENGINE_MAIN_STREAM_INDEX, {
        userId: userId ?? undefined,
        playerId: REMOTE_VIDEO_PLAYER_ID,
      });
    } catch {
      // Remote preview teardown is best-effort; leave must continue.
    }
  };

  const syncLocalVideoBinding = async (): Promise<void> => {
    if (tencentTrtc) {
      if (!localVideoElement) {
        localVideoBound = false;
        localVideoBoundElement = null;
        return;
      }
      if (localVideoBound && localVideoBoundElement === localVideoElement) {
        return;
      }
      try {
        await tencentTrtc.startLocalVideo?.({ view: localVideoElement });
        localVideoBound = true;
        localVideoBoundElement = localVideoElement;
      } catch {
        localVideoBound = false;
        localVideoBoundElement = null;
      }
      return;
    }
    const engine = getVolcengineEngine(rtcClient);
    if (!engine) {
      localVideoBound = false;
      localVideoBoundElement = null;
      return;
    }
    if (!localVideoElement) {
      await unbindLocalVideo();
      return;
    }
    try {
      engine.setLocalVideoPlayer(VOLCENGINE_MAIN_STREAM_INDEX, {
        playerId: LOCAL_VIDEO_PLAYER_ID,
        renderDom: localVideoElement,
        renderMode: VOLCENGINE_RENDER_MODE_HIDDEN,
      });
      localVideoBound = true;
      localVideoBoundElement = localVideoElement;
    } catch {
      localVideoBound = false;
      localVideoBoundElement = null;
      return;
    }
    try {
      await engine.play?.(
        undefined,
        undefined,
        VOLCENGINE_MAIN_STREAM_INDEX,
        LOCAL_VIDEO_PLAYER_ID,
      );
    } catch {
      // Local preview playback is best-effort; call join must continue.
    }
  };

  const syncRemoteVideoBinding = async (): Promise<void> => {
    if (tencentTrtc) {
      const userId = remoteVideoUserId;
      if (!userId || !remoteVideoElement) {
        await unbindRemoteVideo();
        return;
      }
      if (
        remoteVideoBound &&
        remoteVideoBoundUserId === userId &&
        remoteVideoBoundElement === remoteVideoElement
      ) {
        return;
      }
      try {
        await unbindRemoteVideo();
        await tencentTrtc.startRemoteVideo?.({
          userId,
          streamType: tencentRemoteStreamType,
          view: remoteVideoElement,
        });
        remoteVideoBound = true;
        remoteVideoBoundUserId = userId;
        remoteVideoBoundElement = remoteVideoElement;
      } catch {
        remoteVideoBound = false;
        remoteVideoBoundUserId = null;
        remoteVideoBoundElement = null;
      }
      return;
    }
    const engine = getVolcengineEngine(rtcClient);
    if (!engine?.setRemoteVideoPlayer) {
      remoteVideoBound = false;
      remoteVideoBoundUserId = null;
      remoteVideoBoundElement = null;
      return;
    }
    const userId = remoteVideoUserId;
    if (!userId || !remoteVideoElement) {
      await unbindRemoteVideo();
      return;
    }
    if (
      remoteVideoBound &&
      remoteVideoBoundUserId === userId &&
      remoteVideoBoundElement === remoteVideoElement
    ) {
      return;
    }
    try {
      engine.setRemoteVideoPlayer(VOLCENGINE_MAIN_STREAM_INDEX, {
        userId,
        playerId: REMOTE_VIDEO_PLAYER_ID,
        renderDom: remoteVideoElement,
        renderMode: VOLCENGINE_RENDER_MODE_HIDDEN,
      });
      remoteVideoBound = true;
      remoteVideoBoundUserId = userId;
      remoteVideoBoundElement = remoteVideoElement;
    } catch {
      remoteVideoBound = false;
      remoteVideoBoundUserId = null;
      remoteVideoBoundElement = null;
      return;
    }
    try {
      await engine.play?.(
        userId,
        undefined,
        VOLCENGINE_MAIN_STREAM_INDEX,
        REMOTE_VIDEO_PLAYER_ID,
      );
    } catch {
      // Remote playback is best-effort; call join must continue.
    }
  };

  const attachProviderListeners = (providerKey: string): void => {
    detachProviderListeners();
    if (providerKey === "tencent") {
      const trtc = getTencentTrtc(rtcClient);
      if (!trtc) {
        return;
      }
      tencentTrtc = trtc;
      tencentRemoteVideoHandler = (event: unknown) => {
        const eventUserId = readStringField(event, "userId");
        if (!eventUserId) {
          return;
        }
        if (remoteVideoUserId && eventUserId !== remoteVideoUserId) {
          return;
        }
        if (!remoteVideoUserId) {
          remoteVideoUserId = eventUserId;
        }
        const streamType = readStringField(event, "streamType");
        tencentRemoteStreamType = streamType === "sub" ? "sub" : "main";
        void syncRemoteVideoBinding();
      };
      trtc.on?.(TENCENT_EVENT_REMOTE_VIDEO_AVAILABLE, tencentRemoteVideoHandler);
      return;
    }
    if (providerKey === "volcengine") {
      const engine = getVolcengineEngine(rtcClient);
      if (!engine) {
        return;
      }
      volcengineEngine = engine;
      volcengineRemoteStreamHandler = (event: unknown) => {
        const eventUserId = readStringField(event, "userId");
        const mediaType = readNumberField(event, "mediaType");
        if (!eventUserId) {
          return;
        }
        if (remoteVideoUserId && eventUserId !== remoteVideoUserId) {
          return;
        }
        if (
          mediaType !== undefined &&
          mediaType !== VOLCENGINE_MEDIA_TYPE_VIDEO &&
          mediaType !== VOLCENGINE_MEDIA_TYPE_AUDIO_AND_VIDEO
        ) {
          return;
        }
        if (!remoteVideoUserId) {
          remoteVideoUserId = eventUserId;
        }
        if (mediaType !== undefined) {
          void engine
            .subscribeStream?.(eventUserId, mediaType)
            .catch(() => undefined);
        }
        void syncRemoteVideoBinding();
      };
      engine.on?.(VOLCENGINE_EVENT_USER_PUBLISH_STREAM, volcengineRemoteStreamHandler);
    }
  };

  const resetState = async (): Promise<void> => {
    detachProviderListeners();
    await unbindLocalVideo();
    await unbindRemoteVideo();
    if (rtcClient) {
      await rtcClient.leave().catch(() => undefined);
    }
    rtcClient = null;
    tencentTrtc = null;
    connected = false;
  };

  return {
    async join(input) {
      const providerKey = normalizeRtcProviderKey(input.providerKey);
      activeProviderKey = providerKey;
      try {
        await resetState();
        if (!SUPPORTED_WEB_RUNTIME_PROVIDERS.has(providerKey)) {
          const unsupportedMessage = `Provider "${providerKey}" does not have a bundled Web media runtime yet. Use Tencent RTC or Volcengine RTC for video rooms.`;
          connected = false;
          message = unsupportedMessage;
          return { connected: false, providerKey, message };
        }
        const rtcSdk = await import("@sdkwork/rtc-sdk");
        const packageEntry = rtcSdk.getRtcProviderPackageByProviderKey(providerKey);
        if (!packageEntry) {
          throw new Error(`Unknown RTC provider package: ${providerKey}`);
        }
        const driverManager = await rtcSdk.installRtcProviderPackage(
          new rtcSdk.RtcDriverManager(),
          { providerKey },
          rtcSdk.createRtcProviderPackageLoader(async (_packageIdentity, entry) =>
            importRtcProviderPackageModule(entry),
          ),
        );
        const nativeConfig =
          providerKey === "tencent"
            ? {
                sdkAppId: input.appId,
                userSig: input.token,
                ...(localVideoElement ? { video: { view: localVideoElement } } : {}),
              }
            : {
                appId: input.appId,
                engineConfig: {},
                roomConfig: {
                  isAutoPublish: false,
                  isAutoSubscribeAudio: true,
                  isAutoSubscribeVideo: true,
                },
                userExtraInfo: { displayName: input.displayName },
              };
        const dataSource = new rtcSdk.RtcDataSource({
          defaultProviderKey: providerKey,
          providerKey,
          driverManager,
          nativeConfig,
        });
        const client = await dataSource.createClient({ providerKey });
        rtcClient = client;
        await client.join({
          sessionId: input.sessionId,
          roomId: input.roomId,
          participantId: input.participantId,
          token: input.token,
          metadata: { rtcMode: "video" },
        });
        attachProviderListeners(providerKey);
        if (providerKey === "tencent" && localVideoElement) {
          localVideoBound = true;
          localVideoBoundElement = localVideoElement;
        }
        await publishDefaultLocalTracks(client, input.participantId);
        connected = true;
        message = `Joined media session through ${providerKey} runtime.`;
        await syncLocalVideoBinding();
        await syncRemoteVideoBinding();
        return { connected: true, providerKey, message };
      } catch (error) {
        await resetState();
        message =
          error instanceof Error
            ? error.message
            : "RTC media runtime is unavailable in this build.";
        return { connected: false, providerKey, message };
      }
    },
    async leave() {
      await resetState();
      message = "Left media session.";
    },
    getStatus() {
      return { connected, providerKey: activeProviderKey, message };
    },
    async bindLocalVideoElement(element) {
      localVideoElement = element;
      await syncLocalVideoBinding();
    },
    async bindRemoteVideoElement(remoteUserId, element) {
      remoteVideoUserId = remoteUserId?.trim() || null;
      remoteVideoElement = element;
      await syncRemoteVideoBinding();
    },
    async muteAudio(muted) {
      if (!rtcClient) {
        throw new Error("RTC media runtime is not joined.");
      }
      await rtcClient.muteAudio(muted);
    },
    async muteVideo(muted) {
      if (!rtcClient) {
        throw new Error("RTC media runtime is not joined.");
      }
      await rtcClient.muteVideo(muted);
    },
  };
}
