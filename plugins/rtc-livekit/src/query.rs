use sdkwork_communication_rtc_service::{
    RtcContractError, RtcProviderQueryKind, RtcProviderQueryRequest, RtcProviderQueryResult,
    first_array_len_from_paths, first_bool_from_paths, first_string_from_paths,
    first_u64_from_paths, insert_optional_bool, insert_optional_string, insert_optional_u64,
    json_scalar_string, parse_provider_query_response, provider_query_base_snapshot,
    string_array_from_paths, utc_now_rfc3339_millis,
};
use serde_json::{Value as JsonValue, json};

use crate::config::LivekitRtcProviderConfig;
use crate::open_api::{LivekitRtcOpenApiExecutor, build_livekit_request, request_snapshot};

const REQUEST_ID_PATHS: &[&[&str]] = &[
    &["requestId"],
    &["request_id"],
    &["requestID"],
    &["traceId"],
];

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
        REQUEST_ID_PATHS,
        livekit_provider_error,
    )?;
    let next_cursor = extract_next_cursor(&provider_body);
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
    if let Some(error) = body.get("error").or_else(|| body.get("Error")) {
        if error.is_object() {
            return Some((
                first_string_from_paths(
                    error,
                    &[&["code"], &["Code"], &["errorCode"], &["errCode"]],
                ),
                first_string_from_paths(
                    error,
                    &[&["message"], &["Message"], &["msg"], &["reason"]],
                ),
            ));
        }
        if let Some(message) = json_scalar_string(error) {
            return Some((None, Some(message)));
        }
    }
    let code = first_string_from_paths(body, &[&["code"], &["Code"], &["errorCode"]]);
    let message = first_string_from_paths(
        body,
        &[
            &["message"],
            &["Message"],
            &["msg"],
            &["reason"],
            &["detail"],
        ],
    );
    let code_is_error = code.as_deref().is_some_and(|code| {
        !matches!(
            code.trim().to_ascii_lowercase().as_str(),
            "0" | "200" | "ok" | "success"
        )
    });
    code_is_error.then_some((code, message))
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
        REQUEST_ID_PATHS,
    );
    let result = body
        .get("data")
        .or_else(|| body.get("Data"))
        .or_else(|| body.get("result"))
        .or_else(|| body.get("Result"))
        .unwrap_or(body);
    match request.query_kind {
        RtcProviderQueryKind::RoomOnlineUsers => {
            let participant_ids = string_array_from_paths(
                result,
                &[
                    &["participants"][..],
                    &["Participants"][..],
                    &["items"][..],
                    &["users"][..],
                ],
            );
            if !participant_ids.is_empty() {
                normalized.insert("participantIds".into(), json!(participant_ids));
            }
            let participant_count = first_u64_from_paths(
                result,
                &[&["total"][..], &["count"][..], &["participantCount"][..]],
            )
            .or_else(|| {
                normalized
                    .get("participantIds")
                    .and_then(JsonValue::as_array)
                    .map(|items| items.len() as u64)
            });
            insert_optional_u64(&mut normalized, "participantCount", participant_count);
        }
        RtcProviderQueryKind::RoomState => {
            let room_matches = request.room_id.as_deref().and_then(|room_id| {
                result
                    .as_array()
                    .or_else(|| result.get("rooms").and_then(JsonValue::as_array))
                    .map(|rooms| {
                        rooms.iter().any(|room| {
                            first_string_from_paths(
                                room,
                                &[&["name"], &["roomName"], &["sid"], &["id"]],
                            )
                            .as_deref()
                                == Some(room_id)
                        })
                    })
            });
            insert_optional_bool(
                &mut normalized,
                "roomExists",
                first_bool_from_paths(
                    result,
                    &[
                        &["exists"][..],
                        &["roomExists"][..],
                        &["room", "exists"][..],
                    ],
                )
                .or(room_matches),
            );
            insert_optional_string(
                &mut normalized,
                "providerRoomStatus",
                first_string_from_paths(
                    result,
                    &[
                        &["status"][..],
                        &["state"][..],
                        &["roomStatus"][..],
                        &["room", "status"][..],
                    ],
                ),
            );
        }
        RtcProviderQueryKind::MediaSessionState => {
            insert_optional_string(
                &mut normalized,
                "providerSessionStatus",
                first_string_from_paths(
                    result,
                    &[
                        &["status"][..],
                        &["state"][..],
                        &["sessionStatus"][..],
                        &["room", "status"][..],
                    ],
                ),
            );
        }
        RtcProviderQueryKind::RecordingArtifacts => {
            insert_optional_string(
                &mut normalized,
                "recordingId",
                first_string_from_paths(
                    result,
                    &[
                        &["egressId"][..],
                        &["egress_id"][..],
                        &["recordingId"][..],
                        &["recording_id"][..],
                        &["egressInfo", "egressId"][..],
                        &["items", "0", "egressId"][..],
                    ],
                ),
            );
            insert_optional_string(
                &mut normalized,
                "recordingStatus",
                first_string_from_paths(
                    result,
                    &[
                        &["status"][..],
                        &["state"][..],
                        &["egressStatus"][..],
                        &["egressInfo", "status"][..],
                    ],
                ),
            );
            insert_optional_u64(
                &mut normalized,
                "artifactCount",
                first_array_len_from_paths(
                    result,
                    &[
                        &["items"][..],
                        &["egresses"][..],
                        &["egressList"][..],
                        &["artifacts"][..],
                    ],
                ),
            );
        }
        RtcProviderQueryKind::QualitySamples => {
            insert_optional_u64(
                &mut normalized,
                "sampleCount",
                first_array_len_from_paths(
                    result,
                    &[
                        &["samples"][..],
                        &["qualitySamples"][..],
                        &["metrics"][..],
                        &["items"][..],
                    ],
                ),
            );
        }
    }
    JsonValue::Object(normalized)
}

fn extract_next_cursor(body: &JsonValue) -> Option<String> {
    first_string_from_paths(
        body,
        &[
            &["nextPageToken"],
            &["next_page_token"],
            &["nextCursor"],
            &["next_cursor"],
            &["nextToken"],
            &["cursor"],
            &["data", "nextCursor"],
            &["data", "nextPageToken"],
        ],
    )
}
