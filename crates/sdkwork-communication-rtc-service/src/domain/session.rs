use serde::{Deserialize, Serialize};

use crate::completion::{
    RtcMediaSessionCompletionQualitySummary, RtcMediaSessionCompletionRecordingSummary,
    RtcMediaSessionEndSource,
};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RtcMediaSessionMode {
    Audio,
    Video,
    Live,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RtcMediaSessionStatus {
    Preparing,
    Active,
    Closing,
    Ended,
    Failed,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RtcParticipantRole {
    Host,
    Guest,
    Listener,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RtcParticipantState {
    Joining,
    Joined,
    Left,
    Kicked,
    Timeout,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RtcCreateMediaSessionRequest {
    pub tenant_id: String,
    pub rtc_session_id: String,
    pub media_mode: RtcMediaSessionMode,
    pub room_id: Option<String>,
    pub region: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RtcSessionHandle {
    pub tenant_id: String,
    pub rtc_session_id: String,
    pub provider_session_id: String,
    pub access_endpoint: Option<String>,
    pub region: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RtcParticipantCredential {
    pub tenant_id: String,
    pub rtc_session_id: String,
    pub participant_id: String,
    pub credential: String,
    pub expires_at: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RtcParticipantCredentialContext {
    pub provider_app_id: Option<String>,
    /// Provider room/channel identifier for participant token binding. The
    /// runtime resolves this from the media session room so provider tokens
    /// match the room the client joins.
    pub room_id: Option<String>,
    /// Primary credential used for participant token signing (App Key /
    /// SDK Secret Key / App Certificate / API Secret).
    pub signing_secret: Option<String>,
    pub credential_ttl_seconds: Option<u32>,
    /// Provider cloud API credential identifier (Access Key ID / SecretId)
    /// resolved from the active OpenAPI signing credential role.
    pub api_credential_id: Option<String>,
    /// Provider cloud API credential secret (Secret Access Key / SecretKey)
    /// resolved from the active OpenAPI signing credential role.
    pub api_credential_secret: Option<String>,
    /// Provider application/profile access endpoint override used for session
    /// handles and provider runtime configuration.
    pub access_endpoint: Option<String>,
    /// Provider application OpenAPI endpoint override.
    pub api_endpoint: Option<String>,
    /// Provider application signed-host override.
    pub api_host: Option<String>,
    /// Provider application API version override.
    pub api_version: Option<String>,
    /// Provider profile/application region override.
    pub region: Option<String>,
}

impl RtcParticipantCredentialContext {
    pub fn merge_app_id<'a>(&'a self, current: &'a Option<String>) -> Option<String> {
        self.provider_app_id.clone().or_else(|| current.clone())
    }

    pub fn merge_signing_secret<'a>(&'a self, current: &'a Option<String>) -> Option<String> {
        self.signing_secret.clone().or_else(|| current.clone())
    }

    pub fn merge_ttl(&self, current: u32) -> u32 {
        self.credential_ttl_seconds.unwrap_or(current)
    }

    pub fn resolve_room_id<'a>(&'a self, fallback: &'a str) -> &'a str {
        self.room_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or(fallback)
    }

    pub fn merge_api_credential_id<'a>(&'a self, current: &'a Option<String>) -> Option<String> {
        self.api_credential_id.clone().or_else(|| current.clone())
    }

    pub fn merge_api_credential_secret<'a>(
        &'a self,
        current: &'a Option<String>,
    ) -> Option<String> {
        self.api_credential_secret
            .clone()
            .or_else(|| current.clone())
    }

    pub fn has_api_credentials(&self) -> bool {
        self.api_credential_id
            .as_deref()
            .is_some_and(|value| !value.trim().is_empty())
            && self
                .api_credential_secret
                .as_deref()
                .is_some_and(|value| !value.trim().is_empty())
    }

    pub fn merge_access_endpoint(&self, current: &str) -> String {
        merge_runtime_override(self.access_endpoint.as_deref(), current)
    }

    pub fn merge_api_endpoint(&self, current: &str) -> String {
        merge_runtime_override(self.api_endpoint.as_deref(), current)
    }

    pub fn merge_api_host(&self, current: &str) -> String {
        merge_runtime_override(self.api_host.as_deref(), current)
    }

    pub fn merge_api_version(&self, current: &str) -> String {
        merge_runtime_override(self.api_version.as_deref(), current)
    }

    pub fn merge_region(&self, current: &str) -> String {
        merge_runtime_override(self.region.as_deref(), current)
    }
}

fn merge_runtime_override(value: Option<&str>, current: &str) -> String {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| current.to_string())
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RtcMediaParticipant {
    pub id: String,
    pub session_id: String,
    pub user_id: String,
    pub display_name: String,
    pub role: RtcParticipantRole,
    pub state: RtcParticipantState,
    pub audio_muted: bool,
    pub video_muted: bool,
    pub screen_share_active: bool,
    pub provider_participant_id: Option<String>,
    pub joined_at: Option<String>,
    pub left_at: Option<String>,
    pub duration_ms: Option<u64>,
    pub leave_reason: Option<String>,
    pub last_seen_at: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RtcMediaSession {
    pub id: String,
    pub room_id: String,
    pub tenant_id: String,
    pub organization_id: String,
    pub owner_user_id: String,
    pub media_mode: RtcMediaSessionMode,
    pub status: RtcMediaSessionStatus,
    pub provider_profile_id: Option<String>,
    pub provider_session_id: Option<String>,
    pub started_at: Option<String>,
    pub connected_at: Option<String>,
    pub ended_at: Option<String>,
    pub duration_ms: Option<u64>,
    pub end_reason: Option<String>,
    pub end_source: Option<RtcMediaSessionEndSource>,
    pub participant_count: u32,
    pub max_concurrent_participants: u32,
    pub quality_summary: Option<RtcMediaSessionCompletionQualitySummary>,
    pub recording_summary: Option<RtcMediaSessionCompletionRecordingSummary>,
    pub completion_recorded_at: Option<String>,
    pub last_provider_webhook_event_id: Option<String>,
    pub last_provider_query_job_id: Option<String>,
    pub participants: Vec<RtcMediaParticipant>,
}
