# SDKWork RTC Backend SDK

`sdkwork-rtc-backend-sdk` is generated from `sdkwork-rtc-backend-api` and owns backend/admin RTC HTTP operations under `/backend/v3/api/rtc`.

The generator wrapper is `bin/generate-sdk.mjs`. It materializes owner-only SDK input, validates route manifests, and calls the canonical SDKWork generator:

```text
..\sdkwork-sdk-generator\bin\sdkgen.js
```

Use `node bin/generate-sdk.mjs --check` to validate inputs without writing generated transport output.

<!-- sdkwork:sdk-docs:start -->
<!-- sdkwork-docs:hash=cd00b752dfedaeec08d0a2c3116d3a67899aba25f4a1d73da38b43f80f6580c4 template=1 -->
## SDK Capability Reference (Generated)

> Generated from `sdk-manifest.json`, `specs/component.spec.json`, and the family OpenAPI contract by `sdkwork-specs/tools/sync-sdk-docs.mjs`. Do not edit this block by hand; run the sync command after regenerating the SDK.

### Contract

| Fact | Value |
| --- | --- |
| Title | SDKWork RTC Backend API SDK |
| SDK family | `sdkwork-rtc-backend-sdk` |
| SDK owner | `sdkwork-rtc` |
| API authority | `sdkwork-rtc-backend-api` |
| Surface | `backend-api` |
| API prefix | `/backend/v3/api` |
| Protocol | `http-openapi` |
| Auth | anonymous, dual-token |
| Primary client | `see generated README` |
| License | `AGPL-3.0-or-later` |

### Resource Operations

| Resource | Action | HTTP | Auth | Call path | Summary |
| --- | --- | --- | --- | --- | --- |
| `rtcMediaArtifacts.rtc.mediaArtifacts` | `list` | `GET /backend/v3/api/rtc/media_artifacts` | dual-token | `rtcMediaArtifacts.rtc.mediaArtifacts.list` | Rtc media Artifacts list. |
| `rtcMediaArtifacts.rtc.mediaArtifacts` | `retrieve` | `GET /backend/v3/api/rtc/media_artifacts/{mediaArtifactId}` | dual-token | `rtcMediaArtifacts.rtc.mediaArtifacts.retrieve` | Rtc media Artifacts retrieve. |
| `rtcMediaSessions.rtc.mediaSessions` | `list` | `GET /backend/v3/api/rtc/media_sessions` | dual-token | `rtcMediaSessions.rtc.mediaSessions.list` | Rtc media Sessions list. |
| `rtcMediaSessions.rtc.mediaSessions` | `retrieve` | `GET /backend/v3/api/rtc/media_sessions/{mediaSessionId}` | dual-token | `rtcMediaSessions.rtc.mediaSessions.retrieve` | Rtc media Sessions retrieve. |
| `rtcMediaSessions.rtc.mediaSessions` | `close` | `POST /backend/v3/api/rtc/media_sessions/{mediaSessionId}/close` | dual-token | `rtcMediaSessions.rtc.mediaSessions.close` | Rtc media Sessions close. |
| `rtcMediaSessions.rtc.mediaSessions.completionRecord` | `retrieve` | `GET /backend/v3/api/rtc/media_sessions/{mediaSessionId}/completion_record` | dual-token | `rtcMediaSessions.rtc.mediaSessions.completionRecord.retrieve` | Rtc media Sessions completion Record retrieve. |
| `rtcProviderAccounts.rtc.providerAccounts` | `list` | `GET /backend/v3/api/rtc/provider_accounts` | dual-token | `rtcProviderAccounts.rtc.providerAccounts.list` | Rtc provider Accounts list. |
| `rtcProviderAccounts.rtc.providerAccounts` | `create` | `POST /backend/v3/api/rtc/provider_accounts` | dual-token | `rtcProviderAccounts.rtc.providerAccounts.create` | Rtc provider Accounts create. |
| `rtcProviderAccounts.rtc.providerAccounts` | `retrieve` | `GET /backend/v3/api/rtc/provider_accounts/{providerAccountId}` | dual-token | `rtcProviderAccounts.rtc.providerAccounts.retrieve` | Rtc provider Accounts retrieve. |
| `rtcProviderAccounts.rtc.providerAccounts` | `update` | `PATCH /backend/v3/api/rtc/provider_accounts/{providerAccountId}` | dual-token | `rtcProviderAccounts.rtc.providerAccounts.update` | Rtc provider Accounts update. |
| `rtcProviderAccounts.rtc.providerAccounts` | `activate` | `POST /backend/v3/api/rtc/provider_accounts/{providerAccountId}/activate` | dual-token | `rtcProviderAccounts.rtc.providerAccounts.activate` | Rtc provider Accounts activate. |
| `rtcProviderApplications.rtc.providerAccounts.applications` | `list` | `GET /backend/v3/api/rtc/provider_accounts/{providerAccountId}/applications` | dual-token | `rtcProviderApplications.rtc.providerAccounts.applications.list` | Rtc provider Accounts applications list. |
| `rtcProviderApplications.rtc.providerAccounts.applications` | `create` | `POST /backend/v3/api/rtc/provider_accounts/{providerAccountId}/applications` | dual-token | `rtcProviderApplications.rtc.providerAccounts.applications.create` | Rtc provider Accounts applications create. |
| `rtcProviderAccounts.rtc.providerAccounts` | `disable` | `POST /backend/v3/api/rtc/provider_accounts/{providerAccountId}/disable` | dual-token | `rtcProviderAccounts.rtc.providerAccounts.disable` | Rtc provider Accounts disable. |
| `rtcProviderApplications.rtc.providerApplications` | `retrieve` | `GET /backend/v3/api/rtc/provider_applications/{providerApplicationId}` | dual-token | `rtcProviderApplications.rtc.providerApplications.retrieve` | Rtc provider Applications retrieve. |
| `rtcProviderApplications.rtc.providerApplications` | `update` | `PATCH /backend/v3/api/rtc/provider_applications/{providerApplicationId}` | dual-token | `rtcProviderApplications.rtc.providerApplications.update` | Rtc provider Applications update. |
| `rtcProviderApplications.rtc.providerApplications` | `activate` | `POST /backend/v3/api/rtc/provider_applications/{providerApplicationId}/activate` | dual-token | `rtcProviderApplications.rtc.providerApplications.activate` | Rtc provider Applications activate. |
| `rtcProviderCredentials.rtc.providerApplications.credentials` | `list` | `GET /backend/v3/api/rtc/provider_applications/{providerApplicationId}/credentials` | dual-token | `rtcProviderCredentials.rtc.providerApplications.credentials.list` | Rtc provider Applications credentials list. |
| `rtcProviderCredentials.rtc.providerApplications.credentials` | `create` | `POST /backend/v3/api/rtc/provider_applications/{providerApplicationId}/credentials` | dual-token | `rtcProviderCredentials.rtc.providerApplications.credentials.create` | Rtc provider Applications credentials create. |
| `rtcProviderApplications.rtc.providerApplications` | `disable` | `POST /backend/v3/api/rtc/provider_applications/{providerApplicationId}/disable` | dual-token | `rtcProviderApplications.rtc.providerApplications.disable` | Rtc provider Applications disable. |
| `rtcProviderCredentials.rtc.providerCredentials` | `retrieve` | `GET /backend/v3/api/rtc/provider_credentials/{providerCredentialId}` | dual-token | `rtcProviderCredentials.rtc.providerCredentials.retrieve` | Rtc provider Credentials retrieve. |
| `rtcProviderCredentials.rtc.providerCredentials` | `update` | `PATCH /backend/v3/api/rtc/provider_credentials/{providerCredentialId}` | dual-token | `rtcProviderCredentials.rtc.providerCredentials.update` | Rtc provider Credentials update. |
| `rtcProviderCredentials.rtc.providerCredentials` | `revoke` | `POST /backend/v3/api/rtc/provider_credentials/{providerCredentialId}/revoke` | dual-token | `rtcProviderCredentials.rtc.providerCredentials.revoke` | Rtc provider Credentials revoke. |
| `rtcProviderDefaults.rtc.providerDefaults` | `create` | `POST /backend/v3/api/rtc/provider_defaults` | dual-token | `rtcProviderDefaults.rtc.providerDefaults.create` | Rtc provider Defaults create. |
| `rtcProviderPlugins.rtc.providerPlugins` | `list` | `GET /backend/v3/api/rtc/provider_plugins` | dual-token | `rtcProviderPlugins.rtc.providerPlugins.list` | Rtc provider Plugins list. |
| `rtcProviderPlugins.rtc.providerPlugins` | `retrieve` | `GET /backend/v3/api/rtc/provider_plugins/{provider}` | dual-token | `rtcProviderPlugins.rtc.providerPlugins.retrieve` | Rtc provider Plugins retrieve. |
| `rtcProviderProfiles.rtc.providerProfiles` | `list` | `GET /backend/v3/api/rtc/provider_profiles` | dual-token | `rtcProviderProfiles.rtc.providerProfiles.list` | Rtc provider Profiles list. |
| `rtcProviderProfiles.rtc.providerProfiles` | `create` | `POST /backend/v3/api/rtc/provider_profiles` | dual-token | `rtcProviderProfiles.rtc.providerProfiles.create` | Rtc provider Profiles create. |
| `rtcProviderProfiles.rtc.providerProfiles` | `retrieve` | `GET /backend/v3/api/rtc/provider_profiles/{providerProfileId}` | dual-token | `rtcProviderProfiles.rtc.providerProfiles.retrieve` | Rtc provider Profiles retrieve. |
| `rtcProviderProfiles.rtc.providerProfiles` | `update` | `PATCH /backend/v3/api/rtc/provider_profiles/{providerProfileId}` | dual-token | `rtcProviderProfiles.rtc.providerProfiles.update` | Rtc provider Profiles update. |
| `rtcProviderProfiles.rtc.providerProfiles` | `activate` | `POST /backend/v3/api/rtc/provider_profiles/{providerProfileId}/activate` | dual-token | `rtcProviderProfiles.rtc.providerProfiles.activate` | Rtc provider Profiles activate. |
| `rtcProviderProfiles.rtc.providerProfiles.capabilities` | `update` | `PUT /backend/v3/api/rtc/provider_profiles/{providerProfileId}/capabilities` | dual-token | `rtcProviderProfiles.rtc.providerProfiles.capabilities.update` | Rtc provider Profiles capabilities update. |
| `rtcProviderProfiles.rtc.providerProfiles` | `disable` | `POST /backend/v3/api/rtc/provider_profiles/{providerProfileId}/disable` | dual-token | `rtcProviderProfiles.rtc.providerProfiles.disable` | Rtc provider Profiles disable. |
| `rtcProviderProfiles.rtc.providerProfiles` | `verify` | `POST /backend/v3/api/rtc/provider_profiles/{providerProfileId}/verify` | dual-token | `rtcProviderProfiles.rtc.providerProfiles.verify` | Rtc provider Profiles verify. |
| `rtcProviderQueryJobs.rtc.providerQueryJobs` | `create` | `POST /backend/v3/api/rtc/provider_query_jobs` | dual-token | `rtcProviderQueryJobs.rtc.providerQueryJobs.create` | Rtc provider Query Jobs create. |
| `rtcProviderQueryJobs.rtc.providerQueryJobs` | `retrieve` | `GET /backend/v3/api/rtc/provider_query_jobs/{providerQueryJobId}` | dual-token | `rtcProviderQueryJobs.rtc.providerQueryJobs.retrieve` | Rtc provider Query Jobs retrieve. |
| `rtcProviderQueryJobs.rtc.providerQueryJobs.snapshots` | `list` | `GET /backend/v3/api/rtc/provider_query_jobs/{providerQueryJobId}/snapshots` | dual-token | `rtcProviderQueryJobs.rtc.providerQueryJobs.snapshots.list` | Rtc provider Query Jobs snapshots list. |
| `rtcProviderRoutes.rtc.providerRoutes` | `list` | `GET /backend/v3/api/rtc/provider_routes` | dual-token | `rtcProviderRoutes.rtc.providerRoutes.list` | Rtc provider Routes list. |
| `rtcProviderRoutes.rtc.providerRoutes` | `create` | `POST /backend/v3/api/rtc/provider_routes` | dual-token | `rtcProviderRoutes.rtc.providerRoutes.create` | Rtc provider Routes create. |
| `rtcProviderRoutes.rtc.providerRoutes` | `retrieve` | `GET /backend/v3/api/rtc/provider_routes/{providerRouteId}` | dual-token | `rtcProviderRoutes.rtc.providerRoutes.retrieve` | Rtc provider Routes retrieve. |
| `rtcProviderRoutes.rtc.providerRoutes` | `update` | `PATCH /backend/v3/api/rtc/provider_routes/{providerRouteId}` | dual-token | `rtcProviderRoutes.rtc.providerRoutes.update` | Rtc provider Routes update. |
| `rtcProviderRoutes.rtc.providerRoutes` | `activate` | `POST /backend/v3/api/rtc/provider_routes/{providerRouteId}/activate` | dual-token | `rtcProviderRoutes.rtc.providerRoutes.activate` | Rtc provider Routes activate. |
| `rtcProviderRoutes.rtc.providerRoutes` | `disable` | `POST /backend/v3/api/rtc/provider_routes/{providerRouteId}/disable` | dual-token | `rtcProviderRoutes.rtc.providerRoutes.disable` | Rtc provider Routes disable. |
| `rtcProviderSchemas.rtc.providerSchemas` | `list` | `GET /backend/v3/api/rtc/provider_schemas` | dual-token | `rtcProviderSchemas.rtc.providerSchemas.list` | Rtc provider Schemas list. |
| `rtcProviderSchemas.rtc.providerSchemas` | `retrieve` | `GET /backend/v3/api/rtc/provider_schemas/{provider}` | dual-token | `rtcProviderSchemas.rtc.providerSchemas.retrieve` | Rtc provider Schemas retrieve. |
| `rtcProviderWebhooks.rtc.providerWebhooks.events` | `create` | `POST /backend/v3/api/rtc/provider_webhooks/{provider}/events` | anonymous | `rtcProviderWebhooks.rtc.providerWebhooks.events.create` | Rtc provider Webhooks events create. |
| `rtcProviderWebhooks.rtc.providerWebhooks.events` | `list` | `GET /backend/v3/api/rtc/provider_webhooks/events` | dual-token | `rtcProviderWebhooks.rtc.providerWebhooks.events.list` | Rtc provider Webhooks events list. |
| `rtcQualitySamples.rtc.qualitySamples` | `list` | `GET /backend/v3/api/rtc/quality_samples` | dual-token | `rtcQualitySamples.rtc.qualitySamples.list` | Rtc quality Samples list. |
| `rtcRooms.rtc.rooms` | `list` | `GET /backend/v3/api/rtc/rooms` | dual-token | `rtcRooms.rtc.rooms.list` | Rtc rooms list. |
| `rtcRooms.rtc.rooms` | `create` | `POST /backend/v3/api/rtc/rooms` | dual-token | `rtcRooms.rtc.rooms.create` | Rtc rooms create. |
| `rtcRooms.rtc.rooms` | `retrieve` | `GET /backend/v3/api/rtc/rooms/{roomId}` | dual-token | `rtcRooms.rtc.rooms.retrieve` | Rtc rooms retrieve. |

### Language Packages

| Language | Package | Install | Workspace | Status |
| --- | --- | --- | --- | --- |
| TypeScript | `@sdkwork/rtc-backend-sdk` | `npm install @sdkwork/rtc-backend-sdk` | `sdkwork-rtc-backend-sdk-typescript` | materialized |
| Python | `sdkwork-rtc-backend-sdk` | `pip install sdkwork-rtc-backend-sdk` | `sdkwork-rtc-backend-sdk-python` | declared |
| Go | `github.com/sdkwork/sdkwork-rtc-backend-sdk` | `go get github.com/sdkwork/sdkwork-rtc-backend-sdk` | `sdkwork-rtc-backend-sdk-go` | declared |
| Java | `com.sdkwork:sdkwork-rtc-backend-sdk` | `mvn dependency:get -Dartifact=com.sdkwork:sdkwork-rtc-backend-sdk:LATEST` | `sdkwork-rtc-backend-sdk-java` | declared |
| Rust | `sdkwork-rtc-backend-sdk` | `cargo add sdkwork-rtc-backend-sdk` | `sdkwork-rtc-backend-sdk-rust` | declared |
| Dart | `sdkwork_rtc_backend_sdk` | `dart pub add sdkwork_rtc_backend_sdk` | `sdkwork-rtc-backend-sdk-dart` | materialized |

### Dependency SDKs

| Dependency workspace | Role | API authority | API prefix | Packages |
| --- | --- | --- | --- | --- |
| `sdkwork-rtc-sdk` | provider-runtime-sdk | `-` | `null` | go: github.com/sdkwork/sdkwork-rtc-sdk; java: com.sdkwork:sdkwork-rtc-sdk; python: sdkwork-rtc-sdk; rust: sdkwork-rtc-sdk; typescript: @sdkwork/rtc-sdk |
| `sdkwork-drive-backend-sdk` | drive-media-resource-backend-capability | `sdkwork-drive.backend` | `/backend/v3/api` | go: github.com/sdkwork/sdkwork-drive-backend-sdk; java: com.sdkwork:sdkwork-drive-backend-sdk; python: sdkwork-drive-backend-sdk; rust: sdkwork-drive-backend... |

### Agent And Machine Entrypoints

- [AGENTS.md](AGENTS.md) — agent integration guide
- [sdk-capabilities.json](sdk-capabilities.json) — machine-readable capability index
- [rtc-backend-sdk-integration/SKILL.md](skills/rtc-backend-sdk-integration/SKILL.md) — integration skill (declared in [skills/README.md](skills/README.md))
- Generated language READMEs: `sdkwork-rtc-backend-sdk-typescript/generated/server-openapi/README.md`, `sdkwork-rtc-backend-sdk-dart/generated/server-openapi/README.md`

### Regenerate And Verify

Run from the repository root:

```bash
node sdks/sdkwork-rtc-backend-sdk/bin/generate-sdk.mjs
node ../sdkwork-specs/tools/sync-sdk-docs.mjs --repo .
node ../sdkwork-specs/tools/check-sdk-docs-standard.mjs --repo .
```

### License

`AGPL-3.0-or-later` — see repository [LICENSE](../../LICENSE).
<!-- sdkwork:sdk-docs:end -->
