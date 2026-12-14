---
status: complete
completed: 2026-11-30
---

# 261130-il7 — P-04 response-contract lock

## Outcome

Accepted after independent review (approve, no blocking findings) and lead
verification rerun. The provisional response choices are now locked production
contract.

## Delivered

1. Binding cookie renamed `ofpre` → `__Host-of_login` in the composer constant,
   exactly once (matrix N-01); N-02 coupling note replaces the provisional doc
   comment (load-bearing prefix — name must change if the attribute set ever
   weakens).
2. Contract §1.4 gained exactly three rows: `LOGIN_FAILED` 400, `LOGIN_DENIED`
   403, `LOGIN_UNAVAILABLE` 503 (F-02 deliberate contract edit).
3. Fixture adapter error mapping aligned to the locked E-table:
   `CallbackRejected`/`PendingUnavailable`/`VerificationFailed` → 400 with
   per-variant E-row comment anchors; wildcard → 503. No `LOGIN_DENIED` arm
   (F-01: no producing path today — absence verified correct, not a gap).
4. Drift audit passed: session cookie name, redirect statuses, host-only
   attribute set, Max-Age semantics byte-identical.

## Evidence

- `.tmp-261130-il7/` — RED evidence (literal assertions failing against the
  old constant, proving deliberate rename), GREEN unit evidence, Python driver
  output with exact connection counts.
- Lead independent rerun: fmt clean, clippy `-D warnings` clean, server lib
  37/37, Python fixture exit 0, `wrong_browser_400 replay_400 downstream_400`.
- Independent reviewer: approve; two low observations — one fixed in-place
  (wildcard arm comment now carries the P-02/P-03 revisit requirement for
  `AuthorizationRejected` → `LOGIN_DENIED`), one recorded as declared out of
  scope (fixture extraction-layer 403 vs matrix E-12's 400 — belongs to the
  handler-design slice).

## Executor deviation (accepted)

`#[allow(clippy::match_same_arms)]` with justification comment on the fixture
mapping — the three 400 arms stay separate so each keeps its greppable E-row
anchor; clippy-documented resolution. Reviewer confirmed the structure.

## Boundaries held

Exactly four files edited (composer, composer tests, fixture, contract). No
route registration, no handler work, no extraction-layer retrofit (E-06/E-11
belong to the handler slice), no commits. Production login routes and Cookie
authentication remain disabled.
