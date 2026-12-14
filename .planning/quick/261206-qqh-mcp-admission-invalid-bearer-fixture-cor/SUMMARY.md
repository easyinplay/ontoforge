---
quick_id: 261206-qqh
status: complete
---

# MCP admission fixture correction

The rejected-request case now builds the request and replaces the existing Authorization value before sending. It supplies one invalid bearer instead of appending a second field. The original 401, permit-release, successful recovery, and audit assertions are unchanged. No production code or dependencies changed.

- Independent focused run: 4 passed, 0 failed. Scoped format and strict Clippy passed.
- Independent `cargo test --locked --offline -j 1 -p ontoforge-server --lib --tests`: 299 passed, 0 failed, 12 ignored; Cargo exit 0. The formerly failing admission target passed 4/4 in this run.
- Independent Rust review: approved, no blockers. HEAD and index fingerprint match baseline; no staging, commit, push, or deployment.

This is a server regression result, not a full workspace pass. The known workspace OpenAPI snapshot mismatch was not rerun; S-25 remains pending independently.
