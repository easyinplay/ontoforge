---
quick_id: 261207-w5b
phase: 13
status: ready-to-execute
---

# OpenAPI snapshot license drift repair

Pre-existing workspace failure, independent of Phase 13 behavior. Verified root cause: release commit `d8a6bc36` added `Apache-2.0` to workspace/api `Cargo.toml` license fields, and the locked utoipa-gen macro populates `/info/license/name` and `/info/license/identifier` from `CARGO_PKG_LICENSE`, but `docs/openapi.json` was never regenerated. Only those two JSON fields differ; no endpoint/schema/response drift.

1. Regenerate the checked-in document through the existing export path (`crates/ontoforge/src/serve.rs` `--export-openapi`, not hand-editing) into a temp location first; verify the diff against `docs/openapi.json` touches only the license block before replacing it. If the diff contains anything else, stop and report — do not accept drift wholesale.
2. Run `cargo test --locked --offline -p ontoforge-api` independently; report native exit and per-test results, including the previously failing `checked_in_document_matches_static_render`. fmt/Clippy N/A beyond what the crate already enforces (JSON only). No dependency, staging, commit, deploy, or any other file change. Not Phase 13 acceptance evidence — workspace hygiene only.
