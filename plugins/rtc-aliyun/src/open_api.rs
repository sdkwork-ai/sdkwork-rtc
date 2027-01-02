use sdkwork_communication_rtc_service::{RtcContractError, RtcProviderQueryRequest};
use serde_json::{Map, Value as JsonValue, json};

use sdkwork_open_aliyun::rtc_open_api as open_api;
pub use sdkwork_open_aliyun::rtc_open_api::AliyunRtcOpenApiRequest;

use crate::config::AliyunRtcProviderConfig;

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

pub fn build_aliyun_request(
    config: &AliyunRtcProviderConfig,
    request: &RtcProviderQueryRequest,
    action: &str,
) -> AliyunRtcOpenApiRequest {
    open_api::build_request(
        &config.api_endpoint,
        action,
        &config.region,
        request.room_id.as_deref(),
        request.provider_session_id.as_deref(),
        request.cursor.as_deref(),
    )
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
