# Project Status — QuickTranslate

Last updated: 2026-12-07

## Current Version & State
- **Release `v0.6.0`** — **COMPLETED, VERIFIED & INSTALLED LIVE**

## Milestone Summary (`v0.1.0` → `v0.6.0`)
| Version | Capabilities Delivered | Verification |
|---|---|---|
| `v0.1.0` | Floating Translate Bar, Telex/VNI IME safety, Gemini & OpenAI-Compat providers, Keychain, `SecretText`, Clipboard Guard, Opt-in History, CI | Passed |
| `v0.2.0`–`0.2.1` | Zero-key `GoogleFree` default provider, OS `ON/OFF` Input Mode (`Cmd+;`), leading-space pass-through, thread-safe CoreGraphics `Cmd+V` | Passed |
| `v0.3.0` | 105+ Google Translate language catalog, multi-column searchable `LanguagePicker`, dynamic Menu Bar sync | Passed |
| `v0.4.0` | Downloadable quantized ONNX WASM Offline Neural Packs (`qtmodel://`), 1-hop & 2-hop pivot routing, automatic offline fallback | Passed |
| `v0.5.0` | Non-activating Mouse Selection Tooltip (Dictionary POS/IPA/Audio/Usage/Examples + Sentence Meaning), independent Reading vs Chat languages, Top 10 Popular Global Languages + Korean Offline Pack, responsive no-wrap UI polish | Passed |
| `v0.6.0` | 10-language native UI localization (`en` default + `vi`, `zh-CN`, `ja`, `ko`, `es`, `fr`, `pt`, `ru`, `id` + `auto` OS detection) with `0 ms` live switching across all windows & OS Tray | **62/62 Cargo + 55/55 Vitest Passed** |

## Quality Gates (`v0.6.0`)
- **Rust Core (`src-tauri/`):** `62 passed, 0 failed` (`+1` live API integration test verified), `cargo clippy --all-targets -- -D warnings` (`0` warnings).
- **WebView Frontend (`src/`):** `7 suites, 55 passed, 0 failed` (`vitest`), `eslint src --max-warnings=0` (`0` warnings), `npm audit` (`0` vulnerabilities).
- **Bundle Size:** `QuickTranslate_0.6.0_aarch64.dmg` = **`10 MB`** (budget `< 30 MB`).
