//! Deepgram Nova-3 client (`docs/api/deepgram.md`, errors in `docs/api/errors.md`).
//!
//! Mapping and retry rules from VozClip
//! src/transcription/providers/DeepgramTranscriptionProvider.ts @ v1.4.0;
//! long-lived client and connection pre-warm from Phase 00 (finding F12).
//! Logs carry only durations, HTTP status and error codes — never the key,
//! the transcript or the URL query.

use std::time::{Duration, Instant};

use reqwest::{StatusCode, Url, header};

use super::keyterms::keyterms_from;
use crate::errors::ErrorCode;

pub const BASE_URL: &str = "https://api.deepgram.com";
pub const MODEL: &str = "nova-3";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const KEY_CHECK_TIMEOUT: Duration = Duration::from_secs(10);
const RETRY_DELAY: Duration = Duration::from_millis(800);

/// A failed transcription, in contract terms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TxError {
    pub code: ErrorCode,
    pub status: Option<u16>,
    pub retry_after_s: Option<u32>,
}

impl TxError {
    fn new(code: ErrorCode) -> Self {
        Self {
            code,
            status: None,
            retry_after_s: None,
        }
    }

    fn retryable(&self) -> bool {
        matches!(self.code, ErrorCode::Server | ErrorCode::NoNetwork)
    }

    /// Spanish message for notifications.
    pub fn message(&self) -> String {
        self.code.message(self.retry_after_s)
    }
}

impl std::fmt::Display for TxError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.code)?;
        if let Some(s) = self.status {
            write!(f, " (HTTP {s})")?;
        }
        Ok(())
    }
}

/// Result of `GET /v1/projects`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyCheck {
    Valid,
    Invalid,
    NoNetwork,
    Server(u16),
}

#[derive(Clone)]
pub struct DeepgramClient {
    http: reqwest::Client,
    base: Url,
    retry_delay: Duration,
}

impl std::fmt::Debug for DeepgramClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DeepgramClient")
            .field("base", &self.base.as_str())
            .finish()
    }
}

impl DeepgramClient {
    /// Production client against `api.deepgram.com`.
    pub fn new() -> Result<Self, TxError> {
        Self::with_options(BASE_URL, RETRY_DELAY, REQUEST_TIMEOUT)
    }

    /// Client against another base URL (tests), with its own retry delay and
    /// request timeout.
    pub fn with_options(
        base: &str,
        retry_delay: Duration,
        timeout: Duration,
    ) -> Result<Self, TxError> {
        let base = Url::parse(base).map_err(|_| TxError::new(ErrorCode::Unknown))?;
        let http = reqwest::Client::builder()
            .timeout(timeout)
            .connect_timeout(CONNECT_TIMEOUT)
            .pool_idle_timeout(Duration::from_secs(90))
            .user_agent(concat!("vozclip/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|_| TxError::new(ErrorCode::Unknown))?;
        Ok(Self {
            http,
            base,
            retry_delay,
        })
    }

    /// Exact listen URL: `model`, `language`, `smart_format`, `punctuate`,
    /// then one `keyterm` per term, in that order.
    pub fn listen_url(&self, language: &str, vocabulary: &str) -> Url {
        let mut url = self.base.clone();
        url.set_path("/v1/listen");
        {
            let mut q = url.query_pairs_mut();
            q.append_pair("model", MODEL);
            q.append_pair("language", language);
            q.append_pair("smart_format", "true");
            q.append_pair("punctuate", "true");
            for term in keyterms_from(vocabulary) {
                q.append_pair("keyterm", &term);
            }
        }
        url
    }

    /// Open the TLS connection while the user speaks (no auth; the response is
    /// ignored). Saves ≈ 0.8 s on the first real request.
    pub async fn prewarm(&self) {
        let t = Instant::now();
        let ok = self
            .http
            .head(self.base.clone())
            .timeout(KEY_CHECK_TIMEOUT)
            .send()
            .await
            .is_ok();
        log::debug!("deepgram prewarm {} ms ok={ok}", t.elapsed().as_millis());
    }

    /// Transcribe a 16 kHz mono PCM16 WAV. One retry after 800 ms on network
    /// and server errors. An empty transcript is returned as `Ok("")`.
    pub async fn transcribe(
        &self,
        key: &str,
        wav: Vec<u8>,
        language: &str,
        vocabulary: &str,
    ) -> Result<String, TxError> {
        let url = self.listen_url(language, vocabulary);
        match self.attempt(key, &url, wav.clone()).await {
            Err(e) if e.retryable() => {
                log::debug!("deepgram retry after {}", e);
                tokio::time::sleep(self.retry_delay).await;
                self.attempt(key, &url, wav).await
            }
            other => other,
        }
    }

    async fn attempt(&self, key: &str, url: &Url, wav: Vec<u8>) -> Result<String, TxError> {
        let t = Instant::now();
        let res = self
            .http
            .post(url.clone())
            .header(header::AUTHORIZATION, format!("Token {key}"))
            .header(header::CONTENT_TYPE, "audio/wav")
            .body(wav)
            .send()
            .await;
        let resp = match res {
            Ok(r) => r,
            Err(e) => {
                let code = if e.is_timeout() {
                    ErrorCode::Timeout
                } else {
                    ErrorCode::NoNetwork
                };
                log::info!("deepgram {} after {} ms", code, t.elapsed().as_millis());
                return Err(TxError::new(code));
            }
        };
        let status = resp.status();
        log::info!(
            "deepgram HTTP {} in {} ms",
            status.as_u16(),
            t.elapsed().as_millis()
        );
        if !status.is_success() {
            return Err(map_status(status, resp.headers()));
        }
        let v: serde_json::Value = resp.json().await.map_err(|_| TxError {
            status: Some(status.as_u16()),
            ..TxError::new(ErrorCode::Server)
        })?;
        v.pointer("/results/channels/0/alternatives/0/transcript")
            .and_then(|t| t.as_str())
            .map(|t| t.trim().to_string())
            .ok_or(TxError {
                status: Some(status.as_u16()),
                ..TxError::new(ErrorCode::Server)
            })
    }

    /// `GET /v1/projects`: 2xx valid, 401/403 invalid, else network/server.
    pub async fn validate_key(&self, key: &str) -> KeyCheck {
        let mut url = self.base.clone();
        url.set_path("/v1/projects");
        match self
            .http
            .get(url)
            .header(header::AUTHORIZATION, format!("Token {key}"))
            .timeout(KEY_CHECK_TIMEOUT)
            .send()
            .await
        {
            Err(_) => KeyCheck::NoNetwork,
            Ok(r) if r.status().is_success() => KeyCheck::Valid,
            Ok(r) if matches!(r.status().as_u16(), 401 | 403) => KeyCheck::Invalid,
            Ok(r) => KeyCheck::Server(r.status().as_u16()),
        }
    }
}

fn map_status(status: StatusCode, headers: &header::HeaderMap) -> TxError {
    let code = match status.as_u16() {
        401 | 403 => ErrorCode::InvalidKey,
        413 => ErrorCode::TooLarge,
        429 => ErrorCode::RateLimited,
        _ => ErrorCode::Server,
    };
    let retry_after_s = (code == ErrorCode::RateLimited)
        .then(|| headers.get(header::RETRY_AFTER))
        .flatten()
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v >= 0.0)
        .map(|v| v.ceil() as u32);
    TxError {
        code,
        status: Some(status.as_u16()),
        retry_after_s,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use wiremock::matchers::{header, method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    const KEY: &str = "dg-secret-key-1234567890";

    fn client(server: &MockServer) -> DeepgramClient {
        DeepgramClient::with_options(
            &server.uri(),
            Duration::from_millis(5),
            Duration::from_secs(2),
        )
        .unwrap()
    }

    fn ok_body(text: &str) -> serde_json::Value {
        serde_json::json!({ "results": { "channels": [ { "alternatives": [ { "transcript": text } ] } ] } })
    }

    async fn requests(server: &MockServer) -> usize {
        server
            .received_requests()
            .await
            .map(|r| r.len())
            .unwrap_or(0)
    }

    #[test]
    fn url_has_the_exact_parameter_order() {
        let c =
            DeepgramClient::with_options("https://api.deepgram.com", RETRY_DELAY, REQUEST_TIMEOUT)
                .unwrap();
        let u = c.listen_url("es", "Hyprland");
        let q = u.query().unwrap();
        assert!(
            q.starts_with("model=nova-3&language=es&smart_format=true&punctuate=true&keyterm=ssh")
        );
        assert!(q.ends_with("keyterm=Hyprland"));
        assert_eq!(u.path(), "/v1/listen");
        let en = c.listen_url("en", "");
        assert!(en.query().unwrap().starts_with("model=nova-3&language=en&"));
    }

    #[tokio::test]
    async fn success_sends_key_and_wav_headers() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/listen"))
            .and(query_param("model", "nova-3"))
            .and(query_param("language", "es"))
            .and(header("authorization", format!("Token {KEY}").as_str()))
            .and(header("content-type", "audio/wav"))
            .respond_with(ResponseTemplate::new(200).set_body_json(ok_body("  Hello world.  ")))
            .mount(&s)
            .await;
        let t = client(&s)
            .transcribe(KEY, vec![1, 2, 3], "es", "")
            .await
            .unwrap();
        assert_eq!(t, "Hello world.");
    }

    #[tokio::test]
    async fn empty_transcript_is_ok_empty() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(ok_body("")))
            .mount(&s)
            .await;
        assert_eq!(
            client(&s).transcribe(KEY, vec![], "es", "").await.unwrap(),
            ""
        );
    }

    async fn status_case(code: u16) -> (TxError, usize) {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(code).insert_header("retry-after", "6.2"))
            .mount(&s)
            .await;
        let e = client(&s)
            .transcribe(KEY, vec![], "es", "")
            .await
            .unwrap_err();
        (e, requests(&s).await)
    }

    #[tokio::test]
    async fn auth_errors_are_invalid_key_without_retry() {
        for code in [401, 403] {
            let (e, n) = status_case(code).await;
            assert_eq!(
                (e.code, e.status, n),
                (ErrorCode::InvalidKey, Some(code), 1)
            );
        }
    }

    #[tokio::test]
    async fn too_large_and_rate_limited() {
        let (e, n) = status_case(413).await;
        assert_eq!((e.code, n), (ErrorCode::TooLarge, 1));
        let (e, n) = status_case(429).await;
        assert_eq!(
            (e.code, e.retry_after_s, n),
            (ErrorCode::RateLimited, Some(7), 1)
        );
    }

    #[tokio::test]
    async fn server_error_is_retried_once() {
        let (e, n) = status_case(500).await;
        assert_eq!((e.code, e.status, n), (ErrorCode::Server, Some(500), 2));
    }

    #[tokio::test]
    async fn retry_recovers() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(502))
            .up_to_n_times(1)
            .mount(&s)
            .await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(ok_body("ok")))
            .mount(&s)
            .await;
        assert_eq!(
            client(&s).transcribe(KEY, vec![], "es", "").await.unwrap(),
            "ok"
        );
        assert_eq!(requests(&s).await, 2);
    }

    #[tokio::test]
    async fn bad_json_or_missing_transcript_is_server() {
        for body in [
            ResponseTemplate::new(200).set_body_string("nope"),
            ResponseTemplate::new(200).set_body_json(serde_json::json!({"results": {}})),
        ] {
            let s = MockServer::start().await;
            Mock::given(method("POST"))
                .respond_with(body)
                .mount(&s)
                .await;
            let e = client(&s)
                .transcribe(KEY, vec![], "es", "")
                .await
                .unwrap_err();
            assert_eq!(e.code, ErrorCode::Server);
            assert_eq!(requests(&s).await, 2);
        }
    }

    #[tokio::test]
    async fn timeout_is_not_retried() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_delay(Duration::from_millis(600)))
            .mount(&s)
            .await;
        let c = DeepgramClient::with_options(
            &s.uri(),
            Duration::from_millis(5),
            Duration::from_millis(200),
        )
        .unwrap();
        let e = c.transcribe(KEY, vec![], "es", "").await.unwrap_err();
        assert_eq!(e.code, ErrorCode::Timeout);
        assert_eq!(requests(&s).await, 1);
    }

    #[tokio::test]
    async fn unreachable_host_is_no_network_after_a_retry() {
        let c = DeepgramClient::with_options(
            "http://127.0.0.1:9",
            Duration::from_millis(5),
            Duration::from_secs(2),
        )
        .unwrap();
        let e = c.transcribe(KEY, vec![], "es", "").await.unwrap_err();
        assert_eq!(e.code, ErrorCode::NoNetwork);
        assert_eq!(c.validate_key(KEY).await, KeyCheck::NoNetwork);
    }

    #[tokio::test]
    async fn validate_key_results() {
        for (code, want) in [
            (200, KeyCheck::Valid),
            (401, KeyCheck::Invalid),
            (403, KeyCheck::Invalid),
            (500, KeyCheck::Server(500)),
        ] {
            let s = MockServer::start().await;
            Mock::given(method("GET"))
                .and(path("/v1/projects"))
                .and(header("authorization", format!("Token {KEY}").as_str()))
                .respond_with(ResponseTemplate::new(code))
                .mount(&s)
                .await;
            assert_eq!(client(&s).validate_key(KEY).await, want);
        }
    }

    // Log capture: the key and the transcript never reach a log line.
    static LINES: Mutex<Vec<String>> = Mutex::new(Vec::new());
    struct Capture;
    impl log::Log for Capture {
        fn enabled(&self, _: &log::Metadata) -> bool {
            true
        }
        fn log(&self, r: &log::Record) {
            LINES.lock().unwrap().push(format!("{}", r.args()));
        }
        fn flush(&self) {}
    }
    static CAPTURE: Capture = Capture;

    #[tokio::test]
    async fn logs_never_contain_the_key_or_the_transcript() {
        let _ = log::set_logger(&CAPTURE);
        log::set_max_level(log::LevelFilter::Trace);
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(ok_body("texto privado")))
            .mount(&s)
            .await;
        let c = client(&s);
        c.prewarm().await;
        c.transcribe(KEY, vec![], "es", "").await.unwrap();
        let lines = LINES.lock().unwrap().join("\n");
        assert!(lines.contains("deepgram HTTP 200"));
        assert!(
            !lines.contains(KEY) && !lines.contains("texto privado") && !lines.contains("keyterm")
        );
        assert!(!format!("{c:?}").contains(KEY));
    }
}
