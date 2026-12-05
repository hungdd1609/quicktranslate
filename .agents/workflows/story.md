---
description: Build ONE backlog story - usage /story S3
---

1. Load skill `developer`. Restate the story and acceptance criteria from docs/BACKLOG.md.
2. Create an Implementation Plan artifact (files to change, tests to add). Wait for my review.
3. Implement. Run:
   - `cargo test`
   - `cargo clippy -- -D warnings`
   - `npm test`
   - `npm run lint`
4. Fix until all pass. For each bug: root cause first, then fix + regression test.
5. Update docs/STATUS.md. Produce a Walkthrough: what changed, how I test manually on Windows and macOS, known limits.
6. Stop. Do not start another story.
