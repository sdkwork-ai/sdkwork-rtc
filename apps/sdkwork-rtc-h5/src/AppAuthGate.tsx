import { Suspense, lazy, useEffect, useMemo, useState, type ReactNode } from "react";
import { Navigate, useLocation, useNavigate } from "react-router-dom";
import type { SdkworkIamAuthRoutesProps } from "@sdkwork/auth-pc-react";

import {
  isRtcIamSessionAuthenticated,
  readRtcIamSessionTokens,
  RTC_IAM_SESSION_CHANGED_EVENT,
  type RtcIamSession,
} from "@sdkwork/rtc-h5-core";

import { loadRtcIamRuntime, getRtcIamRuntimeForAuth } from "./bootstrap/runtime";
import {
  resolveRtcAuthAppearance,
  resolveRtcAuthLocale,
  resolveRtcAuthRuntimeConfig,
} from "./bootstrap/rtcAuthConfig";
import { RTC_APP_HOME_PATH } from "./constants/appRoutes";

const SdkworkIamAuthRoutes = lazy(async () => {
  const [, module] = await Promise.all([
    loadRtcIamRuntime(),
    import("@sdkwork/auth-pc-react"),
  ]);
  return {
    default: module.SdkworkIamAuthRoutes,
  };
});

export { RTC_APP_HOME_PATH };

const AUTH_BASE_PATH = "/auth";

interface AppAuthGateProps {
  children: ReactNode;
  homePath?: string;
}

function isAuthRoute(pathname: string): boolean {
  return pathname === AUTH_BASE_PATH || pathname.startsWith(`${AUTH_BASE_PATH}/`);
}

function resolveRedirectTarget(pathname: string, search: string, hash: string, homePath: string): string {
  const target = `${pathname}${search}${hash}`;
  if (isAuthRoute(pathname)) {
    return homePath;
  }
  return target || homePath;
}

function buildAuthLoginPath(redirectTarget: string): string {
  const params = new URLSearchParams();
  params.set("redirect", redirectTarget || RTC_APP_HOME_PATH);
  return `${AUTH_BASE_PATH}/login?${params.toString()}`;
}

export function AppAuthGate({ children, homePath = RTC_APP_HOME_PATH }: AppAuthGateProps) {
  const location = useLocation();
  const navigate = useNavigate();
  const [session, setSession] = useState<RtcIamSession | null>(() => readRtcIamSessionTokens());

  const redirectTarget = useMemo(
    () => resolveRedirectTarget(location.pathname, location.search, location.hash, homePath),
    [homePath, location.hash, location.pathname, location.search],
  );
  const isAuthenticated = isRtcIamSessionAuthenticated(session);
  const isAuthPath = isAuthRoute(location.pathname);

  useEffect(() => {
    setSession(readRtcIamSessionTokens());
  }, [location.hash, location.pathname, location.search]);

  useEffect(() => {
    if (typeof window === "undefined") {
      return undefined;
    }

    const handleSessionChanged = (event: Event) => {
      const detail = (event as CustomEvent<{ session?: RtcIamSession | null }>).detail;
      setSession(detail?.session ?? readRtcIamSessionTokens());
    };

    window.addEventListener(RTC_IAM_SESSION_CHANGED_EVENT, handleSessionChanged);
    return () => window.removeEventListener(RTC_IAM_SESSION_CHANGED_EVENT, handleSessionChanged);
  }, []);

  useEffect(() => {
    if (!isAuthenticated || isAuthPath || typeof window === "undefined") {
      return;
    }
    // Deferred after first paint: wire the IAM session-auth boundary without
    // putting the IAM runtime graph on the initial route's critical path.
    void loadRtcIamRuntime().catch((error: unknown) => {
      console.error("Failed to initialize RTC IAM runtime", error);
    });
  }, [isAuthenticated, isAuthPath]);

  useEffect(() => {
    if (isAuthenticated || isAuthPath) {
      return;
    }
    navigate(buildAuthLoginPath(redirectTarget), { replace: true });
  }, [isAuthPath, isAuthenticated, navigate, redirectTarget]);

  if (isAuthenticated && isAuthPath) {
    return <Navigate replace to={redirectTarget} />;
  }

  if (isAuthenticated) {
    return <>{children}</>;
  }

  return (
    <Suspense
      fallback={
        <div role="status" aria-live="polite" className="rtc-route-loading">
          Loading sign-in…
        </div>
      }
    >
      <SdkworkIamAuthRoutes
        appearance={resolveRtcAuthAppearance()}
        basePath={AUTH_BASE_PATH}
        getRuntime={
          getRtcIamRuntimeForAuth as unknown as SdkworkIamAuthRoutesProps["getRuntime"]
        }
        homePath={homePath}
        locale={resolveRtcAuthLocale()}
        routerContextMode="external"
        runtimeConfig={resolveRtcAuthRuntimeConfig()}
        viewportMode="flow"
      />
    </Suspense>
  );
}
