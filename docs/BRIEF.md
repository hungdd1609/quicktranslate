# Product Brief — QuickTranslate (input from Product Owner / user)

## Problem
User writes messages in Vietnamese (or another native language) but must enter them into
chatboxes, emails, Jira, or web forms in another language (English / Tetum / Portuguese / Vietnamese).
Switching back and forth between a translator site and the target app is slow, and typing
raw Vietnamese directly into a live chatbox risks accidentally sending an untranslated message.

## Product Concept (Gboard / Samsung Keyboard Translate for Desktop)
Works just like the built-in **Translate Bar on Google Keyboard (Gboard) or Samsung Keyboard**:
the user types in one language inside QuickTranslate's compact Floating Translate Bar, sees
a live translation preview, and presses `Enter` to fill the translated output directly into
the target textbox or chatbox they want to type into.

## Core flow (MVP)
1. User clicks/focuses any textbox or chatbox in ANY app (Teams, WhatsApp Desktop, browser, Outlook, Jira, Telegram…).
2. Presses global hotkey (default: `Ctrl+Alt+T` on Windows / `Cmd+Option+T` on macOS).
3. QuickTranslate remembers the focused target app/textbox and opens a compact **Floating Translate Bar** near the cursor / remembered screen position.
4. User types their message in their source language (e.g. Vietnamese; `Shift+Enter` for newline) inside the Floating Translate Bar and sees a **live translation preview** in the target language.
5. User presses **`Enter`** → Floating Bar closes, focus returns to the target textbox/chatbox, and the translated text is inserted into the textbox **without auto-sending** (so the user can review and press Enter in the chat app to send). `Esc` cancels and closes the bar without touching the target textbox.
6. Original OS clipboard content is preserved and restored after insertion.

## MVP features
- **F1 Floating Translate Bar & Insert-to-Target:** Global hotkey opens floating input bar → type source text → live debounced translation preview → `Enter` inserts translated text into target textbox (only fills textbox, never auto-sends), `Esc` cancels.
- **F2 Language picker (Bar + Tray/Menu-bar):** Selectable **Input (Source) language** (`VI`, `EN`, `PT`, `Tetum`, `Auto`; default `VI`) and **Output (Target) language** (`EN`, `VI`, `PT`, `Tetum`; default `EN`) with quick swap (`⇄`).
- **F3 Tone option:** `Neutral` / `Formal` / `Casual` selectable right on the Floating Bar and in Tray/Settings.
- **F4 Live Preview & Quick Edit:** View live translation inside the Floating Bar as you pause typing, with optional quick edit of the translated text before pressing `Enter` to insert.
- **F5 Settings:** Global hotkey, provider (`Gemini` / `OpenAI-compatible`), API key (OS keychain), model, base URL, default target language & tone, live-preview toggle/debounce, auto-start at login.
- **F6 History of last 20 translations:** Local-only ring buffer of recent translations (default OFF / opt-in, can be enabled and cleared).

## Non-functional
- Latency: `< 3 s` for a 300-character message on normal network (snappy live preview + instant insert when preview is ready)
- Installer `< 30 MB`; idle RAM `< 100 MB`
- Runs in system tray (Windows) / menu bar (macOS)
- macOS: clear onboarding for Accessibility permission (needed for focus return + paste simulation)
- Privacy: no text stored server-side by us; option to use on-prem OpenAI-compatible LLM endpoint
- Code-signing plan for both OS (can be later than MVP)

## Out of scope (MVP)
- Selecting/copying existing text from foreign windows to translate in-place
- Auto-sending messages in target chat apps (`Enter` only fills the textbox)
- Mobile, browser extension, OCR, voice, team/admin console

## Success criteria
- Works seamlessly in: Teams, Outlook, Chrome (Gmail/WhatsApp Web/Jira), Telegram Desktop, Notepad/TextEdit
- Full Vietnamese IME (Telex/VNI) typing comfort inside the Floating Bar on both Windows and macOS
- 50 real translations by the user with `< 5%` needing manual fix
