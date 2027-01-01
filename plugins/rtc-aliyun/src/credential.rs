use sdkwork_communication_rtc_service::RtcContractError;

use crate::config::AliyunRtcProviderConfig;

pub use sdkwork_communication_rtc_service::{format_unix_seconds_rfc3339, issued_at_unix_seconds};

pub fn generate_aliyun_rtc_token(
    config: &AliyunRtcProviderConfig,
    channel_id: &str,
    user_id: &str,
    issued_at: u32,
) -> Result<(String, u32), RtcContractError> {
    let app_id = required_config(config.app_id.as_deref(), "SDKWORK_RTC_ALIYUN_APP_ID")?;
    let app_key = required_config(config.app_key.as_deref(), "SDKWORK_RTC_ALIYUN_APP_KEY")?;
    let (token, expires_at) = sdkwork_open_aliyun::AliyunRtcClient::new(app_id, app_key)
        .generate_token(
            channel_id,
            user_id,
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
                "aliyun participant credential requires {env_name} or provider profile credentials"
            ))
        })
}
