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

const LOCAL_VIDEO_PLAYER_ID = "sdkwork-rtc-room-local-video-preview";
const REMOTE_VIDEO_PLAYER_ID = "sdkwork-rtc-room-remote-video-preview";
const VOLCENGINE_MAIN_STREAM_INDEX = 0;
const VOLCENGINE_RENDER_MODE_HIDDEN = 0;
const VOLCENGINE_NATIVE_CLIENT_EXTENSION_KEY = "volcengine.native-client";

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

export async function createRtcMediaRuntime(): Promise<RtcMediaRuntimePort> {
  let connected = false;
  let activeProviderKey = "volcengine";
  let message = "RTC media runtime is ready for credential-backed join.";
  let rtcClient: RtcClient | null = null;
  let localVideoElement: HTMLElement | null = null;
  let remoteVideoElement: HTMLElement | null = null;
  let remoteVideoUserId: string | null = null;
  let localVideoBound = false;
  let remoteVideoBound = false;

  const getVideoEngine = (client: RtcClient | null): VolcengineVideoEngine | undefined => {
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

  const unbindLocalVideo = async (): Promise<void> => {
    if (!localVideoBound) {
      return;
    }
    const engine = getVideoEngine(rtcClient);
    localVideoBound = false;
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
    const engine = getVideoEngine(rtcClient);
    const userId = remoteVideoUserId;
    remoteVideoBound = false;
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
    const engine = getVideoEngine(rtcClient);
    if (!engine) {
      localVideoBound = false;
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
    } catch {
      localVideoBound = false;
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
    const engine = getVideoEngine(rtcClient);
    if (!engine?.setRemoteVideoPlayer) {
      remoteVideoBound = false;
      return;
    }
    const userId = remoteVideoUserId;
    if (!userId || !remoteVideoElement) {
      await unbindRemoteVideo();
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
    } catch {
      remoteVideoBound = false;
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

  return {
    async join(input) {
      const providerKey = normalizeRtcProviderKey(input.providerKey);
      activeProviderKey = providerKey;
      try {
        if (rtcClient) {
          await unbindLocalVideo();
          await unbindRemoteVideo();
          await rtcClient.leave().catch(() => undefined);
          rtcClient = null;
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
        const dataSource = new rtcSdk.RtcDataSource({
          defaultProviderKey: providerKey,
          providerKey,
          driverManager,
          nativeConfig: {
            appId: input.appId,
            engineConfig: { env: "production" },
            roomConfig: { profile: "communication" },
            userExtraInfo: { displayName: input.displayName },
          },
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
        await publishDefaultLocalTracks(client, input.participantId);
        connected = true;
        message = `Joined media session through ${providerKey} runtime.`;
        await syncLocalVideoBinding();
        await syncRemoteVideoBinding();
        return { connected: true, providerKey, message };
      } catch (error) {
        await unbindLocalVideo();
        await unbindRemoteVideo();
        if (rtcClient) {
          await rtcClient.leave().catch(() => undefined);
        }
        rtcClient = null;
        connected = false;
        message =
          error instanceof Error
            ? error.message
            : "RTC media runtime is unavailable in this build.";
        return { connected: false, providerKey, message };
      }
    },
    async leave() {
      await unbindLocalVideo();
      await unbindRemoteVideo();
      if (rtcClient) {
        await rtcClient.leave().catch(() => undefined);
        rtcClient = null;
      }
      connected = false;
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
