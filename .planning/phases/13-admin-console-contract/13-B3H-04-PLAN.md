# H4: Bounded Browser-Session Purge

Status: bounded FUNCTIONAL implementation/review remediation/native accepted.
Truth source13-B3H-04-VERIFICATION.md; no full strict-workflow/phase acceptance.
Next bootstrap keyring/Unix conditional gates, not automatic login enablement.
Continuation of frozen B3h SPEC220-232/DDL cleanup recipe/ADR0034, no new phase
or product decision. Strategic/phase discussion skipped. Subtask discussion
fires for destructive persistence/concurrency; lead resolves the implementation
against existing transaction/query conventions rather than running a wrapper
that forces a named model. Existing public seam already approved in frozen SPEC.

## Interface And Safety

BrowserSessionEvidenceStore::purge_expired(limit:usize)->Result<usize,SessionStoreError>.
Only owned test databases used, no shared/production endpoint. Not exposed by
HTTP/MCP/management Action, no scheduling/startup drain/key bootstrap changes.
No key generation/network/dependency/config/Cargo changes, no commit/push.
Local groups/RBAC/live authorization/login remain outside this slice.

Valid limit1..=256; invalid args InvalidConfiguration BEFORE clock/database work.
Reuse begin_session_write (PG RR / SQLite IMMEDIATE), lock timeout, classify_sqlx,
MAX_ATTEMPTS3 and rollback/commit semantics. Fresh nonnegative clock after begin/
timeout setup, once per attempt. Failure/negative clock Unavailable/no mutation.
Do not retry uncertain commit; error never promises no mutation occurred.

One private common expiry Condition ANY(marker nonnull, idle<=now,
identity<=now, absolute<=now), used identically in SELECT and DELETE.
Select at most limit handles ordered identity deadline ASC then digest ASC;
bounded CASE/type checking for digest32/gen8/rev8 in sql_exit only. No identity/
snapshot fields, no skip malformed selected handles: any bad field Unavailable
before DELETE, rollback batch, operator repair may be needed.
One tuple-IN DELETE with all exact selected digest/gen/rev and SAME expiry
predicate. No per-row delete, broad old-digest delete, casts or handwritten SQL
outside SQL gateway. Max771 DELETE binds; empty selection commits/returns0,
never empty IN. Count0..selected_count allowed (guard/trigger can suppress);
count>selected_count Unavailable/rollback. SQL conflicts retry entire batch
including fresh snapshot/time. Post-commit result only acknowledged count.

## Module Shape

Private browser_sessions/purge.rs; facade only public method. Fixed metadata
projection/fetch functions at sql_exit seam, builder values bound by existing
build/execute_session. No new database abstraction/public getter/test hooks.
Prefer native tuple IN, not256 OR-of-three arms (keeps prescribed statement bound).
Keep existing exact-handle revocation/touch guard stable. No cleanup of unrelated
code or merging cached-only PG support into external endpoint fallback.

## Vertical TDD Order

Use existing shared public-seam scenarios and Inspect adapter on SQLite/cached
embedded PG18.6.1; remove ONTOFORGE_PG_URL, cargo offline/locked. One behavior at
a time with actual RED then minimum GREEN before adding the next.
If public method absent, install ONLY a fail-closed Unavailable scaffold to obtain
a compiling behavior baseline; do not count compiler errors as business RED.

1. Invalid limit0 before clock/DB: InvalidConfiguration, failing/counting clock0.
   Then separately257; replace zero check with full inclusive bound. MAX usize
   follows the same bound, explicitly green-on-add coverage not invented RED.
2. Valid limit empty-store behavior (1 and256) returns0 with one clock read and
   coherent commit. Renamed-away session-table/working-clock control must fail
   Unavailable so a constant0 implementation cannot pass; failing/negative clock
   controls remain no mutation. Introduce SELECT/empty branch only as required.
3. Eligible rows removed and live rows preserved at exact deadlines. Test all
   four OR branches independently: canonical timeline implication masks
   identity/absolute, so use explicit owned-test CTAS fixture without CHECKs
   for those discriminators, keep handle bytes valid. No claims malformed
   snapshots can restore; purge is opaque/key-independent.
4. Independent literal ordering/cap fixtures: limit1 picks identity deadline
   then digest, not incidental insertion order; 256/257 rows bounded batches,
   retain any remaining/live rows. Fixed expected order before call.
5. Selected corrupt digest/gen/rev projection -> bounded Unavailable, no partial
   deletion. Include first-corrupt-handle stall, no silent skip/oversized read.
6. Owned SQL failure/suppressed DELETE/overcount/commit rejection, bounded whole
   operation retry semantics. No unknown-commit no-mutation guarantee.
7. PG stale-selected row changed before DELETE must survive guard/retry, using
   owned lock observer, not sleeps. Reuse established cleanup/timeout discipline.
   SQLite uses writer reservation; do not label Pending as proof of row lock.

Inputs/expected bytes fixed before operation, no post-output expected values or
re-sealing expected snapshots. Byte assertions static-message bool, no identity/
cookie/keys/digest/cipher/canary/URL values in stdout. Any fixture/environment
failure recorded separately; never adjust schema/expectations to make a RED.
After each slice, inspect changed source and its raw outputs before proceeding.

## Evidence And Gate

New owned .tmp-b3h-revoke/h4-purge/ artifacts; preserve before snapshots and old
H3/M2 evidence. Python direct subprocess returncode + exact discovery validation,
no shell cmd|tee/$? exit recording. Native new isolated h4-purge-native-home;
intent/start task-deliver, completion only after lead diff/raw readback.
Current verification primary becomes H4 only when evidence exists; archive prior
M2 accepted functional result, no retroactive full strict-process acceptance.
Final affected session suites once, storage all-target default/PG clippy, fmt/
diff/SQL-exit guard; targeted fixes only afterwards. No workspace/full PGbusiness
or unrelated docs/build reruns. Native simplifier availability gap/history/T3/
M2 exit-trace gaps remain honest; no fake UAT/phase/release completion.

## Review Remediation

Known DB conflict at COMMIT is not uncertain ACK. Follow static classify_sqlx
for commit errors in PURGE ONLY; all unknown/transport commit failures remain
Unavailable/no retry. First reproduce deferred COMMIT40001 via owned PG trigger
and sequence: always-conflict3attempts/Conflict, first-two-conflict then success3.
Public clock/read counts and row outcomes, expected literals before call.
Add exact SQL projection-shape adapter golden test and usizeMAX green-on-add.
Original source freeze/reviews remain immutable historical evidence; inspect
small remediation delta separately, targeted gates only, no broad rerun.
