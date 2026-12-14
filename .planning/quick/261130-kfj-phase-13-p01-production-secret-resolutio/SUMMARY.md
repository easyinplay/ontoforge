---
status: complete
completed: 2026-11-30
---

# 261130-kfj (P-01) — production deferred client-secret resolution

## Outcome

Accepted after independent review (APPROVE, no blocking findings) and lead
verification. Production deferred client-secret resolution exists as an
isolated, fully evidence-covered module; both fixtures now consume it.

## Delivered

- `console_login_secret.rs` (new): `ConsoleSecretReference::capture` (pure,
  zero I/O, defense-in-depth exactly-one revalidation) + `.resolver` producing
  the `FnOnce() -> Option<ConsoleClientSecret> + Send` closure `complete()`
  consumes. Resolution strictly at invocation time; every failure mode
  collapses to `None` → `CredentialUnavailable` → 503 `LOGIN_UNAVAILABLE` (E-08).
  Zero logging; redacted Debug; secrecy not promoted (auth re-export only).
- Canary counting evidence: production resolver (not a mock) invoked zero times
  across five rejection scenarios including the IdP-error denial branch,
  exactly once on the consumption path, zero increments on replay (R8/R9).
  Redaction scan across all error variant Display/Debug plus real seeded errors
  (R10). Per-test private static counters — parallelism-safe by construction.
- R11: both loopback fixtures adopt the production resolver; composition
  fixture captures+builds per request (matching the P-03 seam shape).

## Evidence

- `.tmp-261130-p01/` — honest compile-failure RED, GREEN gates, counting
  evidence, attempt-log.md with every driver run documented.
- Lead independent rerun: fmt clean, clippy `-D warnings` clean, server lib
  96/96 in a recovered window (corroborating the flake-not-regression judgment).
- Loopback twin driver green with exact counts.

## B3i02 disposition

Composition exact-counts driver remains environment-blocked (8 documented
runs, zero green in the 10054 storm window). Reviewer assessed compensating
evidence logically sufficient for this slice's actual obligation (resolver
correctness): twin green, four composition runs reached the exact
secret-verifying token listener with correct resolution before failing at
varying transport points. Not recorded as a passed gate. Residual evidence
debt owned by the open b3i02 debug record; P-03's exact-count gate is NOT
certified by this disposition and must be evaluated on its own window.

## Reviewer findings disposition

1. attempt-log overstatement (five→four runs, count-before-verify
   qualification): corrected in place 2026-11-30.
2. Inherited engine issue tracked forward: file-backed resolution in
   `ontoforge-engine` `config.rs:1431-1441` leaves an unzeroized plaintext
   intermediate (`String::from_utf8` local) — pre-existing, outside P-01 scope,
   flagged for the P-13 security review or an engine hardening slice.
3. Forward risk noted for P-03: file-branch resolution performs bounded
   synchronous filesystem I/O inside async `complete()` — capacity/tail-latency
   constraint to treat consciously at registration time.
4. P-03 design constraint: `resolver(self)` consumes the reference without
   `Clone` — registration must retain a config/factory input, exactly as the
   composition fixture already demonstrates.

## Boundaries held

Six files only (module + tests + lib line + two fixtures). No serve.rs/Host
wiring, no route registration, no Cargo changes, no staging, no commits.
Production login routes and Cookie authentication remain disabled.
