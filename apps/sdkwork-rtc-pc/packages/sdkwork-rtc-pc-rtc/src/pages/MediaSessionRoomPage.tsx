import { useCallback, useEffect, useMemo, useState } from "react";
import type { RtcMediaSession } from "../types/appApi";

import { MediaSessionJoinPanel } from "../components/MediaSessionJoinPanel";
import { createRtcMediaRuntime, type RtcMediaRuntimePort } from "../services/rtcMediaRuntime";
import type { RtcAppServices } from "../services/rtcAppServices";

interface MediaSessionRoomPageProps {
  services: RtcAppServices;
  sessionId: string;
  participantId: string;
  displayName: string;
  onParticipantIdChange: (value: string) => void;
}

export function MediaSessionRoomPage({
  services,
  sessionId,
  participantId,
  displayName,
  onParticipantIdChange,
}: MediaSessionRoomPageProps) {
  const [session, setSession] = useState<RtcMediaSession | null>(null);
  const [providerAppId, setProviderAppId] = useState<string | undefined>();
  const [providerKey, setProviderKey] = useState<string | undefined>();
  const [runtime, setRuntime] = useState<RtcMediaRuntimePort | null>(null);
  const [runtimeMessage, setRuntimeMessage] = useState<string | undefined>();
  const [loading, setLoading] = useState(true);
  const [joining, setJoining] = useState(false);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);

  const runtimeFactory = useMemo(() => createRtcMediaRuntime, []);

  const loadSession = useCallback(async () => {
    setLoading(true);
    setLoadError(null);
    setActionError(null);
    try {
      const [loadedSession, profiles] = await Promise.all([
        services.mediaSessions.get(sessionId),
        services.providerProfiles.listActive(),
      ]);
      const profile = services.providerProfiles.resolveProfileForSession(
        profiles,
        loadedSession.providerProfileId,
      );
      if (!profile?.providerAppId?.trim()) {
        throw new Error(
          "The media session's provider profile is not active or has no provider app ID.",
        );
      }
      const mediaRuntime = await runtimeFactory();
      setSession(loadedSession);
      setProviderAppId(profile.providerAppId);
      setProviderKey(profile.provider);
      setRuntime(mediaRuntime);
      setRuntimeMessage(mediaRuntime.getStatus().message);
    } catch (caught) {
      setSession(null);
      setRuntime(null);
      const message = caught instanceof Error ? caught.message : "Failed to load media session";
      setLoadError(message);
    } finally {
      setLoading(false);
    }
  }, [runtimeFactory, services, sessionId]);

  useEffect(() => {
    void loadSession();
  }, [loadSession]);

  const handleJoin = async () => {
    if (!session || !runtime) {
      return;
    }
    setJoining(true);
    setActionError(null);
    try {
      const token = await services.participantCredentials.issue(
        session.id,
        participantId.trim(),
        "join",
      );
      const appId = providerAppId;
      if (!appId) {
        throw new Error("No active provider profile with providerAppId is available.");
      }
      const status = await runtime.join({
        appId,
        sessionId: session.id,
        roomId: session.roomId,
        participantId: participantId.trim(),
        token,
        displayName,
        providerKey,
      });
      setRuntimeMessage(status.message);
      if (!status.connected) {
        setActionError(status.message ?? "Failed to join media session");
      }
    } catch (caught) {
      const message = caught instanceof Error ? caught.message : "Failed to join media session";
      setActionError(message);
    } finally {
      setJoining(false);
    }
  };

  const handleLeave = async () => {
    if (!runtime) {
      return;
    }
    setActionError(null);
    try {
      await runtime.leave();
      setRuntimeMessage(runtime.getStatus().message);
    } catch (caught) {
      const message = caught instanceof Error ? caught.message : "Failed to leave media session";
      setActionError(message);
    }
  };

  if (loading) {
    return <p>Loading media session...</p>;
  }

  if (loadError) {
    return (
      <div className="rtc-error" role="alert">
        <p>{loadError}</p>
        <button type="button" onClick={() => void loadSession()}>
          Retry
        </button>
      </div>
    );
  }

  if (!session) {
    return <p>Media session not found.</p>;
  }

  return (
    <div className="rtc-page">
      {actionError && (
        <div className="rtc-error" role="alert">
          {actionError}
        </div>
      )}
      <MediaSessionJoinPanel
        session={session}
        participantId={participantId}
        providerAppId={providerAppId}
        joining={joining}
        runtimeMessage={runtimeMessage}
        onParticipantIdChange={onParticipantIdChange}
        onJoin={() => void handleJoin()}
        onLeave={() => void handleLeave()}
      />
    </div>
  );
}
