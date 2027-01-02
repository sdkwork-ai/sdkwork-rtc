use sdkwork_communication_rtc_service::{RtcContractError, RtcProviderQueryRequest};
use serde_json::{Map, Value as JsonValue, json};

use sdkwork_open_livekit::rtc_open_api as open_api;
pub use sdkwork_open_livekit::rtc_open_api::LivekitRtcOpenApiRequest;

use crate::config::LivekitRtcProviderConfig;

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

pub fn build_livekit_request(
    config: &LivekitRtcProviderConfig,
    request: &RtcProviderQueryRequest,
    action: &str,
) -> LivekitRtcOpenApiRequest {
    open_api::build_request(
        &config.api_endpoint,
        action,
        request.room_id.as_deref(),
        request.provider_session_id.as_deref(),
        request.cursor.as_deref(),
    )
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
