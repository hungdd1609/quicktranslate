# Project Status — QuickTranslate

Last updated: 2026-12-05

## Current Phase
- **Phase 2: Architecture (`architect`)** — **WAITING FOR USER APPROVAL (Gate 2)**

## Phase Gate Tracker
| Phase | Owner | Output | Status |
|---|---|---|---|
| 1. Requirements | `product-owner` | `docs/BRIEF.md`, `docs/PRD.md`, `docs/ASSUMPTIONS.md` | **Approved (Gate 1)** |
| 2. Architecture | `architect` | `docs/ARCHITECTURE.md`, `docs/adr/001..004.md` | Ready for user approval (Gate 2) |
| 3. Backlog | `product-owner` | `docs/BACKLOG.md` | Pending Gate 2 |
| 4. Build (per story) | `developer` | Source code + unit tests | Pending Gate 3 |
| 5. Test | `qa-engineer` | `docs/TEST-PLAN.md`, `docs/TEST-REPORT.md` | Pending Phase 4 |
| 6. Security Review | `security-reviewer` | `docs/SECURITY-REVIEW.md` | Pending Phase 5 |
| 7. Release | `developer` | `CHANGELOG.md`, `.msi` & `.dmg` installers | Pending Gate 6 |

## Done
- **Phase 1 Approved:** Finalized `docs/PRD.md`, `docs/BRIEF.md`, and `docs/ASSUMPTIONS.md` with user's Gate 1 decisions (selectable Input & Output languages + Swap `⇄`, History default OFF, Floating Bar at bottom-center & draggable).
- **Phase 2 Drafted (`architect`):**
  - Created `docs/ARCHITECTURE.md` (Mermaid component & sequence diagrams, Rust/TS module breakdown, dependency justifications, `Translator` trait & prompt safeguards, OS focus/paste mechanics, config/keychain boundary, privacy-redacted logging, repository layout).
  - Created `docs/adr/001-frontend-framework.md` (React 19 + TypeScript + Vite + plain CSS).
  - Created `docs/adr/002-os-focus-and-paste-mechanics.md` (Win32 `HWND` & macOS `NSRunningApplication` focus restore + `enigo` paste + macOS Accessibility & Windows UIPI fallbacks).
  - Created `docs/adr/003-clipboard-snapshot-and-restore.md` (Text + RGBA image preservation with `200 ms` post-paste delay).
  - Created `docs/adr/004-translator-provider-abstraction.md` (Rust-side `Translator` trait, `CancellationToken` for live preview, `8 s` timeout, HTTPS enforcement).

## In Progress
- None (stopped at Gate 2 waiting for user approval).

## Blocked
- Waiting for user review and approval of `docs/ARCHITECTURE.md` and `docs/adr/001..004.md`.

## Top Risks
- **R-01:** Focus restoration timing (`SetForegroundWindow` on Windows / `activateWithOptions` on macOS) — mitigated by explicit handle capture + `150 ms` foreground verification poll before firing `Ctrl+V`/`Cmd+V`.
- **R-02:** Clipboard file-reference (`CF_HDROP` / Finder file copy) limitation in `tauri-plugin-clipboard-manager` — documented transparently in `ADR-003` (text and images are preserved).
- **R-03:** On-prem LLM endpoints using self-signed TLS or plain HTTP on LAN — MVP enforces `HTTPS` (allowing `http://` only on `localhost`/`127.0.0.1`); if LAN HTTP/custom CA is needed later, can be added via explicit config flag + ADR.
