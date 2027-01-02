import type { SdkworkAppbasePcAuthRuntimeComposition } from "@sdkwork/auth-runtime-pc-react";

import { applyAppbaseCallbackSession } from "./appbaseCallback";
import { registerHostAdapters } from "./hostAdapters";
import { bootstrapSdkClients } from "./sdkClients";

type RtcIamRuntime = ReturnType<SdkworkAppbasePcAuthRuntimeComposition["getRuntime"]>;

let activeIamRuntime: RtcIamRuntime | null = null;
let iamRuntimePromise: Promise<RtcIamRuntime> | null = null;

/**
 * Loads the heavy IAM auth runtime on demand (auth route or deferred session
 * auth boundary wiring) so the initial RTC route never ships the IAM graph.
 */
export function loadRtcIamRuntime(): Promise<RtcIamRuntime> {
  if (!iamRuntimePromise) {
    iamRuntimePromise = import("./iamRuntime")
      .then(({ createIamRuntime }) => {
        const { runtime } = createIamRuntime();
        activeIamRuntime = runtime;
        return runtime;
      })
      .catch((error: unknown) => {
        iamRuntimePromise = null;
        throw error;
      });
  }
  return iamRuntimePromise;
}

export function getRtcIamRuntimeForAuth(): RtcIamRuntime {
  if (!activeIamRuntime) {
    throw new Error("RTC IAM runtime is not initialized.");
  }
  return activeIamRuntime;
}

export function bootstrap() {
  applyAppbaseCallbackSession();
  registerHostAdapters();
  bootstrapSdkClients();
}
