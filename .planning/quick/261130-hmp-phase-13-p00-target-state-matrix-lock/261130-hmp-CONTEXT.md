# Quick Task 261130-hmp: P-00 target-state matrix lock — owner decisions

**Gathered:** 2026-11-30
**Status:** Locked inputs for the matrix

These decisions were made by the owner after independent Antigravity review
and comparable-product research. They are inputs the matrix must incorporate,
not open questions.

## Locked decisions

1. **Binding cookie production name: `__Host-of_login`.** Adopted from the
   independent review. Attribute set already satisfies all `__Host-` rules
   (Secure, Path=/, no Domain), so the prefix is zero-cost browser-enforced
   integrity against cookie tossing and future misconfiguration. Same `of_`
   namespace as `__Host-of_session`. The composer constant `ofpre` is replaced
   as the deliberate one-time contract edit the literal-name assertions exist
   to force.

2. **Callback/browser error taxonomy: 3+1 split.** `LOGIN_FAILED` (400) for
   the indistinguishable callback-rejection cluster (PendingUnavailable at
   callback, CallbackRejected, VerificationFailed — must be identical in
   status and body to prevent state/binding oracle). `LOGIN_DENIED` (403) for
   post-validation access refusal (IdP `error=` after state+binding pass, and
   future authenticated-but-unauthorized cases). `LOGIN_UNAVAILABLE` (503) for
   infrastructure/operator failures (InvalidConfiguration, DiscoveryUnavailable,
   CredentialUnavailable, PendingUnavailable at login start, TokenExchangeFailed,
   SessionIssuanceFailed) — one code so infrastructure classification is not
   public reconnaissance, and SessionIssuanceFailed never implies a write did
   or did not happen. `INVALID_RETURN_URL` (400) stays as already contracted.
   HTML/JSON content negotiation and operator-facing request IDs are
   implementation details for later slices, not matrix-level locks.

3. **User-disabled enforcement: implement now.** Add nullable `disabled_at`
   timestamp to `of_user` (NULL = active). Enforce at login issuance
   (→ LOGIN_DENIED), per session-authenticated request (→ 401 + revoke the
   session row), per bearer-authenticated request if bearers map to users
   (→ 401). Break-glass operator SQL documented until the management surface
   exists. The matrix must include this as an activation-scope item, not a
   deferral.

4. **Expired-session purge scheduling: in activation scope.** In-process
   periodic task (interval ~1h with jitter, plus a post-boot run), bounded
   batched deletes, counts-only logging. Correctness never depends on it —
   read-time enforcement already exists. Justification: encrypted identity
   snapshots must not be retained past their purpose, and activation is when
   rows start accumulating.

## Scope notes for the matrix author

- These four answers close the matrix's major open questions. The matrix's
   remaining work is the config-class × route behavior table, the test-row
   survival/flip/re-expression mapping, and stable row identifiers.
- Nothing here activates routes or authorizes implementation. P-00 output is
   still a specification document.
