---
quick_id: 261206-v1y
phase: 13
status: complete
---

# P-12b session retention scheduling

The Host drives one key-independent retention future on successful startup, then waits one hour plus bounded jitter between runs. It reuses the existing guarded transaction with at most 256 candidates per batch, a 16-batch run cap, and monotonic batch/run budgets. Shutdown stops new batches, drops the owned future before existing lifecycle cleanup under the original deadline, and never leaves a detached scheduler. Logs report acknowledged aggregate counts, not unknown outcomes or row data. Authentication, existing routes, schema, and dependencies are unchanged.

## Evidence

- Native SQLite listener RED: exit 101, one failure after health and clean shutdown succeeded: the due row remained. Final independent locked/offline server lib and integration rerun: 26 targets, 319 passed, 0 failed, 12 ignored, including retention 8/8 and Cookie auth 46/46. Private scheduler tests cover cadence, cancellation, timeout and bounds with injected timings. Read-only fmt and scoped strict Clippy both exited 0.
- Final independent storage rerun: SQLite browser sessions 90/90; cached isolated PostgreSQL dual-worker test 1/1. The SQLite listener tests establish Host startup/cleanup and live-row preservation. Two SQLite workers share one store/pool for the same-file test; the independent SQLite stores in the other test use different files. Two PostgreSQL workers use independent stores over the same isolated schema pair and acknowledge exactly one deletion for each due row. The worker tests prove batch accounting, not the production run loop's exact termination protocol. PostgreSQL Host lifecycle and S-25 HTTP parity were not exercised.
- Independent source review found no implementation blocker. It confirmed ownership and drop before lifecycle cleanup, the shared deadline, unchanged routing, and acknowledged-only counters. Production 45 s/600 s literals were not fault-injected against a real database. An earlier run reported four failures without retaining their names or messages; root cause unknown and not reproduced in the final serial run. The workspace OpenAPI snapshot mismatch was not rerun; no whole-workspace pass is claimed.
- HEAD and Git index fingerprint match the coordinator baseline. No staging, commits, deployment, added dependency, external service, or shared database.
