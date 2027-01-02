import { Suspense, lazy } from "react";
import { HashRouter, Navigate, useLocation } from "react-router-dom";
import { SdkworkSessionAuthBrowserRoot } from '@sdkwork/auth-pc-react';

import { AppAuthGate, RTC_APP_HOME_PATH } from "./AppAuthGate";
import { bootstrap } from "./bootstrap/runtime";

import "@sdkwork/rtc-pc-rtc/src/rtc-app-styles.css";
import "@sdkwork/rtc-pc-admin-core/src/admin-styles.css";
import "@sdkwork/rtc-pc-admin-core/src/admin-design-system.css";

bootstrap();

const AdminApp = lazy(() =>
  import("./AdminApp").then((module) => ({ default: module.AdminApp })),
);
const RtcApp = lazy(() =>
  import("./RtcApp").then((module) => ({ default: module.RtcApp })),
);

function RouteLoadingFallback() {
  return (
    <div role="status" aria-live="polite" className="rtc-route-loading">
      Loading RTC workspace…
    </div>
  );
}

function AppShell() {
  const location = useLocation();
  const route = location.pathname;

  if (route === "/" || route === "") {
    return <Navigate replace to={RTC_APP_HOME_PATH} />;
  }

  if (route.startsWith("/admin")) {
    return (
      <Suspense fallback={<RouteLoadingFallback />}>
        <AdminApp route={route} />
      </Suspense>
    );
  }

  return (
    <AppAuthGate>
      <Suspense fallback={<RouteLoadingFallback />}>
        <RtcApp route={route} />
      </Suspense>
    </AppAuthGate>
  );
}

export default function App() {
  return (
    <HashRouter>
      <SdkworkSessionAuthBrowserRoot>
      <AppShell />
          </SdkworkSessionAuthBrowserRoot>
    </HashRouter>
  );
}
