---
quick_id: 261206-ui8
phase: 13
status: ready-to-execute
---

# P-11 SQLite rotation overlap evidence

One test-only evidence sub-slice, not a P-11 or S-25 completion claim. Reuse the real local Host, file-backed SQLite, and synthetic fixture in `crates/ontoforge/tests/console_session_evidence.rs`. Extend the existing unknown-key case, keeping the key-rollback and inspected-file checks. No new production code, deps, Git writes, deployment or external service. P-10 has independent file scope; do not touch its paths.

1. Old ring active: existing old Cookie exact 200 with BER. Restart same process and DB with replacement active and both IDs readable. Old Cookie exact 200 with BER. Issue a second session under the overlap keyring through the existing storage fixture (not the callback).
2. Restart with replacement alone (remove old ID from config, never remove configured files). The same old Cookie now returns exact 401 and parsed static `UNAUTHENTICATED`. The same overlap-issued Cookie still returns exact 200 with BER. Do not issue it again after retirement. Preserve the existing restore-old-ring control and all non-key configuration. Do not print body text, proofs, cookies, keys, or snapshots in diagnostics.
3. Independently run scoped listener suite, fmt, strict Clippy and review. Existing startup/lazy secret evidence is referenced, not recounted as a fresh rerun. Record clear limits: fixture issuance plus real host restore, not active Host callback issuance; no PG HTTP evidence. Complete only this SQLite evidence sub-slice. Full P-11 still requires current startup/lazy secret checks, real callback issuance evidence if not otherwise established, and either PG rotation or explicitly adjudicated parity. S-25 stays separate.

TDD note: this task verifies behavior already implemented, not a behavior change; no artificial RED is claimed. A contract failure is reported, not bypassed or repaired in production here.
