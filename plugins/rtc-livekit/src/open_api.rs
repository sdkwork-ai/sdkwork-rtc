use std::time::{SystemTime, UNIX_EPOCH};

use sdkwork_communication_rtc_service::{
    RtcContractError, RtcOpenApiHttpRequest, RtcProviderQueryRequest,
    execute_rtc_open_api_http_request,
};
use serde_json::{Map, Value as JsonValue, json};

pub use sdkwork_open_livekit::rtc_open_api::LivekitRtcOpenApiRequest;
use sdkwork_open_livekit::rtc_open_api::{
    LivekitRtcQuery, LivekitRtcRequestConfig, build_signed_request,
};

use crate::config::LivekitRtcProviderConfig;

const LIVEKIT_QUERY_TOKEN_TTL_SECONDS: u64 = 300;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LivekitRtcOpenApiResponse {
    pub status_code: u16,
    pub body: String,
}

pub trait LivekitRtcOpenApiExecutor: Send + Sync {
    fn execute(
        &self,
        request: &LivekitRtcOpenApiRequest,
    ) -> Result<LivekitRtcOpenApiResponse, RtcContractError>;
}

/// Default executor backed by the shared bounded HTTP transport.
#[derive(Clone, Copy, Debug, Default)]
pub struct HttpLivekitRtcOpenApiExecutor;

impl LivekitRtcOpenApiExecutor for HttpLivekitRtcOpenApiExecutor {
    fn execute(
        &self,
        request: &LivekitRtcOpenApiRequest,
    ) -> Result<LivekitRtcOpenApiResponse, RtcContractError> {
        let response = execute_rtc_open_api_http_request(RtcOpenApiHttpRequest {
            provider: "livekit",
            method: &request.method,
            endpoint: &request.endpoint,
            path: None,
            headers: &request.headers,
            query: &request.query,
            body: &request.body,
        })?;
        Ok(LivekitRtcOpenApiResponse {
            status_code: response.status_code,
            body: response.body,
        })
    }
}

pub fn build_livekit_request(
    config: &LivekitRtcProviderConfig,
    request: &RtcProviderQueryRequest,
    action: &str,
) -> Result<LivekitRtcOpenApiRequest, RtcContractError> {
    let api_key = required_config(config.api_key.as_deref(), "SDKWORK_RTC_LIVEKIT_API_KEY")?;
    let api_secret = required_config(
        config.api_secret.as_deref(),
        "SDKWORK_RTC_LIVEKIT_API_SECRET",
    )?;
    let request_config = LivekitRtcRequestConfig {
        endpoint: config.api_endpoint.clone(),
        api_key,
        api_secret,
    };
    let query = LivekitRtcQuery {
        action: action.to_string(),
        room_id: request.room_id.clone(),
        provider_session_id: request.provider_session_id.clone(),
        cursor: request.cursor.clone(),
    };
    let issued_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_secs())
        .unwrap_or(0);
    build_signed_request(
        &request_config,
        &query,
        issued_at,
        u64::from(config.credential_ttl_seconds).min(LIVEKIT_QUERY_TOKEN_TTL_SECONDS),
    )
    .map_err(open_api_error)
}

pub fn request_snapshot(
    request: &LivekitRtcOpenApiRequest,
    response: Option<&LivekitRtcOpenApiResponse>,
    normalized: Option<JsonValue>,
) -> String {
    let provider_response = response.map(|response| {
        json!({
            "statusCode": response.status_code,
            "body": response.body,
        })
    });
    let mut snapshot = Map::new();
    snapshot.insert("provider".into(), json!("livekit"));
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
                "livekit active query requires {env_name} or provider profile credentials"
            ))
        })
}

fn open_api_error(error: impl std::fmt::Display) -> RtcContractError {
    RtcContractError::Conflict(format!("livekit rtc openapi request failed: {error}"))
}
