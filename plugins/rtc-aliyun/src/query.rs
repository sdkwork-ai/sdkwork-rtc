use sdkwork_communication_rtc_service::{
    RtcContractError, RtcProviderQueryKind, RtcProviderQueryRequest, RtcProviderQueryResult,
    insert_optional_bool, insert_optional_string, insert_optional_u64,
    parse_provider_query_response, provider_query_base_snapshot, utc_now_rfc3339_millis,
};
use sdkwork_open_aliyun::rtc_open_api::{
    ALIYUN_RTC_REQUEST_ID_PATHS, parse_rtc_error, rtc_media_session_status, rtc_next_cursor,
    rtc_quality_sample_count, rtc_recording_artifact_count, rtc_recording_id, rtc_recording_status,
    rtc_room_exists, rtc_room_online_user_count, rtc_room_online_user_ids, rtc_room_status,
};
use serde_json::{Value as JsonValue, json};

use crate::config::AliyunRtcProviderConfig;
use crate::open_api::{AliyunRtcOpenApiExecutor, build_aliyun_request, request_snapshot};

pub(crate) fn query_provider_state(
    config: &AliyunRtcProviderConfig,
    open_api_executor: Option<&dyn AliyunRtcOpenApiExecutor>,
    request: RtcProviderQueryRequest,
) -> Result<RtcProviderQueryResult, RtcContractError> {
    let action = aliyun_query_action(&request);
    let queried_at = utc_now_rfc3339_millis();
    let executor = open_api_executor.ok_or_else(|| {
        RtcContractError::Unavailable(
            "aliyun active query requires a configured OpenAPI executor".to_string(),
        )
    })?;
    let provider_request = build_aliyun_request(
        config,
        &request,
        action,
        aliyun_rpc_timestamp(queried_at.as_str()).as_str(),
        aliyun_rpc_nonce().as_str(),
    )?;
    let provider_response = executor.execute(&provider_request)?;
    let provider_body = parse_provider_query_response(
        "aliyun",
        provider_response.status_code,
        provider_response.body.as_str(),
        ALIYUN_RTC_REQUEST_ID_PATHS,
        aliyun_provider_error,
    )?;
    let next_cursor = rtc_next_cursor(&provider_body);
    let normalized = normalized_snapshot(&request, action, &provider_body, next_cursor.as_deref());
    let result_snapshot_json = request_snapshot(
        &provider_request,
        Some(&provider_response),
        Some(normalized),
    );

    Ok(RtcProviderQueryResult {
        provider: "aliyun".into(),
        provider_profile_id: request.provider_profile_id,
        query_kind: request.query_kind,
        room_id: request.room_id,
        rtc_session_id: request.rtc_session_id,
        provider_session_id: request.provider_session_id,
        status: "synced".into(),
        raw_provider_action: action.into(),
        result_snapshot_json,
        next_cursor,
        queried_at,
    })
}

fn aliyun_rpc_timestamp(queried_at: &str) -> String {
    let seconds = queried_at.get(..19).unwrap_or(queried_at);
    format!("{seconds}Z")
}

fn aliyun_rpc_nonce() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    format!("sdkwork-{nanos}")
}

fn aliyun_query_action(request: &RtcProviderQueryRequest) -> &'static str {
    match request.query_kind {
        RtcProviderQueryKind::RoomOnlineUsers => "aliyun.channel.online-users.snapshot",
        RtcProviderQueryKind::RoomState | RtcProviderQueryKind::MediaSessionState => {
            "aliyun.channel.state.snapshot"
        }
        RtcProviderQueryKind::RecordingArtifacts => "aliyun.cloud-recording.artifacts.snapshot",
        RtcProviderQueryKind::QualitySamples => "aliyun.quality.samples.snapshot",
    }
}

fn aliyun_provider_error(body: &JsonValue) -> Option<(Option<String>, Option<String>)> {
    parse_rtc_error(body).map(|error| (error.code, error.message))
}

fn normalized_snapshot(
    request: &RtcProviderQueryRequest,
    action: &str,
    body: &JsonValue,
    next_cursor: Option<&str>,
) -> JsonValue {
    let mut normalized = provider_query_base_snapshot(
        "aliyun",
        action,
        request,
        body,
        next_cursor,
        ALIYUN_RTC_REQUEST_ID_PATHS,
    );
    match request.query_kind {
        RtcProviderQueryKind::RoomOnlineUsers => {
            let participant_ids = rtc_room_online_user_ids(body);
            if !participant_ids.is_empty() {
                normalized.insert("participantIds".into(), json!(participant_ids));
            }
            insert_optional_u64(
                &mut normalized,
                "participantCount",
                rtc_room_online_user_count(body),
            );
        }
        RtcProviderQueryKind::RoomState => {
            insert_optional_bool(&mut normalized, "roomExists", rtc_room_exists(body));
            insert_optional_string(&mut normalized, "providerRoomStatus", rtc_room_status(body));
        }
        RtcProviderQueryKind::MediaSessionState => {
            insert_optional_string(
                &mut normalized,
                "providerSessionStatus",
                rtc_media_session_status(body),
            );
        }
        RtcProviderQueryKind::RecordingArtifacts => {
            insert_optional_string(&mut normalized, "recordingId", rtc_recording_id(body));
            insert_optional_string(
                &mut normalized,
                "recordingStatus",
                rtc_recording_status(body),
            );
            insert_optional_u64(
                &mut normalized,
                "artifactCount",
                rtc_recording_artifact_count(body),
            );
        }
        RtcProviderQueryKind::QualitySamples => {
            insert_optional_u64(
                &mut normalized,
                "sampleCount",
                rtc_quality_sample_count(body),
            );
        }
    }
    JsonValue::Object(normalized)
}
