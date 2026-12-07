# Changelog

All notable changes to **QuickTranslate** are documented in this file.

## [0.6.0] - 2026-12-07

### Added
- **10-Language UI Localization (`uiLanguage` — Default `English`, + `Auto (System)`):** Full native interface localization across `English (en)`, `Tiếng Việt (vi)`, `中文 (简体) (zh-CN)`, `日本語 (ja)`, `한국어 (ko)`, `Español (es)`, `Français (fr)`, `Português (pt)`, `Русский (ru)`, and `Bahasa Indonesia (id)` (`Settings` sidebar `🌐 UI Language` quick switcher + macOS Menu Bar / Windows System Tray `UI Language` submenu).
- **Zero-Latency Live Switching:** Changing the UI language from either `Settings` or the OS Menu Bar updates all open windows (`Settings`, `Floating Bar`, `Selection Tooltip`) and the OS Tray menu items instantaneously without restarting the app.

## [0.5.0] - 2026-12-07

### Added
- **Mouse Selection Translate Tooltip (`selectionTranslateEnabled`, `selectionTargetLang`):** Highlighting text with the mouse (drag selection or double/triple-click) in any external application opens a non-focus-stealing floating tooltip right near the cursor (`AXSelectedText` + WebKit `AXSelectedTextMarkerRange` + Chromium `AXManualAccessibility`, never touching clipboard or stealing keyboard focus):
  - **Dictionary Mode (`📖 Từ điển` — Single Word):** Displays headword, IPA phonetic, pronunciation audio (`🔊` via `dictionaryapi.dev` MP3 + `speechSynthesis` fallback), primary meaning, grouped parts of speech (`noun`, `verb`, `adjective`, ...) with meanings & translated usage notes (`Cách dùng`), and up to 3 bilingual usage example sentences (`Ví dụ`).
  - **Sentence Mode (`💬 Dịch câu` — Phrase / Sentence / Paragraph):** Displays the clean translated meaning of the highlighted sentence/paragraph with automatic source-language detection, smart target-language auto-flip when highlighting text already in `selectionTargetLang`, quick target-language switcher, 1-click Copy, and automatic Offline Neural fallback (`⚡ Offline Fallback`).
  - **Controls:** Toggle from the macOS Menu Bar (`Mouse Selection Tooltip`), `Reading Tooltip Language` submenu, or `Settings → Shortcuts & Behavior` (100% independent from `Chat Input / Output Language`).
- **Top 10 Popular Global Community Languages (`★ Popular`):** Pinned quick-select chips & Menu Bar / Tooltip priority options for `vi` (Vietnamese), `en` (English), `zh-CN` (Chinese), `ja` (Japanese), `ko` (Korean), `es` (Spanish), `fr` (French), `pt` (Portuguese), `ru` (Russian), and `id` (Indonesian), plus added the **Korean (`ko` — `한국어`)** Offline Neural Language Pack (`Xenova/opus-mt-ko-en` + `teamwon/opus-mt-en-ko-onnx`) so all 10 popular languages support 100% offline translation.

## [0.4.0] - 2026-12-07

### Added
- **Downloadable Offline Neural Language Packs (`Settings → Offline Languages`):** Download quantized MarianNMT (`Opus-MT` ONNX WASM) packs for 16 languages (`vi`, `zh-CN`/`zh-TW`, `ja`, `pt`, `fr`, `es`, `de`, `ru`, `id`, `it`, `nl`, `ar`, `th`, `lo`, `km`, `tr` + built-in `en` hub) with streaming progress, cancel, and reference-counted delete, served strictly locally via custom `qtmodel://` protocol.
- **Automatic Offline Fallback (`offlineFallbackEnabled`):** Seamlessly switches to downloaded local neural models (`⚡ Offline Fallback`, supporting both direct `X ↔ EN` and 2-hop `X → EN → Y` pivot routes) whenever network/Wi-Fi is unavailable or times out, plus a dedicated `Offline` provider option.

## [0.3.0] - 2026-12-07

### Added
- **Google Translate-Style Language Selector (`105+` Languages):** Replaced the 4-item dropdown with a searchable multi-column language picker supporting 105+ languages (English name, native script like `日本語` / `한국어` / `中文`, ISO code, and Vietnamese search keywords like `nhat ban`, `han quoc`, `trung quoc`, `phap`).
- **Recent Languages Chips & Dynamic Menu Bar Sync:** Tracks up to 8 recently used languages (`recentLanguages`), surfaces 1-click quick chips at the top of the picker, expands/clamps the Floating Bar smoothly within screen bounds while picking, and updates the 6-slot Input/Output submenus in the macOS Menu Bar / Windows System Tray dynamically.

## [0.2.1] - 2026-12-05

### Added
- **Quick `ON / OFF` Global Shortcut (`toggleModeHotkey`):** Press `Cmd + ;` (macOS) / `Ctrl + ;` (Windows) from anywhere—or customize to any `Command + <key>` in Settings—to switch instantly between `ON` (Auto-Insert) and `OFF` (Manual Copy) without leaving your active chatbox.
- **Leading `Space` Pass-Through:** Typing a leading `Space` before starting a new sentence passes straight into the target input field instead of opening the translation box, keeping consecutive translated sentences cleanly separated (`"sentence 1 sentence 2"`).

### Fixed
- **Continuous Multi-Sentence Reliability:** Self-healing `bar_visible` reset on focus loss, automatic `Esc` bypass reset on `Enter` / `Tab` / app switch, `50 ms` `AXUIElement` IPC timeout guard, and 10-level `AXParent` + `AXValue` settability detection for Electron/Chromium chat inputs.
- **macOS Thread-Safe Paste:** Replaced off-main-thread `enigo` `HIToolbox` call with native CoreGraphics `CGEventCreateKeyboardEvent` (`Cmd + V`).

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
