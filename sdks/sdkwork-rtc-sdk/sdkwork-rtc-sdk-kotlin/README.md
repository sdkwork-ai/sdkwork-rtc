# SDKWork RTC SDK Kotlin Workspace

Language: `kotlin`

Planned public package:

- `com.sdkwork:rtc-sdk`

Current boundary:

- control SDK support: yes
- runtime bridge support: reserved
- maturity tier: reserved

Current role:

- Reserved workspace skeleton
- provider metadata and driver selection standards
- reserved Kotlin language boundary for Android runtime bridge integration
- no runtime bridge is claimed in the current landing
- code-level RtcStandardContract scaffold keeps provider-neutral core abstractions fixed before runtime bridge landing
- metadata scaffold fixes provider catalog, capability catalog, provider extension catalog, and provider selection skeleton boundaries before runtime bridge landing
- resolution scaffold fixes metadata-only driver manager, data source, provider support, and provider package loader boundaries before runtime bridge landing

This workspace is the reserved Kotlin standard boundary for provider metadata, driver selection, and future Android runtime bridge integration.

Default provider contract:

- default provider key: `volcengine`
- default plugin id: `rtc-volcengine`
- default driver id: `sdkwork-rtc-driver-volcengine`
- language metadata and selection scaffolds must preserve that assembly-driven default
  provider identity for future runtime bridge landings


Language workspace catalog:

- workspace catalog: `src/main/kotlin/com/sdkwork/rtc/metadata/RtcLanguageWorkspaceCatalog.kt`
- workspace catalog entries also keep `workspaceCatalogRelativePath`,
  `defaultProviderContract`, `providerSelectionContract`, `providerSupportContract`,
  `providerActivationContract`, any declared `runtimeBaseline`,
  `providerPackageBoundaryContract`, and any declared
  `metadataScaffold`, `resolutionScaffold`, `providerPackageBoundary`, and
  `providerPackageScaffold` boundaries so consumers can inspect official assembly-driven module
  locations, workspace-wide default provider identity, selection precedence, support-status
  vocabulary, activation-status vocabulary, runtime-baseline integration details, and
  package-boundary vocabulary without rereading the
  assembly.



Provider package boundary:

- mode: `scaffold-per-provider-package`
- root public policy: `none`
- lifecycle status terms: `future-runtime-bridge-only`
- runtime bridge status terms: `reserved`


Package scaffold:

- build system: gradle-kotlin-dsl
- manifest: `build.gradle.kts`
- contract scaffold: `src/main/kotlin/com/sdkwork/rtc/standard/RtcStandardContract.kt`


Metadata scaffold:

- provider catalog: `src/main/kotlin/com/sdkwork/rtc/metadata/RtcProviderCatalog.kt`
- provider package catalog: `src/main/kotlin/com/sdkwork/rtc/metadata/RtcProviderPackageCatalog.kt`
- provider activation catalog: `src/main/kotlin/com/sdkwork/rtc/metadata/RtcProviderActivationCatalog.kt`
- capability catalog: `src/main/kotlin/com/sdkwork/rtc/metadata/RtcCapabilityCatalog.kt`
- provider extension catalog: `src/main/kotlin/com/sdkwork/rtc/metadata/RtcProviderExtensionCatalog.kt`
- provider selection: `src/main/kotlin/com/sdkwork/rtc/metadata/RtcProviderSelection.kt`
- lookup helper naming contract: `lookupHelperNamingStandard`
- lookup helper naming profiles: `lower-camel-rtc`, `upper-camel-rtc`, `snake-case-rtc`
- explicit lookup helpers stay mandatory for metadata catalogs:
  provider catalog by provider key, provider package by provider key,
  provider activation by provider key, capability descriptor by capability key,
  provider extension catalog by extension key and provider key, provider URL parsing,
  provider selection resolution, provider support resolution, provider package loading, and
  language workspace by language
- helper naming stays language-idiomatic while preserving the same semantics:
  `getRtc...` for Flutter/Java/Swift/Kotlin, `GetRtc...` for C#/Go, and `get_rtc...` for Rust/Python


Resolution scaffold:

- driver manager: `src/main/kotlin/com/sdkwork/rtc/metadata/RtcDriverManager.kt`
- data source: `src/main/kotlin/com/sdkwork/rtc/metadata/RtcDataSource.kt`
- provider support: `src/main/kotlin/com/sdkwork/rtc/metadata/RtcProviderSupport.kt`
- provider package loader: `src/main/kotlin/com/sdkwork/rtc/metadata/RtcProviderPackageLoader.kt`


Provider package scaffold:

- scaffold: `providers/provider-package-scaffold.md`
- directory pattern: `providers/rtc-sdk-provider-{providerKey}`
- package pattern: `com.sdkwork:rtc-sdk-provider-{providerKey}`
- manifest file name: `build.gradle.kts`
- readme file name: `README.md`
- source file pattern: `src/main/kotlin/com/sdkwork/rtc/provider/{providerKey}/RtcProvider{providerPascal}PackageContract.kt`
- source symbol pattern: `RtcProvider{providerPascal}PackageContract`
- template tokens: `{providerKey}`
- source template tokens: `{providerKey}`, `{providerPascal}`
- status: `future-runtime-bridge-only`
- runtime bridge status: `reserved`
- root public exposure: `false`


Standards references:

- `../docs/provider-adapter-standard.md`
- `../docs/multilanguage-capability-matrix.md`

<!-- sdkwork:sdk-docs:start -->
<!-- sdkwork-docs:hash=08069878432242b8fba1583ba154e5b7db9da7925a56167bd7abe5413175835d template=1 -->
## sdkwork-rtc-sdk — Kotlin

> Generated by `sdkwork-specs/tools/sync-sdk-docs.mjs` from `sdk-manifest.json` and the generated language package. Do not edit by hand.

### Package

| Fact | Value |
| --- | --- |
| SDK family | `sdkwork-rtc-sdk` |
| Language | Kotlin (`kotlin`) |
| Consumer package | `com.sdkwork:rtc-sdk` |
| Transport package | `sdkwork-rtc-sdk-generated-typescript` |
| Workspace | `sdkwork-rtc-sdk-kotlin` |
| Generated output | `sdkwork-rtc-sdk-kotlin/generated/server-openapi` |
| Materialization | materialized |
| API authority | `sdkwork-rtc-api` |
| API prefix | `-` |
| Auth modes | not declared in OpenAPI contract (see generated package README) |

### Install

```bash
implementation("com.sdkwork:rtc-sdk:LATEST")
```

### Quick Start

The generated package README is not present in this checkout at `generated/server-openapi/README.md`. Generate the SDK with the family generation wrapper, then read `generated/server-openapi/README.md` for the Kotlin constructor and call examples.

### Authentication

Declared auth modes: not declared in OpenAPI contract (see generated package README).

- Credentials are bound once at bootstrap through the generated token manager hook or credential provider; never pass raw auth headers per call.
- Tenant/organization context is derived by the server from verified tokens; do not send tenant selector parameters.
- Errors follow the SDKWork `ProblemDetail` shape (`code`, `traceId`, optional `i18nKey`/`locale`).

### Agent And Machine Entrypoints

- Family agent guide: [AGENTS.md](../AGENTS.md)
- Capability index: [sdk-capabilities.json](../sdk-capabilities.json)
- Integration skill: [rtc-sdk-integration/SKILL.md](../skills/rtc-sdk-integration/SKILL.md)
- Generated package README: not present in this checkout

### License

`AGPL-3.0-or-later` — see repository [LICENSE](../../../LICENSE).
<!-- sdkwork:sdk-docs:end -->
