//! Synchronous HTTP execution helper shared by provider OpenAPI query
//! executors.
//!
//! Provider adapter traits execute on the bounded provider worker pool owned by
//! the service host, so the shared blocking client never runs on an async
//! runtime thread. A single pooled client keeps TLS connections warm across
//! queries and a bounded timeout protects the worker pool.

use std::sync::OnceLock;
use std::time::Duration;

use reqwest::Method;
use reqwest::blocking::Client;

use crate::error::RtcContractError;

const DEFAULT_OPENAPI_TIMEOUT_MS: u64 = 15_000;
const MAX_OPENAPI_TIMEOUT_MS: u64 = 120_000;

/// Transport-neutral description of one signed provider OpenAPI request.
#[derive(Clone, Copy, Debug)]
pub struct RtcOpenApiHttpRequest<'a> {
    /// Provider kind used in error messages.
    pub provider: &'a str,
    /// HTTP method (`GET`, `POST`, ...).
    pub method: &'a str,
    /// Base endpoint URL.
    pub endpoint: &'a str,
    /// Optional signed path that overrides the endpoint path.
    pub path: Option<&'a str>,
    /// Signed request headers.
    pub headers: &'a [(String, String)],
    /// Query parameters in wire order.
    pub query: &'a [(String, String)],
    /// Request body, empty when absent.
    pub body: &'a str,
}

/// Raw provider OpenAPI response.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RtcOpenApiHttpResponse {
    /// HTTP status code.
    pub status_code: u16,
    /// UTF-8 lossy response body.
    pub body: String,
}

fn openapi_timeout_ms() -> u64 {
    std::env::var("SDKWORK_RTC_OPENAPI_TIMEOUT_MS")
        .ok()
        .and_then(|value| value.trim().parse::<u64>().ok())
        .filter(|value| *value > 0)
        .map(|value| value.min(MAX_OPENAPI_TIMEOUT_MS))
        .unwrap_or(DEFAULT_OPENAPI_TIMEOUT_MS)
}

fn shared_http_client() -> Result<&'static Client, RtcContractError> {
    static CLIENT: OnceLock<Result<Client, String>> = OnceLock::new();
    match CLIENT.get_or_init(|| {
        Client::builder()
            .timeout(Duration::from_millis(openapi_timeout_ms()))
            .build()
            .map_err(|error| error.to_string())
    }) {
        Ok(client) => Ok(client),
        Err(error) => Err(RtcContractError::Unavailable(format!(
            "provider OpenAPI HTTP client is unavailable: {error}"
        ))),
    }
}

/// Executes one signed provider OpenAPI request and returns the raw status
/// code and body.
///
/// # Errors
///
/// Returns [`RtcContractError::Unavailable`] when the endpoint or method is
/// invalid or the HTTP exchange fails.
pub fn execute_rtc_open_api_http_request(
    request: RtcOpenApiHttpRequest<'_>,
) -> Result<RtcOpenApiHttpResponse, RtcContractError> {
    let method = Method::from_bytes(request.method.trim().as_bytes()).map_err(|error| {
        RtcContractError::Unavailable(format!(
            "{} OpenAPI request method is invalid: {error}",
            request.provider
        ))
    })?;
    let mut url = reqwest::Url::parse(request.endpoint.trim()).map_err(|error| {
        RtcContractError::Unavailable(format!(
            "{} OpenAPI endpoint is invalid: {error}",
            request.provider
        ))
    })?;
    if let Some(path) = request.path.filter(|path| !path.is_empty()) {
        url.set_path(path);
    }
    if !request.query.is_empty() {
        url.query_pairs_mut().extend_pairs(request.query);
    }
    let client = shared_http_client()?;
    let mut builder = client.request(method, url);
    for (name, value) in request.headers {
        builder = builder.header(name.as_str(), value.as_str());
    }
    if !request.body.is_empty() {
        builder = builder.body(request.body.to_string());
    }
    let response = builder.send().map_err(|error| {
        RtcContractError::Unavailable(format!(
            "{} OpenAPI request failed: {error}",
            request.provider
        ))
    })?;
    let status_code = response.status().as_u16();
    let body = response.text().map_err(|error| {
        RtcContractError::Unavailable(format!(
            "{} OpenAPI response could not be read: {error}",
            request.provider
        ))
    })?;
    Ok(RtcOpenApiHttpResponse { status_code, body })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    use super::*;

    #[test]
    fn executes_signed_request_against_local_http_endpoint() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind local listener");
        let address = listener.local_addr().expect("local address");
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept request");
            let mut buffer = [0u8; 4096];
            let read = stream.read(&mut buffer).expect("read request");
            let received = String::from_utf8_lossy(&buffer[..read]).to_string();
            assert!(received.starts_with("POST /openapi/query?roomId=room-1&cursor=next HTTP/1.1"));
            assert!(received.contains("authorization: Bearer test-token"));
            assert!(received.ends_with("{\"action\":\"probe\"}"));
            let body = "{\"status\":\"ok\"}";
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            stream
                .write_all(response.as_bytes())
                .expect("write response");
        });

        let headers = vec![("authorization".to_string(), "Bearer test-token".to_string())];
        let query = vec![
            ("roomId".to_string(), "room-1".to_string()),
            ("cursor".to_string(), "next".to_string()),
        ];
        let response = execute_rtc_open_api_http_request(RtcOpenApiHttpRequest {
            provider: "test",
            method: "POST",
            endpoint: &format!("http://{address}/base"),
            path: Some("/openapi/query"),
            headers: &headers,
            query: &query,
            body: "{\"action\":\"probe\"}",
        })
        .expect("http request should complete");
        server.join().expect("server thread");

        assert_eq!(response.status_code, 200);
        assert_eq!(response.body, "{\"status\":\"ok\"}");
    }

    #[test]
    fn rejects_invalid_endpoint_and_method() {
        let endpoint_error = execute_rtc_open_api_http_request(RtcOpenApiHttpRequest {
            provider: "test",
            method: "GET",
            endpoint: "not a url",
            path: None,
            headers: &[],
            query: &[],
            body: "",
        })
        .expect_err("invalid endpoint must fail");
        assert!(endpoint_error.to_string().contains("endpoint is invalid"));

        let method_error = execute_rtc_open_api_http_request(RtcOpenApiHttpRequest {
            provider: "test",
            method: "BAD METHOD",
            endpoint: "http://127.0.0.1:1",
            path: None,
            headers: &[],
            query: &[],
            body: "",
        })
        .expect_err("invalid method must fail");
        assert!(method_error.to_string().contains("method is invalid"));
    }
}
