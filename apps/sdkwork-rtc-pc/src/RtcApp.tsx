import { useEffect, useMemo, useState } from "react";
import { useLocation } from "react-router-dom";
import { AppLayout } from "@sdkwork/rtc-pc-shell";
import {
  MediaSessionRoomPage,
  MediaSessionsPage,
  RtcRoomTestCallPage,
  createRtcMediaWorkspaceManifest,
} from "@sdkwork/rtc-pc-rtc";
import { readRtcIamSessionTokens, toRtcAppSession } from "@sdkwork/rtc-pc-core";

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
      setRoomParticipantId(requestedRoomParticipantId || buildRoomParticipantId("pc", roomCallId));
    }
  }, [requestedRoomParticipantId, roomCallId]);
  const activePath = route.startsWith("/rtc") ? route : workspace.routePath;

  const renderRoute = () => {
    if (roomCallId) {
      const participant = roomParticipantId || requestedRoomParticipantId || buildRoomParticipantId("pc", roomCallId);
      const peerParticipant =
        searchParams.get("peerParticipantId")?.trim() || buildRoomParticipantId("mobile", roomCallId);
      const autoJoin = searchParams.get("autoJoin") === "1";
      return (
        <RtcRoomTestCallPage
          services={services}
          roomId={roomCallId}
          participantId={participant}
          peerParticipantId={peerParticipant}
          displayName={session?.userId ?? participant}
          autoJoin={autoJoin}
          surface="pc"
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
