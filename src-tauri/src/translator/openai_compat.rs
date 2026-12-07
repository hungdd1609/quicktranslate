use std::net::IpAddr;
use std::time::Duration;

use async_trait::async_trait;
use reqwest::{StatusCode, Url};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use crate::config::ProviderKind;
use crate::error::AppError;
use crate::telemetry::SecretText;
use crate::translator::prompt::build_translation_prompt;
use crate::translator::{
    TranslateRequest, TranslateResponse, Translator, LOCAL_LLM_TRANSLATION_TIMEOUT,
    TRANSLATION_TIMEOUT,
};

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

/// Returns `true` if `host` belongs to loopback, private RFC1918 LAN, IPv6 ULA/link-local,
/// Tailscale CGNAT (`100.64.0.0/10`), local mDNS (`*.local`), or Tailscale MagicDNS (`*.ts.net`).
pub fn is_local_or_private_host(host: &str) -> bool {
    if is_loopback_host(host) {
        return true;
    }
    let trimmed = host
        .trim()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .trim_end_matches('.');
    let lower = trimmed.to_ascii_lowercase();

    if lower == "host.docker.internal"
        || (lower.ends_with(".localhost") && lower.len() > ".localhost".len())
        || (lower.ends_with(".local") && lower.len() > ".local".len())
        || (lower.ends_with(".ts.net") && lower.len() > ".ts.net".len())
    {
        return true;
    }

    match trimmed.parse::<IpAddr>() {
        Ok(IpAddr::V4(v4)) => {
            let octets = v4.octets();
            // Tailscale uses Carrier-Grade NAT space 100.64.0.0/10 (100.64.0.0 - 100.127.255.255)
            // over encrypted WireGuard tunnels.
            let is_tailscale_cgnat = octets[0] == 100 && (octets[1] & 0b1100_0000) == 0b0100_0000;
            v4.is_loopback() || v4.is_private() || v4.is_link_local() || is_tailscale_cgnat
        }
        Ok(IpAddr::V6(v6)) => {
            let seg0 = v6.segments()[0];
            let is_ula = (seg0 & 0xfe00) == 0xfc00;
            let is_link_local = (seg0 & 0xffc0) == 0xfe80;
            v6.is_loopback() || is_ula || is_link_local
        }
        Err(_) => false,
    }
}

/// Validates an OpenAI-compatible or local Ollama base URL:
/// - Requires `https://` for any public internet host.
/// - Permits `http://` for loopback, private LAN (`10.x`, `172.16-31.x`, `192.168.x`),
///   and Tailscale (`100.64.0.0/10`, `*.ts.net`) hosts.
/// - Rejects embedded credentials, query strings, and URL fragments.
pub fn validate_endpoint_url(raw_url: &str) -> Result<String, AppError> {
    let trimmed = raw_url.trim();
    if trimmed.is_empty() {
        return Err(AppError::InvalidEndpoint(
            "Endpoint URL cannot be empty.".into(),
        ));
    }

    let parsed = Url::parse(trimmed).map_err(|_| {
        AppError::InvalidEndpoint("Endpoint URL is not a valid URL (include https:// or http://).".into())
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
            if !is_local_or_private_host(host) {
                return Err(AppError::InvalidEndpoint(
                    "Public internet endpoints must use https://. Plain http:// is only allowed for localhost, private LAN, or Tailscale addresses."
                        .into(),
                ));
            }
        }
        _ => {
            return Err(AppError::InvalidEndpoint(
                "Endpoint URL must use https:// (or http:// for localhost / LAN / Tailscale)."
                    .into(),
            ));
        }
    }

    Ok(parsed.as_str().trim_end_matches('/').to_string())
}

pub fn is_loopback_url(base_url: &str) -> bool {
    Url::parse(base_url.trim())
        .ok()
        .and_then(|u| u.host_str().map(is_loopback_host))
        .unwrap_or(false)
}

pub fn is_local_or_private_url(base_url: &str) -> bool {
    Url::parse(base_url.trim())
        .ok()
        .and_then(|u| u.host_str().map(is_local_or_private_host))
        .unwrap_or(false)
}

/// Strips any `<think>...</think>` reasoning blocks emitted by local reasoning models
/// so only the clean final translation is returned.
pub fn strip_thinking_blocks(raw: &str) -> String {
    let mut current = raw.to_string();
    loop {
        let lower = current.to_ascii_lowercase();
        if let Some(start) = lower.find("<think>") {
            if let Some(rel_end) = lower[start + 7..].find("</think>") {
                let end = start + 7 + rel_end + 8;
                current.replace_range(start..end, "");
                continue;
            }
        }
        break;
    }
    current
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EndpointWireMode {
    /// Native Ollama `/api/chat` (`think: false`, `keep_alive: "60m"`, `presence_penalty: 0.0`).
    OllamaNativeChat,
    /// Ollama's `/v1/chat/completions` (`reasoning_effort: "none"`, `think: false`).
    OllamaOpenAiCompat,
    /// Standard OpenAI `/v1/chat/completions` (`model`, `temperature`, `messages` only).
    StandardOpenAi,
}

#[derive(Clone)]
pub struct OpenAiCompatibleTranslator {
    client: reqwest::Client,
    endpoint_url: String,
    wire_mode: EndpointWireMode,
    is_local_network: bool,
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

        let is_local_network = is_local_or_private_url(&validated_url);
        if clean_key.is_none() && !is_local_network {
            return Err(AppError::MissingApiKey {
                provider: ProviderKind::OpenAiCompat.display_name().to_string(),
            });
        }

        let (endpoint_url, wire_mode) = resolve_endpoint_and_mode(&validated_url);

        Ok(Self {
            client,
            endpoint_url,
            wire_mode,
            is_local_network,
            model: trimmed_model.to_string(),
            api_key: clean_key,
        })
    }

    pub fn is_local_network(&self) -> bool {
        self.is_local_network
    }

    pub async fn complete_chat(
        &self,
        system_prompt: &str,
        user_prompt: &str,
        cancel: &CancellationToken,
    ) -> Result<String, AppError> {
        if cancel.is_cancelled() {
            return Err(AppError::Cancelled);
        }

        let messages = vec![
            ChatMessage {
                role: "system",
                content: system_prompt,
            },
            ChatMessage {
                role: "user",
                content: user_prompt,
            },
        ];

        let mut request_builder = match self.wire_mode {
            EndpointWireMode::OllamaNativeChat => {
                let body = OllamaNativeChatRequest {
                    model: &self.model,
                    stream: false,
                    think: false,
                    keep_alive: "60m",
                    options: OllamaModelOptions {
                        temperature: 0.1,
                        presence_penalty: 0.0,
                    },
                    messages,
                };
                self.client.post(&self.endpoint_url).json(&body)
            }
            EndpointWireMode::OllamaOpenAiCompat => {
                let body = OllamaOpenAiChatRequest {
                    model: &self.model,
                    temperature: 0.1,
                    reasoning_effort: "none",
                    think: false,
                    messages,
                };
                self.client.post(&self.endpoint_url).json(&body)
            }
            EndpointWireMode::StandardOpenAi => {
                let body = OpenAiChatRequest {
                    model: &self.model,
                    temperature: 0.1,
                    messages,
                };
                self.client.post(&self.endpoint_url).json(&body)
            }
        };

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

        let parsed: UnifiedChatResponse = resp.json().await.map_err(|_| {
            AppError::ProviderError(
                "Translation endpoint returned an unexpected response format.".into(),
            )
        })?;

        let raw_text = parsed
            .choices
            .into_iter()
            .filter_map(|c| c.message)
            .filter_map(|m| m.content)
            .next()
            .or_else(|| parsed.message.and_then(|m| m.content))
            .unwrap_or_default();

        let cleaned = strip_thinking_blocks(&raw_text);
        let trimmed = cleaned.trim_matches(|c| c == '\r' || c == '\n').to_string();
        if trimmed.trim().is_empty() {
            return Err(AppError::ProviderError(
                "Endpoint returned an empty translation.".into(),
            ));
        }

        Ok(trimmed)
    }
}

fn resolve_endpoint_and_mode(validated_url: &str) -> (String, EndpointWireMode) {
    if let Ok(parsed) = Url::parse(validated_url) {
        let path = parsed.path().trim_end_matches('/');
        let is_ollama_port = parsed.port() == Some(11434);

        if path.ends_with("/api/chat") {
            return (validated_url.to_string(), EndpointWireMode::OllamaNativeChat);
        }
        if path.ends_with("/api") {
            return (
                format!("{validated_url}/chat"),
                EndpointWireMode::OllamaNativeChat,
            );
        }
        if is_ollama_port && path.is_empty() {
            return (
                format!("{validated_url}/api/chat"),
                EndpointWireMode::OllamaNativeChat,
            );
        }
        if is_ollama_port {
            let url = if validated_url.ends_with("/chat/completions") {
                validated_url.to_string()
            } else {
                format!("{validated_url}/chat/completions")
            };
            return (url, EndpointWireMode::OllamaOpenAiCompat);
        }
    }

    let url = if validated_url.ends_with("/chat/completions") {
        validated_url.to_string()
    } else {
        format!("{validated_url}/chat/completions")
    };
    (url, EndpointWireMode::StandardOpenAi)
}

#[derive(Serialize)]
struct OpenAiChatRequest<'a> {
    model: &'a str,
    temperature: f32,
    messages: Vec<ChatMessage<'a>>,
}

#[derive(Serialize)]
struct OllamaOpenAiChatRequest<'a> {
    model: &'a str,
    temperature: f32,
    reasoning_effort: &'a str,
    think: bool,
    messages: Vec<ChatMessage<'a>>,
}

#[derive(Serialize)]
struct OllamaNativeChatRequest<'a> {
    model: &'a str,
    stream: bool,
    think: bool,
    keep_alive: &'a str,
    options: OllamaModelOptions,
    messages: Vec<ChatMessage<'a>>,
}

#[derive(Serialize)]
struct OllamaModelOptions {
    temperature: f32,
    presence_penalty: f32,
}

#[derive(Serialize)]
struct ChatMessage<'a> {
    role: &'a str,
    content: &'a str,
}

#[derive(Deserialize)]
struct UnifiedChatResponse {
    #[serde(default)]
    choices: Vec<OpenAiChoice>,
    #[serde(default)]
    message: Option<OpenAiChoiceMessage>,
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

    fn default_timeout(&self) -> Duration {
        if self.is_local_network {
            LOCAL_LLM_TRANSLATION_TIMEOUT
        } else {
            TRANSLATION_TIMEOUT
        }
    }

    async fn translate(
        &self,
        req: TranslateRequest,
        cancel: CancellationToken,
    ) -> Result<TranslateResponse, AppError> {
        let built = build_translation_prompt(
            req.text.expose_secret(),
            &req.source_lang,
            &req.target_lang,
            req.tone,
        );

        let trimmed = self
            .complete_chat(&built.system_instruction, &built.user_prompt, &cancel)
            .await?;

        Ok(TranslateResponse {
            translated_text: SecretText::new(trimmed),
            provider: ProviderKind::OpenAiCompat,
            model: self.model.clone(),
            latency_ms: 0,
        })
    }
}
