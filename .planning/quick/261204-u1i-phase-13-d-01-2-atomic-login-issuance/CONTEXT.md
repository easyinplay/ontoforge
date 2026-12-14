# 261204-u1i CONTEXT — D-01 point 2 atomic login issuance

## Owner-approved design (explicitly approved 2026-12-04 — LOCKED, non-negotiable)

The user approved this design verbatim. Every point below is a locked decision; the plan
implements them, it does not reopen them.

1. **Single atomic transaction.** After an existing valid OIDC validation, one DB transaction
   atomically: (a) resolves disabled eligibility (`of_user.disabled_at`), (b) writes the local
   `of_user` login bookkeeping, and (c) inserts the session row.
2. **Missing row = active.** Any non-null `disabled_at` denies with 403 `LOGIN_DENIED`, no
   `Set-Cookie` of any kind, no session row, and no bookkeeping change for the disabled principal.
3. **Ordering correctness on both backends** against concurrent committed disable / first-login.
4. **Signing first** (sealed/inserted in the same transaction) means existing request-side
   freshness denies after disable; no cascade (D-04 piecemeal stands).
5. **Fail closed with rollback where the outcome is known.** Unknown commit outcome: never
   retried, never emits a cookie, never claimed as a rollback.
6. **Retain post-commit clock/time eligibility** — it is NOT a disabled recheck and must not
   become one. `last_login_at` represents committed issuance, not delivery; acknowledged commit
   followed by time failure can leave records (accepted shape).
7. **Existing bearer / management / cookie formats and matrix unchanged.**

## Provenance of the design

- Prior public Keycloak/Grafana sources support denial-before-session but NOT atomic semantics —
  they informed the posture, not the mechanism.
- The anonymized Antigravity second opinion independently recommended the atomic guarded upsert
  and fail-closed posture. **Not adopted**: its advice to remove post-commit eligibility or to
  change the existing taxonomy/retry. Those two recommendations were explicitly rejected by the
  owner.

## Key technical findings (verified by reading code at authoring, 2026-12-04)

- **Targeting seam**: `create_from_validated_id_token` (production validated-token path, sole
  production caller `ConsoleLoginRuntime::complete`) vs `create(evidence)` (low-level raw path
  used by fixtures). Enforcement goes ONLY in the former; the latter stays byte-identical.
- **`login_in` already correct**: its `ON CONFLICT` updates only `last_login_at`, never names
  `disabled_at` — so an upsert preserves a concurrent/committed disable. It is currently private;
  widening to `pub(crate)` is the whole storage-seam change. `read_disabled_in` is already
  `pub(crate)`. No new public seam needed (both halves live in `ontoforge-storage`).
- **`record_login` has zero production callers** and opens its own transaction — wrong shape here.
  `LoginRecorder` is a request-path rate limiter, irrelevant to issuance. Neither is wired.
- **Helpers are `WriteTx`-generic** (`sql_exit::build`/`execute_built`/`fetch_cells`), so `login_in`
  and `read_disabled_in` run verbatim inside a session (`begin_session_write`) transaction.
- **PG RR correctness mechanism**: upsert-first ordering makes the transaction WRITE-conflict
  with any concurrent disable of the same row before the lock-free read. Read-first would be
  wrong (frozen snapshot misses post-snapshot disable). Cases A/B/C in PLAN §3. SQLite: total
  writer serialization via `BEGIN IMMEDIATE`.
- **The structural split**: `create_attempt`'s body must be extracted into a crate-private
  `insert_session_in(tx, ...)` so both `create()` and the guarded path share the identical
  session-insert machinery inside a caller-owned transaction.
- **New closed variants**: `SessionStoreError::PrincipalDisabled` and `ConsoleLoginError::IssuanceDenied`
  — additive, never reused existing variants (avoids conflating the E-03 IdP-denial with the
  issuance-denial). Handler callback table maps `IssuanceDenied`→`LoginDenied` (403, zero
  Set-Cookie — wire shape already exists in `console_login_response.rs`).

## Hard boundaries

- No production edits until the plan is ready (owner requirement). No broad phase advance.
- No changes to per-request enforcement (D-01 point 3), bearer mapping (D-03), cascade (D-04),
  formats, taxonomy beyond the additive variants.
- No new migration, no new requirements, no new PG provisioner. S-25 HTTP PG parity stays pending.
- Test-first with runtime RED observed (not compile failure). Deterministic forced-order race
  harness on SQLite + cached embedded PG reusing existing idioms. Separate callback HTTP
  regression on the existing synthetic fixture AFTER storage coverage is green.
- No commits, deps, network, staging, external calls.

## Open questions / decision blockers

None blocking. The one forward-looking uncertainty is PLAN §9/§10: if the forced-order race
harness empirically refutes the upsert-first correctness argument on PG (a gap where the
lock-free read still misses a committed disable), the fallback (a row-locking eligibility read)
is a semantic change that must come back to the owner — the executor must NOT implement it
unilaterally. This is recorded as a design-escalation boundary, not a blocker to starting.
