# SDKWork RTC App SDK

`sdkwork-rtc-app-sdk` is generated from `sdkwork-rtc-app-api` and owns user-facing RTC HTTP operations under `/app/v3/api/rtc`.

The app SDK exposes RTC rooms, media sessions, participant credential issuance, and Drive-backed recording artifact references. It does not expose signaling, invitations, ringing, or business call lifecycle operations.

The generator wrapper is `bin/generate-sdk.mjs`. It materializes owner-only SDK input, validates route manifests, and calls the canonical SDKWork generator:

```text
..\sdkwork-sdk-generator\bin\sdkgen.js
```

Use `node bin/generate-sdk.mjs --check` to validate inputs without writing generated transport output.

<!-- sdkwork:sdk-docs:start -->
<!-- sdkwork-docs:hash=00ba3ae08f6013a81bd9a331a11989fe4bce7d7f0342808ca35feb2a87f24ca9 template=1 -->
## SDK Capability Reference (Generated)

> Generated from `sdk-manifest.json`, `specs/component.spec.json`, and the family OpenAPI contract by `sdkwork-specs/tools/sync-sdk-docs.mjs`. Do not edit this block by hand; run the sync command after regenerating the SDK.

### Contract

| Fact | Value |
| --- | --- |
| Title | SDKWork RTC App API SDK |
| SDK family | `sdkwork-rtc-app-sdk` |
| SDK owner | `sdkwork-rtc` |
| API authority | `sdkwork-rtc-app-api` |
| Surface | `app-api` |
| API prefix | `/app/v3/api` |
| Protocol | `http-openapi` |
| Auth | dual-token |
| Primary client | `see generated README` |
| License | `AGPL-3.0-or-later` |

### Resource Operations

| Resource | Action | HTTP | Auth | Call path | Summary |
| --- | --- | --- | --- | --- | --- |
| `rtcMediaSessions.rtc.mediaSessions` | `list` | `GET /app/v3/api/rtc/media_sessions` | dual-token | `rtcMediaSessions.rtc.mediaSessions.list` | Rtc media Sessions list. |
| `rtcMediaSessions.rtc.mediaSessions` | `create` | `POST /app/v3/api/rtc/media_sessions` | dual-token | `rtcMediaSessions.rtc.mediaSessions.create` | Rtc media Sessions create. |
| `rtcMediaSessions.rtc.mediaSessions` | `retrieve` | `GET /app/v3/api/rtc/media_sessions/{mediaSessionId}` | dual-token | `rtcMediaSessions.rtc.mediaSessions.retrieve` | Rtc media Sessions retrieve. |
| `rtcMediaSessions.rtc.mediaSessions.completionRecord` | `retrieve` | `GET /app/v3/api/rtc/media_sessions/{mediaSessionId}/completion_record` | dual-token | `rtcMediaSessions.rtc.mediaSessions.completionRecord.retrieve` | Rtc media Sessions completion Record retrieve. |
| `rtcParticipantCredentials.rtc.mediaSessions.participantCredentials` | `create` | `POST /app/v3/api/rtc/media_sessions/{mediaSessionId}/participants/{participantId}/credential` | dual-token | `rtcParticipantCredentials.rtc.mediaSessions.participantCredentials.create` | Rtc media Sessions participant Credentials create. |
| `rtcRecordingArtifacts.rtc.mediaSessions.recordingArtifacts` | `list` | `GET /app/v3/api/rtc/media_sessions/{mediaSessionId}/recording_artifacts` | dual-token | `rtcRecordingArtifacts.rtc.mediaSessions.recordingArtifacts.list` | Rtc media Sessions recording Artifacts list. |
| `rtcProviderProfiles.rtc.providerProfiles.active` | `list` | `GET /app/v3/api/rtc/provider_profiles/active` | dual-token | `rtcProviderProfiles.rtc.providerProfiles.active.list` | Rtc provider Profiles active list. |
| `rtcRooms.rtc.rooms` | `list` | `GET /app/v3/api/rtc/rooms` | dual-token | `rtcRooms.rtc.rooms.list` | Rtc rooms list. |
| `rtcRooms.rtc.rooms` | `retrieve` | `GET /app/v3/api/rtc/rooms/{roomId}` | dual-token | `rtcRooms.rtc.rooms.retrieve` | Rtc rooms retrieve. |

### Language Packages

| Language | Package | Install | Workspace | Status |
| --- | --- | --- | --- | --- |
| TypeScript | `@sdkwork/rtc-app-sdk` | `npm install @sdkwork/rtc-app-sdk` | `sdkwork-rtc-app-sdk-typescript` | materialized |
| Python | `sdkwork-rtc-app-sdk` | `pip install sdkwork-rtc-app-sdk` | `sdkwork-rtc-app-sdk-python` | declared |
| Go | `github.com/sdkwork/sdkwork-rtc-app-sdk` | `go get github.com/sdkwork/sdkwork-rtc-app-sdk` | `sdkwork-rtc-app-sdk-go` | declared |
| Java | `com.sdkwork:sdkwork-rtc-app-sdk` | `mvn dependency:get -Dartifact=com.sdkwork:sdkwork-rtc-app-sdk:LATEST` | `sdkwork-rtc-app-sdk-java` | declared |
| Rust | `sdkwork-rtc-app-sdk` | `cargo add sdkwork-rtc-app-sdk` | `sdkwork-rtc-app-sdk-rust` | declared |
| Dart | `sdkwork_rtc_app_sdk` | `dart pub add sdkwork_rtc_app_sdk` | `sdkwork-rtc-app-sdk-dart` | materialized |

### Dependency SDKs

| Dependency workspace | Role | API authority | API prefix | Packages |
| --- | --- | --- | --- | --- |
| `sdkwork-rtc-sdk` | provider-runtime-sdk | `-` | `null` | go: github.com/sdkwork/sdkwork-rtc-sdk; java: com.sdkwork:sdkwork-rtc-sdk; python: sdkwork-rtc-sdk; rust: sdkwork-rtc-sdk; typescript: @sdkwork/rtc-sdk |
| `sdkwork-drive-app-sdk` | drive-media-resource-app-capability | `sdkwork-drive.app` | `/app/v3/api` | go: github.com/sdkwork/sdkwork-drive-app-sdk; java: com.sdkwork:sdkwork-drive-app-sdk; python: sdkwork-drive-app-sdk; rust: sdkwork-drive-app-sdk; typescript... |

### Agent And Machine Entrypoints

- [AGENTS.md](AGENTS.md) — agent integration guide
- [sdk-capabilities.json](sdk-capabilities.json) — machine-readable capability index
- [rtc-app-sdk-integration/SKILL.md](skills/rtc-app-sdk-integration/SKILL.md) — integration skill (declared in [skills/README.md](skills/README.md))
- Generated language READMEs: `sdkwork-rtc-app-sdk-typescript/generated/server-openapi/README.md`, `sdkwork-rtc-app-sdk-dart/generated/server-openapi/README.md`

### Regenerate And Verify

Run from the repository root:

```bash
node sdks/sdkwork-rtc-app-sdk/bin/generate-sdk.mjs
node ../sdkwork-specs/tools/sync-sdk-docs.mjs --repo .
node ../sdkwork-specs/tools/check-sdk-docs-standard.mjs --repo .
```

### License

`AGPL-3.0-or-later` — see repository [LICENSE](../../LICENSE).
<!-- sdkwork:sdk-docs:end -->
