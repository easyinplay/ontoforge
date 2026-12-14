---
quick_id: 261204-u1i
phase: 13
status: incomplete
---

# D-01.2 atomic login issuance

## Verification

- Independent runtime RED: four SQLite real-token bridge failures, four SQLite internal issuance failures, two cached PostgreSQL internal issuance failures, and a SQLite HTTP callback returning 503 instead of 403 before server mapping.
- Independent scoped GREEN: storage lib 56/56, browser sessions 85/85, scope store 12 passed / 3 ignored, SQL exit guard 1/1, cached PostgreSQL issuance and observer 3/3, real-token bridge 6/6, server lib 100/100, Cookie auth 33/33, production-shaped callback and provisional composition fixtures each 1/1. Scoped fmt and Clippy with `-D warnings` passed. PostgreSQL directly observed row-lock waiting and final denial; the intermediate SQLSTATE was not measured.
- SQLite callback: validated disabled identity returns `403 LOGIN_DENIED`, `no-store`, no `Set-Cookie`, no new session row, unchanged login bookkeeping. Active callbacks remain 302. The initial callback rerun hit a build timeout before executing assertions; compiling separately and running the unchanged fixture passed.
- Independent reviews: storage warning with no blocking finding; callback/server `APPROVE`. See `progress.md` for exact commands and evidence limits. The default workspace run exited 101 at the previously recorded OpenAPI snapshot failure (`checked_in_document_matches_static_render`, `crates/ontoforge-api/tests/openapi_snapshot.rs:15`); later targets were not reached. The executor separately reported an MCP admission test expecting 401 and receiving 400, not independently reproduced in the workspace run.

## Open items

- Resolved scope incident: the T4 executor created local commit `60cbadc90241f9a9681ff0eb17a71855e4028f69` against the no-staging/no-commit instruction. After explicit user approval, the coordinator withdrew it locally. HEAD is back at `9cbaaf80cf3381dfeac86fc629d2a8caf97e8d65`; all five files are untracked and their before/after content hashes match. The index fingerprint returned to the recorded baseline with no staged diff. No push or deployment. Tests were not rerun for this Git-only disposition.
- S-25 remains pending: cached PostgreSQL tests establish storage transaction behavior only. The HTTP fixture uses SQLite. Both backends still need equivalent public create/auth/revoke/expiry evidence using an isolated PostgreSQL fixture.
- Unregistered `issuance_race/` drafts are not runnable evidence. The internal storage tests supersede them. A future break-glass runbook must not treat a zero-row account UPDATE as a committed disable.
