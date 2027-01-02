use sdkwork_communication_rtc_service::{
    RtcContractError, RtcProviderQueryRequest, RtcProviderQueryResult, utc_now_rfc3339_millis,
};
use serde_json::{Map, Value as JsonValue, json};

use sdkwork_open_volcengine::rtc_open_api::{
    parse_rtc_error, rtc_media_session_status, rtc_next_cursor, rtc_quality_sample_count,
    rtc_recording_artifact_count, rtc_recording_id, rtc_recording_status, rtc_request_id,
    rtc_room_exists, rtc_room_online_user_count, rtc_room_online_user_ids, rtc_room_status,
};

use crate::config::VolcengineRtcProviderConfig;
use crate::open_api::{
    VolcengineRtcOpenApiExecutor, build_signed_volcengine_request, request_snapshot,
    volcengine_action,
};

pub(crate) fn query_provider_state(
    config: &VolcengineRtcProviderConfig,
    open_api_executor: Option<&dyn VolcengineRtcOpenApiExecutor>,
    request: RtcProviderQueryRequest,
) -> Result<RtcProviderQueryResult, RtcContractError> {
    let action = volcengine_action(request.query_kind.clone());
    let queried_at = utc_now_rfc3339_millis();
    let executor = open_api_executor.ok_or_else(|| {
        RtcContractError::Unavailable(
            "volcengine active query requires a configured OpenAPI executor".to_string(),
        )
    })?;
    let provider_request =
        build_signed_volcengine_request(config, &request, action, queried_at.as_str())?;
    let provider_response = executor.execute(&provider_request)?;
    let provider_body = parse_provider_response(&provider_response)?;
    let next_cursor = rtc_next_cursor(&provider_body);
    let normalized = normalized_snapshot(&request, action, &provider_body, next_cursor.as_deref());
    let result_snapshot_json = request_snapshot(
        &provider_request,
        Some(&provider_response),
        Some(normalized),
    );

    Ok(RtcProviderQueryResult {
        provider: "volcengine".into(),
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

fn parse_provider_response(
    response: &crate::open_api::VolcengineRtcOpenApiResponse,
) -> Result<JsonValue, RtcContractError> {
    let parsed = serde_json::from_str::<JsonValue>(response.body.as_str());
    let request_id = parsed.as_ref().ok().and_then(rtc_request_id);
    if !(200..300).contains(&response.status_code) {
        return Err(RtcContractError::Unavailable(format!(
            "volcengine active query returned HTTP {}{}",
            response.status_code,
            format_request_id(request_id.as_deref())
        )));
    }

    let body = parsed.map_err(|error| {
        RtcContractError::Unavailable(format!(
            "failed to parse volcengine active query response JSON: {error}"
        ))
    })?;
    if let Some(error) = parse_rtc_error(&body) {
        return Err(RtcContractError::Unavailable(format!(
            "volcengine active query failed with provider error {}{}{}",
            error.code.unwrap_or_else(|| "unknown".into()),
            error
                .message
                .map(|message| format!(": {message}"))
                .unwrap_or_default(),
            format_request_id(request_id.as_deref())
        )));
    }
    Ok(body)
}

fn normalized_snapshot(
    request: &RtcProviderQueryRequest,
    action: &str,
    body: &JsonValue,
    next_cursor: Option<&str>,
) -> JsonValue {
    let mut normalized = Map::new();
    normalized.insert("provider".into(), json!("volcengine"));
    normalized.insert("action".into(), json!(action));
    normalized.insert("status".into(), json!("synced"));
    insert_optional_string(&mut normalized, "requestId", rtc_request_id(body));
    insert_optional_string(
        &mut normalized,
        "providerProfileId",
        request.provider_profile_id.clone(),
    );
    insert_optional_string(&mut normalized, "roomId", request.room_id.clone());
    insert_optional_string(
        &mut normalized,
        "rtcSessionId",
        request.rtc_session_id.clone(),
    );
    insert_optional_string(
        &mut normalized,
        "providerSessionId",
        request.provider_session_id.clone(),
    );
    insert_optional_string(
        &mut normalized,
        "nextCursor",
        next_cursor.map(str::to_string),
    );
    match request.query_kind {
        sdkwork_communication_rtc_service::RtcProviderQueryKind::RoomOnlineUsers => {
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
        sdkwork_communication_rtc_service::RtcProviderQueryKind::RoomState => {
            insert_optional_bool(&mut normalized, "roomExists", rtc_room_exists(body));
            insert_optional_string(&mut normalized, "providerRoomStatus", rtc_room_status(body));
        }
        sdkwork_communication_rtc_service::RtcProviderQueryKind::MediaSessionState => {
            insert_optional_string(
                &mut normalized,
                "providerSessionStatus",
                rtc_media_session_status(body),
            );
        }
        sdkwork_communication_rtc_service::RtcProviderQueryKind::RecordingArtifacts => {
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
        sdkwork_communication_rtc_service::RtcProviderQueryKind::QualitySamples => {
            insert_optional_u64(
                &mut normalized,
                "sampleCount",
                rtc_quality_sample_count(body),
            );
        }
    }
    JsonValue::Object(normalized)
}

fn insert_optional_string(map: &mut Map<String, JsonValue>, key: &str, value: Option<String>) {
    if let Some(value) = value {
        map.insert(key.to_string(), json!(value));
    }
}

fn insert_optional_u64(map: &mut Map<String, JsonValue>, key: &str, value: Option<u64>) {
    if let Some(value) = value {
        map.insert(key.to_string(), json!(value));
    }
}

fn insert_optional_bool(map: &mut Map<String, JsonValue>, key: &str, value: Option<bool>) {
    if let Some(value) = value {
        map.insert(key.to_string(), json!(value));
    }
}

fn format_request_id(request_id: Option<&str>) -> String {
    request_id
        .map(|request_id| format!(" requestId={request_id}"))
        .unwrap_or_default()
}
