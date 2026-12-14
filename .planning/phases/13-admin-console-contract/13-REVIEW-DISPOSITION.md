# 13-REVIEW-DISPOSITION — Phase 13 lead adjudication (2026-11-11)

**Status**: adjudicated partially by lead. **NOT a blanket APPROVE**; Phase 13 not
complete; contract v3 rewrite/implementation not started. Raw reviews immutable:
`13-ARCHITECTURE-REVIEW.md` (proxy Flash), `13-IDENTITY-SECOND-OPINION-stdout.txt`
(gpt-6-1-sol, verified GPT-6.1 Sol Low Thinking).

## Adopted findings (grounded)

- **B-1/B-2 (delegation)**: protect BOTH business and management grants under an
  ops-fixed delegable envelope `D(actor)` — never a use-permission union. Reject
  unprovable CEL inclusion: initial safe surface = exact preapproved templates +
  semantic dependency digest only. Grants matched as complete tuples
  (property+filter), never cross-product unions. No dynamic wildcard / no API
  redelegation; batch via concrete selector expansion only. Group delegation only
  ops-approved group-envelopes; actor's own authorization path (direct + group-bound
  roles) protected. Public scope edits: patch → load/merge **full** state in-tx,
  unaffected roles preserved.
- **B-3 (lease)**: `pg_advisory_xact_lock` is NOT a process lease; no SQLite
  equivalent — runtime lease/epoch (renew-loss, preemption) is NEW engineering work,
  outstanding issue, not a product decision and not a review pass. Scope controller
  ownership without silently breaking legacy non-managed serving; concrete lease
  implementation + tests required before the runtime-apply slice.
- **B-4 (session identity)**: proxy's encrypted-cookie-JWT-reverify REJECTED as
  default (reverify doesn't refresh IdP claims; doesn't replace server revoke).
  gpt Option A (memory-only principal + opaque random cookie) agreed as minimum
  safer baseline under the no-durable-groups rule. **NOT adopted yet** — restart
  behavior is a product value decision (below). Both options require explicit max
  identity age + no false immediate-IdP-revocation guarantee. Settled either way:
  server role/binding changes effective per request; logout/server-revoke immediate;
  no refresh tokens in initial Option A.
- **Credentials**: opaque alias only. GPT's loose "secret write" advice to accept
  plaintext browser passwords REJECTED; ops trust-root/material boundaries remain.
- **M-12**: verified — SDK codec is JSON-number→BigInt; the "decimal-string existing
  convention" claim was wrong. v1 wire UNCHANGED; any admin numeric representation
  is a NEW contract element (prefer reusing the lossless BigInt codec for v2);
  pending contract v3 correction.
- **M-1**: admin surface must be defined computationally next revision.
- **M-2**: audit responses metadata-only by default (no business payload/PK/params);
  detail requires explicit business-scoped path.
- **M-3**: authority revision is NEW needed mechanism; no existing claim.
- **M-4**: adopted via delegation/full-merge rulings above.
- **M-5**: `scope_store` remains the ONLY role/binding SQL writer; audit helper stays
  in that module behind a protected transaction interface — no parallel SQL loophole.
- **M-6**: `management` serde `default` + `skip_serializing_if` preserves prior
  hashes; grants normalized (sort/dedup); downgrade preflight fails with actionable
  version message — no silent downgrade.
- **M-8**: disable drains then lands applied disabled state (not eternal pending);
  observation guarded by rev + epoch.
- **M-10**: admin command idempotency key = principal + command_id in admin
  namespace; action inside canonical payload hash; 7-day window EXPLICIT; expiry
  semantics an engineering item before command-store impl (no claim expired ids are
  detectable without tombstones).
- **M-13**: preserve actual `ErrorEnvelope.request_id`; no invented `requestId`.
- **M-14**: remove invented `x-of-impersonate` feature entirely.
- No broad upgrade/migration decisions accepted without tests.

## PRODUCT DECISION — resolved 2026-11-11

**Session restart persistence: option (B) chosen.** User verbatim: *"改为持久化会话，
正常重启后保持登录"* — persistent sessions in the existing EditStore backend
(SQLite AND PostgreSQL); normal restart preserves unexpired valid logins;
revoked/expired sessions never resurrect. This supersedes the earlier memory-only
recommendation. Accepted as a **product requirement**, not a security verification
and not Phase 13 completion: the §6.6 encrypted identity snapshot still requires
its explicit ADR exception + security review + ops-provisioned independent key
lifecycle; B3 session slice is unblocked on requirement, not on the pending gates.
No further product questions outstanding.

## Next

Contract §6 session sections surgically aligned to the persistence decision
(2026-11-11); scenario additions S-21..S-26 authored. Remaining v3 corrections
(numeric codec, surface definition, delegation algebra, lease) apply per this
disposition. B1–B5 implementation slices remain pending.
