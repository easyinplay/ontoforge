---
quick_id: 261206-n21
phase: 13
status: ready-to-execute
---

# P-09 session introspection and CSRF delivery

Contract: Phase 13 §6.4, P-00 M-04/M-09/M-15 and X-03/X-05/X-06. Mount only `GET /api/auth/session`, on complete non-dev login hosts with the existing provisioned request-proof policy. Without proof policy the delivery capability is absent (404); existing Cookie business reads and explicit invalid-policy startup failure are unchanged. Keep exact fields `csrfToken`, `expiresAt` (stored absolute deadline), `idleExpiresAt` (committed post-touch deadline), both times decimal Unix-second strings. No identity, digest, Cookie, persistence or logging of proof; existing auth namespace no-store applies on success and errors. No logout or other route changes.

1. Test-only RED: use current real local synthetic Host fixtures and issue a valid synthetic session. Check expected 200 and minimal body/headers, derive the expected proof with the existing test key and issued digest, inspect timing as feasible from the same fixture, and collect runtime 404 before production edits. Pin inert and policy-absent hosts, unauthenticated outcomes, forged/mixed/malformed carrier precedence, and no Set-Cookie. No business writes.
2. GREEN: reuse the existing forged-context and bounded carrier selection and the live Cookie decision (including disabled/revocation behavior); bearer-only does not authenticate for delivery and mixed/malformed retain their existing errors. Expose only the needed deadlines from the successful decision using existing TouchOutcome data. Use the existing digest, loaded policy and proof derivation. Preserve timing, scope/failure semantics, and idle-touch policy, without an extra database query or storing credential material in a general RequestContext. Exact response fields only.
3. Independently run scoped real-listener and auth/storage/server regressions, fmt and strict Clippy, and defensive Rust/code/security review. S-25 remains separate; no new dependencies, staging, commits, push, deployment or external service requests from tests.

## Next Step

Test-only work; coordinator must observe runtime RED before GREEN.
