use std::net::IpAddr;

use async_trait::async_trait;
use reqwest::{StatusCode, Url};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use crate::config::ProviderKind;
use crate::error::AppError;
use crate::telemetry::SecretText;
use crate::translator::prompt::build_translation_prompt;
use crate::translator::{TranslateRequest, TranslateResponse, Translator};

/// Returns `true` if `host` is a local loopback address (`localhost`, `127.0.0.1`, `::1`, `[::1]`).
pub fn is_loopback_host(host: &str) -> bool {
    let trimmed = host.trim().trim_start_matches('[').trim_end_matches(']');
    if trimmed.eq_ignore_ascii_case("localhost") {
        return true;
    }
    if let Ok(ip) = trimmed.parse::<IpAddr>() {
        return ip.is_loopback();
    }
    false
}

/// Validates an OpenAI-compatible base URL:
/// - Requires `https://` for any non-loopback host.
/// - Permits `http://` ONLY when host is `localhost`, `127.0.0.1`, or `::1`.
/// - Rejects embedded credentials, query strings, and URL fragments.
pub fn validate_endpoint_url(raw_url: &str) -> Result<String, AppError> {
    let trimmed = raw_url.trim();
    if trimmed.is_empty() {
        return Err(AppError::InvalidEndpoint(
            "Endpoint URL cannot be empty.".into(),
        ));
    }

    let parsed = Url::parse(trimmed).map_err(|_| {
        AppError::InvalidEndpoint("Endpoint URL is not a valid URL (include https://).".into())
    })?;

    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(AppError::InvalidEndpoint(
            "Endpoint URL must not contain embedded username or password.".into(),
        ));
    }
    if parsed.query().is_some() {
        return Err(AppError::InvalidEndpoint(
            "Endpoint URL must not contain a query string.".into(),
        ));
    }
    if parsed.fragment().is_some() {
        return Err(AppError::InvalidEndpoint(
            "Endpoint URL must not contain a fragment.".into(),
        ));
    }

    let host = parsed.host_str().ok_or_else(|| {
        AppError::InvalidEndpoint("Endpoint URL must include a valid hostname.".into())
    })?;

    match parsed.scheme() {
        "https" => {}
        "http" => {
            if !is_loopback_host(host) {
                return Err(AppError::InvalidEndpoint(
                    "Non-local endpoints must use https://. Plain http:// is only allowed for localhost / 127.0.0.1 / ::1."
                        .into(),
                ));
            }
        }
        _ => {
            return Err(AppError::InvalidEndpoint(
                "Endpoint URL must use https:// (or http:// for localhost).".into(),
            ));
        }
    }

    Ok(parsed.as_str().trim_end_matches('/').to_string())
}

pub fn is_loopback_url(base_url: &str) -> bool {
    Url::parse(base_url)
        .ok()
        .and_then(|u| u.host_str().map(is_loopback_host))
        .unwrap_or(false)
}

#[derive(Clone)]
pub struct OpenAiCompatibleTranslator {
    client: reqwest::Client,
    base_url: String,
    model: String,
    api_key: Option<SecretText>,
}

impl OpenAiCompatibleTranslator {
    pub fn new(
        client: reqwest::Client,
        base_url: String,
        model: String,
        api_key: Option<String>,
    ) -> Result<Self, AppError> {
        let validated_url = validate_endpoint_url(&base_url)?;
        let trimmed_model = model.trim();
        if trimmed_model.is_empty() {
            return Err(AppError::ConfigError(
                "OpenAI-Compatible model name cannot be empty.".into(),
            ));
        }

        let clean_key = api_key
            .map(|k| k.trim().to_string())
            .filter(|k| !k.is_empty())
            .map(SecretText::new);

        if clean_key.is_none() && !is_loopback_url(&validated_url) {
            return Err(AppError::MissingApiKey {
                provider: ProviderKind::OpenAiCompat.display_name().to_string(),
            });
        }

        Ok(Self {
            client,
            base_url: validated_url,
            model: trimmed_model.to_string(),
            api_key: clean_key,
        })
    }

    fn endpoint(&self) -> String {
        if self.base_url.ends_with("/chat/completions") {
            self.base_url.clone()
        } else {
            format!("{}/chat/completions", self.base_url)
        }
    }
}

#[derive(Serialize)]
struct OpenAiChatRequest<'a> {
    model: &'a str,
    temperature: f32,
    messages: Vec<OpenAiMessage<'a>>,
}

#[derive(Serialize)]
struct OpenAiMessage<'a> {
    role: &'a str,
    content: &'a str,
}

#[derive(Deserialize)]
struct OpenAiChatResponse {
    #[serde(default)]
    choices: Vec<OpenAiChoice>,
}

#[derive(Deserialize)]
struct OpenAiChoice {
    message: Option<OpenAiChoiceMessage>,
}

#[derive(Deserialize)]
struct OpenAiChoiceMessage {
    content: Option<String>,
}

#[async_trait]
impl Translator for OpenAiCompatibleTranslator {
    fn kind(&self) -> ProviderKind {
        ProviderKind::OpenAiCompat
    }

    fn model(&self) -> &str {
        &self.model
    }

    async fn translate(
        &self,
        req: TranslateRequest,
        cancel: CancellationToken,
    ) -> Result<TranslateResponse, AppError> {
        if cancel.is_cancelled() {
            return Err(AppError::Cancelled);
        }

        let built = build_translation_prompt(
            req.text.expose_secret(),
            &req.source_lang,
            &req.target_lang,
            req.tone,
        );

        let body = OpenAiChatRequest {
            model: &self.model,
            temperature: 0.2,
            messages: vec![
                OpenAiMessage {
                    role: "system",
                    content: &built.system_instruction,
                },
                OpenAiMessage {
                    role: "user",
                    content: &built.user_prompt,
                },
            ],
        };

        let mut request_builder = self.client.post(self.endpoint()).json(&body);
        if let Some(key) = &self.api_key {
            request_builder = request_builder.bearer_auth(key.expose_secret());
        }

        let resp = request_builder.send().await.map_err(|err| {
            if err.is_timeout() {
                AppError::Timeout
            } else {
                AppError::NetworkUnavailable(
                    "Cannot reach translation service. Check your network or endpoint URL.".into(),
                )
            }
        })?;

        let status = resp.status();
        if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
            return Err(AppError::AuthFailed(
                "API key was rejected (401/403). Verify your key in Settings.".into(),
            ));
        }
        if status == StatusCode::TOO_MANY_REQUESTS {
            return Err(AppError::RateLimited);
        }
        if !status.is_success() {
            return Err(AppError::ProviderError(format!(
                "Endpoint returned status {}.",
                status.as_u16()
            )));
        }

        let parsed: OpenAiChatResponse = resp.json().await.map_err(|_| {
            AppError::ProviderError(
                "Translation endpoint returned an unexpected response format.".into(),
            )
        })?;

        let text = parsed
            .choices
            .into_iter()
            .filter_map(|c| c.message)
            .filter_map(|m| m.content)
            .next()
            .unwrap_or_default();

        let trimmed = text.trim_matches(|c| c == '\r' || c == '\n').to_string();
        if trimmed.trim().is_empty() {
            return Err(AppError::ProviderError(
                "Endpoint returned an empty translation.".into(),
            ));
        }

        Ok(TranslateResponse {
            translated_text: SecretText::new(trimmed),
            provider: ProviderKind::OpenAiCompat,
            model: self.model.clone(),
            latency_ms: 0,
        })
    }
}
