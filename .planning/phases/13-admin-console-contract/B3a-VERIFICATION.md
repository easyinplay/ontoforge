# B3a verification — shared temporal eligibility policy

Date: 2026-11-12. Slice: `ontoforge_auth::session` per `13-B3A-TIME-POLICY.md`.
Temporal eligibility ONLY — not authentication, revocation lookup, RBAC, crypto,
storage, or login. Parent A5/B3 and S-21..S-26 scenarios remain pending.

## Tests (final gate)

- `cargo test -p ontoforge-auth --test oidc --test session_time --locked --offline`
  → session_time **11 passed**, oidc regression **31 passed**, 0 failed.
- `cargo fmt --all -- --check` → clean (after `cargo fmt -p ontoforge-auth` on the
  two new files only).
- `cargo clippy -p ontoforge-auth --test session_time --locked --offline -- -D warnings`
  → clean (one fix: `#[allow(clippy::too_many_arguments)]` on the 8-field literal
  test constructor).

## TDD cycles (raw log `B3a-TDD.log`)

1. RED (allowed tracer): `E0432 unresolved import ontoforge_auth::session` →
   implemented `session.rs` + `pub mod session` → GREEN (2 tests: baseline,
   revocation marker precedence).
2. Remaining lead-specified edge coverage added and passed (11 total): each
   controlling deadline before/at/after, reverify-does-not-renew + invalid
   creation-after-cap, ordering/boundary table, revocation precedence,
   both independent overflow paths, epoch-0 non-magic. Behavioral cases were
   honest regressions — the full algorithm landed in cycle 1 per spec, so no
   fabricated second RED.

## Coverage vs spec invariants

Revocation-first (future/negative markers), nonnegativity, ordering chain,
structural deadlines, independent checked 900s caps (overflow → InvalidTimeline),
identity deadline min, created<deadline, absolute>idle>identity evaluation order,
equality rejects, no grace/wrapping/renewal — all exercised by literals.
