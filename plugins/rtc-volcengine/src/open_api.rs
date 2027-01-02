use sdkwork_communication_rtc_service::{
    RtcContractError, RtcOpenApiHttpRequest, RtcProviderQueryKind, RtcProviderQueryRequest,
    execute_rtc_open_api_http_request,
};
pub use sdkwork_open_volcengine::rtc_open_api::VolcengineRtcOpenApiRequest;
use sdkwork_open_volcengine::rtc_open_api::{
    VOLCENGINE_RTC_ACTION_DESCRIBE_QUALITY, VOLCENGINE_RTC_ACTION_GET_RECORD_TASK,
    VOLCENGINE_RTC_ACTION_GET_ROOM_INFO, VOLCENGINE_RTC_ACTION_GET_ROOM_ONLINE_USERS,
    VolcengineRtcQuery, VolcengineRtcRequestConfig, build_signed_rtc_request,
};
use serde_json::{Map, Value as JsonValue, json};

use crate::VolcengineRtcProviderConfig;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VolcengineRtcOpenApiResponse {
    pub status_code: u16,
    pub body: String,
}

pub trait VolcengineRtcOpenApiExecutor: Send + Sync {
    fn execute(
        &self,
        request: &VolcengineRtcOpenApiRequest,
    ) -> Result<VolcengineRtcOpenApiResponse, RtcContractError>;
}

/// Default executor backed by the shared bounded HTTP transport.
#[derive(Clone, Copy, Debug, Default)]
pub struct HttpVolcengineRtcOpenApiExecutor;

impl VolcengineRtcOpenApiExecutor for HttpVolcengineRtcOpenApiExecutor {
    fn execute(
        &self,
        request: &VolcengineRtcOpenApiRequest,
    ) -> Result<VolcengineRtcOpenApiResponse, RtcContractError> {
        let response = execute_rtc_open_api_http_request(RtcOpenApiHttpRequest {
            provider: "volcengine",
            method: &request.method,
            endpoint: &request.endpoint,
            path: Some(&request.path),
            headers: &request.headers,
            query: &request.query,
            body: &request.body,
        })?;
        Ok(VolcengineRtcOpenApiResponse {
            status_code: response.status_code,
            body: response.body,
        })
    }
}

pub fn volcengine_action(query_kind: RtcProviderQueryKind) -> &'static str {
    match query_kind {
        RtcProviderQueryKind::RoomOnlineUsers => VOLCENGINE_RTC_ACTION_GET_ROOM_ONLINE_USERS,
        RtcProviderQueryKind::RoomState | RtcProviderQueryKind::MediaSessionState => {
            VOLCENGINE_RTC_ACTION_GET_ROOM_INFO
        }
        RtcProviderQueryKind::RecordingArtifacts => VOLCENGINE_RTC_ACTION_GET_RECORD_TASK,
        RtcProviderQueryKind::QualitySamples => VOLCENGINE_RTC_ACTION_DESCRIBE_QUALITY,
    }
}

pub fn build_signed_volcengine_request(
    config: &VolcengineRtcProviderConfig,
    request: &RtcProviderQueryRequest,
    action: &str,
    signed_at: &str,
) -> Result<VolcengineRtcOpenApiRequest, RtcContractError> {
    let access_key_id = required_config(
        config.access_key_id.as_deref(),
        "SDKWORK_RTC_VOLCENGINE_ACCESS_KEY_ID",
    )?;
    let secret_access_key = required_config(
        config.secret_access_key.as_deref(),
        "SDKWORK_RTC_VOLCENGINE_SECRET_ACCESS_KEY",
    )?;
    let request_config = VolcengineRtcRequestConfig {
        endpoint: config.api_endpoint.clone(),
        host: config.api_host.clone(),
        region: config.region.clone(),
        api_version: config.api_version.clone(),
        access_key_id,
        secret_access_key,
    };
    let query = VolcengineRtcQuery {
        action: action.to_string(),
        app_id: config.app_id.clone(),
        room_id: request.room_id.clone(),
        cursor: request.cursor.clone(),
    };
    build_signed_rtc_request(&request_config, &query, signed_at).map_err(open_api_error)
}

pub fn request_snapshot(
    request: &VolcengineRtcOpenApiRequest,
    response: Option<&VolcengineRtcOpenApiResponse>,
    normalized: Option<JsonValue>,
) -> String {
    let provider_request = json!({
        "method": request.method,
        "endpoint": request.endpoint,
        "host": request.host,
        "path": request.path,
        "action": request.action,
        "query": request.query,
        "signedHeaderNames": request.headers.iter().map(|(key, _)| key).collect::<Vec<_>>(),
    });
    let provider_response = response.map(|response| {
        json!({
            "statusCode": response.status_code,
            "body": response.body,
        })
    });
    let mut snapshot = Map::new();
    snapshot.insert("provider".into(), json!("volcengine"));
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
                "volcengine active query requires {env_name} or provider profile credentials"
            ))
        })
}

fn open_api_error(error: impl std::fmt::Display) -> RtcContractError {
    RtcContractError::Conflict(format!("volcengine rtc openapi request failed: {error}"))
}
