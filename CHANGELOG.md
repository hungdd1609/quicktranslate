# Changelog

All notable changes to **QuickTranslate** are documented in this file.

## [0.2.0] - 2026-12-05

### Added
- **Built-in Free Google Translate Provider (`GoogleFree`, Default):** Zero-setup out-of-the-box translation via Google Translate (`vi`, `en`, `pt`, `tet`, `auto`) requiring no API key, alongside `Gemini` and `OpenAiCompat`.
- **`ON / OFF` Input-Method Mode (`autoInterceptEnabled`):**
  - **Mode `ON` (`ON • Tự điền`):** OS-level input watcher (`CGEventTap` + `AXUIElement` on macOS, skipping `AXSecureTextField` passwords) automatically intercepts printable characters typed into any editable input field, opens the Floating Translate Box near the cursor with live translation, and inserts the translated text into the target input field when pressing `Enter` (`Esc` temporarily bypasses the current field until the next mouse click).
  - **Mode `OFF` (`OFF • Copy thủ công`):** Disables global interception and keeps QuickTranslate open as a standalone window where typing + `Enter` (or `Copy`) copies the translated output directly to clipboard.
- **Menu Bar Live Status:** Displays `"ON"` / `"OFF"` right next to the macOS Menu Bar tray icon with 1-click toggle.

## [0.1.0] - 2026-12-05

### Added
- Initial MVP release: Floating Translate Bar, Vietnamese Telex/VNI IME safety, Input/Output language pickers + Swap (`⇄`), Tone selector (`Neutral`/`Formal`/`Casual`), Gemini & OpenAI-compatible providers, OS Keychain secrets, `SecretText` zero-leak logging, Clipboard Guard (Text + RGBA Image), opt-in 20-item History, and GitHub Actions CI.
