# ADR-003: Clipboard Snapshot & Post-Paste Restoration Strategy

- **Status:** Proposed (Awaiting Gate 2 Approval)
- **Date:** 2026-12-05
- **Author:** Software Architect (`architect` skill)

## Context
`GEMINI.md` (§5) mandates: *"The user's original clipboard content MUST be restored after each translation."*
Because QuickTranslate inserts translated text into the target app via `Ctrl+V` / `Cmd+V` (`ADR-002`), two real-world hazards exist:
1. **Non-text clipboard data:** The user may have copied a screenshot/image before invoking QuickTranslate. Backing up only plain text would destroy their copied image.
2. **Asynchronous target paste consumption:** Electron and browser apps (Teams, Chrome, WhatsApp Web, Outlook) process `Ctrl+V` / `Cmd+V` asynchronously on their own event loops (`20–120 ms` after receiving the synthetic keystroke). Restoring the original clipboard immediately (`0 ms`) causes the target app to paste the *old* clipboard content instead of the translation.

## Options Ranked

### 1. `tauri-plugin-clipboard-manager` (Text + RGBA Image Snapshot) with Calibrated `200 ms` Restore Delay (Rank #1 — Selected)
- **Mechanism:**
  - Before writing the translation, `ClipboardGuard::snapshot()` attempts:
    1. `clipboard.read_text()` → `ClipboardSnapshot::Text(String)` (if non-empty)
    2. Else `clipboard.read_image()` → `ClipboardSnapshot::Image { rgba, width, height }`
    3. Else `ClipboardSnapshot::EmptyOrOpaque`
  - Writes `translated_text`, restores focus to target window, dispatches `Ctrl+V` / `Cmd+V`.
  - Waits `200 ms` (configurable internal constant, non-blocking async sleep) so the target app's paste handler finishes reading `translated_text`, then restores the `ClipboardSnapshot` (`write_text`, `write_image`, or `clear` only if previously confirmed completely empty).
- **Pros:**
  - Zero extra third-party clipboard crates beyond the mandated `tauri-plugin-clipboard-manager`.
  - Preserves both plain text and copied images/screenshots across Windows and macOS.
- **Cons:**
  - OS-specific opaque clipboard formats (such as Finder/Explorer copied file-path lists `CF_HDROP` / `NSFilenamesPboardType` or custom rich app objects) are not exposed by `tauri-plugin-clipboard-manager`.

### 2. Raw Multi-Format Native Clipboard Enumeration (`Win32 EnumClipboardFormats` + `NSPasteboardItems` custom FFI) (Rank #2 — Rejected for MVP)
- **Pros:** Can clone arbitrary binary clipboard formats including file lists and RTF.
- **Cons:** High unsafe FFI memory-management risk (GlobalLock/HGLOBAL ownership on Windows, lazy-promised pasteboard providers on macOS that hang when enumerated). Violates *"Prefer simple code over clever code / MVP first"*.

## Decision
Adopt **Option 1** (`tauri-plugin-clipboard-manager` Text + Image snapshot with `200 ms` post-paste delay and guaranteed error-path restoration).

## Consequences
- Text and image clipboard contents are reliably preserved and restored across both Windows and macOS.
- Known MVP limitation documented clearly for QA & users: OS file-list clipboard references (`Ctrl+C` on a file in Explorer/Finder) cannot be re-hydrated by WebView/Tauri clipboard APIs and are replaced if a paste occurs.
