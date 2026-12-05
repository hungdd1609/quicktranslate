# ADR-001: Frontend UI Framework Selection (React 19 vs Svelte 5 on Tauri 2)

- **Status:** Proposed (Awaiting Gate 2 Approval)
- **Date:** 2026-12-05
- **Author:** Software Architect (`architect` skill)

## Context
`GEMINI.md` (§2) fixes the desktop framework as **Tauri 2** with **TypeScript + Svelte or React**, and sets strict resource budgets (`NFR-02`: installer `< 30 MB`, idle RAM `< 100 MB`) plus strict IME reliability requirements (`R-02`: Vietnamese Telex/VNI `compositionstart`/`compositionend` handling inside the Floating Translate Bar). We must select one frontend framework for MVP.

## Options Ranked

### 1. React 19 + TypeScript + Vite + Plain CSS (Rank #1 — Selected)
- **Pros:**
  - Standard, predictable synthetic/native `onCompositionStart`, `onCompositionEnd`, and `onKeyDown` (`nativeEvent.isComposing`) behaviour across Chromium WebView2 (Windows) and WKWebView (macOS).
  - Mature, zero-quirk unit testing with **Vitest + `@testing-library/react`** (`npm test` in Definition of Done).
  - Bundle size without heavy UI kits is ~`50–60 KB` gzipped—less than `0.3%` of our `30 MB` installer budget; idle memory is dominated by the OS WebView (~`35–65 MB`), easily staying under `100 MB`.
- **Cons:**
  - ~`40 KB` larger JS runtime than Svelte.

### 2. Svelte 5 + TypeScript + Vite (Rank #2)
- **Pros:**
  - Tiny compiled JS output (~`15 KB` gzipped) and concise reactivity runes (`$state`).
- **Cons:**
  - Svelte 5 runes testing setup in Vitest/JSDOM has sharper edges than React Testing Library for simulating low-level IME composition sequences (`compositionstart` → `input` → `compositionend` → `keydown`).

## Decision
Use **React 19 + TypeScript + Vite** styled with **vanilla CSS custom properties** (no heavy component libraries such as MUI or Ant Design). Host both `floating-bar` and `settings` views from a single Vite bundle routed by Tauri window label (`getCurrentWindow().label`) to minimize build size and startup time.

## Consequences
- Fast unit testing of IME composition, debounce timers, and keyboard shortcuts (`Enter`, `Shift+Enter`, `Esc`) via Vitest.
- Installer size remains well under `15 MB` (`< 30 MB` target) and idle RAM stays ~`45–75 MB` (`< 100 MB` target).
