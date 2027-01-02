use std::sync::Arc;

use super::descriptor::{ProviderHealthSnapshot, ProviderPluginDescriptor};
use crate::{
    RtcCdnRelayHandle, RtcCdnRelayStartRequest, RtcCdnRelayStopRequest, RtcContractError,
    RtcCreateMediaSessionRequest, RtcLiveAudiencePlayback, RtcLiveAudiencePlaybackRequest,
    RtcParticipantCredential, RtcParticipantCredentialContext, RtcProviderQueryRequest,
    RtcProviderQueryResult, RtcProviderWebhookEvent, RtcProviderWebhookParseRequest,
    RtcProviderWebhookVerifyRequest, RtcRecordingArtifact, RtcRecordingArtifactExportRequest,
    RtcRecordingArtifactsFuture, RtcSessionHandle, verify_provider_webhook_signature_hmac,
};

pub trait RtcProviderPort: Send + Sync {
    fn descriptor(&self) -> ProviderPluginDescriptor;
    fn create_session(
        &self,
        request: RtcCreateMediaSessionRequest,
    ) -> Result<RtcSessionHandle, RtcContractError>;
    fn close_session(
        &self,
        tenant_id: &str,
        rtc_session_id: &str,
    ) -> Result<bool, RtcContractError>;
    fn issue_participant_credential(
        &self,
        tenant_id: &str,
        rtc_session_id: &str,
        participant_id: &str,
        context: Option<&RtcParticipantCredentialContext>,
    ) -> Result<RtcParticipantCredential, RtcContractError>;
    fn refresh_participant_credential(
        &self,
        tenant_id: &str,
        rtc_session_id: &str,
        participant_id: &str,
        context: Option<&RtcParticipantCredentialContext>,
    ) -> Result<RtcParticipantCredential, RtcContractError>;
    fn parse_provider_webhook(
        &self,
        request: RtcProviderWebhookParseRequest,
    ) -> Result<RtcProviderWebhookEvent, RtcContractError> {
        Err(RtcContractError::UnsupportedCapability(format!(
            "{} provider webhook parsing is not implemented",
            request.provider
        )))
    }
    fn verify_provider_webhook_signature(
        &self,
        request: RtcProviderWebhookVerifyRequest,
    ) -> Result<(), RtcContractError> {
        verify_provider_webhook_signature_hmac(request)
    }
    fn query_provider_state(
        &self,
        request: RtcProviderQueryRequest,
    ) -> Result<RtcProviderQueryResult, RtcContractError> {
        Err(RtcContractError::UnsupportedCapability(format!(
            "{} provider active query is not implemented",
            request.provider
        )))
    }

    /// Runs an active provider query with the runtime profile credential
    /// context resolved by the service. Implementations that support profile
    /// credentials override this; default forwards to the context-free path so
    /// existing plugin contracts stay intact.
    fn query_provider_state_with_context(
        &self,
        request: RtcProviderQueryRequest,
        _context: Option<&RtcParticipantCredentialContext>,
    ) -> Result<RtcProviderQueryResult, RtcContractError> {
        self.query_provider_state(request)
    }
    fn export_recording_artifact(
        &self,
        tenant_id: &str,
        rtc_session_id: &str,
    ) -> Result<Option<RtcRecordingArtifact>, RtcContractError>;
    fn export_recording_artifacts(
        &self,
        tenant_id: &str,
        rtc_session_id: &str,
    ) -> Result<Vec<RtcRecordingArtifact>, RtcContractError> {
        Ok(self
            .export_recording_artifact(tenant_id, rtc_session_id)?
            .into_iter()
            .collect())
    }
    fn export_recording_artifacts_for_query<'a>(
        &'a self,
        request: RtcRecordingArtifactExportRequest,
    ) -> RtcRecordingArtifactsFuture<'a> {
        Box::pin(async move {
            self.export_recording_artifacts(
                request.tenant_id.as_str(),
                request.rtc_session_id.as_str(),
            )
        })
    }
    fn start_cdn_relay(
        &self,
        request: RtcCdnRelayStartRequest,
    ) -> Result<RtcCdnRelayHandle, RtcContractError> {
        let _ = request;
        Err(RtcContractError::UnsupportedCapability(format!(
            "{} provider cdn relay is not implemented",
            self.descriptor().provider_kind
        )))
    }
    fn stop_cdn_relay(&self, request: RtcCdnRelayStopRequest) -> Result<bool, RtcContractError> {
        let _ = request;
        Err(RtcContractError::UnsupportedCapability(format!(
            "{} provider cdn relay is not implemented",
            self.descriptor().provider_kind
        )))
    }
    fn resolve_live_audience_playback(
        &self,
        request: RtcLiveAudiencePlaybackRequest,
    ) -> Result<RtcLiveAudiencePlayback, RtcContractError> {
        let _ = request;
        Err(RtcContractError::UnsupportedCapability(format!(
            "{} provider live audience playback is not implemented",
            self.descriptor().provider_kind
        )))
    }
    fn provider_health_snapshot(&self) -> ProviderHealthSnapshot;

    /// Evaluates provider health with the runtime profile credential context
    /// resolved by the service. Implementations that support profile-bound
    /// credentials override this so admin verification reflects the stored
    /// profile configuration rather than only deployment-wide defaults.
    fn provider_health_snapshot_with_context(
        &self,
        _context: Option<&RtcParticipantCredentialContext>,
    ) -> ProviderHealthSnapshot {
        self.provider_health_snapshot()
    }
}

pub trait RtcProviderPluginFactory: Send + Sync {
    fn descriptor(&self) -> ProviderPluginDescriptor;
    fn create_provider(&self) -> Arc<dyn RtcProviderPort>;
}
