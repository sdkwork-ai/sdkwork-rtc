use sdkwork_communication_rtc_service::RtcContractError;

use crate::config::AgoraRtcProviderConfig;

pub use sdkwork_communication_rtc_service::{format_unix_seconds_rfc3339, issued_at_unix_seconds};

pub fn generate_agora_rtc_token(
    config: &AgoraRtcProviderConfig,
    channel_name: &str,
    uid: &str,
    issued_at: u32,
) -> Result<(String, u32), RtcContractError> {
    let app_id = required_config(config.app_id.as_deref(), "SDKWORK_RTC_AGORA_APP_ID")?;
    let app_certificate = required_config(
        config.app_certificate.as_deref(),
        "SDKWORK_RTC_AGORA_APP_CERTIFICATE",
    )?;
    sdkwork_open_agora::AgoraRtcClient::new(app_id, app_certificate)
        .generate_token(channel_name, uid, issued_at, config.credential_ttl_seconds)
        .map_err(|error| RtcContractError::Unavailable(error.to_string()))
}

fn required_config(value: Option<&str>, env_name: &str) -> Result<String, RtcContractError> {
    value
        .filter(|value| !sdkwork_utils_rust::is_blank(Some(value)))
        .map(str::to_string)
        .ok_or_else(|| {
            RtcContractError::Unavailable(format!(
                "agora participant credential requires {env_name} or provider profile credentials"
            ))
        })
}
