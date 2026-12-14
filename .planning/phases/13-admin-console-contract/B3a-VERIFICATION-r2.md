# B3a verification r2 — shared temporal eligibility policy

Date: 2026-11-12. **Marks the v1 draft REJECTED** (passed tests but skipped the
required behavioral TDD cycles) — archived immutable at `B3a-initial-draft-*.txt`
+ `B3a-TDD.log` (with erratum on the pipeline-vs-cargo exit code). This file
covers the r2 rebuild; r2 is implemented and awaiting lead acceptance — no
COMPLETE/accepted claim.

## Scope (unchanged)

`ontoforge_auth::session::check_session_time` — pure temporal eligibility ONLY:
not authentication, revocation lookup, RBAC, crypto, storage or login.

## TDD cycles (real exits, `B3a-TDD-r2.log`)

| Cycle | RED (behavioral) | GREEN |
|---|---|---|
| 1 baseline | `unimplemented!` panic, exit 101 | `Ok(())` stub, exit 0 |
| 2 revocation markers | Ok≠Revoked, exit 101 | revoke-first check, exit 0 |
| 3 ordering+structural | exit 101 | ordering+deadline guards — "created at identity cap" intentionally still red (cap deferred) |
| 4 caps/token-expiry/created | exit 101 (4 fails) | checked_add caps + identity deadline + IdentityExpired, exit 0 |
| 5 absolute/idle priority | exit 101 (2 fails) | absolute>idle>identity order, exit 0 |

Edge file `session_time_invariants.rs` added after implementation as honest
regression coverage (overflow both paths, revocation precedence, idle/identity
tie, epoch-0) — passes are coverage, not fabricated reds.

## Final gate

`cargo test -p ontoforge-auth --test oidc --test session_time --test
session_time_invariants --locked --offline` → **43 passed, 0 failed**
(session_time 8, session_time_invariants 4, oidc regression 31). `fmt --check`
clean; `clippy -D warnings` clean after splitting the 114-line table test into
two functions (recorded in log). Ordering table uses per-case `now` per lead
test-quality fix; all expected values are lead-supplied literals.

## Final gate 2026-11-12 (B3a-FINAL.log) — source lead-approved

After the clippy-induced test split, session_time.rs carries **9** `#[test]`
functions (earlier 43-count run was pre-split — preserved in `B3a-TDD-r2.log`,
now historical). Actual observed counts this run: **session_time 9,
session_time_invariants 4, oidc regression 31 — 44 total, 0 failed**; fmt clean;
clippy `-D warnings` clean; `git diff --check` clean. SHA256 hashes captured in
the log before/after — no source drift. Honesty note: cycle-3 "green" was exit
101 (the deferred created-at-cap case) — a continuing RED until cycle 4, not 5
independent greens; recorded as continuation, not rewritten.
