---
quick_id: 261206-u8p
phase: 13
status: ready-to-execute
---

# P-10 guarded browser logout

Contract: P-00 M-14, X-03/X-04/X-06; reuse P-07 proof verification and P-09 cookie-only dispatch. Conditional POST `/api/auth/logout` on complete non-dev hosts with the proof policy. Do not regenerate or clear cookies. Confirmed revocation returns empty 204; existing auth-namespace finalizer enforces singleton no-store. Sequential repeated logout with the same revoked Cookie returns 401. Preserve P-07 ordering: forged/carrier selection, live session and scope, then existing Origin/proof check before explicit revocation. Authentication may perform its existing idle touch or disabled-account cleanup; a proof rejection on an eligible session leaves it usable, not necessarily byte-identical. Revoke only the authenticated session. Two concurrent requests already admitted before either revokes may both receive 204 under the existing idempotent storage primitive; sequential reuse is 401. Map revoke failure to a static unavailable response, without promising rollback or adding automatic retries. On uncertain revocation fail closed without claiming no change. No bearer verifier for this route, IdP logout, cascade, new deps, Git writes or deployment. S-25 remains independently pending.

1. Non-mutating runtime RED: valid synthetic Cookie without proof should be 403 rather than unmounted 404, with no session revocation. Persist exact evidence before implementation.
2. GREEN: share cookie-only carrier handling with session introspection where natural, and use existing proof gate and guarded revoke primitive. No extra session authentication read, no duplicate token parser, no body-driven bypass. Preserve both original business mutation and read signals.
3. Real-listener contract tests: valid proof from existing session endpoint gives 204/no body/no-store/no Set-Cookie; same session returns 401 after logout and SQLite reopen; proof rejection leaves session usable. Exercise targeted negative carrier/host/wrong-method controls and adjacent regressions. Review independently, verify fmt and strict scoped Clippy, and report coverage boundaries and any failures before closure.
