#!/usr/bin/env node
import path from "node:path";
import process from "node:process";
import { parseArgs } from "node:util";

import { auditWebBundleBudget } from "../../../../sdkwork-specs/tools/audit-web-app-bundle-budget.mjs";

const appRoot = path.resolve(import.meta.dirname, "..");

function parseCli() {
  const { values } = parseArgs({
    options: {
      dist: { type: "string" },
      profile: { type: "string" },
      env: { type: "string", default: "prod" },
      class: { type: "string", default: "web-desktop" },
      "no-sidecars": { type: "boolean", default: false },
      help: { type: "boolean", short: "h", default: false },
    },
  });
  return values;
}

const values = parseCli();
if (values.help) {
  console.log(
    "Usage: node scripts/audit-bundle-budget.mjs [--dist <dir>] [--profile cloud|standalone] [--env prod] [--class web-desktop] [--no-sidecars]",
  );
  process.exit(0);
}

const profile = values.profile ?? process.env.SDKWORK_DEPLOYMENT_PROFILE ?? "cloud";
const distRoot = values.dist
  ? path.resolve(appRoot, values.dist)
  : path.resolve(appRoot, "dist", profile, values.env);
const result = auditWebBundleBudget({
  distRoot,
  html: "index.html",
  pageClass: values.class,
  requireSidecars: !values["no-sidecars"],
});
if (!result.summary || result.failures.length > 0) {
  for (const failure of result.failures) {
    console.error(`FAIL ${failure}`);
  }
  process.exit(1);
}
const summary = result.summary;
console.log(
  `Bundle budget passed [${summary.pageClass}] ${summary.html}: `
    + `${summary.initialAssetCount} initial assets, `
    + `JS ${summary.jsGzipBytes} bytes gzip, CSS ${summary.cssGzipBytes} bytes gzip, `
    + `largest chunk ${summary.largestInitialChunk.name} (${summary.largestInitialChunk.gzip} bytes gzip), `
    + `${summary.lazyRouteChunkCount} lazy route chunks`,
);
