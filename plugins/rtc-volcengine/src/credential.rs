use sdkwork_communication_rtc_service::RtcContractError;

use crate::VolcengineRtcProviderConfig;

pub use sdkwork_communication_rtc_service::{format_unix_seconds_rfc3339, issued_at_unix_seconds};

pub fn generate_volcengine_rtc_token(
    config: &VolcengineRtcProviderConfig,
    room_id: &str,
    user_id: &str,
    issued_at: u32,
) -> Result<(String, u32), RtcContractError> {
    let app_id = required_config(config.app_id.as_deref(), "SDKWORK_RTC_VOLCENGINE_APP_ID")?;
    let app_key = required_config(config.app_key.as_deref(), "SDKWORK_RTC_VOLCENGINE_APP_KEY")?;
    sdkwork_open_volcengine::VolcengineRtcClient::new(app_id, app_key)
        .generate_token(room_id, user_id, issued_at, config.credential_ttl_seconds)
        .map_err(|error| RtcContractError::Unavailable(error.to_string()))
}

fn required_config(value: Option<&str>, env_name: &str) -> Result<String, RtcContractError> {
    value
        .filter(|value| !sdkwork_utils_rust::is_blank(Some(value)))
        .map(str::to_string)
        .ok_or_else(|| {
            RtcContractError::Unavailable(format!(
                "volcengine participant credential requires {env_name} or provider profile credentials"
            ))
        })
}
