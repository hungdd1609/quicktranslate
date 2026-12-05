# ADR-002: OS Focus Tracking, Focus Restoration & Paste Simulation

- **Status:** Proposed (Awaiting Gate 2 Approval)
- **Date:** 2026-12-05
- **Author:** Software Architect (`architect` skill)

## Context
QuickTranslate operates like Gboard / Samsung Keyboard's Translate Bar:
1. User places their cursor inside a target textbox/chatbox (Teams, Outlook, Chrome, WhatsApp, Telegram, Notepad/TextEdit).
2. User presses the global hotkey → Floating Translate Bar takes keyboard focus so the user can type in their input language.
3. User presses `Enter` → Floating Translate Bar hides, keyboard focus **must return to the exact target window/textbox**, and QuickTranslate inserts the translated text without pressing `Enter` in the target app.

If synthetic paste (`Ctrl+V` / `Cmd+V`) fires before the OS finishes activating the target window, the keystroke is lost or sent to the wrong window (`R-01`). Additionally, macOS requires Accessibility permission (`AXIsProcessTrusted`) and Windows enforces UIPI against Administrator windows (`R-05`).

## Options Ranked for Inserting Text into Target App

### 1. Explicit OS Window Handle Capture + Focus Verification + Clipboard Paste via `enigo` (Rank #1 — Selected)
- **Mechanism:**
  - **Capture before showing Floating Bar:**
    - **Windows:** Call Win32 `GetForegroundWindow()` (`HWND`) and `GetWindowThreadProcessId()` (`PID`) inside the global-shortcut callback *before* showing/focusing the Floating Bar.
    - **macOS:** Query `NSWorkspace.sharedWorkspace().frontmostApplication()` (`processIdentifier` + `bundleIdentifier`) inside the global-shortcut callback *before* showing/focusing the Floating Bar.
  - **Restore & Paste on `Enter`:**
    1. Write translated text to OS clipboard (after snapshotting original clipboard).
    2. Hide Floating Bar (`window.hide()`).
    3. Explicitly re-activate target:
       - **Windows:** Call `SetForegroundWindow(target_hwnd)` (with `AttachThreadInput` fallback if needed) and poll `GetForegroundWindow() == target_hwnd` every `15 ms` up to `150 ms`.
       - **macOS:** Activate recorded `NSRunningApplication` (`activateWithOptions`) and poll frontmost PID every `15 ms` up to `150 ms`.
    4. Dispatch `Ctrl+V` (Windows) or `Cmd+V` (macOS) via `enigo` (releasing any lingering modifier keys first). **Never send `Enter`.**
- **Pros:**
  - Instant (`< 10 ms` paste regardless of message length), 100% Unicode/emoji/newline faithful across Electron, browsers, and native apps, and uses the mandated `enigo` + `tauri-plugin-clipboard-manager` stack.
- **Cons:**
  - Temporarily touches OS clipboard (mitigated by `ClipboardGuard` in `ADR-003`).

### 2. Character-by-Character Unicode Key Typing via `enigo::text()` (Rank #2 — Rejected)
- **Pros:** Does not touch the OS clipboard.
- **Cons:** Slow on multi-sentence messages, triggers auto-complete/newline/send shortcuts inside Slack/Teams/Jira unpredictably (especially on multi-line text!), and drops diacritics in several Windows/Electron targets.

### 3. OS-Level Input Method Engine / IME Driver (Rank #3 — Rejected)
- **Pros:** Native caret composition without clipboard.
- **Cons:** Massive OS-specific C++/Swift/COM surface (`Text Services Framework` on Windows, `IMKServer` bundle on macOS), requires reboot/re-login on install, and requires user to manually switch OS keyboard layouts. Over-engineered for MVP.

## Decision
Adopt **Option 1**: explicit OS foreground-window capture prior to showing the Floating Bar, verified foreground restoration upon `Enter`, and clipboard-backed `Ctrl+V` / `Cmd+V` via `enigo`.

### OS Permission & Privilege Edge-Case Handling
1. **macOS Accessibility (`AXIsProcessTrustedWithOptions`):** Checked on startup and prior to paste. If missing, keep translated text visible with a **"Copy Translation"** fallback button and open the guided macOS Accessibility onboarding screen (`FR-14`).
2. **Windows UIPI (Target Window Running as Administrator):** Detect elevation mismatch before paste; if target process is elevated while QuickTranslate is standard-user, copy the translation to clipboard (skipping auto-restore for that action) and inform the user they can press `Ctrl+V` manually in the elevated window.

## Consequences
- Reliable `< 200 ms` commit-to-paste latency across Teams, Outlook, Chrome, Telegram, and native editors.
- Small platform-specific unsafe FFI surface isolated strictly inside `src-tauri/src/os_focus/{windows,macos}.rs`.
