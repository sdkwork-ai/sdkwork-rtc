import {
  applyRtcIamSessionTokens,
  parseAppbaseCallbackSession,
  stripAppbaseCallbackFromLocation,
  type RtcIamSession,
} from "@sdkwork/rtc-pc-core";

/**
 * Applies an Appbase login callback at app boot without pulling the full IAM
 * auth runtime into the initial route bundle.
 */
export function applyAppbaseCallbackSession(): RtcIamSession | null {
  const callbackSession = parseAppbaseCallbackSession();
  if (!callbackSession) {
    return null;
  }
  stripAppbaseCallbackFromLocation();
  return applyRtcIamSessionTokens({
    accessToken: callbackSession.accessToken,
    authToken: callbackSession.authToken,
    context: {
      appId: "sdkwork-rtc-pc",
      authLevel: "password",
      dataScope: [],
      deploymentMode: "saas",
      environment: "dev",
      organizationId: callbackSession.organizationId,
      permissionScope: [],
      sessionId: "appbase-callback",
      tenantId: callbackSession.tenantId,
      userId: callbackSession.userId,
    },
  });
}
