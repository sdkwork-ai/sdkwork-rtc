import { resolveViteEnvironment, resolveLucideReactEntry } from '../../../sdkwork-specs/tools/vite-runtime-profile.mjs';
import { resolveBrowserDistOutDir } from '../../../sdkwork-specs/tools/browser-dist-layout.mjs';

import path from "node:path";
import { fileURLToPath } from "node:url";
import { existsSync, readFileSync } from "node:fs";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig, loadEnv } from "vite";
import { createSdkworkCredentialEntryBootstrapVitePlugin } from '@sdkwork/iam-credential-entry/vite';

const rtcPcRoot = path.dirname(fileURLToPath(import.meta.url));
const rtcRoot = path.resolve(rtcPcRoot, "../..");
const appbaseRoot = path.resolve(rtcRoot, "../sdkwork-appbase");
const iamRoot = path.resolve(rtcRoot, "../sdkwork-iam");
const uiRoot = path.resolve(rtcRoot, "../sdkwork-ui/sdkwork-ui-pc-react");

export default defineConfig(({ mode }) => {
  const env = loadEnv(mode, rtcPcRoot, "");
  const bootstrapAccessToken = env.SDKWORK_ACCESS_TOKEN ?? process.env.SDKWORK_ACCESS_TOKEN;
  return {
    build: {
      outDir: resolveBrowserDistOutDir(resolveViteEnvironment(mode, process.env)),
      emptyOutDir: true,
    },
            plugins: [
              // The bootstrap credential reaches the renderer only through the shared IAM
              // plugin (dev-server HTML injection as
              // `globalThis.__SDKWORK_CREDENTIAL_ENTRY_BOOTSTRAP_ACCESS_TOKEN__`).
              // `define['process.env.SDKWORK_ACCESS_TOKEN']` is NOT a valid handoff
              // (IAM_CREDENTIAL_ENTRY_SPEC.md section 4/5).
              createSdkworkCredentialEntryBootstrapVitePlugin({
                accessToken: bootstrapAccessToken,
                environment: resolveViteEnvironment(mode, process.env),
              }),
              react(), tailwindcss(),
              {
                // Dev shadow (BROWSER_RUNTIME_ENV_SPEC section 2-3): serve the
                // per-profile browser source for public/runtime-env.json so a
                // deploy-time document cannot poison the dev server.
                name: 'sdkwork-rtc-pc-runtime-env-dev-shadow',
                configureServer(server) {
                  server.middlewares.use('/runtime-env.json', (req, res, next) => {
                    if (req.method !== 'GET' && req.method !== 'HEAD') {
                      next();
                      return;
                    }
                    const profileId = /^(standalone|cloud)\.(development|test|staging|demo|production)$/u.test(mode)
                      ? mode
                      : 'standalone.production';
                    const base = existsSync(path.resolve(import.meta.dirname, 'etc', 'browser')) ? 'etc/browser' : 'config/browser';
                    const source = path.resolve(import.meta.dirname, base, `runtime-env.${profileId}.json`);
                    try {
                      res.setHeader('Content-Type', 'application/json');
                      res.end(readFileSync(source, 'utf8'));
                    } catch {
                      next();
                    }
                  });
                },
              },
            ],
    resolve: {
      // React must resolve to one instance: a second copy makes every hook in it read a null dispatcher.
      dedupe: ['react', 'react-dom'],
      alias: {
      },
    },
    server: { port: 3000 },
  };
});
