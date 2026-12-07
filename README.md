# QuickTranslate (`v0.6.0`)

Cross-platform desktop translation & dictionary utility (**macOS Menu Bar** + **Windows System Tray**) built with **Tauri 2 (Rust)** and **React 19 + TypeScript**.

QuickTranslate combines two **completely independent** workflows in one lightweight (`~10 MB`) native app:

1. **Outbound Chat / Typing Translation (`Floating Translate Bar`):**
   - **Auto-Input Mode (`ON` — Gboard / Samsung Keyboard style):** Start typing into *any* external input box or chat app (Teams, WhatsApp, Slack, Telegram, Zalo, Gmail, Outlook, Jira, Chrome, Notes) → QuickTranslate automatically captures your keystrokes into a floating translate bar near your cursor, previews the translation live, and inserts the translated text directly into the target field on `Enter` (**without auto-sending**). Leading `Space` is passed straight through so consecutive sentences never stick together, and password fields (`AXSecureTextField`) are strictly ignored.
   - **Standalone Mode (`OFF` — `Cmd + ;` / `Ctrl + ;` quick toggle):** Disables global keyboard interception and operates as a clean standalone translation window with 1-click / `Enter` copy to clipboard.
2. **Inbound Reading Translation (`Mouse Selection Tooltip`):**
   - Highlight any word, phrase, or paragraph with your mouse (drag selection or double/triple-click) in any app → a **non-focus-stealing Floating Tooltip** appears right beside your cursor:
     - **Single Word (`📖 Dictionary`):** Headword, IPA phonetic transcription, pronunciation audio (`🔊`), primary translation, grouped parts of speech (`noun`, `verb`, `adjective`, ...) with meanings & translated usage notes, and bilingual usage example sentences.
     - **Phrase / Sentence / Paragraph (`💬 Sentence`):** Clean translated meaning preserving line breaks, with 1-click Copy and instant target-language switching.
   - **Independent Language Configuration:** Reading Tooltip always auto-detects the source language (`Auto`) and translates into your personal **Reading Language** (`selectionTargetLang`, e.g. `Vietnamese`), completely independent from your **Chat Input / Output Languages** (`sourceLang` → `targetLang`).

---

## Key Highlights (`v0.1.0` → `v0.6.0`)

- **105+ Languages + `★ Popular` Top 10 Global Communities:**
  - Pinned quick-select chips & Menu Bar / Tooltip priority slots for **Vietnamese (`vi`)**, **English (`en`)**, **Chinese Simplified (`zh-CN`)**, **Japanese (`ja`)**, **Korean (`ko`)**, **Spanish (`es`)**, **French (`fr`)**, **Portuguese (`pt`)**, **Russian (`ru`)**, and **Indonesian (`id`)**, plus instant search across 105+ Google Translate languages (including `Tetum`, `Traditional Chinese`, `Arabic`, `Hindi`, `Thai`, `German`, etc.) by English name, native script, ISO code, or Vietnamese keywords.
- **4 Translation Engines + Automatic Offline Neural Fallback:**
  1. **Google Translate (`GoogleFree` — Default):** Fast, built-in, zero API key required.
  2. **Google Gemini AI (`Gemini`):** Tone-aware (`Neutral`, `Formal`, `Casual`) via `gemini-2.5-flash`.
  3. **OpenAI-Compatible / Local LLM (`OpenAiCompat`):** Cloud gateways, vLLM, LiteLLM, or local **Ollama / LM Studio** on `localhost`.
  4. **Offline Neural Engine (`Offline` + Auto-Fallback):** Download quantized MarianNMT (`Opus-MT` ONNX WASM) packs for 17 language families (`vi`, `zh`, `ja`, `ko`, `es`, `fr`, `pt`, `ru`, `id`, `de`, `it`, `nl`, `ar`, `th`, `lo`, `km`, `tr` + built-in `en` hub), served 100% locally over custom `qtmodel://` protocol. Supports direct `X ↔ EN` and 2-hop `X → EN → Y` offline pivot translation, automatically kicking in (`⚡ Offline Fallback`) whenever Wi-Fi/network drops.
- **10-Language Native UI Localization (`i18n` — Default `English`):**
  - Full interface & OS Tray Menu localization across `English`, `Tiếng Việt`, `中文 (简体)`, `日本語`, `한국어`, `Español`, `Français`, `Português`, `Русский`, `Bahasa Indonesia`, plus `Auto (System)` OS locale detection — switchable live in `0 ms` without restarting.
- **Privacy & Security by Design:**
  - API keys stored exclusively in **macOS Keychain** / **Windows Credential Manager** (`keyring`) or environment variables.
  - Zero raw user-text logging (`SecretText` redacts all payloads to character counts and request UUIDs).
  - Deterministic **Clipboard Guard** backs up and restores pre-existing plain text or RGBA images around paste/selection fallback operations.
  - Local 20-item translation history is **OFF (opt-in)** by default (`0600` file permissions on Unix).

---

## Default Keyboard Shortcuts

| Action | macOS | Windows | Customizable |
|---|---|---|---|
| Open / Focus Floating Translate Bar | `Cmd + Option + T` | `Ctrl + Alt + T` | Yes (`Settings → Shortcuts & Behavior`) |
| Toggle Auto-Input Mode (`ON` ↔ `OFF`) | `Cmd + ;` | `Ctrl + ;` | Yes (`Cmd/Ctrl + ;`, `E`, `'`, `.`, `/`, ...) |
| Commit / Insert Translation (or Copy in `OFF` mode) | `Enter` | `Enter` | Built-in (`IME composition safe`) |
| Insert Newline in Source Input | `Shift + Enter` | `Shift + Enter` | Built-in |
| Dismiss Bar / Selection Tooltip | `Esc` | `Esc` | Built-in |

---

## Project Structure

```text
quicktranslate/
├── src/                          # React 19 + TypeScript + Vite WebView UI
│   ├── components/               # Searchable LanguagePicker (★ Popular + Recent + 105+ grid)
│   ├── hooks/                    # Vietnamese Telex/VNI/CJK IME-safe input hook
│   ├── i18n/                     # 10-language UI localization (default English + Auto OS)
│   ├── lib/                      # Typed Tauri IPC, language & offline catalogs, ONNX WASM engine
│   ├── styles/                   # Glassmorphic dark UI & responsive no-wrap layout rules
│   └── windows/
│       ├── FloatingBar/          # Outbound Chat / Typing Floating Translate Bar
│       ├── SelectionTooltip/     # Inbound Mouse Selection Dictionary & Sentence Tooltip
│       └── Settings/             # 5-tab Preferences, Offline Pack Manager & OS Permissions
├── src-tauri/                    # Rust Core (Tauri 2)
│   └── src/
│       ├── clipboard_guard.rs    # Text & RGBA image clipboard snapshot/restore guard
│       ├── config.rs             # Schema v6 settings & opt-in 20-item FIFO history (0600 perms)
│       ├── i18n.rs               # OS locale detection & 10-language Tray/dictionary labels
│       ├── input_watcher/        # OS-level auto-keystroke intercept & hybrid AX/Cmd+C selection
│       ├── language_catalog.rs   # 105+ BCP-47 catalog & Top 10 Popular Community Languages
│       ├── offline.rs            # Streaming Hugging Face ONNX pack manager & qtmodel:// resolver
│       ├── orchestrator.rs       # Multi-window session, focus, hotkey & monitor clamping
│       ├── os_focus/             # Win32 HWND + UIPI & macOS NSRunningApplication + CGEvent paste
│       ├── secrets.rs            # OS Keychain (keyring) + env var secret manager
│       ├── selection_lookup.rs   # Bilingual dictionary (POS, IPA, audio, usage, examples) & sentence engine
│       ├── telemetry.rs          # SecretText zero-leak structured tracing
│       ├── translator/           # GoogleFree, Gemini, OpenAiCompat unified Translator trait
│       └── tray.rs               # Dynamic macOS Menu Bar / Windows System Tray controller
└── docs/                         # Full Architecture, PRD, ADRs, User Guide, QA & Security docs
```

---

## Documentation Index

- **[docs/USER-GUIDE.md](docs/USER-GUIDE.md)** — End-user & operational guide (English & Tiếng Việt)
- **[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)** — System architecture, 3-window model, `qtmodel://` protocol, and module responsibilities
- **[docs/PRD.md](docs/PRD.md)** & **[docs/BRIEF.md](docs/BRIEF.md)** — Product requirements & scope
- **[docs/SECURITY-REVIEW.md](docs/SECURITY-REVIEW.md)** — Threat model, keychain isolation, SSRF & CSP hardening
- **[docs/TEST-PLAN.md](docs/TEST-PLAN.md)** & **[docs/TEST-REPORT.md](docs/TEST-REPORT.md)** — Automated & live verification suites
- **[docs/RELEASE-NOTES.md](docs/RELEASE-NOTES.md)** & **[CHANGELOG.md](CHANGELOG.md)** — Version history (`v0.1.0` → `v0.6.0`), data paths & code-signing guide
- **[docs/STATUS.md](docs/STATUS.md)** — Current release readiness summary

---

## Development & Build Guide

### Prerequisites
- **Node.js** `20+` (`v22 LTS` recommended) & **npm**
- **Rust** `1.80+` (`cargo`, `clippy`)
- **macOS (`13+`):** Xcode Command Line Tools (`xcode-select --install`) and **Accessibility** permission in `System Settings → Privacy & Security → Accessibility`.
- **Windows (`10/11`):** WebView2 Runtime and Visual Studio C++ Build Tools.

### Optional Environment Variables (API Key Fallback)
```bash
export QUICKTRANSLATE_GEMINI_API_KEY="your-gemini-key"
export QUICKTRANSLATE_OPENAI_API_KEY="your-openai-key"
```

### Commands
```bash
# 1. Install frontend dependencies (also stages ONNX Runtime WASM binaries)
npm install

# 2. Run in development mode
npm run tauri dev

# 3. Run frontend linter & unit tests (55 Vitest tests)
npm run lint
npm test

# 4. Run Rust linter & unit tests (63 Cargo tests)
cd src-tauri
cargo clippy --all-targets -- -D warnings
cargo test

# 5. Build production bundles (.app & .dmg on macOS / .msi on Windows)
CI=true npm run tauri build -- --ci
```
