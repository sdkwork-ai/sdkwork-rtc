use sdkwork_communication_rtc_service::{
    RtcCdnRelayHandle, RtcCdnRelayMode, RtcCdnRelayStartRequest, RtcCdnRelayStopRequest,
    RtcContractError, RtcLiveAudiencePlayback, RtcLiveAudiencePlaybackRequest,
    format_cdn_relay_provider_session_id, require_signed_provider_configuration,
    utc_now_rfc3339_millis,
};
use sdkwork_open_tencentcloud::rtc_open_api::{
    TENCENT_RTC_ACTION_START_PUBLISH_CDN_STREAM, TENCENT_RTC_ACTION_STOP_PUBLISH_CDN_STREAM,
    build_rtc_cdn_relay_start_body, build_rtc_cdn_relay_stop_body, parse_rtc_cdn_relay_response,
    parse_rtc_error,
};
use serde_json::{Value as JsonValue, json};

use crate::config::TencentRtcProviderConfig;
use crate::open_api::{
    TencentRtcOpenApiExecutor, build_signed_tencent_action_request, request_snapshot,
};

pub(crate) fn start_cdn_relay(
    config: &TencentRtcProviderConfig,
    open_api_executor: Option<&dyn TencentRtcOpenApiExecutor>,
    request: RtcCdnRelayStartRequest,
) -> Result<RtcCdnRelayHandle, RtcContractError> {
    let Some(executor) = open_api_executor else {
        require_signed_provider_configuration(false, "CDN relay start")?;
        return Ok(development_cdn_relay_handle(&request));
    };
    if config.secret_id.is_none() || config.secret_key.is_none() {
        require_signed_provider_configuration(false, "CDN relay start")?;
        return Ok(development_cdn_relay_handle(&request));
    }

    let signed_at = utc_now_rfc3339_millis();
    let body = build_rtc_cdn_relay_start_body(
        request.rtc_session_id.as_str(),
        config.sdk_app_id.as_deref(),
        request.stream_id.as_deref(),
        request.region.as_deref(),
    )
    .map_err(|error| {
        RtcContractError::Conflict(format!("failed to encode tencent cdn relay body: {error}"))
    })?;
    let provider_request = build_signed_tencent_action_request(
        config,
        TENCENT_RTC_ACTION_START_PUBLISH_CDN_STREAM,
        body.as_str(),
        signed_at.as_str(),
    )?;
    let provider_response = executor.execute(&provider_request)?;
    let provider_body = parse_provider_response(&provider_response)?;
    let cdn = parse_rtc_cdn_relay_response(&provider_body);
    let relay_id = cdn
        .task_id
        .unwrap_or_else(|| format!("tencent-cdn:{}", request.rtc_session_id));
    let push_url = cdn.publish_url;
    let pull_url = cdn.play_url.or_else(|| push_url.clone());
    let provider_snapshot_json = Some(request_snapshot(
        &provider_request,
        Some(&provider_response),
        Some(json!({
            "relayId": relay_id,
            "mode": request.mode,
            "pushUrl": push_url,
            "pullUrl": pull_url,
        })),
    ));

    Ok(RtcCdnRelayHandle {
        relay_id,
        push_url,
        pull_url,
        provider_snapshot_json,
    })
}

pub(crate) fn stop_cdn_relay(
    config: &TencentRtcProviderConfig,
    open_api_executor: Option<&dyn TencentRtcOpenApiExecutor>,
    request: RtcCdnRelayStopRequest,
) -> Result<bool, RtcContractError> {
    let Some(executor) = open_api_executor else {
        require_signed_provider_configuration(false, "CDN relay stop")?;
        return Ok(true);
    };
    if config.secret_id.is_none() || config.secret_key.is_none() {
        require_signed_provider_configuration(false, "CDN relay stop")?;
        return Ok(true);
    }

    let signed_at = utc_now_rfc3339_millis();
    let body = build_rtc_cdn_relay_stop_body(&request.relay_id, config.sdk_app_id.as_deref())
        .map_err(|error| {
            RtcContractError::Conflict(format!(
                "failed to encode tencent cdn relay stop body: {error}"
            ))
        })?;
    let provider_request = build_signed_tencent_action_request(
        config,
        TENCENT_RTC_ACTION_STOP_PUBLISH_CDN_STREAM,
        body.as_str(),
        signed_at.as_str(),
    )?;
    let provider_response = executor.execute(&provider_request)?;
    parse_provider_response(&provider_response)?;
    Ok(true)
}

pub(crate) fn resolve_live_audience_playback(
    config: &TencentRtcProviderConfig,
    request: RtcLiveAudiencePlaybackRequest,
) -> Result<RtcLiveAudiencePlayback, RtcContractError> {
    let session_id =
        format_cdn_relay_provider_session_id("tencent", request.rtc_session_id.as_str());
    let playback_url = format!(
        "{}/live/{}",
        config.access_endpoint.trim_end_matches("/session"),
        session_id
    );
    Ok(RtcLiveAudiencePlayback {
        playback_url,
        expires_at: None,
    })
}

fn development_cdn_relay_handle(request: &RtcCdnRelayStartRequest) -> RtcCdnRelayHandle {
    let relay_id = format!("tencent-cdn-dev:{}", request.rtc_session_id);
    let push_url = (request.mode == RtcCdnRelayMode::Push).then(|| {
        format!(
            "rtmp://cdn.tencent.local/push/{}",
            request
                .stream_id
                .as_deref()
                .unwrap_or(request.rtc_session_id.as_str())
        )
    });
    let pull_url = match request.mode {
        RtcCdnRelayMode::Pull | RtcCdnRelayMode::Push => Some(format!(
            "https://cdn.tencent.local/play/{}",
            request
                .stream_id
                .as_deref()
                .unwrap_or(request.rtc_session_id.as_str())
        )),
    };
    RtcCdnRelayHandle {
        relay_id,
        push_url,
        pull_url,
        provider_snapshot_json: Some(
            json!({
                "mode": "development-placeholder",
                "cdnRelayMode": request.mode,
            })
            .to_string(),
        ),
    }
}

fn parse_provider_response(
    response: &crate::open_api::TencentRtcOpenApiResponse,
) -> Result<JsonValue, RtcContractError> {
    let parsed = serde_json::from_str::<JsonValue>(response.body.as_str());
    if !(200..300).contains(&response.status_code) {
        return Err(RtcContractError::Unavailable(format!(
            "tencent cdn relay returned HTTP {}",
            response.status_code
        )));
    }
    let body = parsed.map_err(|error| {
        RtcContractError::Unavailable(format!(
            "failed to parse tencent cdn relay response JSON: {error}"
        ))
    })?;
    if let Some(error) = parse_rtc_error(&body) {
        let code = error.code.unwrap_or_else(|| "unknown".to_string());
        let message = error.message.unwrap_or_else(|| "unknown".to_string());
        return Err(RtcContractError::Unavailable(format!(
            "tencent cdn relay failed with provider error {code}: {message}"
        )));
    }
    Ok(body)
}
