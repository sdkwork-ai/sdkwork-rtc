import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { RtcActiveProviderProfile, RtcMediaSession } from "../src/types/appApi";
import type { RtcAppServices } from "../src/services/rtcAppServices";

const runtimeMock = vi.hoisted(() => ({
  join: vi.fn(),
  leave: vi.fn(async () => undefined),
  getStatus: vi.fn(() => ({
    connected: false,
    providerKey: "volcengine",
    message: "RTC media runtime is ready for credential-backed join.",
  })),
  bindLocalVideoElement: vi.fn(async () => undefined),
  bindRemoteVideoElement: vi.fn(async () => undefined),
  muteAudio: vi.fn(async () => undefined),
  muteVideo: vi.fn(async () => undefined),
}));

vi.mock("../src/services/rtcMediaRuntime", () => ({
  createRtcMediaRuntime: vi.fn(async () => runtimeMock),
}));

import { MediaSessionRoomPage } from "../src/pages/MediaSessionRoomPage";

const session: RtcMediaSession = {
  id: "media-1",
  roomId: "room-1",
  tenantId: "1",
  organizationId: "0",
  ownerUserId: "owner-1",
  mediaMode: "video",
  status: "active",
  providerProfileId: "profile-1",
  providerSessionId: "volcengine:media-1",
  participantCount: 0,
  maxConcurrentParticipants: 0,
  participants: [],
};

const profile: RtcActiveProviderProfile = {
  id: "profile-1",
  provider: "volcengine",
  code: "default",
  name: "Volcengine RTC",
  isDefault: true,
  priority: 0,
  environment: "production",
  region: "cn-beijing",
  providerAppId: "volcengine-app-id",
  endpoint: "wss://rtc.volcengine.local/session",
  capabilities: {
    audio: true,
    video: true,
    live: true,
    liveBroadcast: true,
    liveAudience: true,
    cdnRelay: false,
    screenShare: true,
    recording: true,
    webhook: true,
    activeQuery: true,
    maxParticipants: undefined,
    supportedRegions: ["cn-beijing"],
    providerFeatures: {},
  },
  healthStatus: "healthy",
};

function createServices(overrides?: {
  get?: ReturnType<typeof vi.fn>;
  listActive?: ReturnType<typeof vi.fn>;
  issue?: ReturnType<typeof vi.fn>;
}) {
  const get = overrides?.get ?? vi.fn(async () => session);
  const listActive = overrides?.listActive ?? vi.fn(async () => [profile]);
  const issue = overrides?.issue ?? vi.fn(async () => "participant-token");
  const services = {
    mediaSessions: { get },
    providerProfiles: {
      listActive,
      resolveProfileForSession: vi.fn(() => profile),
    },
    participantCredentials: { issue },
  };
  return {
    services: services as unknown as RtcAppServices,
    get,
    listActive,
    issue,
  };
}

function renderRoom(services: RtcAppServices) {
  return render(
    <MediaSessionRoomPage
      services={services}
      sessionId={session.id}
      participantId="local-1"
      displayName="Local User"
      onParticipantIdChange={vi.fn()}
    />,
  );
}

describe("MediaSessionRoomPage", () => {
  beforeEach(() => {
    runtimeMock.join.mockResolvedValue({
      connected: true,
      providerKey: "volcengine",
      message: "Joined media session through volcengine runtime.",
    });
    runtimeMock.leave.mockResolvedValue(undefined);
  });

  afterEach(() => {
    cleanup();
  });

  it("keeps a retry action visible when loading the media session fails", async () => {
    const get = vi
      .fn()
      .mockRejectedValueOnce(new Error("session lookup failed"))
      .mockResolvedValueOnce(session);
    const { services } = createServices({ get });
    renderRoom(services);

    expect(await screen.findByText("session lookup failed")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Retry" }));

    await waitFor(() => {
      expect(screen.getByRole("heading", { name: "room-1" })).toBeInTheDocument();
    });
    expect(get).toHaveBeenCalledTimes(2);
  });

  it("keeps the join panel and retry action visible after a join failure", async () => {
    runtimeMock.join.mockResolvedValueOnce({
      connected: false,
      providerKey: "agora",
      message: 'Provider "agora" does not have a bundled Web media runtime yet.',
    });
    const { services } = createServices();
    renderRoom(services);

    const joinButton = await screen.findByRole("button", { name: "Join Session" });
    fireEvent.click(joinButton);

    expect(await screen.findByRole("alert")).toHaveTextContent(
      'Provider "agora" does not have a bundled Web media runtime yet.',
    );
    expect(screen.getByRole("heading", { name: "room-1" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Join Session" })).toBeEnabled();
  });
});
