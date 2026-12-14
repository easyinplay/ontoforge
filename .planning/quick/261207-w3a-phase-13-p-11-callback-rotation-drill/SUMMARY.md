---
quick_id: 261207-w3a
phase: 13
status: complete
---

# P-11 SQLite callback rotation evidence sub-slice

On one file-backed SQLite database, the normal Host and a synthetic loopback TLS IdP issued one session through the real callback under key A and another under active key B during overlap. The original A Cookie still worked during overlap. After config-only retirement of A, the same A Cookie returned `401 UNAUTHENTICATED` and the same B Cookie returned `200` with the authorized BER row, without re-issuance. Restoring the original ring recovered the still-valid A Cookie. The stored envelope framing corroborated the active key IDs without decrypting or printing snapshots; the fixture directory check showed no net new files during the measured rotation sequence.

Independent source review and final diagnostic readback verified config reuse, unchanged Cookie replay and static diagnostics on the changed paths. Final independent serial run exited 0: `console_session_evidence` 9/9, synthetic activation and drill 1/1 each, exact per-layer fixture counts 1/4/1/0 and 2/2/2/0, fmt check and strict scoped Clippy passed. The two synthetic TLS tests are ignored by the ordinary Cargo run and were executed separately through the driver.

This is same-process Host recreation, not cross-process restart, production deployment, or PostgreSQL HTTP evidence. Full P-11 backend evidence/adjudication and S-25 remain separate. No production, dependency, staging, commit or deployment changes in this slice.
