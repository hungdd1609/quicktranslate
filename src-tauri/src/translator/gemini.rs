use async_trait::async_trait;
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use crate::config::ProviderKind;
use crate::error::AppError;
use crate::telemetry::SecretText;
use crate::translator::prompt::build_translation_prompt;
use crate::translator::{TranslateRequest, TranslateResponse, Translator};

pub const DEFAULT_GEMINI_BASE_URL: &str = "https://generativelanguage.googleapis.com";

pub fn validate_gemini_model(model: &str) -> Result<String, AppError> {
    let trimmed = model.trim();
    if trimmed.is_empty()
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return Err(AppError::InvalidEndpoint(
            "Invalid Gemini model name. Only ASCII letters, digits, '-', '_', and '.' are allowed."
                .into(),
        ));
    }
    Ok(trimmed.to_string())
}

#[derive(Clone)]
pub struct GeminiTranslator {
    client: reqwest::Client,
    api_key: SecretText,
    model: String,
    base_url: String,
}

impl GeminiTranslator {
    pub fn new(client: reqwest::Client, api_key: String, model: String) -> Result<Self, AppError> {
        Self::with_base_url(
            client,
            api_key,
            model,
            DEFAULT_GEMINI_BASE_URL.to_string(),
        )
    }

    pub fn with_base_url(
        client: reqwest::Client,
        api_key: String,
        model: String,
        base_url: String,
    ) -> Result<Self, AppError> {
        let trimmed_key = api_key.trim();
        if trimmed_key.is_empty() {
            return Err(AppError::MissingApiKey {
                provider: ProviderKind::Gemini.display_name().to_string(),
            });
        }
        let validated_model = validate_gemini_model(&model)?;

        Ok(Self {
            client,
            api_key: SecretText::new(trimmed_key),
            model: validated_model,
            base_url: base_url.trim_end_matches('/').to_string(),
        })
    }

    fn endpoint(&self) -> String {
        format!(
            "{}/v1beta/models/{}:generateContent",
            self.base_url, self.model
        )
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GeminiRequestBody<'a> {
    system_instruction: GeminiSystemInstruction<'a>,
    contents: Vec<GeminiContent<'a>>,
    generation_config: GeminiGenerationConfig,
}

#[derive(Serialize)]
struct GeminiSystemInstruction<'a> {
    parts: Vec<GeminiPart<'a>>,
}

#[derive(Serialize)]
struct GeminiContent<'a> {
    role: &'a str,
    parts: Vec<GeminiPart<'a>>,
}

#[derive(Serialize)]
struct GeminiPart<'a> {
    text: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GeminiGenerationConfig {
    temperature: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    thinking_config: Option<GeminiThinkingConfig>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GeminiThinkingConfig {
    thinking_budget: u32,
}

#[derive(Deserialize)]
struct GeminiResponseBody {
    #[serde(default)]
    candidates: Vec<GeminiCandidate>,
}

#[derive(Deserialize)]
struct GeminiCandidate {
    content: Option<GeminiCandidateContent>,
}

#[derive(Deserialize)]
struct GeminiCandidateContent {
    #[serde(default)]
    parts: Vec<GeminiCandidatePart>,
}

#[derive(Deserialize)]
struct GeminiCandidatePart {
    text: Option<String>,
}

#[async_trait]
impl Translator for GeminiTranslator {
    fn kind(&self) -> ProviderKind {
        ProviderKind::Gemini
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

        let thinking_config = if self.model.contains("2.5") {
            Some(GeminiThinkingConfig { thinking_budget: 0 })
        } else {
            None
        };

        let body = GeminiRequestBody {
            system_instruction: GeminiSystemInstruction {
                parts: vec![GeminiPart {
                    text: &built.system_instruction,
                }],
            },
            contents: vec![GeminiContent {
                role: "user",
                parts: vec![GeminiPart {
                    text: &built.user_prompt,
                }],
            }],
            generation_config: GeminiGenerationConfig {
                temperature: 0.2,
                thinking_config,
            },
        };

        let resp = self
            .client
            .post(self.endpoint())
            .header("x-goog-api-key", self.api_key.expose_secret())
            .json(&body)
            .send()
            .await
            .map_err(|err| {
                if err.is_timeout() {
                    AppError::Timeout
                } else {
                    AppError::NetworkUnavailable(
                        "Cannot reach Gemini API. Check your network connection.".into(),
                    )
                }
            })?;

        let status = resp.status();
        if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
            return Err(AppError::AuthFailed(
                "Gemini API key was rejected (401/403). Verify your key in Settings.".into(),
            ));
        }
        if status == StatusCode::TOO_MANY_REQUESTS {
            return Err(AppError::RateLimited);
        }
        if !status.is_success() {
            return Err(AppError::ProviderError(format!(
                "Gemini API returned status {}.",
                status.as_u16()
            )));
        }

        let parsed: GeminiResponseBody = resp.json().await.map_err(|_| {
            AppError::ProviderError("Gemini API returned an unexpected response format.".into())
        })?;

        let text = parsed
            .candidates
            .into_iter()
            .filter_map(|c| c.content)
            .flat_map(|c| c.parts)
            .filter_map(|p| p.text)
            .collect::<Vec<_>>()
            .join("");

        let trimmed = text.trim_matches(|c| c == '\r' || c == '\n').to_string();
        if trimmed.trim().is_empty() {
            return Err(AppError::ProviderError(
                "Gemini returned an empty translation.".into(),
            ));
        }

        Ok(TranslateResponse {
            translated_text: SecretText::new(trimmed),
            provider: ProviderKind::Gemini,
            model: self.model.clone(),
            latency_ms: 0,
        })
    }
}
