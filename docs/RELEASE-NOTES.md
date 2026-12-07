# Release Notes & Deployment Guide — QuickTranslate `v0.6.0`

- **Latest release version:** `0.6.0`
- **Date:** 2026-12-07
- **Target OS:** macOS 13+ (`.app` & `.dmg`, ~10 MB) & Windows 10/11 x64 (`.msi`)

---

## 1. Release Summary (`v0.1.0` → `v0.6.0`)

- **`v0.6.0` — 10-Language UI Localization (`i18n`):**
  - Default `English` (`"en"`) interface plus complete native localization across `Tiếng Việt`, `中文 (简体)`, `日本語`, `한국어`, `Español`, `Français`, `Português`, `Русский`, `Bahasa Indonesia`, and `Auto (System)` OS locale detection.
  - Instant `0 ms` live switching across Settings, Floating Bar, Selection Tooltip, and the native OS Menu Bar / System Tray.
- **`v0.5.0` — Mouse Selection Dictionary & Sentence Tooltip + Top 10 Popular Communities:**
  - Non-focus-stealing floating tooltip on mouse drag or double/triple-click selection (`AXSelectedText` + WebKit `AXSelectedTextMarkerRange` + safe `ClipboardGuard` `Cmd+C` fallback).
  - Dictionary Mode for single words (IPA, `🔊` pronunciation audio, POS meanings, usage notes, bilingual examples) and Sentence Mode for phrases/paragraphs.
  - Complete independence between **Reading Language (`selectionTargetLang`)** and **Chat Languages (`sourceLang` / `targetLang`)**.
  - Pinned **Top 10 Popular Global Community Languages (`★ Popular`)** + added **Korean (`ko`)** Offline Neural Pack (17 offline packs total).
- **`v0.4.0` — Offline Neural Language Packs & Auto-Fallback:**
  - Streaming downloads of quantized MarianNMT (`Opus-MT` ONNX WASM) models served locally via custom `qtmodel://` URI scheme (`direct` + 2-hop English pivot routing).
- **`v0.3.0` — 105+ Google Translate Language Catalog:**
  - Searchable multi-column language picker with native script & keyword search + dynamic Menu Bar sync.
- **`v0.2.0`–`v0.2.1` — OS Auto-Input Mode (`ON / OFF`) & Free Google Provider:**
  - Built-in zero-key `GoogleFree` default provider, OS-level `ON/OFF` keystroke interception (`Cmd + ;` / `Ctrl + ;`), leading-space pass-through, and thread-safe CoreGraphics `Cmd+V`.
- **`v0.1.0` — Core Foundation:**
  - IME-safe Floating Bar, `Gemini` & `OpenAiCompat` providers, OS Keychain (`keyring`), `SecretText` zero-leak telemetry, Clipboard Guard (Text + RGBA Image), opt-in 20-item History, and GitHub Actions CI.

---

## 2. Code-Signing & Notarization Plan (Public Production Distribution)

### 2.1 macOS (`.app` & `.dmg` — Apple Developer ID + Notarization)
1. Generate a **Developer ID Application** certificate (`.p12`) in the Apple Developer Portal.
2. Configure GitHub Actions repository secrets:
   - `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`
   - `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID`
3. `tauri-apps/tauri-action` signs `QuickTranslate.app` with Hardened Runtime, notarizes the `.dmg` via `notarytool`, and staples the ticket so Accessibility permissions persist across app updates without re-granting.

### 2.2 Windows (`.msi` — Authenticode / Azure Artifact Signing)
1. Provision an **Azure Artifact Signing** profile or OV/EV Authenticode certificate.
2. Configure `bundle.windows.signCommand` in `src-tauri/tauri.conf.json` with timestamp server `http://timestamp.acs.microsoft.com`.
3. Verify in CI via `signtool verify /pa /v QuickTranslate_0.6.0_x64_en-US.msi`.

---

## 3. Data Locations & Factory Reset

- **macOS:** `~/Library/Application Support/com.quicktranslate.desktop/` (`settings.json` schema `v6`, `history.json`, `offline_models/`) + **macOS Keychain** (`com.quicktranslate.desktop`).
- **Windows:** `%APPDATA%\com.quicktranslate.desktop\` (`settings.json` schema `v6`, `history.json`, `offline_models\`) + **Windows Credential Manager** (`com.quicktranslate.desktop`).
- **Upgrade Compatibility:** `SettingsRepository` automatically migrates `schemaVersion` `1..5` → `6` while preserving user preferences and downloaded offline packs.
