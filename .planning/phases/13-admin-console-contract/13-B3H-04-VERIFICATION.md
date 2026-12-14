# H4 Bounded Purge Verification

Status: functional source/test criteria and native delivery accepted.
No active workers/CLI reviews. Native task-deliver complete, evidence verified.
Not full workflow/phase/UAT/release acceptance.

## Scope

`BrowserSessionEvidenceStore::purge_expired(limit)` is implemented for SQLite and
PostgreSQL. Valid limits 1..=256 are checked before transaction/clock work.
Each complete attempt uses a new transaction and nonnegative clock, projects only
bounded digest/generation/revision, and orders identity deadline then stored digest.
One bound tuple-IN DELETE rechecks exact handles and the shared four-branch
expiry/revocation condition. Empty selection returns0 without empty IN. Corrupt
selected handles refuse the batch, not skip. Conflict retries restart the batch;
unknown commit maps to Unavailable without retry. Count is acknowledged-only.

No identity/envelope payloads or keys are needed for cleanup. No new dependencies,
configuration, migration application to shared/production databases, runtime
scheduler/startup drain, cookie/login, authorization or management Action.
No WAL/old-page/backup erasure guarantee. No commit/push.

## Evidence

Actual child return codes, argv and exact discovery are recorded by
`.tmp-b3h-revoke/h4-purge/run.py`; raw txt/json are immutable per job.
Chronology and preserved mistakes:13-B3H-04-EXECUTION-LOG.md.

- T1/T2: zero and257 invalid, separate genuine101-to0 on each backend.
- T3/T4: empty coherent batch, then eligible deletion, separate dual101-to0.
- Ordering defect: nullable CASE alias shadowed stored digest; opposite SQLite/PG
  failures reproduced101, one qualified source-column fix, both GREEN0.
- Existing-invariant coverage: independent branch/live fixtures, limit1 ordering,
  256/257 row batch, exact-1/exact+1/1MiB corrupt handles and SQLite exact-size TEXT.
- Owned failure fixtures: suppressed DELETE0; overcount refused/rolled back;
  actual deferred commit rejection Unavailable, no second clock/attempt.
- Synthetic PG40001: three complete attempts/three clocks; exhaustion Conflict
  or success on third, confirmed by nontransactional fixture sequence.
- Live owned PG: observed blocked DELETE after selection; newer revision/idle
  survives, fresh snapshot/clock retry returns0. Does not isolate each guard term.

Final combined session results:74SQLite/38PG, actual process0. Default all-target
storage clippy0; embedded clippy first101 (four test-only style issues retained),
minimal fixes followed ONLY by two changed PG tests (each1passed/0) and embedded
clippy retry0. `cargo fmt --all --check`0, `git diff --check`0, SQL exit guard1/0.
No unnecessary broad rerun after style-only fixes.

Initial bounds test wrongly assumed Inspect SELECT result order. Root read the
unordered inspection SQL and fixed only test membership comparison, not expected
survivor set or product code; original failure retained. Existing-invariant tests
were GREEN-on-add coverage, not manufactured REDs or strict per-case TDD claims.

Root personally read all1033lines of H4.delta.diff, reviewed all13 source hashes
against current bytes, and read actual runtime/error receipts. Frozen delta/source
manifest remain under the artifact directory. No new blocking source issue found.

## Review And Remaining Gates

Fresh review input is the exact task-start delta plus normative/context excerpts,
not git HEAD/prior H3 reports. Two independent tool-less Claude Code processes,
actual CLI2.1.325, no model argument, no MCP, dontAsk, no session persistence.
Known stdin packets scanned exactly, no HIGH/MEDIUM findings; global content-free
egress receipts precede launches. SDK endpoint/body remain explicitly unobservable,
not falsely attested. Raw CLI streams stay memory-only; reports sanitized.
Both processes returned0, tools/MCP/denials0; labels MiniMax-M3.1-Flash/[1m],
not independently verified backend identity. Separate reports and lead dispositions
are in13-B3H-04-REVIEW.md. They cover the original frozen delta, not remediation.

## Remediation And Lead Readback

Worker48eedd1d finished within scope; root personally read its139line delta and
ALL targeted raw outputs/receipts, checked current hashes. Three existing files
plus one new test only; original ten other H4 files unchanged. Existing review
packets and original13source freeze are historical, not overwritten/represented
as current. Separate remediation.sources.json captures final corrected bytes.

Public COMMIT40001 deferred trigger first produced actual101/1failed:
Err(Unavailable) vs Err(Conflict). Minimum one-line purge commit static-classifier
fix, same test GREEN0/1passed. It verifies two fresh stores: all three commits
abort then Conflict/unchanged row, or first two abort then success1/row absent;
both three clock reads and nontransactional sequence3. Not ACK-loss evidence.
Uncertain/transport commit errors still map Unavailable/no retry; other session
operations unchanged. Reviewer PK finding was false; expectedlast was never
inserted. Existing bounded projections already correct, no oversized-read bug.

After GREEN, added MAXusize to fresh-store invalid-limit checks and independent
literal SQL-shape golden guard for BOTH dialects. Explicit GREEN-on-add, not RED.
Shape test is query protection, not auth, DB memory, driver allocation or OOM proof.
Direct0 targeted jobs each1passed: commit-green, overflow-sqlite, overflow-pg,
adapter, existing faults-pg(P0001/no retry), stale-pg, SQLguard. Both all-target
clippy variants, fmt-owned/check and diff-check0. Artifact raw txt/json and exact
discovery in h4-purge/remediation. Broad74/38 NOT rerun, no new39PG claim.

Tail manual simplicity review: reuse classifier, no new production abstraction,
only the bounded tests; no unnecessary refactor. verify-simplify invoked; active
plugin search empty and direct code-simplifier invocation NOT FOUND. No native
simplifier pass or substitute execution claimed. No external post-fix recheck.

Current primary evidence points here; prior M2 primary preserved by rename.
Root read native-complete.txt: direct PROCESS_EXIT0/evidence verified. Checkpoint
and current-workflow ledger both complete at2026-11-16T07:41:05Z. No force/
override. This closes ONLY the bounded functional unit; native generic state is
not Git/PR/release/full-workflow evidence. Historical/T3/M2 exit-trace
gaps and unavailable native code-simplifier are not repaired by this slice.
GSD1.20.1 init verify-work/progress says14plans/0summaries, phase incomplete,
verification missing, UAT not passed. These are metadata queries, not completed
full verify-work/conversational UAT or a passing Phase13 report.
