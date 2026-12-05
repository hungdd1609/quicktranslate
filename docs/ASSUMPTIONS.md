# Project Assumptions Log — QuickTranslate

Per `GEMINI.md` (§5), non-blocking ambiguities are recorded here with explicit defaults so work stays traceable and transparent.

| ID | Date | Phase | Assumption | Status |
|---|---|---|---|---|
| **A-01** | 2026-12-05 | Phase 1 | **Gboard / Samsung Floating Translate Bar is the sole input flow:** User focuses target textbox → presses hotkey → types in Floating Bar (with live preview) → presses `Enter` to fill target textbox (without auto-sending). | Confirmed by User |
| **A-02** | 2026-12-05 | Phase 1 | **Selectable Input & Output languages:** Both Source (`VI`, `EN`, `PT`, `TET`, `Auto`; default `VI`) and Target (`EN`, `VI`, `PT`, `TET`; default `EN`) are explicitly selectable with a quick Swap (`⇄`) action. Technical terms, URLs, `@mentions`, emojis, and code snippets are preserved verbatim. | Confirmed by User |
| **A-03** | 2026-12-05 | Phase 1 | **Portuguese targets `pt-PT` (European / Timor-Leste standard) and Tetum targets modern professional Tetun Dili.** | Confirmed (Gate 1) |
| **A-04** | 2026-12-05 | Phase 1 | **Floating Bar placement:** Defaults to bottom-center of the active monitor, is draggable, and remembers its last dragged position. | Confirmed by User |
| **A-05** | 2026-12-05 | Phase 1 | **Local history (`F6`) defaults to OFF (opt-in)** with a 1-click enable toggle and Clear History button. | Confirmed by User |
| **A-06** | 2026-12-05 | Phase 1–2 | **Default Gemini model is `gemini-2.5-flash`** (configurable in Settings) with a `500 ms` typing debounce for Live Preview. | Active |
| **A-07** | 2026-12-05 | Phase 2 | **Extended Supported Language List Extensibility:** Language enum starts with `VI`, `EN`, `PT`, `TET` (plus `Auto` for input) per MVP scope, structured cleanly in config/types so adding new languages later requires zero architectural change. | Active |
