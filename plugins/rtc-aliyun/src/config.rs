#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AliyunRtcProviderConfig {
    pub access_endpoint: String,
    pub api_endpoint: String,
    pub region: String,
    pub app_id: Option<String>,
    pub app_key: Option<String>,
    pub access_key_id: Option<String>,
    pub access_key_secret: Option<String>,
    pub credential_ttl_seconds: u32,
}

const DEFAULT_ACCESS_ENDPOINT: &str = "wss://rtc.aliyun.local/session";
const DEFAULT_API_ENDPOINT: &str = "https://rtc.aliyun.local/openapi";
const DEFAULT_REGION: &str = "cn-shanghai";

impl Default for AliyunRtcProviderConfig {
    fn default() -> Self {
        Self {
            access_endpoint: std::env::var("SDKWORK_RTC_ALIYUN_ACCESS_ENDPOINT")
                .ok()
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_else(|| DEFAULT_ACCESS_ENDPOINT.into()),
            api_endpoint: std::env::var("SDKWORK_RTC_ALIYUN_API_ENDPOINT")
                .ok()
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_else(|| DEFAULT_API_ENDPOINT.into()),
            region: std::env::var("SDKWORK_RTC_ALIYUN_REGION")
                .ok()
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_else(|| DEFAULT_REGION.into()),
            app_id: non_empty_env("SDKWORK_RTC_ALIYUN_APP_ID"),
            app_key: non_empty_env("SDKWORK_RTC_ALIYUN_APP_KEY"),
            access_key_id: non_empty_env("SDKWORK_RTC_ALIYUN_ACCESS_KEY_ID"),
            access_key_secret: non_empty_env("SDKWORK_RTC_ALIYUN_ACCESS_KEY_SECRET"),
            credential_ttl_seconds: std::env::var("SDKWORK_RTC_ALIYUN_CREDENTIAL_TTL_SECONDS")
                .ok()
                .and_then(|value| value.parse::<u32>().ok())
                .filter(|value| *value > 0)
                .unwrap_or(3_600),
        }
    }
}

fn non_empty_env(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}
