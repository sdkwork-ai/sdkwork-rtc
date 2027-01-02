import { beforeEach, describe, expect, it, vi } from "vitest";

const runtimeMocks = vi.hoisted(() => {
  const engine = {
    setLocalVideoPlayer: vi.fn(),
    setRemoteVideoPlayer: vi.fn(),
    play: vi.fn(async () => undefined),
    stop: vi.fn(),
  };
  const client = {
    supportsProviderExtension: vi.fn((key: string) => key === "volcengine.native-client"),
    unwrap: vi.fn(() => ({ engine })),
    join: vi.fn(async () => ({ sessionId: "media-1" })),
    leave: vi.fn(async () => ({})),
    publish: vi.fn(async () => ({ trackId: "track", kind: "audio", muted: false })),
    muteAudio: vi.fn(async () => ({ kind: "audio", muted: true })),
    muteVideo: vi.fn(async () => ({ kind: "video", muted: true })),
  };
  return { engine, client };
});

vi.mock("@sdkwork/rtc-sdk", () => ({
  getRtcProviderPackageByProviderKey: vi.fn((providerKey: string) =>
    providerKey === "unknown"
      ? undefined
      : {
          providerKey,
          runtimeBridgeStatus: providerKey === "agora" ? "reserved" : "reference-baseline",
        },
  ),
  installRtcProviderPackage: vi.fn(async () => ({})),
  createRtcProviderPackageLoader: vi.fn(() => () => undefined),
  RtcDriverManager: class {},
  RtcDataSource: class {
    async createClient() {
      return runtimeMocks.client;
    }
  },
}));

import { createRtcMediaRuntime } from "../src/services/rtcMediaRuntime";

function buildJoinInput() {
  return {
    appId: "provider-app-1",
    sessionId: "media-1",
    roomId: "room-1",
    participantId: "pc-room-1",
    token: "participant-token",
    displayName: "PC Tester",
    providerKey: "volcengine",
  };
}

describe("rtcMediaRuntime", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    runtimeMocks.client.join.mockResolvedValue({ sessionId: "media-1" });
  });

  it("joins a room, binds local and remote video, mutes and leaves", async () => {
    const runtime = await createRtcMediaRuntime();
    const status = await runtime.join(buildJoinInput());

    expect(status.connected).toBe(true);
    expect(runtimeMocks.client.join).toHaveBeenCalledWith(
      expect.objectContaining({
        sessionId: "media-1",
        roomId: "room-1",
        participantId: "pc-room-1",
        token: "participant-token",
      }),
    );
    expect(runtimeMocks.client.publish).toHaveBeenCalledTimes(2);

    const localElement = document.createElement("div");
    const remoteElement = document.createElement("div");
    await runtime.bindLocalVideoElement(localElement);
    await runtime.bindRemoteVideoElement("mobile-room-1", remoteElement);

    expect(runtimeMocks.engine.setLocalVideoPlayer).toHaveBeenCalledWith(
      0,
      expect.objectContaining({ renderDom: localElement }),
    );
    expect(runtimeMocks.engine.setRemoteVideoPlayer).toHaveBeenCalledWith(
      0,
      expect.objectContaining({ renderDom: remoteElement, userId: "mobile-room-1" }),
    );

    await runtime.muteAudio(true);
    await runtime.muteVideo(true);
    expect(runtimeMocks.client.muteAudio).toHaveBeenCalledWith(true);
    expect(runtimeMocks.client.muteVideo).toHaveBeenCalledWith(true);

    await runtime.leave();
    expect(runtimeMocks.client.leave).toHaveBeenCalledTimes(1);
    expect(runtime.getStatus().connected).toBe(false);
  });

  it("reports the provider failure instead of a disconnected join status", async () => {
    runtimeMocks.client.join.mockRejectedValueOnce(new Error("room join rejected"));
    const runtime = await createRtcMediaRuntime();
    const status = await runtime.join(buildJoinInput());

    expect(status.connected).toBe(false);
    expect(status.message).toContain("room join rejected");
    expect(runtimeMocks.client.leave).toHaveBeenCalledTimes(1);
  });

  it("rejects providers whose bundled runtime bridge is not implemented yet", async () => {
    const runtime = await createRtcMediaRuntime();
    const status = await runtime.join({ ...buildJoinInput(), providerKey: "agora" });

    expect(status.connected).toBe(false);
    expect(status.message).toContain("does not have a bundled Web media runtime");
    expect(runtimeMocks.client.join).not.toHaveBeenCalled();
  });

  it("fails closed with a clear error for an unknown provider package", async () => {
    const runtime = await createRtcMediaRuntime();
    const status = await runtime.join({ ...buildJoinInput(), providerKey: "unknown" });

    expect(status.connected).toBe(false);
    expect(status.message).toContain("Unknown RTC provider package");
    expect(runtimeMocks.client.join).not.toHaveBeenCalled();
  });
});
