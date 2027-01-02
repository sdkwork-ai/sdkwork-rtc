use crate::RtcContractError;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RtcProviderWebhookVerifyRequest {
    pub headers: Vec<(String, String)>,
    pub raw_payload: String,
    pub signature_header: Option<String>,
    pub webhook_secret: String,
}

pub fn verify_provider_webhook_signature_hmac(
    request: RtcProviderWebhookVerifyRequest,
) -> Result<(), RtcContractError> {
    let signature = required_signature_header(&request)?;
    verify_hmac_sha256_payload(
        request.webhook_secret.as_str(),
        request.raw_payload.as_str(),
        signature.as_str(),
    )
}

pub fn verify_livekit_webhook_signature(
    request: RtcProviderWebhookVerifyRequest,
) -> Result<(), RtcContractError> {
    let signature = required_signature_header(&request)?;
    sdkwork_open_livekit::webhook::verify_webhook_signature(
        &request.webhook_secret,
        request.raw_payload.as_bytes(),
        signature.as_str(),
    )
    .map_err(|_| webhook_signature_failed())
}

pub fn required_signature_header(
    request: &RtcProviderWebhookVerifyRequest,
) -> Result<String, RtcContractError> {
    request
        .signature_header
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| {
            RtcContractError::Conflict(
                "RTC provider webhook signature header is missing".to_string(),
            )
        })
}

pub fn strip_bearer_prefix(signature: &str) -> &str {
    sdkwork_open_livekit::webhook::strip_bearer_prefix(signature)
}

pub fn verify_hmac_sha256_payload(
    secret: &str,
    payload: &str,
    signature: &str,
) -> Result<(), RtcContractError> {
    let signature = signature.trim();
    if signature.is_empty() {
        return Err(RtcContractError::Conflict(
            "RTC provider webhook signature is missing".to_string(),
        ));
    }
    sdkwork_open_core::webhook::verify_hmac_sha256_payload(secret, payload.as_bytes(), signature)
        .map_err(|_| webhook_signature_failed())
}

fn webhook_signature_failed() -> RtcContractError {
    RtcContractError::Conflict("RTC provider webhook signature verification failed".to_string())
}

pub fn sign_hmac_sha256_payload_hex(secret: &str, payload: &str) -> String {
    sdkwork_open_core::webhook::sign_hmac_sha256_hex(secret, payload.as_bytes())
}

const MAX_PROVIDER_WEBHOOK_AGE_MS: i64 = 10 * 60 * 1_000;
const MAX_PROVIDER_WEBHOOK_CLOCK_SKEW_MS: i64 = 60 * 1_000;

use crate::runtime_environment::rtc_requires_provider_webhook_timestamp;

pub fn validate_provider_webhook_freshness(
    occurred_at: Option<&str>,
) -> Result<(), RtcContractError> {
    let Some(occurred_at) = occurred_at.map(str::trim).filter(|value| !value.is_empty()) else {
        if rtc_requires_provider_webhook_timestamp() {
            return Err(RtcContractError::Conflict(
                "RTC provider webhook timestamp is required".to_string(),
            ));
        }
        return Ok(());
    };
    let now = sdkwork_utils_rust::now();
    let occurred = sdkwork_utils_rust::parse_datetime(occurred_at, None);
    let age_ms = match occurred {
        Some(occurred) => sdkwork_utils_rust::diff_millis(occurred, now),
        None => {
            let occurred_millis =
                parse_provider_webhook_timestamp_millis(occurred_at).ok_or_else(|| {
                    RtcContractError::Conflict(
                        "RTC provider webhook timestamp is invalid".to_string(),
                    )
                })?;
            sdkwork_utils_rust::to_unix_millis(now).saturating_sub(occurred_millis)
        }
    };
    if !(-MAX_PROVIDER_WEBHOOK_CLOCK_SKEW_MS..=MAX_PROVIDER_WEBHOOK_AGE_MS).contains(&age_ms) {
        return Err(RtcContractError::Conflict(
            "RTC provider webhook timestamp is outside the allowed replay window".to_string(),
        ));
    }
    Ok(())
}

fn parse_provider_webhook_timestamp_millis(value: &str) -> Option<i64> {
    let trimmed = value.trim();
    let numeric = trimmed.parse::<i128>().ok()?;
    let millis = match trimmed.trim_start_matches('-').len() {
        0..=10 => numeric.checked_mul(1_000)?,
        11..=13 => numeric,
        14..=16 => numeric / 1_000,
        17..=19 => numeric / 1_000_000,
        _ => return None,
    };
    i64::try_from(millis).ok()
}

#[cfg(test)]
mod freshness_tests {
    use super::*;

    #[test]
    fn validates_rfc3339_and_unix_epoch_provider_timestamps() {
        let now = sdkwork_utils_rust::now();
        let rfc3339 = sdkwork_utils_rust::format_datetime(now, None);
        validate_provider_webhook_freshness(Some(rfc3339.as_str())).expect("rfc3339 timestamp");
        let now_millis = sdkwork_utils_rust::to_unix_millis(now);
        let seconds = (now_millis / 1_000).to_string();
        validate_provider_webhook_freshness(Some(seconds.as_str())).expect("unix seconds");
        let millis = now_millis.to_string();
        validate_provider_webhook_freshness(Some(millis.as_str())).expect("unix millis");
    }

    #[test]
    fn rejects_stale_or_malformed_provider_timestamps() {
        let now_millis = sdkwork_utils_rust::to_unix_millis(sdkwork_utils_rust::now());
        let stale = ((now_millis - 3_600_000) / 1_000).to_string();
        assert!(validate_provider_webhook_freshness(Some(stale.as_str())).is_err());
        assert!(validate_provider_webhook_freshness(Some("not-a-timestamp")).is_err());
    }
}
