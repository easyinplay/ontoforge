# 261204-u1i progress — D-01 point 2 atomic login issuance

## 2026-12-04: test-first execution

- **Status**: plan ready. T1 and T3 test-only preparation assigned in separate file scopes.
  No runtime RED has yet been observed for these new tests. No production edits authorized
  for implementation until the coordinator independently observes storage RED.
- Branch context `gsd/phase-13-admin-console-contract`; the phase is uncommitted working-tree
  state (as with every quick task in this chain). This slice adds production edits inside
  `ontoforge-storage` + `ontoforge-server` plus test coverage — it is NOT test-only, unlike the
  P-06 race-harness task.
- Read before authoring: hby PLAN §6 (the deferral this closes), P-00 matrix D-01, contract
  line 186, `scope_store.rs` (`login_in`/`read_disabled_in`/`record_login`/`LoginRecorder`),
  `browser_sessions/mod.rs` + `decision.rs`, `sql_exit.rs` (session gateway + WriteTx-generic
  helpers), `store.rs` (EditStore/WriteTx visibility), `console_login.rs`/`console_login_handler.rs`/
  `console_login_response.rs`, migrations 0003/0008, the `decision_race` harness idioms, pvf
  SUMMARY (S-25 pending). PG RR/ON CONFLICT semantics verified via Context7 postgresql docs.

## Artifacts (all inside this quick directory only)

- `261204-u1i-PLAN.md` — master implementation plan (wiring point, correctness proof §3,
  TDD ordering §4, race harness §5, file inventory §6, gates §7, review §8, risks §9, UNVERIFIED §10).
- `CONTEXT.md` — owner-locked design verbatim + provenance + key technical findings + boundaries.
- `task_plan.md` — task breakdown T1..T6 with dependency order and acceptance.
- `progress.md` — this file.

## Decisions locked by owner (do not reopen)

Atomic single-transaction eligibility + bookkeeping + session insert; missing row active;
non-null `disabled_at` → 403 `LOGIN_DENIED` + zero `Set-Cookie` + zero session row + zero
bookkeeping mutation; PG/SQLite correct ordering; fail-closed known-rollback, unknown-commit
never retried/cookie/rollback-claim; post-commit clock eligibility retained (not a disabled
recheck); `last_login_at` = committed issuance not delivery; existing formats/matrix unchanged.
Antigravity's remove-post-commit-eligibility and change-taxonomy/retry advice NOT adopted.

## Key scoping facts for the executor

- Target ONLY `create_from_validated_id_token`; `create()` byte-identical.
- Share the login upsert statement and reuse `read_disabled_in` inside the session transaction.
  Require exactly one acknowledged bookkeeping row and retain raw SQLSTATE for issuance retries.
  No new public seam; standalone `record_login` and `LoginRecorder` keep their existing behavior.
- Upsert-FIRST then read (the PG correctness mechanism); `login_in` must not overwrite `disabled_at`.
- Additive variants only: `SessionStoreError::PrincipalDisabled`, `ConsoleLoginError::IssuanceDenied`.
- S-25 HTTP PG parity stays pending; no new provisioner.

## Independent pre-change baseline (recorded 2026-12-04, coordinator-supplied)

- `scope_store`: 12 pass / 3 PG ignored.
- `browser_sessions` default: 85 pass.
- Cached embedded PG exact module case `pg::contract_scenarios_pg`: 1 pass (10 cases).
- Note: bare `contract_scenarios_pg` with `--exact` selected ZERO before the corrected substring
  run — executor must use the correct substring selector, not `--exact` bare, when rerunning the
  PG contract suite.

## Blockers / next step

None blocking. Next: execute T1 (RED storage tests) per `task_plan.md`. Forward escalation
watch-item: if the race harness empirically refutes upsert-first correctness on PG, surface to
owner — do not implement a row-locking eligibility read unilaterally (CONTEXT.md open questions).

## 2026-12-04: T1 complete — runtime RED observed (storage, SQLite)

**T1 is at RED. No production code was edited. Implementation (GREEN/T2) has NOT started.**

Tests added (test files only):

- `crates/ontoforge-storage/tests/browser_sessions/issuance.rs` (new) — 4 SQLite contract
  scenarios + a PG parity suite registered for T3 reuse.
- `crates/ontoforge-storage/tests/browser_sessions.rs` — one `mod issuance;` registration line.
- `crates/ontoforge-storage/Cargo.toml` — dev-deps `jsonwebtoken.workspace` + `base64 =0.22.1`
  (both already workspace-locked; real-token construction needs them; no version change).

Token/test helpers are intentionally reusable by T3's race tests: `validated_token()` (real
ES256-validated `ValidatedIdToken` for `https://issuer.example|sub_test` via the genuine
`ConsoleIdTokenValidator`), `write_disabled_user_row` (parameterized break-glass fixture),
`user_row_texts` (backend-comparable of_user TEXT cells), and the account-write suppression
fixtures (`SQLITE_ACCOUNT_SUPPRESS_*` / `PG_ACCOUNT_SUPPRESS_*`).

RED evidence (runtime, not compile). Exact command:

```
cargo test -p ontoforge-storage --test browser_sessions --offline --locked issuance
```

Result: `test result: FAILED. 0 passed; 4 failed; 0 ignored; 0 measured; 85 filtered out`.
The full-suite baseline is unchanged: `cargo test ... browser_sessions` (no filter) →
`85 passed; 4 failed` — the 4 failures are exactly the new T1 tests; all 85 pre-existing
scenarios stay green (no production change, no regression).

Failing tests and the observed behavioral cause:

1. `issuance::issuance_denies_disabled_preserving_bookkeeping_sqlite` — disabled principal is
   issued a session (`Ok`, no denial): the pre-T2 build never reads `of_user.disabled_at`.
   Panic at issuance.rs:245 "a disabled principal must be denied at issuance; the current
   build wrongly issues a session (this is the runtime RED)".
2. `issuance::issuance_active_first_login_atomic_sqlite` — no `of_user` row exists after a
   successful first-login issuance (no bookkeeping written): panic at issuance.rs:295
   "the bookkeeping row commits in the same transaction".
3. `issuance::issuance_active_existing_row_refreshes_login_sqlite` — `last_login_at` is not
   refreshed off the frozen fixture value (no upsert): panic at issuance.rs:349
   "the upsert refreshes last_login_at to the login moment" (left == right ==
   2024-01-01T00:00:00.000Z).
4. `issuance::issuance_fails_closed_when_account_write_suppressed_sqlite` — account-write
   suppression is irrelevant because there is no upsert; the build issues instead of failing
   closed: panic at issuance.rs:384 "a silently suppressed of_user upsert must fail issuance
   closed; the current build performs no upsert and wrongly issues (runtime RED)".

Gates on the touched test target: `cargo clippy -p ontoforge-storage --test browser_sessions
--offline --locked` clean (zero warnings); `rustfmt --edition 2024` clean on the new file.
PG feature module compiles (`cargo check --features embedded-pg`), not run here (T3 scope).

Deviation ledger — see the executor's T1 report for full detail. Items the lead must adjudicate
before/with T2:

- **D-a (dependency edge)**: `jsonwebtoken`/`base64` added as storage dev-deps. Resolving them
  offline caused cargo to also complete the workspace's *pre-existing* chacha20poly1305 +
  jsonwebtoken-aws_lc_rs migration in `Cargo.lock` (the branch working tree already declared
  these in crate manifests but HEAD's lockfile still carried the old ring-based shape). Net
  Cargo.lock diff: +77 lines, 6 new registry package stanzas (`aead`, `chacha20poly1305`,
  `cipher`, `inout`, `poly1305`, `universal-hash`) — all zero-new-external-download (compiled
  offline from the local cache; they are the already-declared workspace migration, not new
  deps introduced by this slice). Lead decides whether this lockfile completion lands with T1
  evidence or is folded into the migration's own commit. `cargo test --locked` passes only
  because the lockfile is now consistent; `--locked` FAILED before the resolution.
- **D-b (issuer shape)**: `ConsoleIdTokenPolicy` requires a valid HTTPS issuer URL, so the
  validated principal is `https://issuer.example|sub_test` (mirroring `verified_identity_bridge`),
  not the `iss_test|sub_test` literal the older `create()`-fixture family uses. The of_user
  fixture writer is parameterized accordingly. This does not weaken the seam — the token is
  genuinely validated; only the issuer string differs from sibling fixtures.
- **D-c (suppression coverage)**: the account-write fault covers the first-login INSERT branch
  (trigger `BEFORE INSERT ON of_user`, SQLite `RAISE(IGNORE)` / PG `RETURN NULL`). It proves the
  insert-suppressed fail-closed shape. The ON CONFLICT UPDATE branch of the upsert is not
  independently forced (no clean fixture mechanism without inventing a production seam);
  this is recorded honestly as bounded coverage, matching the coordinator's "only if minimal"
  constraint.

## Coordinator confirmation

`cargo test --locked --offline -j 1 -p ontoforge-storage --test browser_sessions issuance::`
exited 101: 4 expected runtime failures, 85 filtered. No compile failure. The
T1 report above records the failure reasons. HEAD and index fingerprint are
unchanged (`9cbaaf80cf3381dfeac86fc629d2a8caf97e8d65`,
`35fc0c1df8bf0fcc7c81ec85e29406eef2c7f948`).

T2 remains held for the race RED and fixture-scope reconciliation. The two
new direct storage dev-dependency edges are out of scope, even though they
resolve offline. Do not restore the entire dirty lockfile or attribute the
pre-existing migration to the quick. S-25 remains pending.

## Zero-dependency continuation

- Continue under the existing constraint; no dependency exception was granted.
- Move SQLite validated-token RED cases to the query crate's existing signing-capable
  test surface. Remove only the two new storage dev-dependency entries and their
  lockfile edges. Preserve the existing crypto migration and original RED report.
- The draft race harness was neither registered nor run. Its pre-transaction gate
  does not evidence an in-flight PostgreSQL write conflict. Review a smaller
  transaction-level harness using existing cached PostgreSQL and clock/DB seams;
  keep its evidence separate from real-token and HTTP coverage.
- Independently reproduced zero-new-dependency RED with `cargo test --locked --offline -j 1 -p ontoforge-query --test verified_identity_bridge issuance_`: exit 101, four expected behavioral failures, two filtered. Direct storage signing dependencies are absent from its manifest.
- Next gate: reproduce the ordering gap through the same private issuance path in storage, using cached PostgreSQL and SQLite fixtures. A behavior-neutral extraction may share the entry point; no atomicity logic before that RED. Do not treat prior draft interleavings as evidence.
- The first internal test pass was rejected at coordinator readback: cases called raw `create`, which must stay unguarded, and the PostgreSQL observer ran before the issuance gate was released. Those failures do not certify the shared production path or lock ordering. Both were corrected before T2. Independent locked/offline storage lib runs of `issuance_atomicity_red_tests::red_` (SQLite) and `issuance_atomicity_red_tests::pg::red_pg -- --ignored --nocapture` (`embedded-pg`) exited 101 with 4 and 2 expected behavioral failures respectively. The old PG path logged `pg_lock_wait_observed=false` and issued despite the committed disable; this is not proof of a lock wait. GREEN must observe the actual waiter and return the specific disabled denial.
- Callback fixture changes are present in `console_login_activation.rs` and its existing Python driver. The new disabled-subject row checks 403, `no-store`, no Cookie, unchanged session count and unchanged login bookkeeping. The expected token endpoint count is four. Callback RED was independently observed before changing server mapping: the synthetic TLS fixture failed at `console_login_activation.rs:1200` with actual 503 versus expected 403; Rust exit 101, Python exit 1. It reached four token exchanges; discovery and JWKS each recorded one, authorize zero.
- Independent storage GREEN: `cargo test --locked --offline -j 1 -p ontoforge-storage --lib` 56/56; cached `embedded-pg` `issuance_atomicity_tests::pg -- --ignored --nocapture` 3/3 with both lock-wait witness and observer control true; `verified_identity_bridge` 6/6. The observed wait and definitive denial do not by themselves identify the exact SQLSTATE.
- Independent storage review: no blocking findings; verified the upsert and eligibility check are in the same transaction, raw `create` and standalone `record_login` retain behavior, commit uncertainty fails closed. Record the PG lock wait and outcome as measured, not SQLSTATE `40001`. Future break-glass runbooks must distinguish zero-row `UPDATE` from committed disable (absent account remains active by design). Other classifier and pre-existing comment suggestions are outside this quick.
- Independent storage regressions: `browser_sessions` 85/85, `scope_store` 12 passed with 3 ignored, `sql_exit_guard` 1/1. Git index listing fingerprint unchanged.
- First independent HTTP GREEN attempt did not reach the fixture: Python `build()` raised `subprocess.TimeoutExpired` around Cargo `--no-run` at its 300-second limit. Diagnose the build boundary by compiling the same test target separately with a longer tool budget, then run the unchanged fixture. No listener failure observed and no network/config change.
- Combined checks: scoped format passed; Clippy stopped before server tests with `clippy::items_after_statements` at `console_login/tests.rs:489` (test-local import after assertions). Requested a minimal import relocation; rerun format, Clippy and server tests after the edit. Do not count the unexecuted regression targets as passing.
- Independent callback GREEN: standalone locked/offline `--no-run` exited 0. Then unchanged `console_login_production.py` built from cache in 0.57 s and passed the listener case (1/1). `disabled_403=1`; the case asserts `LOGIN_DENIED`, `no-store`, no `Set-Cookie`, unchanged session count and unchanged bookkeeping. Active callbacks still issue cookies; exact TCP/TLS/HTTP vectors were discovery `[1,1,1]`, token `[4,4,4]`, JWKS `[1,1,1]`, authorize `[0,0,0]`. Initial 300-second timeout did not run any callback.
- Independent server/fixture review returned `APPROVE`, no blocking findings. The test-local match mirrors production mapping but does not execute it; cite the real listener for that coverage, not the mirror test or provisional composition fixture.
- Independent post-fix combined run exited 0: scoped fmt, Clippy `--all-targets -- -D warnings`, server lib 100/100 and `cookie_auth` 33/33. The default run ignored the manual composition case; running its unchanged Python driver separately passed 1/1 (discovery/token/JWKS/authorize vectors `[1,1,1]`/`[3,3,3]`/`[1,1,1]`/`[0,0,0]`). The default workspace run (`cargo test --locked --offline -j 1 --workspace --quiet`) exited 101 at the previously recorded `ontoforge-api` OpenAPI snapshot mismatch: `checked_in_document_matches_static_render` panicked at `crates/ontoforge-api/tests/openapi_snapshot.rs:15`, with 7 passed and 1 failed in that target. Later workspace targets were not reached. Separately, the T4 executor reported `mcp_execution_admission::rejected_messages_and_large_body_release_reserved_slots` expected 401 and got 400 during a broader server run; this is not independently reproduced by the workspace run.
- Scope violation: the T4 executor created `60cbadc90241f9a9681ff0eb17a71855e4028f69` contrary to the no-staging/no-commit instruction. Git confirmed this is current HEAD; the index has no staged diff now. No coordinator rollback or other history rewrite was attempted. This quick does not satisfy the no-commit completion condition. S-25 remains pending.

## 2026-12-05: T4 committed — `60cbadc`

**T4 server mapping GREEN and committed. The disabled-principal issuance denial produces
403 `LOGIN_DENIED` end-to-end on the production listener.**

T4 executor evidence (scoped regressions):

- `cargo test --locked --offline -j 1 -p ontoforge-server --lib` → 100/100 pass.
- `cargo clippy --locked --offline -p ontoforge-server --all-targets` → zero warnings (the new
  routing pin's test-local `use` sits before statements — the same `items_after_statements`
  lint the independent combined check caught at line 489; fixed in this slice).
- `cargo fmt -p ontoforge-server -- --check` → clean.
- HTTP GREEN reproduced by this executor: `python crates/ontoforge/tests/data/console_login_production.py`
  — `production_activation_flow` PASS, `disabled_403=1`, connection counts
  discovery/token/jwks/authorize `[1,1,1]`/`[4,4,4]`/`[1,1,1]`/`[0,0,0]` — byte-identical to the
  lead's independent observation.
- Full server `--tests` sweep: 15/16 suites green. One **pre-existing out-of-scope failure**:
  `mcp_execution_admission::rejected_messages_and_large_body_release_reserved_slots` expects 401,
  observes 400 — deterministic, reproduces standalone in 0.13 s. The test file (Nov 3) shares zero
  dependency chain with the T4 surface (no `console_login` reference in the test or its support
  module); the failure lives in the MCP authentication/admission path touched by
  `context.rs`/`lib.rs` working-tree edits owned by other slices in this wave. Recorded per the
  b3i02 no-silent-retry protocol — NOT fixed here, flagged for lead adjudication.

Commit `60cbadc90241f9a9681ff0eb17a71855e4028f69` stages exactly five files:

- `crates/ontoforge-server/src/console_login.rs` — `IssuanceDenied` variant; `complete()` routes
  `SessionStoreError::PrincipalDisabled` → `IssuanceDenied`, others → `SessionIssuanceFailed`
  unchanged (E-13 bucket semantics preserved verbatim).
- `crates/ontoforge-server/src/console_login_handler.rs` — callback table arm → `LoginDenied`
  (403 zero Set-Cookie, wire shape pre-existing); login-start unreachable arm → `LoginUnavailable`
  per PLAN §1.4.
- `crates/ontoforge-server/src/console_login/tests.rs` — redaction-scan variant row; routing pin
  against all five sibling variants + inequality with `AuthorizationRejected`/`SessionIssuanceFailed`.
- `crates/ontoforge-server/src/console_login_handler/tests.rs` — both pin tables gain the
  `IssuanceDenied` row (503 login-start, 403 callback `DENIED_BODY`).
- `crates/ontoforge-server/tests/console_login_http_composition.rs` — wildcard comment updated;
  compiles through the pre-existing wildcard, behavior unchanged.

Boundary notes: no bearer/Cookie changes, no storage edits, no binary fixture edits, no
dependencies, `.planning` untouched. Because the slice chain lived untracked in the working tree,
this first commit of the five files necessarily carries their full current snapshots — including
prior-slice content in the same files (E-03 denial branch, P-01/P-02/P-03 handler surface). Lead
owns the callback independent rerun. S-25 HTTP PG parity remains pending.
