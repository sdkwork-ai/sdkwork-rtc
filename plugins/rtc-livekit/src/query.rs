use sdkwork_communication_rtc_service::{
    RtcContractError, RtcProviderQueryKind, RtcProviderQueryRequest, RtcProviderQueryResult,
    insert_optional_bool, insert_optional_string, insert_optional_u64,
    parse_provider_query_response, provider_query_base_snapshot, utc_now_rfc3339_millis,
};
use sdkwork_open_livekit::rtc_open_api::{
    LIVEKIT_RTC_REQUEST_ID_PATHS, parse_rtc_error, rtc_media_session_status, rtc_next_cursor,
    rtc_quality_sample_count, rtc_recording_artifact_count, rtc_recording_id, rtc_recording_status,
    rtc_room_exists, rtc_room_online_user_count, rtc_room_online_user_ids, rtc_room_status,
};
use serde_json::{Value as JsonValue, json};

use crate::config::LivekitRtcProviderConfig;
use crate::open_api::{LivekitRtcOpenApiExecutor, build_livekit_request, request_snapshot};

pub(crate) fn query_provider_state(
    config: &LivekitRtcProviderConfig,
    open_api_executor: Option<&dyn LivekitRtcOpenApiExecutor>,
    request: RtcProviderQueryRequest,
) -> Result<RtcProviderQueryResult, RtcContractError> {
    let action = livekit_query_action(&request);
    let queried_at = utc_now_rfc3339_millis();
    let executor = open_api_executor.ok_or_else(|| {
        RtcContractError::Unavailable(
            "livekit active query requires a configured OpenAPI executor".to_string(),
        )
    })?;
    let provider_request = build_livekit_request(config, &request, action)?;
    let provider_response = executor.execute(&provider_request)?;
    let provider_body = parse_provider_query_response(
        "livekit",
        provider_response.status_code,
        provider_response.body.as_str(),
        LIVEKIT_RTC_REQUEST_ID_PATHS,
        livekit_provider_error,
    )?;
    let next_cursor = rtc_next_cursor(&provider_body);
    let normalized = normalized_snapshot(&request, action, &provider_body, next_cursor.as_deref());
    let result_snapshot_json = request_snapshot(
        &provider_request,
        Some(&provider_response),
        Some(normalized),
    );

    Ok(RtcProviderQueryResult {
        provider: "livekit".into(),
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

fn livekit_query_action(request: &RtcProviderQueryRequest) -> &'static str {
    match request.query_kind {
        RtcProviderQueryKind::RoomOnlineUsers => "livekit.RoomService.ListParticipants",
        RtcProviderQueryKind::RoomState | RtcProviderQueryKind::MediaSessionState => {
            "livekit.RoomService.ListRooms"
        }
        RtcProviderQueryKind::RecordingArtifacts => "livekit.EgressService.ListEgress",
        RtcProviderQueryKind::QualitySamples => "livekit.Analytics.QualitySamples",
    }
}

fn livekit_provider_error(body: &JsonValue) -> Option<(Option<String>, Option<String>)> {
    parse_rtc_error(body).map(|error| (error.code, error.message))
}

fn normalized_snapshot(
    request: &RtcProviderQueryRequest,
    action: &str,
    body: &JsonValue,
    next_cursor: Option<&str>,
) -> JsonValue {
    let mut normalized = provider_query_base_snapshot(
        "livekit",
        action,
        request,
        body,
        next_cursor,
        LIVEKIT_RTC_REQUEST_ID_PATHS,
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
            insert_optional_bool(
                &mut normalized,
                "roomExists",
                rtc_room_exists(body, request.room_id.as_deref()),
            );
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
