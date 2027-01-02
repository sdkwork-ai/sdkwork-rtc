import { resolveEnvironment } from "./environment";
import { createRtcAppAuthRuntime } from "./rtcAppAuthRuntime";

export function createIamRuntime() {
  const environment = resolveEnvironment();
  const composition = createRtcAppAuthRuntime({
    appId: "sdkwork-rtc-pc",
    appbaseAppApiBaseUrl: environment.appbaseAppApiBaseUrl,
    rtcAppApiBaseUrl: environment.apiBaseUrl,
  });

  return {
    composition,
    runtime: composition.getRuntime(),
  };
}
