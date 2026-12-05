# ADR-004: Unified `Translator` Trait, Request Cancellation & Endpoint Security

- **Status:** Proposed (Awaiting Gate 2 Approval)
- **Date:** 2026-12-05
- **Author:** Software Architect (`architect` skill)

## Context
QuickTranslate must support:
1. **Google Gemini API** first, and an **OpenAI-compatible HTTP endpoint** second (enabling corporate on-prem LLMs such as vLLM, LiteLLM, or local Ollama) behind **one `Translator` interface** (`GEMINI.md` §2).
2. **Live Preview while typing (`FR-04`)** without wasting API quota, hitting rate limits, or letting an older slow HTTP response overwrite a newer translation (`R-03`).
3. **Strict `8 s` timeout (`GEMINI.md` §5)** and **strict secret/network hygiene** (`keyring` keychain storage, HTTPS enforcement, zero user-text logging).

## Options Ranked

### 1. Rust-Side Async `Translator` Trait + `reqwest` (`rustls-tls`) + `CancellationToken` (Rank #1 — Selected)
- **Mechanism:**
  - All LLM calls execute inside the Rust core (`src-tauri/src/translator/`), never inside WebView JavaScript.
  - `SessionOrchestrator` holds `Option<CancellationToken>` for the current preview request. Whenever a new `translate_preview` arrives (or user hits `Esc`), any previous token is cancelled immediately (`tokio::select!` drops the in-flight `reqwest` future).
  - Every `translate()` invocation is wrapped in `tokio::time::timeout(Duration::from_secs(8), ...)`.
  - **Endpoint URL Validation:**
    - `GeminiTranslator`: Fixed `https://generativelanguage.googleapis.com` host; API key passed exclusively in `x-goog-api-key` HTTP header (never query string).
    - `OpenAiCompatibleTranslator`: Parses `base_url` via `reqwest::Url`; requires `https://` scheme for all remote hosts, permitting `http://` **only** when host is loopback (`localhost`, `127.0.0.1`, `::1`) for local developer/on-prem testing on the same machine.
- **Pros:**
  - API keys never cross the IPC bridge into the WebView frontend (`security-reviewer` compliance).
  - WebView CSP can completely block external `connect-src`.
  - Clean polymorphic dispatch (`Arc<dyn Translator>`) makes adding future providers trivial.

### 2. Frontend `fetch()` Calls Directly from TypeScript WebView (Rank #2 — Rejected)
- **Pros:** Slightly less Rust boilerplate.
- **Cons:** Requires passing raw API keys into WebView memory, weakens CSP (`connect-src *` needed for custom on-prem URLs), and hits CORS failures against self-hosted on-prem LLM gateways.

## Decision
Implement **Option 1**: Rust-side `Translator` trait backed by `reqwest` (`rustls-tls`), `tokio-util` `CancellationToken` for live-preview superseding, `8 s` hard timeout, header-only auth, and strict HTTPS (loopback-only HTTP exception).

## Consequences
- Zero CORS issues with corporate/on-prem OpenAI-compatible endpoints.
- API keys remain strictly isolated inside Rust + OS Keychain (`keyring`).
- Fast typing produces at most one active in-flight LLM request after debounce (`500 ms`).
