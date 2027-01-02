use sdkwork_communication_rtc_service::{
    RtcContractError, RtcProviderQueryKind, RtcProviderQueryRequest, RtcProviderQueryResult,
    first_array_len_from_paths, first_bool_from_paths, first_string_from_paths,
    first_u64_from_paths, insert_optional_bool, insert_optional_string, insert_optional_u64,
    json_scalar_string, parse_provider_query_response, provider_query_base_snapshot,
    string_array_from_paths, utc_now_rfc3339_millis,
};
use serde_json::{Value as JsonValue, json};

use crate::config::AliyunRtcProviderConfig;
use crate::open_api::{AliyunRtcOpenApiExecutor, build_aliyun_request, request_snapshot};

const REQUEST_ID_PATHS: &[&[&str]] = &[
    &["RequestId"],
    &["requestId"],
    &["RequestID"],
    &["TraceId"],
    &["traceId"],
    &["Data", "RequestId"],
];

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
        REQUEST_ID_PATHS,
        aliyun_provider_error,
    )?;
    let next_cursor = extract_next_cursor(&provider_body);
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
    if let Some(error) = body.get("Error").or_else(|| body.get("error")) {
        if error.is_object() {
            return Some((
                first_string_from_paths(
                    error,
                    &[&["Code"], &["code"], &["errorCode"], &["errCode"]],
                ),
                first_string_from_paths(
                    error,
                    &[&["Message"], &["message"], &["msg"], &["reason"]],
                ),
            ));
        }
        if let Some(message) = json_scalar_string(error) {
            return Some((None, Some(message)));
        }
    }
    let code = first_string_from_paths(
        body,
        &[
            &["Code"],
            &["code"],
            &["errorCode"],
            &["errCode"],
            &["Data", "Code"],
        ],
    );
    let message = first_string_from_paths(
        body,
        &[
            &["Message"],
            &["message"],
            &["msg"],
            &["reason"],
            &["detail"],
        ],
    );
    let success_false =
        first_bool_from_paths(body, &[&["Success"], &["success"], &["ok"]]) == Some(false);
    let code_is_error = code.as_deref().is_some_and(|code| {
        !matches!(
            code.trim().to_ascii_lowercase().as_str(),
            "0" | "200" | "ok" | "success"
        )
    });
    (success_false || code_is_error).then_some((code, message))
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
        REQUEST_ID_PATHS,
    );
    let result = body
        .get("Data")
        .or_else(|| body.get("data"))
        .or_else(|| body.get("Result"))
        .or_else(|| body.get("result"))
        .unwrap_or(body);
    match request.query_kind {
        RtcProviderQueryKind::RoomOnlineUsers => {
            let participant_ids = string_array_from_paths(
                result,
                &[
                    &["OnlineUsers"][..],
                    &["onlineUsers"][..],
                    &["UserList"][..],
                    &["userList"][..],
                    &["Users"][..],
                    &["users"][..],
                    &["Participants"][..],
                ],
            );
            if !participant_ids.is_empty() {
                normalized.insert("participantIds".into(), json!(participant_ids));
            }
            let participant_count = first_u64_from_paths(
                result,
                &[
                    &["TotalUser"][..],
                    &["TotalUsers"][..],
                    &["TotalCount"][..],
                    &["count"][..],
                    &["OnlineUserCount"][..],
                ],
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
            insert_optional_bool(
                &mut normalized,
                "roomExists",
                first_bool_from_paths(
                    result,
                    &[
                        &["Exists"][..],
                        &["exists"][..],
                        &["RoomExists"][..],
                        &["Channel", "Exists"][..],
                    ],
                ),
            );
            insert_optional_string(
                &mut normalized,
                "providerRoomStatus",
                first_string_from_paths(
                    result,
                    &[
                        &["Status"][..],
                        &["status"][..],
                        &["State"][..],
                        &["Channel", "Status"][..],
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
                        &["Status"][..],
                        &["status"][..],
                        &["SessionStatus"][..],
                        &["ChannelStatus"][..],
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
                        &["TaskId"][..],
                        &["taskId"][..],
                        &["JobId"][..],
                        &["jobId"][..],
                        &["RecordId"][..],
                        &["recordingId"][..],
                    ],
                ),
            );
            insert_optional_string(
                &mut normalized,
                "recordingStatus",
                first_string_from_paths(
                    result,
                    &[
                        &["Status"][..],
                        &["status"][..],
                        &["TaskStatus"][..],
                        &["RecordingStatus"][..],
                    ],
                ),
            );
            insert_optional_u64(
                &mut normalized,
                "artifactCount",
                first_array_len_from_paths(
                    result,
                    &[
                        &["RecordFiles"][..],
                        &["StorageFileList"][..],
                        &["Files"][..],
                        &["Artifacts"][..],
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
                        &["Data"][..],
                        &["Samples"][..],
                        &["samples"][..],
                        &["Metrics"][..],
                        &["QualityData"][..],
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
            &["NextToken"],
            &["nextToken"],
            &["NextPageToken"],
            &["NextCursor"],
            &["nextCursor"],
            &["Data", "NextToken"],
            &["data", "nextToken"],
            &["data", "nextCursor"],
        ],
    )
}
