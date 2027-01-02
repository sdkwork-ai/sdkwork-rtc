use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use sdkwork_communication_rtc_service::{
    NoopRtcPersistencePort, ProviderHealthSnapshot, RtcActiveSessionTracker, RtcContractError,
    RtcCreateMediaSessionRequest, RtcListPage, RtcListWindow, RtcListWindowParams,
    RtcMediaArtifact, RtcMediaArtifactDescriptor, RtcMediaParticipant, RtcMediaSession,
    RtcMediaSessionCompletionInput, RtcMediaSessionCompletionRecord, RtcMediaSessionEndSource,
    RtcMediaSessionIdempotencyClaim, RtcMediaSessionIdempotencyRecord, RtcMediaSessionMode,
    RtcMediaSessionStatus, RtcMediaTrack, RtcMediaTrackKind, RtcMediaTrackSource,
    RtcMediaTrackStatus, RtcParticipantCredential, RtcParticipantCredentialContext,
    RtcParticipantRole, RtcParticipantState, RtcPersistenceChangeSet, RtcPersistenceError,
    RtcPersistencePort, RtcProviderAccount, RtcProviderAccountCommand,
    RtcProviderAccountDisableRequest, RtcProviderAccountStatus, RtcProviderApplication,
    RtcProviderApplicationCommand, RtcProviderApplicationDisableRequest,
    RtcProviderApplicationStatus, RtcProviderCapabilitySnapshot, RtcProviderCredential,
    RtcProviderCredentialCommand, RtcProviderCredentialRevokeRequest, RtcProviderCredentialRole,
    RtcProviderCredentialStatus, RtcProviderEventKind, RtcProviderHealthStatus, RtcProviderProfile,
    RtcProviderProfileCommand, RtcProviderProfileDisableRequest, RtcProviderProfileStatus,
    RtcProviderProfileVerification, RtcProviderProfileVerifyCheck,
    RtcProviderProfileVerifyCheckStatus, RtcProviderProfileVerifyKind,
    RtcProviderProfileVerifyRequest, RtcProviderProfileVerifyResult, RtcProviderQueryJobRecord,
    RtcProviderQueryKind, RtcProviderQueryRequest, RtcProviderQueryResult,
    RtcProviderQuerySnapshotRecord, RtcProviderWebhookEvent, RtcProviderWebhookEventRecord,
    RtcProviderWebhookParseRequest, RtcProviderWebhookVerifyRequest, RtcQualitySample,
    RtcRecordingArtifactExportRequest, RtcRecordingArtifactHardDeletePort,
    RtcRecordingArtifactKind, RtcRecordingArtifactLifecycleReconcileResult,
    RtcRecordingArtifactStatus, RtcRecordingLifecycleAction, RtcRecordingLifecycleReconcileQuery,
    RtcRoom, RtcRoomStatus, RtcRuntimeLoadRequest, RtcScopedListQuery,
    RtcSessionTokenGrantRevocation, RtcStaleMediaSessionReconcileQuery, RtcTenantOrganizationScope,
    apply_list_window, assert_session_token_grant_matches_credential,
    build_session_token_grant_from_credential, evaluate_recording_lifecycle_action,
    load_provider_config_schema, load_recording_policy_settings_from_env,
    media_session_create_idempotency_payload_hash, media_session_idempotency_record_id,
    participant_credential_issue_idempotency_key,
    participant_credential_issue_idempotency_payload_hash, recording_lifecycle_cutoff_rfc3339,
    rfc3339_age_ms, rtc_allows_development_provider_placeholders,
    rtc_allows_in_memory_only_runtime, rtc_runtime_environment, session_reconcile_cutoff_rfc3339,
    utc_now_rfc3339_millis, validate_provider_webhook_freshness,
};
use sdkwork_routes_rtc_app_api::service::{
    RtcActiveProviderProfileListData, RtcAppApiError, RtcAppApiFuture, RtcAppApiService,
    RtcAppListQuery, RtcCreateAppMediaSessionRequest, RtcCreateAppRoomRequest,
    RtcIssueParticipantCredentialRequest, RtcListRequest,
    RtcMediaArtifactListData as RtcAppMediaArtifactListData, RtcMediaSessionListData,
    RtcRoomListData,
};
use sdkwork_routes_rtc_backend_api::service::{
    RtcBackendApiError, RtcBackendApiFuture, RtcBackendApiService, RtcBackendListQuery,
    RtcBackendListRequest, RtcCloseMediaSessionRequest, RtcCreateRoomCommand, RtcListData,
    RtcMediaArtifactListData, RtcMediaSessionListData as RtcBackendMediaSessionListData,
    RtcProviderAccountListData, RtcProviderApplicationListData, RtcProviderCredentialListData,
    RtcProviderDefaultsCommand, RtcProviderDefaultsReport, RtcProviderProfileListData,
    RtcProviderQueryJobCreateRequest, RtcProviderQuerySnapshotListData, RtcProviderRoute,
    RtcProviderRouteCommand, RtcProviderRouteDisableRequest, RtcProviderRouteListData,
    RtcProviderRouteStatus, RtcProviderWebhookEventListData, RtcProviderWebhookIngress,
    RtcQualitySampleListData, RtcRoomListData as RtcBackendRoomListData,
};

use crate::plugin_registry::{RtcProviderPluginRegistry, RtcProviderPluginRegistryError};
use crate::secret_envelope;
use crate::secret_resolver::{RtcSecretStore, SharedRtcSecretResolver};

const RTC_PROVIDER_ROUTE_TYPE_REGION: &str = "region";
const RTC_SESSION_RECONCILE_ACTOR: &str = "rtc-session-reconciliation";
const RTC_RECORDING_LIFECYCLE_RECONCILE_ACTOR: &str = "rtc-recording-lifecycle-reconciliation";
const DEFAULT_SESSION_MAX_AGE_SECONDS: u64 = 86_400;
const DEFAULT_SESSION_RECONCILE_GRACE_SECONDS: u64 = 900;
const DEFAULT_SESSION_PREPARING_MAX_AGE_SECONDS: u64 = 1_800;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RtcSessionReconcileResult {
    pub scanned: usize,
    pub closed: usize,
    pub skipped: usize,
    pub provider_queried: usize,
    pub provider_synced: usize,
    pub compensated: usize,
    pub failures: Vec<String>,
}

#[derive(Clone)]
pub struct RtcProductService {
    registry: RtcProviderPluginRegistry,
    persistence: Arc<dyn RtcPersistencePort>,
    persistence_enabled: bool,
    secret_resolver: SharedRtcSecretResolver,
    secret_store: Arc<RtcSecretStore>,
    active_session_tracker: RtcActiveSessionTracker,
    // std::sync::Mutex is used intentionally: all lock guards are dropped before
    // any .await point, so this never blocks the async runtime executor.
    state: Arc<Mutex<RtcProductState>>,
}

impl RtcProductService {
    pub fn new(registry: RtcProviderPluginRegistry) -> Self {
        let secret_store = Arc::new(RtcSecretStore::new());
        let secret_resolver: SharedRtcSecretResolver = secret_store.clone();
        Self {
            registry,
            persistence: Arc::new(NoopRtcPersistencePort),
            persistence_enabled: false,
            secret_resolver,
            secret_store,
            active_session_tracker: RtcActiveSessionTracker::default(),
            state: Arc::new(Mutex::new(RtcProductState::default())),
        }
    }

    pub fn with_persistence(mut self, persistence: Arc<dyn RtcPersistencePort>) -> Self {
        self.persistence = persistence;
        self.persistence_enabled = true;
        self
    }

    pub fn with_secret_resolver(mut self, secret_resolver: SharedRtcSecretResolver) -> Self {
        self.secret_resolver = secret_resolver;
        self
    }

    /// Runtime secret store populated from sealed provider credentials.
    pub fn secret_store(&self) -> Arc<RtcSecretStore> {
        self.secret_store.clone()
    }

    pub async fn hydrate_from_persistence(
        &self,
        tenant_id: String,
        organization_id: String,
    ) -> Result<(), RtcPersistenceError> {
        let hydrated_scope = (tenant_id.clone(), organization_id.clone());
        let snapshot = self
            .persistence
            .load_runtime_snapshot(RtcRuntimeLoadRequest {
                tenant_id,
                organization_id,
            })
            .await?;
        if snapshot.is_empty() {
            let mut state = self.state.lock().expect("rtc product state lock");
            state.hydrated_scopes.insert(hydrated_scope);
            return Ok(());
        }
        let mut active_sessions = Vec::new();
        let mut state = self.state.lock().expect("rtc product state lock");
        state.hydrated_scopes.insert(hydrated_scope);
        for room in snapshot.rooms {
            state.rooms.insert(room.id.clone(), room);
        }
        for session in snapshot.media_sessions {
            if !matches!(
                session.status,
                RtcMediaSessionStatus::Ended | RtcMediaSessionStatus::Failed
            ) {
                active_sessions.push((session.tenant_id.clone(), session.id.clone()));
            }
            state.sessions.insert(session.id.clone(), session);
        }
        for (session_id, version) in snapshot.media_session_persist_versions {
            state.session_versions.insert(session_id, version);
        }
        for participant in snapshot.media_participants {
            state.participants.insert(
                participant_state_key(participant.session_id.as_str(), participant.id.as_str()),
                participant,
            );
        }
        for track in snapshot.media_tracks {
            state.tracks.insert(track.id.clone(), track);
        }
        for artifact in snapshot.media_artifacts {
            state.artifacts.insert(artifact.id.clone(), artifact);
        }
        for sample in snapshot.quality_samples {
            state.quality_samples.insert(sample.id.clone(), sample);
        }
        for completion in snapshot.completion_records {
            state
                .completion_records
                .insert(completion.id.clone(), completion);
        }
        for account in snapshot.provider_accounts {
            state.provider_accounts.insert(account.id.clone(), account);
        }
        for application in snapshot.provider_applications {
            state
                .provider_applications
                .insert(application.id.clone(), application);
        }
        let mut sealed_credentials = Vec::new();
        for credential in snapshot.provider_credentials {
            if let Some(secret_ciphertext) = credential.secret_ciphertext.clone() {
                if !secret_ciphertext.trim().is_empty() {
                    sealed_credentials.push((
                        credential.tenant_id.clone(),
                        credential.organization_id.clone(),
                        credential.credential_ref.clone(),
                        secret_ciphertext,
                    ));
                }
            }
            state
                .provider_credentials
                .insert(credential.id.clone(), credential);
        }
        for profile in snapshot.provider_profiles {
            state.provider_profiles.insert(profile.id.clone(), profile);
        }
        for route in snapshot.provider_routes {
            state.provider_routes.insert(route.id.clone(), route);
        }
        for event in snapshot.webhook_events {
            state
                .webhook_dedupe_keys
                .insert(webhook_record_dedupe_key(&event));
            state.webhook_events.insert(event.id.clone(), event);
        }
        for job in snapshot.provider_query_jobs {
            state.query_jobs.insert(job.id.clone(), job);
        }
        for snapshot_record in snapshot.provider_query_snapshots {
            state
                .query_snapshots
                .insert(snapshot_record.id.clone(), snapshot_record);
        }
        for record in snapshot.media_session_idempotencies {
            state.create_idempotency.insert(
                media_session_idempotency_key(
                    record.tenant_id.as_str(),
                    record.organization_id.as_str(),
                    record.idempotency_key.as_str(),
                ),
                RtcMediaSessionIdempotencyCacheEntry {
                    media_session_id: record.media_session_id,
                    payload_hash: record.payload_hash,
                },
            );
        }
        drop(state);
        for (tenant_id, organization_id, secret_ref, secret_ciphertext) in sealed_credentials {
            if let Ok(plaintext) = secret_envelope::open(&secret_ciphertext) {
                for (field_ref, field_secret) in
                    decode_credential_secret_fields(secret_ref.as_str(), plaintext.as_str())
                {
                    self.secret_store.insert_scoped(
                        tenant_id.as_str(),
                        organization_id.as_str(),
                        field_ref.as_str(),
                        field_secret.as_str(),
                    );
                }
            }
        }
        for (tenant_id, session_id) in active_sessions {
            self.active_session_tracker
                .open(tenant_id.as_str(), session_id.as_str());
        }
        Ok(())
    }

    async fn ensure_scope_hydrated(
        &self,
        tenant_id: &str,
        organization_id: &str,
    ) -> Result<(), RtcProductError> {
        if !self.persistence_enabled {
            return Ok(());
        }
        let scope = (tenant_id.to_string(), organization_id.to_string());
        {
            let state = self.state.lock().expect("rtc product state lock");
            if state.hydrated_scopes.contains(&scope) {
                return Ok(());
            }
        }
        self.hydrate_from_persistence(scope.0.clone(), scope.1.clone())
            .await
            .map_err(RtcProductError::from)?;
        let mut state = self.state.lock().expect("rtc product state lock");
        state.hydrated_scopes.insert(scope);
        Ok(())
    }

    async fn ensure_webhook_scope_hydrated(
        &self,
        event: &RtcProviderWebhookEvent,
    ) -> Result<(), RtcBackendApiError> {
        if !self.persistence_enabled {
            return Ok(());
        }
        let profile_id = event
            .provider_profile_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty());
        let session_id = event
            .rtc_session_id
            .clone()
            .or_else(|| {
                event.provider_session_id.as_deref().and_then(|value| {
                    value
                        .split_once(':')
                        .and_then(|(provider, rtc_session_id)| {
                            (provider == event.provider && !rtc_session_id.is_empty())
                                .then(|| rtc_session_id.to_string())
                        })
                })
            })
            .filter(|value| !value.is_empty());
        let room_id = event
            .room_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty());
        let (profile_missing, session_missing, room_missing) = {
            let state = self.state.lock().expect("rtc product state lock");
            (
                profile_id.is_some_and(|id| !state.provider_profiles.contains_key(id)),
                session_id
                    .as_deref()
                    .is_some_and(|id| !state.sessions.contains_key(id)),
                room_id.is_some_and(|id| !state.rooms.contains_key(id)),
            )
        };
        let mut scopes = Vec::new();
        if profile_missing
            && let Some(profile_id) = profile_id
            && let Some(profile) = self
                .persistence
                .find_provider_profile_by_id(profile_id)
                .await
                .map_err(RtcProductError::from)
                .map_err(backend_error_from_product)?
        {
            scopes.push(RtcTenantOrganizationScope {
                tenant_id: profile.tenant_id,
                organization_id: profile.organization_id,
            });
        }
        if session_missing
            && let Some(session_id) = session_id.as_deref()
            && let Some(scope) = self
                .persistence
                .find_media_session_scope_by_id(session_id)
                .await
                .map_err(RtcProductError::from)
                .map_err(backend_error_from_product)?
        {
            scopes.push(scope);
        }
        if room_missing
            && let Some(room_id) = room_id
            && let Some(scope) = self
                .persistence
                .find_room_scope_by_id(room_id)
                .await
                .map_err(RtcProductError::from)
                .map_err(backend_error_from_product)?
        {
            scopes.push(scope);
        }
        for scope in scopes {
            self.ensure_scope_hydrated(scope.tenant_id.as_str(), scope.organization_id.as_str())
                .await
                .map_err(backend_error_from_product)?;
        }
        Ok(())
    }

    pub async fn list_reconcile_scopes(
        &self,
    ) -> Result<Vec<RtcTenantOrganizationScope>, RtcPersistenceError> {
        if let Ok(raw) = std::env::var("SDKWORK_RTC_RECONCILE_TENANT_SCOPES") {
            let scopes = parse_reconcile_tenant_scopes(raw.as_str())
                .map_err(RtcPersistenceError::Unavailable)?;
            if !scopes.is_empty() {
                return Ok(scopes);
            }
        }
        let mut scopes = self.persistence.list_active_reconcile_scopes().await?;
        if scopes.is_empty() {
            scopes.push(RtcTenantOrganizationScope {
                tenant_id: std::env::var("SDKWORK_RTC_RECONCILE_TENANT_ID")
                    .or_else(|_| std::env::var("SDKWORK_RTC_HYDRATE_TENANT_ID"))
                    .unwrap_or_else(|_| "default".into()),
                organization_id: std::env::var("SDKWORK_RTC_RECONCILE_ORGANIZATION_ID")
                    .or_else(|_| std::env::var("SDKWORK_RTC_HYDRATE_ORGANIZATION_ID"))
                    .unwrap_or_else(|_| "default".into()),
            });
        }
        Ok(scopes)
    }

    pub async fn hydrate_for_reconciliation(&self) -> Result<usize, RtcPersistenceError> {
        let scopes = self.list_reconcile_scopes().await?;
        for scope in &scopes {
            self.hydrate_from_persistence(scope.tenant_id.clone(), scope.organization_id.clone())
                .await?;
        }
        Ok(scopes.len())
    }

    pub async fn reconcile_stale_media_sessions(
        &self,
    ) -> Result<RtcSessionReconcileResult, String> {
        self.reconcile_stale_media_sessions_impl()
            .await
            .map_err(product_error_message)
    }

    pub async fn reconcile_recording_artifact_lifecycle(
        &self,
        hard_delete_port: Option<&dyn RtcRecordingArtifactHardDeletePort>,
    ) -> Result<RtcRecordingArtifactLifecycleReconcileResult, String> {
        self.reconcile_recording_artifact_lifecycle_impl(hard_delete_port)
            .await
            .map_err(product_error_message)
    }

    pub fn seed_default_room(
        self,
        tenant_id: impl Into<String>,
        organization_id: impl Into<String>,
        owner_user_id: impl Into<String>,
    ) -> Self {
        let tenant_id = tenant_id.into();
        let organization_id = organization_id.into();
        let owner_user_id = owner_user_id.into();
        let room = RtcRoom {
            id: "room-default".to_string(),
            tenant_id,
            organization_id,
            owner_user_id,
            title: "Default RTC room".to_string(),
            status: RtcRoomStatus::Active,
        };
        self.state
            .lock()
            .expect("rtc product state lock")
            .rooms
            .insert(room.id.clone(), room);
        self
    }

    fn list_rooms_impl(
        &self,
        request: RtcListRequest,
    ) -> impl std::future::Future<Output = Result<RtcRoomListData, RtcAppApiError>> + Send {
        let service = self.clone();
        async move {
            if service.persistence_enabled {
                let page = service
                    .persistence
                    .list_rooms_page(scoped_query_from_list(&request))
                    .await
                    .map_err(app_error_from_persistence)?;
                return Ok(RtcRoomListData {
                    items: page.items,
                    next_cursor: page.next_cursor,
                });
            }

            let state = service.state.lock().expect("rtc product state lock");
            let items = state
                .rooms
                .values()
                .filter(|room| {
                    room.tenant_id == request.tenant_id
                        && organization_matches(
                            &room.organization_id,
                            request.organization_id.as_deref(),
                        )
                        && room_matches_list_filters(room, &request)
                })
                .cloned()
                .collect::<Vec<_>>();
            let window = paginate_app_list(
                items,
                &RtcListWindowParams::from(&request),
                |room| {
                    vec![
                        room.id.clone(),
                        room.title.clone(),
                        format!("{:?}", room.status),
                    ]
                },
                |room, field| match field {
                    "title" => room.title.clone(),
                    "status" => format!("{:?}", room.status),
                    _ => room.id.clone(),
                },
            )?;
            Ok(RtcRoomListData {
                items: window.items,
                next_cursor: window.next_cursor,
            })
        }
    }

    async fn create_room_impl(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        owner_user_id: String,
        request: RtcCreateAppRoomRequest,
    ) -> Result<RtcRoom, RtcAppApiError> {
        self.create_room_core(
            tenant_id,
            organization_id,
            owner_user_id,
            request.title,
            request.room_id,
        )
        .await
    }

    async fn create_room_core(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        owner_user_id: String,
        title: String,
        room_id: Option<String>,
    ) -> Result<RtcRoom, RtcAppApiError> {
        let organization_id = organization_id.unwrap_or_else(|| "0".to_string());
        let title = title.trim().to_string();
        if title.is_empty() {
            return Err(RtcAppApiError::BadRequest("title is required".into()));
        }
        let room_id = room_id
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| format!("room-{}", uuid::Uuid::new_v4()));

        {
            let state = self.state.lock().expect("rtc product state lock");
            if state.rooms.contains_key(room_id.as_str()) {
                return Err(RtcAppApiError::Conflict(format!(
                    "RTC room already exists: {room_id}"
                )));
            }
        }

        if self.persistence_enabled {
            let existing = self
                .persistence
                .get_room(
                    tenant_id.as_str(),
                    organization_id.as_str(),
                    room_id.as_str(),
                )
                .await
                .map_err(app_error_from_persistence)?;
            if existing.is_some() {
                return Err(RtcAppApiError::Conflict(format!(
                    "RTC room already exists: {room_id}"
                )));
            }
        }

        let room = RtcRoom {
            id: room_id,
            tenant_id,
            organization_id,
            owner_user_id,
            title,
            status: RtcRoomStatus::Active,
        };
        {
            let mut state = self.state.lock().expect("rtc product state lock");
            state.rooms.insert(room.id.clone(), room.clone());
        }
        self.persist_changes(RtcPersistenceChangeSet {
            rooms: vec![room.clone()],
            ..RtcPersistenceChangeSet::default()
        })
        .await
        .map_err(RtcProductError::from)
        .map_err(app_error_from_product)?;
        Ok(room)
    }

    async fn ensure_room_available(
        &self,
        tenant_id: &str,
        organization_id: &str,
        room_id: &str,
    ) -> Result<(), RtcAppApiError> {
        let cached = {
            let state = self.state.lock().expect("rtc product state lock");
            state.rooms.get(room_id).cloned().filter(|room| {
                room.tenant_id == tenant_id && room.organization_id == organization_id
            })
        };
        if cached.is_some() {
            return Ok(());
        }

        if self.persistence_enabled {
            if let Some(room) = self
                .persistence
                .get_room(tenant_id, organization_id, room_id)
                .await
                .map_err(app_error_from_persistence)?
            {
                let mut state = self.state.lock().expect("rtc product state lock");
                state.rooms.insert(room.id.clone(), room);
                return Ok(());
            }
        }

        Err(RtcAppApiError::NotFound(format!(
            "RTC room not found: {room_id}"
        )))
    }

    async fn retrieve_room_impl(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        room_id: String,
    ) -> Result<RtcRoom, RtcAppApiError> {
        let organization_id = organization_id.unwrap_or_else(|| "0".to_string());
        self.ensure_room_available(
            tenant_id.as_str(),
            organization_id.as_str(),
            room_id.as_str(),
        )
        .await?;
        let state = self.state.lock().expect("rtc product state lock");
        state
            .rooms
            .get(room_id.as_str())
            .cloned()
            .ok_or_else(|| RtcAppApiError::NotFound(format!("RTC room not found: {room_id}")))
    }

    fn list_active_provider_profiles_impl(
        &self,
        request: RtcListRequest,
    ) -> impl std::future::Future<Output = Result<RtcActiveProviderProfileListData, RtcAppApiError>> + Send
    {
        let service = self.clone();
        async move {
            if service.persistence_enabled {
                let page = service
                    .persistence
                    .list_active_provider_profiles_page(scoped_query_from_list(&request))
                    .await
                    .map_err(app_error_from_persistence)?;
                return Ok(RtcActiveProviderProfileListData {
                    items: page.items,
                    next_cursor: page.next_cursor,
                });
            }

            service.ensure_runtime_profiles(&request.tenant_id, request.organization_id.as_deref());
            let state = service.state.lock().expect("rtc product state lock");
            let items = state
                .provider_profiles
                .values()
                .filter(|profile| {
                    profile.tenant_id == request.tenant_id
                        && organization_matches(
                            &profile.organization_id,
                            request.organization_id.as_deref(),
                        )
                        && profile.status == RtcProviderProfileStatus::Active
                        && profile.deleted_at.is_none()
                        && provider_profile_scope_is_active(&state, profile)
                })
                .map(RtcProviderProfile::active_projection)
                .collect::<Vec<_>>();
            let window = paginate_app_list(
                items,
                &RtcListWindowParams::from(&request),
                |profile| {
                    vec![
                        profile.id.clone(),
                        profile.code.clone(),
                        profile.name.clone(),
                        profile.provider.clone(),
                    ]
                },
                |profile, field| match field {
                    "name" => profile.name.clone(),
                    "code" => profile.code.clone(),
                    "provider" => profile.provider.clone(),
                    _ => profile.id.clone(),
                },
            )?;
            Ok(RtcActiveProviderProfileListData {
                items: window.items,
                next_cursor: window.next_cursor,
            })
        }
    }

    fn list_media_sessions_impl(
        &self,
        request: RtcListRequest,
    ) -> impl std::future::Future<Output = Result<RtcMediaSessionListData, RtcAppApiError>> + Send
    {
        let service = self.clone();
        async move {
            if service.persistence_enabled {
                let page = service
                    .persistence
                    .list_media_sessions_page(scoped_query_from_list(&request))
                    .await
                    .map_err(app_error_from_persistence)?;
                return Ok(RtcMediaSessionListData {
                    items: page.items,
                    next_cursor: page.next_cursor,
                });
            }

            let status_filter = parse_media_session_status_filter(request.status.as_deref())
                .map_err(RtcAppApiError::BadRequest)?;
            let created_after_cutoff_age_ms = request
                .created_after
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(|raw| {
                    sdkwork_communication_rtc_service::validate_rfc3339_datetime(raw)
                        .map_err(RtcAppApiError::BadRequest)?;
                    sdkwork_communication_rtc_service::rfc3339_signed_age_ms(raw)
                        .ok_or_else(|| RtcAppApiError::BadRequest("invalid created_after".into()))
                })
                .transpose()?;
            let owner_filter = request
                .owner_user_id
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty());
            let state = service.state.lock().expect("rtc product state lock");
            let items = state
                .sessions
                .values()
                .filter(|session| {
                    session.tenant_id == request.tenant_id
                        && organization_matches(
                            &session.organization_id,
                            request.organization_id.as_deref(),
                        )
                        && status_filter
                            .as_ref()
                            .is_none_or(|status| &session.status == status)
                        && owner_filter.is_none_or(|owner| session.owner_user_id == owner)
                        && created_after_cutoff_age_ms.is_none_or(|cutoff_age_ms| {
                            cutoff_age_ms >= 0
                                && session
                                    .started_at
                                    .as_deref()
                                    .and_then(sdkwork_communication_rtc_service::rfc3339_age_ms)
                                    .is_some_and(|age_ms| {
                                        i64::try_from(age_ms).unwrap_or(i64::MAX) <= cutoff_age_ms
                                    })
                        })
                })
                .map(|session| session_with_participants(&state, session.clone()))
                .collect::<Vec<_>>();
            let window = paginate_app_list(
                items,
                &RtcListWindowParams::from(&request),
                |session| {
                    vec![
                        session.id.clone(),
                        session.room_id.clone(),
                        session.provider_profile_id.clone().unwrap_or_default(),
                        format!("{:?}", session.status),
                    ]
                },
                |session, field| match field {
                    "roomId" | "room_id" => session.room_id.clone(),
                    "provider" | "providerProfileId" | "provider_profile_id" => {
                        session.provider_profile_id.clone().unwrap_or_default()
                    }
                    "status" => format!("{:?}", session.status),
                    _ => session.id.clone(),
                },
            )?;
            Ok(RtcMediaSessionListData {
                items: window.items,
                next_cursor: window.next_cursor,
            })
        }
    }

    async fn create_media_session_impl(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        user_id: String,
        request: RtcCreateAppMediaSessionRequest,
    ) -> Result<RtcMediaSession, RtcAppApiError> {
        let organization_id = organization_id.unwrap_or_else(|| "0".to_string());
        self.ensure_scope_hydrated(&tenant_id, &organization_id)
            .await
            .map_err(app_error_from_product)?;
        if let Some(idempotency_key) = request
            .idempotency_key
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            if let Some(session) = self
                .resolve_idempotent_media_session_create(
                    tenant_id.as_str(),
                    organization_id.as_str(),
                    idempotency_key,
                    &request,
                )
                .await
                .map_err(RtcProductError::from)
                .map_err(app_error_from_product)?
            {
                return Ok(session);
            }
        }

        self.ensure_runtime_profiles(&tenant_id, Some(organization_id.as_str()));
        let (provider_key, provider_profile_id) = self
            .select_provider(
                &tenant_id,
                &organization_id,
                request.provider.as_deref(),
                request.provider_profile_id.as_deref(),
                request.region.as_deref(),
            )
            .map_err(app_error_from_product)?;
        let provider = self
            .registry
            .provider(provider_key.as_str())
            .map_err(app_error_from_registry)?;
        self.ensure_room_available(
            tenant_id.as_str(),
            organization_id.as_str(),
            request.room_id.as_str(),
        )
        .await?;
        let session_id = new_media_session_id();
        let now = utc_now_rfc3339_millis();
        let session = RtcMediaSession {
            id: session_id.clone(),
            room_id: request.room_id.clone(),
            tenant_id: tenant_id.clone(),
            organization_id: organization_id.clone(),
            owner_user_id: user_id.clone(),
            media_mode: request.media_mode.clone(),
            status: RtcMediaSessionStatus::Preparing,
            provider_profile_id: Some(provider_profile_id.clone()),
            provider_session_id: None,
            started_at: Some(now.clone()),
            connected_at: None,
            ended_at: None,
            duration_ms: None,
            end_reason: None,
            end_source: None,
            participant_count: 0,
            max_concurrent_participants: 0,
            quality_summary: None,
            recording_summary: None,
            completion_recorded_at: None,
            last_provider_webhook_event_id: None,
            last_provider_query_job_id: None,
            participants: Vec::new(),
        };
        let mut initial_session_persisted = false;
        if let Some(idempotency_key) = request
            .idempotency_key
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            let payload_hash = media_session_create_idempotency_payload_for_request(&request);
            let claim_record = RtcMediaSessionIdempotencyRecord {
                id: media_session_idempotency_record_id(
                    tenant_id.as_str(),
                    organization_id.as_str(),
                    idempotency_key,
                ),
                tenant_id: tenant_id.clone(),
                organization_id: organization_id.clone(),
                idempotency_key: idempotency_key.to_string(),
                media_session_id: session_id.clone(),
                payload_hash: payload_hash.clone(),
                response_json: String::new(),
                created_at: now.clone(),
            };
            if self.persistence_enabled {
                match self
                    .persistence
                    .prepare_media_session_create_with_idempotency(
                        claim_record,
                        session.clone(),
                        now.clone(),
                    )
                    .await
                    .map_err(RtcProductError::from)
                    .map_err(app_error_from_product)?
                {
                    RtcMediaSessionIdempotencyClaim::Claimed => {
                        initial_session_persisted = true;
                    }
                    RtcMediaSessionIdempotencyClaim::Existing(existing) => {
                        ensure_idempotent_media_session_create_payload_matches(
                            existing.payload_hash.as_str(),
                            payload_hash.as_str(),
                            idempotency_key,
                        )
                        .map_err(app_error_from_product)?;
                        let session = self
                            .get_or_load_session(
                                tenant_id.as_str(),
                                Some(organization_id.as_str()),
                                existing.media_session_id.as_str(),
                            )
                            .await
                            .map_err(app_error_from_product)?;
                        return Ok(session);
                    }
                }
            } else {
                match self
                    .persistence
                    .claim_media_session_create_idempotency(claim_record)
                    .await
                    .map_err(RtcProductError::from)
                    .map_err(app_error_from_product)?
                {
                    RtcMediaSessionIdempotencyClaim::Claimed => {}
                    RtcMediaSessionIdempotencyClaim::Existing(existing) => {
                        ensure_idempotent_media_session_create_payload_matches(
                            existing.payload_hash.as_str(),
                            payload_hash.as_str(),
                            idempotency_key,
                        )
                        .map_err(app_error_from_product)?;
                        let session = self
                            .get_or_load_session(
                                tenant_id.as_str(),
                                Some(organization_id.as_str()),
                                existing.media_session_id.as_str(),
                            )
                            .await
                            .map_err(app_error_from_product)?;
                        return Ok(session);
                    }
                }
            }
            let cache_key = media_session_idempotency_key(
                tenant_id.as_str(),
                organization_id.as_str(),
                idempotency_key,
            );
            let mut state = self.state.lock().expect("rtc product state lock");
            state.create_idempotency.insert(
                cache_key,
                RtcMediaSessionIdempotencyCacheEntry {
                    media_session_id: session_id.clone(),
                    payload_hash,
                },
            );
        }
        {
            let mut state = self.state.lock().expect("rtc product state lock");
            state.sessions.insert(session.id.clone(), session.clone());
            if initial_session_persisted {
                state.session_versions.insert(session.id.clone(), 0);
            }
        }
        if !initial_session_persisted {
            self.persist_changes(RtcPersistenceChangeSet {
                media_sessions: vec![session.clone()],
                ..RtcPersistenceChangeSet::default()
            })
            .await
            .map_err(app_error_from_product)?;
        }

        let (profile_region, profile_access_endpoint) = {
            let state = self.state.lock().expect("rtc product state lock");
            state
                .provider_profiles
                .get(provider_profile_id.as_str())
                .map(|profile| {
                    let overrides = provider_runtime_overrides(&state, profile);
                    (overrides.region, overrides.access_endpoint)
                })
                .unwrap_or((None, None))
        };
        let resolved_region = normalized_optional_filter(request.region.as_deref())
            .map(str::to_owned)
            .or(profile_region);
        let handle = match provider.create_session(RtcCreateMediaSessionRequest {
            tenant_id: tenant_id.clone(),
            rtc_session_id: session_id.clone(),
            media_mode: request.media_mode.clone(),
            room_id: Some(request.room_id.clone()),
            region: resolved_region.clone(),
        }) {
            Ok(mut handle) => {
                if profile_access_endpoint.is_some() {
                    handle.access_endpoint = profile_access_endpoint;
                }
                if resolved_region.is_some() {
                    handle.region = resolved_region;
                }
                handle
            }
            Err(error) => {
                let failed_at = utc_now_rfc3339_millis();
                let failed_session = {
                    let mut state = self.state.lock().expect("rtc product state lock");
                    let stored = state.sessions.get_mut(session_id.as_str()).ok_or_else(|| {
                        RtcAppApiError::NotFound(format!(
                            "RTC media session not found: {session_id}"
                        ))
                    })?;
                    stored.status = RtcMediaSessionStatus::Failed;
                    stored.ended_at = Some(failed_at.clone());
                    stored.end_reason = Some(contract_error_message(&error));
                    stored.end_source = Some(RtcMediaSessionEndSource::Unknown);
                    stored.clone()
                };
                self.persist_changes(RtcPersistenceChangeSet {
                    media_sessions: vec![failed_session],
                    ..RtcPersistenceChangeSet::default()
                })
                .await
                .map_err(RtcProductError::from)
                .map_err(app_error_from_product)?;
                return Err(app_error_from_contract(error));
            }
        };

        let initial_status = if handle.access_endpoint.is_some() {
            RtcMediaSessionStatus::Active
        } else {
            RtcMediaSessionStatus::Preparing
        };
        let connected_at = if handle.access_endpoint.is_some() {
            Some(now.clone())
        } else {
            None
        };
        let provider_session_id = handle.provider_session_id.clone();
        let persist_result = async {
            let (room, provider_profile, session) = {
                let mut state = self.state.lock().expect("rtc product state lock");
                let stored = state.sessions.get_mut(session_id.as_str()).ok_or_else(|| {
                    RtcProductError::NotFound(format!("RTC media session not found: {session_id}"))
                })?;
                stored.status = initial_status;
                stored.connected_at = connected_at;
                stored.provider_session_id = Some(provider_session_id.clone());
                let session = stored.clone();
                (
                    state.rooms.get(session.room_id.as_str()).cloned(),
                    session
                        .provider_profile_id
                        .as_deref()
                        .and_then(|profile_id| state.provider_profiles.get(profile_id))
                        .cloned(),
                    session,
                )
            };
            self.active_session_tracker
                .open(tenant_id.as_str(), session.id.as_str());
            let idempotency_record = request
                .idempotency_key
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(|idempotency_key| RtcMediaSessionIdempotencyRecord {
                    id: media_session_idempotency_record_id(
                        tenant_id.as_str(),
                        organization_id.as_str(),
                        idempotency_key,
                    ),
                    tenant_id: tenant_id.clone(),
                    organization_id: organization_id.clone(),
                    idempotency_key: idempotency_key.to_string(),
                    media_session_id: session.id.clone(),
                    payload_hash: media_session_create_idempotency_payload_for_request(&request),
                    response_json: String::new(),
                    created_at: now.clone(),
                });
            self.persist_changes(RtcPersistenceChangeSet {
                rooms: room.into_iter().collect(),
                media_sessions: vec![session.clone()],
                provider_profiles: provider_profile.into_iter().collect(),
                media_session_idempotencies: idempotency_record.into_iter().collect(),
                ..RtcPersistenceChangeSet::default()
            })
            .await?;
            Ok(session)
        }
        .await;

        if let Err(error) = persist_result {
            let _ = provider.close_session(tenant_id.as_str(), session_id.as_str());
            let failed_at = utc_now_rfc3339_millis();
            let failed_session = {
                let mut state = self.state.lock().expect("rtc product state lock");
                if let Some(stored) = state.sessions.get_mut(session_id.as_str()) {
                    stored.status = RtcMediaSessionStatus::Failed;
                    stored.ended_at = Some(failed_at.clone());
                    stored.end_reason = Some(
                        "RTC provider session persistence failed after provider create".into(),
                    );
                    stored.end_source = Some(RtcMediaSessionEndSource::Unknown);
                    stored.provider_session_id = Some(provider_session_id);
                    stored.clone()
                } else {
                    return Err(app_error_from_product(error));
                }
            };
            self.persist_changes(RtcPersistenceChangeSet {
                media_sessions: vec![failed_session],
                ..RtcPersistenceChangeSet::default()
            })
            .await
            .map_err(app_error_from_product)?;
            return Err(app_error_from_product(error));
        }

        Ok(persist_result.expect("persist_result checked above"))
    }

    fn retrieve_media_session_impl(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        media_session_id: String,
    ) -> impl std::future::Future<Output = Result<RtcMediaSession, RtcAppApiError>> + Send {
        let service = self.clone();
        async move {
            service
                .get_or_load_session(&tenant_id, organization_id.as_deref(), &media_session_id)
                .await
                .map_err(app_error_from_product)
        }
    }

    fn retrieve_completion_record_impl(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        media_session_id: String,
    ) -> impl std::future::Future<Output = Result<RtcMediaSessionCompletionRecord, RtcAppApiError>> + Send
    {
        let service = self.clone();
        async move {
            let cached = {
                let state = service.state.lock().expect("rtc product state lock");
                state
                    .completion_records
                    .get(media_session_id.as_str())
                    .filter(|record| {
                        record.tenant_id == tenant_id
                            && organization_matches(
                                &record.organization_id,
                                organization_id.as_deref(),
                            )
                    })
                    .cloned()
            };
            if let Some(record) = cached {
                return Ok(record);
            }
            if service.persistence_enabled {
                let record = service
                    .persistence
                    .load_completion_record(
                        tenant_id.as_str(),
                        organization_id.as_deref().unwrap_or("0"),
                        media_session_id.as_str(),
                    )
                    .await
                    .map_err(app_error_from_persistence)?;
                if let Some(record) = record {
                    service
                        .state
                        .lock()
                        .expect("rtc product state lock")
                        .completion_records
                        .insert(record.id.clone(), record.clone());
                    return Ok(record);
                }
            }
            Err(RtcAppApiError::NotFound(format!(
                "RTC media session completion record not found: {media_session_id}"
            )))
        }
    }

    async fn issue_participant_credential_impl(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        user_id: String,
        request: RtcIssueParticipantCredentialRequest,
    ) -> Result<RtcParticipantCredential, RtcAppApiError> {
        let organization_id = organization_id.unwrap_or_else(|| "0".to_string());
        self.ensure_scope_hydrated(&tenant_id, &organization_id)
            .await
            .map_err(app_error_from_product)?;
        if let Some(idempotency_key) = request
            .idempotency_key
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            let cache_key = participant_credential_idempotency_cache_key(
                tenant_id.as_str(),
                organization_id.as_str(),
                idempotency_key,
            );
            if let Some(cached) = {
                let state = self.state.lock().expect("rtc product state lock");
                state
                    .credential_idempotency
                    .get(cache_key.as_str())
                    .cloned()
            } {
                ensure_participant_credential_idempotency_matches(
                    &cached,
                    tenant_id.as_str(),
                    request.media_session_id.as_str(),
                    request.participant_id.as_str(),
                    idempotency_key,
                )?;
                return Ok(cached);
            }
            let payload_hash = participant_credential_issue_idempotency_payload_hash(
                request.media_session_id.as_str(),
                request.participant_id.as_str(),
            );
            let claim_record = RtcMediaSessionIdempotencyRecord {
                id: media_session_idempotency_record_id(
                    tenant_id.as_str(),
                    organization_id.as_str(),
                    &participant_credential_issue_idempotency_key(
                        tenant_id.as_str(),
                        organization_id.as_str(),
                        idempotency_key,
                    ),
                ),
                tenant_id: tenant_id.clone(),
                organization_id: organization_id.clone(),
                idempotency_key: participant_credential_issue_idempotency_key(
                    tenant_id.as_str(),
                    organization_id.as_str(),
                    idempotency_key,
                ),
                media_session_id: request.media_session_id.clone(),
                payload_hash: payload_hash.clone(),
                response_json: String::new(),
                created_at: utc_now_rfc3339_millis(),
            };
            match self
                .persistence
                .claim_media_session_create_idempotency(claim_record)
                .await
                .map_err(RtcProductError::from)
                .map_err(app_error_from_product)?
            {
                RtcMediaSessionIdempotencyClaim::Claimed => {}
                RtcMediaSessionIdempotencyClaim::Existing(existing) => {
                    if let Some(cached) = {
                        let state = self.state.lock().expect("rtc product state lock");
                        state
                            .credential_idempotency
                            .get(cache_key.as_str())
                            .cloned()
                    } {
                        ensure_participant_credential_idempotency_matches(
                            &cached,
                            tenant_id.as_str(),
                            request.media_session_id.as_str(),
                            request.participant_id.as_str(),
                            idempotency_key,
                        )?;
                        return Ok(cached);
                    }
                    if !existing.response_json.trim().is_empty() {
                        if let Some(credential) = participant_credential_from_idempotency_response(
                            existing.response_json.as_str(),
                        ) {
                            ensure_participant_credential_idempotency_matches(
                                &credential,
                                tenant_id.as_str(),
                                request.media_session_id.as_str(),
                                request.participant_id.as_str(),
                                idempotency_key,
                            )?;
                            let mut state = self.state.lock().expect("rtc product state lock");
                            state
                                .credential_idempotency
                                .insert(cache_key, credential.clone());
                            return Ok(credential);
                        }
                        return Err(RtcAppApiError::Conflict(
                            "RTC participant credential idempotency key is already in use"
                                .to_string(),
                        ));
                    }
                    if rfc3339_age_ms(existing.created_at.as_str())
                        .is_some_and(|age_ms| age_ms < 60_000)
                    {
                        return Err(RtcAppApiError::Conflict(
                            "RTC participant credential issuance is already in progress for this idempotency key; retry shortly"
                                .to_string(),
                        ));
                    }
                }
            }
        }
        let session = self
            .get_or_load_session(
                tenant_id.as_str(),
                Some(organization_id.as_str()),
                request.media_session_id.as_str(),
            )
            .await
            .map_err(app_error_from_product)?;
        self.ensure_participant_credential_authorized(
            &session,
            user_id.as_str(),
            request.participant_id.as_str(),
        )?;
        let provider_key = self
            .provider_for_session(&session)
            .map_err(app_error_from_product)?;
        let provider = self
            .registry
            .provider(provider_key.as_str())
            .map_err(app_error_from_registry)?;
        let (credential_context, profile_signing_ready) = {
            let state = self.state.lock().expect("rtc product state lock");
            let profile = session
                .provider_profile_id
                .as_deref()
                .and_then(|profile_id| state.provider_profiles.get(profile_id));
            let mut context = build_participant_credential_context(
                &state,
                profile,
                self.secret_resolver.as_ref(),
            )
            .map_err(app_error_from_product)?;
            if let Some(context) = context.as_mut() {
                context.room_id = Some(session.room_id.clone());
            }
            let ready = profile.is_some_and(|profile| {
                self.provider_profile_signing_ready(profile)
                    && provider_profile_scope_is_active(&state, profile)
            });
            (context, ready)
        };
        if !profile_signing_ready {
            return Err(RtcAppApiError::Unavailable(format!(
                "RTC provider {provider_key} requires signed credentials in this environment"
            )));
        }
        let credential = provider
            .issue_participant_credential(
                &tenant_id,
                &session.id,
                &request.participant_id,
                credential_context.as_ref(),
            )
            .map_err(app_error_from_contract)?;
        let now = utc_now_rfc3339_millis();
        let (participant, tracks, stored_session_snapshot) = {
            let mut state = self.state.lock().expect("rtc product state lock");
            let participant = RtcMediaParticipant {
                id: request.participant_id.clone(),
                session_id: session.id.clone(),
                user_id,
                display_name: "RTC participant".to_string(),
                role: RtcParticipantRole::Host,
                state: RtcParticipantState::Joined,
                audio_muted: false,
                video_muted: false,
                screen_share_active: false,
                provider_participant_id: Some(format!("{provider_key}:{}", request.participant_id)),
                joined_at: Some(now.clone()),
                left_at: None,
                duration_ms: None,
                leave_reason: None,
                last_seen_at: Some(now.clone()),
            };
            let participant_user_id = participant.user_id.clone();
            state.participants.retain(|_, existing| {
                !(existing.session_id == session.id && existing.user_id == participant_user_id)
            });
            state.participants.insert(
                participant_state_key(session.id.as_str(), participant.id.as_str()),
                participant.clone(),
            );
            let tracks = participant_media_tracks(
                session.id.as_str(),
                participant.id.as_str(),
                provider_key.as_str(),
                &session.media_mode,
                now.as_str(),
            );
            for track in &tracks {
                state.tracks.insert(track.id.clone(), track.clone());
            }
            let mut stored_session_snapshot = None;
            if let Some(stored_session) = state.sessions.get_mut(session.id.as_str()) {
                stored_session.participant_count = stored_session.participant_count.max(1);
                stored_session.max_concurrent_participants = stored_session
                    .max_concurrent_participants
                    .max(stored_session.participant_count);
                stored_session_snapshot = Some(stored_session.clone());
            }
            (participant, tracks, stored_session_snapshot)
        };
        let token_grant = build_session_token_grant_from_credential(
            &credential,
            organization_id.clone(),
            session.provider_profile_id.clone(),
            "rtc.join",
            now.clone(),
        );
        assert_session_token_grant_matches_credential(
            &token_grant,
            credential.credential.as_str(),
            session.id.as_str(),
            request.participant_id.as_str(),
        )
        .map_err(|message| RtcAppApiError::Unavailable(message))?;
        self.persist_changes(RtcPersistenceChangeSet {
            media_sessions: stored_session_snapshot.into_iter().collect(),
            media_participants: vec![participant],
            media_tracks: tracks,
            session_token_grant_revocations: vec![RtcSessionTokenGrantRevocation {
                tenant_id: tenant_id.clone(),
                organization_id: organization_id.clone(),
                session_id: session.id.clone(),
                participant_id: Some(request.participant_id.clone()),
                revoked_at: now.clone(),
            }],
            session_token_grants: vec![token_grant],
            ..RtcPersistenceChangeSet::default()
        })
        .await
        .map_err(app_error_from_product)?;
        if let Some(idempotency_key) = request
            .idempotency_key
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            let cache_key = participant_credential_idempotency_cache_key(
                tenant_id.as_str(),
                organization_id.as_str(),
                idempotency_key,
            );
            let payload_hash = {
                let mut state = self.state.lock().expect("rtc product state lock");
                state
                    .credential_idempotency
                    .insert(cache_key.clone(), credential.clone());
                let payload_hash = participant_credential_issue_idempotency_payload_hash(
                    request.media_session_id.as_str(),
                    request.participant_id.as_str(),
                );
                state.create_idempotency.insert(
                    media_session_idempotency_key(
                        tenant_id.as_str(),
                        organization_id.as_str(),
                        &participant_credential_issue_idempotency_key(
                            tenant_id.as_str(),
                            organization_id.as_str(),
                            idempotency_key,
                        ),
                    ),
                    RtcMediaSessionIdempotencyCacheEntry {
                        media_session_id: request.media_session_id.clone(),
                        payload_hash: payload_hash.clone(),
                    },
                );
                payload_hash
            };
            self.persist_changes(RtcPersistenceChangeSet {
                media_session_idempotencies: vec![RtcMediaSessionIdempotencyRecord {
                    id: media_session_idempotency_record_id(
                        tenant_id.as_str(),
                        organization_id.as_str(),
                        &participant_credential_issue_idempotency_key(
                            tenant_id.as_str(),
                            organization_id.as_str(),
                            idempotency_key,
                        ),
                    ),
                    tenant_id: tenant_id.clone(),
                    organization_id: organization_id.clone(),
                    idempotency_key: participant_credential_issue_idempotency_key(
                        tenant_id.as_str(),
                        organization_id.as_str(),
                        idempotency_key,
                    ),
                    media_session_id: request.media_session_id.clone(),
                    payload_hash,
                    response_json: participant_credential_idempotency_response_json(&credential),
                    created_at: utc_now_rfc3339_millis(),
                }],
                ..RtcPersistenceChangeSet::default()
            })
            .await
            .map_err(app_error_from_product)?;
        }
        Ok(credential)
    }

    fn list_recording_artifacts_impl(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        media_session_id: String,
        query: RtcAppListQuery,
    ) -> impl std::future::Future<Output = Result<RtcAppMediaArtifactListData, RtcAppApiError>> + Send
    {
        let service = self.clone();
        async move {
            if service.persistence_enabled {
                let page = service
                    .persistence
                    .list_media_artifacts_page(
                        scoped_query(
                            tenant_id.clone(),
                            organization_id.clone(),
                            RtcListWindowParams::from(&query),
                        )
                        .with_media_session_id(media_session_id.clone()),
                    )
                    .await
                    .map_err(app_error_from_persistence)?;
                return Ok(RtcAppMediaArtifactListData {
                    items: page.items,
                    next_cursor: page.next_cursor,
                });
            }

            let state = service.state.lock().expect("rtc product state lock");
            let items = state
                .artifacts
                .values()
                .filter(|artifact| {
                    artifact.tenant_id == tenant_id
                        && artifact.rtc_session_id == media_session_id
                        && state
                            .sessions
                            .get(media_session_id.as_str())
                            .is_some_and(|session| {
                                organization_matches(
                                    &session.organization_id,
                                    organization_id.as_deref(),
                                )
                            })
                })
                .cloned()
                .collect::<Vec<_>>();
            let window = paginate_app_list(
                items,
                &RtcListWindowParams::from(&query),
                |artifact| {
                    vec![
                        artifact.id.clone(),
                        artifact.rtc_session_id.clone(),
                        format!("{:?}", artifact.artifact_kind),
                        format!("{:?}", artifact.artifact_status),
                    ]
                },
                |artifact, field| match field {
                    "kind" | "artifactKind" => format!("{:?}", artifact.artifact_kind),
                    "status" | "artifactStatus" => format!("{:?}", artifact.artifact_status),
                    "sessionId" | "session_id" => artifact.rtc_session_id.clone(),
                    _ => artifact.id.clone(),
                },
            )?;
            Ok(RtcAppMediaArtifactListData {
                items: window.items,
                next_cursor: window.next_cursor,
            })
        }
    }

    fn list_backend_provider_profiles_impl(
        &self,
        request: RtcBackendListRequest,
    ) -> impl std::future::Future<Output = Result<RtcProviderProfileListData, RtcBackendApiError>> + Send
    {
        let service = self.clone();
        async move {
            if service.persistence_enabled {
                let page = service
                    .persistence
                    .list_provider_profiles_page(scoped_query_from_backend(&request))
                    .await
                    .map_err(backend_error_from_persistence)?;
                return Ok(backend_list_data_from_page(page));
            }

            service.ensure_runtime_profiles(&request.tenant_id, request.organization_id.as_deref());
            let state = service.state.lock().expect("rtc product state lock");
            let items = state
                .provider_profiles
                .values()
                .filter(|profile| {
                    profile.tenant_id == request.tenant_id
                        && organization_matches(
                            &profile.organization_id,
                            request.organization_id.as_deref(),
                        )
                        && profile.deleted_at.is_none()
                        && request
                            .provider
                            .as_deref()
                            .map_or(true, |provider| profile.provider == provider)
                        && request
                            .environment
                            .as_deref()
                            .map_or(true, |environment| profile.environment == environment)
                })
                .cloned()
                .collect::<Vec<_>>();
            Ok(into_backend_list_data(paginate_backend_list(
                items,
                &RtcListWindowParams::from(&request),
                |profile| {
                    vec![
                        profile.id.clone(),
                        profile.code.clone(),
                        profile.name.clone(),
                        profile.provider.clone(),
                    ]
                },
                |profile, field| match field {
                    "name" => profile.name.clone(),
                    "code" => profile.code.clone(),
                    "provider" => profile.provider.clone(),
                    _ => profile.id.clone(),
                },
            )?))
        }
    }

    fn list_provider_accounts_impl(
        &self,
        request: RtcBackendListRequest,
    ) -> impl std::future::Future<Output = Result<RtcProviderAccountListData, RtcBackendApiError>> + Send
    {
        let service = self.clone();
        async move {
            if service.persistence_enabled {
                let page = service
                    .persistence
                    .list_provider_accounts_page(scoped_query_from_backend(&request))
                    .await
                    .map_err(backend_error_from_persistence)?;
                return Ok(backend_list_data_from_page(page));
            }

            let state = service.state.lock().expect("rtc product state lock");
            let items = state
                .provider_accounts
                .values()
                .filter(|account| {
                    account.tenant_id == request.tenant_id
                        && organization_matches(
                            &account.organization_id,
                            request.organization_id.as_deref(),
                        )
                        && account.deleted_at.is_none()
                        && request
                            .provider
                            .as_deref()
                            .map_or(true, |provider| account.provider == provider)
                        && request.status.as_deref().map_or(true, |status| {
                            provider_account_status_key(&account.status) == status
                        })
                        && request
                            .environment
                            .as_deref()
                            .map_or(true, |environment| account.environment == environment)
                })
                .cloned()
                .collect::<Vec<_>>();
            Ok(into_backend_list_data(paginate_backend_list(
                items,
                &RtcListWindowParams::from(&request),
                |account| {
                    vec![
                        account.id.clone(),
                        account.code.clone(),
                        account.name.clone(),
                        account.provider.clone(),
                        provider_account_status_key(&account.status).to_string(),
                    ]
                },
                |account, field| match field {
                    "name" => account.name.clone(),
                    "code" => account.code.clone(),
                    "provider" => account.provider.clone(),
                    "status" => provider_account_status_key(&account.status).to_string(),
                    _ => account.id.clone(),
                },
            )?))
        }
    }

    async fn upsert_provider_account_impl(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        actor_id: String,
        provider_account_id: Option<String>,
        request: RtcProviderAccountCommand,
    ) -> Result<RtcProviderAccount, RtcBackendApiError> {
        let provider = normalized_required_string("provider", request.provider.as_str())?;
        ensure_provider_adapter_available(&self.registry, provider.as_str())?;
        let code = normalized_required_string("provider account code", request.code.as_str())?;
        let name = normalized_required_string("provider account name", request.name.as_str())?;
        let environment =
            normalized_environment("provider account environment", request.environment.as_str())?;
        let organization_id = organization_id.unwrap_or_else(|| "0".to_string());
        self.ensure_scope_hydrated(&tenant_id, &organization_id)
            .await
            .map_err(backend_error_from_product)?;
        let now = utc_now_rfc3339_millis();
        let is_update = provider_account_id.is_some();
        let id = provider_account_id.unwrap_or_else(|| {
            provider_account_id_for(
                tenant_id.as_str(),
                organization_id.as_str(),
                provider.as_str(),
                code.as_str(),
            )
        });
        let account = {
            let mut state = self.state.lock().expect("rtc product state lock");
            let existing_account = state
                .provider_accounts
                .get(id.as_str())
                .filter(|account| {
                    account.tenant_id == tenant_id
                        && account.organization_id == organization_id
                        && account.deleted_at.is_none()
                })
                .cloned();
            if is_update && existing_account.is_none() {
                return Err(RtcBackendApiError::NotFound(format!(
                    "RTC provider account not found: {id}"
                )));
            }
            if let Some(existing_account) = existing_account.as_ref()
                && existing_account.provider != provider
            {
                return Err(RtcBackendApiError::BadRequest(format!(
                    "RTC provider account provider cannot be changed: {}",
                    existing_account.id
                )));
            }
            if let Some(existing_account) = existing_account.as_ref()
                && existing_account.code != code
            {
                return Err(RtcBackendApiError::BadRequest(format!(
                    "RTC provider account code cannot be changed: {}",
                    existing_account.id
                )));
            }
            if let Some(conflicting_account) = state.provider_accounts.values().find(|account| {
                account.id != id
                    && account.tenant_id == tenant_id
                    && account.organization_id == organization_id
                    && account.provider == provider
                    && account.code == code
                    && account.deleted_at.is_none()
            }) {
                return Err(RtcBackendApiError::Conflict(format!(
                    "RTC provider account code already exists in this scope: {}",
                    conflicting_account.id
                )));
            }
            let created_by = existing_account
                .as_ref()
                .and_then(|account| account.created_by.clone())
                .or_else(|| Some(actor_id.clone()));
            let created_at = existing_account
                .as_ref()
                .and_then(|account| account.created_at.clone())
                .or_else(|| Some(now.clone()));
            let version = next_version(
                existing_account
                    .as_ref()
                    .map(|account| account.version.as_str()),
            );
            let account = RtcProviderAccount {
                id: id.clone(),
                tenant_id,
                organization_id,
                provider,
                code,
                name,
                status: request.status.unwrap_or(RtcProviderAccountStatus::Active),
                environment,
                external_tenant_id: normalized_optional_string(
                    request.external_tenant_id.as_deref(),
                ),
                cloud_account_id: normalized_optional_string(request.cloud_account_id.as_deref()),
                project_id: normalized_optional_string(request.project_id.as_deref()),
                resource_group_id: normalized_optional_string(request.resource_group_id.as_deref()),
                last_verified_at: None,
                last_verification_error: None,
                created_by,
                updated_by: Some(actor_id),
                created_at,
                updated_at: Some(now),
                version,
                deleted_at: None,
                deleted_by: None,
            };
            state.provider_accounts.insert(id, account.clone());
            account
        };
        self.persist_changes(RtcPersistenceChangeSet {
            provider_accounts: vec![account.clone()],
            ..RtcPersistenceChangeSet::default()
        })
        .await
        .map_err(backend_error_from_product)?;
        Ok(account)
    }

    /// One-click provider defaults bootstrap (storage-center
    /// provider-account-defaults parity): provisions the built-in
    /// account -> application -> credentials -> profile -> route chain for
    /// every implemented provider kind in the vendor catalog. Creates only
    /// what is missing, never rewrites an existing row, and seeds credential
    /// references only — secret material is never generated or stored here,
    /// so the operator still enters the provider secret once in the console.
    async fn ensure_provider_defaults_impl(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        actor_id: String,
        request: RtcProviderDefaultsCommand,
    ) -> Result<RtcProviderDefaultsReport, RtcBackendApiError> {
        let environment = match request.environment.as_deref() {
            Some(value) => normalized_environment("provider defaults environment", value)?,
            None => normalized_environment("runtime environment", &rtc_runtime_environment())
                .unwrap_or_else(|_| "production".to_string()),
        };
        let organization_id = organization_id.unwrap_or_else(|| "0".to_string());
        self.ensure_scope_hydrated(&tenant_id, &organization_id)
            .await
            .map_err(backend_error_from_product)?;
        let implemented_providers =
            sdkwork_communication_rtc_service::platform_default_implemented_provider_kinds();
        let default_provider_kind = self.registry.default_provider_key().map(str::to_owned);
        let mut report = RtcProviderDefaultsReport {
            tenant_id: tenant_id.clone(),
            organization_id: organization_id.clone(),
            environment: environment.clone(),
            implemented_providers: implemented_providers.clone(),
            ..RtcProviderDefaultsReport::default()
        };

        for provider in &implemented_providers {
            let schema = load_provider_config_schema(provider).ok_or_else(|| {
                RtcBackendApiError::Unavailable(format!(
                    "RTC provider config schema missing for {provider}"
                ))
            })?;
            let descriptor = self.registry.descriptor(provider).cloned().ok_or_else(|| {
                RtcBackendApiError::Unavailable(format!(
                    "RTC provider adapter missing for {provider}"
                ))
            })?;
            let region_default = schema_field_default(&schema.profile_fields, "region");
            let access_endpoint =
                schema_field_default(&schema.application_fields, "accessEndpoint");
            let api_endpoint = schema_field_default(&schema.application_fields, "apiEndpoint");
            let api_host = schema_field_default(&schema.application_fields, "apiHost");
            let api_version = schema_field_default(&schema.application_fields, "apiVersion");
            let application_id_kind =
                schema_field_default(&schema.application_fields, "providerApplicationIdKind")
                    .unwrap_or_else(|| "app_id".to_string());
            let placeholder_application_id =
                schema_field_default(&schema.application_fields, "providerApplicationId")
                    .unwrap_or_else(|| format!("builtin-{provider}-app-id"));

            // 1. Account — deterministic natural key (tenant, organization,
            //    provider, "default"); skip when the scope already has one.
            let account_code = "default";
            let account_id =
                provider_account_id_for(&tenant_id, &organization_id, provider, account_code);
            let account = match self
                .get_or_load_provider_account(
                    tenant_id.as_str(),
                    Some(organization_id.as_str()),
                    account_id.as_str(),
                )
                .await
            {
                Ok(account) => {
                    report.skipped_accounts += 1;
                    account
                }
                Err(RtcProductError::NotFound(_)) => {
                    // Legacy rows (pre-bootstrap SQL seeds) can hold the same
                    // tenant+organization+provider+code natural key under a
                    // non-deterministic id. Adopting them keeps the boot-time
                    // defaults idempotent instead of tripping the upsert
                    // conflict guard and failing the router build.
                    let adopted = {
                        let state = self.state.lock().expect("rtc product state lock");
                        state
                            .provider_accounts
                            .values()
                            .find(|account| {
                                account.tenant_id == tenant_id
                                    && account.organization_id == organization_id
                                    && account.provider == *provider
                                    && account.code == account_code
                                    && account.deleted_at.is_none()
                            })
                            .cloned()
                    };
                    if let Some(account) = adopted {
                        report.skipped_accounts += 1;
                        account
                    } else {
                        let command = RtcProviderAccountCommand {
                            provider: provider.clone(),
                            code: account_code.to_string(),
                            name: schema.display_name.clone(),
                            status: Some(RtcProviderAccountStatus::Active),
                            environment: environment.clone(),
                            external_tenant_id: None,
                            cloud_account_id: None,
                            project_id: None,
                            resource_group_id: None,
                        };
                        let account = self
                            .upsert_provider_account_impl(
                                tenant_id.clone(),
                                Some(organization_id.clone()),
                                actor_id.clone(),
                                None,
                                command,
                            )
                            .await?;
                        report.created_accounts += 1;
                        account
                    }
                }
                Err(error) => return Err(backend_error_from_product(error)),
            };

            // 2. Application — one per account with the vendor placeholder id
            //    and endpoint defaults from the provider schema.
            let application_code = "default";
            let application_id = provider_application_id_for(account.id.as_str(), application_code);
            let application = match self
                .get_or_load_provider_application(
                    tenant_id.as_str(),
                    Some(organization_id.as_str()),
                    application_id.as_str(),
                )
                .await
            {
                Ok(application) => application,
                Err(_) => {
                    // Same legacy-id adoption as the account step: the
                    // application natural key is (provider account, code).
                    let adopted = {
                        let state = self.state.lock().expect("rtc product state lock");
                        state
                            .provider_applications
                            .values()
                            .find(|application| {
                                application.provider_account_id == account.id
                                    && application.code == application_code
                                    && application.deleted_at.is_none()
                            })
                            .cloned()
                    };
                    match adopted {
                        Some(application) => application,
                        None => {
                            let command = RtcProviderApplicationCommand {
                                code: application_code.to_string(),
                                name: format!("{} App", schema.display_name),
                                status: Some(RtcProviderApplicationStatus::Active),
                                environment: environment.clone(),
                                region: region_default.clone(),
                                provider_application_id: placeholder_application_id.clone(),
                                provider_application_id_kind: application_id_kind,
                                access_endpoint: access_endpoint.clone(),
                                api_endpoint: api_endpoint.clone(),
                                api_host: api_host.clone(),
                                api_version: api_version.clone(),
                                webhook_callback_url: None,
                                config_snapshot: serde_json::json!({
                                    "source": "provider-defaults-bootstrap",
                                    "adapterStatus": "implemented",
                                }),
                            };
                            let application = self
                                .upsert_provider_application_impl(
                                    tenant_id.clone(),
                                    Some(organization_id.clone()),
                                    actor_id.clone(),
                                    Some(account.id.clone()),
                                    None,
                                    command,
                                )
                                .await?;
                            report.created_applications += 1;
                            application
                        }
                    }
                }
            };
            let application_id = application.id;

            // 3. Credentials — one placeholder row per schema credential role;
            //    references only, never secret material.
            for role_schema in &schema.credential_roles {
                let role = provider_credential_role_from_schema_key(&role_schema.role)?;
                let first_field = role_schema.fields.first().cloned();
                let fingerprint_field = role_schema
                    .fields
                    .iter()
                    .find(|field| field.key == "credentialFingerprint")
                    .cloned();
                let Some(credential_ref_field) = first_field else {
                    continue;
                };
                let Some(credential_ref) = credential_ref_field.placeholder.clone() else {
                    continue;
                };
                let credential_id = provider_credential_id_for(
                    application_id.as_str(),
                    &role,
                    credential_ref_field.label.as_str(),
                );
                if self
                    .get_or_load_provider_credential(
                        tenant_id.as_str(),
                        Some(organization_id.as_str()),
                        credential_id.as_str(),
                    )
                    .await
                    .is_ok()
                {
                    continue;
                }
                // Legacy credential rows may already hold the
                // (application, role, label) natural key under a
                // non-deterministic id; skip instead of conflicting.
                let adopted_credential = {
                    let state = self.state.lock().expect("rtc product state lock");
                    state.provider_credentials.values().any(|credential| {
                        credential.provider_application_id == application_id
                            && credential.credential_role == role
                            && credential.credential_label == credential_ref_field.label
                    })
                };
                if adopted_credential {
                    continue;
                }
                let command = RtcProviderCredentialCommand {
                    credential_role: role,
                    credential_kind: Some(
                        if fingerprint_field.is_some() {
                            "access_key_pair"
                        } else {
                            "secret_text"
                        }
                        .to_string(),
                    ),
                    credential_label: credential_ref_field.label.clone(),
                    credential_ref,
                    credential_fingerprint: fingerprint_field
                        .and_then(|field| field.placeholder.clone()),
                    secret_version: Some("placeholder".to_string()),
                    credential_secret: None,
                    status: Some(RtcProviderCredentialStatus::Pending),
                    valid_from: None,
                    expires_at: None,
                    rotation_due_at: None,
                };
                self.upsert_provider_credential_impl(
                    tenant_id.clone(),
                    Some(organization_id.clone()),
                    actor_id.clone(),
                    Some(application_id.clone()),
                    None,
                    command,
                )
                .await?;
                report.created_credentials += 1;
            }

            // 4. Profile — the selectable runtime profile bound to the
            //    application, with the signing credential reference from the
            //    schema's primary credential role.
            let profile_code = "default";
            let profile_id = profile_id(&tenant_id, &organization_id, provider, profile_code);
            let profile_ref = self
                .get_or_load_provider_profile(
                    tenant_id.as_str(),
                    Some(organization_id.as_str()),
                    profile_id.as_str(),
                )
                .await;
            if profile_ref.is_err() {
                // Legacy profile rows may already hold the
                // (tenant, organization, provider, code) natural key under a
                // non-deterministic id; skip creation (and the fresh route)
                // instead of conflicting.
                let adopted_profile = {
                    let state = self.state.lock().expect("rtc product state lock");
                    state
                        .provider_profiles
                        .values()
                        .find(|profile| {
                            profile.tenant_id == tenant_id
                                && profile.organization_id == organization_id
                                && profile.provider == *provider
                                && profile.code == profile_code
                                && profile.deleted_at.is_none()
                        })
                        .cloned()
                };
                if adopted_profile.is_none() {
                    let signing_role =
                        schema.credential_roles.first().cloned().ok_or_else(|| {
                            RtcBackendApiError::Unavailable(format!(
                                "RTC provider schema declares no credential roles for {provider}"
                            ))
                        })?;
                    let signing_ref = signing_role
                    .fields
                    .first()
                    .and_then(|field| field.placeholder.clone())
                    .ok_or_else(|| {
                        RtcBackendApiError::Unavailable(format!(
                            "RTC provider schema signing role has no credential reference for {provider}"
                        ))
                    })?;
                    let webhook_secret_ref = schema
                        .credential_roles
                        .iter()
                        .find(|role| role.role == "webhook_signing")
                        .and_then(|role| role.fields.first())
                        .and_then(|field| field.placeholder.clone());
                    let is_default = default_provider_kind.as_deref() == Some(provider.as_str());
                    let command = RtcProviderProfileCommand {
                        provider: provider.clone(),
                        code: profile_code.to_string(),
                        name: schema.display_name.clone(),
                        status: Some(RtcProviderProfileStatus::Active),
                        is_default,
                        priority: if is_default { 0 } else { 100 },
                        environment: environment.clone(),
                        region: region_default.clone(),
                        provider_application_id: Some(application_id.clone()),
                        provider_app_id: Some(placeholder_application_id.clone()),
                        endpoint: access_endpoint.clone(),
                        credential_ref: Some(signing_ref),
                        webhook_secret_ref,
                        capabilities: RtcProviderCapabilitySnapshot::from_plugin_descriptor(
                            &descriptor,
                        ),
                        config_snapshot: serde_json::json!({
                            "source": "provider-defaults-bootstrap",
                            "credentialTtlSeconds": 3600,
                        }),
                    };
                    let profile = self
                        .upsert_provider_profile_impl(
                            tenant_id.clone(),
                            Some(organization_id.clone()),
                            actor_id.clone(),
                            None,
                            command,
                        )
                        .await?;
                    report.created_profiles += 1;

                    // 5. Route — one region route so the fresh profile is
                    //    immediately selectable through region-based selection.
                    if let Some(region) = region_default.clone() {
                        let command = RtcProviderRouteCommand {
                            provider_profile_id: profile.id.clone(),
                            route_type: RTC_PROVIDER_ROUTE_TYPE_REGION.to_string(),
                            region: Some(region),
                            priority: if is_default { 0 } else { 100 },
                            status: Some(RtcProviderRouteStatus::Active),
                        };
                        RtcBackendApiService::create_provider_route(
                            self,
                            tenant_id.clone(),
                            Some(organization_id.clone()),
                            actor_id.clone(),
                            command,
                        )
                        .await?;
                        report.created_routes += 1;
                    }
                }
            }
        }

        Ok(report)
    }

    async fn retrieve_provider_account_impl(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        provider_account_id: String,
    ) -> Result<RtcProviderAccount, RtcBackendApiError> {
        self.get_or_load_provider_account(
            tenant_id.as_str(),
            organization_id.as_deref(),
            provider_account_id.as_str(),
        )
        .await
        .map_err(backend_error_from_product)
    }

    async fn disable_provider_account_impl(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        actor_id: String,
        provider_account_id: String,
        request: RtcProviderAccountDisableRequest,
    ) -> Result<RtcProviderAccount, RtcBackendApiError> {
        let scope_organization_id = organization_id.clone().unwrap_or_else(|| "0".to_string());
        self.ensure_scope_hydrated(&tenant_id, &scope_organization_id)
            .await
            .map_err(backend_error_from_product)?;
        let now = utc_now_rfc3339_millis();
        let mut account = self
            .retrieve_provider_account_impl(tenant_id, organization_id, provider_account_id.clone())
            .await?;
        account.status = RtcProviderAccountStatus::Disabled;
        account.updated_by = Some(actor_id);
        account.updated_at = Some(now);
        account.last_verification_error = request.reason;
        account.version = next_version(Some(account.version.as_str()));
        self.state
            .lock()
            .expect("rtc product state lock")
            .provider_accounts
            .insert(provider_account_id, account.clone());
        self.persist_changes(RtcPersistenceChangeSet {
            provider_accounts: vec![account.clone()],
            ..RtcPersistenceChangeSet::default()
        })
        .await
        .map_err(backend_error_from_product)?;
        Ok(account)
    }
    async fn activate_provider_account_impl(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        actor_id: String,
        provider_account_id: String,
    ) -> Result<RtcProviderAccount, RtcBackendApiError> {
        let scope_organization_id = organization_id.clone().unwrap_or_else(|| "0".to_string());
        self.ensure_scope_hydrated(&tenant_id, &scope_organization_id)
            .await
            .map_err(backend_error_from_product)?;
        let now = utc_now_rfc3339_millis();
        let mut account = self
            .retrieve_provider_account_impl(tenant_id, organization_id, provider_account_id.clone())
            .await?;
        account.status = RtcProviderAccountStatus::Active;
        account.updated_by = Some(actor_id);
        account.updated_at = Some(now);
        account.last_verification_error = None;
        account.version = next_version(Some(account.version.as_str()));
        self.state
            .lock()
            .expect("rtc product state lock")
            .provider_accounts
            .insert(provider_account_id, account.clone());
        self.persist_changes(RtcPersistenceChangeSet {
            provider_accounts: vec![account.clone()],
            ..RtcPersistenceChangeSet::default()
        })
        .await
        .map_err(backend_error_from_product)?;
        Ok(account)
    }

    fn list_provider_applications_impl(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        provider_account_id: String,
        query: RtcBackendListQuery,
    ) -> impl std::future::Future<
        Output = Result<RtcProviderApplicationListData, RtcBackendApiError>,
    > + Send {
        let service = self.clone();
        async move {
            if service.persistence_enabled {
                let page = service
                    .persistence
                    .list_provider_applications_page(
                        scoped_query(
                            tenant_id.clone(),
                            organization_id.clone(),
                            RtcListWindowParams::from(&query),
                        )
                        .with_provider_account_id(provider_account_id),
                    )
                    .await
                    .map_err(backend_error_from_persistence)?;
                return Ok(backend_list_data_from_page(page));
            }

            let state = service.state.lock().expect("rtc product state lock");
            let account = scoped_provider_account(
                &state,
                tenant_id.as_str(),
                organization_id.as_deref(),
                provider_account_id.as_str(),
            )
            .map_err(backend_error_from_product)?;
            let items = state
                .provider_applications
                .values()
                .filter(|application| {
                    application.provider_account_id == account.id
                        && application.deleted_at.is_none()
                })
                .cloned()
                .collect::<Vec<_>>();
            Ok(into_backend_list_data(paginate_backend_list(
                items,
                &RtcListWindowParams::from(&query),
                |application| {
                    vec![
                        application.id.clone(),
                        application.code.clone(),
                        application.name.clone(),
                        application.provider_application_id.clone(),
                    ]
                },
                |application, field| match field {
                    "name" => application.name.clone(),
                    "code" => application.code.clone(),
                    "providerApplicationId" | "provider_application_id" => {
                        application.provider_application_id.clone()
                    }
                    _ => application.id.clone(),
                },
            )?))
        }
    }

    async fn upsert_provider_application_impl(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        actor_id: String,
        provider_account_id: Option<String>,
        provider_application_id: Option<String>,
        request: RtcProviderApplicationCommand,
    ) -> Result<RtcProviderApplication, RtcBackendApiError> {
        let code = normalized_required_string("provider application code", request.code.as_str())?;
        let name = normalized_required_string("provider application name", request.name.as_str())?;
        let environment = normalized_environment(
            "provider application environment",
            request.environment.as_str(),
        )?;
        let provider_application_value = normalized_required_string(
            "provider application id",
            request.provider_application_id.as_str(),
        )?;
        let provider_application_id_kind = normalized_required_string(
            "provider application id kind",
            request.provider_application_id_kind.as_str(),
        )?;
        let scope_organization_id = organization_id.clone().unwrap_or_else(|| "0".to_string());
        self.ensure_scope_hydrated(&tenant_id, &scope_organization_id)
            .await
            .map_err(backend_error_from_product)?;
        let now = utc_now_rfc3339_millis();
        let (application, account, linked_profiles) = {
            let mut state = self.state.lock().expect("rtc product state lock");
            let organization_id = organization_id.unwrap_or_else(|| "0".to_string());
            let (account_id, is_update) =
                if let Some(application_id) = provider_application_id.as_deref() {
                    let existing = state
                        .provider_applications
                        .get(application_id)
                        .filter(|application| {
                            application.tenant_id == tenant_id
                                && application.organization_id == organization_id
                                && application.deleted_at.is_none()
                        })
                        .cloned()
                        .ok_or_else(|| {
                            RtcBackendApiError::NotFound(format!(
                                "RTC provider application not found: {application_id}"
                            ))
                        })?;
                    (existing.provider_account_id, true)
                } else {
                    (
                        provider_account_id.clone().ok_or_else(|| {
                            RtcBackendApiError::BadRequest(
                                "RTC provider account id is required to create an application"
                                    .to_string(),
                            )
                        })?,
                        false,
                    )
                };
            let account = scoped_provider_account(
                &state,
                tenant_id.as_str(),
                Some(organization_id.as_str()),
                account_id.as_str(),
            )
            .map_err(backend_error_from_product)?
            .clone();
            ensure_active_provider_account(&account).map_err(backend_error_from_product)?;
            ensure_provider_adapter_available(&self.registry, account.provider.as_str())?;
            validate_provider_application_id_kind(
                account.provider.as_str(),
                provider_application_id_kind.as_str(),
            )?;
            let id = provider_application_id
                .unwrap_or_else(|| provider_application_id_for(account.id.as_str(), code.as_str()));
            if is_update
                && provider_account_id
                    .as_deref()
                    .is_some_and(|requested_account_id| requested_account_id != account.id)
            {
                return Err(RtcBackendApiError::BadRequest(format!(
                    "RTC provider application {id} belongs to account {}, not {}",
                    account.id,
                    provider_account_id.unwrap_or_default()
                )));
            }
            let existing_application = state.provider_applications.get(id.as_str()).cloned();
            if let Some(existing_application) = existing_application.as_ref()
                && existing_application.code != code
            {
                return Err(RtcBackendApiError::BadRequest(format!(
                    "RTC provider application code cannot be changed: {}",
                    existing_application.id
                )));
            }
            if let Some(existing_application) = existing_application.as_ref()
                && existing_application.provider_application_id_kind != provider_application_id_kind
            {
                return Err(RtcBackendApiError::BadRequest(format!(
                    "RTC provider application id kind cannot be changed: {}",
                    existing_application.id
                )));
            }
            if let Some(conflicting_application) =
                state.provider_applications.values().find(|application| {
                    application.id != id
                        && application.provider_account_id == account.id
                        && application.code == code
                        && application.deleted_at.is_none()
                })
            {
                return Err(RtcBackendApiError::Conflict(format!(
                    "RTC provider application code already exists in this account: {}",
                    conflicting_application.id
                )));
            }
            let created_by = existing_application
                .as_ref()
                .and_then(|application| application.created_by.clone())
                .or_else(|| Some(actor_id.clone()));
            let created_at = existing_application
                .as_ref()
                .and_then(|application| application.created_at.clone())
                .or_else(|| Some(now.clone()));
            let version = next_version(
                existing_application
                    .as_ref()
                    .map(|application| application.version.as_str()),
            );
            let mut application = RtcProviderApplication {
                id: id.clone(),
                tenant_id,
                organization_id,
                provider_account_id: account.id.clone(),
                provider: account.provider.clone(),
                code,
                name,
                status: request
                    .status
                    .unwrap_or(RtcProviderApplicationStatus::Active),
                environment,
                region: normalized_optional_string(request.region.as_deref()),
                provider_application_id: provider_application_value,
                provider_application_id_kind,
                access_endpoint: normalized_optional_string(request.access_endpoint.as_deref()),
                api_endpoint: normalized_optional_string(request.api_endpoint.as_deref()),
                api_host: normalized_optional_string(request.api_host.as_deref()),
                api_version: normalized_optional_string(request.api_version.as_deref()),
                webhook_callback_url: normalized_optional_string(
                    request.webhook_callback_url.as_deref(),
                ),
                config_snapshot: request.config_snapshot,
                last_verified_at: None,
                last_verification_error: None,
                created_by,
                updated_by: Some(actor_id),
                created_at,
                updated_at: Some(now.clone()),
                version,
                deleted_at: None,
                deleted_by: None,
            };
            update_application_credential_health(
                &mut application,
                state.provider_credentials.values(),
                &now,
            );
            state.provider_applications.insert(id, application.clone());
            let mut linked_profiles = Vec::new();
            for profile in state.provider_profiles.values_mut() {
                if profile.provider_application_id.as_deref() == Some(application.id.as_str())
                    && profile.provider_app_id.as_deref()
                        != Some(application.provider_application_id.as_str())
                {
                    profile.provider_app_id = Some(application.provider_application_id.clone());
                    profile.updated_at = Some(now.clone());
                    profile.updated_by = application.updated_by.clone();
                    profile.version = next_version(Some(profile.version.as_str()));
                    linked_profiles.push(profile.clone());
                }
            }
            (application, account, linked_profiles)
        };
        self.persist_changes(RtcPersistenceChangeSet {
            provider_accounts: vec![account],
            provider_applications: vec![application.clone()],
            provider_profiles: linked_profiles,
            ..RtcPersistenceChangeSet::default()
        })
        .await
        .map_err(backend_error_from_product)?;
        Ok(application)
    }

    async fn activate_provider_application_impl(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        actor_id: String,
        provider_application_id: String,
    ) -> Result<RtcProviderApplication, RtcBackendApiError> {
        let scope_organization_id = organization_id.clone().unwrap_or_else(|| "0".to_string());
        self.ensure_scope_hydrated(&tenant_id, &scope_organization_id)
            .await
            .map_err(backend_error_from_product)?;
        let now = utc_now_rfc3339_millis();
        let mut application = self
            .retrieve_provider_application_impl(
                tenant_id,
                organization_id,
                provider_application_id.clone(),
            )
            .await?;
        application.status = RtcProviderApplicationStatus::Active;
        application.updated_by = Some(actor_id);
        application.updated_at = Some(now.clone());
        application.version = next_version(Some(application.version.as_str()));
        {
            let mut state = self.state.lock().expect("rtc product state lock");
            update_application_credential_health(
                &mut application,
                state.provider_credentials.values(),
                &now,
            );
            state
                .provider_applications
                .insert(provider_application_id, application.clone());
        }
        self.persist_changes(RtcPersistenceChangeSet {
            provider_applications: vec![application.clone()],
            ..RtcPersistenceChangeSet::default()
        })
        .await
        .map_err(backend_error_from_product)?;
        Ok(application)
    }
    async fn retrieve_provider_application_impl(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        provider_application_id: String,
    ) -> Result<RtcProviderApplication, RtcBackendApiError> {
        self.get_or_load_provider_application(
            tenant_id.as_str(),
            organization_id.as_deref(),
            provider_application_id.as_str(),
        )
        .await
        .map_err(backend_error_from_product)
    }

    async fn disable_provider_application_impl(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        actor_id: String,
        provider_application_id: String,
        request: RtcProviderApplicationDisableRequest,
    ) -> Result<RtcProviderApplication, RtcBackendApiError> {
        let scope_organization_id = organization_id.clone().unwrap_or_else(|| "0".to_string());
        self.ensure_scope_hydrated(&tenant_id, &scope_organization_id)
            .await
            .map_err(backend_error_from_product)?;
        let now = utc_now_rfc3339_millis();
        let mut application = self
            .retrieve_provider_application_impl(
                tenant_id,
                organization_id,
                provider_application_id.clone(),
            )
            .await?;
        application.status = RtcProviderApplicationStatus::Disabled;
        application.updated_by = Some(actor_id);
        application.updated_at = Some(now);
        application.last_verification_error = request.reason;
        application.version = next_version(Some(application.version.as_str()));
        self.state
            .lock()
            .expect("rtc product state lock")
            .provider_applications
            .insert(provider_application_id, application.clone());
        self.persist_changes(RtcPersistenceChangeSet {
            provider_applications: vec![application.clone()],
            ..RtcPersistenceChangeSet::default()
        })
        .await
        .map_err(backend_error_from_product)?;
        Ok(application)
    }

    fn list_provider_credentials_impl(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        provider_application_id: String,
        query: RtcBackendListQuery,
    ) -> impl std::future::Future<Output = Result<RtcProviderCredentialListData, RtcBackendApiError>>
    + Send {
        let service = self.clone();
        async move {
            if service.persistence_enabled {
                let page = service
                    .persistence
                    .list_provider_credentials_page(
                        scoped_query(
                            tenant_id.clone(),
                            organization_id.clone(),
                            RtcListWindowParams::from(&query),
                        )
                        .with_provider_application_id(provider_application_id),
                    )
                    .await
                    .map_err(backend_error_from_persistence)?;
                return Ok(backend_list_data_from_page(page));
            }

            let state = service.state.lock().expect("rtc product state lock");
            let application = scoped_provider_application(
                &state,
                tenant_id.as_str(),
                organization_id.as_deref(),
                provider_application_id.as_str(),
            )
            .map_err(backend_error_from_product)?;
            let items = state
                .provider_credentials
                .values()
                .filter(|credential| credential.provider_application_id == application.id)
                .cloned()
                .collect::<Vec<_>>();
            Ok(into_backend_list_data(paginate_backend_list(
                items,
                &RtcListWindowParams::from(&query),
                |credential| {
                    vec![
                        credential.id.clone(),
                        credential.credential_label.clone(),
                        format!("{:?}", credential.credential_role),
                        format!("{:?}", credential.status),
                    ]
                },
                |credential, field| match field {
                    "label" | "credentialLabel" => credential.credential_label.clone(),
                    "role" | "credentialRole" => format!("{:?}", credential.credential_role),
                    "status" => format!("{:?}", credential.status),
                    _ => credential.id.clone(),
                },
            )?))
        }
    }

    async fn upsert_provider_credential_impl(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        actor_id: String,
        provider_application_id: Option<String>,
        provider_credential_id: Option<String>,
        request: RtcProviderCredentialCommand,
    ) -> Result<RtcProviderCredential, RtcBackendApiError> {
        let credential_label = normalized_required_string(
            "provider credential label",
            request.credential_label.as_str(),
        )?;
        let credential_ref =
            normalized_required_string("provider credential ref", request.credential_ref.as_str())?;
        ensure_secret_reference("credential ref", credential_ref.as_str())?;
        let credential_secret = request
            .credential_secret
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned);
        if request.credential_secret.is_some() && credential_secret.is_none() {
            return Err(RtcBackendApiError::BadRequest(
                "RTC provider credential secret must not be blank".to_string(),
            ));
        }
        let credential_fingerprint_input =
            normalized_optional_string(request.credential_fingerprint.as_deref());
        let secondary_secret_input = credential_fingerprint_input
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned);
        if matches!(
            request.status.as_ref(),
            Some(RtcProviderCredentialStatus::Revoked)
        ) {
            return Err(RtcBackendApiError::BadRequest(
                "revoke provider credential workflow must be used for revoked credentials"
                    .to_string(),
            ));
        }
        let scope_organization_id = organization_id.clone().unwrap_or_else(|| "0".to_string());
        self.ensure_scope_hydrated(&tenant_id, &scope_organization_id)
            .await
            .map_err(backend_error_from_product)?;
        let now = utc_now_rfc3339_millis();
        let (credential, application, secret_fields, previous_credential_ref) = {
            let mut state = self.state.lock().expect("rtc product state lock");
            let organization_id = organization_id.unwrap_or_else(|| "0".to_string());
            let (application_id, is_update) =
                if let Some(credential_id) = provider_credential_id.as_deref() {
                    let existing = state
                        .provider_credentials
                        .get(credential_id)
                        .filter(|credential| {
                            credential.tenant_id == tenant_id
                                && credential.organization_id == organization_id
                        })
                        .cloned()
                        .ok_or_else(|| {
                            RtcBackendApiError::NotFound(format!(
                                "RTC provider credential not found: {credential_id}"
                            ))
                        })?;
                    (existing.provider_application_id, true)
                } else {
                    (
                        provider_application_id.clone().ok_or_else(|| {
                            RtcBackendApiError::BadRequest(
                                "RTC provider application id is required to create a credential"
                                    .to_string(),
                            )
                        })?,
                        false,
                    )
                };
            let application = scoped_provider_application(
                &state,
                tenant_id.as_str(),
                Some(organization_id.as_str()),
                application_id.as_str(),
            )
            .map_err(backend_error_from_product)?
            .clone();
            ensure_active_provider_application(&application).map_err(backend_error_from_product)?;
            let account = scoped_provider_account(
                &state,
                tenant_id.as_str(),
                Some(organization_id.as_str()),
                application.provider_account_id.as_str(),
            )
            .map_err(backend_error_from_product)?;
            ensure_active_provider_account(account).map_err(backend_error_from_product)?;
            if is_update
                && provider_application_id
                    .as_deref()
                    .is_some_and(|requested_application_id| {
                        requested_application_id != application.id
                    })
            {
                return Err(RtcBackendApiError::BadRequest(format!(
                    "RTC provider credential belongs to application {}, not {}",
                    application.id,
                    provider_application_id.unwrap_or_default()
                )));
            }
            let id = provider_credential_id.unwrap_or_else(|| {
                provider_credential_id_for(
                    application.id.as_str(),
                    &request.credential_role,
                    credential_label.as_str(),
                )
            });
            if let Some(conflicting_credential) =
                state.provider_credentials.values().find(|credential| {
                    credential.id != id
                        && credential.provider_application_id == application.id
                        && credential.credential_role == request.credential_role
                        && credential.credential_label == credential_label
                })
            {
                return Err(RtcBackendApiError::Conflict(format!(
                    "RTC provider credential role label already exists in this application: {}",
                    conflicting_credential.id
                )));
            }
            let existing_credential = state.provider_credentials.get(id.as_str()).cloned();
            if let Some(existing_credential) = existing_credential.as_ref()
                && (existing_credential.credential_role != request.credential_role
                    || existing_credential.credential_label != credential_label)
            {
                return Err(RtcBackendApiError::BadRequest(format!(
                    "RTC provider credential role and label cannot be changed: {}",
                    existing_credential.id
                )));
            }
            if let Some(existing_credential) = existing_credential.as_ref()
                && (existing_credential.status == RtcProviderCredentialStatus::Revoked
                    || existing_credential.revoked_at.is_some())
            {
                return Err(RtcBackendApiError::Conflict(format!(
                    "RTC provider credential is revoked and cannot be changed: {}",
                    existing_credential.id
                )));
            }
            let secondary_ref =
                provider_credential_secondary_ref(&application.provider, &request.credential_role);
            let secondary_secret = if secondary_ref.is_some() && credential_secret.is_some() {
                secondary_secret_input.clone()
            } else {
                None
            };
            if secondary_ref.is_some() && credential_secret.is_some() && secondary_secret.is_none()
            {
                return Err(RtcBackendApiError::BadRequest(
                    "RTC provider credential role requires both credentialSecret and the paired secret field".to_string(),
                ));
            }
            let existing_has_sealed_secret =
                existing_credential.as_ref().is_some_and(|credential| {
                    credential.secret_configured
                        || credential
                            .secret_ciphertext
                            .as_deref()
                            .is_some_and(|value| !value.trim().is_empty())
                });
            if secondary_ref.is_some()
                && credential_secret.is_none()
                && existing_has_sealed_secret
                && secondary_secret_input
                    .as_deref()
                    .is_some_and(|value| ensure_secret_reference("fingerprint", value).is_err())
            {
                return Err(RtcBackendApiError::BadRequest(
                    "RTC provider credential role requires credentialSecret when the paired secret field is provided".to_string(),
                ));
            }
            let sealed_secret = seal_provider_credential_material(
                credential_ref.as_str(),
                secondary_ref.as_deref(),
                credential_secret.as_deref(),
                secondary_secret.as_deref(),
            )
            .map_err(|error| {
                RtcBackendApiError::Unavailable(format!(
                    "RTC provider credential secret cannot be stored: {error}"
                ))
            })?;
            let secret_fields = sealed_secret.fields.clone();
            let credential_fingerprint = sealed_secret.fingerprint.clone().or_else(|| {
                if secondary_ref.is_some() {
                    existing_credential
                        .as_ref()
                        .and_then(|credential| credential.credential_fingerprint.clone())
                        .or_else(|| {
                            credential_fingerprint_input
                                .as_deref()
                                .filter(|value| {
                                    ensure_secret_reference("fingerprint", value).is_ok()
                                })
                                .map(str::to_owned)
                        })
                } else {
                    credential_fingerprint_input.clone().or_else(|| {
                        existing_credential
                            .as_ref()
                            .and_then(|credential| credential.credential_fingerprint.clone())
                    })
                }
            });
            let credential_kind = normalized_optional_string(request.credential_kind.as_deref())
                .or_else(|| {
                    existing_credential
                        .as_ref()
                        .and_then(|credential| credential.credential_kind.clone())
                });
            let secret_version = normalized_optional_string(request.secret_version.as_deref())
                .or_else(|| {
                    existing_credential
                        .as_ref()
                        .and_then(|credential| credential.secret_version.clone())
                });
            let existing_status = existing_credential
                .as_ref()
                .map(|credential| credential.status.clone());
            let valid_from = request.valid_from.or_else(|| {
                existing_credential
                    .as_ref()
                    .and_then(|credential| credential.valid_from.clone())
            });
            let expires_at = request.expires_at.or_else(|| {
                existing_credential
                    .as_ref()
                    .and_then(|credential| credential.expires_at.clone())
            });
            let rotation_due_at = request.rotation_due_at.or_else(|| {
                existing_credential
                    .as_ref()
                    .and_then(|credential| credential.rotation_due_at.clone())
            });
            let previous_credential_ref = existing_credential
                .as_ref()
                .map(|credential| credential.credential_ref.clone());
            let created_by = existing_credential
                .as_ref()
                .and_then(|credential| credential.created_by.clone())
                .or_else(|| Some(actor_id.clone()));
            let created_at = existing_credential
                .as_ref()
                .and_then(|credential| credential.created_at.clone())
                .or_else(|| Some(now.clone()));
            let version = next_version(
                existing_credential
                    .as_ref()
                    .map(|credential| credential.version.as_str()),
            );
            let rotated_at = if let Some(existing_credential) = existing_credential.as_ref() {
                if existing_credential.credential_ref != credential_ref
                    || existing_credential.credential_fingerprint != credential_fingerprint
                    || existing_credential.secret_version != secret_version
                {
                    Some(now.clone())
                } else {
                    existing_credential.rotated_at.clone()
                }
            } else {
                None
            };
            let secret_ciphertext = sealed_secret.ciphertext.clone().or_else(|| {
                existing_credential
                    .as_ref()
                    .and_then(|credential| credential.secret_ciphertext.clone())
            });
            let secret_key_id = sealed_secret.key_id.clone().or_else(|| {
                existing_credential
                    .as_ref()
                    .and_then(|credential| credential.secret_key_id.clone())
            });
            let secret_algorithm = sealed_secret.algorithm.clone().or_else(|| {
                existing_credential
                    .as_ref()
                    .and_then(|credential| credential.secret_algorithm.clone())
            });
            let secret_masked_label = sealed_secret.masked_label.clone().or_else(|| {
                existing_credential
                    .as_ref()
                    .and_then(|credential| credential.secret_masked_label.clone())
            });
            let credential = RtcProviderCredential {
                id: id.clone(),
                tenant_id,
                organization_id,
                provider_account_id: application.provider_account_id.clone(),
                provider_application_id: application.id.clone(),
                provider: application.provider.clone(),
                credential_role: request.credential_role,
                credential_kind,
                credential_label,
                credential_ref,
                credential_fingerprint,
                secret_version,
                secret_configured: secret_ciphertext.is_some(),
                secret_masked_label,
                secret_ciphertext,
                secret_key_id,
                secret_algorithm,
                status: request
                    .status
                    .or(existing_status)
                    .unwrap_or(RtcProviderCredentialStatus::Active),
                valid_from,
                expires_at,
                rotation_due_at,
                rotated_at,
                revoked_at: None,
                last_verified_at: None,
                last_used_at: None,
                created_by,
                updated_by: Some(actor_id),
                created_at,
                updated_at: Some(now.clone()),
                version,
            };
            state.provider_credentials.insert(id, credential.clone());
            let mut refreshed_application = state
                .provider_applications
                .get(application.id.as_str())
                .cloned()
                .ok_or_else(|| {
                    RtcBackendApiError::NotFound(format!(
                        "RTC provider application not found: {}",
                        application.id
                    ))
                })?;
            update_application_credential_health(
                &mut refreshed_application,
                state.provider_credentials.values(),
                &now,
            );
            refreshed_application.version =
                next_version(Some(refreshed_application.version.as_str()));
            state.provider_applications.insert(
                refreshed_application.id.clone(),
                refreshed_application.clone(),
            );
            (
                credential,
                refreshed_application,
                secret_fields,
                previous_credential_ref,
            )
        };
        self.persist_changes(RtcPersistenceChangeSet {
            provider_applications: vec![application],
            provider_credentials: vec![credential.clone()],
            ..RtcPersistenceChangeSet::default()
        })
        .await
        .map_err(backend_error_from_product)?;
        for (secret_ref, secret) in secret_fields {
            self.secret_store.insert_scoped(
                credential.tenant_id.as_str(),
                credential.organization_id.as_str(),
                secret_ref.as_str(),
                secret.as_str(),
            );
        }
        if let Some(previous_ref) = previous_credential_ref
            .as_deref()
            .filter(|previous_ref| *previous_ref != credential.credential_ref.as_str())
        {
            let still_used = {
                let state = self.state.lock().expect("rtc product state lock");
                state.provider_credentials.values().any(|candidate| {
                    candidate.is_active()
                        && candidate.tenant_id == credential.tenant_id
                        && candidate.organization_id == credential.organization_id
                        && candidate.credential_ref == previous_ref
                })
            };
            if !still_used {
                self.secret_store.remove_scoped(
                    credential.tenant_id.as_str(),
                    credential.organization_id.as_str(),
                    previous_ref,
                );
            }
        }
        Ok(credential)
    }

    async fn retrieve_provider_credential_impl(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        provider_credential_id: String,
    ) -> Result<RtcProviderCredential, RtcBackendApiError> {
        self.get_or_load_provider_credential(
            tenant_id.as_str(),
            organization_id.as_deref(),
            provider_credential_id.as_str(),
        )
        .await
        .map_err(backend_error_from_product)
    }

    async fn revoke_provider_credential_impl(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        actor_id: String,
        provider_credential_id: String,
        _request: RtcProviderCredentialRevokeRequest,
    ) -> Result<RtcProviderCredential, RtcBackendApiError> {
        let scope_organization_id = organization_id.clone().unwrap_or_else(|| "0".to_string());
        self.ensure_scope_hydrated(&tenant_id, &scope_organization_id)
            .await
            .map_err(backend_error_from_product)?;
        let now = utc_now_rfc3339_millis();
        let (credential, application) = {
            let mut state = self.state.lock().expect("rtc product state lock");
            let mut credential = state
                .provider_credentials
                .get(provider_credential_id.as_str())
                .filter(|credential| {
                    credential.tenant_id == tenant_id
                        && organization_matches(
                            &credential.organization_id,
                            organization_id.as_deref(),
                        )
                })
                .cloned()
                .ok_or_else(|| {
                    RtcBackendApiError::NotFound(format!(
                        "RTC provider credential not found: {provider_credential_id}"
                    ))
                })?;
            credential.status = RtcProviderCredentialStatus::Revoked;
            credential.revoked_at = Some(now.clone());
            credential.updated_by = Some(actor_id);
            credential.updated_at = Some(now.clone());
            credential.version = next_version(Some(credential.version.as_str()));
            state
                .provider_credentials
                .insert(provider_credential_id, credential.clone());
            let mut application = state
                .provider_applications
                .get(credential.provider_application_id.as_str())
                .cloned()
                .ok_or_else(|| {
                    RtcBackendApiError::NotFound(format!(
                        "RTC provider application not found: {}",
                        credential.provider_application_id
                    ))
                })?;
            update_application_credential_health(
                &mut application,
                state.provider_credentials.values(),
                &now,
            );
            application.version = next_version(Some(application.version.as_str()));
            state
                .provider_applications
                .insert(application.id.clone(), application.clone());
            (credential, application)
        };
        self.persist_changes(RtcPersistenceChangeSet {
            provider_applications: vec![application],
            provider_credentials: vec![credential.clone()],
            ..RtcPersistenceChangeSet::default()
        })
        .await
        .map_err(backend_error_from_product)?;
        let mut revoked_refs = vec![credential.credential_ref.clone()];
        if let Some(secondary_ref) =
            provider_credential_secondary_ref(&credential.provider, &credential.credential_role)
        {
            revoked_refs.push(secondary_ref);
        }
        let still_active_refs = {
            let state = self.state.lock().expect("rtc product state lock");
            revoked_refs
                .iter()
                .map(|secret_ref| {
                    state.provider_credentials.values().any(|candidate| {
                        if !candidate.is_active()
                            || candidate.tenant_id != credential.tenant_id
                            || candidate.organization_id != credential.organization_id
                        {
                            return false;
                        }
                        if candidate.credential_ref == *secret_ref {
                            return true;
                        }
                        provider_credential_secondary_ref(
                            &candidate.provider,
                            &candidate.credential_role,
                        )
                        .as_deref()
                            == Some(secret_ref.as_str())
                    })
                })
                .collect::<Vec<_>>()
        };
        for (secret_ref, still_active) in revoked_refs.iter().zip(still_active_refs) {
            if !still_active {
                self.secret_store.remove_scoped(
                    credential.tenant_id.as_str(),
                    credential.organization_id.as_str(),
                    secret_ref.as_str(),
                );
            }
        }
        Ok(credential)
    }

    async fn upsert_provider_profile_impl(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        actor_id: String,
        provider_profile_id: Option<String>,
        request: RtcProviderProfileCommand,
    ) -> Result<RtcProviderProfile, RtcBackendApiError> {
        ensure_provider_adapter_available(&self.registry, request.provider.as_str())?;
        if let Some(credential_ref) = request.credential_ref.as_deref() {
            ensure_secret_reference("credential ref", credential_ref)?;
        }
        if let Some(webhook_secret_ref) = request.webhook_secret_ref.as_deref() {
            ensure_secret_reference("webhook secret ref", webhook_secret_ref)?;
        }
        if request.code.trim().is_empty() {
            return Err(RtcBackendApiError::BadRequest(
                "RTC provider profile code is required".to_string(),
            ));
        }
        if request.name.trim().is_empty() {
            return Err(RtcBackendApiError::BadRequest(
                "RTC provider profile name is required".to_string(),
            ));
        }
        if request.environment.trim().is_empty() {
            return Err(RtcBackendApiError::BadRequest(
                "RTC provider profile environment is required".to_string(),
            ));
        }
        let profile_environment =
            normalized_environment("provider profile environment", request.environment.as_str())?;
        let provider_application_id =
            normalized_optional_string(request.provider_application_id.as_deref());
        let now = utc_now_rfc3339_millis();
        let organization_id = organization_id.unwrap_or_else(|| "0".to_string());
        self.ensure_scope_hydrated(&tenant_id, &organization_id)
            .await
            .map_err(backend_error_from_product)?;
        let is_update = provider_profile_id.is_some();
        let id = provider_profile_id.unwrap_or_else(|| {
            profile_id(
                tenant_id.as_str(),
                organization_id.as_str(),
                request.provider.as_str(),
                request.code.as_str(),
            )
        });
        let (profile, cleared_default_profiles) = {
            let mut state = self.state.lock().expect("rtc product state lock");
            if is_update
                && !state
                    .provider_profiles
                    .get(id.as_str())
                    .is_some_and(|profile| {
                        profile.tenant_id == tenant_id
                            && profile.organization_id == organization_id
                            && profile.deleted_at.is_none()
                    })
            {
                return Err(RtcBackendApiError::NotFound(format!(
                    "RTC provider profile not found: {id}"
                )));
            }
            if let Some(conflicting_profile) = state.provider_profiles.values().find(|profile| {
                profile.id != id
                    && profile.tenant_id == tenant_id
                    && profile.organization_id == organization_id
                    && profile.provider == request.provider
                    && profile.code == request.code
                    && profile.deleted_at.is_none()
            }) {
                return Err(RtcBackendApiError::Conflict(format!(
                    "RTC provider profile code already exists in this scope: {}",
                    conflicting_profile.id
                )));
            }
            let existing_profile = state.provider_profiles.get(id.as_str()).cloned();
            if let Some(existing_profile) = existing_profile.as_ref()
                && existing_profile.provider != request.provider
            {
                return Err(RtcBackendApiError::BadRequest(format!(
                    "RTC provider profile provider cannot be changed: {}",
                    existing_profile.id
                )));
            }
            if let Some(existing_profile) = existing_profile.as_ref()
                && existing_profile.code != request.code
            {
                return Err(RtcBackendApiError::BadRequest(format!(
                    "RTC provider profile code cannot be changed: {}",
                    existing_profile.id
                )));
            }
            let created_by = existing_profile
                .as_ref()
                .and_then(|profile| profile.created_by.clone())
                .or_else(|| Some(actor_id.clone()));
            let created_at = existing_profile
                .as_ref()
                .and_then(|profile| profile.created_at.clone())
                .or_else(|| Some(now.clone()));
            let version = next_version(
                existing_profile
                    .as_ref()
                    .map(|profile| profile.version.as_str()),
            );
            let linked_provider_app_id = match provider_application_id.as_deref() {
                Some(application_id) => {
                    let application = state
                        .provider_applications
                        .get(application_id)
                        .filter(|application| {
                            application.tenant_id == tenant_id
                                && application.organization_id == organization_id
                                && application.deleted_at.is_none()
                        })
                        .ok_or_else(|| {
                            RtcBackendApiError::NotFound(format!(
                                "RTC provider application not found: {application_id}"
                            ))
                        })?;
                    if application.provider != request.provider {
                        return Err(RtcBackendApiError::BadRequest(format!(
                            "RTC provider application {} belongs to provider {}, not {}",
                            application.id, application.provider, request.provider
                        )));
                    }
                    Some(application.provider_application_id.clone())
                }
                None => None,
            };
            let requested_provider_app_id =
                normalized_optional_string(request.provider_app_id.as_deref());
            if let (Some(linked), Some(requested)) = (
                linked_provider_app_id.as_deref(),
                requested_provider_app_id.as_deref(),
            ) && linked != requested
            {
                return Err(RtcBackendApiError::BadRequest(format!(
                    "RTC provider profile providerAppId {} does not match linked application providerApplicationId {}",
                    requested, linked
                )));
            }
            let provider_app_id = linked_provider_app_id.or(requested_provider_app_id);
            let profile = RtcProviderProfile {
                id: id.clone(),
                tenant_id,
                organization_id,
                provider: request.provider,
                code: request.code,
                name: request.name,
                status: request.status.unwrap_or(RtcProviderProfileStatus::Active),
                is_default: request.is_default,
                priority: request.priority,
                environment: profile_environment,
                region: request.region,
                provider_application_id,
                provider_app_id,
                endpoint: request.endpoint,
                credential_ref: request.credential_ref,
                credential_fingerprint: existing_profile
                    .as_ref()
                    .and_then(|profile| profile.credential_fingerprint.clone()),
                webhook_secret_ref: request.webhook_secret_ref,
                webhook_secret_fingerprint: existing_profile
                    .as_ref()
                    .and_then(|profile| profile.webhook_secret_fingerprint.clone()),
                capabilities: request.capabilities,
                config_snapshot: request.config_snapshot,
                health_status: existing_profile
                    .as_ref()
                    .map(|profile| profile.health_status.clone())
                    .unwrap_or(RtcProviderHealthStatus::Unknown),
                last_verified_at: existing_profile
                    .as_ref()
                    .and_then(|profile| profile.last_verified_at.clone()),
                last_verification_latency_ms: existing_profile
                    .as_ref()
                    .and_then(|profile| profile.last_verification_latency_ms),
                last_verification_error: existing_profile
                    .as_ref()
                    .and_then(|profile| profile.last_verification_error.clone()),
                created_by,
                updated_by: Some(actor_id),
                created_at,
                updated_at: Some(now),
                version,
                deleted_at: None,
                deleted_by: None,
            };
            let cleared_default_profiles =
                if profile.is_default && profile.status == RtcProviderProfileStatus::Active {
                    clear_scoped_default_provider_profiles(
                        &mut state,
                        profile.tenant_id.as_str(),
                        profile.organization_id.as_str(),
                        profile.id.as_str(),
                    )
                } else {
                    Vec::new()
                };
            state.provider_profiles.insert(id, profile.clone());
            (profile, cleared_default_profiles)
        };
        let mut persisted_profiles = cleared_default_profiles;
        persisted_profiles.push(profile.clone());
        self.persist_changes(RtcPersistenceChangeSet {
            provider_profiles: persisted_profiles,
            ..RtcPersistenceChangeSet::default()
        })
        .await
        .map_err(backend_error_from_product)?;
        Ok(profile)
    }

    async fn activate_provider_profile_impl(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        actor_id: String,
        provider_profile_id: String,
    ) -> Result<RtcProviderProfile, RtcBackendApiError> {
        let scope_organization_id = organization_id.clone().unwrap_or_else(|| "0".to_string());
        self.ensure_scope_hydrated(&tenant_id, &scope_organization_id)
            .await
            .map_err(backend_error_from_product)?;
        let now = utc_now_rfc3339_millis();
        let mut profile = self
            .retrieve_provider_profile_impl(tenant_id, organization_id, provider_profile_id.clone())
            .await?;
        profile.status = RtcProviderProfileStatus::Active;
        profile.updated_by = Some(actor_id);
        profile.updated_at = Some(now);
        profile.version = next_version(Some(profile.version.as_str()));
        self.state
            .lock()
            .expect("rtc product state lock")
            .provider_profiles
            .insert(provider_profile_id, profile.clone());
        self.persist_changes(RtcPersistenceChangeSet {
            provider_profiles: vec![profile.clone()],
            ..RtcPersistenceChangeSet::default()
        })
        .await
        .map_err(backend_error_from_product)?;
        Ok(profile)
    }
    async fn retrieve_provider_profile_impl(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        provider_profile_id: String,
    ) -> Result<RtcProviderProfile, RtcBackendApiError> {
        self.get_or_load_provider_profile(
            tenant_id.as_str(),
            organization_id.as_deref(),
            provider_profile_id.as_str(),
        )
        .await
        .map_err(backend_error_from_product)
    }

    async fn disable_provider_profile_impl(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        actor_id: String,
        provider_profile_id: String,
        request: RtcProviderProfileDisableRequest,
    ) -> Result<RtcProviderProfile, RtcBackendApiError> {
        let scope_organization_id = organization_id.clone().unwrap_or_else(|| "0".to_string());
        self.ensure_scope_hydrated(&tenant_id, &scope_organization_id)
            .await
            .map_err(backend_error_from_product)?;
        let now = utc_now_rfc3339_millis();
        let mut profile = self
            .retrieve_provider_profile_impl(tenant_id, organization_id, provider_profile_id.clone())
            .await?;
        profile.status = RtcProviderProfileStatus::Disabled;
        profile.is_default = false;
        profile.updated_by = Some(actor_id);
        profile.updated_at = Some(now);
        profile.version = next_version(Some(profile.version.as_str()));
        profile.last_verification_error = request.reason;
        self.state
            .lock()
            .expect("rtc product state lock")
            .provider_profiles
            .insert(provider_profile_id, profile.clone());
        self.persist_changes(RtcPersistenceChangeSet {
            provider_profiles: vec![profile.clone()],
            ..RtcPersistenceChangeSet::default()
        })
        .await
        .map_err(backend_error_from_product)?;
        Ok(profile)
    }

    async fn verify_provider_profile_impl(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        provider_profile_id: String,
        request: RtcProviderProfileVerifyRequest,
    ) -> Result<RtcProviderProfileVerifyResult, RtcBackendApiError> {
        let scope_organization_id = organization_id.clone().unwrap_or_else(|| "0".to_string());
        self.ensure_scope_hydrated(&tenant_id, &scope_organization_id)
            .await
            .map_err(backend_error_from_product)?;
        let profile = self
            .retrieve_provider_profile_impl(
                tenant_id.clone(),
                organization_id,
                provider_profile_id.clone(),
            )
            .await?;
        let provider = self
            .registry
            .provider(profile.provider.as_str())
            .map_err(backend_error_from_registry)?;
        let verification_started_at = Instant::now();
        let (health_context, profile_scope_active) = {
            let state = self.state.lock().expect("rtc product state lock");
            let context = build_provider_query_credential_context(
                &state,
                tenant_id.as_str(),
                scope_organization_id.as_str(),
                Some(provider_profile_id.as_str()),
                self.secret_resolver.as_ref(),
            )?;
            (context, provider_profile_scope_is_active(&state, &profile))
        };
        let health = provider.provider_health_snapshot_with_context(health_context.as_ref());
        let verified_at = health.checked_at.clone();
        let mut checks = build_provider_profile_verify_checks(
            &profile,
            &health,
            &request.query_kind,
            self.secret_resolver.as_ref(),
        );
        if !profile_scope_active {
            checks.push(provider_profile_verify_check(
                "provider_application_scope",
                RtcProviderProfileVerifyCheckStatus::Failed,
                Some(
                    "provider profile is linked to a missing or inactive provider application or account"
                        .to_string(),
                ),
            ));
        }
        let latency_ms = elapsed_millis_u32(verification_started_at);
        if let Some(timeout_ms) = request.timeout_ms
            && latency_ms > timeout_ms
        {
            checks.push(provider_profile_verify_check(
                "verification_timeout",
                RtcProviderProfileVerifyCheckStatus::Failed,
                Some(format!(
                    "provider verification latency {latency_ms}ms exceeded timeoutMs {timeout_ms}ms"
                )),
            ));
        }
        let status = provider_profile_status_from_checks(&checks);
        let verification_error = provider_profile_verification_error(&checks, &status);
        let result = RtcProviderProfileVerifyResult {
            provider_profile_id: provider_profile_id.clone(),
            provider: profile.provider.clone(),
            status: status.clone(),
            verified_at: verified_at.clone(),
            latency_ms: Some(latency_ms),
            checks,
        };
        let persisted_profile = {
            let mut state = self.state.lock().expect("rtc product state lock");
            let stored = state
                .provider_profiles
                .get_mut(provider_profile_id.as_str())
                .ok_or_else(|| {
                    RtcBackendApiError::NotFound(format!(
                        "RTC provider profile not found: {provider_profile_id}"
                    ))
                })?;
            let verification = RtcProviderProfileVerification {
                provider_profile_id,
                provider: profile.provider,
                status,
                verified_at,
                latency_ms: Some(latency_ms),
                error: verification_error,
            };
            stored.health_status = verification.status;
            stored.last_verified_at = Some(verification.verified_at);
            stored.last_verification_latency_ms = verification.latency_ms;
            stored.last_verification_error = verification.error;
            stored.clone()
        };
        self.persist_changes(RtcPersistenceChangeSet {
            provider_profiles: vec![persisted_profile],
            ..RtcPersistenceChangeSet::default()
        })
        .await
        .map_err(backend_error_from_product)?;
        Ok(result)
    }

    async fn receive_provider_webhook_impl(
        &self,
        provider_key: String,
        ingress: RtcProviderWebhookIngress,
    ) -> Result<RtcProviderWebhookEventRecord, RtcBackendApiError> {
        let provider = self
            .registry
            .provider(provider_key.as_str())
            .map_err(backend_error_from_registry)?;
        let received_at = ingress
            .received_at
            .clone()
            .unwrap_or_else(utc_now_rfc3339_millis);
        let provider_payload = ingress.provider_parse_payload();
        let parsed = provider
            .parse_provider_webhook(RtcProviderWebhookParseRequest {
                provider: provider_key.clone(),
                provider_profile_id: ingress.provider_profile_id,
                received_at,
                headers: ingress.http_headers.clone(),
                raw_payload: provider_payload,
            })
            .map_err(|_| {
                RtcBackendApiError::BadRequest(
                    "RTC provider webhook payload is invalid".to_string(),
                )
            })?;
        validate_provider_webhook_freshness(parsed.occurred_at.as_deref())
            .map_err(backend_error_from_contract)?;
        if parsed.provider != provider_key {
            return Err(RtcBackendApiError::BadRequest(
                "RTC provider webhook provider mismatch".to_string(),
            ));
        }
        self.ensure_webhook_scope_hydrated(&parsed).await?;
        let (
            webhook_secret_ref,
            fallback_webhook_secret_ref,
            signature_header,
            secret_tenant_id,
            secret_organization_id,
        ) = {
            let state = self.state.lock().expect("rtc product state lock");
            let media_session_id = resolve_webhook_media_session_id(&state, &parsed);
            let provider_profile_id = validate_provider_webhook_event_binding(
                &state,
                &parsed,
                media_session_id.as_deref(),
            )
            .map_err(backend_error_from_product)?;
            let profile_id = provider_profile_id
                .or(parsed.provider_profile_id.clone())
                .ok_or_else(|| {
                    RtcBackendApiError::BadRequest(
                        "RTC provider webhook requires provider profile binding".to_string(),
                    )
                })?;
            let profile = provider_profile_by_id(&state, profile_id.as_str())
                .map_err(backend_error_from_product)?;
            let webhook_secret_ref = profile
                .webhook_secret_ref
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned);
            let fallback_webhook_secret_ref = (profile.provider == "livekit")
                .then(|| {
                    profile
                        .credential_ref
                        .as_deref()
                        .map(str::trim)
                        .filter(|value| !value.is_empty())
                        .map(str::to_owned)
                })
                .flatten();
            if webhook_secret_ref.is_none() && fallback_webhook_secret_ref.is_none() {
                return Err(RtcBackendApiError::BadRequest(
                    "RTC provider profile webhook secret ref is not configured".to_string(),
                ));
            }
            let signature_header = parsed.signature_header.clone();
            (
                webhook_secret_ref,
                fallback_webhook_secret_ref,
                signature_header,
                profile.tenant_id.clone(),
                profile.organization_id.clone(),
            )
        };
        let webhook_secret = webhook_secret_ref
            .as_deref()
            .and_then(|secret_ref| {
                self.secret_resolver
                    .resolve_secret_scoped(
                        secret_tenant_id.as_str(),
                        secret_organization_id.as_str(),
                        secret_ref,
                    )
                    .ok()
                    .filter(|secret| !secret.trim().is_empty())
            })
            .or_else(|| {
                fallback_webhook_secret_ref
                    .as_deref()
                    .and_then(|secret_ref| {
                        self.secret_resolver
                            .resolve_secret_scoped(
                                secret_tenant_id.as_str(),
                                secret_organization_id.as_str(),
                                secret_ref,
                            )
                            .ok()
                            .filter(|secret| !secret.trim().is_empty())
                    })
            })
            .ok_or_else(|| {
                RtcBackendApiError::BadRequest(
                    "RTC provider webhook secret could not be resolved".to_string(),
                )
            })?;
        provider
            .verify_provider_webhook_signature(RtcProviderWebhookVerifyRequest {
                headers: ingress.http_headers,
                raw_payload: ingress.raw_body,
                signature_header,
                webhook_secret,
            })
            .map_err(backend_error_from_contract)?;
        let record = self.build_webhook_event_record(parsed)?;
        let dedupe_key = webhook_record_dedupe_key(&record);
        if let Some(existing) = self.existing_webhook_event_by_dedupe_key(dedupe_key.as_str()) {
            return self.handle_existing_webhook_event(existing).await;
        }
        let reserved = {
            let mut state = self.state.lock().expect("rtc product state lock");
            state.webhook_dedupe_keys.insert(dedupe_key.clone())
        };
        if !reserved {
            return Err(RtcBackendApiError::Conflict(
                "RTC provider webhook event already received".to_string(),
            ));
        }
        let inserted = match self.persistence.try_insert_webhook_event(&record).await {
            Ok(inserted) => inserted,
            Err(error) => {
                self.state
                    .lock()
                    .expect("rtc product state lock")
                    .webhook_dedupe_keys
                    .remove(dedupe_key.as_str());
                return Err(backend_error_from_product(RtcProductError::from(error)));
            }
        };
        if !inserted {
            self.state
                .lock()
                .expect("rtc product state lock")
                .webhook_dedupe_keys
                .remove(dedupe_key.as_str());
            let existing = self
                .persistence
                .get_webhook_event_by_dedupe(
                    record.tenant_id.as_str(),
                    record.organization_id.as_str(),
                    record.provider.as_str(),
                    record.provider_profile_id.as_deref(),
                    record.external_event_id.as_deref(),
                    record.payload_hash.as_str(),
                )
                .await
                .map_err(RtcProductError::from)
                .map_err(backend_error_from_product)?;
            if let Some(existing) = existing {
                return self.handle_existing_webhook_event(existing).await;
            }
            return Err(RtcBackendApiError::Conflict(
                "RTC provider webhook event already processed".to_string(),
            ));
        }
        self.state
            .lock()
            .expect("rtc product state lock")
            .webhook_events
            .insert(record.id.clone(), record.clone());
        self.process_provider_webhook_record(&record)
            .await
            .map_err(backend_error_from_product)?;
        Ok(record)
    }

    async fn create_provider_query_job_impl(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        actor_id: String,
        request: RtcProviderQueryJobCreateRequest,
    ) -> Result<RtcProviderQueryJobRecord, RtcBackendApiError> {
        let organization_id = organization_id.unwrap_or_else(|| "0".to_string());
        self.ensure_scope_hydrated(&tenant_id, &organization_id)
            .await
            .map_err(backend_error_from_product)?;
        self.ensure_runtime_profiles(&tenant_id, Some(organization_id.as_str()));
        let query_request = self
            .resolve_provider_query_request(&tenant_id, &organization_id, request)
            .await?;
        let provider = self
            .registry
            .provider(query_request.provider.as_str())
            .map_err(backend_error_from_registry)?;
        let query_context = {
            let state = self.state.lock().expect("rtc product state lock");
            build_provider_query_credential_context(
                &state,
                tenant_id.as_str(),
                organization_id.as_str(),
                query_request.provider_profile_id.as_deref(),
                self.secret_resolver.as_ref(),
            )?
        };
        let mut result = provider
            .query_provider_state_with_context(query_request.clone(), query_context.as_ref())
            .map_err(backend_error_from_contract)?;
        normalize_provider_query_result(&mut result, &query_request)?;
        self.validate_provider_query_result(&tenant_id, &organization_id, &result)
            .map_err(backend_error_from_product)?;
        let job = self.record_provider_query_result(&tenant_id, Some(&organization_id), &result)?;
        if matches!(result.query_kind, RtcProviderQueryKind::RecordingArtifacts) {
            if let Err(error) = self
                .export_recording_artifacts_from_provider(
                    &tenant_id,
                    Some(&organization_id),
                    &actor_id,
                    &result,
                    None,
                    Some(job.id.clone()),
                )
                .await
            {
                if !recording_export_skipped_importer_unconfigured(&error) {
                    return Err(backend_error_from_product(error));
                }
            }
        }
        let changes = {
            let state = self.state.lock().expect("rtc product state lock");
            let query_snapshots = state
                .query_snapshots
                .values()
                .filter(|snapshot| snapshot.provider_query_job_id == job.id)
                .cloned()
                .collect();
            let media_sessions = job
                .media_session_id
                .as_deref()
                .and_then(|session_id| state.sessions.get(session_id).cloned())
                .into_iter()
                .collect();
            let media_artifacts = job
                .media_session_id
                .as_deref()
                .map(|session_id| {
                    state
                        .artifacts
                        .values()
                        .filter(|artifact| {
                            artifact.rtc_session_id == session_id
                                && artifact.source_provider_query_job_id.as_deref()
                                    == Some(job.id.as_str())
                        })
                        .cloned()
                        .collect()
                })
                .unwrap_or_else(Vec::new);
            RtcPersistenceChangeSet {
                media_sessions,
                media_artifacts,
                provider_query_jobs: vec![job.clone()],
                provider_query_snapshots: query_snapshots,
                ..RtcPersistenceChangeSet::default()
            }
        };
        self.persist_changes(changes)
            .await
            .map_err(backend_error_from_product)?;
        Ok(job)
    }

    async fn reconcile_stale_media_sessions_impl(
        &self,
    ) -> Result<RtcSessionReconcileResult, RtcProductError> {
        let (stale_candidates, provider_drift_candidates, failed_compensation_candidates) =
            if self.persistence_enabled {
                let policy =
                    load_recording_policy_settings_from_env().map_err(RtcProductError::Conflict)?;
                let query = RtcStaleMediaSessionReconcileQuery {
                    preparing_cutoff: session_reconcile_cutoff_rfc3339(
                        session_reconcile_preparing_max_age_ms().saturating_mul(1_000),
                    ),
                    active_default_cutoff: session_reconcile_cutoff_rfc3339(
                        session_reconcile_default_max_age_ms()
                            .saturating_add(session_reconcile_grace_ms()),
                    ),
                    batch_size: policy.reconcile_batch_size,
                };
                let db_candidates = self
                    .persistence
                    .list_stale_media_sessions_for_reconcile(query)
                    .await?;
                let reconcile_sessions = db_candidates
                    .stale_candidates
                    .iter()
                    .chain(db_candidates.provider_drift_candidates.iter())
                    .chain(db_candidates.failed_compensation_candidates.iter());
                {
                    let mut state = self.state.lock().expect("rtc product state lock");
                    for session in reconcile_sessions {
                        state.sessions.insert(session.id.clone(), session.clone());
                    }
                }
                let state = self.state.lock().expect("rtc product state lock");
                let mut stale_candidates = Vec::new();
                let mut provider_drift_candidates = Vec::new();
                let mut failed_compensation_candidates = Vec::new();
                for session in db_candidates
                    .stale_candidates
                    .iter()
                    .chain(db_candidates.provider_drift_candidates.iter())
                    .chain(db_candidates.failed_compensation_candidates.iter())
                {
                    if session_requires_reconcile(session, &state) {
                        stale_candidates.push((
                            session.tenant_id.clone(),
                            session.organization_id.clone(),
                            session.id.clone(),
                        ));
                    } else if session_requires_provider_state_sync(session, &state) {
                        provider_drift_candidates.push((
                            session.tenant_id.clone(),
                            session.organization_id.clone(),
                            session.id.clone(),
                        ));
                    } else if session.status == RtcMediaSessionStatus::Failed
                        && session
                            .provider_session_id
                            .as_deref()
                            .is_some_and(|value| !value.trim().is_empty())
                    {
                        failed_compensation_candidates.push((
                            session.tenant_id.clone(),
                            session.id.clone(),
                            session.provider_session_id.clone().expect("checked above"),
                        ));
                    }
                }
                (
                    stale_candidates,
                    provider_drift_candidates,
                    failed_compensation_candidates,
                )
            } else {
                let stale_candidates = {
                    let state = self.state.lock().expect("rtc product state lock");
                    state
                        .sessions
                        .values()
                        .filter(|session| session_requires_reconcile(session, &state))
                        .map(|session| {
                            (
                                session.tenant_id.clone(),
                                session.organization_id.clone(),
                                session.id.clone(),
                            )
                        })
                        .collect::<Vec<_>>()
                };
                let provider_drift_candidates = {
                    let state = self.state.lock().expect("rtc product state lock");
                    state
                        .sessions
                        .values()
                        .filter(|session| session_requires_provider_state_sync(session, &state))
                        .filter(|session| !session_requires_reconcile(session, &state))
                        .map(|session| {
                            (
                                session.tenant_id.clone(),
                                session.organization_id.clone(),
                                session.id.clone(),
                            )
                        })
                        .collect::<Vec<_>>()
                };
                let failed_compensation_candidates = {
                    let state = self.state.lock().expect("rtc product state lock");
                    state
                        .sessions
                        .values()
                        .filter(|session| {
                            session.status == RtcMediaSessionStatus::Failed
                                && session
                                    .provider_session_id
                                    .as_deref()
                                    .is_some_and(|value| !value.trim().is_empty())
                        })
                        .map(|session| {
                            (
                                session.tenant_id.clone(),
                                session.id.clone(),
                                session.provider_session_id.clone().expect("checked above"),
                            )
                        })
                        .collect::<Vec<_>>()
                };
                (
                    stale_candidates,
                    provider_drift_candidates,
                    failed_compensation_candidates,
                )
            };
        let mut result = RtcSessionReconcileResult {
            scanned: stale_candidates.len() + provider_drift_candidates.len(),
            ..RtcSessionReconcileResult::default()
        };
        for (tenant_id, organization_id, media_session_id) in stale_candidates {
            match self
                .close_media_session_impl(
                    tenant_id,
                    Some(organization_id),
                    RTC_SESSION_RECONCILE_ACTOR.to_string(),
                    media_session_id.clone(),
                    RtcCloseMediaSessionRequest {
                        reason: Some(reconcile_close_reason(media_session_id.as_str())),
                    },
                    RtcMediaSessionEndSource::SystemReconcile,
                )
                .await
            {
                Ok(_) => result.closed += 1,
                Err(error) => result.failures.push(backend_api_error_message(error)),
            }
        }
        for (tenant_id, organization_id, media_session_id) in provider_drift_candidates {
            result.provider_queried += 1;
            match self
                .reconcile_provider_session_state(
                    tenant_id.as_str(),
                    organization_id.as_str(),
                    media_session_id.as_str(),
                )
                .await
            {
                Ok(true) => {
                    result.provider_synced += 1;
                    result.closed += 1;
                }
                Ok(false) => result.skipped += 1,
                Err(error) => result.failures.push(error),
            }
        }
        for (tenant_id, media_session_id, _provider_session_id) in failed_compensation_candidates {
            match self
                .compensate_failed_provider_session(tenant_id.as_str(), media_session_id.as_str())
            {
                Ok(true) => result.compensated += 1,
                Ok(false) => {}
                Err(error) => result.failures.push(error),
            }
        }
        Ok(result)
    }

    async fn reconcile_recording_artifact_lifecycle_impl(
        &self,
        hard_delete_port: Option<&dyn RtcRecordingArtifactHardDeletePort>,
    ) -> Result<RtcRecordingArtifactLifecycleReconcileResult, RtcProductError> {
        let policy =
            load_recording_policy_settings_from_env().map_err(RtcProductError::Conflict)?;
        let query = RtcRecordingLifecycleReconcileQuery {
            batch_size: policy.reconcile_batch_size,
            soft_delete_cutoff: recording_lifecycle_cutoff_rfc3339(policy.soft_delete_after_days),
            hard_delete_cutoff: recording_lifecycle_cutoff_rfc3339(policy.hard_delete_after_days),
        };
        let candidates = if self.persistence_enabled {
            self.persistence
                .list_recording_artifact_lifecycle_candidates(query)
                .await?
        } else {
            let state = self.state.lock().expect("rtc product state lock");
            state.artifacts.values().cloned().collect()
        };

        let mut result = RtcRecordingArtifactLifecycleReconcileResult {
            scanned: candidates.len(),
            ..RtcRecordingArtifactLifecycleReconcileResult::default()
        };
        let mut persisted_artifacts = Vec::new();
        for artifact in candidates {
            if persisted_artifacts.len() >= policy.reconcile_batch_size as usize {
                break;
            }
            let action = evaluate_recording_lifecycle_action(&policy, &artifact);
            match action {
                RtcRecordingLifecycleAction::Retain => {
                    result.skipped += 1;
                }
                RtcRecordingLifecycleAction::SoftDelete => {
                    let mut updated = artifact.clone();
                    updated.artifact_status = RtcRecordingArtifactStatus::Deleted;
                    updated.failure_reason = Some(format!(
                        "soft-deleted-by:{RTC_RECORDING_LIFECYCLE_RECONCILE_ACTOR}"
                    ));
                    self.state
                        .lock()
                        .expect("rtc product state lock")
                        .artifacts
                        .insert(updated.id.clone(), updated.clone());
                    persisted_artifacts.push(updated);
                    result.soft_deleted += 1;
                }
                RtcRecordingLifecycleAction::HardDelete => {
                    let Some(port) = hard_delete_port else {
                        result.skipped += 1;
                        continue;
                    };
                    match port.hard_delete_recording_artifact(&artifact) {
                        Ok(()) => result.hard_deleted += 1,
                        Err(error) => result.failures.push(contract_error_message(&error)),
                    }
                }
            }
        }

        if !persisted_artifacts.is_empty() {
            self.persistence
                .persist_changes(RtcPersistenceChangeSet {
                    media_artifacts: persisted_artifacts,
                    ..RtcPersistenceChangeSet::default()
                })
                .await?;
        }

        Ok(result)
    }

    async fn reconcile_provider_session_state(
        &self,
        tenant_id: &str,
        organization_id: &str,
        media_session_id: &str,
    ) -> Result<bool, String> {
        let session = self
            .get_or_load_session(tenant_id, Some(organization_id), media_session_id)
            .await
            .map_err(|error| product_error_message(error))?;
        if !matches!(
            session.status,
            RtcMediaSessionStatus::Active | RtcMediaSessionStatus::Preparing
        ) {
            return Ok(false);
        }
        let provider_key = self
            .provider_for_session(&session)
            .map_err(|error| product_error_message(error))?;
        let provider = self
            .registry
            .provider(provider_key.as_str())
            .map_err(backend_error_from_registry)
            .map_err(|error| backend_api_error_message(error))?;
        let query_request = RtcProviderQueryRequest {
            provider: provider_key.clone(),
            provider_profile_id: session.provider_profile_id.clone(),
            query_kind: RtcProviderQueryKind::MediaSessionState,
            room_id: Some(session.room_id.clone()),
            rtc_session_id: Some(session.id.clone()),
            provider_session_id: session.provider_session_id.clone(),
            cursor: None,
        };
        let query_context = {
            let state = self.state.lock().expect("rtc product state lock");
            build_provider_query_credential_context(
                &state,
                tenant_id,
                organization_id,
                query_request.provider_profile_id.as_deref(),
                self.secret_resolver.as_ref(),
            )
            .map_err(|error| backend_api_error_message(error))?
        };
        let mut result = provider
            .query_provider_state_with_context(query_request.clone(), query_context.as_ref())
            .map_err(|error| contract_error_message(&error))?;
        normalize_provider_query_result(&mut result, &query_request)
            .map_err(|error| backend_api_error_message(error))?;
        if !provider_query_indicates_session_ended(&result) {
            return Ok(false);
        }
        self.close_media_session_impl(
            tenant_id.to_string(),
            Some(organization_id.to_string()),
            RTC_SESSION_RECONCILE_ACTOR.to_string(),
            media_session_id.to_string(),
            RtcCloseMediaSessionRequest {
                reason: Some(format!(
                    "provider state sync reconciliation: {}",
                    reconcile_close_reason(media_session_id)
                )),
            },
            RtcMediaSessionEndSource::ProviderStateSync,
        )
        .await
        .map_err(|error| backend_api_error_message(error))?;
        Ok(true)
    }

    fn compensate_failed_provider_session(
        &self,
        tenant_id: &str,
        media_session_id: &str,
    ) -> Result<bool, String> {
        let session = self
            .get_session(tenant_id, None, media_session_id)
            .map_err(|error| product_error_message(error))?;
        if session.status != RtcMediaSessionStatus::Failed {
            return Ok(false);
        }
        if session
            .provider_session_id
            .as_deref()
            .is_none_or(str::is_empty)
        {
            return Ok(false);
        }
        let provider_key = self
            .provider_for_session(&session)
            .map_err(|error| product_error_message(error))?;
        let provider = self
            .registry
            .provider(provider_key.as_str())
            .map_err(backend_error_from_registry)
            .map_err(|error| backend_api_error_message(error))?;
        provider
            .close_session(tenant_id, media_session_id)
            .map_err(|error| contract_error_message(&error))?;
        Ok(true)
    }

    async fn close_media_session_impl(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        actor_id: String,
        media_session_id: String,
        request: RtcCloseMediaSessionRequest,
        end_source: RtcMediaSessionEndSource,
    ) -> Result<RtcMediaSession, RtcBackendApiError> {
        let scope_organization_id = organization_id.clone().unwrap_or_else(|| "0".to_string());
        self.ensure_scope_hydrated(&tenant_id, &scope_organization_id)
            .await
            .map_err(backend_error_from_product)?;
        let mut session = self
            .get_or_load_session(&tenant_id, organization_id.as_deref(), &media_session_id)
            .await
            .map_err(backend_error_from_product)?;
        let already_ended = session.status == RtcMediaSessionStatus::Ended;
        if already_ended {
            let now = session
                .ended_at
                .clone()
                .unwrap_or_else(utc_now_rfc3339_millis);
            let organization_scope = organization_id.as_deref().unwrap_or("0").to_string();
            let completion = self
                .build_completion_record(&media_session_id, now.clone())
                .map_err(backend_error_from_product)?;
            let (stored_session, changes) = {
                let mut state = self.state.lock().expect("rtc product state lock");
                state
                    .completion_records
                    .insert(media_session_id.clone(), completion.clone());
                let stored_session = state
                    .sessions
                    .get(media_session_id.as_str())
                    .cloned()
                    .unwrap_or(session.clone());
                (
                    stored_session.clone(),
                    RtcPersistenceChangeSet {
                        media_sessions: vec![stored_session],
                        media_participants: state
                            .participants
                            .values()
                            .filter(|participant| participant.session_id == media_session_id)
                            .cloned()
                            .collect(),
                        media_artifacts: state
                            .artifacts
                            .values()
                            .filter(|artifact| artifact.rtc_session_id == media_session_id)
                            .cloned()
                            .collect(),
                        completion_records: vec![completion],
                        session_token_grant_revocations: vec![RtcSessionTokenGrantRevocation {
                            tenant_id: tenant_id.clone(),
                            organization_id: organization_scope.clone(),
                            session_id: media_session_id.clone(),
                            participant_id: None,
                            revoked_at: now.clone(),
                        }],
                        ..RtcPersistenceChangeSet::default()
                    },
                )
            };
            self.persist_changes(changes)
                .await
                .map_err(backend_error_from_product)?;
            self.active_session_tracker
                .close(tenant_id.as_str(), media_session_id.as_str());
            return Ok(stored_session);
        }
        let provider_key = self
            .provider_for_session(&session)
            .map_err(backend_error_from_product)?;
        let provider = self
            .registry
            .provider(provider_key.as_str())
            .map_err(backend_error_from_registry)?;
        session.status = RtcMediaSessionStatus::Closing;
        self.state
            .lock()
            .expect("rtc product state lock")
            .sessions
            .insert(media_session_id.clone(), session.clone());
        self.persist_changes(RtcPersistenceChangeSet {
            media_sessions: vec![session.clone()],
            ..RtcPersistenceChangeSet::default()
        })
        .await
        .map_err(backend_error_from_product)?;
        provider
            .close_session(&tenant_id, &media_session_id)
            .map_err(backend_error_from_contract)?;
        let now = utc_now_rfc3339_millis();
        session.status = RtcMediaSessionStatus::Ended;
        session.ended_at = Some(now.clone());
        session.completion_recorded_at = Some(now.clone());
        session.end_reason = request.reason;
        session.end_source = Some(end_source);
        self.state
            .lock()
            .expect("rtc product state lock")
            .sessions
            .insert(media_session_id.clone(), session.clone());
        let now = session
            .ended_at
            .clone()
            .unwrap_or_else(utc_now_rfc3339_millis);
        let query_result = RtcProviderQueryResult {
            provider: provider_key,
            provider_profile_id: session.provider_profile_id.clone(),
            query_kind: RtcProviderQueryKind::RecordingArtifacts,
            room_id: Some(session.room_id.clone()),
            rtc_session_id: Some(session.id.clone()),
            provider_session_id: session.provider_session_id.clone(),
            status: "closed".to_string(),
            raw_provider_action: "CloseMediaSessionExportArtifacts".to_string(),
            result_snapshot_json: "{}".to_string(),
            next_cursor: None,
            queried_at: now.clone(),
        };
        let query_job = self.record_provider_query_result(
            &tenant_id,
            organization_id.as_deref(),
            &query_result,
        )?;
        if let Err(error) = self
            .export_recording_artifacts_from_provider(
                &tenant_id,
                organization_id.as_deref(),
                &actor_id,
                &query_result,
                None,
                Some(query_job.id.clone()),
            )
            .await
        {
            if !recording_export_skipped_importer_unconfigured(&error) {
                return Err(backend_error_from_product(error));
            }
        }
        let completion = self
            .build_completion_record(&media_session_id, now.clone())
            .map_err(backend_error_from_product)?;
        let organization_scope = organization_id.as_deref().unwrap_or("0").to_string();
        let (stored_session, changes) = {
            let mut state = self.state.lock().expect("rtc product state lock");
            state
                .completion_records
                .insert(media_session_id.clone(), completion.clone());
            let stored_session = state
                .sessions
                .get(media_session_id.as_str())
                .cloned()
                .unwrap_or_else(|| session.clone());
            let query_snapshots = state
                .query_snapshots
                .values()
                .filter(|snapshot| snapshot.provider_query_job_id == query_job.id)
                .cloned()
                .collect();
            (
                stored_session.clone(),
                RtcPersistenceChangeSet {
                    media_sessions: vec![stored_session],
                    media_participants: state
                        .participants
                        .values()
                        .filter(|participant| participant.session_id == media_session_id)
                        .cloned()
                        .collect(),
                    media_artifacts: state
                        .artifacts
                        .values()
                        .filter(|artifact| artifact.rtc_session_id == media_session_id)
                        .cloned()
                        .collect(),
                    completion_records: vec![completion],
                    provider_query_jobs: vec![query_job],
                    provider_query_snapshots: query_snapshots,
                    session_token_grant_revocations: vec![RtcSessionTokenGrantRevocation {
                        tenant_id: tenant_id.clone(),
                        organization_id: organization_scope.clone(),
                        session_id: media_session_id.clone(),
                        participant_id: None,
                        revoked_at: now.clone(),
                    }],
                    ..RtcPersistenceChangeSet::default()
                },
            )
        };
        self.persist_changes(changes)
            .await
            .map_err(backend_error_from_product)?;
        self.active_session_tracker
            .close(tenant_id.as_str(), media_session_id.as_str());
        Ok(stored_session)
    }

    async fn persist_changes(
        &self,
        mut changes: RtcPersistenceChangeSet,
    ) -> Result<(), RtcProductError> {
        if changes.is_empty() {
            return Ok(());
        }
        let mut version_inputs = BTreeMap::new();
        if !changes.media_sessions.is_empty() {
            let state = self.state.lock().expect("rtc product state lock");
            for session in &changes.media_sessions {
                let had_version = state.session_versions.contains_key(&session.id);
                let expected_version = state
                    .session_versions
                    .get(&session.id)
                    .copied()
                    .unwrap_or(0);
                version_inputs.insert(session.id.clone(), (had_version, expected_version));
                changes
                    .media_session_persist_versions
                    .insert(session.id.clone(), expected_version);
            }
        }
        self.persistence.persist_changes(changes.clone()).await?;
        if !changes.media_sessions.is_empty() {
            let mut state = self.state.lock().expect("rtc product state lock");
            for session in &changes.media_sessions {
                let (had_version, expected_version) = version_inputs
                    .get(&session.id)
                    .copied()
                    .unwrap_or((false, 0));
                let next_version = if expected_version == 0 && !had_version {
                    0
                } else {
                    expected_version + 1
                };
                state
                    .session_versions
                    .insert(session.id.clone(), next_version);
            }
        }
        Ok(())
    }

    fn ensure_runtime_profiles(&self, tenant_id: &str, organization_id: Option<&str>) {
        let organization_id = organization_id.unwrap_or("0");
        let mut state = self.state.lock().expect("rtc product state lock");
        for descriptor in self.registry.descriptors() {
            let id = profile_id(
                tenant_id,
                organization_id,
                &descriptor.provider_kind,
                "default",
            );
            if state.provider_profiles.contains_key(id.as_str()) {
                continue;
            }
            // A seeded or operator-managed profile for the same provider/code
            // is the runtime authority; never shadow it with the synthetic
            // plugin-default profile (the synthetic one has no credentialRef).
            if state.provider_profiles.values().any(|profile| {
                profile.tenant_id == tenant_id
                    && profile.organization_id == organization_id
                    && profile.provider == descriptor.provider_kind
                    && profile.code == "default"
                    && profile.deleted_at.is_none()
            }) {
                continue;
            }
            let profile = profile_from_descriptor(tenant_id, organization_id, descriptor);
            if profile.is_default && profile.status == RtcProviderProfileStatus::Active {
                let _ = clear_scoped_default_provider_profiles(
                    &mut state,
                    profile.tenant_id.as_str(),
                    profile.organization_id.as_str(),
                    profile.id.as_str(),
                );
            }
            state.provider_profiles.insert(id, profile);
        }
    }

    fn provider_profile_signing_ready(&self, profile: &RtcProviderProfile) -> bool {
        if rtc_allows_development_provider_placeholders() {
            return true;
        }
        if !non_empty_optional(profile.provider_app_id.as_deref()) {
            return false;
        }
        let Some(credential_ref) = profile
            .credential_ref
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        else {
            return false;
        };
        self.secret_resolver
            .resolve_secret_scoped(
                profile.tenant_id.as_str(),
                profile.organization_id.as_str(),
                credential_ref,
            )
            .map(|secret| !secret.trim().is_empty())
            .unwrap_or(false)
    }

    fn select_provider(
        &self,
        tenant_id: &str,
        organization_id: &str,
        provider: Option<&str>,
        provider_profile_id: Option<&str>,
        region: Option<&str>,
    ) -> Result<(String, String), RtcProductError> {
        let state = self.state.lock().expect("rtc product state lock");
        if let Some(provider_profile_id) = provider_profile_id {
            let profile = state
                .provider_profiles
                .get(provider_profile_id)
                .ok_or_else(|| {
                    RtcProductError::NotFound(format!(
                        "RTC provider profile not found: {provider_profile_id}"
                    ))
                })?;
            ensure_selectable_provider_profile(
                profile,
                tenant_id,
                organization_id,
                provider,
                Some(self.provider_profile_signing_ready(profile)),
            )?;
            if !provider_profile_scope_is_active(&state, profile) {
                return Err(RtcProductError::Unavailable(format!(
                    "RTC provider profile {} is linked to an inactive provider application or account",
                    profile.id
                )));
            }
            return Ok((profile.provider.clone(), profile.id.clone()));
        }

        if let Some(region) = normalized_optional_filter(region)
            && let Some(selected_profile) = select_scoped_provider_profile_by_region_route(
                &state,
                tenant_id,
                organization_id,
                provider,
                region,
                |profile| self.provider_profile_signing_ready(profile),
            )?
        {
            return Ok((
                selected_profile.provider.clone(),
                selected_profile.id.clone(),
            ));
        }

        let selected_profile = select_scoped_provider_profile(
            &state,
            tenant_id,
            organization_id,
            provider,
            self.registry.default_provider_key(),
            |profile| self.provider_profile_signing_ready(profile),
        )?;
        let provider_key = selected_profile.provider.clone();
        self.registry
            .provider(provider_key.as_str())
            .map_err(RtcProductError::from)?;
        Ok((provider_key, selected_profile.id.clone()))
    }

    fn provider_for_session(&self, session: &RtcMediaSession) -> Result<String, RtcProductError> {
        if let Some(provider_profile_id) = &session.provider_profile_id {
            let state = self.state.lock().expect("rtc product state lock");
            if let Some(profile) = state.provider_profiles.get(provider_profile_id.as_str()) {
                return Ok(profile.provider.clone());
            }
        }
        session
            .provider_session_id
            .as_deref()
            .and_then(|value| {
                value
                    .split_once(':')
                    .map(|(provider, _)| provider.to_string())
            })
            .ok_or_else(|| {
                RtcProductError::Unavailable("RTC session has no provider binding".to_string())
            })
    }

    fn ensure_participant_credential_authorized(
        &self,
        session: &RtcMediaSession,
        user_id: &str,
        participant_id: &str,
    ) -> Result<(), RtcAppApiError> {
        if user_id == participant_id || session.owner_user_id == user_id {
            return Ok(());
        }
        let state = self.state.lock().expect("rtc product state lock");
        let authorized = state.participants.values().any(|participant| {
            participant.session_id == session.id
                && participant.id == participant_id
                && participant.user_id == user_id
        });
        if authorized {
            return Ok(());
        }
        Err(RtcAppApiError::Forbidden(
            "RTC participant credential can only be issued for the authenticated participant or session owner"
                .to_string(),
        ))
    }

    async fn resolve_idempotent_media_session_create(
        &self,
        tenant_id: &str,
        organization_id: &str,
        idempotency_key: &str,
        request: &RtcCreateAppMediaSessionRequest,
    ) -> Result<Option<RtcMediaSession>, RtcProductError> {
        let incoming_payload_hash = media_session_create_idempotency_payload_for_request(request);
        let cache_key = media_session_idempotency_key(tenant_id, organization_id, idempotency_key);
        let cached_entry = {
            let state = self.state.lock().expect("rtc product state lock");
            state.create_idempotency.get(cache_key.as_str()).cloned()
        };
        let resolved_entry = if let Some(entry) = cached_entry {
            Some(entry)
        } else if let Some(record) = self
            .persistence
            .resolve_media_session_idempotency_record(tenant_id, organization_id, idempotency_key)
            .await
            .map_err(RtcProductError::from)?
        {
            let entry = RtcMediaSessionIdempotencyCacheEntry {
                media_session_id: record.media_session_id,
                payload_hash: record.payload_hash,
            };
            let mut state = self.state.lock().expect("rtc product state lock");
            state.create_idempotency.insert(cache_key, entry.clone());
            Some(entry)
        } else {
            None
        };

        let Some(entry) = resolved_entry else {
            return Ok(None);
        };
        ensure_idempotent_media_session_create_payload_matches(
            entry.payload_hash.as_str(),
            incoming_payload_hash.as_str(),
            idempotency_key,
        )?;
        let session = self
            .get_or_load_session(
                tenant_id,
                Some(organization_id),
                entry.media_session_id.as_str(),
            )
            .await?;
        Ok(Some(session))
    }

    async fn get_or_load_session(
        &self,
        tenant_id: &str,
        organization_id: Option<&str>,
        media_session_id: &str,
    ) -> Result<RtcMediaSession, RtcProductError> {
        if let Ok(session) = self.get_session(tenant_id, organization_id, media_session_id) {
            return Ok(session);
        }
        let organization_id = organization_id.unwrap_or("0");
        let Some(session) = self
            .persistence
            .load_media_session(tenant_id, organization_id, media_session_id)
            .await
            .map_err(RtcProductError::from)?
        else {
            return Err(RtcProductError::NotFound(format!(
                "RTC media session not found: {media_session_id}"
            )));
        };
        if session.tenant_id != tenant_id
            || !organization_matches(&session.organization_id, Some(organization_id))
        {
            return Err(RtcProductError::Forbidden(
                "RTC media session scope does not match request".to_string(),
            ));
        }
        {
            let mut state = self.state.lock().expect("rtc product state lock");
            for participant in &session.participants {
                state.participants.insert(
                    participant_state_key(participant.session_id.as_str(), participant.id.as_str()),
                    participant.clone(),
                );
            }
            state.sessions.insert(session.id.clone(), session.clone());
        }
        if self.persistence_enabled {
            if let Some(version) = self
                .persistence
                .get_media_session_persist_version(tenant_id, organization_id, media_session_id)
                .await
                .map_err(RtcProductError::from)?
            {
                let mut state = self.state.lock().expect("rtc product state lock");
                state.session_versions.insert(session.id.clone(), version);
            }
            let details = self
                .persistence
                .load_media_session_details(tenant_id, organization_id, media_session_id)
                .await
                .map_err(RtcProductError::from)?;
            let mut state = self.state.lock().expect("rtc product state lock");
            for track in details.media_tracks {
                state.tracks.insert(track.id.clone(), track);
            }
            for artifact in details.media_artifacts {
                if artifact.tenant_id == tenant_id {
                    state.artifacts.insert(artifact.id.clone(), artifact);
                }
            }
            for sample in details.quality_samples {
                state.quality_samples.insert(sample.id.clone(), sample);
            }
            for completion in details.completion_records {
                if completion.tenant_id == tenant_id
                    && completion.organization_id == organization_id
                {
                    state
                        .completion_records
                        .insert(completion.id.clone(), completion);
                }
            }
        }
        let state = self.state.lock().expect("rtc product state lock");
        Ok(session_with_participants(&state, session))
    }

    async fn get_or_load_provider_account(
        &self,
        tenant_id: &str,
        organization_id: Option<&str>,
        provider_account_id: &str,
    ) -> Result<RtcProviderAccount, RtcProductError> {
        let organization_id = organization_id.unwrap_or("0");
        {
            let state = self.state.lock().expect("rtc product state lock");
            if let Some(account) =
                state
                    .provider_accounts
                    .get(provider_account_id)
                    .filter(|account| {
                        account.tenant_id == tenant_id
                            && organization_matches(&account.organization_id, Some(organization_id))
                            && account.deleted_at.is_none()
                    })
            {
                return Ok(account.clone());
            }
        }
        if !self.persistence_enabled {
            return Err(RtcProductError::NotFound(format!(
                "RTC provider account not found: {provider_account_id}"
            )));
        }
        let account = self
            .persistence
            .get_provider_account(tenant_id, organization_id, provider_account_id)
            .await
            .map_err(RtcProductError::from)?
            .ok_or_else(|| {
                RtcProductError::NotFound(format!(
                    "RTC provider account not found: {provider_account_id}"
                ))
            })?;
        let mut state = self.state.lock().expect("rtc product state lock");
        state
            .provider_accounts
            .insert(account.id.clone(), account.clone());
        Ok(account)
    }

    async fn get_or_load_provider_application(
        &self,
        tenant_id: &str,
        organization_id: Option<&str>,
        provider_application_id: &str,
    ) -> Result<RtcProviderApplication, RtcProductError> {
        let organization_id = organization_id.unwrap_or("0");
        {
            let state = self.state.lock().expect("rtc product state lock");
            if let Some(application) = state
                .provider_applications
                .get(provider_application_id)
                .filter(|application| {
                    application.tenant_id == tenant_id
                        && organization_matches(&application.organization_id, Some(organization_id))
                        && application.deleted_at.is_none()
                })
            {
                return Ok(application.clone());
            }
        }
        if !self.persistence_enabled {
            return Err(RtcProductError::NotFound(format!(
                "RTC provider application not found: {provider_application_id}"
            )));
        }
        let application = self
            .persistence
            .get_provider_application(tenant_id, organization_id, provider_application_id)
            .await
            .map_err(RtcProductError::from)?
            .ok_or_else(|| {
                RtcProductError::NotFound(format!(
                    "RTC provider application not found: {provider_application_id}"
                ))
            })?;
        let mut state = self.state.lock().expect("rtc product state lock");
        state
            .provider_applications
            .insert(application.id.clone(), application.clone());
        Ok(application)
    }

    async fn get_or_load_provider_credential(
        &self,
        tenant_id: &str,
        organization_id: Option<&str>,
        provider_credential_id: &str,
    ) -> Result<RtcProviderCredential, RtcProductError> {
        let organization_id = organization_id.unwrap_or("0");
        {
            let state = self.state.lock().expect("rtc product state lock");
            if let Some(credential) = state
                .provider_credentials
                .get(provider_credential_id)
                .filter(|credential| {
                    credential.tenant_id == tenant_id
                        && organization_matches(&credential.organization_id, Some(organization_id))
                })
            {
                return Ok(credential.clone());
            }
        }
        if !self.persistence_enabled {
            return Err(RtcProductError::NotFound(format!(
                "RTC provider credential not found: {provider_credential_id}"
            )));
        }
        let credential = self
            .persistence
            .get_provider_credential(tenant_id, organization_id, provider_credential_id)
            .await
            .map_err(RtcProductError::from)?
            .ok_or_else(|| {
                RtcProductError::NotFound(format!(
                    "RTC provider credential not found: {provider_credential_id}"
                ))
            })?;
        let mut state = self.state.lock().expect("rtc product state lock");
        state
            .provider_credentials
            .insert(credential.id.clone(), credential.clone());
        Ok(credential)
    }

    async fn get_or_load_provider_profile(
        &self,
        tenant_id: &str,
        organization_id: Option<&str>,
        provider_profile_id: &str,
    ) -> Result<RtcProviderProfile, RtcProductError> {
        self.ensure_runtime_profiles(tenant_id, organization_id);
        let organization_id = organization_id.unwrap_or("0");
        {
            let state = self.state.lock().expect("rtc product state lock");
            if let Some(profile) =
                state
                    .provider_profiles
                    .get(provider_profile_id)
                    .filter(|profile| {
                        profile.tenant_id == tenant_id
                            && organization_matches(&profile.organization_id, Some(organization_id))
                    })
            {
                return Ok(profile.clone());
            }
        }
        if !self.persistence_enabled {
            return Err(RtcProductError::NotFound(format!(
                "RTC provider profile not found: {provider_profile_id}"
            )));
        }
        let profile = self
            .persistence
            .get_provider_profile(tenant_id, organization_id, provider_profile_id)
            .await
            .map_err(RtcProductError::from)?
            .ok_or_else(|| {
                RtcProductError::NotFound(format!(
                    "RTC provider profile not found: {provider_profile_id}"
                ))
            })?;
        let mut state = self.state.lock().expect("rtc product state lock");
        state
            .provider_profiles
            .insert(profile.id.clone(), profile.clone());
        Ok(profile)
    }

    async fn get_or_load_provider_route(
        &self,
        tenant_id: &str,
        organization_id: Option<&str>,
        provider_route_id: &str,
    ) -> Result<RtcProviderRoute, RtcProductError> {
        let organization_id = organization_id.unwrap_or("0");
        {
            let state = self.state.lock().expect("rtc product state lock");
            if let Some(route) = state
                .provider_routes
                .get(provider_route_id)
                .filter(|route| {
                    route.tenant_id == tenant_id
                        && organization_matches(&route.organization_id, Some(organization_id))
                })
            {
                return Ok(route.clone());
            }
        }
        if !self.persistence_enabled {
            return Err(RtcProductError::NotFound(format!(
                "RTC provider route not found: {provider_route_id}"
            )));
        }
        let route = self
            .persistence
            .get_provider_route(tenant_id, organization_id, provider_route_id)
            .await
            .map_err(RtcProductError::from)?
            .ok_or_else(|| {
                RtcProductError::NotFound(format!(
                    "RTC provider route not found: {provider_route_id}"
                ))
            })?;
        let mut state = self.state.lock().expect("rtc product state lock");
        state
            .provider_routes
            .insert(route.id.clone(), route.clone());
        Ok(route)
    }
    async fn activate_provider_route_impl(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        provider_route_id: String,
    ) -> Result<RtcProviderRoute, RtcBackendApiError> {
        let mut route = self
            .retrieve_provider_route_impl(tenant_id, organization_id, provider_route_id.clone())
            .await?;
        route.status = RtcProviderRouteStatus::Active;
        self.state
            .lock()
            .expect("rtc product state lock")
            .provider_routes
            .insert(provider_route_id, route.clone());
        self.persist_changes(RtcPersistenceChangeSet {
            provider_routes: vec![route.clone()],
            ..RtcPersistenceChangeSet::default()
        })
        .await
        .map_err(backend_error_from_product)?;
        Ok(route)
    }

    async fn get_or_load_provider_query_job(
        &self,
        tenant_id: &str,
        organization_id: Option<&str>,
        provider_query_job_id: &str,
    ) -> Result<RtcProviderQueryJobRecord, RtcProductError> {
        let organization_id = organization_id.unwrap_or("0");
        {
            let state = self.state.lock().expect("rtc product state lock");
            if let Some(job) = state.query_jobs.get(provider_query_job_id).filter(|job| {
                job.tenant_id == tenant_id
                    && organization_matches(&job.organization_id, Some(organization_id))
            }) {
                return Ok(job.clone());
            }
        }
        if !self.persistence_enabled {
            return Err(RtcProductError::NotFound(format!(
                "RTC provider query job not found: {provider_query_job_id}"
            )));
        }
        let job = self
            .persistence
            .get_provider_query_job(tenant_id, organization_id, provider_query_job_id)
            .await
            .map_err(RtcProductError::from)?
            .ok_or_else(|| {
                RtcProductError::NotFound(format!(
                    "RTC provider query job not found: {provider_query_job_id}"
                ))
            })?;
        let mut state = self.state.lock().expect("rtc product state lock");
        state.query_jobs.insert(job.id.clone(), job.clone());
        Ok(job)
    }

    fn get_session(
        &self,
        tenant_id: &str,
        organization_id: Option<&str>,
        media_session_id: &str,
    ) -> Result<RtcMediaSession, RtcProductError> {
        let state = self.state.lock().expect("rtc product state lock");
        state
            .sessions
            .get(media_session_id)
            .filter(|session| {
                session.tenant_id == tenant_id
                    && organization_matches(&session.organization_id, organization_id)
            })
            .map(|session| session_with_participants(&state, session.clone()))
            .ok_or_else(|| {
                RtcProductError::NotFound(format!(
                    "RTC media session not found: {media_session_id}"
                ))
            })
    }

    async fn resolve_provider_query_request(
        &self,
        tenant_id: &str,
        organization_id: &str,
        request: RtcProviderQueryJobCreateRequest,
    ) -> Result<RtcProviderQueryRequest, RtcBackendApiError> {
        if let Some(provider_profile_id) = request.provider_profile_id.as_deref() {
            let loaded = {
                let state = self.state.lock().expect("rtc product state lock");
                state.provider_profiles.contains_key(provider_profile_id)
            };
            if !loaded {
                self.get_or_load_provider_profile(
                    tenant_id,
                    Some(organization_id),
                    provider_profile_id,
                )
                .await
                .map_err(backend_error_from_product)?;
            }
        }
        if let Some(media_session_id) = request.media_session_id.as_deref() {
            let session = self
                .get_or_load_session(tenant_id, Some(organization_id), media_session_id)
                .await
                .map_err(backend_error_from_product)?;
            if let Some(profile_id) = session.provider_profile_id.as_deref() {
                let loaded = {
                    let state = self.state.lock().expect("rtc product state lock");
                    state.provider_profiles.contains_key(profile_id)
                };
                if !loaded {
                    self.get_or_load_provider_profile(tenant_id, Some(organization_id), profile_id)
                        .await
                        .map_err(backend_error_from_product)?;
                }
            }
        }
        let state = self.state.lock().expect("rtc product state lock");
        let mut provider_profile_id = request.provider_profile_id;
        let mut room_id = request.room_id;
        let mut rtc_session_id = request.media_session_id;
        let mut provider_session_id = request.provider_session_id;

        if let Some(provider_profile_id) = provider_profile_id.as_deref() {
            let profile =
                scoped_provider_profile(&state, tenant_id, organization_id, provider_profile_id)
                    .map_err(backend_error_from_product)?;
            ensure_selectable_provider_profile(
                profile,
                tenant_id,
                organization_id,
                Some(request.provider.as_str()),
                Some(self.provider_profile_signing_ready(profile)),
            )
            .map_err(backend_error_from_product)?;
            if !provider_profile_scope_is_active(&state, profile) {
                return Err(RtcBackendApiError::Unavailable(format!(
                    "RTC provider profile {} is linked to an inactive provider application or account",
                    profile.id
                )));
            }
        }

        if let Some(media_session_id) = rtc_session_id.as_deref() {
            let session = state
                .sessions
                .get(media_session_id)
                .filter(|session| {
                    session.tenant_id == tenant_id && session.organization_id == organization_id
                })
                .ok_or_else(|| {
                    RtcBackendApiError::NotFound(format!(
                        "RTC media session not found: {media_session_id}"
                    ))
                })?;
            let profile = ensure_session_provider_binding(
                &state,
                session,
                request.provider.as_str(),
                provider_profile_id.as_deref(),
            )
            .map_err(backend_error_from_product)?;
            ensure_selectable_provider_profile(
                profile,
                tenant_id,
                organization_id,
                Some(request.provider.as_str()),
                Some(self.provider_profile_signing_ready(profile)),
            )
            .map_err(backend_error_from_product)?;
            if !provider_profile_scope_is_active(&state, profile) {
                return Err(RtcBackendApiError::Unavailable(format!(
                    "RTC provider profile {} is linked to an inactive provider application or account",
                    profile.id
                )));
            }

            if let Some(request_room_id) = room_id.as_deref()
                && request_room_id != session.room_id
            {
                return Err(RtcBackendApiError::BadRequest(format!(
                    "RTC provider query room {request_room_id} does not match media session room {}",
                    session.room_id
                )));
            }
            if let Some(request_provider_session_id) = provider_session_id.as_deref()
                && !provider_session_id_matches_session(
                    session,
                    request_provider_session_id,
                    request.provider.as_str(),
                )
            {
                return Err(RtcBackendApiError::BadRequest(format!(
                    "RTC provider query session {} does not match media session {}",
                    request_provider_session_id, session.id
                )));
            }

            provider_profile_id = session.provider_profile_id.clone();
            room_id = Some(session.room_id.clone());
            if provider_session_id.is_none() {
                provider_session_id = session.provider_session_id.clone();
            }
        } else if let Some(request_provider_session_id) = provider_session_id.as_deref()
            && let Some(session) = resolve_session_by_provider_session_id(
                &state,
                request_provider_session_id,
                request.provider.as_str(),
            )
        {
            let profile = ensure_session_provider_binding(
                &state,
                session,
                request.provider.as_str(),
                provider_profile_id.as_deref(),
            )
            .map_err(backend_error_from_product)?;
            ensure_selectable_provider_profile(
                profile,
                tenant_id,
                organization_id,
                Some(request.provider.as_str()),
                Some(self.provider_profile_signing_ready(profile)),
            )
            .map_err(backend_error_from_product)?;
            if !provider_profile_scope_is_active(&state, profile) {
                return Err(RtcBackendApiError::Unavailable(format!(
                    "RTC provider profile {} is linked to an inactive provider application or account",
                    profile.id
                )));
            }

            if session.tenant_id != tenant_id || session.organization_id != organization_id {
                return Err(RtcBackendApiError::NotFound(format!(
                    "RTC media session not found for provider session: {request_provider_session_id}"
                )));
            }
            if let Some(request_room_id) = room_id.as_deref()
                && request_room_id != session.room_id
            {
                return Err(RtcBackendApiError::BadRequest(format!(
                    "RTC provider query room {request_room_id} does not match media session room {}",
                    session.room_id
                )));
            }

            provider_profile_id = session.provider_profile_id.clone();
            room_id = Some(session.room_id.clone());
            rtc_session_id = Some(session.id.clone());
            if provider_session_id.is_none() {
                provider_session_id = session.provider_session_id.clone();
            }
        } else {
            if let Some(room_id) = room_id.as_deref() {
                state
                    .rooms
                    .get(room_id)
                    .filter(|room| {
                        room.tenant_id == tenant_id && room.organization_id == organization_id
                    })
                    .ok_or_else(|| {
                        RtcBackendApiError::NotFound(format!("RTC room not found: {room_id}"))
                    })?;
            }

            if matches!(request.query_kind, RtcProviderQueryKind::RecordingArtifacts) {
                return Err(RtcBackendApiError::BadRequest(
                    "RTC recording artifact queries require a local media session binding"
                        .to_string(),
                ));
            }

            if provider_profile_id.is_none() {
                let selected_profile = select_scoped_provider_profile(
                    &state,
                    tenant_id,
                    organization_id,
                    Some(request.provider.as_str()),
                    self.registry.default_provider_key(),
                    |profile| self.provider_profile_signing_ready(profile),
                )
                .map_err(backend_error_from_product)?;
                provider_profile_id = Some(selected_profile.id.clone());
            }
        }

        if let Some(profile_id) = provider_profile_id.as_deref() {
            let profile = scoped_provider_profile(&state, tenant_id, organization_id, profile_id)
                .map_err(backend_error_from_product)?;
            let recording_query = matches!(
                &request.query_kind,
                RtcProviderQueryKind::RecordingArtifacts
            );
            let (enabled, capability) = if recording_query {
                (profile.capabilities.recording, "recording")
            } else {
                (profile.capabilities.active_query, "active provider query")
            };
            if !enabled {
                return Err(RtcBackendApiError::Unavailable(format!(
                    "RTC provider profile {} has {capability} capability disabled",
                    profile.id
                )));
            }
        }

        Ok(RtcProviderQueryRequest {
            provider: request.provider,
            provider_profile_id,
            query_kind: request.query_kind,
            room_id,
            rtc_session_id,
            provider_session_id,
            cursor: request.cursor,
        })
    }

    fn validate_provider_query_result(
        &self,
        tenant_id: &str,
        organization_id: &str,
        result: &RtcProviderQueryResult,
    ) -> Result<(), RtcProductError> {
        let state = self.state.lock().expect("rtc product state lock");
        validate_provider_query_result_binding(&state, tenant_id, organization_id, result)
    }

    fn build_webhook_event_record(
        &self,
        mut event: RtcProviderWebhookEvent,
    ) -> Result<RtcProviderWebhookEventRecord, RtcBackendApiError> {
        let raw_payload = serde_json::from_str(event.raw_payload.as_str())
            .map_err(|error| RtcBackendApiError::BadRequest(error.to_string()))?;
        let normalized_event = serde_json::from_str(event.normalized_event_json.as_str())
            .map_err(|error| RtcBackendApiError::BadRequest(error.to_string()))?;
        let state = self.state.lock().expect("rtc product state lock");
        let media_session_id = resolve_webhook_media_session_id(&state, &event);
        let provider_profile_id =
            validate_provider_webhook_event_binding(&state, &event, media_session_id.as_deref())
                .map_err(backend_error_from_product)?;
        if event.provider_profile_id.is_none() {
            event.provider_profile_id = provider_profile_id;
        }
        let scope = resolve_webhook_event_scope(&state, &event, media_session_id.as_deref())
            .map_err(backend_error_from_product)?;
        let id = format!("webhook-event-{}", uuid::Uuid::new_v4());
        Ok(RtcProviderWebhookEventRecord {
            id,
            tenant_id: scope.tenant_id,
            organization_id: scope.organization_id,
            provider: event.provider,
            provider_profile_id: event.provider_profile_id,
            external_event_id: event.external_event_id,
            event_type: event.event_type,
            event_kind: event.event_kind,
            room_id: event.room_id,
            media_session_id: media_session_id.clone(),
            participant_id: event.participant_id,
            recording_id: event.recording_id,
            payload_hash: event.payload_hash,
            raw_payload,
            normalized_event,
            signature_header: event.signature_header,
            received_at: event.received_at,
            processed_at: None,
            status: "received".to_string(),
        })
    }

    fn existing_webhook_event_by_dedupe_key(
        &self,
        dedupe_key: &str,
    ) -> Option<RtcProviderWebhookEventRecord> {
        let state = self.state.lock().expect("rtc product state lock");
        state
            .webhook_events
            .values()
            .find(|record| webhook_record_dedupe_key(record) == dedupe_key)
            .cloned()
    }

    fn stored_webhook_event_by_id(&self, event_id: &str) -> Option<RtcProviderWebhookEventRecord> {
        self.state
            .lock()
            .expect("rtc product state lock")
            .webhook_events
            .get(event_id)
            .cloned()
    }

    async fn handle_existing_webhook_event(
        &self,
        existing: RtcProviderWebhookEventRecord,
    ) -> Result<RtcProviderWebhookEventRecord, RtcBackendApiError> {
        if existing.status == "processed" {
            return Ok(existing);
        }
        if existing.status == "received" {
            let dedupe_key = webhook_record_dedupe_key(&existing);
            {
                let mut state = self.state.lock().expect("rtc product state lock");
                state.webhook_dedupe_keys.insert(dedupe_key);
                state
                    .webhook_events
                    .insert(existing.id.clone(), existing.clone());
            }
            self.process_provider_webhook_record(&existing)
                .await
                .map_err(backend_error_from_product)?;
            return Ok(self
                .stored_webhook_event_by_id(existing.id.as_str())
                .unwrap_or(existing));
        }
        Err(RtcBackendApiError::Conflict(
            "RTC provider webhook event is not retryable".to_string(),
        ))
    }

    async fn process_provider_webhook_record(
        &self,
        record: &RtcProviderWebhookEventRecord,
    ) -> Result<(), RtcProductError> {
        match record.event_kind {
            RtcProviderEventKind::RoomEnded => self.process_room_ended_webhook(record).await,
            RtcProviderEventKind::ParticipantJoined => {
                self.process_participant_joined_webhook(record).await
            }
            RtcProviderEventKind::ParticipantLeft => {
                self.process_participant_left_webhook(record).await
            }
            RtcProviderEventKind::QualitySample => {
                self.process_quality_sample_webhook(record).await
            }
            RtcProviderEventKind::RecordingCompleted | RtcProviderEventKind::RecordingStarted => {
                self.process_recording_webhook(record).await
            }
            _ => self.mark_webhook_processed(record).await,
        }
    }

    async fn process_room_ended_webhook(
        &self,
        record: &RtcProviderWebhookEventRecord,
    ) -> Result<(), RtcProductError> {
        let media_session_id = record.media_session_id.as_deref().ok_or_else(|| {
            RtcProductError::BadRequest(
                "RTC room ended webhook requires media session id".to_string(),
            )
        })?;
        self.get_or_load_session(
            record.tenant_id.as_str(),
            Some(record.organization_id.as_str()),
            media_session_id,
        )
        .await?;
        let (owner_user_id, room_id, provider_session_id, already_ended, needs_completion) = {
            let state = self.state.lock().expect("rtc product state lock");
            let session = state.sessions.get(media_session_id).ok_or_else(|| {
                RtcProductError::NotFound(format!(
                    "RTC media session not found: {media_session_id}"
                ))
            })?;
            if session.tenant_id != record.tenant_id
                || session.organization_id != record.organization_id
            {
                return Err(RtcProductError::Forbidden(
                    "RTC room ended webhook scope does not match media session".to_string(),
                ));
            }

            let already_ended = session.status == RtcMediaSessionStatus::Ended;
            let needs_completion =
                already_ended && !state.completion_records.contains_key(media_session_id);
            (
                session.owner_user_id.clone(),
                session.room_id.clone(),
                session.provider_session_id.clone(),
                already_ended,
                needs_completion,
            )
        };

        if already_ended {
            let processed_record = self.mark_webhook_record_processed(record)?;
            if needs_completion {
                let completion =
                    self.build_completion_record(media_session_id, record.received_at.clone())?;
                let stored_session = {
                    let mut state = self.state.lock().expect("rtc product state lock");
                    state
                        .completion_records
                        .insert(media_session_id.to_string(), completion.clone());
                    state.sessions.get(media_session_id).cloned()
                };
                self.persist_changes(RtcPersistenceChangeSet {
                    media_sessions: stored_session.into_iter().collect(),
                    completion_records: vec![completion],
                    webhook_events: vec![processed_record],
                    ..RtcPersistenceChangeSet::default()
                })
                .await?;
            } else {
                self.persist_changes(RtcPersistenceChangeSet {
                    webhook_events: vec![processed_record],
                    ..RtcPersistenceChangeSet::default()
                })
                .await?;
            }
            self.active_session_tracker
                .close(record.tenant_id.as_str(), media_session_id);
            return Ok(());
        }

        if let Err(error) = self
            .export_recording_artifacts_from_provider(
                &record.tenant_id,
                Some(record.organization_id.as_str()),
                owner_user_id.as_str(),
                &RtcProviderQueryResult {
                    provider: record.provider.clone(),
                    provider_profile_id: record.provider_profile_id.clone(),
                    query_kind: RtcProviderQueryKind::RecordingArtifacts,
                    room_id: record.room_id.clone().or(Some(room_id)),
                    rtc_session_id: Some(media_session_id.to_string()),
                    provider_session_id,
                    status: "webhook_room_ended".to_string(),
                    raw_provider_action: "ProviderWebhookRoomEndedExportArtifacts".to_string(),
                    result_snapshot_json: serde_json::json!({
                        "sourceWebhookEventId": record.id,
                        "recordingId": record.recording_id,
                    })
                    .to_string(),
                    next_cursor: None,
                    queried_at: record.received_at.clone(),
                },
                Some(record.id.clone()),
                None,
            )
            .await
        {
            if !recording_export_skipped_importer_unconfigured(&error) {
                return Err(error);
            }
        }

        {
            let mut state = self.state.lock().expect("rtc product state lock");
            let session = state.sessions.get_mut(media_session_id).ok_or_else(|| {
                RtcProductError::NotFound(format!(
                    "RTC media session not found: {media_session_id}"
                ))
            })?;
            if session.tenant_id != record.tenant_id
                || session.organization_id != record.organization_id
            {
                return Err(RtcProductError::Forbidden(
                    "RTC room ended webhook scope does not match media session".to_string(),
                ));
            }
            session.status = RtcMediaSessionStatus::Ended;
            session.ended_at = Some(record.received_at.clone());
            session.completion_recorded_at = Some(record.received_at.clone());
            session.end_source = Some(RtcMediaSessionEndSource::ProviderWebhook);
            if session.end_reason.is_none() {
                session.end_reason = Some(record.event_type.clone());
            }
            session.last_provider_webhook_event_id = Some(record.id.clone());
        }

        let completion =
            self.build_completion_record(media_session_id, record.received_at.clone())?;
        let processed_record = self.mark_webhook_record_processed(record)?;
        let changes = {
            let mut state = self.state.lock().expect("rtc product state lock");
            state
                .completion_records
                .insert(media_session_id.to_string(), completion.clone());
            let stored_session = state.sessions.get(media_session_id).cloned();
            RtcPersistenceChangeSet {
                media_sessions: stored_session.into_iter().collect(),
                media_participants: state
                    .participants
                    .values()
                    .filter(|participant| participant.session_id == media_session_id)
                    .cloned()
                    .collect(),
                media_artifacts: state
                    .artifacts
                    .values()
                    .filter(|artifact| artifact.rtc_session_id == media_session_id)
                    .cloned()
                    .collect(),
                completion_records: vec![completion],
                webhook_events: vec![processed_record],
                ..RtcPersistenceChangeSet::default()
            }
        };
        self.persist_changes(changes).await?;
        self.active_session_tracker
            .close(record.tenant_id.as_str(), media_session_id);
        Ok(())
    }

    async fn process_participant_joined_webhook(
        &self,
        record: &RtcProviderWebhookEventRecord,
    ) -> Result<(), RtcProductError> {
        let media_session_id = record.media_session_id.as_deref().ok_or_else(|| {
            RtcProductError::BadRequest(
                "RTC participant joined webhook requires media session id".to_string(),
            )
        })?;
        let participant_id = record.participant_id.as_deref().ok_or_else(|| {
            RtcProductError::BadRequest(
                "RTC participant joined webhook requires participant id".to_string(),
            )
        })?;
        self.get_or_load_session(
            record.tenant_id.as_str(),
            Some(record.organization_id.as_str()),
            media_session_id,
        )
        .await?;
        let provider_participant_ref = format!("{}:{participant_id}", record.provider.as_str());
        let (participant, session_snapshot) = {
            let mut state = self.state.lock().expect("rtc product state lock");
            {
                let session = state.sessions.get(media_session_id).ok_or_else(|| {
                    RtcProductError::NotFound(format!(
                        "RTC media session not found: {media_session_id}"
                    ))
                })?;
                if session.tenant_id != record.tenant_id
                    || session.organization_id != record.organization_id
                {
                    return Err(RtcProductError::Forbidden(
                        "RTC participant joined webhook scope does not match media session"
                            .to_string(),
                    ));
                }
            }

            let resolved_participant_id = state
                .participants
                .values()
                .find(|participant| {
                    participant.session_id == media_session_id
                        && (participant.id == participant_id
                            || participant.provider_participant_id.as_deref().is_some_and(
                                |value| {
                                    value == participant_id
                                        || value == provider_participant_ref.as_str()
                                },
                            ))
                })
                .map(|participant| participant.id.clone())
                .unwrap_or_else(|| participant_id.to_string());
            let participant = if let Some(stored) = state.participants.get_mut(
                participant_state_key(media_session_id, resolved_participant_id.as_str()).as_str(),
            ) {
                if stored.state != RtcParticipantState::Joined {
                    stored.state = RtcParticipantState::Joined;
                    stored.joined_at = Some(record.received_at.clone());
                    stored.left_at = None;
                    stored.leave_reason = None;
                }
                stored.last_seen_at = Some(record.received_at.clone());
                if stored.provider_participant_id.is_none() {
                    stored.provider_participant_id = Some(provider_participant_ref.clone());
                }
                stored.clone()
            } else {
                let participant = RtcMediaParticipant {
                    id: resolved_participant_id.clone(),
                    session_id: media_session_id.to_string(),
                    user_id: participant_id.to_string(),
                    display_name: "RTC participant".to_string(),
                    role: RtcParticipantRole::Guest,
                    state: RtcParticipantState::Joined,
                    audio_muted: false,
                    video_muted: false,
                    screen_share_active: false,
                    provider_participant_id: Some(provider_participant_ref),
                    joined_at: Some(record.received_at.clone()),
                    left_at: None,
                    duration_ms: None,
                    leave_reason: None,
                    last_seen_at: Some(record.received_at.clone()),
                };
                let participant_user_id = participant.user_id.clone();
                state.participants.retain(|_, existing| {
                    !(existing.session_id == media_session_id
                        && existing.user_id == participant_user_id)
                });
                state.participants.insert(
                    participant_state_key(media_session_id, participant.id.as_str()),
                    participant.clone(),
                );
                participant
            };
            let joined_count = state
                .participants
                .values()
                .filter(|value| {
                    value.session_id == media_session_id
                        && value.state == RtcParticipantState::Joined
                })
                .count() as u32;
            let session_snapshot = if let Some(session) = state.sessions.get_mut(media_session_id) {
                session.last_provider_webhook_event_id = Some(record.id.clone());
                session.participant_count = joined_count;
                session.max_concurrent_participants =
                    session.max_concurrent_participants.max(joined_count);
                session.clone()
            } else {
                return Err(RtcProductError::NotFound(format!(
                    "RTC media session not found: {media_session_id}"
                )));
            };
            (participant, session_snapshot)
        };
        self.persist_changes(RtcPersistenceChangeSet {
            media_sessions: vec![session_snapshot],
            media_participants: vec![participant],
            webhook_events: vec![self.mark_webhook_record_processed(record)?],
            ..RtcPersistenceChangeSet::default()
        })
        .await?;
        Ok(())
    }

    async fn process_participant_left_webhook(
        &self,
        record: &RtcProviderWebhookEventRecord,
    ) -> Result<(), RtcProductError> {
        let media_session_id = record.media_session_id.as_deref().ok_or_else(|| {
            RtcProductError::BadRequest(
                "RTC participant left webhook requires media session id".to_string(),
            )
        })?;
        let participant_id = record.participant_id.as_deref().ok_or_else(|| {
            RtcProductError::BadRequest(
                "RTC participant left webhook requires participant id".to_string(),
            )
        })?;
        self.get_or_load_session(
            record.tenant_id.as_str(),
            Some(record.organization_id.as_str()),
            media_session_id,
        )
        .await?;
        let provider_participant_ref = format!("{}:{participant_id}", record.provider.as_str());
        let (participant, session_snapshot) = {
            let mut state = self.state.lock().expect("rtc product state lock");
            {
                let session = state.sessions.get(media_session_id).ok_or_else(|| {
                    RtcProductError::NotFound(format!(
                        "RTC media session not found: {media_session_id}"
                    ))
                })?;
                if session.tenant_id != record.tenant_id
                    || session.organization_id != record.organization_id
                {
                    return Err(RtcProductError::Forbidden(
                        "RTC participant left webhook scope does not match media session"
                            .to_string(),
                    ));
                }
            }

            let resolved_participant_id = state
                .participants
                .values()
                .find(|participant| {
                    participant.session_id == media_session_id
                        && (participant.id == participant_id
                            || participant.provider_participant_id.as_deref().is_some_and(
                                |value| {
                                    value == participant_id
                                        || value == provider_participant_ref.as_str()
                                },
                            ))
                })
                .map(|participant| participant.id.clone())
                .unwrap_or_else(|| participant_id.to_string());
            let participant = if let Some(stored) = state.participants.get_mut(
                participant_state_key(media_session_id, resolved_participant_id.as_str()).as_str(),
            ) {
                if stored.state != RtcParticipantState::Left {
                    stored.state = RtcParticipantState::Left;
                    stored.left_at = Some(record.received_at.clone());
                    stored.leave_reason = Some(record.event_type.clone());
                    if let Some(joined_at) = stored.joined_at.as_deref() {
                        stored.duration_ms = rfc3339_age_ms(joined_at);
                    }
                }
                stored.last_seen_at = Some(record.received_at.clone());
                stored.clone()
            } else {
                let participant = RtcMediaParticipant {
                    id: resolved_participant_id.clone(),
                    session_id: media_session_id.to_string(),
                    user_id: participant_id.to_string(),
                    display_name: "RTC participant".to_string(),
                    role: RtcParticipantRole::Guest,
                    state: RtcParticipantState::Left,
                    audio_muted: false,
                    video_muted: false,
                    screen_share_active: false,
                    provider_participant_id: Some(provider_participant_ref),
                    joined_at: None,
                    left_at: Some(record.received_at.clone()),
                    duration_ms: None,
                    leave_reason: Some(record.event_type.clone()),
                    last_seen_at: Some(record.received_at.clone()),
                };
                let participant_user_id = participant.user_id.clone();
                state.participants.retain(|_, existing| {
                    !(existing.session_id == media_session_id
                        && existing.user_id == participant_user_id)
                });
                state.participants.insert(
                    participant_state_key(media_session_id, participant.id.as_str()),
                    participant.clone(),
                );
                participant
            };
            let joined_count = state
                .participants
                .values()
                .filter(|value| {
                    value.session_id == media_session_id
                        && value.state == RtcParticipantState::Joined
                })
                .count() as u32;
            let session_snapshot = if let Some(session) = state.sessions.get_mut(media_session_id) {
                session.last_provider_webhook_event_id = Some(record.id.clone());
                session.participant_count = joined_count;
                session.clone()
            } else {
                return Err(RtcProductError::NotFound(format!(
                    "RTC media session not found: {media_session_id}"
                )));
            };
            (participant, session_snapshot)
        };
        self.persist_changes(RtcPersistenceChangeSet {
            media_sessions: vec![session_snapshot],
            media_participants: vec![participant],
            webhook_events: vec![self.mark_webhook_record_processed(record)?],
            ..RtcPersistenceChangeSet::default()
        })
        .await?;
        Ok(())
    }

    async fn process_quality_sample_webhook(
        &self,
        record: &RtcProviderWebhookEventRecord,
    ) -> Result<(), RtcProductError> {
        let media_session_id = record.media_session_id.as_deref().ok_or_else(|| {
            RtcProductError::BadRequest(
                "RTC quality sample webhook requires media session id".to_string(),
            )
        })?;
        self.get_or_load_session(
            record.tenant_id.as_str(),
            Some(record.organization_id.as_str()),
            media_session_id,
        )
        .await?;
        let sample = quality_sample_from_webhook_record(record, media_session_id);
        let (session_snapshot, sample_to_persist) = {
            let mut state = self.state.lock().expect("rtc product state lock");
            {
                let session = state.sessions.get(media_session_id).ok_or_else(|| {
                    RtcProductError::NotFound(format!(
                        "RTC media session not found: {media_session_id}"
                    ))
                })?;
                if session.tenant_id != record.tenant_id
                    || session.organization_id != record.organization_id
                {
                    return Err(RtcProductError::Forbidden(
                        "RTC quality sample webhook scope does not match media session".to_string(),
                    ));
                }
            }
            state
                .quality_samples
                .insert(sample.id.clone(), sample.clone());
            let sample_to_persist = Some(sample.clone());
            let session_snapshot = if let Some(session) = state.sessions.get_mut(media_session_id) {
                session.last_provider_webhook_event_id = Some(record.id.clone());
                session.clone()
            } else {
                return Err(RtcProductError::NotFound(format!(
                    "RTC media session not found: {media_session_id}"
                )));
            };
            (session_snapshot, sample_to_persist)
        };
        self.persist_changes(RtcPersistenceChangeSet {
            media_sessions: vec![session_snapshot],
            quality_samples: sample_to_persist.into_iter().collect(),
            webhook_events: vec![self.mark_webhook_record_processed(record)?],
            ..RtcPersistenceChangeSet::default()
        })
        .await?;
        Ok(())
    }

    async fn process_recording_webhook(
        &self,
        record: &RtcProviderWebhookEventRecord,
    ) -> Result<(), RtcProductError> {
        let media_session_id = record.media_session_id.as_deref().ok_or_else(|| {
            RtcProductError::BadRequest(
                "RTC recording webhook requires media session id".to_string(),
            )
        })?;
        self.get_or_load_session(
            record.tenant_id.as_str(),
            Some(record.organization_id.as_str()),
            media_session_id,
        )
        .await?;
        if record.event_kind == RtcProviderEventKind::RecordingCompleted {
            let (owner_user_id, room_id, provider_session_id) = {
                let state = self.state.lock().expect("rtc product state lock");
                let session = state.sessions.get(media_session_id).ok_or_else(|| {
                    RtcProductError::NotFound(format!(
                        "RTC media session not found: {media_session_id}"
                    ))
                })?;
                if session.tenant_id != record.tenant_id
                    || session.organization_id != record.organization_id
                {
                    return Err(RtcProductError::Forbidden(
                        "RTC recording webhook scope does not match media session".to_string(),
                    ));
                }
                (
                    session.owner_user_id.clone(),
                    session.room_id.clone(),
                    session.provider_session_id.clone(),
                )
            };
            if let Err(error) = self
                .export_recording_artifacts_from_provider(
                    &record.tenant_id,
                    Some(record.organization_id.as_str()),
                    owner_user_id.as_str(),
                    &RtcProviderQueryResult {
                        provider: record.provider.clone(),
                        provider_profile_id: record.provider_profile_id.clone(),
                        query_kind: RtcProviderQueryKind::RecordingArtifacts,
                        room_id: record.room_id.clone().or(Some(room_id)),
                        rtc_session_id: Some(media_session_id.to_string()),
                        provider_session_id,
                        status: "webhook_recording_completed".to_string(),
                        raw_provider_action: "ProviderWebhookRecordingCompletedExportArtifacts"
                            .to_string(),
                        result_snapshot_json: serde_json::json!({
                            "sourceWebhookEventId": record.id,
                            "recordingId": record.recording_id,
                        })
                        .to_string(),
                        next_cursor: None,
                        queried_at: record.received_at.clone(),
                    },
                    Some(record.id.clone()),
                    None,
                )
                .await
            {
                if !recording_export_skipped_importer_unconfigured(&error) {
                    return Err(error);
                }
            }
            let changes = {
                let mut state = self.state.lock().expect("rtc product state lock");
                if let Some(session) = state.sessions.get_mut(media_session_id) {
                    session.last_provider_webhook_event_id = Some(record.id.clone());
                }
                let stored_session = state.sessions.get(media_session_id).cloned();
                RtcPersistenceChangeSet {
                    media_sessions: stored_session.into_iter().collect(),
                    media_artifacts: state
                        .artifacts
                        .values()
                        .filter(|artifact| artifact.rtc_session_id == media_session_id)
                        .cloned()
                        .collect(),
                    webhook_events: vec![self.mark_webhook_record_processed(record)?],
                    ..RtcPersistenceChangeSet::default()
                }
            };
            self.persist_changes(changes).await?;
            return Ok(());
        }
        self.mark_webhook_processed(record).await
    }

    async fn mark_webhook_processed(
        &self,
        record: &RtcProviderWebhookEventRecord,
    ) -> Result<(), RtcProductError> {
        let processed = self.mark_webhook_record_processed(record)?;
        self.persist_changes(RtcPersistenceChangeSet {
            webhook_events: vec![processed],
            ..RtcPersistenceChangeSet::default()
        })
        .await?;
        Ok(())
    }

    fn mark_webhook_record_processed(
        &self,
        record: &RtcProviderWebhookEventRecord,
    ) -> Result<RtcProviderWebhookEventRecord, RtcProductError> {
        let mut state = self.state.lock().expect("rtc product state lock");
        let processed_record =
            if let Some(stored_record) = state.webhook_events.get_mut(record.id.as_str()) {
                stored_record.status = "processed".to_string();
                stored_record.processed_at = Some(record.received_at.clone());
                stored_record.clone()
            } else {
                let mut processed = record.clone();
                processed.status = "processed".to_string();
                processed.processed_at = Some(record.received_at.clone());
                processed
            };
        Ok(processed_record)
    }

    fn record_provider_query_result(
        &self,
        tenant_id: &str,
        organization_id: Option<&str>,
        result: &RtcProviderQueryResult,
    ) -> Result<RtcProviderQueryJobRecord, RtcBackendApiError> {
        let mut state = self.state.lock().expect("rtc product state lock");
        let target_kind = provider_query_target_kind(&result.query_kind).to_string();
        let target_id = provider_query_target_id(result);
        let id = format!(
            "provider-query-{}-{}-{}",
            result.provider,
            query_kind_to_str(&result.query_kind),
            target_id
        );
        let snapshot_id = state.next_provider_query_snapshot_id();
        let result_snapshot: serde_json::Value = serde_json::from_str(&result.result_snapshot_json)
            .map_err(|error| RtcBackendApiError::BadRequest(error.to_string()))?;
        let job = RtcProviderQueryJobRecord {
            id: id.clone(),
            tenant_id: tenant_id.to_string(),
            organization_id: organization_id.unwrap_or("0").to_string(),
            provider: result.provider.clone(),
            provider_profile_id: result.provider_profile_id.clone(),
            query_kind: result.query_kind.clone(),
            target_kind: target_kind.clone(),
            target_id: target_id.clone(),
            room_id: result.room_id.clone(),
            media_session_id: result.rtc_session_id.clone(),
            provider_session_id: result.provider_session_id.clone(),
            provider_request_id: Some(result.raw_provider_action.clone()),
            status: "completed".to_string(),
            requested_at: result.queried_at.clone(),
            completed_at: Some(result.queried_at.clone()),
            result_snapshot: serde_json::json!({
                "status": result.status,
                "providerAction": result.raw_provider_action,
                "providerSnapshot": result_snapshot,
            }),
        };
        let snapshot = RtcProviderQuerySnapshotRecord {
            id: snapshot_id.clone(),
            tenant_id: tenant_id.to_string(),
            organization_id: organization_id.unwrap_or("0").to_string(),
            provider_query_job_id: id.clone(),
            provider: result.provider.clone(),
            query_kind: result.query_kind.clone(),
            target_kind,
            target_id,
            provider_session_id: result.provider_session_id.clone(),
            snapshot_kind: "provider_query_result".to_string(),
            snapshot_payload: job.result_snapshot.clone(),
            captured_at: result.queried_at.clone(),
        };
        if let Some(media_session_id) = &result.rtc_session_id
            && let Some(session) = state.sessions.get_mut(media_session_id.as_str())
        {
            session.last_provider_query_job_id = Some(id.clone());
        }
        state.query_jobs.insert(id, job.clone());
        state.query_snapshots.insert(snapshot_id, snapshot);
        Ok(job)
    }

    async fn export_recording_artifacts_from_provider(
        &self,
        tenant_id: &str,
        organization_id: Option<&str>,
        owner_user_id: &str,
        result: &RtcProviderQueryResult,
        provider_webhook_event_id: Option<String>,
        provider_query_job_id: Option<String>,
    ) -> Result<(), RtcProductError> {
        let rtc_session_id = result.rtc_session_id.as_deref().ok_or_else(|| {
            RtcProductError::BadRequest(
                "recording artifact query requires media session id".to_string(),
            )
        })?;
        let organization_id = organization_id.unwrap_or("0");
        self.validate_provider_query_result(tenant_id, organization_id, result)?;
        let provider = self.registry.provider(result.provider.as_str())?;
        let artifacts = provider
            .export_recording_artifacts_for_query(RtcRecordingArtifactExportRequest {
                tenant_id: tenant_id.to_string(),
                organization_id: Some(organization_id.to_string()),
                owner_user_id: Some(owner_user_id.to_string()),
                rtc_session_id: rtc_session_id.to_string(),
                provider_profile_id: result.provider_profile_id.clone(),
                provider_session_id: result.provider_session_id.clone(),
                recording_id: extract_recording_id(result.result_snapshot_json.as_str()),
                provider_snapshot_json: Some(result.result_snapshot_json.clone()),
            })
            .await?;
        let mut state = self.state.lock().expect("rtc product state lock");
        if let Some(session) = state.sessions.get(rtc_session_id)
            && session.organization_id != organization_id
        {
            return Err(RtcProductError::Forbidden(
                "RTC artifact organization mismatch".to_string(),
            ));
        }
        for recording in artifacts {
            let drive_uri = recording.drive.drive_uri.clone();
            if let Some(existing) = state.artifacts.values_mut().find(|artifact| {
                artifact.rtc_session_id == rtc_session_id && artifact.drive.drive_uri == drive_uri
            }) {
                if existing.source_provider_webhook_event_id.is_none() {
                    existing.source_provider_webhook_event_id = provider_webhook_event_id.clone();
                }
                if existing.source_provider_query_job_id.is_none() {
                    existing.source_provider_query_job_id = provider_query_job_id.clone();
                }
                if existing.provider_profile_id.is_none() {
                    existing.provider_profile_id = result.provider_profile_id.clone();
                }
                if existing.provider_artifact_id.is_none() {
                    existing.provider_artifact_id = result.provider_session_id.clone();
                }
                continue;
            }
            let id = state.next_media_artifact_id();
            let mut artifact = recording.into_media_artifact(RtcMediaArtifactDescriptor {
                id: id.clone(),
                owner_user_id: owner_user_id.to_string(),
                artifact_kind: RtcRecordingArtifactKind::Recording,
                artifact_status: RtcRecordingArtifactStatus::Ready,
                media_role: "rtc_recording".to_string(),
                started_at: result.queried_at.clone(),
                ended_at: result.queried_at.clone(),
            });
            artifact.provider_profile_id = result.provider_profile_id.clone();
            artifact.provider_artifact_id = result.provider_session_id.clone();
            artifact.source_provider_webhook_event_id = provider_webhook_event_id.clone();
            artifact.source_provider_query_job_id = provider_query_job_id.clone();
            artifact.rtc_session_id = rtc_session_id.to_string();
            artifact.tenant_id = tenant_id.to_string();
            state.artifacts.insert(id, artifact);
        }
        Ok(())
    }

    fn build_completion_record(
        &self,
        media_session_id: &str,
        recorded_at: String,
    ) -> Result<RtcMediaSessionCompletionRecord, RtcProductError> {
        let state = self.state.lock().expect("rtc product state lock");
        let mut session = state
            .sessions
            .get(media_session_id)
            .cloned()
            .ok_or_else(|| {
                RtcProductError::NotFound(format!(
                    "RTC media session not found: {media_session_id}"
                ))
            })?;
        session.participants = state
            .participants
            .values()
            .filter(|participant| participant.session_id == media_session_id)
            .cloned()
            .collect();
        let artifacts = state
            .artifacts
            .values()
            .filter(|artifact| artifact.rtc_session_id == media_session_id)
            .cloned()
            .collect();
        let quality_samples = state
            .quality_samples
            .values()
            .filter(|sample| sample.session_id == media_session_id)
            .cloned()
            .collect();
        let tracks = state
            .tracks
            .values()
            .filter(|track| track.session_id == media_session_id)
            .cloned()
            .collect();
        Ok(RtcMediaSessionCompletionRecord::from_input(
            RtcMediaSessionCompletionInput {
                session,
                tracks,
                artifacts,
                quality_samples,
                source_webhook_event_id: None,
                source_provider_query_job_id: None,
                recorded_at,
            },
        ))
    }

    async fn retrieve_provider_route_impl(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        provider_route_id: String,
    ) -> Result<RtcProviderRoute, RtcBackendApiError> {
        self.get_or_load_provider_route(
            tenant_id.as_str(),
            organization_id.as_deref(),
            provider_route_id.as_str(),
        )
        .await
        .map_err(backend_error_from_product)
    }

    fn validated_provider_route_command(
        request: &RtcProviderRouteCommand,
        default_status: RtcProviderRouteStatus,
    ) -> Result<(String, Option<String>, RtcProviderRouteStatus), RtcBackendApiError> {
        let route_type = request.route_type.trim().to_string();
        if route_type.is_empty() {
            return Err(RtcBackendApiError::BadRequest(
                "RTC provider route type is required".to_string(),
            ));
        }
        if route_type != RTC_PROVIDER_ROUTE_TYPE_REGION {
            return Err(RtcBackendApiError::BadRequest(format!(
                "Unsupported RTC provider route type: {route_type}"
            )));
        }
        let region = normalized_optional_string(request.region.as_deref());
        if region.is_none() {
            return Err(RtcBackendApiError::BadRequest(
                "RTC provider region route requires region".to_string(),
            ));
        }
        Ok((
            route_type,
            region,
            request.status.clone().unwrap_or(default_status),
        ))
    }

    async fn update_provider_route_impl(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        _actor_id: String,
        provider_route_id: String,
        request: RtcProviderRouteCommand,
    ) -> Result<RtcProviderRoute, RtcBackendApiError> {
        let scope_organization_id = organization_id.clone().unwrap_or_else(|| "0".to_string());
        self.ensure_scope_hydrated(&tenant_id, &scope_organization_id)
            .await
            .map_err(backend_error_from_product)?;
        let route = {
            let mut state = self.state.lock().expect("rtc product state lock");
            let organization_id = organization_id.unwrap_or_else(|| "0".to_string());
            let existing = state
                .provider_routes
                .get(provider_route_id.as_str())
                .filter(|route| {
                    route.tenant_id == tenant_id && route.organization_id == organization_id
                })
                .cloned()
                .ok_or_else(|| {
                    RtcBackendApiError::NotFound(format!(
                        "RTC provider route not found: {provider_route_id}"
                    ))
                })?;
            let (route_type, region, status) =
                Self::validated_provider_route_command(&request, existing.status.clone())?;
            let profile = scoped_provider_profile(
                &state,
                tenant_id.as_str(),
                organization_id.as_str(),
                request.provider_profile_id.as_str(),
            )
            .map_err(backend_error_from_product)?;
            if !provider_profile_is_selectable(profile) {
                return Err(RtcBackendApiError::Unavailable(format!(
                    "RTC provider profile is not active: {}",
                    profile.id
                )));
            }
            if !provider_profile_scope_is_active(&state, profile) {
                return Err(RtcBackendApiError::Unavailable(format!(
                    "RTC provider profile {} is linked to an inactive provider application or account",
                    profile.id
                )));
            }
            let normalized_region = region.as_deref().unwrap_or_default();
            if state.provider_routes.values().any(|route| {
                route.id != existing.id
                    && route.tenant_id == tenant_id
                    && route.organization_id == organization_id
                    && route.provider_profile_id == request.provider_profile_id
                    && route.route_type == route_type
                    && route.region.as_deref().unwrap_or_default() == normalized_region
            }) {
                return Err(RtcBackendApiError::Conflict(format!(
                    "RTC provider route already exists for region {normalized_region} on profile {}",
                    request.provider_profile_id
                )));
            }
            let route = RtcProviderRoute {
                id: existing.id,
                tenant_id: existing.tenant_id,
                organization_id: existing.organization_id,
                provider_profile_id: request.provider_profile_id,
                route_type,
                region,
                priority: request.priority,
                status,
            };
            state
                .provider_routes
                .insert(provider_route_id, route.clone());
            route
        };
        self.persist_changes(RtcPersistenceChangeSet {
            provider_routes: vec![route.clone()],
            ..RtcPersistenceChangeSet::default()
        })
        .await
        .map_err(backend_error_from_product)?;
        Ok(route)
    }

    async fn disable_provider_route_impl(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        _actor_id: String,
        provider_route_id: String,
        _request: RtcProviderRouteDisableRequest,
    ) -> Result<RtcProviderRoute, RtcBackendApiError> {
        let mut route = self
            .retrieve_provider_route_impl(tenant_id, organization_id, provider_route_id.clone())
            .await?;
        route.status = RtcProviderRouteStatus::Disabled;
        self.state
            .lock()
            .expect("rtc product state lock")
            .provider_routes
            .insert(provider_route_id, route.clone());
        self.persist_changes(RtcPersistenceChangeSet {
            provider_routes: vec![route.clone()],
            ..RtcPersistenceChangeSet::default()
        })
        .await
        .map_err(backend_error_from_product)?;
        Ok(route)
    }
}

impl RtcAppApiService for RtcProductService {
    fn list_rooms(&self, request: RtcListRequest) -> RtcAppApiFuture<RtcRoomListData> {
        let service = self.clone();
        Box::pin(async move { service.list_rooms_impl(request).await })
    }

    fn retrieve_room(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        room_id: String,
    ) -> RtcAppApiFuture<RtcRoom> {
        let service = self.clone();
        Box::pin(async move {
            service
                .retrieve_room_impl(tenant_id, organization_id, room_id)
                .await
        })
    }

    fn create_room(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        user_id: String,
        request: RtcCreateAppRoomRequest,
    ) -> RtcAppApiFuture<RtcRoom> {
        let service = self.clone();
        Box::pin(async move {
            service
                .create_room_impl(tenant_id, organization_id, user_id, request)
                .await
        })
    }

    fn list_active_provider_profiles(
        &self,
        request: RtcListRequest,
    ) -> RtcAppApiFuture<RtcActiveProviderProfileListData> {
        let service = self.clone();
        Box::pin(async move { service.list_active_provider_profiles_impl(request).await })
    }

    fn list_media_sessions(
        &self,
        request: RtcListRequest,
    ) -> RtcAppApiFuture<RtcMediaSessionListData> {
        let service = self.clone();
        Box::pin(async move { service.list_media_sessions_impl(request).await })
    }

    fn create_media_session(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        user_id: String,
        request: RtcCreateAppMediaSessionRequest,
    ) -> RtcAppApiFuture<RtcMediaSession> {
        let service = self.clone();
        Box::pin(async move {
            service
                .create_media_session_impl(tenant_id, organization_id, user_id, request)
                .await
        })
    }

    fn retrieve_media_session(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        media_session_id: String,
    ) -> RtcAppApiFuture<RtcMediaSession> {
        let service = self.clone();
        Box::pin(async move {
            service
                .retrieve_media_session_impl(tenant_id, organization_id, media_session_id)
                .await
        })
    }

    fn retrieve_media_session_completion_record(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        media_session_id: String,
    ) -> RtcAppApiFuture<RtcMediaSessionCompletionRecord> {
        let service = self.clone();
        Box::pin(async move {
            service
                .retrieve_completion_record_impl(tenant_id, organization_id, media_session_id)
                .await
        })
    }

    fn issue_participant_credential(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        user_id: String,
        request: RtcIssueParticipantCredentialRequest,
    ) -> RtcAppApiFuture<RtcParticipantCredential> {
        let service = self.clone();
        Box::pin(async move {
            service
                .issue_participant_credential_impl(tenant_id, organization_id, user_id, request)
                .await
        })
    }

    fn list_recording_artifacts(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        media_session_id: String,
        query: RtcAppListQuery,
    ) -> RtcAppApiFuture<RtcAppMediaArtifactListData> {
        let service = self.clone();
        Box::pin(async move {
            service
                .list_recording_artifacts_impl(tenant_id, organization_id, media_session_id, query)
                .await
        })
    }
}

impl RtcBackendApiService for RtcProductService {
    fn list_rooms(
        &self,
        request: RtcBackendListRequest,
    ) -> RtcBackendApiFuture<RtcBackendRoomListData> {
        let service = self.clone();
        Box::pin(async move {
            let result = RtcAppApiService::list_rooms(
                &service,
                RtcListRequest {
                    tenant_id: request.tenant_id,
                    organization_id: request.organization_id,
                    status: request.status,
                    owner_user_id: request.owner_user_id,
                    created_after: request.created_after,
                    page: request.page,
                    page_size: request.page_size,
                    cursor: request.cursor,
                    q: request.q,
                    sort: request.sort,
                },
            )
            .await
            .map_err(backend_error_from_app)?;
            Ok(RtcListData {
                items: result.items,
                next_cursor: result.next_cursor,
            })
        })
    }

    fn retrieve_room(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        room_id: String,
    ) -> RtcBackendApiFuture<RtcRoom> {
        let service = self.clone();
        Box::pin(async move {
            service
                .retrieve_room_impl(tenant_id, organization_id, room_id)
                .await
                .map_err(backend_error_from_app)
        })
    }

    fn create_room(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        actor_id: String,
        request: RtcCreateRoomCommand,
    ) -> RtcBackendApiFuture<RtcRoom> {
        let service = self.clone();
        Box::pin(async move {
            service
                .create_room_core(
                    tenant_id,
                    organization_id,
                    actor_id,
                    request.title,
                    request.room_id,
                )
                .await
                .map_err(backend_error_from_app)
        })
    }

    fn list_provider_accounts(
        &self,
        request: RtcBackendListRequest,
    ) -> RtcBackendApiFuture<RtcProviderAccountListData> {
        let service = self.clone();
        Box::pin(async move { service.list_provider_accounts_impl(request).await })
    }

    fn create_provider_account(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        actor_id: String,
        request: RtcProviderAccountCommand,
    ) -> RtcBackendApiFuture<RtcProviderAccount> {
        let service = self.clone();
        Box::pin(async move {
            service
                .upsert_provider_account_impl(tenant_id, organization_id, actor_id, None, request)
                .await
        })
    }

    fn create_provider_defaults(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        actor_id: String,
        request: RtcProviderDefaultsCommand,
    ) -> RtcBackendApiFuture<RtcProviderDefaultsReport> {
        let service = self.clone();
        Box::pin(async move {
            service
                .ensure_provider_defaults_impl(tenant_id, organization_id, actor_id, request)
                .await
        })
    }

    fn retrieve_provider_account(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        provider_account_id: String,
    ) -> RtcBackendApiFuture<RtcProviderAccount> {
        let service = self.clone();
        Box::pin(async move {
            service
                .retrieve_provider_account_impl(tenant_id, organization_id, provider_account_id)
                .await
        })
    }

    fn update_provider_account(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        actor_id: String,
        provider_account_id: String,
        request: RtcProviderAccountCommand,
    ) -> RtcBackendApiFuture<RtcProviderAccount> {
        let service = self.clone();
        Box::pin(async move {
            service
                .upsert_provider_account_impl(
                    tenant_id,
                    organization_id,
                    actor_id,
                    Some(provider_account_id),
                    request,
                )
                .await
        })
    }

    fn disable_provider_account(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        actor_id: String,
        provider_account_id: String,
        request: RtcProviderAccountDisableRequest,
    ) -> RtcBackendApiFuture<RtcProviderAccount> {
        let service = self.clone();
        Box::pin(async move {
            service
                .disable_provider_account_impl(
                    tenant_id,
                    organization_id,
                    actor_id,
                    provider_account_id,
                    request,
                )
                .await
        })
    }
    fn activate_provider_account(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        actor_id: String,
        provider_account_id: String,
    ) -> RtcBackendApiFuture<RtcProviderAccount> {
        let service = self.clone();
        Box::pin(async move {
            service
                .activate_provider_account_impl(
                    tenant_id,
                    organization_id,
                    actor_id,
                    provider_account_id,
                )
                .await
        })
    }

    fn list_provider_applications(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        provider_account_id: String,
        query: RtcBackendListQuery,
    ) -> RtcBackendApiFuture<RtcProviderApplicationListData> {
        let service = self.clone();
        Box::pin(async move {
            service
                .list_provider_applications_impl(
                    tenant_id,
                    organization_id,
                    provider_account_id,
                    query,
                )
                .await
        })
    }

    fn create_provider_application(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        actor_id: String,
        provider_account_id: String,
        request: RtcProviderApplicationCommand,
    ) -> RtcBackendApiFuture<RtcProviderApplication> {
        let service = self.clone();
        Box::pin(async move {
            service
                .upsert_provider_application_impl(
                    tenant_id,
                    organization_id,
                    actor_id,
                    Some(provider_account_id),
                    None,
                    request,
                )
                .await
        })
    }

    fn retrieve_provider_application(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        provider_application_id: String,
    ) -> RtcBackendApiFuture<RtcProviderApplication> {
        let service = self.clone();
        Box::pin(async move {
            service
                .retrieve_provider_application_impl(
                    tenant_id,
                    organization_id,
                    provider_application_id,
                )
                .await
        })
    }

    fn update_provider_application(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        actor_id: String,
        provider_application_id: String,
        request: RtcProviderApplicationCommand,
    ) -> RtcBackendApiFuture<RtcProviderApplication> {
        let service = self.clone();
        Box::pin(async move {
            service
                .upsert_provider_application_impl(
                    tenant_id,
                    organization_id,
                    actor_id,
                    None,
                    Some(provider_application_id),
                    request,
                )
                .await
        })
    }

    fn disable_provider_application(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        actor_id: String,
        provider_application_id: String,
        request: RtcProviderApplicationDisableRequest,
    ) -> RtcBackendApiFuture<RtcProviderApplication> {
        let service = self.clone();
        Box::pin(async move {
            service
                .disable_provider_application_impl(
                    tenant_id,
                    organization_id,
                    actor_id,
                    provider_application_id,
                    request,
                )
                .await
        })
    }

    fn activate_provider_application(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        actor_id: String,
        provider_application_id: String,
    ) -> RtcBackendApiFuture<RtcProviderApplication> {
        let service = self.clone();
        Box::pin(async move {
            service
                .activate_provider_application_impl(
                    tenant_id,
                    organization_id,
                    actor_id,
                    provider_application_id,
                )
                .await
        })
    }

    fn list_provider_credentials(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        provider_application_id: String,
        query: RtcBackendListQuery,
    ) -> RtcBackendApiFuture<RtcProviderCredentialListData> {
        let service = self.clone();
        Box::pin(async move {
            service
                .list_provider_credentials_impl(
                    tenant_id,
                    organization_id,
                    provider_application_id,
                    query,
                )
                .await
        })
    }

    fn create_provider_credential(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        actor_id: String,
        provider_application_id: String,
        request: RtcProviderCredentialCommand,
    ) -> RtcBackendApiFuture<RtcProviderCredential> {
        let service = self.clone();
        Box::pin(async move {
            service
                .upsert_provider_credential_impl(
                    tenant_id,
                    organization_id,
                    actor_id,
                    Some(provider_application_id),
                    None,
                    request,
                )
                .await
        })
    }

    fn retrieve_provider_credential(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        provider_credential_id: String,
    ) -> RtcBackendApiFuture<RtcProviderCredential> {
        let service = self.clone();
        Box::pin(async move {
            service
                .retrieve_provider_credential_impl(
                    tenant_id,
                    organization_id,
                    provider_credential_id,
                )
                .await
        })
    }

    fn update_provider_credential(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        actor_id: String,
        provider_credential_id: String,
        request: RtcProviderCredentialCommand,
    ) -> RtcBackendApiFuture<RtcProviderCredential> {
        let service = self.clone();
        Box::pin(async move {
            service
                .upsert_provider_credential_impl(
                    tenant_id,
                    organization_id,
                    actor_id,
                    None,
                    Some(provider_credential_id),
                    request,
                )
                .await
        })
    }

    fn revoke_provider_credential(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        actor_id: String,
        provider_credential_id: String,
        request: RtcProviderCredentialRevokeRequest,
    ) -> RtcBackendApiFuture<RtcProviderCredential> {
        let service = self.clone();
        Box::pin(async move {
            service
                .revoke_provider_credential_impl(
                    tenant_id,
                    organization_id,
                    actor_id,
                    provider_credential_id,
                    request,
                )
                .await
        })
    }

    fn list_provider_profiles(
        &self,
        request: RtcBackendListRequest,
    ) -> RtcBackendApiFuture<RtcProviderProfileListData> {
        let service = self.clone();
        Box::pin(async move { service.list_backend_provider_profiles_impl(request).await })
    }

    fn create_provider_profile(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        actor_id: String,
        request: RtcProviderProfileCommand,
    ) -> RtcBackendApiFuture<RtcProviderProfile> {
        let service = self.clone();
        Box::pin(async move {
            service
                .upsert_provider_profile_impl(tenant_id, organization_id, actor_id, None, request)
                .await
        })
    }

    fn retrieve_provider_profile(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        provider_profile_id: String,
    ) -> RtcBackendApiFuture<RtcProviderProfile> {
        let service = self.clone();
        Box::pin(async move {
            service
                .retrieve_provider_profile_impl(tenant_id, organization_id, provider_profile_id)
                .await
        })
    }

    fn update_provider_profile(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        actor_id: String,
        provider_profile_id: String,
        request: RtcProviderProfileCommand,
    ) -> RtcBackendApiFuture<RtcProviderProfile> {
        let service = self.clone();
        Box::pin(async move {
            service
                .upsert_provider_profile_impl(
                    tenant_id,
                    organization_id,
                    actor_id,
                    Some(provider_profile_id),
                    request,
                )
                .await
        })
    }

    fn disable_provider_profile(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        actor_id: String,
        provider_profile_id: String,
        request: RtcProviderProfileDisableRequest,
    ) -> RtcBackendApiFuture<RtcProviderProfile> {
        let service = self.clone();
        Box::pin(async move {
            service
                .disable_provider_profile_impl(
                    tenant_id,
                    organization_id,
                    actor_id,
                    provider_profile_id,
                    request,
                )
                .await
        })
    }

    fn activate_provider_profile(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        actor_id: String,
        provider_profile_id: String,
    ) -> RtcBackendApiFuture<RtcProviderProfile> {
        let service = self.clone();
        Box::pin(async move {
            service
                .activate_provider_profile_impl(
                    tenant_id,
                    organization_id,
                    actor_id,
                    provider_profile_id,
                )
                .await
        })
    }

    fn verify_provider_profile(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        _actor_id: String,
        provider_profile_id: String,
        request: RtcProviderProfileVerifyRequest,
    ) -> RtcBackendApiFuture<RtcProviderProfileVerifyResult> {
        let service = self.clone();
        Box::pin(async move {
            service
                .verify_provider_profile_impl(
                    tenant_id,
                    organization_id,
                    provider_profile_id,
                    request,
                )
                .await
        })
    }

    fn list_provider_routes(
        &self,
        request: RtcBackendListRequest,
    ) -> RtcBackendApiFuture<RtcProviderRouteListData> {
        let service = self.clone();
        Box::pin(async move {
            if service.persistence_enabled {
                let page = service
                    .persistence
                    .list_provider_routes_page(scoped_query_from_backend(&request))
                    .await
                    .map_err(backend_error_from_persistence)?;
                return Ok(backend_list_data_from_page(page));
            }

            let state = service.state.lock().expect("rtc product state lock");
            let items = state
                .provider_routes
                .values()
                .filter(|route| {
                    route.tenant_id == request.tenant_id
                        && organization_matches(
                            &route.organization_id,
                            request.organization_id.as_deref(),
                        )
                })
                .cloned()
                .collect::<Vec<_>>();
            Ok(into_backend_list_data(paginate_backend_list(
                items,
                &RtcListWindowParams::from(&request),
                |route| {
                    vec![
                        route.id.clone(),
                        route.provider_profile_id.clone(),
                        route.route_type.clone(),
                        route.region.clone().unwrap_or_default(),
                    ]
                },
                |route, field| match field {
                    "providerProfileId" | "provider_profile_id" => {
                        route.provider_profile_id.clone()
                    }
                    "routeType" | "route_type" => route.route_type.clone(),
                    "region" => route.region.clone().unwrap_or_default(),
                    _ => route.id.clone(),
                },
            )?))
        })
    }

    fn create_provider_route(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        _actor_id: String,
        request: RtcProviderRouteCommand,
    ) -> RtcBackendApiFuture<RtcProviderRoute> {
        let service = self.clone();
        Box::pin(async move {
            let scope_organization_id = organization_id.clone().unwrap_or_else(|| "0".to_string());
            service
                .ensure_scope_hydrated(&tenant_id, &scope_organization_id)
                .await
                .map_err(backend_error_from_product)?;
            let (route_type, region, status) = RtcProductService::validated_provider_route_command(
                &request,
                RtcProviderRouteStatus::Active,
            )?;
            let route = {
                let mut state = service.state.lock().expect("rtc product state lock");
                let organization_id = organization_id.unwrap_or_else(|| "0".to_string());
                let profile = scoped_provider_profile(
                    &state,
                    tenant_id.as_str(),
                    organization_id.as_str(),
                    request.provider_profile_id.as_str(),
                )
                .map_err(backend_error_from_product)?;
                if !provider_profile_is_selectable(profile) {
                    return Err(RtcBackendApiError::Unavailable(format!(
                        "RTC provider profile is not active: {}",
                        profile.id
                    )));
                }
                if !provider_profile_scope_is_active(&state, profile) {
                    return Err(RtcBackendApiError::Unavailable(format!(
                        "RTC provider profile {} is linked to an inactive provider application or account",
                        profile.id
                    )));
                }
                let normalized_region = region.as_deref().unwrap_or_default();
                if state.provider_routes.values().any(|route| {
                    route.tenant_id == tenant_id
                        && route.organization_id == organization_id
                        && route.provider_profile_id == request.provider_profile_id
                        && route.route_type == route_type
                        && route.region.as_deref().unwrap_or_default() == normalized_region
                }) {
                    return Err(RtcBackendApiError::Conflict(format!(
                        "RTC provider route already exists for region {normalized_region} on profile {}",
                        request.provider_profile_id
                    )));
                }
                let id = provider_route_id_for(
                    tenant_id.as_str(),
                    organization_id.as_str(),
                    request.provider_profile_id.as_str(),
                    route_type.as_str(),
                    normalized_region,
                );
                let route = RtcProviderRoute {
                    id: id.clone(),
                    tenant_id,
                    organization_id,
                    provider_profile_id: request.provider_profile_id,
                    route_type,
                    region,
                    priority: request.priority,
                    status,
                };
                state.provider_routes.insert(id, route.clone());
                route
            };
            service
                .persist_changes(RtcPersistenceChangeSet {
                    provider_routes: vec![route.clone()],
                    ..RtcPersistenceChangeSet::default()
                })
                .await
                .map_err(backend_error_from_product)?;
            Ok(route)
        })
    }

    fn retrieve_provider_route(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        provider_route_id: String,
    ) -> RtcBackendApiFuture<RtcProviderRoute> {
        let service = self.clone();
        Box::pin(async move {
            service
                .retrieve_provider_route_impl(tenant_id, organization_id, provider_route_id)
                .await
        })
    }

    fn update_provider_route(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        actor_id: String,
        provider_route_id: String,
        request: RtcProviderRouteCommand,
    ) -> RtcBackendApiFuture<RtcProviderRoute> {
        let service = self.clone();
        Box::pin(async move {
            service
                .update_provider_route_impl(
                    tenant_id,
                    organization_id,
                    actor_id,
                    provider_route_id,
                    request,
                )
                .await
        })
    }

    fn disable_provider_route(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        actor_id: String,
        provider_route_id: String,
        request: RtcProviderRouteDisableRequest,
    ) -> RtcBackendApiFuture<RtcProviderRoute> {
        let service = self.clone();
        Box::pin(async move {
            service
                .disable_provider_route_impl(
                    tenant_id,
                    organization_id,
                    actor_id,
                    provider_route_id,
                    request,
                )
                .await
        })
    }

    fn activate_provider_route(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        _actor_id: String,
        provider_route_id: String,
    ) -> RtcBackendApiFuture<RtcProviderRoute> {
        let service = self.clone();
        Box::pin(async move {
            service
                .activate_provider_route_impl(tenant_id, organization_id, provider_route_id)
                .await
        })
    }

    fn list_media_sessions(
        &self,
        request: RtcBackendListRequest,
    ) -> RtcBackendApiFuture<RtcBackendMediaSessionListData> {
        let service = self.clone();
        Box::pin(async move {
            service
                .list_media_sessions_impl(RtcListRequest {
                    tenant_id: request.tenant_id,
                    organization_id: request.organization_id,
                    status: request.status,
                    owner_user_id: request.owner_user_id,
                    created_after: request.created_after,
                    page: request.page,
                    page_size: request.page_size,
                    cursor: request.cursor,
                    q: request.q,
                    sort: request.sort,
                })
                .await
                .map_err(backend_error_from_app)
                .map(|result| RtcListData {
                    items: result.items,
                    next_cursor: result.next_cursor,
                })
        })
    }

    fn retrieve_media_session(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        media_session_id: String,
    ) -> RtcBackendApiFuture<RtcMediaSession> {
        let service = self.clone();
        Box::pin(async move {
            service
                .retrieve_media_session_impl(tenant_id, organization_id, media_session_id)
                .await
                .map_err(backend_error_from_app)
        })
    }

    fn retrieve_media_session_completion_record(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        media_session_id: String,
    ) -> RtcBackendApiFuture<RtcMediaSessionCompletionRecord> {
        let service = self.clone();
        Box::pin(async move {
            service
                .retrieve_completion_record_impl(tenant_id, organization_id, media_session_id)
                .await
                .map_err(backend_error_from_app)
        })
    }

    fn close_media_session(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        actor_id: String,
        media_session_id: String,
        request: RtcCloseMediaSessionRequest,
    ) -> RtcBackendApiFuture<RtcMediaSession> {
        let service = self.clone();
        Box::pin(async move {
            service
                .close_media_session_impl(
                    tenant_id,
                    organization_id,
                    actor_id,
                    media_session_id,
                    request,
                    RtcMediaSessionEndSource::ManualClose,
                )
                .await
        })
    }

    fn list_media_artifacts(
        &self,
        request: RtcBackendListRequest,
    ) -> RtcBackendApiFuture<RtcMediaArtifactListData> {
        let service = self.clone();
        Box::pin(async move {
            if service.persistence_enabled {
                let page = service
                    .persistence
                    .list_media_artifacts_page(scoped_query_from_backend(&request))
                    .await
                    .map_err(backend_error_from_persistence)?;
                return Ok(backend_list_data_from_page(page));
            }

            let state = service.state.lock().expect("rtc product state lock");
            let items = state
                .artifacts
                .values()
                .filter(|artifact| {
                    media_artifact_matches_scope(
                        &state,
                        artifact,
                        &request.tenant_id,
                        request.organization_id.as_deref(),
                    )
                })
                .cloned()
                .collect::<Vec<_>>();
            Ok(into_backend_list_data(paginate_backend_list(
                items,
                &RtcListWindowParams::from(&request),
                |artifact| {
                    vec![
                        artifact.id.clone(),
                        artifact.rtc_session_id.clone(),
                        format!("{:?}", artifact.artifact_kind),
                        format!("{:?}", artifact.artifact_status),
                    ]
                },
                |artifact, field| match field {
                    "kind" | "artifactKind" => format!("{:?}", artifact.artifact_kind),
                    "status" | "artifactStatus" => format!("{:?}", artifact.artifact_status),
                    "sessionId" | "session_id" => artifact.rtc_session_id.clone(),
                    _ => artifact.id.clone(),
                },
            )?))
        })
    }

    fn retrieve_media_artifact(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        media_artifact_id: String,
    ) -> RtcBackendApiFuture<RtcMediaArtifact> {
        let service = self.clone();
        Box::pin(async move {
            let cached = {
                let state = service.state.lock().expect("rtc product state lock");
                state
                    .artifacts
                    .get(media_artifact_id.as_str())
                    .filter(|artifact| {
                        media_artifact_matches_scope(
                            &state,
                            artifact,
                            &tenant_id,
                            organization_id.as_deref(),
                        )
                    })
                    .cloned()
            };
            if let Some(artifact) = cached {
                return Ok(artifact);
            }
            if service.persistence_enabled {
                let artifact = service
                    .persistence
                    .load_media_artifact(
                        tenant_id.as_str(),
                        organization_id.as_deref().unwrap_or("0"),
                        media_artifact_id.as_str(),
                    )
                    .await
                    .map_err(backend_error_from_persistence)?;
                if let Some(artifact) = artifact {
                    service
                        .state
                        .lock()
                        .expect("rtc product state lock")
                        .artifacts
                        .insert(artifact.id.clone(), artifact.clone());
                    return Ok(artifact);
                }
            }
            Err(RtcBackendApiError::NotFound(format!(
                "RTC media artifact not found: {media_artifact_id}"
            )))
        })
    }

    fn list_quality_samples(
        &self,
        request: RtcBackendListRequest,
    ) -> RtcBackendApiFuture<RtcQualitySampleListData> {
        let service = self.clone();
        Box::pin(async move {
            if service.persistence_enabled {
                let page = service
                    .persistence
                    .list_quality_samples_page(scoped_query_from_backend(&request))
                    .await
                    .map_err(backend_error_from_persistence)?;
                return Ok(backend_list_data_from_page(page));
            }

            let state = service.state.lock().expect("rtc product state lock");
            let items = state
                .quality_samples
                .values()
                .filter(|sample| {
                    state
                        .sessions
                        .get(sample.session_id.as_str())
                        .is_some_and(|session| {
                            session.tenant_id == request.tenant_id
                                && organization_matches(
                                    &session.organization_id,
                                    request.organization_id.as_deref(),
                                )
                        })
                })
                .cloned()
                .collect::<Vec<_>>();
            Ok(into_backend_list_data(paginate_backend_list(
                items,
                &RtcListWindowParams::from(&request),
                |sample| {
                    vec![
                        sample.id.clone(),
                        sample.session_id.clone(),
                        sample.participant_id.clone().unwrap_or_default(),
                    ]
                },
                |sample, field| match field {
                    "sessionId" | "session_id" => sample.session_id.clone(),
                    "participantId" | "participant_id" => {
                        sample.participant_id.clone().unwrap_or_default()
                    }
                    _ => sample.id.clone(),
                },
            )?))
        })
    }

    fn list_provider_webhook_events(
        &self,
        request: RtcBackendListRequest,
    ) -> RtcBackendApiFuture<RtcProviderWebhookEventListData> {
        let service = self.clone();
        Box::pin(async move {
            if service.persistence_enabled {
                let page = service
                    .persistence
                    .list_webhook_events_page(scoped_query_from_backend(&request))
                    .await
                    .map_err(backend_error_from_persistence)?;
                return Ok(backend_list_data_from_page(page));
            }

            let state = service.state.lock().expect("rtc product state lock");
            let items = state
                .webhook_events
                .values()
                .filter(|event| {
                    event.tenant_id == request.tenant_id
                        && organization_matches(
                            &event.organization_id,
                            request.organization_id.as_deref(),
                        )
                        && request
                            .provider
                            .as_deref()
                            .map_or(true, |provider| event.provider == provider)
                })
                .cloned()
                .collect::<Vec<_>>();
            Ok(into_backend_list_data(paginate_backend_list(
                items,
                &RtcListWindowParams::from(&request),
                |event| {
                    vec![
                        event.id.clone(),
                        event.provider.clone(),
                        event.event_type.clone(),
                        event.external_event_id.clone().unwrap_or_default(),
                    ]
                },
                |event, field| match field {
                    "provider" => event.provider.clone(),
                    "eventType" | "event_type" => event.event_type.clone(),
                    "externalEventId" | "external_event_id" => {
                        event.external_event_id.clone().unwrap_or_default()
                    }
                    _ => event.id.clone(),
                },
            )?))
        })
    }

    fn receive_provider_webhook_event(
        &self,
        provider: String,
        ingress: RtcProviderWebhookIngress,
    ) -> RtcBackendApiFuture<RtcProviderWebhookEventRecord> {
        let service = self.clone();
        Box::pin(async move {
            service
                .receive_provider_webhook_impl(provider, ingress)
                .await
        })
    }

    fn create_provider_query_job(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        actor_id: String,
        request: RtcProviderQueryJobCreateRequest,
    ) -> RtcBackendApiFuture<RtcProviderQueryJobRecord> {
        let service = self.clone();
        Box::pin(async move {
            service
                .create_provider_query_job_impl(tenant_id, organization_id, actor_id, request)
                .await
        })
    }

    fn retrieve_provider_query_job(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        provider_query_job_id: String,
    ) -> RtcBackendApiFuture<RtcProviderQueryJobRecord> {
        let service = self.clone();
        Box::pin(async move {
            service
                .get_or_load_provider_query_job(
                    tenant_id.as_str(),
                    organization_id.as_deref(),
                    provider_query_job_id.as_str(),
                )
                .await
                .map_err(backend_error_from_product)
        })
    }

    fn list_provider_query_snapshots(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        provider_query_job_id: String,
        query: RtcBackendListQuery,
    ) -> RtcBackendApiFuture<RtcProviderQuerySnapshotListData> {
        let service = self.clone();
        Box::pin(async move {
            if service.persistence_enabled {
                let page = service
                    .persistence
                    .list_provider_query_snapshots_page(
                        scoped_query(
                            tenant_id.clone(),
                            organization_id.clone(),
                            RtcListWindowParams::from(&query),
                        )
                        .with_provider_query_job_id(provider_query_job_id),
                    )
                    .await
                    .map_err(backend_error_from_persistence)?;
                return Ok(backend_list_data_from_page(page));
            }

            let state = service.state.lock().expect("rtc product state lock");
            let items = state
                .query_snapshots
                .values()
                .filter(|snapshot| {
                    snapshot.tenant_id == tenant_id
                        && snapshot.provider_query_job_id == provider_query_job_id
                        && organization_matches(
                            &snapshot.organization_id,
                            organization_id.as_deref(),
                        )
                })
                .cloned()
                .collect::<Vec<_>>();
            Ok(into_backend_list_data(paginate_backend_list(
                items,
                &RtcListWindowParams::from(&query),
                |snapshot| {
                    vec![
                        snapshot.id.clone(),
                        snapshot.provider_query_job_id.clone(),
                        format!("{:?}", snapshot.query_kind),
                    ]
                },
                |snapshot, field| match field {
                    "queryKind" | "query_kind" => format!("{:?}", snapshot.query_kind),
                    "jobId" | "job_id" => snapshot.provider_query_job_id.clone(),
                    _ => snapshot.id.clone(),
                },
            )?))
        })
    }

    fn list_provider_config_schemas(
        &self,
    ) -> RtcBackendApiFuture<Vec<sdkwork_communication_rtc_service::ProviderConfigSchema>> {
        Box::pin(
            async move { Ok(sdkwork_communication_rtc_service::list_provider_config_schemas()) },
        )
    }

    fn get_provider_config_schema(
        &self,
        provider: String,
    ) -> RtcBackendApiFuture<sdkwork_communication_rtc_service::ProviderConfigSchema> {
        Box::pin(async move {
            sdkwork_communication_rtc_service::load_provider_config_schema(provider.as_str())
                .ok_or_else(|| {
                    RtcBackendApiError::NotFound(format!(
                        "RTC provider config schema not found: {provider}"
                    ))
                })
        })
    }

    fn list_provider_plugins(
        &self,
    ) -> RtcBackendApiFuture<Vec<sdkwork_communication_rtc_service::ProviderPluginDescriptor>> {
        let registry = self.registry.clone();
        Box::pin(async move { Ok(registry.descriptors()) })
    }

    fn get_provider_plugin(
        &self,
        provider: String,
    ) -> RtcBackendApiFuture<sdkwork_communication_rtc_service::ProviderPluginDescriptor> {
        let registry = self.registry.clone();
        Box::pin(async move {
            registry
                .descriptor(provider.as_str())
                .cloned()
                .ok_or_else(|| {
                    RtcBackendApiError::NotFound(format!(
                        "RTC provider plugin not found: {provider}"
                    ))
                })
        })
    }

    fn configure_provider_capabilities(
        &self,
        tenant_id: String,
        organization_id: Option<String>,
        actor_id: String,
        provider_profile_id: String,
        request: sdkwork_routes_rtc_backend_api::service::RtcProviderCapabilityConfig,
    ) -> RtcBackendApiFuture<sdkwork_communication_rtc_service::RtcProviderProfile> {
        let service = self.clone();
        Box::pin(async move {
            let organization_id = organization_id.unwrap_or_else(|| "0".to_string());
            service
                .ensure_scope_hydrated(&tenant_id, &organization_id)
                .await
                .map_err(backend_error_from_product)?;
            let now = utc_now_rfc3339_millis();

            // Validate capabilities against provider plugin before locking state
            let provider_kind = {
                let state = service.state.lock().expect("rtc product state lock");
                let profile = scoped_provider_profile(
                    &state,
                    tenant_id.as_str(),
                    organization_id.as_str(),
                    provider_profile_id.as_str(),
                )
                .map_err(backend_error_from_product)?;
                profile.provider.clone()
            };

            let mut enabled_capabilities = Vec::new();
            let mut disabled_capabilities = Vec::new();
            if let Some(descriptor) = service.registry.descriptor(provider_kind.as_str()) {
                let mut supported = std::collections::HashSet::new();
                let mut required = std::collections::HashSet::new();
                for capability in descriptor
                    .required_capabilities
                    .iter()
                    .chain(descriptor.optional_capabilities.iter())
                {
                    let Some(key) = normalize_provider_capability_key(capability) else {
                        continue;
                    };
                    if matches!(key, "live.broadcast" | "live.audience") {
                        supported.insert("live");
                    }
                    supported.insert(key);
                }
                for capability in &descriptor.required_capabilities {
                    let Some(key) = normalize_provider_capability_key(capability) else {
                        continue;
                    };
                    if matches!(key, "live.broadcast" | "live.audience") {
                        required.insert("live");
                    }
                    required.insert(key);
                }
                for capability in &request.enabled_capabilities {
                    let key = normalize_provider_capability_key(capability).ok_or_else(|| {
                        RtcBackendApiError::BadRequest(format!(
                            "Capability '{}' is not configurable for RTC provider profiles",
                            capability.trim()
                        ))
                    })?;
                    if !supported.contains(key) {
                        return Err(RtcBackendApiError::BadRequest(format!(
                            "Capability '{}' is not supported by provider '{}'",
                            key, provider_kind
                        )));
                    }
                    enabled_capabilities.push(key);
                }
                for capability in &request.disabled_capabilities {
                    let key = normalize_provider_capability_key(capability).ok_or_else(|| {
                        RtcBackendApiError::BadRequest(format!(
                            "Capability '{}' is not configurable for RTC provider profiles",
                            capability.trim()
                        ))
                    })?;
                    if !supported.contains(key) {
                        return Err(RtcBackendApiError::BadRequest(format!(
                            "Capability '{}' is not supported by provider '{}'",
                            key, provider_kind
                        )));
                    }
                    if required.contains(key) {
                        return Err(RtcBackendApiError::BadRequest(format!(
                            "Capability '{}' is required by provider '{}' and cannot be disabled",
                            key, provider_kind
                        )));
                    }
                    disabled_capabilities.push(key);
                }
            }

            // Update profile in a short lock scope
            let profile = {
                let mut state = service.state.lock().expect("rtc product state lock");
                let profile = state
                    .provider_profiles
                    .get_mut(provider_profile_id.as_str())
                    .ok_or_else(|| {
                        RtcBackendApiError::NotFound(format!(
                            "RTC provider profile not found: {provider_profile_id}"
                        ))
                    })?;

                for cap in &enabled_capabilities {
                    match *cap {
                        "audio" => profile.capabilities.audio = true,
                        "video" => profile.capabilities.video = true,
                        "live" => {
                            profile.capabilities.live = true;
                            profile.capabilities.live_broadcast = true;
                            profile.capabilities.live_audience = true;
                        }
                        "live.broadcast" => {
                            profile.capabilities.live_broadcast = true;
                            profile.capabilities.live = profile.capabilities.live_broadcast
                                || profile.capabilities.live_audience;
                        }
                        "live.audience" => {
                            profile.capabilities.live_audience = true;
                            profile.capabilities.live = profile.capabilities.live_broadcast
                                || profile.capabilities.live_audience;
                        }
                        "cdn-relay" => profile.capabilities.cdn_relay = true,
                        "screen-share" => profile.capabilities.screen_share = true,
                        "recording" => profile.capabilities.recording = true,
                        "webhook" => profile.capabilities.webhook = true,
                        "active-query" => profile.capabilities.active_query = true,
                        _ => {}
                    }
                }
                for cap in &disabled_capabilities {
                    match *cap {
                        "audio" => profile.capabilities.audio = false,
                        "video" => profile.capabilities.video = false,
                        "live" => {
                            profile.capabilities.live = false;
                            profile.capabilities.live_broadcast = false;
                            profile.capabilities.live_audience = false;
                        }
                        "live.broadcast" => {
                            profile.capabilities.live_broadcast = false;
                            profile.capabilities.live = profile.capabilities.live_broadcast
                                || profile.capabilities.live_audience;
                        }
                        "live.audience" => {
                            profile.capabilities.live_audience = false;
                            profile.capabilities.live = profile.capabilities.live_broadcast
                                || profile.capabilities.live_audience;
                        }
                        "cdn-relay" => profile.capabilities.cdn_relay = false,
                        "screen-share" => profile.capabilities.screen_share = false,
                        "recording" => profile.capabilities.recording = false,
                        "webhook" => profile.capabilities.webhook = false,
                        "active-query" => profile.capabilities.active_query = false,
                        _ => {}
                    }
                }

                profile.updated_by = Some(actor_id);
                profile.updated_at = Some(now);
                profile.version = next_version(Some(profile.version.as_str()));
                profile.clone()
            }; // lock dropped here

            service
                .persist_changes(RtcPersistenceChangeSet {
                    provider_profiles: vec![profile.clone()],
                    ..RtcPersistenceChangeSet::default()
                })
                .await
                .map_err(backend_error_from_product)?;
            Ok(profile)
        })
    }
}

#[derive(Default)]
struct RtcProductState {
    rooms: BTreeMap<String, RtcRoom>,
    sessions: BTreeMap<String, RtcMediaSession>,
    session_versions: BTreeMap<String, i64>,
    participants: BTreeMap<String, RtcMediaParticipant>,
    tracks: BTreeMap<String, RtcMediaTrack>,
    artifacts: BTreeMap<String, RtcMediaArtifact>,
    quality_samples: BTreeMap<String, RtcQualitySample>,
    completion_records: BTreeMap<String, RtcMediaSessionCompletionRecord>,
    provider_accounts: BTreeMap<String, RtcProviderAccount>,
    provider_applications: BTreeMap<String, RtcProviderApplication>,
    provider_credentials: BTreeMap<String, RtcProviderCredential>,
    provider_profiles: BTreeMap<String, RtcProviderProfile>,
    provider_routes: BTreeMap<String, RtcProviderRoute>,
    webhook_events: BTreeMap<String, RtcProviderWebhookEventRecord>,
    query_jobs: BTreeMap<String, RtcProviderQueryJobRecord>,
    query_snapshots: BTreeMap<String, RtcProviderQuerySnapshotRecord>,
    create_idempotency: BTreeMap<String, RtcMediaSessionIdempotencyCacheEntry>,
    credential_idempotency: BTreeMap<String, RtcParticipantCredential>,
    webhook_dedupe_keys: std::collections::BTreeSet<String>,
    hydrated_scopes: std::collections::BTreeSet<(String, String)>,
    next_artifact_sequence: u64,
    next_provider_query_snapshot_sequence: u64,
}

impl RtcProductState {
    fn next_media_artifact_id(&mut self) -> String {
        self.next_artifact_sequence += 1;
        format!("artifact-{}", self.next_artifact_sequence)
    }

    fn next_provider_query_snapshot_id(&mut self) -> String {
        self.next_provider_query_snapshot_sequence += 1;
        format!(
            "provider-query-snapshot-{}",
            self.next_provider_query_snapshot_sequence
        )
    }
}

#[derive(Debug)]
enum RtcProductError {
    BadRequest(String),
    Forbidden(String),
    NotFound(String),
    Unavailable(String),
    Conflict(String),
}

impl From<RtcProviderPluginRegistryError> for RtcProductError {
    fn from(error: RtcProviderPluginRegistryError) -> Self {
        match error {
            RtcProviderPluginRegistryError::MissingDefaultProvider => {
                Self::Unavailable(error.to_string())
            }
            RtcProviderPluginRegistryError::MissingProvider { .. } => {
                Self::Unavailable(error.to_string())
            }
            RtcProviderPluginRegistryError::DuplicateProvider { .. } => {
                Self::Conflict(error.to_string())
            }
            RtcProviderPluginRegistryError::ProviderDescriptorMismatch { .. } => {
                Self::Conflict(error.to_string())
            }
        }
    }
}

impl From<RtcContractError> for RtcProductError {
    fn from(error: RtcContractError) -> Self {
        match error {
            RtcContractError::UnsupportedCapability(message) => Self::Unavailable(message),
            RtcContractError::Conflict(message) => Self::Conflict(message),
            RtcContractError::Unavailable(message) => Self::Unavailable(message),
        }
    }
}

impl From<RtcPersistenceError> for RtcProductError {
    fn from(error: RtcPersistenceError) -> Self {
        match error {
            RtcPersistenceError::BadRequest(message) => Self::BadRequest(message),
            RtcPersistenceError::Conflict(message) => Self::Conflict(message),
            RtcPersistenceError::Unavailable(message) => Self::Unavailable(message),
        }
    }
}

fn app_error_from_persistence(error: RtcPersistenceError) -> RtcAppApiError {
    app_error_from_product(error.into())
}

fn backend_error_from_persistence(error: RtcPersistenceError) -> RtcBackendApiError {
    backend_error_from_product(error.into())
}

fn app_error_from_product(error: RtcProductError) -> RtcAppApiError {
    match error {
        RtcProductError::BadRequest(message) => RtcAppApiError::BadRequest(message),
        RtcProductError::Forbidden(message) => RtcAppApiError::Forbidden(message),
        RtcProductError::NotFound(message) => RtcAppApiError::NotFound(message),
        RtcProductError::Unavailable(message) => RtcAppApiError::Unavailable(message),
        RtcProductError::Conflict(message) => RtcAppApiError::Conflict(message),
    }
}

fn backend_error_from_product(error: RtcProductError) -> RtcBackendApiError {
    match error {
        RtcProductError::BadRequest(message) => RtcBackendApiError::BadRequest(message),
        RtcProductError::Forbidden(message) => RtcBackendApiError::Forbidden(message),
        RtcProductError::NotFound(message) => RtcBackendApiError::NotFound(message),
        RtcProductError::Unavailable(message) => RtcBackendApiError::Unavailable(message),
        RtcProductError::Conflict(message) => RtcBackendApiError::Conflict(message),
    }
}

fn app_error_from_registry(error: RtcProviderPluginRegistryError) -> RtcAppApiError {
    app_error_from_product(error.into())
}

fn backend_error_from_registry(error: RtcProviderPluginRegistryError) -> RtcBackendApiError {
    backend_error_from_product(error.into())
}

fn product_error_message(error: RtcProductError) -> String {
    match error {
        RtcProductError::BadRequest(message) => message,
        RtcProductError::Forbidden(message) => message,
        RtcProductError::NotFound(message) => message,
        RtcProductError::Conflict(message) => message,
        RtcProductError::Unavailable(message) => message,
    }
}

fn backend_api_error_message(error: RtcBackendApiError) -> String {
    match error {
        RtcBackendApiError::BadRequest(message) => message,
        RtcBackendApiError::Forbidden(message) => message,
        RtcBackendApiError::NotFound(message) => message,
        RtcBackendApiError::Conflict(message) => message,
        RtcBackendApiError::Unavailable(message) => message,
        RtcBackendApiError::Internal(message) => message,
    }
}

fn contract_error_message(error: &RtcContractError) -> String {
    match error {
        RtcContractError::UnsupportedCapability(message) => message.clone(),
        RtcContractError::Conflict(message) => message.clone(),
        RtcContractError::Unavailable(message) => message.clone(),
    }
}

fn app_error_from_contract(error: RtcContractError) -> RtcAppApiError {
    app_error_from_product(error.into())
}

fn backend_error_from_contract(error: RtcContractError) -> RtcBackendApiError {
    backend_error_from_product(error.into())
}

fn backend_error_from_app(error: RtcAppApiError) -> RtcBackendApiError {
    match error {
        RtcAppApiError::BadRequest(message) => RtcBackendApiError::BadRequest(message),
        RtcAppApiError::Forbidden(message) => RtcBackendApiError::Forbidden(message),
        RtcAppApiError::NotFound(message) => RtcBackendApiError::NotFound(message),
        RtcAppApiError::Conflict(message) => RtcBackendApiError::Conflict(message),
        RtcAppApiError::Unavailable(message) => RtcBackendApiError::Unavailable(message),
        RtcAppApiError::Internal(message) => RtcBackendApiError::Internal(message),
    }
}

fn profile_id(tenant_id: &str, organization_id: &str, provider: &str, code: &str) -> String {
    format!("profile-{tenant_id}-{organization_id}-{provider}-{code}")
}

fn provider_account_id_for(
    tenant_id: &str,
    organization_id: &str,
    provider: &str,
    code: &str,
) -> String {
    format!("provider-account-{tenant_id}-{organization_id}-{provider}-{code}")
}

fn provider_application_id_for(provider_account_id: &str, code: &str) -> String {
    stable_provider_id("provider-application", &[provider_account_id, code])
}

fn provider_credential_id_for(
    provider_application_id: &str,
    role: &RtcProviderCredentialRole,
    label: &str,
) -> String {
    stable_provider_id(
        "provider-credential",
        &[
            provider_application_id,
            provider_credential_role_key(role),
            label,
        ],
    )
}

fn provider_route_id_for(
    tenant_id: &str,
    organization_id: &str,
    provider_profile_id: &str,
    route_type: &str,
    region: &str,
) -> String {
    stable_provider_id(
        "provider-route",
        &[
            tenant_id,
            organization_id,
            provider_profile_id,
            route_type,
            region,
        ],
    )
}

/// Bounded deterministic provider identifier.
///
/// Nested identifiers built by concatenating account/application ids exceed the
/// 64-character `uuid VARCHAR(64)` column, so every composite provider id uses
/// a stable UUIDv5 over its natural key instead. The result is 32 hex
/// characters, always below the column width and below the JavaScript-safe
/// integer range because it is a string.
fn stable_provider_id(namespace: &str, parts: &[&str]) -> String {
    let key = format!("sdkwork-rtc:{namespace}:{}", parts.join("\u{1f}"));
    let uuid = uuid::Uuid::new_v5(&uuid::Uuid::NAMESPACE_URL, key.as_bytes());
    format!("{namespace}-{}", uuid.simple())
}

fn next_version(existing_version: Option<&str>) -> String {
    existing_version
        .and_then(|version| version.parse::<u64>().ok())
        .map_or(0, |version| version.saturating_add(1))
        .to_string()
}

fn normalized_required_string(field: &str, value: &str) -> Result<String, RtcBackendApiError> {
    let value = value.trim();
    if value.is_empty() {
        return Err(RtcBackendApiError::BadRequest(format!(
            "RTC {field} is required"
        )));
    }
    Ok(value.to_string())
}

/// Canonical RTC environment stamps. This is the exact value set the
/// `rtc_provider_account`/`rtc_provider_application`/`rtc_provider_profile`
/// `environment` CHECK constraint accepts (DATABASE_SPEC §6.10: initialization
/// and runtime writes must resolve the same scope).
const RTC_ENVIRONMENT_VALUES: [&str; 5] = ["development", "test", "staging", "production", "demo"];

fn normalized_environment(field: &str, value: &str) -> Result<String, RtcBackendApiError> {
    let value = normalized_required_string(field, value)?;
    let canonical = match value.to_ascii_lowercase().as_str() {
        "development" | "dev" | "local" => "development",
        "test" | "testing" => "test",
        "staging" => "staging",
        "production" | "prod" => "production",
        "demo" => "demo",
        other => {
            return Err(RtcBackendApiError::BadRequest(format!(
                "RTC {field} must be one of {:?}, got `{other}`",
                RTC_ENVIRONMENT_VALUES
            )));
        }
    };
    Ok(canonical.to_string())
}

/// Provider configuration writes are only allowed for catalog kinds whose
/// runtime adapter is registered. Planned catalog entries fail with an
/// explicit adapter-pending message instead of a generic missing-provider
/// error, so the admin console can explain why the vendor cannot be enabled.
fn ensure_provider_adapter_available(
    registry: &RtcProviderPluginRegistry,
    provider: &str,
) -> Result<(), RtcBackendApiError> {
    if registry.provider(provider).is_ok() {
        return Ok(());
    }
    if sdkwork_communication_rtc_service::platform_default_planned_provider_kinds()
        .iter()
        .any(|kind| kind == provider)
    {
        return Err(RtcBackendApiError::BadRequest(format!(
            "RTC provider {provider} is declared in the vendor catalog but its runtime adapter is not implemented yet"
        )));
    }
    Err(backend_error_from_registry(
        RtcProviderPluginRegistryError::MissingProvider {
            provider: provider.to_string(),
        },
    ))
}

fn ensure_secret_reference(field: &str, value: &str) -> Result<(), RtcBackendApiError> {
    let value = value.trim().to_ascii_lowercase();
    if value.starts_with("secret://")
        || value.starts_with("secrets://")
        || value.starts_with("vault://")
        || value.starts_with("kms://")
        || value.starts_with("sm://")
        || value.starts_with("arn:")
    {
        return Ok(());
    }
    Err(RtcBackendApiError::BadRequest(format!(
        "{field} must be a secret reference managed by secure storage"
    )))
}

fn organization_id_string(organization_id: Option<String>) -> String {
    organization_id.unwrap_or_else(|| "0".to_string())
}

/// String default of a provider schema config field, used by the
/// provider-defaults bootstrap to derive vendor placeholders.
fn schema_field_default(
    fields: &[sdkwork_communication_rtc_service::ConfigFieldSchema],
    key: &str,
) -> Option<String> {
    fields
        .iter()
        .find(|field| field.key == key)
        .and_then(|field| field.default.as_ref())
        .and_then(|value| value.as_str())
        .map(str::to_owned)
}

/// Maps a provider schema `credentialRoles[].role` key to the domain role.
fn provider_credential_role_from_schema_key(
    role_key: &str,
) -> Result<RtcProviderCredentialRole, RtcBackendApiError> {
    let role = match role_key {
        "rtc_token_signing" => RtcProviderCredentialRole::RtcTokenSigning,
        "open_api_signing" => RtcProviderCredentialRole::OpenApiSigning,
        "usersig_signing" => RtcProviderCredentialRole::UserSigSigning,
        "cloud_api_signing" => RtcProviderCredentialRole::CloudApiSigning,
        "webhook_signing" => RtcProviderCredentialRole::WebhookSigning,
        other => {
            return Err(RtcBackendApiError::Unavailable(format!(
                "RTC provider schema declares unknown credential role `{other}`"
            )));
        }
    };
    Ok(role)
}

fn scoped_query(
    tenant_id: String,
    organization_id: Option<String>,
    params: RtcListWindowParams,
) -> RtcScopedListQuery {
    RtcScopedListQuery::new(tenant_id, organization_id_string(organization_id), params)
}

fn scoped_query_from_list(request: &RtcListRequest) -> RtcScopedListQuery {
    let mut query = scoped_query(
        request.tenant_id.clone(),
        request.organization_id.clone(),
        RtcListWindowParams::from(request),
    );
    if let Some(status) = request.status.clone() {
        query = query.with_status(status);
    }
    if let Some(owner_user_id) = request.owner_user_id.clone() {
        query = query.with_owner_user_id(owner_user_id);
    }
    if let Some(created_after) = request.created_after.clone() {
        query = query.with_created_after(created_after);
    }
    query
}

fn scoped_query_from_backend(request: &RtcBackendListRequest) -> RtcScopedListQuery {
    let mut query = scoped_query_from_list(&RtcListRequest {
        tenant_id: request.tenant_id.clone(),
        organization_id: request.organization_id.clone(),
        status: request.status.clone(),
        owner_user_id: request.owner_user_id.clone(),
        created_after: request.created_after.clone(),
        page: request.page,
        page_size: request.page_size,
        cursor: request.cursor.clone(),
        q: request.q.clone(),
        sort: request.sort.clone(),
    });
    if let Some(provider) = request.provider.clone() {
        query = query.with_provider(provider);
    }
    if let Some(environment) = request.environment.clone() {
        query = query.with_environment(environment);
    }
    query
}

fn paginate_app_list<T>(
    items: Vec<T>,
    params: &RtcListWindowParams,
    searchable: impl Fn(&T) -> Vec<String>,
    sortable: impl Fn(&T, &str) -> String,
) -> Result<RtcListWindow<T>, RtcAppApiError> {
    if !rtc_allows_in_memory_only_runtime() {
        return Err(RtcAppApiError::Unavailable(
            "RTC list APIs require database persistence in this environment".into(),
        ));
    }
    apply_list_window(items, params, searchable, sortable)
        .map_err(|error| RtcAppApiError::BadRequest(error.to_string()))
}

fn paginate_backend_list<T>(
    items: Vec<T>,
    params: &RtcListWindowParams,
    searchable: impl Fn(&T) -> Vec<String>,
    sortable: impl Fn(&T, &str) -> String,
) -> Result<RtcListWindow<T>, RtcBackendApiError> {
    if !rtc_allows_in_memory_only_runtime() {
        return Err(RtcBackendApiError::Unavailable(
            "RTC list APIs require database persistence in this environment".into(),
        ));
    }
    apply_list_window(items, params, searchable, sortable)
        .map_err(|error| RtcBackendApiError::BadRequest(error.to_string()))
}

fn into_backend_list_data<T>(window: RtcListWindow<T>) -> RtcListData<T> {
    RtcListData {
        items: window.items,
        next_cursor: window.next_cursor,
    }
}

fn backend_list_data_from_page<T>(page: RtcListPage<T>) -> RtcListData<T> {
    RtcListData {
        items: page.items,
        next_cursor: page.next_cursor,
    }
}

fn provider_account_status_key(status: &RtcProviderAccountStatus) -> &'static str {
    match status {
        RtcProviderAccountStatus::Active => "active",
        RtcProviderAccountStatus::Disabled => "disabled",
        RtcProviderAccountStatus::Archived => "archived",
    }
}

fn normalize_provider_capability_key(capability: &str) -> Option<&'static str> {
    match capability.trim() {
        "audio" | "media.audio" => Some("audio"),
        "video" | "media.video" => Some("video"),
        "live" => Some("live"),
        "live.broadcast" => Some("live.broadcast"),
        "live.audience" => Some("live.audience"),
        "cdn-relay" => Some("cdn-relay"),
        "screen-share" => Some("screen-share"),
        "recording" => Some("recording"),
        "webhook" | "provider.webhook" => Some("webhook"),
        "active-query" | "provider.active-query" => Some("active-query"),
        _ => None,
    }
}

fn recording_export_skipped_importer_unconfigured(error: &RtcProductError) -> bool {
    matches!(
        error,
        RtcProductError::Unavailable(message)
            if message.contains("requires a configured Drive recording importer")
    )
}

fn provider_credential_role_key(role: &RtcProviderCredentialRole) -> &'static str {
    match role {
        RtcProviderCredentialRole::RtcTokenSigning => "rtc_token_signing",
        RtcProviderCredentialRole::OpenApiSigning => "open_api_signing",
        RtcProviderCredentialRole::UserSigSigning => "usersig_signing",
        RtcProviderCredentialRole::CloudApiSigning => "cloud_api_signing",
        RtcProviderCredentialRole::WebhookSigning => "webhook_signing",
    }
}

fn validate_provider_application_id_kind(
    provider: &str,
    id_kind: &str,
) -> Result<(), RtcBackendApiError> {
    let required_kind = match provider {
        "volcengine" => Some("volcengine_app_id"),
        "tencent" => Some("tencent_sdk_app_id"),
        "agora" | "aliyun" => Some("app_id"),
        "livekit" => Some("api_key"),
        _ => None,
    };
    if let Some(required_kind) = required_kind
        && id_kind != required_kind
    {
        return Err(RtcBackendApiError::BadRequest(format!(
            "RTC provider {provider} requires providerApplicationIdKind {required_kind}"
        )));
    }
    Ok(())
}

fn required_credential_roles(provider: &str) -> &'static [RtcProviderCredentialRole] {
    match provider {
        "volcengine" => &[
            RtcProviderCredentialRole::RtcTokenSigning,
            RtcProviderCredentialRole::OpenApiSigning,
        ],
        "tencent" => &[
            RtcProviderCredentialRole::UserSigSigning,
            RtcProviderCredentialRole::CloudApiSigning,
        ],
        "agora" | "aliyun" => &[
            RtcProviderCredentialRole::RtcTokenSigning,
            RtcProviderCredentialRole::CloudApiSigning,
        ],
        "livekit" => &[RtcProviderCredentialRole::RtcTokenSigning],
        _ => &[],
    }
}

fn update_application_credential_health<'a, I>(
    application: &mut RtcProviderApplication,
    credentials: I,
    checked_at: &str,
) where
    I: IntoIterator<Item = &'a RtcProviderCredential>,
{
    let active_roles = credentials
        .into_iter()
        .filter(|credential| {
            credential.provider_application_id == application.id && credential.is_active()
        })
        .map(|credential| credential.credential_role.clone())
        .collect::<Vec<_>>();
    let missing_roles = required_credential_roles(application.provider.as_str())
        .iter()
        .filter(|required_role| !active_roles.iter().any(|role| role == *required_role))
        .map(provider_credential_role_key)
        .collect::<Vec<_>>();

    application.last_verified_at = Some(checked_at.to_string());
    application.last_verification_error = if missing_roles.is_empty() {
        None
    } else {
        Some(format!(
            "missing active provider credential roles: {}",
            missing_roles.join(", ")
        ))
    };
}

fn ensure_active_provider_account(account: &RtcProviderAccount) -> Result<(), RtcProductError> {
    if account.status != RtcProviderAccountStatus::Active || account.deleted_at.is_some() {
        return Err(RtcProductError::Unavailable(format!(
            "RTC provider account is not active: {}",
            account.id
        )));
    }
    Ok(())
}

fn ensure_active_provider_application(
    application: &RtcProviderApplication,
) -> Result<(), RtcProductError> {
    if application.status != RtcProviderApplicationStatus::Active
        || application.deleted_at.is_some()
    {
        return Err(RtcProductError::Unavailable(format!(
            "RTC provider application is not active: {}",
            application.id
        )));
    }
    Ok(())
}

fn scoped_provider_account<'a>(
    state: &'a RtcProductState,
    tenant_id: &str,
    organization_id: Option<&str>,
    provider_account_id: &str,
) -> Result<&'a RtcProviderAccount, RtcProductError> {
    state
        .provider_accounts
        .get(provider_account_id)
        .filter(|account| {
            account.tenant_id == tenant_id
                && organization_matches(&account.organization_id, organization_id)
                && account.deleted_at.is_none()
        })
        .ok_or_else(|| {
            RtcProductError::NotFound(format!(
                "RTC provider account not found: {provider_account_id}"
            ))
        })
}

fn scoped_provider_application<'a>(
    state: &'a RtcProductState,
    tenant_id: &str,
    organization_id: Option<&str>,
    provider_application_id: &str,
) -> Result<&'a RtcProviderApplication, RtcProductError> {
    state
        .provider_applications
        .get(provider_application_id)
        .filter(|application| {
            application.tenant_id == tenant_id
                && organization_matches(&application.organization_id, organization_id)
                && application.deleted_at.is_none()
        })
        .ok_or_else(|| {
            RtcProductError::NotFound(format!(
                "RTC provider application not found: {provider_application_id}"
            ))
        })
}

fn provider_profile_matches_scope(
    profile: &RtcProviderProfile,
    tenant_id: &str,
    organization_id: &str,
) -> bool {
    profile.tenant_id == tenant_id && profile.organization_id == organization_id
}

fn provider_profile_is_selectable(profile: &RtcProviderProfile) -> bool {
    profile.status == RtcProviderProfileStatus::Active && profile.deleted_at.is_none()
}

fn provider_profile_scope_is_active(state: &RtcProductState, profile: &RtcProviderProfile) -> bool {
    let Some(application_id) = profile.provider_application_id.as_deref() else {
        return true;
    };
    let Some(application) = state.provider_applications.get(application_id) else {
        return false;
    };
    if application.deleted_at.is_some()
        || application.status != RtcProviderApplicationStatus::Active
    {
        return false;
    }
    let Some(account) = state
        .provider_accounts
        .get(application.provider_account_id.as_str())
    else {
        return false;
    };
    account.deleted_at.is_none() && account.status == RtcProviderAccountStatus::Active
}

fn ensure_selectable_provider_profile(
    profile: &RtcProviderProfile,
    tenant_id: &str,
    organization_id: &str,
    provider: Option<&str>,
    credential_signing_ready: Option<bool>,
) -> Result<(), RtcProductError> {
    if !provider_profile_matches_scope(profile, tenant_id, organization_id) {
        return Err(RtcProductError::NotFound(format!(
            "RTC provider profile not found: {}",
            profile.id
        )));
    }
    if let Some(provider) = provider
        && profile.provider != provider
    {
        return Err(RtcProductError::BadRequest(format!(
            "RTC provider profile {} belongs to provider {}, not {}",
            profile.id, profile.provider, provider
        )));
    }
    if !provider_profile_is_selectable(profile) {
        return Err(RtcProductError::Unavailable(format!(
            "RTC provider profile is not active: {}",
            profile.id
        )));
    }
    if let Some(ready) = credential_signing_ready
        && !ready
        && !rtc_allows_development_provider_placeholders()
    {
        return Err(RtcProductError::Unavailable(format!(
            "RTC provider profile {} requires signed provider credentials for provider {}",
            profile.id, profile.provider
        )));
    }
    Ok(())
}

fn scoped_provider_profile<'a>(
    state: &'a RtcProductState,
    tenant_id: &str,
    organization_id: &str,
    provider_profile_id: &str,
) -> Result<&'a RtcProviderProfile, RtcProductError> {
    state
        .provider_profiles
        .get(provider_profile_id)
        .filter(|profile| {
            provider_profile_matches_scope(profile, tenant_id, organization_id)
                && profile.deleted_at.is_none()
        })
        .ok_or_else(|| {
            RtcProductError::NotFound(format!(
                "RTC provider profile not found: {provider_profile_id}"
            ))
        })
}

fn provider_profile_by_id<'a>(
    state: &'a RtcProductState,
    provider_profile_id: &str,
) -> Result<&'a RtcProviderProfile, RtcProductError> {
    state
        .provider_profiles
        .get(provider_profile_id)
        .filter(|profile| profile.deleted_at.is_none())
        .ok_or_else(|| {
            RtcProductError::BadRequest(format!(
                "RTC provider webhook references unknown provider profile: {provider_profile_id}"
            ))
        })
}

fn ensure_session_provider_binding<'a>(
    state: &'a RtcProductState,
    session: &RtcMediaSession,
    provider: &str,
    provider_profile_id: Option<&str>,
) -> Result<&'a RtcProviderProfile, RtcProductError> {
    let session_provider_profile_id = session.provider_profile_id.as_deref().ok_or_else(|| {
        RtcProductError::Unavailable(format!(
            "RTC media session has no provider profile binding: {}",
            session.id
        ))
    })?;
    if let Some(provider_profile_id) = provider_profile_id
        && provider_profile_id != session_provider_profile_id
    {
        return Err(RtcProductError::BadRequest(format!(
            "RTC provider profile {provider_profile_id} does not own media session {}",
            session.id
        )));
    }

    let profile = state
        .provider_profiles
        .get(session_provider_profile_id)
        .filter(|profile| profile.deleted_at.is_none())
        .ok_or_else(|| {
            RtcProductError::Unavailable(format!(
                "RTC media session provider profile is not configured: {session_provider_profile_id}"
            ))
        })?;
    if profile.provider != provider {
        return Err(RtcProductError::BadRequest(format!(
            "RTC media session {} belongs to provider {}, not {}",
            session.id, profile.provider, provider
        )));
    }
    Ok(profile)
}

fn provider_session_id_matches_session(
    session: &RtcMediaSession,
    provider_session_id: &str,
    provider: &str,
) -> bool {
    if session.provider_session_id.as_deref() == Some(provider_session_id) {
        return true;
    }
    if provider_session_id == session.id {
        return true;
    }
    provider_session_id
        .split_once(':')
        .is_some_and(|(provider_key, rtc_session_id)| {
            provider_key == provider && rtc_session_id == session.id
        })
}

fn resolve_session_by_provider_session_id<'a>(
    state: &'a RtcProductState,
    provider_session_id: &str,
    provider: &str,
) -> Option<&'a RtcMediaSession> {
    state
        .sessions
        .values()
        .find(|session| provider_session_id_matches_session(session, provider_session_id, provider))
}

fn validate_provider_query_result_binding(
    state: &RtcProductState,
    tenant_id: &str,
    organization_id: &str,
    result: &RtcProviderQueryResult,
) -> Result<(), RtcProductError> {
    let provider_profile_id = result.provider_profile_id.as_deref().ok_or_else(|| {
        RtcProductError::BadRequest(
            "RTC provider query result requires provider profile id".to_string(),
        )
    })?;
    let profile = scoped_provider_profile(state, tenant_id, organization_id, provider_profile_id)?;
    if profile.provider != result.provider {
        return Err(RtcProductError::BadRequest(format!(
            "RTC provider query profile {} belongs to provider {}, not {}",
            profile.id, profile.provider, result.provider
        )));
    }

    if let Some(media_session_id) = result.rtc_session_id.as_deref() {
        let session = state
            .sessions
            .get(media_session_id)
            .filter(|session| {
                session.tenant_id == tenant_id && session.organization_id == organization_id
            })
            .ok_or_else(|| {
                RtcProductError::NotFound(format!(
                    "RTC media session not found: {media_session_id}"
                ))
            })?;
        ensure_session_provider_binding(
            state,
            session,
            result.provider.as_str(),
            result.provider_profile_id.as_deref(),
        )?;
        if let Some(room_id) = result.room_id.as_deref()
            && room_id != session.room_id
        {
            return Err(RtcProductError::BadRequest(format!(
                "RTC provider query room {room_id} does not match media session room {}",
                session.room_id
            )));
        }
        if let Some(provider_session_id) = result.provider_session_id.as_deref()
            && !provider_session_id_matches_session(
                session,
                provider_session_id,
                result.provider.as_str(),
            )
        {
            return Err(RtcProductError::BadRequest(format!(
                "RTC provider query session {provider_session_id} does not match media session {}",
                session.id
            )));
        }
        return Ok(());
    }

    if let Some(room_id) = result.room_id.as_deref() {
        state
            .rooms
            .get(room_id)
            .filter(|room| room.tenant_id == tenant_id && room.organization_id == organization_id)
            .ok_or_else(|| RtcProductError::NotFound(format!("RTC room not found: {room_id}")))?;
    }
    if let Some(provider_session_id) = result.provider_session_id.as_deref()
        && let Some((provider_key, _)) = provider_session_id.split_once(':')
        && provider_key != result.provider
    {
        return Err(RtcProductError::BadRequest(format!(
            "RTC provider query session {provider_session_id} belongs to provider {provider_key}, not {}",
            result.provider
        )));
    }

    Ok(())
}

fn normalize_provider_query_result(
    result: &mut RtcProviderQueryResult,
    request: &RtcProviderQueryRequest,
) -> Result<(), RtcBackendApiError> {
    if result.provider != request.provider {
        return Err(RtcBackendApiError::BadRequest(format!(
            "RTC provider query returned provider {}, not {}",
            result.provider, request.provider
        )));
    }
    if result.query_kind != request.query_kind {
        return Err(RtcBackendApiError::BadRequest(
            "RTC provider query returned a different query kind".to_string(),
        ));
    }
    if let Some(provider_profile_id) = request.provider_profile_id.as_deref() {
        if let Some(result_provider_profile_id) = result.provider_profile_id.as_deref()
            && result_provider_profile_id != provider_profile_id
        {
            return Err(RtcBackendApiError::BadRequest(format!(
                "RTC provider query returned provider profile {result_provider_profile_id}, not {provider_profile_id}"
            )));
        }
        result.provider_profile_id = Some(provider_profile_id.to_string());
    }
    if let Some(rtc_session_id) = request.rtc_session_id.as_deref() {
        if let Some(result_rtc_session_id) = result.rtc_session_id.as_deref()
            && result_rtc_session_id != rtc_session_id
        {
            return Err(RtcBackendApiError::BadRequest(format!(
                "RTC provider query returned media session {result_rtc_session_id}, not {rtc_session_id}"
            )));
        }
        result.rtc_session_id = Some(rtc_session_id.to_string());
    }
    if let Some(room_id) = request.room_id.as_deref() {
        if let Some(result_room_id) = result.room_id.as_deref()
            && result_room_id != room_id
        {
            return Err(RtcBackendApiError::BadRequest(format!(
                "RTC provider query returned room {result_room_id}, not {room_id}"
            )));
        }
        result.room_id = Some(room_id.to_string());
    }
    if result.provider_session_id.is_none() {
        result.provider_session_id = request.provider_session_id.clone();
    }
    Ok(())
}

fn select_scoped_provider_profile<'a, F>(
    state: &'a RtcProductState,
    tenant_id: &str,
    organization_id: &str,
    provider: Option<&str>,
    default_provider: Option<&str>,
    signing_ready: F,
) -> Result<&'a RtcProviderProfile, RtcProductError>
where
    F: Fn(&RtcProviderProfile) -> bool,
{
    let mut candidates = state
        .provider_profiles
        .values()
        .filter(|profile| provider_profile_matches_scope(profile, tenant_id, organization_id))
        .filter(|profile| provider_profile_is_selectable(profile))
        .filter(|profile| provider_profile_scope_is_active(state, profile))
        .filter(|profile| signing_ready(profile))
        .filter(|profile| provider.map_or(true, |provider| profile.provider == provider))
        .collect::<Vec<_>>();
    if candidates.is_empty() {
        let provider_detail = provider
            .map(|provider| format!(" for provider {provider}"))
            .unwrap_or_default();
        return Err(RtcProductError::Unavailable(format!(
            "No active RTC provider profile is configured for tenant {tenant_id} organization {organization_id}{provider_detail}"
        )));
    }

    candidates.sort_by(|left, right| {
        right
            .is_default
            .cmp(&left.is_default)
            .then_with(|| {
                let left_matches_default = default_provider == Some(left.provider.as_str());
                let right_matches_default = default_provider == Some(right.provider.as_str());
                right_matches_default.cmp(&left_matches_default)
            })
            .then_with(|| left.priority.cmp(&right.priority))
            .then_with(|| left.provider.cmp(&right.provider))
            .then_with(|| left.code.cmp(&right.code))
            .then_with(|| left.id.cmp(&right.id))
    });
    Ok(candidates[0])
}

fn select_scoped_provider_profile_by_region_route<'a, F>(
    state: &'a RtcProductState,
    tenant_id: &str,
    organization_id: &str,
    provider: Option<&str>,
    region: &str,
    signing_ready: F,
) -> Result<Option<&'a RtcProviderProfile>, RtcProductError>
where
    F: Fn(&RtcProviderProfile) -> bool,
{
    let region = region.trim();
    if region.is_empty() {
        return Ok(None);
    }

    let mut candidates = state
        .provider_routes
        .values()
        .filter(|route| route.tenant_id == tenant_id && route.organization_id == organization_id)
        .filter(|route| route.status == RtcProviderRouteStatus::Active)
        .filter(|route| route.route_type == RTC_PROVIDER_ROUTE_TYPE_REGION)
        .filter(|route| {
            route
                .region
                .as_deref()
                .map(str::trim)
                .is_some_and(|route_region| route_region == region)
        })
        .filter_map(|route| {
            state
                .provider_profiles
                .get(route.provider_profile_id.as_str())
                .map(|profile| (route, profile))
        })
        .filter(|(_, profile)| {
            provider_profile_matches_scope(profile, tenant_id, organization_id)
                && provider_profile_is_selectable(profile)
                && provider_profile_scope_is_active(state, profile)
                && signing_ready(profile)
        })
        .filter(|(_, profile)| provider.map_or(true, |provider| profile.provider == provider))
        .collect::<Vec<_>>();

    candidates.sort_by(|(left_route, left_profile), (right_route, right_profile)| {
        left_route
            .priority
            .cmp(&right_route.priority)
            .then_with(|| left_profile.priority.cmp(&right_profile.priority))
            .then_with(|| left_profile.provider.cmp(&right_profile.provider))
            .then_with(|| left_profile.code.cmp(&right_profile.code))
            .then_with(|| left_profile.id.cmp(&right_profile.id))
    });

    Ok(candidates.first().map(|(_, profile)| *profile))
}

fn normalized_optional_filter(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

fn normalized_optional_string(value: Option<&str>) -> Option<String> {
    normalized_optional_filter(value).map(ToOwned::to_owned)
}

fn clear_scoped_default_provider_profiles(
    state: &mut RtcProductState,
    tenant_id: &str,
    organization_id: &str,
    selected_profile_id: &str,
) -> Vec<RtcProviderProfile> {
    let now = utc_now_rfc3339_millis();
    let mut cleared = Vec::new();
    for profile in state.provider_profiles.values_mut() {
        if profile.id != selected_profile_id
            && profile.tenant_id == tenant_id
            && profile.organization_id == organization_id
            && profile.is_default
        {
            profile.is_default = false;
            profile.updated_at = Some(now.clone());
            cleared.push(profile.clone());
        }
    }
    cleared
}

fn parse_media_session_status_filter(
    raw: Option<&str>,
) -> Result<Option<RtcMediaSessionStatus>, String> {
    match raw.map(str::trim).filter(|value| !value.is_empty()) {
        None => Ok(None),
        Some("preparing") => Ok(Some(RtcMediaSessionStatus::Preparing)),
        Some("active") => Ok(Some(RtcMediaSessionStatus::Active)),
        Some("closing") => Ok(Some(RtcMediaSessionStatus::Closing)),
        Some("ended") => Ok(Some(RtcMediaSessionStatus::Ended)),
        Some("failed") => Ok(Some(RtcMediaSessionStatus::Failed)),
        Some(other) => Err(format!("invalid media session status filter: {other}")),
    }
}

fn room_matches_list_filters(room: &RtcRoom, request: &RtcListRequest) -> bool {
    if let Some(status) = request
        .status
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        let room_status = match room.status {
            RtcRoomStatus::Active => "active",
            RtcRoomStatus::Archived => "archived",
            RtcRoomStatus::Disabled => "disabled",
        };
        if room_status != status {
            return false;
        }
    }
    if let Some(owner_user_id) = request
        .owner_user_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        if room.owner_user_id != owner_user_id {
            return false;
        }
    }
    true
}

fn organization_matches(actual: &str, expected: Option<&str>) -> bool {
    let expected_org = expected.unwrap_or("0");
    actual == expected_org
}

fn media_artifact_matches_scope(
    state: &RtcProductState,
    artifact: &RtcMediaArtifact,
    tenant_id: &str,
    organization_id: Option<&str>,
) -> bool {
    artifact.tenant_id == tenant_id
        && state
            .sessions
            .get(artifact.rtc_session_id.as_str())
            .is_some_and(|session| organization_matches(&session.organization_id, organization_id))
}

fn validate_provider_webhook_event_binding(
    state: &RtcProductState,
    event: &RtcProviderWebhookEvent,
    media_session_id: Option<&str>,
) -> Result<Option<String>, RtcProductError> {
    let explicit_profile = if let Some(provider_profile_id) = event.provider_profile_id.as_deref() {
        let profile = provider_profile_by_id(state, provider_profile_id)?;
        if profile.provider != event.provider {
            return Err(RtcProductError::BadRequest(format!(
                "RTC provider webhook profile {} belongs to provider {}, not {}",
                profile.id, profile.provider, event.provider
            )));
        }
        if !provider_profile_is_selectable(profile) {
            return Err(RtcProductError::Unavailable(format!(
                "RTC provider profile is not active: {}",
                profile.id
            )));
        }
        Some(profile.id.clone())
    } else {
        None
    };

    if let Some(media_session_id) = media_session_id {
        let session = state.sessions.get(media_session_id).ok_or_else(|| {
            RtcProductError::NotFound(format!("RTC media session not found: {media_session_id}"))
        })?;
        let profile = ensure_session_provider_binding(
            state,
            session,
            event.provider.as_str(),
            explicit_profile.as_deref(),
        )?;
        if let Some(room_id) = event.room_id.as_deref()
            && room_id != session.room_id
        {
            return Err(RtcProductError::BadRequest(format!(
                "RTC provider webhook room {room_id} does not match media session room {}",
                session.room_id
            )));
        }
        if let Some(provider_session_id) = event.provider_session_id.as_deref()
            && !provider_session_id_matches_session(
                session,
                provider_session_id,
                event.provider.as_str(),
            )
        {
            return Err(RtcProductError::BadRequest(format!(
                "RTC provider webhook session {provider_session_id} does not match media session {}",
                session.id
            )));
        }
        return Ok(Some(profile.id.clone()));
    }

    if let Some(room_id) = event.room_id.as_deref()
        && let Some(room) = state.rooms.get(room_id)
        && let Some(provider_profile_id) = explicit_profile.as_deref()
    {
        let profile = provider_profile_by_id(state, provider_profile_id)?;
        if profile.tenant_id != room.tenant_id || profile.organization_id != room.organization_id {
            return Err(RtcProductError::BadRequest(
                "RTC provider webhook room scope does not match provider profile".to_string(),
            ));
        }
    }

    Ok(explicit_profile)
}

fn session_matches_provider_event(
    state: &RtcProductState,
    session: &RtcMediaSession,
    event: &RtcProviderWebhookEvent,
) -> bool {
    ensure_session_provider_binding(
        state,
        session,
        event.provider.as_str(),
        event.provider_profile_id.as_deref(),
    )
    .is_ok()
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct RtcWebhookEventScope {
    tenant_id: String,
    organization_id: String,
}

impl RtcWebhookEventScope {
    fn from_profile(profile: &RtcProviderProfile) -> Self {
        Self {
            tenant_id: profile.tenant_id.clone(),
            organization_id: profile.organization_id.clone(),
        }
    }

    fn from_room(room: &RtcRoom) -> Self {
        Self {
            tenant_id: room.tenant_id.clone(),
            organization_id: room.organization_id.clone(),
        }
    }

    fn from_session(session: &RtcMediaSession) -> Self {
        Self {
            tenant_id: session.tenant_id.clone(),
            organization_id: session.organization_id.clone(),
        }
    }
}

fn resolve_webhook_media_session_id(
    state: &RtcProductState,
    event: &RtcProviderWebhookEvent,
) -> Option<String> {
    if let Some(rtc_session_id) = &event.rtc_session_id {
        if let Some(session) = state.sessions.get(rtc_session_id.as_str())
            && session_matches_provider_event(state, session, event)
        {
            return Some(rtc_session_id.clone());
        }
        if let Some(session) = state.sessions.values().find(|session| {
            session.provider_session_id.as_deref() == Some(rtc_session_id.as_str())
                && session_matches_provider_event(state, session, event)
        }) {
            return Some(session.id.clone());
        }
    }

    if let Some(provider_session_id) = &event.provider_session_id {
        if let Some(session) = state.sessions.values().find(|session| {
            session.provider_session_id.as_deref() == Some(provider_session_id.as_str())
                && session_matches_provider_event(state, session, event)
        }) {
            return Some(session.id.clone());
        }
        if let Some((provider, rtc_session_id)) = provider_session_id.split_once(':')
            && provider == event.provider
            && let Some(session) = state.sessions.get(rtc_session_id)
            && session_matches_provider_event(state, session, event)
        {
            return Some(rtc_session_id.to_string());
        }
    }

    if let Some(room_id) = &event.room_id {
        let active_sessions = state
            .sessions
            .values()
            .filter(|session| {
                session.room_id == *room_id
                    && session.status == RtcMediaSessionStatus::Active
                    && session_matches_provider_event(state, session, event)
            })
            .take(2)
            .collect::<Vec<_>>();
        if active_sessions.len() == 1 {
            return Some(active_sessions[0].id.clone());
        }
    }

    event.rtc_session_id.clone().or_else(|| {
        event
            .provider_session_id
            .as_deref()
            .and_then(|provider_session_id| {
                provider_session_id
                    .split_once(':')
                    .and_then(|(provider, rtc_session_id)| {
                        (provider == event.provider).then(|| rtc_session_id.to_string())
                    })
            })
    })
}

fn resolve_webhook_event_scope(
    state: &RtcProductState,
    event: &RtcProviderWebhookEvent,
    media_session_id: Option<&str>,
) -> Result<RtcWebhookEventScope, RtcProductError> {
    let mut scope = None;

    if let Some(provider_profile_id) = &event.provider_profile_id {
        let profile = state
            .provider_profiles
            .get(provider_profile_id.as_str())
            .ok_or_else(|| {
                RtcProductError::BadRequest(format!(
                    "RTC provider webhook references unknown provider profile: {provider_profile_id}"
                ))
            })?;
        merge_webhook_scope(&mut scope, RtcWebhookEventScope::from_profile(profile))?;
    }

    if let Some(media_session_id) = media_session_id
        && let Some(session) = state.sessions.get(media_session_id)
    {
        merge_webhook_scope(&mut scope, RtcWebhookEventScope::from_session(session))?;
    }

    if let Some(room_id) = &event.room_id
        && let Some(room) = state.rooms.get(room_id.as_str())
    {
        merge_webhook_scope(&mut scope, RtcWebhookEventScope::from_room(room))?;
    }

    scope.ok_or_else(|| {
        RtcProductError::BadRequest(
            "RTC provider webhook cannot be scoped to a tenant and organization".to_string(),
        )
    })
}

fn merge_webhook_scope(
    current: &mut Option<RtcWebhookEventScope>,
    next: RtcWebhookEventScope,
) -> Result<(), RtcProductError> {
    if let Some(current) = current
        && current != &next
    {
        return Err(RtcProductError::BadRequest(
            "RTC provider webhook scope mismatch".to_string(),
        ));
    }
    *current = Some(next);
    Ok(())
}

fn profile_from_descriptor(
    tenant_id: &str,
    organization_id: &str,
    descriptor: sdkwork_communication_rtc_service::ProviderPluginDescriptor,
) -> RtcProviderProfile {
    let now = utc_now_rfc3339_millis();
    let capabilities = RtcProviderCapabilitySnapshot::from_plugin_descriptor(&descriptor);
    RtcProviderProfile {
        id: profile_id(
            tenant_id,
            organization_id,
            &descriptor.provider_kind,
            "default",
        ),
        tenant_id: tenant_id.to_string(),
        organization_id: organization_id.to_string(),
        provider: descriptor.provider_kind.clone(),
        code: "default".to_string(),
        name: descriptor.display_name,
        status: RtcProviderProfileStatus::Active,
        is_default: descriptor.default_selected,
        priority: if descriptor.default_selected { 0 } else { 100 },
        environment: "runtime".to_string(),
        region: None,
        provider_application_id: None,
        provider_app_id: None,
        endpoint: None,
        credential_ref: None,
        credential_fingerprint: None,
        webhook_secret_ref: descriptor
            .required_capabilities
            .iter()
            .any(|item| item == "provider.webhook")
            .then(|| format!("secret://rtc/{}/webhook", descriptor.provider_kind)),
        webhook_secret_fingerprint: None,
        capabilities,
        config_snapshot: serde_json::json!({
            "source": "registered_provider_plugin",
            "configSchemaRef": descriptor.config_schema_ref,
        }),
        health_status: RtcProviderHealthStatus::Unknown,
        last_verified_at: None,
        last_verification_latency_ms: None,
        last_verification_error: None,
        created_by: None,
        updated_by: None,
        created_at: Some(now.clone()),
        updated_at: Some(now),
        version: "0".to_string(),
        deleted_at: None,
        deleted_by: None,
    }
}

fn health_status_from_snapshot(snapshot: &ProviderHealthSnapshot) -> RtcProviderHealthStatus {
    match snapshot.status.as_str() {
        "healthy" => RtcProviderHealthStatus::Healthy,
        "degraded" => RtcProviderHealthStatus::Degraded,
        "unhealthy" => RtcProviderHealthStatus::Unhealthy,
        _ => RtcProviderHealthStatus::Unknown,
    }
}

fn build_provider_profile_verify_checks(
    profile: &RtcProviderProfile,
    health: &ProviderHealthSnapshot,
    query_kind: &RtcProviderProfileVerifyKind,
    secret_resolver: &dyn crate::secret_resolver::RtcSecretResolver,
) -> Vec<RtcProviderProfileVerifyCheck> {
    let mut checks = vec![provider_profile_verify_check(
        "provider_health",
        match health_status_from_snapshot(health) {
            RtcProviderHealthStatus::Healthy => RtcProviderProfileVerifyCheckStatus::Passed,
            RtcProviderHealthStatus::Unhealthy => RtcProviderProfileVerifyCheckStatus::Failed,
            RtcProviderHealthStatus::Degraded | RtcProviderHealthStatus::Unknown => {
                RtcProviderProfileVerifyCheckStatus::Warning
            }
        },
        Some(health.status.clone()),
    )];

    if matches!(
        query_kind,
        RtcProviderProfileVerifyKind::Credential | RtcProviderProfileVerifyKind::Full
    ) {
        let credential_ref = profile
            .credential_ref
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty());
        let credential_configured =
            credential_ref.is_some() && non_empty_optional(profile.provider_app_id.as_deref());
        let credential_resolved = credential_ref
            .and_then(|credential_ref| {
                secret_resolver
                    .resolve_secret_scoped(
                        profile.tenant_id.as_str(),
                        profile.organization_id.as_str(),
                        credential_ref,
                    )
                    .ok()
            })
            .is_some_and(|secret| !secret.trim().is_empty());
        let credential_ready = credential_configured && credential_resolved;
        checks.push(provider_profile_verify_check(
            "credential_reference",
            if credential_ready {
                RtcProviderProfileVerifyCheckStatus::Passed
            } else {
                RtcProviderProfileVerifyCheckStatus::Failed
            },
            Some(if credential_ready {
                "credentialRef and providerAppId are configured and the provider secret is available"
                    .to_string()
            } else if credential_configured {
                "providerAppId and credentialRef are configured but the provider secret is not available; enter the provider secret in the admin console"
                    .to_string()
            } else {
                "credentialRef and providerAppId are required for RTC provider credentials"
                    .to_string()
            }),
        ));
    }

    if matches!(
        query_kind,
        RtcProviderProfileVerifyKind::Webhook | RtcProviderProfileVerifyKind::Full
    ) {
        let webhook_secret_ref = profile
            .webhook_secret_ref
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty());
        let livekit_fallback_ref = (profile.provider == "livekit")
            .then(|| {
                profile
                    .credential_ref
                    .as_deref()
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
            })
            .flatten();
        let webhook_secret_configured =
            webhook_secret_ref.is_some() || livekit_fallback_ref.is_some();
        let webhook_secret_resolved = webhook_secret_ref
            .and_then(|secret_ref| {
                secret_resolver
                    .resolve_secret_scoped(
                        profile.tenant_id.as_str(),
                        profile.organization_id.as_str(),
                        secret_ref,
                    )
                    .ok()
            })
            .filter(|secret| !secret.trim().is_empty())
            .or_else(|| {
                livekit_fallback_ref.and_then(|secret_ref| {
                    secret_resolver
                        .resolve_secret_scoped(
                            profile.tenant_id.as_str(),
                            profile.organization_id.as_str(),
                            secret_ref,
                        )
                        .ok()
                        .filter(|secret| !secret.trim().is_empty())
                })
            })
            .is_some();
        let webhook_ready =
            profile.capabilities.webhook && webhook_secret_configured && webhook_secret_resolved;
        checks.push(provider_profile_verify_check(
            "webhook_secret",
            if webhook_ready {
                RtcProviderProfileVerifyCheckStatus::Passed
            } else {
                RtcProviderProfileVerifyCheckStatus::Failed
            },
            Some(if webhook_ready {
                "webhookSecretRef is configured, the webhook secret is available and webhook capability is enabled"
                    .to_string()
            } else if profile.capabilities.webhook && webhook_secret_ref.is_some() {
                "webhookSecretRef is configured but the webhook secret is not available; enter the webhook secret in the admin console"
                    .to_string()
            } else {
                "webhookSecretRef and webhook capability are required for provider callbacks"
                    .to_string()
            }),
        ));
    }

    if matches!(
        query_kind,
        RtcProviderProfileVerifyKind::ActiveQuery | RtcProviderProfileVerifyKind::Full
    ) {
        checks.push(provider_profile_verify_check(
            "active_query_capability",
            if profile.capabilities.active_query {
                RtcProviderProfileVerifyCheckStatus::Passed
            } else {
                RtcProviderProfileVerifyCheckStatus::Failed
            },
            Some(if profile.capabilities.active_query {
                "active provider query capability is enabled".to_string()
            } else {
                "active provider query capability is required for reconciliation".to_string()
            }),
        ));
    }

    if matches!(
        query_kind,
        RtcProviderProfileVerifyKind::Recording | RtcProviderProfileVerifyKind::Full
    ) {
        checks.push(provider_profile_verify_check(
            "recording_capability",
            if profile.capabilities.recording {
                RtcProviderProfileVerifyCheckStatus::Passed
            } else {
                RtcProviderProfileVerifyCheckStatus::Failed
            },
            Some(if profile.capabilities.recording {
                "recording capability is enabled".to_string()
            } else {
                "recording capability is required for RTC recording artifacts".to_string()
            }),
        ));
    }

    checks
}

fn provider_profile_status_from_checks(
    checks: &[RtcProviderProfileVerifyCheck],
) -> RtcProviderHealthStatus {
    if checks
        .iter()
        .any(|check| check.status == RtcProviderProfileVerifyCheckStatus::Failed)
    {
        return RtcProviderHealthStatus::Unhealthy;
    }
    if checks.iter().any(|check| {
        matches!(
            check.status,
            RtcProviderProfileVerifyCheckStatus::Warning
                | RtcProviderProfileVerifyCheckStatus::Skipped
        )
    }) {
        return RtcProviderHealthStatus::Degraded;
    }
    RtcProviderHealthStatus::Healthy
}

fn provider_profile_verification_error(
    checks: &[RtcProviderProfileVerifyCheck],
    status: &RtcProviderHealthStatus,
) -> Option<String> {
    if *status == RtcProviderHealthStatus::Healthy {
        return None;
    }

    let details = checks
        .iter()
        .filter(|check| check.status != RtcProviderProfileVerifyCheckStatus::Passed)
        .map(|check| {
            let label = provider_profile_verify_check_status_label(&check.status);
            match check
                .detail
                .as_deref()
                .filter(|detail| !detail.trim().is_empty())
            {
                Some(detail) => format!("{} {label}: {detail}", check.name),
                None => format!("{} {label}", check.name),
            }
        })
        .collect::<Vec<_>>();

    if details.is_empty() {
        None
    } else {
        Some(truncate_provider_verification_error(details.join("; ")))
    }
}

fn provider_profile_verify_check_status_label(
    status: &RtcProviderProfileVerifyCheckStatus,
) -> &'static str {
    match status {
        RtcProviderProfileVerifyCheckStatus::Passed => "passed",
        RtcProviderProfileVerifyCheckStatus::Warning => "warning",
        RtcProviderProfileVerifyCheckStatus::Failed => "failed",
        RtcProviderProfileVerifyCheckStatus::Skipped => "skipped",
    }
}

fn elapsed_millis_u32(started_at: Instant) -> u32 {
    started_at.elapsed().as_millis().min(u128::from(u32::MAX)) as u32
}

fn truncate_provider_verification_error(value: String) -> String {
    const MAX_PROVIDER_VERIFICATION_ERROR_LEN: usize = 1000;
    if value.len() <= MAX_PROVIDER_VERIFICATION_ERROR_LEN {
        return value;
    }

    let mut boundary = MAX_PROVIDER_VERIFICATION_ERROR_LEN;
    while !value.is_char_boundary(boundary) {
        boundary -= 1;
    }
    let mut truncated = value;
    truncated.truncate(boundary);
    truncated
}

fn provider_profile_verify_check(
    name: impl Into<String>,
    status: RtcProviderProfileVerifyCheckStatus,
    detail: Option<String>,
) -> RtcProviderProfileVerifyCheck {
    RtcProviderProfileVerifyCheck {
        name: name.into(),
        status,
        detail,
    }
}

fn non_empty_optional(value: Option<&str>) -> bool {
    value.map(str::trim).is_some_and(|value| !value.is_empty())
}

const MIN_PROVIDER_CREDENTIAL_TTL_SECONDS: u32 = 300;
const MAX_PROVIDER_CREDENTIAL_TTL_SECONDS: u32 = 86_400;

fn credential_ttl_from_config_snapshot(config_snapshot: &serde_json::Value) -> Option<u32> {
    config_snapshot
        .get("credentialTtlSeconds")
        .or_else(|| config_snapshot.get("credential_ttl_seconds"))
        .and_then(|value| {
            value.as_u64().or_else(|| {
                value
                    .as_i64()
                    .and_then(|seconds| u64::try_from(seconds).ok())
            })
        })
        .and_then(|seconds| u32::try_from(seconds).ok())
        .filter(|seconds| *seconds > 0)
        .map(|seconds| {
            seconds.clamp(
                MIN_PROVIDER_CREDENTIAL_TTL_SECONDS,
                MAX_PROVIDER_CREDENTIAL_TTL_SECONDS,
            )
        })
}

fn provider_runtime_overrides(
    state: &RtcProductState,
    profile: &RtcProviderProfile,
) -> RtcParticipantCredentialContext {
    let application = profile
        .provider_application_id
        .as_deref()
        .and_then(|application_id| state.provider_applications.get(application_id))
        .filter(|application| application.deleted_at.is_none());
    let access_endpoint = normalized_optional_string(profile.endpoint.as_deref()).or_else(|| {
        application.and_then(|application| {
            normalized_optional_string(application.access_endpoint.as_deref())
        })
    });
    let region = normalized_optional_string(profile.region.as_deref()).or_else(|| {
        application
            .and_then(|application| normalized_optional_string(application.region.as_deref()))
    });
    RtcParticipantCredentialContext {
        access_endpoint,
        api_endpoint: application.and_then(|application| {
            normalized_optional_string(application.api_endpoint.as_deref())
        }),
        api_host: application
            .and_then(|application| normalized_optional_string(application.api_host.as_deref())),
        api_version: application
            .and_then(|application| normalized_optional_string(application.api_version.as_deref())),
        region,
        ..RtcParticipantCredentialContext::default()
    }
}

fn build_participant_credential_context(
    state: &RtcProductState,
    profile: Option<&RtcProviderProfile>,
    secret_resolver: &dyn crate::secret_resolver::RtcSecretResolver,
) -> Result<Option<RtcParticipantCredentialContext>, RtcProductError> {
    let Some(profile) = profile else {
        return Ok(None);
    };

    let signing_secret = profile
        .credential_ref
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .map(|credential_ref| {
            secret_resolver
                .resolve_secret_scoped(
                    profile.tenant_id.as_str(),
                    profile.organization_id.as_str(),
                    credential_ref,
                )
                .map_err(|error| {
                    RtcProductError::Unavailable(format!(
                        "unable to resolve provider credential ref: {}",
                        error.message
                    ))
                })
        })
        .transpose()?;

    let overrides = provider_runtime_overrides(state, profile);
    let context = RtcParticipantCredentialContext {
        provider_app_id: profile.provider_app_id.clone(),
        room_id: None,
        signing_secret,
        credential_ttl_seconds: credential_ttl_from_config_snapshot(&profile.config_snapshot),
        api_credential_id: None,
        api_credential_secret: None,
        access_endpoint: overrides.access_endpoint,
        api_endpoint: overrides.api_endpoint,
        api_host: overrides.api_host,
        api_version: overrides.api_version,
        region: overrides.region,
    };

    if context.provider_app_id.is_none()
        && context.signing_secret.is_none()
        && context.credential_ttl_seconds.is_none()
        && context.access_endpoint.is_none()
        && context.api_endpoint.is_none()
        && context.api_host.is_none()
        && context.api_version.is_none()
        && context.region.is_none()
    {
        Ok(None)
    } else {
        Ok(Some(context))
    }
}

/// Loads the runtime credential context for an active provider query: the
/// profile-bound participant token credentials plus the cloud OpenAPI
/// credential role (`open_api_signing` for Volcengine, `cloud_api_signing` for
/// Tencent, Agora, and Aliyun). Both secret fields of the role are resolved
/// from the runtime scope.
fn build_provider_query_credential_context(
    state: &RtcProductState,
    tenant_id: &str,
    organization_id: &str,
    provider_profile_id: Option<&str>,
    secret_resolver: &dyn crate::secret_resolver::RtcSecretResolver,
) -> Result<Option<RtcParticipantCredentialContext>, RtcBackendApiError> {
    let Some(provider_profile_id) = provider_profile_id else {
        return Ok(None);
    };
    let profile = state
        .provider_profiles
        .get(provider_profile_id)
        .filter(|profile| {
            profile.tenant_id == tenant_id
                && organization_id_matches(profile.organization_id.as_str(), Some(organization_id))
                && profile.deleted_at.is_none()
        });
    let Some(profile) = profile else {
        return Ok(None);
    };
    let overrides = provider_runtime_overrides(state, profile);
    let mut context = Some(RtcParticipantCredentialContext {
        provider_app_id: profile.provider_app_id.clone(),
        room_id: None,
        signing_secret: profile
            .credential_ref
            .as_deref()
            .filter(|value| !value.trim().is_empty())
            .and_then(|credential_ref| {
                secret_resolver
                    .resolve_secret_scoped(
                        profile.tenant_id.as_str(),
                        profile.organization_id.as_str(),
                        credential_ref,
                    )
                    .ok()
            })
            .filter(|value| !value.trim().is_empty()),
        credential_ttl_seconds: credential_ttl_from_config_snapshot(&profile.config_snapshot),
        api_credential_id: None,
        api_credential_secret: None,
        access_endpoint: overrides.access_endpoint,
        api_endpoint: overrides.api_endpoint,
        api_host: overrides.api_host,
        api_version: overrides.api_version,
        region: overrides.region,
    });

    let api_role = match profile.provider.as_str() {
        "volcengine" => Some(RtcProviderCredentialRole::OpenApiSigning),
        "tencent" | "agora" | "aliyun" => Some(RtcProviderCredentialRole::CloudApiSigning),
        _ => None,
    };
    if let (Some(api_role), Some(application_id)) =
        (api_role, profile.provider_application_id.as_deref())
    {
        let credential = state.provider_credentials.values().find(|credential| {
            credential.tenant_id == profile.tenant_id
                && credential.organization_id == profile.organization_id
                && credential.provider_application_id == application_id
                && credential.provider == profile.provider
                && credential.credential_role == api_role
                && credential.is_active()
        });
        if let Some(credential) = credential {
            let api_credential_id = secret_resolver
                .resolve_secret_scoped(
                    credential.tenant_id.as_str(),
                    credential.organization_id.as_str(),
                    credential.credential_ref.as_str(),
                )
                .ok()
                .filter(|value| !value.trim().is_empty());
            let api_credential_secret = provider_credential_secondary_ref(
                &credential.provider,
                &credential.credential_role,
            )
            .and_then(|secondary_ref| {
                secret_resolver
                    .resolve_secret_scoped(
                        credential.tenant_id.as_str(),
                        credential.organization_id.as_str(),
                        secondary_ref.as_str(),
                    )
                    .ok()
            })
            .filter(|value| !value.trim().is_empty());
            if api_credential_id.is_some() && api_credential_secret.is_some() {
                let context = context.get_or_insert_with(RtcParticipantCredentialContext::default);
                context.api_credential_id = api_credential_id;
                context.api_credential_secret = api_credential_secret;
            }
        }
    }
    Ok(context)
}

fn organization_id_matches(stored: &str, requested: Option<&str>) -> bool {
    match requested.map(str::trim).filter(|value| !value.is_empty()) {
        Some(requested) => stored == requested,
        None => true,
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct RtcMediaSessionIdempotencyCacheEntry {
    media_session_id: String,
    payload_hash: String,
}

fn new_media_session_id() -> String {
    format!("session-{}", uuid::Uuid::new_v4())
}

fn media_session_create_idempotency_payload_for_request(
    request: &RtcCreateAppMediaSessionRequest,
) -> String {
    let media_mode = serde_json::to_value(&request.media_mode)
        .ok()
        .and_then(|value| value.as_str().map(str::to_string))
        .unwrap_or_else(|| format!("{:?}", request.media_mode));
    let metadata_json = serde_json::to_string(&request.metadata).unwrap_or_else(|_| "{}".into());
    media_session_create_idempotency_payload_hash(
        request.room_id.as_str(),
        media_mode.as_str(),
        request.provider_profile_id.as_deref(),
        request.provider.as_deref(),
        request.region.as_deref(),
        request.recording_requested,
        metadata_json.as_str(),
    )
}

fn ensure_idempotent_media_session_create_payload_matches(
    stored_hash: &str,
    incoming_hash: &str,
    idempotency_key: &str,
) -> Result<(), RtcProductError> {
    if stored_hash.is_empty() || incoming_hash.is_empty() || stored_hash == incoming_hash {
        return Ok(());
    }
    Err(RtcProductError::Conflict(format!(
        "Idempotency-Key `{idempotency_key}` was reused with a different media session create payload"
    )))
}

fn media_session_idempotency_key(
    tenant_id: &str,
    organization_id: &str,
    idempotency_key: &str,
) -> String {
    format!("{tenant_id}:{organization_id}:{idempotency_key}")
}

fn participant_credential_idempotency_cache_key(
    tenant_id: &str,
    organization_id: &str,
    idempotency_key: &str,
) -> String {
    format!("credential:{tenant_id}:{organization_id}:{idempotency_key}")
}

fn ensure_participant_credential_idempotency_matches(
    credential: &RtcParticipantCredential,
    tenant_id: &str,
    media_session_id: &str,
    participant_id: &str,
    idempotency_key: &str,
) -> Result<(), RtcAppApiError> {
    if credential.tenant_id == tenant_id
        && credential.rtc_session_id == media_session_id
        && credential.participant_id == participant_id
    {
        return Ok(());
    }
    Err(RtcAppApiError::Conflict(format!(
        "RTC participant credential idempotency key `{idempotency_key}` is already in use with a different request payload"
    )))
}

fn participant_credential_idempotency_response_json(
    credential: &RtcParticipantCredential,
) -> String {
    serde_json::to_string(credential).unwrap_or_default()
}

fn participant_credential_from_idempotency_response(
    response_json: &str,
) -> Option<RtcParticipantCredential> {
    let trimmed = response_json.trim();
    if trimmed.is_empty() {
        return None;
    }
    serde_json::from_str(trimmed).ok()
}

fn quality_sample_from_webhook_record(
    record: &RtcProviderWebhookEventRecord,
    media_session_id: &str,
) -> RtcQualitySample {
    let payload = if record.normalized_event.is_object() {
        record.normalized_event.clone()
    } else {
        record.raw_payload.clone()
    };
    RtcQualitySample {
        id: format!("quality-sample-{}", record.id),
        session_id: media_session_id.to_string(),
        participant_id: record.participant_id.clone(),
        latency_ms: json_u32_field(
            &payload,
            &["latencyMs", "latency_ms", "rtt", "Rtt", "RTT", "delay"],
        ),
        packet_loss_rate: json_string_field(
            &payload,
            &[
                "packetLossRate",
                "packet_loss_rate",
                "packetLoss",
                "packet_loss",
                "lossRate",
            ],
        ),
        jitter_ms: json_u32_field(&payload, &["jitterMs", "jitter_ms", "jitter", "Jitter"]),
        bitrate_kbps: json_u32_field(
            &payload,
            &[
                "bitrateKbps",
                "bitrate_kbps",
                "bitrate",
                "Bitrate",
                "sendBitrate",
            ],
        ),
        sampled_at: record.received_at.clone(),
    }
}

fn json_string_field(payload: &serde_json::Value, names: &[&str]) -> Option<String> {
    names.iter().find_map(|name| {
        payload.get(*name).and_then(|value| match value {
            serde_json::Value::String(value) => Some(value.clone()),
            serde_json::Value::Number(value) => Some(value.to_string()),
            serde_json::Value::Bool(value) => Some(value.to_string()),
            _ => None,
        })
    })
}

fn json_u32_field(payload: &serde_json::Value, names: &[&str]) -> Option<u32> {
    json_string_field(payload, names).and_then(|value| value.parse::<u32>().ok())
}

fn webhook_record_dedupe_key(record: &RtcProviderWebhookEventRecord) -> String {
    format!(
        "{}:{}:{}:{}:{}:{}",
        record.tenant_id,
        record.organization_id,
        record.provider,
        record
            .provider_profile_id
            .as_deref()
            .unwrap_or("__default_provider_profile__"),
        record
            .external_event_id
            .as_deref()
            .unwrap_or(record.payload_hash.as_str()),
        record.payload_hash
    )
}

fn parse_reconcile_tenant_scopes(raw: &str) -> Result<Vec<RtcTenantOrganizationScope>, String> {
    let mut scopes = Vec::new();
    for segment in raw
        .split(',')
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        let (tenant_id, organization_id) = segment.split_once(':').ok_or_else(|| {
            format!(
                "invalid SDKWORK_RTC_RECONCILE_TENANT_SCOPES segment `{segment}`; expected tenant_id:organization_id"
            )
        })?;
        if tenant_id.is_empty() || organization_id.is_empty() {
            return Err(format!(
                "invalid SDKWORK_RTC_RECONCILE_TENANT_SCOPES segment `{segment}`; tenant_id and organization_id must be non-empty"
            ));
        }
        scopes.push(RtcTenantOrganizationScope {
            tenant_id: tenant_id.to_string(),
            organization_id: organization_id.to_string(),
        });
    }
    Ok(scopes)
}

fn session_requires_reconcile(session: &RtcMediaSession, state: &RtcProductState) -> bool {
    let started_at = match session.started_at.as_deref() {
        Some(value) => value,
        None => return false,
    };
    let age_ms = match rfc3339_age_ms(started_at) {
        Some(value) => value,
        None => return false,
    };
    match session.status {
        RtcMediaSessionStatus::Preparing => {
            age_ms > session_reconcile_preparing_max_age_ms().saturating_mul(1_000)
        }
        RtcMediaSessionStatus::Active => {
            let profile = session
                .provider_profile_id
                .as_deref()
                .and_then(|profile_id| state.provider_profiles.get(profile_id));
            let max_age_ms = profile
                .map(profile_session_max_age_ms)
                .unwrap_or_else(session_reconcile_default_max_age_ms);
            let grace_ms = session_reconcile_grace_ms();
            age_ms > max_age_ms.saturating_add(grace_ms)
        }
        _ => false,
    }
}

fn session_requires_provider_state_sync(
    session: &RtcMediaSession,
    state: &RtcProductState,
) -> bool {
    if !matches!(
        session.status,
        RtcMediaSessionStatus::Active | RtcMediaSessionStatus::Preparing
    ) {
        return false;
    }
    if session
        .provider_session_id
        .as_deref()
        .is_none_or(str::is_empty)
    {
        return false;
    }
    session
        .provider_profile_id
        .as_deref()
        .and_then(|profile_id| state.provider_profiles.get(profile_id))
        .is_some_and(|profile| profile.capabilities.active_query)
}

fn profile_session_max_age_ms(profile: &RtcProviderProfile) -> u64 {
    profile
        .config_snapshot
        .get("sessionMaxAgeSeconds")
        .or_else(|| profile.config_snapshot.get("session_max_age_seconds"))
        .and_then(|value| value.as_u64())
        .map(|seconds| seconds.saturating_mul(1_000))
        .unwrap_or_else(session_reconcile_default_max_age_ms)
}

fn provider_query_indicates_session_ended(result: &RtcProviderQueryResult) -> bool {
    if provider_status_token_indicates_ended(result.status.as_str()) {
        return true;
    }
    let Ok(snapshot) = serde_json::from_str::<serde_json::Value>(&result.result_snapshot_json)
    else {
        return false;
    };
    if snapshot.get("roomExists").and_then(|value| value.as_bool()) == Some(false) {
        return true;
    }
    for key in [
        "providerSessionStatus",
        "roomState",
        "sessionStatus",
        "status",
    ] {
        if let Some(value) = snapshot.get(key).and_then(|value| value.as_str()) {
            if provider_status_token_indicates_ended(value) {
                return true;
            }
        }
    }
    false
}

fn provider_status_token_indicates_ended(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "ended"
            | "closed"
            | "destroyed"
            | "inactive"
            | "dissolved"
            | "not_found"
            | "notfound"
            | "offline"
            | "finished"
    )
}

fn reconcile_close_reason(media_session_id: &str) -> String {
    let now = utc_now_rfc3339_millis();
    let date = now.get(0..10).unwrap_or("unknown");
    format!("reconcile:{media_session_id}:{date}")
}

fn session_reconcile_default_max_age_ms() -> u64 {
    session_reconcile_env_u64(
        "SDKWORK_RTC_SESSION_MAX_AGE_SECONDS",
        DEFAULT_SESSION_MAX_AGE_SECONDS,
    )
    .saturating_mul(1_000)
}

fn session_reconcile_grace_ms() -> u64 {
    session_reconcile_env_u64(
        "SDKWORK_RTC_SESSION_RECONCILE_GRACE_SECONDS",
        DEFAULT_SESSION_RECONCILE_GRACE_SECONDS,
    )
    .saturating_mul(1_000)
}

fn session_reconcile_preparing_max_age_ms() -> u64 {
    session_reconcile_env_u64(
        "SDKWORK_RTC_SESSION_PREPARING_MAX_AGE_SECONDS",
        DEFAULT_SESSION_PREPARING_MAX_AGE_SECONDS,
    )
}

fn session_reconcile_env_u64(name: &str, default_value: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|value| value.trim().parse::<u64>().ok())
        .unwrap_or(default_value)
}

fn participant_state_key(session_id: &str, participant_id: &str) -> String {
    format!("{session_id}\u{1f}{participant_id}")
}

fn session_with_participants(
    state: &RtcProductState,
    mut session: RtcMediaSession,
) -> RtcMediaSession {
    let mut participants = state
        .participants
        .values()
        .filter(|participant| participant.session_id == session.id)
        .cloned()
        .collect::<Vec<_>>();
    participants.sort_by(|left, right| {
        left.joined_at
            .cmp(&right.joined_at)
            .then_with(|| left.id.cmp(&right.id))
    });
    session.participants = participants;
    session
}

fn participant_media_tracks(
    session_id: &str,
    participant_id: &str,
    provider_key: &str,
    media_mode: &RtcMediaSessionMode,
    started_at: &str,
) -> Vec<RtcMediaTrack> {
    let mut tracks = vec![RtcMediaTrack {
        id: format!("{session_id}:{participant_id}:audio"),
        session_id: session_id.to_owned(),
        participant_id: participant_id.to_owned(),
        track_kind: RtcMediaTrackKind::Audio,
        track_source: RtcMediaTrackSource::Microphone,
        provider_track_id: Some(format!("{provider_key}:{participant_id}:audio")),
        status: RtcMediaTrackStatus::Publishing,
        started_at: Some(started_at.to_owned()),
        ended_at: None,
        duration_ms: None,
        muted_duration_ms: None,
        end_reason: None,
    }];
    if matches!(media_mode, RtcMediaSessionMode::Video) {
        tracks.push(RtcMediaTrack {
            id: format!("{session_id}:{participant_id}:video"),
            session_id: session_id.to_owned(),
            participant_id: participant_id.to_owned(),
            track_kind: RtcMediaTrackKind::Video,
            track_source: RtcMediaTrackSource::Camera,
            provider_track_id: Some(format!("{provider_key}:{participant_id}:video")),
            status: RtcMediaTrackStatus::Publishing,
            started_at: Some(started_at.to_owned()),
            ended_at: None,
            duration_ms: None,
            muted_duration_ms: None,
            end_reason: None,
        });
    }
    tracks
}

fn extract_recording_id(snapshot_json: &str) -> Option<String> {
    let snapshot = serde_json::from_str::<serde_json::Value>(snapshot_json).ok()?;
    extract_recording_id_from_value(&snapshot)
}

fn extract_recording_id_from_value(value: &serde_json::Value) -> Option<String> {
    if let Some(recording_id) = value
        .get("recordingId")
        .or_else(|| value.get("recordingID"))
        .or_else(|| value.get("RecordingId"))
        .and_then(|value| value.as_str())
        .filter(|value| !value.trim().is_empty())
    {
        return Some(recording_id.to_string());
    }

    for collection_key in ["recordingArtifacts", "recordings", "artifacts"] {
        if let Some(items) = value.get(collection_key).and_then(|value| value.as_array()) {
            for item in items {
                if let Some(recording_id) = extract_recording_id_from_value(item) {
                    return Some(recording_id);
                }
            }
        }
    }

    if let Some(provider_response) = value.get("providerResponse") {
        if let Some(recording_id) = extract_recording_id_from_value(provider_response) {
            return Some(recording_id);
        }
    }

    if let Some(body) = value.get("body").and_then(|value| value.as_str()) {
        if let Ok(body_json) = serde_json::from_str::<serde_json::Value>(body) {
            return extract_recording_id_from_value(&body_json);
        }
    }

    None
}

fn provider_query_target_kind(query_kind: &RtcProviderQueryKind) -> &'static str {
    match query_kind {
        RtcProviderQueryKind::RoomOnlineUsers | RtcProviderQueryKind::RoomState => "room",
        RtcProviderQueryKind::MediaSessionState => "media_session",
        RtcProviderQueryKind::RecordingArtifacts => "recording",
        RtcProviderQueryKind::QualitySamples => "quality",
    }
}

fn provider_query_target_id(result: &RtcProviderQueryResult) -> String {
    match result.query_kind {
        RtcProviderQueryKind::RoomOnlineUsers | RtcProviderQueryKind::RoomState => result
            .room_id
            .clone()
            .or_else(|| result.rtc_session_id.clone())
            .or_else(|| result.provider_session_id.clone()),
        RtcProviderQueryKind::MediaSessionState => result
            .rtc_session_id
            .clone()
            .or_else(|| result.provider_session_id.clone())
            .or_else(|| result.room_id.clone()),
        RtcProviderQueryKind::RecordingArtifacts => result
            .provider_session_id
            .clone()
            .or_else(|| result.rtc_session_id.clone())
            .or_else(|| result.room_id.clone()),
        RtcProviderQueryKind::QualitySamples => result
            .rtc_session_id
            .clone()
            .or_else(|| result.provider_session_id.clone())
            .or_else(|| result.room_id.clone()),
    }
    .unwrap_or_else(|| {
        format!(
            "{}-{}",
            result.provider,
            query_kind_to_str(&result.query_kind)
        )
    })
}

fn query_kind_to_str(value: &RtcProviderQueryKind) -> &'static str {
    match value {
        RtcProviderQueryKind::RoomOnlineUsers => "room_online_users",
        RtcProviderQueryKind::RoomState => "room_state",
        RtcProviderQueryKind::MediaSessionState => "media_session_state",
        RtcProviderQueryKind::RecordingArtifacts => "recording_artifacts",
        RtcProviderQueryKind::QualitySamples => "quality_samples",
    }
}

const SEALED_CREDENTIAL_FIELDS_VERSION: u8 = 1;

#[derive(Default)]
struct SealedProviderCredentialMaterial {
    ciphertext: Option<String>,
    key_id: Option<String>,
    algorithm: Option<String>,
    fingerprint: Option<String>,
    masked_label: Option<String>,
    fields: Vec<(String, String)>,
}

/// Returns the secret reference of the secondary (paired) credential field
/// declared by the provider schema for a role, when one exists (for example
/// `secret-key` next to `secret-id`).
fn provider_credential_secondary_ref(
    provider: &str,
    role: &RtcProviderCredentialRole,
) -> Option<String> {
    let schema = load_provider_config_schema(provider)?;
    let role_key = provider_credential_role_key(role);
    let role_schema = schema
        .credential_roles
        .iter()
        .find(|candidate| candidate.role == role_key)?;
    role_schema
        .fields
        .iter()
        .skip(1)
        .find(|field| field.field_type == "secret_ref")
        .and_then(|field| field.placeholder.clone())
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

fn seal_provider_credential_material(
    primary_ref: &str,
    secondary_ref: Option<&str>,
    primary_secret: Option<&str>,
    secondary_secret: Option<&str>,
) -> Result<SealedProviderCredentialMaterial, crate::secret_envelope::RtcSecretEnvelopeError> {
    let primary_secret = primary_secret
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let Some(primary_secret) = primary_secret else {
        return Ok(SealedProviderCredentialMaterial::default());
    };
    let mut fields = BTreeMap::new();
    fields.insert(primary_ref.trim().to_owned(), primary_secret.to_owned());
    let secondary_secret = secondary_secret
        .map(str::trim)
        .filter(|value| !value.is_empty());
    if let (Some(secondary_ref), Some(secondary_secret)) = (secondary_ref, secondary_secret) {
        fields.insert(secondary_ref.trim().to_owned(), secondary_secret.to_owned());
    }
    let payload = serde_json::json!({
        "v": SEALED_CREDENTIAL_FIELDS_VERSION,
        "fields": fields,
    })
    .to_string();
    let sealed = secret_envelope::seal(payload.as_str())?;
    let fingerprint = match (secondary_ref, secondary_secret) {
        (Some(_), Some(secondary_secret)) => secret_envelope::fingerprint(
            format!("{primary_secret}\u{0}{secondary_secret}").as_bytes(),
        ),
        _ => secret_envelope::fingerprint(primary_secret.as_bytes()),
    };
    Ok(SealedProviderCredentialMaterial {
        ciphertext: Some(sealed.ciphertext),
        key_id: Some(sealed.key_id),
        algorithm: Some(sealed.algorithm),
        fingerprint: Some(fingerprint),
        masked_label: Some(secret_envelope::mask_secret_label(primary_secret)),
        fields: fields.into_iter().collect(),
    })
}

fn decode_credential_secret_fields(default_ref: &str, plaintext: &str) -> Vec<(String, String)> {
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(plaintext)
        && value.get("v").and_then(serde_json::Value::as_u64)
            == Some(u64::from(SEALED_CREDENTIAL_FIELDS_VERSION))
        && let Some(fields) = value.get("fields").and_then(serde_json::Value::as_object)
    {
        let decoded = fields
            .iter()
            .filter_map(|(secret_ref, secret)| {
                let secret_ref = secret_ref.trim();
                let secret = secret.as_str()?.trim();
                (!secret_ref.is_empty() && !secret.is_empty())
                    .then(|| (secret_ref.to_owned(), secret.to_owned()))
            })
            .collect::<Vec<_>>();
        if !decoded.is_empty() {
            return decoded;
        }
    }
    let trimmed = plaintext.trim();
    if trimmed.is_empty() {
        Vec::new()
    } else {
        vec![(default_ref.trim().to_owned(), trimmed.to_owned())]
    }
}
