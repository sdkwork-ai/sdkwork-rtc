use sdkwork_communication_rtc_service::{
    RtcContractError, RtcOpenApiHttpRequest, RtcProviderQueryRequest,
    execute_rtc_open_api_http_request,
};
use serde_json::{Map, Value as JsonValue, json};

pub use sdkwork_open_aliyun::rtc_open_api::AliyunRtcOpenApiRequest;
use sdkwork_open_aliyun::rtc_open_api::{
    AliyunRtcQuery, AliyunRtcRequestConfig, build_signed_request,
};

use crate::config::AliyunRtcProviderConfig;

const ALIYUN_RTC_API_VERSION: &str = "2018-05-01";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AliyunRtcOpenApiResponse {
    pub status_code: u16,
    pub body: String,
}

pub trait AliyunRtcOpenApiExecutor: Send + Sync {
    fn execute(
        &self,
        request: &AliyunRtcOpenApiRequest,
    ) -> Result<AliyunRtcOpenApiResponse, RtcContractError>;
}

/// Default executor backed by the shared bounded HTTP transport.
#[derive(Clone, Copy, Debug, Default)]
pub struct HttpAliyunRtcOpenApiExecutor;

impl AliyunRtcOpenApiExecutor for HttpAliyunRtcOpenApiExecutor {
    fn execute(
        &self,
        request: &AliyunRtcOpenApiRequest,
    ) -> Result<AliyunRtcOpenApiResponse, RtcContractError> {
        let response = execute_rtc_open_api_http_request(RtcOpenApiHttpRequest {
            provider: "aliyun",
            method: &request.method,
            endpoint: &request.endpoint,
            path: None,
            headers: &request.headers,
            query: &request.query,
            body: &request.body,
        })?;
        Ok(AliyunRtcOpenApiResponse {
            status_code: response.status_code,
            body: response.body,
        })
    }
}

pub fn build_aliyun_request(
    config: &AliyunRtcProviderConfig,
    request: &RtcProviderQueryRequest,
    action: &str,
    timestamp: &str,
    nonce: &str,
) -> Result<AliyunRtcOpenApiRequest, RtcContractError> {
    let access_key_id = required_config(
        config.access_key_id.as_deref(),
        "SDKWORK_RTC_ALIYUN_ACCESS_KEY_ID",
    )?;
    let access_key_secret = required_config(
        config.access_key_secret.as_deref(),
        "SDKWORK_RTC_ALIYUN_ACCESS_KEY_SECRET",
    )?;
    let request_config = AliyunRtcRequestConfig {
        endpoint: config.api_endpoint.clone(),
        version: ALIYUN_RTC_API_VERSION.to_string(),
        region: config.region.clone(),
        access_key_id,
        access_key_secret,
    };
    let query = AliyunRtcQuery {
        action: action.to_string(),
        app_id: config.app_id.clone(),
        room_id: request.room_id.clone(),
        provider_session_id: request.provider_session_id.clone(),
        cursor: request.cursor.clone(),
    };
    build_signed_request(&request_config, &query, timestamp, nonce).map_err(open_api_error)
}

pub fn request_snapshot(
    request: &AliyunRtcOpenApiRequest,
    response: Option<&AliyunRtcOpenApiResponse>,
    normalized: Option<JsonValue>,
) -> String {
    let provider_response = response.map(|response| {
        json!({
            "statusCode": response.status_code,
            "body": response.body,
        })
    });
    let mut snapshot = Map::new();
    snapshot.insert("provider".into(), json!("aliyun"));
    snapshot.insert(
        "providerRequest".into(),
        json!({
            "method": request.method,
            "endpoint": request.endpoint,
            "action": request.action,
            "headers": request.headers.iter().map(|(key, _)| key).collect::<Vec<_>>(),
            "query": request.query,
        }),
    );
    snapshot.insert("providerResponse".into(), json!(provider_response));
    if let Some(normalized) = normalized {
        snapshot.insert("sdkworkNormalized".into(), normalized);
    }
    JsonValue::Object(snapshot).to_string()
}

fn required_config(value: Option<&str>, env_name: &str) -> Result<String, RtcContractError> {
    value
        .filter(|value| !sdkwork_utils_rust::is_blank(Some(value)))
        .map(str::to_string)
        .ok_or_else(|| {
            RtcContractError::Unavailable(format!(
                "aliyun active query requires {env_name} or provider profile credentials"
            ))
        })
}

fn open_api_error(error: impl std::fmt::Display) -> RtcContractError {
    RtcContractError::Conflict(format!("aliyun rtc openapi request failed: {error}"))
}
