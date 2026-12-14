# 261204-u1i task plan — D-01 point 2 atomic login issuance

Master plan: `261204-u1i-PLAN.md`. Locked design: `CONTEXT.md`. This file is the execution
tracker — tasks, files, dependency order, acceptance. Surgical scope; no new requirements.

## Execution constraints (bind every task)

- Test-first with **runtime RED observed** (not compile failure) recorded before GREEN.
- Target only the production validated-token path (`create_from_validated_id_token`); `create()`
  stays byte-identical.
- No production edits until plan approved-ready. No commits, deps, network, staging, provisioner.
- Deterministic forced-order race harness on SQLite + cached embedded PG, reusing existing
  `decision_race` idioms. S-25 HTTP PG parity stays pending — do not close it.
- b3i02 flake protocol: no silent retry, no re-addressing listener tests.

## Dependency order

T1 → T3 RED → T2 → T3 GREEN → T5 HTTP RED → T4 → T5 HTTP GREEN → T6.
The existing validated-token seam is available for the race tests before T2.
The callback regression is written after storage is green but before T4 changes its
HTTP error mapping. These checkpoints prevent a post-implementation test from being
reported as an observed RED.

## Tasks

### T1 — RED: storage denial/active/booking contract tests (SQLite first)
- **File**: `crates/ontoforge-query/tests/verified_identity_bridge.rs`, using the
  target's existing test signing fixture. Runtime RED observed independently (see `progress.md`).
- Write IO-1 (disabled → deny, zero session row, zero bookkeeping mutation — `last_login_at`
  byte-identical to fixture), IO-2 (active first-login → one session row + one `of_user` row,
  `created_at`=`last_login_at`, `disabled_at` NULL), plus the base denial/active scenarios.
- **Run against current build → observe runtime RED** (session is wrongly created / `Ok` returned
  where denial expected). Record failing output verbatim in the evidence ledger.
- Acceptance: RED log captured; tests compile but fail at runtime for the right reason.

### T2 — GREEN: implement the atomic guarded issuance seam
- **Files**: `crates/ontoforge-storage/src/browser_sessions/mod.rs` (split `insert_session_in`,
  add `SessionStoreError::PrincipalDisabled`, guarded path in `create_from_validated_id_token`),
  `crates/ontoforge-storage/src/scope_store.rs` (reuse the login upsert statement;
  keep raw SQLSTATE and require exactly one affected row for issuance, without changing
  standalone `record_login` semantics). A trigger-suppressed upsert is a write failure,
  not evidence of successful bookkeeping.
- Order inside the transaction: fresh clock + timeline → acknowledged login upsert →
  `read_disabled_in` → if disabled rollback+deny (no session insert) → else `insert_session_in` →
  commit → unchanged commit-uncertainty + post-commit clock protocol.
- `create()` behavior byte-identical (regression floor: existing 85 SQLite + PG scenarios green).
- Acceptance: T1 tests flip green on SQLite; all pre-existing storage tests still green.

### T3 — RED→GREEN: deterministic forced-order race harness (SQLite + cached embedded PG)
- **Files**: internal test module under `crates/ontoforge-storage/src/browser_sessions/`,
  exercising the same private issuance path as the validated-token entry. Reuse the storage
  crate's existing embedded PostgreSQL feature and lock observation patterns. The earlier
  unregistered `issuance_race/` drafts are not runnable evidence.
- IO-3 (concurrent disable in flight — PG-primary forced order), IO-4 (licensed completion where
  drivable), IO-5 (torn-state oracle across all orderings). Record the SQLite-vs-PG mechanism
  asymmetry verbatim (mirroring CR-6/SQLite) — never manufacture a fake SQLite conflict.
- RED first (absence of atomicity fails), GREEN after T2. CountingClock counts pinned against
  observed reality, recorded, never assumed.
- Acceptance: forced-order scenarios pass both backends; torn-state never-forms asserted.

### T4 — RED→GREEN: server mapping (`IssuanceDenied` → `LoginDenied`)
- **Files**: `crates/ontoforge-server/src/console_login.rs` (add `IssuanceDenied`; `complete()`
  maps `PrincipalDisabled`→`IssuanceDenied`, others→`SessionIssuanceFailed` unchanged),
  `crates/ontoforge-server/src/console_login_handler.rs` (exhaustive-table arms),
  `crates/ontoforge-server/src/console_login/tests.rs` + `console_login_handler/tests.rs` (unit evidence).
- Acceptance: unit tests prove `PrincipalDisabled`→403 `LOGIN_DENIED`+zero `Set-Cookie`; all other
  errors stay in the 503 bucket; exhaustive matches compile; Send-future probes updated.

### T5 — RED→GREEN: callback HTTP regression on the existing synthetic fixture (LAST)
- **Files**: `crates/ontoforge/tests/console_login_activation.rs` and its existing Python driver
  only as needed to account for additional expected requests.
- Disabled principal completing the flow → 403 `LOGIN_DENIED`, zero `Set-Cookie`, zero new
  session rows. Active principal → 302 + exactly one session cookie. Rides existing fixture,
  no new provisioner, SQLite-loopback only. Observe wrong existing mapping after T2/T3 and before T4.
- Acceptance: regression rows pass on the real listener; b3i02 disposition recorded if blocked.

### T6 — Gates, review, close
- fmt/clippy clean; full offline gates; structural grep pins (PLAN §7); PG suite green.
- B3H-weight independent review against PLAN §8 checklist (targeting, atomicity, ordering
  mechanism, failure semantics, wire fidelity, RED authenticity, boundary held, honesty notes).
- Write `261204-u1i-SUMMARY.md` with evidence ledger, RED authenticity proof, deviations, and
  the honesty notes. Confirm no `record_login`/`LoginRecorder` wiring crept in.

## Acceptance (slice-level, mirrors owner-locked design)

- [ ] Disabled issuance leaves zero session rows and zero bookkeeping mutation on both
      storage backends. The SQLite listener returns 403 `LOGIN_DENIED` with zero `Set-Cookie`
      after a legitimate callback. PostgreSQL HTTP parity remains pending (S-25).
- [ ] Active first-login: atomic one-transaction `of_user` row + session row.
- [ ] Ordering vs concurrent committed disable proven by forced-order harness (SQLite + PG).
- [ ] Commit-uncertainty: never retried, never a cookie, never a rollback claim; post-commit
      clock protocol retained verbatim, not a disabled recheck.
- [ ] `create()` byte-identical; no format/taxonomy/cascade/bearer changes; no new requirements.
- [ ] Runtime RED observed and recorded per test class before GREEN.
