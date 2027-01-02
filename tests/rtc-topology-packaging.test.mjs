#!/usr/bin/env node
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";

const rtcRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

function read(relativePath) {
  return readFileSync(path.join(rtcRoot, relativePath), "utf8");
}

function readJson(relativePath) {
  return JSON.parse(read(relativePath));
}

test("topology packaging targets stay declarative and compatible with server packaging", () => {
  const topology = readJson("specs/topology.spec.json");
  assert.ok(Array.isArray(topology.packaging?.targets));
  assert.ok(topology.packaging.targets.length >= 1);
  for (const target of topology.packaging.targets) {
    assert.ok(target.id, "packaging target id is required");
    assert.ok(target.profile, "packaging target profile is required");
    assert.ok(
      Array.isArray(target.formats) && target.formats.includes("tar.gz"),
      `${target.id} must package tar.gz archives`,
    );
  }
  const bundleTarget = topology.packaging.targets.find(
    (target) => target.id === "platform-config-bundle-tar-gz",
  );
  assert.equal(bundleTarget?.profile, "platform-config-bundle");
});

test("server packaging assets referenced by package-server.mjs exist", () => {
  const packageJson = readJson("package.json");
  assert.match(packageJson.scripts["release:package:server"], /scripts\/package-server\.mjs package/u);
  assert.match(packageJson.scripts["release:validate:server"], /scripts\/package-server\.mjs validate/u);
  assert.equal(
    packageJson.scripts["test:topology-packaging"],
    "node --test tests/rtc-topology-packaging.test.mjs",
  );

  const packageServer = read("scripts/package-server.mjs");
  const assets = [
    "deployments/templates/server.env.example",
    "etc/examples/rtc-runtime.env.example",
    "etc/topology/cloud.production.env",
    "deployments/systemd/sdkwork-rtc-standalone-gateway.service",
    "deployments/systemd/sdkwork-rtc-reconcile.service",
    "deployments/systemd/sdkwork-rtc-reconcile.timer",
    "database/database.manifest.json",
    "etc/oem/oem.catalog.json",
  ];
  for (const asset of assets) {
    assert.ok(packageServer.includes(asset), `package-server.mjs must copy or validate ${asset}`);
    assert.equal(
      existsSync(path.join(rtcRoot, asset)),
      true,
      `${asset} must exist for server packaging`,
    );
  }
  assert.match(packageServer, /sdkwork-api-rtc-standalone-gateway/u);
  assert.match(packageServer, /sdkwork-rtc-reconcile/u);

  const gatewayUnit = read("deployments/systemd/sdkwork-rtc-standalone-gateway.service");
  assert.match(gatewayUnit, /ExecStart=\/opt\/sdkwork\/rtc\/bin\/sdkwork-api-rtc-standalone-gateway\b/u);
  const dockerfile = read("deployments/docker/Dockerfile");
  assert.match(dockerfile, /cargo build --release -p sdkwork-api-rtc-standalone-gateway\b/u);
  assert.match(dockerfile, /target\/release\/sdkwork-api-rtc-standalone-gateway\b/u);
  assert.doesNotMatch(dockerfile, /sdkwork-rtc-standalone-gateway\b/u);
  assert.doesNotMatch(dockerfile, /:latest\b/u, "container images must be pinned to an explicit version");
  for (const manifestPath of [
    "deployments/kubernetes/cloud/rtc-standalone-gateway/deployment.yaml",
    "deployments/kubernetes/cloud/rtc-reconcile/cronjob.yaml",
    "deployments/docker/docker-compose.standalone.example.yaml",
  ]) {
    assert.doesNotMatch(read(manifestPath), /:latest\b/u, `${manifestPath} must not use :latest`);
  }
});
