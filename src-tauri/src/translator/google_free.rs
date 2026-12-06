use async_trait::async_trait;
use reqwest::StatusCode;
use serde::Deserialize;
use tokio_util::sync::CancellationToken;

use crate::config::ProviderKind;
use crate::error::AppError;
use crate::language_catalog::{is_valid_lang_code, normalize_source_lang, normalize_target_lang};
use crate::telemetry::SecretText;
use crate::translator::openai_compat::validate_endpoint_url;
use crate::translator::{TranslateRequest, TranslateResponse, Translator};

pub const DEFAULT_GOOGLE_FREE_BASE_URL: &str = "https://translate.googleapis.com";
pub const GOOGLE_FREE_MODEL_ID: &str = "google-translate-gtx";

#[derive(Clone)]
pub struct GoogleFreeTranslator {
    client: reqwest::Client,
    base_url: String,
}

impl GoogleFreeTranslator {
    pub fn new(client: reqwest::Client) -> Self {
        Self {
            client,
            base_url: DEFAULT_GOOGLE_FREE_BASE_URL.to_string(),
        }
    }

    pub fn new_with_base_url(
        client: reqwest::Client,
        base_url: String,
    ) -> Result<Self, AppError> {
        let validated = validate_endpoint_url(&base_url)?;
        Ok(Self {
            client,
            base_url: validated,
        })
    }

    fn endpoint(&self, source_lang: &str, target_lang: &str) -> Result<String, AppError> {
        let sl = normalize_source_lang(source_lang);
        let tl = normalize_target_lang(target_lang);
        if !is_valid_lang_code(&sl) || !is_valid_lang_code(&tl) {
            return Err(AppError::ConfigError(
                "Unsupported language code for Google Translate.".into(),
            ));
        }
        Ok(format!(
            "{}/translate_a/single?client=gtx&sl={}&tl={}&dt=t&dj=1",
            self.base_url.trim_end_matches('/'),
            sl,
            tl
        ))
    }
}

/// Percent-encodes UTF-8 bytes strictly according to RFC 3986 unreserved characters
/// (`A-Z`, `a-z`, `0-9`, `-`, `_`, `.`, `~`).
pub fn percent_encode_rfc3986(input: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(input.len() * 2);
    for &b in input.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0F) as usize] as char);
        }
    }
    out
}

#[derive(Deserialize)]
struct GoogleFreeResponse {
    #[serde(default)]
    sentences: Vec<GoogleFreeSentence>,
}

#[derive(Deserialize)]
struct GoogleFreeSentence {
    #[serde(default)]
    trans: Option<String>,
}

#[async_trait]
impl Translator for GoogleFreeTranslator {
    fn kind(&self) -> ProviderKind {
        ProviderKind::GoogleFree
    }

    fn model(&self) -> &str {
        GOOGLE_FREE_MODEL_ID
    }

    async fn translate(
        &self,
        req: TranslateRequest,
        cancel: CancellationToken,
    ) -> Result<TranslateResponse, AppError> {
        if cancel.is_cancelled() {
            return Err(AppError::Cancelled);
        }

        let url = self.endpoint(&req.source_lang, &req.target_lang)?;
        let form_body = format!("q={}", percent_encode_rfc3986(req.text.expose_secret()));

        let resp = self
            .client
            .post(url)
            .header("Content-Type", "application/x-www-form-urlencoded")
            .header("User-Agent", "Mozilla/5.0")
            .body(form_body)
            .send()
            .await
            .map_err(|err| {
                if err.is_timeout() {
                    AppError::Timeout
                } else {
                    AppError::NetworkUnavailable(
                        "Cannot reach Google Translate. Check your network connection.".into(),
                    )
                }
            })?;

        let status = resp.status();
        if status == StatusCode::TOO_MANY_REQUESTS {
            return Err(AppError::RateLimited);
        }
        if !status.is_success() {
            return Err(AppError::ProviderError(format!(
                "Google Translate returned status {}.",
                status.as_u16()
            )));
        }

        let parsed: GoogleFreeResponse = resp.json().await.map_err(|_| {
            AppError::ProviderError(
                "Google Translate returned an unexpected response format.".into(),
            )
        })?;

        let translated: String = parsed
            .sentences
            .into_iter()
            .filter_map(|seg| seg.trans)
            .collect();

        if translated.trim().is_empty() {
            return Err(AppError::ProviderError(
                "Google Translate returned an empty translation.".into(),
            ));
        }

        Ok(TranslateResponse {
            translated_text: SecretText::new(translated),
            provider: ProviderKind::GoogleFree,
            model: GOOGLE_FREE_MODEL_ID.to_string(),
            latency_ms: 0,
        })
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;
    use wiremock::matchers::{body_string, header, method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::config::Tone;
    use crate::translator::{build_http_client, execute_translation};

    fn test_client() -> reqwest::Client {
        build_http_client(true, false).expect("test client")
    }

    fn req(text: &str, sl: &str, tl: &str) -> TranslateRequest {
        TranslateRequest {
            request_id: Uuid::new_v4(),
            text: SecretText::new(text),
            source_lang: sl.to_string(),
            target_lang: tl.to_string(),
            tone: Tone::Neutral,
            max_input_chars: 5000,
        }
    }

    #[test]
    fn percent_encodes_utf8_and_reserved_chars() {
        assert_eq!(percent_encode_rfc3986("hello-world_1.0~"), "hello-world_1.0~");
        assert_eq!(percent_encode_rfc3986("Xin chào\n100%"), "Xin%20ch%C3%A0o%0A100%25");
    }

    #[tokio::test]
    async fn translates_vi_to_en_and_skips_non_trans_metadata() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/translate_a/single"))
            .and(query_param("client", "gtx"))
            .and(query_param("sl", "vi"))
            .and(query_param("tl", "en"))
            .and(query_param("dt", "t"))
            .and(query_param("dj", "1"))
            .and(header("content-type", "application/x-www-form-urlencoded"))
            .and(header("user-agent", "Mozilla/5.0"))
            .and(body_string("q=Xin%20ch%C3%A0o%20c%E1%BA%A3%20nh%C3%B3m"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "sentences": [
                    { "trans": "Hello ", "orig": "Xin chào " },
                    { "trans": "everyone", "orig": "cả nhóm" },
                    { "translit": "Xin chao ca nhom" }
                ]
            })))
            .mount(&server)
            .await;

        let translator =
            GoogleFreeTranslator::new_with_base_url(test_client(), server.uri()).expect("build");
        let resp = execute_translation(
            &translator,
            req("Xin chào cả nhóm", "vi", "en"),
            CancellationToken::new(),
        )
        .await
        .expect("translate vi->en");

        assert_eq!(resp.translated_text.expose_secret(), "Hello everyone");
        assert_eq!(resp.provider, ProviderKind::GoogleFree);
        assert_eq!(resp.model, GOOGLE_FREE_MODEL_ID);
    }

    #[tokio::test]
    async fn translates_vi_to_tet_and_preserves_multiline_newlines() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/translate_a/single"))
            .and(query_param("sl", "vi"))
            .and(query_param("tl", "tet"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "sentences": [
                    { "trans": "Bondia\n", "orig": "Chào buổi sáng\n" },
                    { "trans": "Ita di'ak ka?", "orig": "Bạn khỏe không?" }
                ]
            })))
            .mount(&server)
            .await;

        let translator =
            GoogleFreeTranslator::new_with_base_url(test_client(), server.uri()).expect("build");
        let resp = execute_translation(
            &translator,
            req("Chào buổi sáng\nBạn khỏe không?", "vi", "tet"),
            CancellationToken::new(),
        )
        .await
        .expect("translate vi->tet");

        assert_eq!(
            resp.translated_text.expose_secret(),
            "Bondia\nIta di'ak ka?"
        );
    }

    #[tokio::test]
    async fn maps_429_to_rate_limited() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/translate_a/single"))
            .respond_with(ResponseTemplate::new(429))
            .mount(&server)
            .await;

        let translator =
            GoogleFreeTranslator::new_with_base_url(test_client(), server.uri()).expect("build");
        let err = execute_translation(
            &translator,
            req("Xin chào", "vi", "en"),
            CancellationToken::new(),
        )
        .await
        .expect_err("expected rate limit");

        assert!(matches!(err, AppError::RateLimited));
    }

    #[tokio::test]
    async fn translates_vi_to_ja_and_auto_to_zh_cn() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/translate_a/single"))
            .and(query_param("sl", "vi"))
            .and(query_param("tl", "ja"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "sentences": [{ "trans": "おはようございます" }]
            })))
            .mount(&server)
            .await;

        Mock::given(method("POST"))
            .and(path("/translate_a/single"))
            .and(query_param("sl", "auto"))
            .and(query_param("tl", "zh-CN"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "sentences": [{ "trans": "早上好" }]
            })))
            .mount(&server)
            .await;

        let translator =
            GoogleFreeTranslator::new_with_base_url(test_client(), server.uri()).expect("build");

        let ja_resp = execute_translation(
            &translator,
            req("Chào buổi sáng", "vi", "ja"),
            CancellationToken::new(),
        )
        .await
        .expect("vi->ja");
        assert_eq!(ja_resp.translated_text.expose_secret(), "おはようございます");

        let zh_resp = execute_translation(
            &translator,
            req("Good morning", "auto", "zh-CN"),
            CancellationToken::new(),
        )
        .await
        .expect("auto->zh-CN");
        assert_eq!(zh_resp.translated_text.expose_secret(), "早上好");
    }
}
