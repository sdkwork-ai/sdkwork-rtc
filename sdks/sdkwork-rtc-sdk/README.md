# SDKWork RTC SDK Workspace

`sdkwork-rtc-sdk` is the provider-standard RTC media runtime workspace for SDKWork.

It is not an OpenAPI-generated HTTP SDK family. It owns provider-neutral media contracts,
provider catalogs, provider package loader contracts, capability negotiation, and language
scaffold standards.
Business conversation delivery, invite lifecycle, session state, and user workflow orchestration
belong to the owning IM SDK and service layer.

## Scope

This workspace owns:

- provider-neutral contracts: `RtcProviderDriver`, `RtcDriverManager`, `RtcDataSource`,
  `RtcClient`, `RtcProviderMetadata`, `RtcSdkException`, and `unwrap()`
- provider discovery, provider selection, provider support classification, and provider package
  lookup contracts
- provider capability metadata and capability negotiation status
- stable media runtime methods: `join`, `leave`, `publish`, `unpublish`, `startScreenShare`,
  `stopScreenShare`, `muteAudio`, and `muteVideo`
- runtime immutability rules for assembly-driven metadata and runtime context snapshots
- TypeScript and Flutter provider-plugin media runtime baselines
- reserved scaffold boundaries for Rust, Java, C#, Swift, Kotlin, Go, and Python
- documentation and verification assets generated from `sdk-manifest.json`

This workspace does not own:

- app HTTP endpoints
- user invite workflows
- conversation delivery
- business lifecycle state
- token/session login for an application websocket
- provider media engine reimplementation

## Architecture

The current standard follows a JDBC-style provider model:

- `RtcProviderDriver`
- `RtcDriverManager`
- `RtcDataSource`
- `RtcClient`
- `RtcProviderMetadata`
- `RtcSdkException`
- `unwrap()`

Applications supply provider room identifiers, participant identifiers, and provider credentials
from their own authenticated domain flow. RTC SDK objects consume those inputs and drive media
runtime behavior through the selected provider adapter.

## Materialization

The root materializer keeps docs, catalog source files, workspace READMEs, and reserved-language
scaffolds aligned to `sdk-manifest.json`:

```powershell
node .\bin\materialize-sdk.mjs
```

Generated and materialized files must be changed through the assembly or generator source, not by
editing generated output in place.

## Verification

Use these commands from the SDK family root:

```powershell
node .\bin\materialize-sdk.mjs
node .\test\verify-sdk-automation.test.mjs
node .\bin\verify-sdk.mjs
node .\bin\smoke-sdk.mjs
```

Fast runtime smoke commands:

cd .\sdkwork-rtc-sdk-typescript && npm run smoke
cd .\sdkwork-rtc-sdk-flutter && flutter analyze

Required runtime smoke steps:

- `cd .\sdkwork-rtc-sdk-typescript && npm run smoke`

Optional runtime smoke steps:

- `cd .\sdkwork-rtc-sdk-flutter && flutter analyze`

## Current Runtime Baselines

- TypeScript: `@sdkwork/rtc-sdk` stays provider-neutral and loads concrete media runtime adapters
  through provider plugin packages such as `@sdkwork/rtc-sdk-provider-volcengine`.
- Flutter: `rtc_sdk` stays provider-neutral; provider-specific native bridges belong to plugin
  packages such as `rtc_sdk_provider_volcengine`.
- Reserved languages: catalog, provider package, provider selection, provider support, and loader
  scaffolds only until their runtime bridge is verified.

## Boundary Rule

RTC SDK package exports must stay media-runtime focused. If a consumer needs business call
workflow, it must integrate the owning IM SDK facade and pass only media-room inputs into this SDK.

<!-- sdkwork:sdk-docs:start -->
<!-- sdkwork-docs:hash=08069878432242b8fba1583ba154e5b7db9da7925a56167bd7abe5413175835d template=1 -->
## SDK Capability Reference (Generated)

> Generated from `sdk-manifest.json`, `specs/component.spec.json`, and the family OpenAPI contract by `sdkwork-specs/tools/sync-sdk-docs.mjs`. Do not edit this block by hand; run the sync command after regenerating the SDK.

### Contract

| Fact | Value |
| --- | --- |
| Title | RTC Provider Standard SDK |
| SDK family | `sdkwork-rtc-sdk` |
| SDK owner | `sdkwork-rtc` |
| API authority | `sdkwork-rtc-api` |
| Surface | `open-api` |
| API prefix | `-` |
| Protocol | `http-openapi` |
| Auth | not declared in OpenAPI contract (see generated package README) |
| Primary client | `see generated README` |
| License | `AGPL-3.0-or-later` |

### Resource Operations

No HTTP operations are declared in this family's OpenAPI contract (RPC or manual-provider SDK). See the generated language READMEs and dependency SDKs for the callable surface.

### Language Packages

| Language | Package | Install | Workspace | Status |
| --- | --- | --- | --- | --- |
| TypeScript | `@sdkwork/rtc-sdk` | `npm install @sdkwork/rtc-sdk` | `sdkwork-rtc-sdk-typescript` | materialized |
| Python | `sdkwork-rtc-sdk` | `pip install sdkwork-rtc-sdk` | `sdkwork-rtc-sdk-python` | materialized |
| Go | `github.com/sdkwork/rtc-sdk` | `go get github.com/sdkwork/rtc-sdk` | `sdkwork-rtc-sdk-go` | materialized |
| Java | `com.sdkwork:rtc-sdk` | `mvn dependency:get -Dartifact=com.sdkwork:rtc-sdk:LATEST` | `sdkwork-rtc-sdk-java` | materialized |
| Kotlin | `com.sdkwork:rtc-sdk` | `implementation("com.sdkwork:rtc-sdk:LATEST")` | `sdkwork-rtc-sdk-kotlin` | materialized |
| Rust | `rtc_sdk` | `cargo add rtc_sdk` | `sdkwork-rtc-sdk-rust` | materialized |
| C# | `Sdkwork.Rtc.Sdk` | `dotnet add package Sdkwork.Rtc.Sdk` | `sdkwork-rtc-sdk-csharp` | materialized |
| Swift | `RtcSdk` | `# Add package dependency: RtcSdk` | `sdkwork-rtc-sdk-swift` | materialized |
| Flutter | `rtc_sdk` | `flutter pub add rtc_sdk` | `sdkwork-rtc-sdk-flutter` | materialized |

### Dependency SDKs

No dependency SDKs declared (`sdkDependencies: []`).

### Agent And Machine Entrypoints

- [AGENTS.md](AGENTS.md) — agent integration guide
- [sdk-capabilities.json](sdk-capabilities.json) — machine-readable capability index
- [rtc-sdk-integration/SKILL.md](skills/rtc-sdk-integration/SKILL.md) — integration skill (declared in [skills/README.md](skills/README.md))

### Regenerate And Verify

Run from the repository root:

```bash
node ../sdkwork-specs/tools/sync-sdk-docs.mjs --repo .
node ../sdkwork-specs/tools/check-sdk-docs-standard.mjs --repo .
```

### License

`AGPL-3.0-or-later` — see repository [LICENSE](../../LICENSE).
<!-- sdkwork:sdk-docs:end -->
