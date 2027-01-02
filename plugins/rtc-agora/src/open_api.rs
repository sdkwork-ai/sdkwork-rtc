use sdkwork_communication_rtc_service::{RtcContractError, RtcProviderQueryRequest};
use serde_json::{Map, Value as JsonValue, json};

use sdkwork_open_agora::rtc_open_api as open_api;
pub use sdkwork_open_agora::rtc_open_api::AgoraRtcOpenApiRequest;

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

pub fn build_agora_request(
    config: &AgoraRtcProviderConfig,
    request: &RtcProviderQueryRequest,
    action: &str,
) -> AgoraRtcOpenApiRequest {
    open_api::build_request(
        &config.api_endpoint,
        action,
        request.room_id.as_deref(),
        request.provider_session_id.as_deref(),
        request.cursor.as_deref(),
    )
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
