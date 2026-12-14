---
quick_id: 261206-up6
phase: 13
status: ready-to-execute
---

# P-12 operator runbook draft

Documentation only. Follow ADR 0033 §§11–12 and current config loaders. Add one draft in `docs/console-session-operations.md`; no acceptance/status changes, secrets, dependencies, staging, commit, deploy, or changes outside that document and this quick's planning notes.

1. Cross-check provisioning, normal restart, all-readers-first rotation, and restore-before-traffic against the ADR, config and loaders. Cover snapshot vs CSRF vs OIDC secrets, no key ID reuse, stable epoch, controlled retirement with affected-session invalidation, and restore isolation across instances. Mark operator-only and unverified actions; do not imply hot reload or a production drill.
2. Have an independent reader check each actionable claim and evidence boundary. Reconcile wording with P-11 evidence after it exists; do not anticipate its result. Do not close P-12 or any broader activation outcome.

TDD does not apply: documentation only. Verify by source and evidence review.
