use serde_json::{Map, Value as JsonValue, json};

use crate::{RtcContractError, RtcProviderQueryRequest};

pub fn parse_provider_query_response<F>(
    provider_label: &str,
    status_code: u16,
    body: &str,
    request_id_paths: &[&[&str]],
    provider_error: F,
) -> Result<JsonValue, RtcContractError>
where
    F: Fn(&JsonValue) -> Option<(Option<String>, Option<String>)>,
{
    let parsed = serde_json::from_str::<JsonValue>(body);
    let request_id = parsed
        .as_ref()
        .ok()
        .and_then(|body| first_string_from_paths(body, request_id_paths));
    if !(200..300).contains(&status_code) {
        return Err(RtcContractError::Unavailable(format!(
            "{provider_label} active query returned HTTP {status_code}{}",
            format_request_id(request_id.as_deref())
        )));
    }
    let body = parsed.map_err(|error| {
        RtcContractError::Unavailable(format!(
            "failed to parse {provider_label} active query response JSON: {error}"
        ))
    })?;
    if let Some((code, message)) = provider_error(&body) {
        return Err(RtcContractError::Unavailable(format!(
            "{provider_label} active query failed with provider error {}{}{}",
            code.unwrap_or_else(|| "unknown".into()),
            message
                .map(|message| format!(": {message}"))
                .unwrap_or_default(),
            format_request_id(request_id.as_deref())
        )));
    }
    Ok(body)
}

pub fn provider_query_base_snapshot(
    provider: &str,
    action: &str,
    request: &RtcProviderQueryRequest,
    body: &JsonValue,
    next_cursor: Option<&str>,
    request_id_paths: &[&[&str]],
) -> Map<String, JsonValue> {
    let mut normalized = Map::new();
    normalized.insert("provider".into(), json!(provider));
    normalized.insert("action".into(), json!(action));
    normalized.insert("status".into(), json!("synced"));
    insert_optional_string(
        &mut normalized,
        "requestId",
        first_string_from_paths(body, request_id_paths),
    );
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
    normalized
}

pub fn get_path<'a>(value: &'a JsonValue, path: &[&str]) -> Option<&'a JsonValue> {
    let mut current = value;
    for segment in path {
        current = current
            .as_array()
            .and_then(|items| {
                segment
                    .parse::<usize>()
                    .ok()
                    .and_then(|index| items.get(index))
            })
            .or_else(|| current.get(*segment))?;
    }
    Some(current)
}

pub fn first_string_from_paths(value: &JsonValue, paths: &[&[&str]]) -> Option<String> {
    paths
        .iter()
        .filter_map(|path| get_path(value, path))
        .find_map(json_scalar_string)
}

pub fn json_scalar_string(value: &JsonValue) -> Option<String> {
    match value {
        JsonValue::String(value) => Some(value.trim().to_string()),
        JsonValue::Number(value) => Some(value.to_string()),
        JsonValue::Bool(value) => Some(value.to_string()),
        _ => None,
    }
    .filter(|value| !value.is_empty())
}

pub fn first_u64_from_paths(value: &JsonValue, paths: &[&[&str]]) -> Option<u64> {
    paths
        .iter()
        .filter_map(|path| get_path(value, path))
        .find_map(|value| {
            value
                .as_u64()
                .or_else(|| value.as_str().and_then(|value| value.parse::<u64>().ok()))
        })
}

pub fn first_bool_from_paths(value: &JsonValue, paths: &[&[&str]]) -> Option<bool> {
    paths
        .iter()
        .filter_map(|path| get_path(value, path))
        .find_map(|value| {
            value.as_bool().or_else(|| {
                value
                    .as_str()
                    .and_then(|value| match value.trim().to_ascii_lowercase().as_str() {
                        "true" | "1" | "yes" => Some(true),
                        "false" | "0" | "no" => Some(false),
                        _ => None,
                    })
            })
        })
}

pub fn first_array_len_from_paths(value: &JsonValue, paths: &[&[&str]]) -> Option<u64> {
    paths
        .iter()
        .filter_map(|path| get_path(value, path))
        .find_map(|value| value.as_array().map(|items| items.len() as u64))
}

pub fn string_array_from_paths(value: &JsonValue, paths: &[&[&str]]) -> Vec<String> {
    paths
        .iter()
        .filter_map(|path| get_path(value, path))
        .find_map(|value| value.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    json_scalar_string(item).or_else(|| {
                        first_string_from_paths(
                            item,
                            &[
                                &["UserId"][..],
                                &["UserID"][..],
                                &["Uid"][..],
                                &["uid"][..],
                                &["id"][..],
                                &["identity"][..],
                                &["participantId"][..],
                                &["UserName"][..],
                            ],
                        )
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn insert_optional_string(map: &mut Map<String, JsonValue>, key: &str, value: Option<String>) {
    if let Some(value) = value {
        map.insert(key.to_string(), json!(value));
    }
}

pub fn insert_optional_u64(map: &mut Map<String, JsonValue>, key: &str, value: Option<u64>) {
    if let Some(value) = value {
        map.insert(key.to_string(), json!(value));
    }
}

pub fn insert_optional_bool(map: &mut Map<String, JsonValue>, key: &str, value: Option<bool>) {
    if let Some(value) = value {
        map.insert(key.to_string(), json!(value));
    }
}

fn format_request_id(request_id: Option<&str>) -> String {
    request_id
        .map(|request_id| format!(" requestId={request_id}"))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_paths_support_arrays_and_scalars() {
        let value = json!({
            "items": [
                {"egressId": "egress-1"},
                {"egressId": "egress-2"}
            ],
            "nextCursor": "cursor-2"
        });
        assert_eq!(
            first_string_from_paths(&value, &[&["items", "1", "egressId"]]),
            Some("egress-2".into())
        );
        assert_eq!(
            first_string_from_paths(&value, &[&["nextCursor"]]),
            Some("cursor-2".into())
        );
    }

    #[test]
    fn provider_query_response_rejects_non_2xx_and_provider_errors() {
        let error = parse_provider_query_response(
            "vendor",
            503,
            r#"{"requestId":"request-1"}"#,
            &[&["requestId"]],
            |_| None,
        )
        .expect_err("non-2xx must fail closed");
        assert!(error.to_string().contains("HTTP 503"));
        assert!(error.to_string().contains("request-1"));

        let error = parse_provider_query_response(
            "vendor",
            200,
            r#"{"code":"500","message":"bad"}"#,
            &[],
            |body| Some((Some("500".into()), Some("bad".into()))),
        )
        .expect_err("provider error payload must fail closed");
        assert!(error.to_string().contains("500"));
        assert!(error.to_string().contains("bad"));
    }
}
