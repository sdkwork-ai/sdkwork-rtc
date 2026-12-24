import type { RtcTestRoomCallTarget } from "../types/adminServices";

/**
 * Builds the shareable RTC surface URL for a test room.
 *
 * The RTC PC/H5 apps expose `/rtc/rooms/:roomId` via hash routing. Both ends
 * carry deterministic participant ids (`pc-<roomId>` / `mobile-<roomId>`) and
 * each other's id so the media runtime can bind the remote video stream.
 */
export function buildRtcRoomCallUrl(
  baseUrl: string,
  target: RtcTestRoomCallTarget,
): string {
  const trimmed = baseUrl.trim();
  const origin =
    trimmed.length === 0
      ? (typeof window !== "undefined" ? window.location.origin : "")
      : trimmed.startsWith("/") && typeof window !== "undefined"
        ? `${window.location.origin}${trimmed}`
        : trimmed;
  const normalizedBase = origin.replace(/\/+$/u, "");
  const params = new URLSearchParams({
    participantId: target.participantId,
    peerParticipantId: target.peerParticipantId,
  });
  if (target.autoJoin) {
    params.set("autoJoin", "1");
  }
  return `${normalizedBase}/#/rtc/rooms/${encodeURIComponent(target.roomId)}?${params.toString()}`;
}

export function buildRtcTestRoomCallTargets(roomId: string): {
  pc: RtcTestRoomCallTarget;
  mobile: RtcTestRoomCallTarget;
} {
  const pcParticipantId = `pc-${roomId}`;
  const mobileParticipantId = `mobile-${roomId}`;
  return {
    pc: {
      platform: "pc",
      roomId,
      participantId: pcParticipantId,
      peerParticipantId: mobileParticipantId,
      autoJoin: false,
    },
    mobile: {
      platform: "mobile",
      roomId,
      participantId: mobileParticipantId,
      peerParticipantId: pcParticipantId,
      autoJoin: true,
    },
  };
}

export function resolveRtcRoomCallUrl(
  services: { testRooms?: { resolveCallUrl(target: RtcTestRoomCallTarget): string } } | undefined,
  target: RtcTestRoomCallTarget,
): string {
  const resolved = services?.testRooms?.resolveCallUrl(target);
  if (resolved && resolved.trim().length > 0) {
    return resolved;
  }
  return buildRtcRoomCallUrl("", target);
}
