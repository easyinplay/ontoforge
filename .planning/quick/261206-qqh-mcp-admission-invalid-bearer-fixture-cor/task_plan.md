---
quick_id: 261206-qqh
status: ready-to-execute
---

# MCP admission invalid-bearer fixture correction

The verified fixture chains a second `bearer_auth` on an already-authenticated local request builder. The resolved dependency source appends values. This tests duplicate malformed credentials (400) rather than one invalid bearer (401). Keep production authentication unchanged.

1. In `crates/ontoforge-server/tests/mcp_execution_admission.rs`, have the fixture supply only one bearer value for the negative row, preserving the exact 401 and all permit-release and recovery assertions. Keep change small; no new dependencies or production edits.
2. Run the named target locked/offline, keep full test output and Cargo's exit. Check formatting, strict scoped Clippy and independent Rust/code review. Preserve Git HEAD/index and record results. No Git writes, staging, commits, external requests or deployment. No change to P-09 acceptance, S-25, or the known workspace OpenAPI failure.

This fixes the test fixture, not application behavior; the prior independent 400-versus-401 failure and local source readback are the baseline.
