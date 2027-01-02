use sdkwork_communication_rtc_service::{
    RtcContractError, RtcOpenApiHttpRequest, RtcProviderQueryRequest,
    execute_rtc_open_api_http_request,
};
use serde_json::{Map, Value as JsonValue, json};

pub use sdkwork_open_agora::rtc_open_api::AgoraRtcOpenApiRequest;
use sdkwork_open_agora::rtc_open_api::{
    AgoraRtcQuery, AgoraRtcRequestConfig, build_signed_request,
};

use crate::config::AgoraRtcProviderConfig;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgoraRtcOpenApiResponse {
    pub status_code: u16,
    pub body: String,
}

pub trait AgoraRtcOpenApiExecutor: Send + Sync {
    fn execute(
        &self,
        request: &AgoraRtcOpenApiRequest,
    ) -> Result<AgoraRtcOpenApiResponse, RtcContractError>;
}

/// Default executor backed by the shared bounded HTTP transport.
#[derive(Clone, Copy, Debug, Default)]
pub struct HttpAgoraRtcOpenApiExecutor;

impl AgoraRtcOpenApiExecutor for HttpAgoraRtcOpenApiExecutor {
    fn execute(
        &self,
        request: &AgoraRtcOpenApiRequest,
    ) -> Result<AgoraRtcOpenApiResponse, RtcContractError> {
        let response = execute_rtc_open_api_http_request(RtcOpenApiHttpRequest {
            provider: "agora",
            method: &request.method,
            endpoint: &request.endpoint,
            path: None,
            headers: &request.headers,
            query: &request.query,
            body: &request.body,
        })?;
        Ok(AgoraRtcOpenApiResponse {
            status_code: response.status_code,
            body: response.body,
        })
    }
}

pub fn build_agora_request(
    config: &AgoraRtcProviderConfig,
    request: &RtcProviderQueryRequest,
    action: &str,
) -> Result<AgoraRtcOpenApiRequest, RtcContractError> {
    let customer_id = required_config(
        config.customer_id.as_deref(),
        "SDKWORK_RTC_AGORA_CUSTOMER_ID",
    )?;
    let customer_secret = required_config(
        config.customer_secret.as_deref(),
        "SDKWORK_RTC_AGORA_CUSTOMER_SECRET",
    )?;
    let request_config = AgoraRtcRequestConfig {
        endpoint: config.api_endpoint.clone(),
        app_id: config.app_id.clone(),
        customer_id,
        customer_secret,
    };
    let query = AgoraRtcQuery {
        action: action.to_string(),
        room_id: request.room_id.clone(),
        provider_session_id: request.provider_session_id.clone(),
        cursor: request.cursor.clone(),
    };
    build_signed_request(&request_config, &query).map_err(open_api_error)
}

pub fn request_snapshot(
    request: &AgoraRtcOpenApiRequest,
    response: Option<&AgoraRtcOpenApiResponse>,
    normalized: Option<JsonValue>,
) -> String {
    let provider_response = response.map(|response| {
        json!({
            "statusCode": response.status_code,
            "body": response.body,
        })
    });
    let mut snapshot = Map::new();
    snapshot.insert("provider".into(), json!("agora"));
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
                "agora active query requires {env_name} or provider profile credentials"
            ))
        })
}

fn open_api_error(error: impl std::fmt::Display) -> RtcContractError {
    RtcContractError::Conflict(format!("agora rtc openapi request failed: {error}"))
}
