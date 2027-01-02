use sdkwork_communication_rtc_service::{
    RtcContractError, RtcOpenApiHttpRequest, RtcProviderQueryKind, RtcProviderQueryRequest,
    execute_rtc_open_api_http_request,
};
use sdkwork_open_tencentcloud::TencentCloudCredentials;
pub use sdkwork_open_tencentcloud::rtc_open_api::TencentRtcOpenApiRequest;
use sdkwork_open_tencentcloud::rtc_open_api::{
    TENCENT_RTC_ACTION_DESCRIBE_CLOUD_RECORDING, TENCENT_RTC_ACTION_DESCRIBE_QUALITY,
    TENCENT_RTC_ACTION_DESCRIBE_ROOM_INFO, TencentRtcQuery, TencentRtcRequestConfig,
    build_rtc_query_body, build_signed_rtc_request,
};
use serde_json::{Map, Value as JsonValue, json};

use crate::config::TencentRtcProviderConfig;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TencentRtcOpenApiResponse {
    pub status_code: u16,
    pub body: String,
}

pub trait TencentRtcOpenApiExecutor: Send + Sync {
    fn execute(
        &self,
        request: &TencentRtcOpenApiRequest,
    ) -> Result<TencentRtcOpenApiResponse, RtcContractError>;
}

/// Default executor backed by the shared bounded HTTP transport.
#[derive(Clone, Copy, Debug, Default)]
pub struct HttpTencentRtcOpenApiExecutor;

impl TencentRtcOpenApiExecutor for HttpTencentRtcOpenApiExecutor {
    fn execute(
        &self,
        request: &TencentRtcOpenApiRequest,
    ) -> Result<TencentRtcOpenApiResponse, RtcContractError> {
        let response = execute_rtc_open_api_http_request(RtcOpenApiHttpRequest {
            provider: "tencent",
            method: &request.method,
            endpoint: &request.endpoint,
            path: Some(&request.path),
            headers: &request.headers,
            query: &[],
            body: &request.body,
        })?;
        Ok(TencentRtcOpenApiResponse {
            status_code: response.status_code,
            body: response.body,
        })
    }
}

pub fn tencent_action(query_kind: RtcProviderQueryKind) -> &'static str {
    match query_kind {
        RtcProviderQueryKind::RoomOnlineUsers
        | RtcProviderQueryKind::RoomState
        | RtcProviderQueryKind::MediaSessionState => TENCENT_RTC_ACTION_DESCRIBE_ROOM_INFO,
        RtcProviderQueryKind::RecordingArtifacts => TENCENT_RTC_ACTION_DESCRIBE_CLOUD_RECORDING,
        RtcProviderQueryKind::QualitySamples => TENCENT_RTC_ACTION_DESCRIBE_QUALITY,
    }
}

pub fn build_signed_tencent_request(
    config: &TencentRtcProviderConfig,
    request: &RtcProviderQueryRequest,
    action: &str,
    signed_at: &str,
) -> Result<TencentRtcOpenApiRequest, RtcContractError> {
    let body = build_rtc_query_body(&TencentRtcQuery {
        action: action.to_string(),
        sdk_app_id: config.sdk_app_id.clone(),
        room_id: request.room_id.clone(),
        cursor: request.cursor.clone(),
    })
    .map_err(open_api_error)?;
    build_signed_tencent_action_request(config, action, body.as_str(), signed_at)
}

pub fn build_signed_tencent_action_request(
    config: &TencentRtcProviderConfig,
    action: &str,
    body: &str,
    signed_at: &str,
) -> Result<TencentRtcOpenApiRequest, RtcContractError> {
    let secret_id = required_config(config.secret_id.as_deref(), "SDKWORK_RTC_TENCENT_SECRET_ID")?;
    let secret_key = required_config(
        config.secret_key.as_deref(),
        "SDKWORK_RTC_TENCENT_SECRET_KEY",
    )?;
    let request_config = TencentRtcRequestConfig {
        endpoint: config.api_endpoint.clone(),
        host: config.api_host.clone(),
        region: config.region.clone(),
        api_version: config.api_version.clone(),
        credentials: TencentCloudCredentials::new(secret_id, secret_key),
    };
    build_signed_rtc_request(&request_config, action, body, signed_at).map_err(open_api_error)
}

pub fn request_snapshot(
    request: &TencentRtcOpenApiRequest,
    response: Option<&TencentRtcOpenApiResponse>,
    normalized: Option<JsonValue>,
) -> String {
    let provider_request = json!({
        "method": request.method,
        "endpoint": request.endpoint,
        "host": request.host,
        "path": request.path,
        "action": request.action,
        "headers": request.headers.iter().map(|(key, _)| key).collect::<Vec<_>>(),
        "body": request.body,
    });
    let provider_response = response.map(|response| {
        json!({
            "statusCode": response.status_code,
            "body": response.body,
        })
    });
    let mut snapshot = Map::new();
    snapshot.insert("provider".into(), json!("tencent"));
    snapshot.insert("providerRequest".into(), provider_request);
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
                "tencent active query requires {env_name} or provider profile credentials"
            ))
        })
}

fn open_api_error(error: impl std::fmt::Display) -> RtcContractError {
    RtcContractError::Conflict(format!("tencent rtc openapi request failed: {error}"))
}
