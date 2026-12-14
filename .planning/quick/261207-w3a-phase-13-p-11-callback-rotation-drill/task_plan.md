---
quick_id: 261207-w3a
phase: 13
status: ready-to-execute
---

# P-11 SQLite real-callback rotation drill

One test-only evidence sub-slice, not full P-11 or S-25 closure. Exercise the REAL console callback issuance path (synthetic loopback TLS IdP, production-shaped Host, file-backed SQLite) inside an operational key rotation, reusing the fixture patterns of `console_login_activation.rs` and `console_session_evidence.rs`. No production edits, deps, Git writes, deployment, external services, shared DB or real credentials.

1. Sequence on the same file-backed SQLite across Host instances in one OS process: key A active → real login start + valid callback issues session cookie C1 (exact 302, `__Host-of_session` shape). Restart with B active and A decrypt-only → C1 authenticates exact 200 with authorized row; a SECOND real callback issues cookie C2 (proves the live callback actually seals under the overlap active key — verify against the row's stored key id or digest-side evidence in-test, assertions only, never print cookie/key/proof/secret bytes). Retire A by removing only its config reference → restart → replay the SAME C1 text: exact 401 with static `UNAUTHENTICATED`; replay the SAME C2 text: exact 200 with row. No re-issuance after retirement.
2. Positive rollback control: restore original ring verbatim → same C1 recovers exact 200 (within absolute/idle budgets — keep them generous). Preserve all zero-new-files inspected-directory controls. Diagnostics carry only numeric status, static error codes and static labels.
3. Independent locked/offline rerun of the new target plus `console_login_activation` and `console_session_evidence`, fmt check, strict scoped Clippy, and independent review. Reuse or extend the existing `console_login_production.py` driver if natural; do not duplicate the synthetic IdP stack unnecessarily. Record limits: same-process restarts, fixture IdP, no PG. This slice plus existing startup matrix and storage parity evidence then goes to the PG-vs-parity adjudication (tracked separately). S-25 stays independent.
