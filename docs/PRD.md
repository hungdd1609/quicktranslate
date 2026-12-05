# Product Requirements Document (PRD) — QuickTranslate

- **Document status:** Approved (Gate 1 Approved on 2026-12-05)
- **Author role:** Product Owner (`product-owner` skill)
- **Source of truth:** `docs/BRIEF.md`, `GEMINI.md`
- **Target platforms:** Windows 10/11 (x64) and macOS 13+ (Apple Silicon & Intel)

---

## 1. Purpose & Product Vision

QuickTranslate brings the **Google Keyboard (Gboard) / Samsung Keyboard Translate Bar** experience to Windows and macOS desktops. When typing into any desktop or web application (Teams, WhatsApp, Outlook, Gmail, Jira, Telegram…), the user summons a compact **Floating Translate Bar** via a global hotkey, types naturally in their source language (e.g., Vietnamese), sees a live translation preview in the target language (`EN`, `PT`, `TET`, `VI`), and presses `Enter` to insert the translated text directly into the target chatbox/textbox—**without ever typing untranslated drafts into the chatbox or risking an accidental premature send**.

### 1.1 Goals
- **Frictionless cross-language typing:** Type in Vietnamese (or any input language) and output clean English, Tetum, Portuguese, or Vietnamese directly into any target input box.
- **Safe chatbox behavior:** Pressing `Enter` inside QuickTranslate **only fills** the translated text into the target textbox—never triggers "Send" in Teams/WhatsApp/Telegram.
- **Zero-leak privacy & enterprise readiness:** API keys stored strictly in OS keychain, zero logging of user text, and first-class support for both Google Gemini API and self-hosted/on-prem OpenAI-compatible LLM endpoints.

### 1.2 Success Metrics (MVP)
- **Target app compatibility:** Inserts translated text reliably into Microsoft Teams, Microsoft Outlook, Google Chrome (Gmail, WhatsApp Web, Jira), Telegram Desktop, WhatsApp Desktop, Notepad (Windows), and TextEdit (macOS).
- **Translation accuracy:** Across 50 real workplace translations by the user, `< 5%` require manual editing after insertion.
- **Responsiveness:** Translation round-trip `< 3 s` for a 300-character message on normal network; instant (`< 150 ms`) insertion into target textbox when live preview is already up to date.

---

## 2. User Roles & Personas

| Role | Description | Key Needs |
|---|---|---|
| **Multilingual Communicator (Primary User)** | Thinks and drafts fastest in Vietnamese, while daily chat/email/ticket recipients read English, Tetum, or Portuguese. | Gboard-style floating input bar, smooth Vietnamese Telex/VNI typing, live preview before committing, fast language/tone switch, zero accidental message sends. |
| **Privacy-Conscious / Corporate User** | Handles internal business communications and cannot leak drafts to plaintext logs or unauthorized cloud servers. | OS keychain secret storage, zero user-text logging, disableable local history, configurable on-prem OpenAI-compatible LLM endpoint. |

---

## 3. Core User Flow (Floating Translate Bar)

1. **Focus Target Box:** User places the cursor inside any textbox or chatbox in a target application (e.g., Teams chat input, Gmail compose body, Jira comment box).
2. **Summon Floating Bar:** User presses the global hotkey (default: `Ctrl+Alt+T` on Windows, `Cmd+Option+T` on macOS).
3. **Capture Target Window Reference:** Before taking keyboard focus, QuickTranslate records the OS handle/identifier of the currently active target window/application, then opens and focuses the compact **Floating Translate Bar** near the cursor / last saved position.
4. **Type & Live Preview:**
   - User types in their source language (e.g., Vietnamese; `Shift+Enter` inserts a newline; Vietnamese IME composition via Unikey/EVKey/macOS Telex works natively).
   - After a brief typing pause (configurable debounce, e.g., `500 ms`, skipped while IME composition is active), QuickTranslate translates the input into the selected target language and tone, displaying the **Live Preview** inside the bar.
   - User can optionally click into the preview pane (or press `Tab`) to tweak the translated wording before inserting, or switch Target Language / Tone on the fly (which automatically refreshes the preview).
5. **Commit (`Enter`) → Insert Only:**
   - User presses **`Enter`** in the Floating Translate Bar:
     - If the latest text is already translated in Live Preview, QuickTranslate uses it immediately; if the user pressed `Enter` before debounce finished, QuickTranslate completes the translation first (showing a spinner, up to `8 s` timeout).
     - QuickTranslate backs up the user's current OS clipboard, writes the translated text to the clipboard, hides the Floating Bar, restores focus to the recorded target application/textbox, simulates Paste (`Ctrl+V` on Windows / `Cmd+V` on macOS), and restores the user's original clipboard after paste completes.
     - **No `Enter` keystroke is ever sent to the target application.**
6. **Cancel (`Esc`) or Failure (`> 8 s`):**
   - Pressing **`Esc`** closes the Floating Bar immediately without touching the target application or clipboard.
   - If translation fails or exceeds `8 s`, QuickTranslate keeps the Floating Bar open with the user's source draft intact (so nothing they typed is lost!), leaves the target textbox untouched, restores clipboard if touched, and displays a plain-language inline/toast error with retry option.

---

## 4. Functional Requirements

| ID | Feature Ref | Priority | Requirement Description |
|---|---|---|---|
| **FR-01** | F1, F5 | Must | **Global Hotkey Toggle:** Register a customizable system-wide global shortcut (`Ctrl+Alt+T` default on Windows, `Cmd+Option+T` default on macOS) to open/toggle the Floating Translate Bar. Detect and report hotkey conflicts cleanly. |
| **FR-02** | F1 | Must | **Target Window Tracking & Focus Restoration:** Capture the foreground application/window identity immediately prior to showing the Floating Bar, and deterministically restore focus to that exact window/textbox upon `Enter` before pasting. |
| **FR-03** | F1 | Must | **Floating Translate Bar Input UX:** Provide a compact, always-on-top, draggable floating bar supporting native OS IME composition (Vietnamese Telex/VNI), multi-line input via `Shift+Enter`, `Enter` to commit/insert, and `Esc` to cancel. Never trigger translation mid-IME-composition (`isComposing`). |
| **FR-04** | F1, F4 | Must | **Live Translation Preview & Quick Edit:** Automatically translate source text after a debounced typing pause (default `500 ms`, toggleable in Settings if user prefers translate-on-Enter only). Allow optional quick manual editing of the translated preview text prior to pressing `Enter` to insert. |
| **FR-05** | F1 | Must | **Safe Insert-Only Paste (No Auto-Send):** Insert the translated text into the target textbox via simulated paste (`Ctrl+V` / `Cmd+V`), preserving line breaks, emojis, URLs, `@mentions`, and code snippets, **without sending an `Enter` keystroke** to the target app. |
| **FR-06** | F1, Constitution | Must | **Clipboard Preservation:** Snapshot the user's pre-existing clipboard before writing the translation and restore it reliably after the target app processes the paste—as well as on any error or cancellation. |
| **FR-07** | F1, Constitution | Must | **Timeout & Draft-Preserving Error Handling:** Enforce an `8 s` hard timeout per API call (with cancellation of stale in-flight preview requests when user keeps typing). On error or timeout, never modify the target textbox, preserve the user's typed draft inside the Floating Bar, and show a plain-language error message. |
| **FR-08** | F2 | Must | **Input & Output Language Pickers (Bar + Tray/Menu-Bar):** Allow explicit selection of **both Source (Input) language** (`Auto-detect`, `VI`, `EN`, `PT`, `TET`; default `VI`) **and Target (Output) language** (`EN`, `VI`, `PT`, `TET`; default `EN`), plus a 1-click Swap (`⇄`) button, directly inside the Floating Bar header and via System Tray / Menu Bar. Changing either language refreshes the current preview immediately. |
| **FR-09** | F3 | Must | **Tone Selector (Bar + Tray/Settings):** Allow switching tone between `Neutral` (default), `Formal`, and `Casual` right in the Floating Bar and in Tray/Settings; changing tone refreshes the current preview. |
| **FR-10** | F5, Constitution | Must | **Unified `Translator` Provider Abstraction:** Implement a single Rust `Translator` trait supporting (1) **Google Gemini API** (first) and (2) **OpenAI-Compatible Endpoint** (second, supporting cloud or on-prem LLMs), with configurable model name, custom base URL, and a "Test Connection" button in Settings. |
| **FR-11** | F5, Constitution | Must | **OS Keychain Secret Storage:** Store API keys exclusively in OS keychain (`keyring`: Windows Credential Manager / macOS Keychain) or read from environment variables. Never store keys in plaintext files, webview storage, or logs. |
| **FR-12** | F5 | Should | **Settings & Launch at Login:** Persist non-sensitive settings via `tauri-plugin-store` (hotkey, active provider, model, base URL, default target language, default tone, live-preview toggle & debounce ms, max input length guard `5,000` chars, history enabled/disabled, auto-start at OS login). |
| **FR-13** | F6 | Should | **Local Translation History (Default OFF):** Store up to the last `20` committed translations locally (timestamp, source language, target language, tone, source text, translated text) with one-click copy/re-use, "Clear History", and an explicit opt-in toggle (**disabled by default**). |
| **FR-14** | Non-functional | Must | **macOS Accessibility Onboarding:** Check macOS Accessibility trust (`AXIsProcessTrusted`) on launch and before attempting simulated paste; display a clear guided screen with a shortcut to macOS System Settings → Privacy & Security → Accessibility if not granted. |

---

## 5. Non-Functional Requirements

| ID | Category | Requirement |
|---|---|---|
| **NFR-01** | Latency | Translation API latency `< 3 s` for a `300`-character input on normal broadband; when Live Preview is already up to date, pressing `Enter` completes focus-restore + paste in `< 200 ms`. Hard timeout `8 s`. |
| **NFR-02** | Footprint | Installer `< 30 MB` (`.msi` Windows, `.dmg` macOS); idle background memory `< 100 MB` RAM. |
| **NFR-03** | Privacy & Zero-Text Logging | Never log source text, translated text, clipboard data, or API keys in logs. Log only request IDs, character lengths, language/tone codes, provider name, latency ms, and error categories. |
| **NFR-04** | Security | Enforce `HTTPS` with TLS validation (with explicit validation rules for localhost/on-prem endpoints documented in Security Review/ADR), strict Tauri v2 capabilities allowlist, and strict CSP. |
| **NFR-05** | Cross-Platform Reliability | Smooth operation on Windows 10/11 and macOS 13+ across single/multi-monitor setups and fullscreen/space-switched apps; document OS constraints (e.g., Windows UIPI when target app runs as Administrator). |
| **NFR-06** | CI & Packaging | GitHub Actions pipeline producing `.msi` (Windows) and `.dmg` (macOS) installers, plus documented code-signing & notarization plan. |

---

## 6. Out of Scope (MVP)

- Selecting/copying existing text from third-party windows to translate in-place (replaced completely by the Floating Translate Bar workflow)
- Auto-pressing `Enter` / auto-sending messages inside target chat apps
- System-level OS Input Method Engine (IME driver) registration (QuickTranslate uses a lightweight Tauri floating window + hotkey + focus/paste, avoiding kernel/IME driver signing complexity)
- Mobile apps, browser extensions, OCR/screenshot translation, voice/speech translation, cloud sync/team console

---

## 7. Key Risks & Mitigations

| ID | Risk | Impact | Likelihood | Mitigation Strategy |
|---|---|---|---|---|
| **R-01** | **Focus restoration race on `Enter`:** When hiding the Floating Bar on Windows or macOS, if `Ctrl+V` / `Cmd+V` fires before the OS finishes returning focus to the target app's textbox, paste goes nowhere. | High | High | Explicitly track previous foreground window (`HWND` on Windows / `NSRunningApplication` or hiding panel cleanly on macOS), verify foreground activation with bounded wait (`50–150 ms`) before firing `enigo` paste, and delay clipboard restore (`150–250 ms`) until target app consumes paste. |
| **R-02** | **Vietnamese IME composition interference (`Telex` / `VNI`):** Pressing `Enter` to confirm an IME composition or typing accented characters could prematurely trigger submit or fire noisy live-preview API calls. | High | Medium | Respect DOM `compositionstart` / `compositionend` (`event.isComposing`) in the Floating Bar input so `Enter` and debounce timers never fire mid-composition. |
| **R-03** | **API cost / rate-limit bursts from Live Preview while typing:** Triggering an LLM call on every keystroke would hit rate limits and increase latency. | Medium | High | Debounce live preview (`500 ms` after last keystroke), cancel superseded in-flight HTTP requests (`AbortController` / Tokio cancellation token), skip duplicate inputs, and allow toggling live-preview OFF (translate-on-Enter only). |
| **R-04** | **Tetum (`TET`) translation quality:** Tetum is low-resource; generic LLM prompts may mix Indonesian or unnatural literal translations. | Medium | Medium | Design language-specific system prompts tailored for modern professional Tetun Dili (preserving English technical/telecom terms where natural) and validate on 50 real sentences. |
| **R-05** | **macOS Fullscreen Spaces & Accessibility / Windows Admin (UIPI):** Floating window must appear over fullscreen apps on macOS, `Cmd+V` requires Accessibility permission, and Windows UIPI blocks pasting into Administrator windows from a non-elevated process. | Medium | Medium | Configure Tauri floating window panel level / collection behavior appropriately on macOS, build clear Accessibility onboarding (`FR-14`), and detect/document Windows Admin UIPI behavior. |

---

## 8. Gate 1 Decisions (Resolved on 2026-12-05)

1. **Input & Output Languages (`F2`):** Both **Source (Input)** and **Target (Output)** languages are explicitly selectable by the user (`VI`, `EN`, `PT`, `TET`, plus `Auto-detect` for input) with quick Swap (`⇄`). Portuguese uses `pt-PT` (European / Timor-Leste standard) and Tetum uses modern professional Tetun Dili.
2. **Local History Default (`F6`):** Defaults to **OFF (opt-in)** for strict privacy.
3. **Floating Bar Position:** Opens at **bottom-center of the active monitor** by default, is draggable, and remembers its last dragged position.


---

## v0.2.0 Product Evolution — Free Google Translate & ON/OFF Input-Method Mode (Approved by User)

1. **`FR-15` — Built-in Free Google Translate Provider (`GoogleFree`, Default):**
   - Provide zero-config out-of-the-box translation via `https://translate.googleapis.com/translate_a/single` (`client=gtx`, `dj=1`) supporting `Auto`, `VI`, `EN`, `PT`, and `TET` (`tet`) with no API key required, alongside `Gemini` and `OpenAiCompat`.
2. **`FR-16` — `ON / OFF` Input-Method Mode (`autoInterceptEnabled`):**
   - **Mode `ON` (Auto Input-Field Intercept):** When enabled, clicking into any external editable input field (excluding password fields) and typing characters automatically intercepts the typed characters into QuickTranslate's Floating Translate Box, displays live translation, and upon pressing `Enter` automatically inserts the translated text into that input field (`Esc` dismisses and temporarily bypasses the current field until the next input click).
   - **Mode `OFF` (Manual App & Copy Mode):** Disables global input-field interception; the user types/pastes directly inside the QuickTranslate window and copies (`Enter` or `Copy` button) the translated text into any target input field manually.
