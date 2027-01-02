import { describe, expect, it, vi } from "vitest";

import type { RtcAppSdkClient } from "@sdkwork/rtc-pc-core";
import type { RtcActiveProviderProfile } from "../src/types/appApi";
import { MediaSessionService, ProviderProfileService } from "../src/services/rtcAppServices";

function providerProfile(
  overrides: Partial<RtcActiveProviderProfile> & Pick<RtcActiveProviderProfile, "id" | "provider">,
): RtcActiveProviderProfile {
  return {
    code: "default",
    name: overrides.provider,
    isDefault: false,
    priority: 100,
    environment: "production",
    region: null,
    providerAppId: `${overrides.provider}-app-id`,
    endpoint: null,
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
      supportedRegions: [],
      providerFeatures: {},
    },
    healthStatus: "healthy",
    ...overrides,
  };
}

describe("rtcAppServices", () => {
  it("forwards server-side media session list filters to the generated app SDK", async () => {
    const list = vi.fn(async () => ({
      items: [],
      pageInfo: { mode: "cursor" as const, nextCursor: "cursor-2", hasMore: true },
    }));
    const client = {
      rtcMediaSessions: {
        rtc: {
          mediaSessions: { list },
        },
      },
    } as unknown as RtcAppSdkClient;
    const service = new MediaSessionService(client);

    const result = await service.list({
      pageSize: 100,
      search: "room-1",
      status: "active",
      ownerUserId: "42",
      createdAfter: "2026-01-01T00:00:00.000Z",
    });

    expect(list).toHaveBeenCalledWith(
      expect.objectContaining({
        pageSize: 100,
        q: "room-1",
        status: "active",
        ownerUserId: "42",
        createdAfter: "2026-01-01T00:00:00.000Z",
      }),
    );
    expect(result.nextCursor).toBe("cursor-2");
  });

  it("resolves the provider profile bound to a media session instead of the global default", () => {
    const service = new ProviderProfileService({} as RtcAppSdkClient);
    const defaultProfile = providerProfile({
      id: "profile-default",
      provider: "volcengine",
      isDefault: true,
    });
    const sessionProfile = providerProfile({ id: "profile-tencent", provider: "tencent" });

    expect(
      service.resolveProfileForSession([defaultProfile, sessionProfile], "profile-tencent")?.provider,
    ).toBe("tencent");
    expect(
      service.resolveProfileForSession([defaultProfile, sessionProfile], "missing-profile"),
    ).toBeUndefined();
    expect(service.resolveProfileForSession([defaultProfile], null)?.id).toBe("profile-default");
  });

  it("skips seeded placeholder provider app ids when resolving profiles", () => {
    const service = new ProviderProfileService({} as RtcAppSdkClient);
    const placeholderDefault = providerProfile({
      id: "profile-placeholder",
      provider: "volcengine",
      isDefault: true,
      providerAppId: "builtin-volcengine-app-id",
    });
    const configured = providerProfile({
      id: "profile-configured",
      provider: "tencent",
      providerAppId: "1400000000",
    });

    expect(service.resolveDefaultProfile([placeholderDefault, configured])?.id).toBe(
      "profile-configured",
    );
    expect(
      service.resolveProfileForSession([placeholderDefault, configured], "profile-placeholder"),
    ).toBeUndefined();
  });
});
