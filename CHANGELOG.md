# Changelog

All notable changes to **QuickTranslate** are documented in this file.

## [0.1.0] - 2026-12-05

### Added
- **Floating Translate Bar (`S3`, `S4`):** Gboard / Samsung Keyboard-inspired desktop floating bar summoned via customizable global shortcut (`Ctrl+Alt+T` on Windows / `Cmd+Option+T` on macOS).
- **Vietnamese IME Safety (`S3`):** Composition-aware (`isComposing`) input hook supporting Telex/VNI typing, `Shift+Enter` newlines, debounced Live Preview, editable output preview, `Enter` insert-only paste (never auto-sending messages in chat apps), and `Esc` cancel.
- **Input & Output Language Controls (`S4`):** Selectable Input language (`Auto`, `VI`, `EN`, `PT`, `TET`), selectable Output language (`EN`, `VI`, `PT` `pt-PT`, `TET` `Tetun Dili`), 1-click Swap (`⇄`), and `Neutral` / `Formal` / `Casual` tone controls synced with System Tray / Menu Bar.
- **OS Focus & Clipboard Guard (`S3`, `S6`):** Explicit target window handle capture (`HWND` on Windows, `NSRunningApplication` on macOS), verified focus restoration, `Ctrl+V`/`Cmd+V` paste via `enigo`, automatic text & RGBA image clipboard preservation, macOS Accessibility onboarding, and Windows UIPI Administrator fallback.
- **Unified `Translator` Engine (`S2`):** Google Gemini API (`gemini-2.5-flash`) and OpenAI-compatible HTTP endpoint (supporting cloud or local/on-prem LLMs), `8 s` hard timeout, `CancellationToken` abort for superseded live previews, and prompt-injection safeguards.
- **Privacy & Security (`S1`, `S5`, `S6`):** OS Keychain API key storage (`keyring`) + environment variable fallback, `SecretText` zero-leak logging, minimal Tauri v2 capabilities & strict CSP, launch-at-login (`tauri-plugin-autostart`), and opt-in local 20-item translation history (**OFF** by default).
- **CI & Packaging (`S7`):** GitHub Actions workflow building and testing Windows `.msi` and macOS `.dmg` installers.
