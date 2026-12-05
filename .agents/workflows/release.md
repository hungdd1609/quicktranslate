---
description: Prepare a release - usage /release 0.1.0
---

Preconditions (stop and report if any fails):
- docs/TEST-REPORT.md has no open P1/P2.
- docs/SECURITY-REVIEW.md verdict is PASS or PASS WITH CONDITIONS.

1. Load skill `developer`. Bump version, update CHANGELOG.md.
2. Check GitHub Actions builds .msi (Windows) and .dmg (macOS); list artifacts.
3. Write docs/RELEASE-NOTES.md and a rollback note (reinstall previous version, where settings live).
4. Give me a manual smoke-test checklist (max 10 items) for both OS.
5. STOP before any git tag / push. Wait for my approval.
