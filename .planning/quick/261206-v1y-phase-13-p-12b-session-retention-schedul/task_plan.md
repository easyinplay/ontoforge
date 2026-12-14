---
quick_id: 261206-v1y
phase: 13
status: ready-to-execute
---

# P-12b browser-session retention scheduler

Contract: P-00 L-01, P-12b and ADR 0034. Retention only; do not change authentication, routes, schema, dependencies or Git index/HEAD; no deployment, shared DB, real credentials or external calls by implementers.

1. First observe a runtime RED using `crates/ontoforge-server/tests/session_retention.rs`: through existing public Host lifecycle, seed due and live rows in isolated file-backed SQLite, with no console/key configuration. Prove the service starts and stops, and the due row remains when only the background integration is missing. No manual purge in this test. Show the exact runtime assertion failure before any production change.
2. Reuse the guarded purge transaction in `crates/ontoforge-storage/src/browser_sessions/purge.rs`; add a key/policy-independent batch entry point and preserve the existing method, fail-closed behavior, bounded retries and fresh in-transaction clock. For L-01, examined means selected candidates in the final acknowledged attempt, not DB engine scans; deleted means acknowledged deletes. Do not count unknown outcomes, add a COUNT query or broaden errors unnecessarily. Stop that run on batch failure, without claiming rollback or reporting its deletion count as zero.
3. Own a single post-boot run and subsequent fixed delays around one hour with jitter in `ServerHost::serve_initialized`, using the current cancellation/deadline and no secret or runtime dependency. Keep batch size <=256 and independently bound batches and elapsed time per run; use existing monotonic timing and standard-library jitter. Never block readiness on purge. On shutdown/early listener exit stop new batches, allow an in-flight batch to finish within deadline, and ensure no detached task; cancellation during commit has unknown outcome. Keep logs to aggregate counts and static lifecycle messages only. Synchronize `crates/ontoforge-server/src/lib.rs` mount with P-10, which owns its route hunk; do not edit that file while P-10 is writing it.
4. Verify periodic/jitter/bounds/failure/shutdown deterministically; verify real SQLite and isolated cached PostgreSQL concurrency, due/live row behavior and no double-counted acknowledged deletes. Run scoped fmt/test/Clippy independently and review, including lifecycle cancellation and auth non-regression. Report unavailable backends and known workspace failures instead of assuming parity. S-25 HTTP parity is independent.
