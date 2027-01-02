use sdkwork_communication_rtc_service::RtcContractError;

use crate::TencentRtcProviderConfig;

pub use sdkwork_communication_rtc_service::{
    format_unix_seconds_rfc3339_u64 as format_unix_seconds_rfc3339,
    issued_at_unix_seconds_u64 as issued_at_unix_seconds,
};

pub fn generate_tencent_user_sig(
    config: &TencentRtcProviderConfig,
    user_id: &str,
    issued_at: u64,
) -> Result<(String, u64), RtcContractError> {
    let sdk_app_id = required_config(
        config.sdk_app_id.as_deref(),
        "SDKWORK_RTC_TENCENT_SDK_APP_ID",
    )?;
    if sdk_app_id
        .parse::<u64>()
        .ok()
        .filter(|value| *value > 0)
        .is_none()
    {
        return Err(RtcContractError::Conflict(format!(
            "tencent participant credential requires a numeric positive SDKAppId, got `{sdk_app_id}`"
        )));
    }
    let sdk_secret_key = required_config(
        config.sdk_secret_key.as_deref(),
        "SDKWORK_RTC_TENCENT_SDK_SECRET_KEY",
    )?;
    sdkwork_open_tencentcloud::TencentRtcClient::new(sdk_app_id, sdk_secret_key)
        .generate_user_sig(user_id, issued_at, u64::from(config.credential_ttl_seconds))
        .map_err(|error| RtcContractError::Unavailable(error.to_string()))
}

fn required_config(value: Option<&str>, env_name: &str) -> Result<String, RtcContractError> {
    value
        .filter(|value| !sdkwork_utils_rust::is_blank(Some(value)))
        .map(str::to_string)
        .ok_or_else(|| {
            RtcContractError::Unavailable(format!(
                "tencent participant credential requires {env_name} or provider profile credentials"
            ))
        })
}
