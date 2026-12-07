pub mod gemini;
pub mod google_free;
pub mod openai_compat;
pub mod prompt;

use std::time::{Duration, Instant};

use async_trait::async_trait;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::config::{AppSettings, ProviderKind, SourceLanguage, TargetLanguage, Tone, TranslateResult};
use crate::error::AppError;
use crate::secrets::SecretManager;
use crate::telemetry::SecretText;
use crate::translator::gemini::GeminiTranslator;
use crate::translator::google_free::GoogleFreeTranslator;
use crate::translator::openai_compat::OpenAiCompatibleTranslator;

pub const TRANSLATION_TIMEOUT: Duration = Duration::from_secs(8);
pub const LOCAL_LLM_TRANSLATION_TIMEOUT: Duration = Duration::from_secs(25);

#[derive(Debug, Clone)]
pub struct TranslateRequest {
    pub request_id: Uuid,
    pub text: SecretText,
    pub source_lang: SourceLanguage,
    pub target_lang: TargetLanguage,
    pub tone: Tone,
    pub max_input_chars: usize,
}

#[derive(Debug, Clone)]
pub struct TranslateResponse {
    pub translated_text: SecretText,
    pub provider: ProviderKind,
    pub model: String,
    pub latency_ms: u64,
}

impl TranslateResponse {
    pub fn into_ipc_result(self) -> TranslateResult {
        TranslateResult {
            translated_text: self.translated_text.into_inner(),
            provider: self.provider,
            model: self.model,
            latency_ms: self.latency_ms,
        }
    }
}

#[async_trait]
pub trait Translator: Send + Sync {
    fn kind(&self) -> ProviderKind;
    fn model(&self) -> &str;

    fn default_timeout(&self) -> Duration {
        TRANSLATION_TIMEOUT
    }

    async fn translate(
        &self,
        req: TranslateRequest,
        cancel: CancellationToken,
    ) -> Result<TranslateResponse, AppError>;

    async fn health_check(&self) -> Result<TranslateResponse, AppError> {
        let req = TranslateRequest {
            request_id: Uuid::new_v4(),
            text: SecretText::new("Xin chào"),
            source_lang: "vi".to_string(),
            target_lang: "en".to_string(),
            tone: Tone::Neutral,
            max_input_chars: 100,
        };
        execute_translation(self, req, CancellationToken::new()).await
    }
}

/// Returns `true` when running inside a packaged macOS `.app` bundle that accidentally
/// inherited an ephemeral IDE tool-runner localhost proxy (`ANTIGRAVITY_SOURCE_METADATA`).
pub(crate) fn has_ephemeral_ide_proxy() -> bool {
    if std::env::var_os("ANTIGRAVITY_SOURCE_METADATA").is_none() {
        return false;
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.to_str().map(|s| s.contains(".app/Contents/MacOS/")))
        .unwrap_or(false)
}

/// Builds a hardened `reqwest::Client` that never follows HTTP redirects (`Policy::none()`)
/// so an `https://` provider cannot redirect to `http://` or internal SSRF targets.
pub fn build_http_client(no_proxy: bool, https_only: bool) -> Result<reqwest::Client, AppError> {
    build_http_client_inner(None, no_proxy, https_only)
}

/// Builds a hardened `reqwest::Client` with an explicit request timeout.
pub fn build_http_client_with_timeout(timeout: Duration) -> Result<reqwest::Client, AppError> {
    build_http_client_inner(Some(timeout), false, true)
}

pub(crate) fn build_http_client_inner(
    timeout: Option<Duration>,
    no_proxy: bool,
    https_only: bool,
) -> Result<reqwest::Client, AppError> {
    let mut builder = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .tcp_keepalive(Duration::from_secs(30))
        .https_only(https_only);
    if let Some(t) = timeout {
        builder = builder.timeout(t);
    }
    if no_proxy || has_ephemeral_ide_proxy() {
        builder = builder.no_proxy();
    }
    #[cfg(unix)]
    if let Ok(pem_bytes) = std::fs::read("/etc/ssl/cert.pem") {
        if let Ok(certs) = reqwest::Certificate::from_pem_bundle(&pem_bytes) {
            for cert in certs {
                builder = builder.add_root_certificate(cert);
            }
        }
    }
    builder
        .build()
        .map_err(|e| AppError::ConfigError(format!("Failed to build HTTP client: {e}")))
}

/// Builds a concrete `Translator` for the specified `ProviderKind`.
pub fn build_translator_for_provider(
    provider: ProviderKind,
    settings: &AppSettings,
    secrets: &SecretManager,
    client: &reqwest::Client,
) -> Result<Box<dyn Translator>, AppError> {
    let api_key = secrets.resolve_key(provider)?;
    match provider {
        ProviderKind::GoogleFree => Ok(Box::new(GoogleFreeTranslator::new(client.clone()))),
        ProviderKind::Gemini => {
            let key = api_key.ok_or_else(|| AppError::MissingApiKey {
                provider: ProviderKind::Gemini.display_name().to_string(),
            })?;
            Ok(Box::new(GeminiTranslator::new(
                client.clone(),
                key,
                settings.gemini.model.clone(),
            )?))
        }
        ProviderKind::OpenAiCompat => {
            let effective_client =
                if openai_compat::is_local_or_private_url(&settings.openai_compat.base_url) {
                    build_http_client(true, false)?
                } else {
                    client.clone()
                };
            Ok(Box::new(OpenAiCompatibleTranslator::new(
                effective_client,
                settings.openai_compat.base_url.clone(),
                settings.openai_compat.model.clone(),
                api_key,
            )?))
        }
        ProviderKind::Offline => Err(AppError::ConfigError(
            "Offline neural translation runs locally inside the WebView via qtmodel://. Download a language pack in Settings -> Provider & Offline Packs."
                .into(),
        )),
    }
}

/// Validates input, enforces provider timeout + cancellation, and emits redacted telemetry.
pub async fn execute_translation(
    translator: &(impl Translator + ?Sized),
    req: TranslateRequest,
    cancel: CancellationToken,
) -> Result<TranslateResponse, AppError> {
    execute_translation_with_timeout(translator, req, cancel, translator.default_timeout()).await
}

pub async fn execute_translation_with_timeout(
    translator: &(impl Translator + ?Sized),
    req: TranslateRequest,
    cancel: CancellationToken,
    timeout: Duration,
) -> Result<TranslateResponse, AppError> {
    if req.text.expose_secret().trim().is_empty() {
        return Err(AppError::InputEmpty);
    }

    let input_chars = req.text.char_len();
    if input_chars > req.max_input_chars {
        return Err(AppError::InputTooLong {
            len: input_chars,
            max: req.max_input_chars,
        });
    }

    if cancel.is_cancelled() {
        tracing::info!(
            request_id = %req.request_id,
            provider = ?translator.kind(),
            model = %translator.model(),
            source_lang = ?req.source_lang,
            target_lang = ?req.target_lang,
            tone = ?req.tone,
            input_chars,
            output_chars = 0usize,
            latency_ms = 0u64,
            outcome = "cancelled",
            "translation_aborted_before_start"
        );
        return Err(AppError::Cancelled);
    }

    let started = Instant::now();
    let request_id = req.request_id;
    let source_lang = req.source_lang.clone();
    let target_lang = req.target_lang.clone();
    let tone = req.tone;

    let result = tokio::select! {
        biased;
        _ = cancel.cancelled() => Err(AppError::Cancelled),
        timed = tokio::time::timeout(timeout, translator.translate(req, cancel.clone())) => {
            match timed {
                Ok(res) => res,
                Err(_) => Err(AppError::Timeout),
            }
        }
    };

    let latency_ms = started.elapsed().as_millis() as u64;

    match result {
        Ok(mut resp) => {
            resp.latency_ms = latency_ms;
            let output_chars = resp.translated_text.char_len();
            tracing::info!(
                request_id = %request_id,
                provider = ?translator.kind(),
                model = %translator.model(),
                source_lang = ?source_lang,
                target_lang = ?target_lang,
                tone = ?tone,
                input_chars,
                output_chars,
                latency_ms,
                outcome = "ok",
                "translation_completed"
            );
            Ok(resp)
        }
        Err(err) => {
            let outcome = match &err {
                AppError::Cancelled => "cancelled",
                AppError::Timeout => "timeout",
                other => other.code(),
            };
            tracing::info!(
                request_id = %request_id,
                provider = ?translator.kind(),
                model = %translator.model(),
                source_lang = ?source_lang,
                target_lang = ?target_lang,
                tone = ?tone,
                input_chars,
                output_chars = 0usize,
                latency_ms,
                outcome,
                "translation_failed"
            );
            Err(err)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::translator::openai_compat::validate_endpoint_url;
    use wiremock::matchers::{header, header_exists, method, path, query_param_is_missing};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn test_client() -> reqwest::Client {
        build_http_client(true, false).expect("test reqwest client")
    }

    fn sample_req(text: &str) -> TranslateRequest {
        TranslateRequest {
            request_id: Uuid::new_v4(),
            text: SecretText::new(text),
            source_lang: "vi".to_string(),
            target_lang: "en".to_string(),
            tone: Tone::Neutral,
            max_input_chars: 5000,
        }
    }

    #[tokio::test]
    async fn gemini_uses_header_auth_never_query_param_and_parses_response() {
        let server = MockServer::start().await;

        Mock::given(method("POST"))
            .and(path("/v1beta/models/gemini-2.5-flash:generateContent"))
            .and(header("x-goog-api-key", "secret-gemini-key"))
            .and(query_param_is_missing("key"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "candidates": [{
                    "content": {
                        "parts": [{ "text": "Good morning team!\n" }]
                    }
                }]
            })))
            .mount(&server)
            .await;

        let translator = GeminiTranslator::with_base_url(
            test_client(),
            "secret-gemini-key".into(),
            "gemini-2.5-flash".into(),
            server.uri(),
        )
        .expect("build gemini translator");

        let resp = execute_translation(
            &translator,
            sample_req("Chào buổi sáng cả nhóm!"),
            CancellationToken::new(),
        )
        .await
        .expect("translate success");

        assert_eq!(resp.translated_text.expose_secret(), "Good morning team!");
        assert_eq!(resp.provider, ProviderKind::Gemini);
        assert_eq!(resp.model, "gemini-2.5-flash");
    }

    #[test]
    fn openai_compat_endpoint_validation_enforces_https_except_local_lan_and_tailscale() {
        // Reject public internet plain HTTP
        assert!(matches!(
            validate_endpoint_url("http://api.example.com/v1"),
            Err(AppError::InvalidEndpoint(_))
        ));
        assert!(matches!(
            validate_endpoint_url("http://93.184.216.34:8000/v1"),
            Err(AppError::InvalidEndpoint(_))
        ));
        // 100.128.0.1 is outside Tailscale CGNAT 100.64.0.0/10 -> must be rejected over plain HTTP
        assert!(matches!(
            validate_endpoint_url("http://100.128.0.1:11434/v1"),
            Err(AppError::InvalidEndpoint(_))
        ));

        // Permit loopback, private LAN, and Tailscale CGNAT / MagicDNS HTTP
        assert_eq!(
            validate_endpoint_url("http://127.0.0.1:11434/v1").expect("127.0.0.1"),
            "http://127.0.0.1:11434/v1"
        );
        assert_eq!(
            validate_endpoint_url("http://localhost:1234/v1/").expect("localhost"),
            "http://localhost:1234/v1"
        );
        assert_eq!(
            validate_endpoint_url("http://[::1]:8080/v1").expect("::1"),
            "http://[::1]:8080/v1"
        );
        assert_eq!(
            validate_endpoint_url("http://192.168.1.50:11434/v1").expect("private LAN"),
            "http://192.168.1.50:11434/v1"
        );
        assert_eq!(
            validate_endpoint_url("http://100.76.152.91:11434/api/chat").expect("Tailscale CGNAT"),
            "http://100.76.152.91:11434/api/chat"
        );
        assert_eq!(
            validate_endpoint_url("http://macmini.tailnet.ts.net:11434").expect("Tailscale MagicDNS"),
            "http://macmini.tailnet.ts.net:11434"
        );

        // Permit remote HTTPS
        assert_eq!(
            validate_endpoint_url("https://llm.corp.example/v1").expect("https"),
            "https://llm.corp.example/v1"
        );
    }

    #[tokio::test]
    async fn ollama_native_api_chat_sends_think_false_and_strips_think_tags() {
        let server = MockServer::start().await;

        Mock::given(method("POST"))
            .and(path("/api/chat"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "message": {
                    "role": "assistant",
                    "content": "<think>\ninternal reasoning\n</think>\nHello from Mac mini Ollama!"
                }
            })))
            .mount(&server)
            .await;

        let translator = OpenAiCompatibleTranslator::new(
            test_client(),
            format!("{}/api/chat", server.uri()),
            "qwen3.5:9b".into(),
            None,
        )
        .expect("ollama native endpoint");

        let resp = execute_translation(
            &translator,
            sample_req("Xin chào"),
            CancellationToken::new(),
        )
        .await
        .expect("translate via /api/chat");

        assert_eq!(
            resp.translated_text.expose_secret(),
            "Hello from Mac mini Ollama!"
        );
    }

    #[tokio::test]
    async fn openai_compat_allows_empty_key_on_loopback_and_parses_response() {
        let server = MockServer::start().await; // binds on http://127.0.0.1:<port>

        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "choices": [{
                    "message": { "content": "Hello from local Ollama" }
                }]
            })))
            .mount(&server)
            .await;

        let translator = OpenAiCompatibleTranslator::new(
            test_client(),
            format!("{}/v1", server.uri()),
            "llama3.2".into(),
            None,
        )
        .expect("loopback allows empty key");

        let resp = execute_translation(
            &translator,
            sample_req("Xin chào"),
            CancellationToken::new(),
        )
        .await
        .expect("translate");

        assert_eq!(
            resp.translated_text.expose_secret(),
            "Hello from local Ollama"
        );
    }

    #[tokio::test]
    async fn openai_compat_sends_bearer_token_and_maps_401_and_429() {
        let server = MockServer::start().await;

        Mock::given(method("POST"))
            .and(path("/chat/completions"))
            .and(header("authorization", "Bearer bad-key"))
            .respond_with(ResponseTemplate::new(401))
            .mount(&server)
            .await;

        let translator_401 = OpenAiCompatibleTranslator::new(
            test_client(),
            server.uri(),
            "gpt-4o-mini".into(),
            Some("bad-key".into()),
        )
        .expect("build translator");

        let err_401 = execute_translation(
            &translator_401,
            sample_req("Xin chào"),
            CancellationToken::new(),
        )
        .await
        .expect_err("expected 401");
        assert!(matches!(err_401, AppError::AuthFailed(_)));

        let server_429 = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1beta/models/gemini-2.5-flash:generateContent"))
            .and(header_exists("x-goog-api-key"))
            .respond_with(ResponseTemplate::new(429))
            .mount(&server_429)
            .await;

        let gemini_429 = GeminiTranslator::with_base_url(
            test_client(),
            "valid-key".into(),
            "gemini-2.5-flash".into(),
            server_429.uri(),
        )
        .expect("build gemini");

        let err_429 = execute_translation(
            &gemini_429,
            sample_req("Xin chào"),
            CancellationToken::new(),
        )
        .await
        .expect_err("expected 429");
        assert!(matches!(err_429, AppError::RateLimited));
    }

    #[tokio::test]
    async fn enforces_timeout_and_cancellation_and_input_limits() {
        let server = MockServer::start().await;

        Mock::given(method("POST"))
            .and(path("/v1beta/models/gemini-2.5-flash:generateContent"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_delay(Duration::from_millis(250))
                    .set_body_json(serde_json::json!({
                        "candidates": [{ "content": { "parts": [{ "text": "Late" }] } }]
                    })),
            )
            .mount(&server)
            .await;

        let translator = GeminiTranslator::with_base_url(
            test_client(),
            "key".into(),
            "gemini-2.5-flash".into(),
            server.uri(),
        )
        .expect("build gemini");

        // Timeout test
        let timeout_err = execute_translation_with_timeout(
            &translator,
            sample_req("Xin chào"),
            CancellationToken::new(),
            Duration::from_millis(50),
        )
        .await
        .expect_err("expected timeout");
        assert!(matches!(timeout_err, AppError::Timeout));

        // Cancellation test
        let token = CancellationToken::new();
        let token_to_cancel = token.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(20)).await;
            token_to_cancel.cancel();
        });
        let cancel_err = execute_translation_with_timeout(
            &translator,
            sample_req("Xin chào"),
            token,
            Duration::from_secs(5),
        )
        .await
        .expect_err("expected cancelled");
        assert!(matches!(cancel_err, AppError::Cancelled));

        // InputTooLong guard (local before network)
        let mut long_req = sample_req(&"a".repeat(5001));
        long_req.max_input_chars = 5000;
        let len_err = execute_translation(&translator, long_req, CancellationToken::new())
            .await
            .expect_err("expected InputTooLong");
        assert!(matches!(
            len_err,
            AppError::InputTooLong {
                len: 5001,
                max: 5000
            }
        ));
    }

    #[test]
    fn openai_compat_endpoint_validation_rejects_credentials_query_and_fragment() {
        assert!(matches!(
            validate_endpoint_url("https://user:pass@api.openai.com/v1"),
            Err(AppError::InvalidEndpoint(_))
        ));
        assert!(matches!(
            validate_endpoint_url("https://user@api.openai.com/v1"),
            Err(AppError::InvalidEndpoint(_))
        ));
        assert!(matches!(
            validate_endpoint_url("https://api.openai.com/v1?key=leak"),
            Err(AppError::InvalidEndpoint(_))
        ));
        assert!(matches!(
            validate_endpoint_url("https://api.openai.com/v1#frag"),
            Err(AppError::InvalidEndpoint(_))
        ));
    }

    #[test]
    fn gemini_model_validation_rejects_path_traversal_and_query_chars() {
        assert!(matches!(
            GeminiTranslator::new(test_client(), "key".into(), "../../evil".into()),
            Err(AppError::InvalidEndpoint(_))
        ));
        assert!(matches!(
            GeminiTranslator::new(test_client(), "key".into(), "gemini-2.5-flash?key=1".into()),
            Err(AppError::InvalidEndpoint(_))
        ));
        assert!(matches!(
            GeminiTranslator::new(test_client(), "key".into(), "   ".into()),
            Err(AppError::InvalidEndpoint(_))
        ));
        assert!(GeminiTranslator::new(
            test_client(),
            "key".into(),
            "gemini-2.5-flash_preview.1".into()
        )
        .is_ok());
    }

    #[tokio::test]
    async fn http_client_does_not_follow_redirects() {
        let target_server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "choices": [{ "message": { "content": "SSRF reached" } }]
            })))
            .expect(0)
            .mount(&target_server)
            .await;

        let redirect_server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(
                ResponseTemplate::new(307).insert_header("location", target_server.uri()),
            )
            .mount(&redirect_server)
            .await;

        let translator = OpenAiCompatibleTranslator::new(
            test_client(),
            format!("{}/v1", redirect_server.uri()),
            "gpt-4o-mini".into(),
            None,
        )
        .expect("build translator");

        let err = execute_translation(&translator, sample_req("Xin chào"), CancellationToken::new())
            .await
            .expect_err("redirect must not be followed");
        assert!(matches!(err, AppError::ProviderError(_)));
    }
}
