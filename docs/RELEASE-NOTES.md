# Release Notes & Signing Plan — QuickTranslate v0.1.0

- **Release version:** `0.1.0` (MVP)
- **Date:** 2026-12-05
- **Target OS:** Windows 10/11 (x64 `.msi`) & macOS 13+ (Apple Silicon / Universal `.dmg` & `.app`)

---

## 1. What's Included in v0.1.0
- **Floating Translate Bar (`Ctrl+Alt+T` / `Cmd+Option+T`):** Gboard / Samsung Keyboard-style desktop translate bar—type in your input language (`Auto`, `VI`, `EN`, `PT`, `TET`), view/edit Live Preview in your output language (`EN`, `VI`, `PT` `pt-PT`, `TET` `Tetun Dili`) with `Neutral` / `Formal` / `Casual` tone, and press `Enter` to insert into any focused textbox/chatbox **without auto-sending**.
- **Vietnamese IME Compatibility:** Composition-safe input handling (`Telex` / `VNI`), `Shift+Enter` multi-line support, and `Esc` cancel.
- **OS Focus & Clipboard Preservation:** Automatic focus restoration to the target window, `Ctrl+V`/`Cmd+V` paste dispatch, text & RGBA image clipboard backup/restore, macOS Accessibility onboarding, and Windows Administrator (UIPI) fallback.
- **Dual Provider Support:** Google Gemini API (`gemini-2.5-flash`) and OpenAI-compatible HTTP endpoints (supporting corporate on-prem LLMs or local Ollama/LM Studio on `localhost`).
- **Privacy & Security Hardening:** OS Keychain API key storage (`keyring`), zero user-text logging (`SecretText`), strict HTTPS & no-redirect policy, `0600` local config permissions on Unix, and opt-in 20-item local history (OFF by default).

---

## 2. Code-Signing & Notarization Plan (Post-MVP Production Distribution)

Per `docs/BRIEF.md` & `NFR-06`, v0.1.0 MVP builds unsigned local/CI installers; before public external distribution, enable the following secrets in GitHub Actions:

### 2.1 macOS (`.app` & `.dmg` — Apple Developer ID + Notarization)
1. Enroll in the Apple Developer Program and generate a **Developer ID Application** certificate (`.p12`).
2. Configure GitHub Actions repository secrets:
   - `APPLE_CERTIFICATE` (base64-encoded `.p12`), `APPLE_CERTIFICATE_PASSWORD`
   - `APPLE_SIGNING_IDENTITY` (`Developer ID Application: <Team Name> (<TEAM_ID>)`)
   - `APPLE_ID`, `APPLE_PASSWORD` (App-Specific Password), `APPLE_TEAM_ID`
3. `tauri-apps/tauri-action` automatically signs `QuickTranslate.app` with Hardened Runtime, submits the `.dmg` to Apple Notary Service (`notarytool`), and staples the notarization ticket (`xcrun stapler staple`).

### 2.2 Windows (`.msi` — Authenticode EV / Azure Trusted Signing)
1. Provision an **Azure Artifact Signing (Trusted Signing)** profile or OV/EV Authenticode certificate.
2. Configure `tauri.conf.json` `bundle.windows.signCommand` (e.g., `trusted-signing-cli` with timestamp server `http://timestamp.acs.microsoft.com`) and store credentials in GitHub Actions OIDC / secrets.
3. Verify signature in CI with `signtool verify /pa /v QuickTranslate_0.1.0_x64_en-US.msi`.

---

## 3. Configuration Locations & Rollback Procedure

### Where Local Settings & Secrets Live
- **macOS Config & Opt-in History:** `~/Library/Application Support/com.quicktranslate.desktop/settings.json` and `history.json` (`0600` permissions)
- **Windows Config & Opt-in History:** `%APPDATA%\com.quicktranslate.desktop\settings.json` and `history.json`
- **API Keys:** Stored exclusively in **macOS Keychain** or **Windows Credential Manager** under service name `com.quicktranslate.desktop`.

### Rollback Instructions
1. Quit QuickTranslate from the System Tray / Menu Bar.
2. Reinstall the previous `.dmg` (drag `QuickTranslate.app` to `/Applications`) or `.msi` installer.
3. Existing `settings.json` (`schemaVersion: 1`) and OS Keychain entries remain intact across upgrades/rollbacks. To perform a clean factory reset, delete `settings.json` / `history.json` from the app config folder above.
