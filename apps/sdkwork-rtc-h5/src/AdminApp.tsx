import { useMemo } from "react";
import { AdminLayout } from "@sdkwork/rtc-h5-admin-shell";
import { RtcAdminCenterWorkspace } from "@sdkwork/rtc-h5-admin-core";
import { initRtcAdminI18n } from "@sdkwork/rtc-h5-admin-core/i18n";

import { AuthGate } from "./AuthGate";
import { createAdminServices } from "./bootstrap/adminServices";

// Standalone admin route: initialize the admin i18n catalog only inside the
// lazy admin boundary so public RTC routes never download admin messages.
initRtcAdminI18n();

interface AdminAppProps {
  route: string;
}

/**
 * RTC admin entry — auth gate + admin layout around the shared
 * RtcAdminCenterWorkspace (all page orchestration lives in the capability
 * package so the PC app and the Cloud Router admin share one authority).
 */
export function AdminApp({ route }: AdminAppProps) {
  const services = useMemo(() => createAdminServices(), []);
  return (
    <AuthGate>
      <AdminLayout>
        <RtcAdminCenterWorkspace services={services} route={route} />
      </AdminLayout>
    </AuthGate>
  );
}
