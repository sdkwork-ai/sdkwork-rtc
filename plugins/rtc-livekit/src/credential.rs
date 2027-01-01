use sdkwork_communication_rtc_service::RtcContractError;

use crate::config::LivekitRtcProviderConfig;

pub use sdkwork_communication_rtc_service::{format_unix_seconds_rfc3339, issued_at_unix_seconds};

pub fn generate_livekit_rtc_token(
    config: &LivekitRtcProviderConfig,
    room_name: &str,
    participant_identity: &str,
    issued_at: u32,
) -> Result<(String, u32), RtcContractError> {
    let api_key = required_config(config.api_key.as_deref(), "SDKWORK_RTC_LIVEKIT_API_KEY")?;
    let api_secret = required_config(
        config.api_secret.as_deref(),
        "SDKWORK_RTC_LIVEKIT_API_SECRET",
    )?;
    let (token, expires_at) = sdkwork_open_livekit::LiveKitRtcClient::new(api_key, api_secret)
        .generate_token(
            room_name,
            participant_identity,
            u64::from(issued_at),
            u64::from(config.credential_ttl_seconds),
        )
        .map_err(|error| RtcContractError::Unavailable(error.to_string()))?;
    Ok((token, u32::try_from(expires_at).unwrap_or(u32::MAX)))
}

fn required_config(value: Option<&str>, env_name: &str) -> Result<String, RtcContractError> {
    value
        .filter(|value| !sdkwork_utils_rust::is_blank(Some(value)))
        .map(str::to_string)
        .ok_or_else(|| {
            RtcContractError::Unavailable(format!(
                "livekit participant credential requires {env_name} or provider profile credentials"
            ))
        })
}
