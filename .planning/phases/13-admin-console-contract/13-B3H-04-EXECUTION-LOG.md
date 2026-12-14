# H4 Historical Execution Log

Historical snapshots only, not current implementation/status. Current verdict
and pointers: 13-B3H-04-VERIFICATION.md. Raw artifacts remain unchanged.

Native h4-purge-native-home task-deliver intent/start actual child0, ACTIVE.
Root-written .tmp-b3h-revoke/h4-purge/run.py uses direct subprocess.returncode,
exact1 test discovery and RED mismatch classification, no pipes/tee/$?.
Before snapshots mod.rs/sql_exit.rs/testroot and ABSENT list preserved.

T1 limit0: root read raw SQLite/PG RED, both child101/harness1failed,
Unavailable vs expected InvalidConfiguration (not compile/fixture error).
Minimal change only if limit==0 InvalidConfiguration before any I/O/clock.
Root read both GREEN raw: each1passed/process0, clock0, missing table fixture.
Logs t1-{red,green}-{sqlite,pg}.{txt,json}, no original overwrite.

Current public method still deliberately fails closed Unavailable for VALID
limits. It is ONLY a TDD scaffold, not a functioning purge/release claim.
No rows deleted, no selector/DELETE/SQL-exit changes yet.
T2 upper257 added next alone: root read actual101 each/error mismatch, replaced
zero check with inclusive1..256, GREEN each1passed/0. No valid body added before
T2 green. T3 now adds empty-store public behavior plus clock/table controls
(valid1/256, fail/negative clock, missing table); SUT still valid-limit stub
until behavioral RED observed. Native remains ACTIVE.

T3 root read dual RED101 (ErrUnavailable vs Ok0), introduced fresh bounded
SELECT/transaction/clock protocol only; nonempty still Unavailable. Root read
both GREEN1passed/child0 including1/256, error/negative-clock and missing-table
controls. No DELETE implementation yet. Common expiry rule is not a deletion
success until T4 public eligibility test first fails; T4 now written alone.

T4 root read actual dual101/ErrUnavailable vs Ok4. Added one tuple-IN guarded
DELETE with the SAME expiry builder after parsing ALL bounded handles; no per-row
mutation/skip, affected>selected rollback, uncertain commit no retry. Root read
both GREEN1passed/0, all four independent branches/live preservation/no-key case.
New bounds/corruption checks cover existing selected protocol and are explicitly
green-on-add validation, NOT invented new REDs. Added only Eq/PartialEq (no Debug)
to private StoredSession for byte-safe before/after11field equality.

Coverage bounds initialSQLite failure was test's assumed unordered Inspect
output position, not SUT deletion error; root read SELECT(no ORDER BY), changed
test to independent named membership checks, retained original failure. Retry
SQLite and firstPG passed. Corruption12SQLite/9PG fixture cases passed on first
run, each wrapper1passed/child0; no manufactured RED.
Potential nullable output-alias ORDER BY bug now has a new dedicated low/high
digest regression with same deadline; SUT unchanged pending true dual RED.

Alias-order fix: true low/high regression dual101 with opposite mismatches,
qualified original table digest only, dual GREEN0/root raw read. Source/test
snapshots order.before.rs/order.test.rs; no fixture manipulation to pass SUT.
Fault coverage first-run0 SQLite/PG: suppressedDELETE acknowledged0/no retry,
duplicate tuple overcount Unavailable/rollback, actual deferred commit reject
Unavailable/no retry; exact1 clock. Synthetic PG40001 max3 attempts/fresh clocks
and third-success cases both passed, sequence3 proves attempted statements.
Real owned stale-selection PG test now added separately; no new production hook.

Real stale-selection test passed; actual lock wait+new rev10/idle1300 survive
after fresh attempt/clock2 returning0. Counter/idle expected row fixed BEFORE
call. Later manual review/lint-only rewrites did not change production behavior.

Final broad session gate actual direct0:74SQLite/38PG (PG228s). Default all-target
storage clippy0. Initial embeddedclippy101 four test-only style lints (retained).
Minimal lint fixes: session_policy naming, is_ok_and, equivalent if-let actor
cleanup, expected_rows usizefrom bool set before call. Reran ONLY stale PG and
retry PG changed tests, each1passed/direct0; no broad rerun. Embedded clippy retry0,
cargo fmtallcheck0/gitdiffcheck0/SQLexitguard actual1passed0. Format only storage
crate; no dependencies/config/CI changes. All logs immutable named run.py jobs.

PENDING: lead full H4.delta.diff review, any independent review explicitly
labelled new H4 (old H3 lanes do not cover this code), native functional complete
only after review, docs/primary evidence/state reconciliation. Native ACTIVE.
No full strict-workflow/phase/UAT/release claim, old gaps remain.
