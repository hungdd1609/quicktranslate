# QuickTranslate

Desktop utility (Windows System Tray + macOS Menu Bar) modelled after the **Translate Bar on Google Keyboard (Gboard) / Samsung Keyboard**.

Focus any textbox or chatbox (Teams, WhatsApp, Outlook, Chrome/Gmail/Jira, Telegram, Notepad, TextEdit) → press global hotkey (`Ctrl+Alt+T` on Windows / `Cmd+Option+T` on macOS) → type in your input language inside the compact **Floating Translate Bar** with live preview → press `Enter` to insert the translated text directly into the target textbox **without auto-sending**.

## Key Features
- **Gboard-Style Floating Translate Bar:** Type naturally in Vietnamese (Telex/VNI IME safe) or any selected input language (`Auto`, `VI`, `EN`, `PT`, `TET`) and output clean `EN`, `VI`, `PT` (`pt-PT`), or `TET` (`Tetun Dili`).
- **Tone Control:** Instant switching between `Neutral`, `Formal`, and `Casual` tones.
- **Insert-Only Safety:** Pressing `Enter` fills the target chatbox without sending `Enter` to the chat app; `Shift+Enter` adds a line break; `Esc` cancels cleanly.
- **Clipboard Preservation:** Saves and restores your pre-existing text or image clipboard automatically after pasting.
- **Dual LLM Providers (`Translator` trait):**
  1. **Google Gemini API** (`gemini-2.5-flash` default)
  2. **OpenAI-Compatible Endpoint** (OpenAI, LiteLLM, vLLM, or local Ollama/LM Studio)
- **Privacy & Security:** API keys stored strictly in OS Keychain (`keyring`) or environment variables; zero user-text logging (`SecretText` redaction); local 20-item translation history is **OFF (opt-in)** by default.

## Development Setup

### Prerequisites
- **Node.js** 20+ and **npm**
- **Rust** 1.80+ (`cargo`, `clippy`)
- **macOS:** Xcode Command Line Tools (`xcode-select --install`) and **Accessibility** permission in `System Settings → Privacy & Security → Accessibility` (for focus return & simulated `Cmd+V`).
- **Windows:** WebView2 Runtime (pre-installed on Windows 10/11) and Visual Studio C++ Build Tools.

### Environment Variables (Optional Keychain Fallback)
Instead of saving keys in the Settings UI (OS Keychain), you can export:
```bash
export QUICKTRANSLATE_GEMINI_API_KEY="your-key"
export QUICKTRANSLATE_OPENAI_API_KEY="your-key"
```

### Commands
```bash
# Install frontend dependencies
npm install

# Run in development mode
npm run tauri dev

# Run frontend unit tests & linter
npm test
npm run lint

# Run Rust unit tests & clippy
cd src-tauri
cargo test
cargo clippy --all-targets -- -D warnings

# Build production installer (.dmg on macOS / .msi on Windows)
npm run tauri build
```

## Known Platform Limits (MVP)
- **Windows Administrator Windows (UIPI):** Standard-user processes cannot send synthetic `Ctrl+V` into windows running as Administrator; QuickTranslate detects this and leaves the translation ready on your clipboard for manual paste.
- **OS File-List Clipboard Items:** Plain text and copied images (`PNG`/`RGBA`) are backed up and restored automatically; OS file-reference clipboard entries (`Ctrl+C` on files in Finder/Explorer) are not re-hydrated by WebView clipboard APIs.
