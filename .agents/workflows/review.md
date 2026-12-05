---
description: Pre-release review - QA + security + architecture drift, go/no-go
---

Do not modify code.
1. Load skill `qa-engineer`: full regression per docs/TEST-PLAN.md -> docs/TEST-REPORT.md.
2. Load skill `security-reviewer`: run `cargo audit` and `npm audit`, review code -> docs/SECURITY-REVIEW.md with verdict.
3. Load skill `architect`: compare code vs docs/ARCHITECTURE.md, list drift and tech debt.
4. Vietnamese summary for management: overall status, top 5 issues by severity,
   go/no-go recommendation, actions + owner role.
