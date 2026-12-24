import { useEffect, useMemo, useState } from "react";
import { useLocation } from "react-router-dom";
import { AppLayout } from "@sdkwork/rtc-h5-shell";
import {
  MediaSessionRoomPage,
  MediaSessionsPage,
  RtcRoomTestCallPage,
  createRtcMediaWorkspaceManifest,
} from "@sdkwork/rtc-h5-rtc";
import { RtcCallPage } from "@sdkwork/rtc-h5-call";
import { readRtcIamSessionTokens, toRtcAppSession } from "@sdkwork/rtc-h5-core";

import { createAppServices } from "./bootstrap/appServices";
import { resolveEnvironment } from "./bootstrap/environment";

interface RtcAppProps {
  route: string;
}

function buildRoomParticipantId(prefix: "pc" | "mobile", roomId: string): string {
  let hash = 0x811c9dc5;
  for (let index = 0; index < roomId.length; index += 1) {
    hash ^= roomId.charCodeAt(index);
    hash = Math.imul(hash, 0x01000193) >>> 0;
  }
  return `${prefix}-${hash.toString(16).padStart(8, "0")}`;
}

function parseMediaSessionRoute(route: string): string | null {
  const match = route.match(/^\/rtc\/media-sessions\/([^/]+)$/u);
  return match?.[1] ?? null;
}

function parseRoomCallRoute(route: string): string | null {
  const match = route.match(/^\/rtc\/rooms\/([^/]+)$/u);
  if (!match?.[1]) {
    return null;
  }
  try {
    return decodeURIComponent(match[1]);
  } catch {
    return match[1];
  }
}

function parseCallRoute(route: string): "video" | "voice" | null {
  const match = route.match(/^\/rtc\/calls\/(video|voice)$/u);
  return (match?.[1] as "video" | "voice" | undefined) ?? null;
}

export function RtcApp({ route }: RtcAppProps) {
  const location = useLocation();
  const services = useMemo(() => createAppServices(), []);
  const environment = useMemo(() => resolveEnvironment(), []);
  const workspace = useMemo(() => createRtcMediaWorkspaceManifest(), []);
  const session = useMemo(() => toRtcAppSession(readRtcIamSessionTokens()), []);
  const [participantId, setParticipantId] = useState(session?.userId ?? "user");

  const sessionId = parseMediaSessionRoute(route);
  const roomCallId = parseRoomCallRoute(route);
  const searchParams = useMemo(() => new URLSearchParams(location.search), [location.search]);
  const requestedRoomParticipantId = searchParams.get("participantId")?.trim() ?? "";
  const [roomParticipantId, setRoomParticipantId] = useState(requestedRoomParticipantId);
  useEffect(() => {
    if (roomCallId) {
      setRoomParticipantId(requestedRoomParticipantId || buildRoomParticipantId("mobile", roomCallId));
    }
  }, [requestedRoomParticipantId, roomCallId]);
  const callType = parseCallRoute(route);
  const activePath = route.startsWith("/rtc") ? route : workspace.routePath;

  const renderRoute = () => {
    // Demo call surface: real signaling is injected by the host application
    // (IM H5 adapter implements RtcCallSignalingPort). Without signaling the
    // page is fail-closed and shows the typed unavailable state.
    if (callType) {
      return (
        <RtcCallPage
          type={callType}
          targetName={session?.userId ?? "Demo User"}
          onExit={() => {
            window.location.hash = "#/rtc/media-sessions";
          }}
        />
      );
    }

    if (roomCallId) {
      const participant = roomParticipantId || requestedRoomParticipantId || buildRoomParticipantId("mobile", roomCallId);
      const peerParticipant =
        searchParams.get("peerParticipantId")?.trim() || buildRoomParticipantId("pc", roomCallId);
      const autoJoin = searchParams.get("autoJoin") === "1";
      return (
        <RtcRoomTestCallPage
          services={services}
          roomId={roomCallId}
          participantId={participant}
          peerParticipantId={peerParticipant}
          displayName={session?.userId ?? participant}
          autoJoin={autoJoin}
          surface="mobile"
          onParticipantIdChange={setRoomParticipantId}
          onBack={() => {
            window.location.hash = "#/rtc/media-sessions";
          }}
        />
      );
    }

    if (sessionId) {
      return (
        <MediaSessionRoomPage
          services={services}
          sessionId={sessionId}
          participantId={participantId}
          displayName={session?.userId ?? participantId}
          onParticipantIdChange={setParticipantId}
        />
      );
    }

    if (route === "/rtc/media-sessions" || route === workspace.routePath) {
      return (
        <MediaSessionsPage
          services={services}
          defaultMediaMode={environment.defaultMediaMode}
          onOpenSession={(id) => {
            window.location.hash = `#/rtc/media-sessions/${id}`;
          }}
        />
      );
    }

    return (
      <div>
        <h2>Page Not Found</h2>
        <p>Unknown RTC route: {route}</p>
        <a href="#/rtc/media-sessions">Go to Media Sessions</a>
      </div>
    );
  };

  return <AppLayout activePath={activePath}>{renderRoute()}</AppLayout>;
}
