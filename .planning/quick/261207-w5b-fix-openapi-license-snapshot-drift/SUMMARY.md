---
quick_id: 261207-w5b
status: complete
---

# OpenAPI snapshot license drift repair

Regenerated `docs/openapi.json` through the existing `--export-openapi` path. Verified before replacement that the regenerated document differed only in the license block (`/info/license/name` `""` → `Apache-2.0`, plus `/info/license/identifier` `Apache-2.0`) — matching the release-commit `d8a6bc36` license addition the utoipa macro reads from `CARGO_PKG_LICENSE`. No endpoint/schema/response drift.

Independent locked/offline `cargo test -p ontoforge-api`: all targets green — lib 1/1, integration 8/8 including the previously failing `checked_in_document_matches_static_render`, doc-tests trivially pass. The diff is exactly +2/-1 lines. No other files touched, no dependencies, no staging, no commits, no deployment. This clears the known workspace failure but is not a full workspace rerun and not Phase 13 evidence.
