# H3 Review Follow-Up: Restore Clock Ordering / M1 Test Scope

Status: lead-authoritative, selected after default-model independent review.
Existing phase/contract; no new architecture/interface. Skip strategic/phase/
brainstorming: known ordering bug, one minimal fix. TDD mandatory at already
agreed PUBLIC restore_and_touch and existing Inspect persistence/clock seams.
No production getter/test hook/new SQL/config/dependency. No commit/push.

## M2 Root Cause And Final Design

SPEC167+: bounded row, reject revocation, trusted context, fresh clock, typed
restore. locked_inner currently samples now1 before Some(row)/revoked/parse.
Failing clock masks definitive InvalidSession as Unavailable. Move ONLY existing
clock block progressively through THREE vertical cycles, ending after ParsedRow/
SnapshotContext/SessionRestoreState construction, immediately before typed restore.
Keep locks/tx, now2/now3, crypto/touch guards, commit uncertainty/mapping unchanged.

## Tests / Three Separate RED-GREEN Cycles

tests/browser_sessions/restore.rs add #[path="restore_initial_clock.rs"]
mod initial_clock; new sibling file <200lines/imports top/no secret dumps.
Private FailWithCount(AtomicUsize): unix_seconds increments SeqCst then returns
Err(SessionClockError). Shared scenario(edit,inspect,Option<FixtureRow>,
expected_error,expected_reads); optional independent fixture set BEFORE call,
insert optional row, restore COOKIE_LITERAL, assert closed error/count.
Afterwards absent remains empty; otherwise ALL11 StoredSession fields equal
input FixtureRow. Byte assertions bool/static-message, never Debug secret data.
No regeneration of sealed_fixture for expected data (random snapshot).

R1: add ONLY absent + valid failure-control wrappers, four functions:
restore_initial_clock_absent_sqlite / ignored *_absent_pg: no row,
InvalidSession/reads0. restore_initial_clock_valid_sqlite / ignored *_valid_pg:
original sealed_fixture, Unavailable/reads1, unchanged.
Absent RED both backends against old SUT (got Unavailable); valid control GREEN
both baseline. Move now1 AFTER Some(row) ONLY, absent GREEN both.

R2: ONLY now add *_revoked_sqlite / ignored *_revoked_pg:
sealed_fixture with marker Some(1001), InvalidSession/reads0/unchanged.
RED both against R1 SUT, move clock AFTER row.revoked return, GREEN both.
Existing actor source inspected: pre-release reads0; only Repeat has postreads0.
There is NO expected1 for RevokeFirst; do NOT change actor expectations/plans.

R3: ONLY now add *_malformed_sqlite / ignored *_malformed_pg:
original fixture principal_id[0]=0xff, SAME byte length, counters/cipher unchanged.
DBs store binary principal; ParsedRow UTF8 conversion rejects. InvalidSession/
reads0/unchanged. RED both after R2; move clock to FINAL specified context/state
location; GREEN both. Fixture insert error is NOT SUT RED: STOP/report, no
schema bypass. Eight new functions total, four per backend.

Use existing cached pg::start_pg/pg_store per wrapper. Pin18.6.1, no download/
ONTOFORGE_PG_URL fallback; unset env in test jobs. All cargo offline/locked.
Each command raw unique cycle/backend/RED/GREEN/control filename + EXIT.
Do not overwrite evidence or call compile/environment/fixture errors behavior RED.

## M1 Pure Test-Scope Refactor

After cycles, baseline targeted revoke::terminal:: both backends (SQLite2 and
ignored-PG2). In terminal.rs remove restore-denial block ONLY from shared
sc_revoke_counter_row, put AFTER helper call in sc_revoke_terminal_max.
Helper doc only promises byte-exact marker/revision persistence. MAX gen7 keeps
discriminating denial; four arbitrary-gen matrix cases remain opaque byte tests.
Header says no restore PREcondition, not no postassert; no literal contradiction
claim. Same targeted GREEN both. TDD skip: no new SUT behavior, before/after
test-scope-refactor evidence, not manufactured RED.

## Final Verification

One affected full session pass default (expected66 tests) and pinned ignored-PG
(expected28), check actual discovery/result not assumed. Then storage default/
embedded-feature all-target clippy -Dwarnings, cargo fmt --all --check, diffcheck.
No unchanged lib/docs/SQL/RR/workspace/fullPGbusiness reruns. No HTTP/MCP/authz/
purge/bootstrap/CI wiring. CI documentation gap remains separate.
Lead full diff/raw review before native completion. Preserve unrelated work.
