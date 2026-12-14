# B3h native engineering review disposition

Status: full advisory output read and adjudicated by lead; source Spec frozen.
Not product acceptance. Exact-plan challenge independently returned no blocker.

## Execution Evidence

- SDK plan-architecture attempt failed BEFORE model startup: missing optional
  win32-x64 SDK CLI. No global reinstall/config change was made.
- Existing native claude.exe + real Ralph plugin used instead, isolated scope
  `.tmp-b3h-eng-review/`. First $0.50-capped run exhausted budget before review.
- Resumed SAME native session f98cb068-2424-46e0-9860-afd04b34f039 with a $3
  invocation cap, not a fresh copy/restart. Slash plan-eng-review injection ran
  the real preamble, SESSION_KIND spawned. All four sections/diagram/report exist,
  exit 0 and COMPLETE. Actual canonical model MiniMax-M3.1-Flash[1m], NOT Opus.
- API-reported result total_cost_usd was 3.480; do not infer billing or whether
  that field is per-invocation versus accumulated resumed-session usage.
- Raw inputs/logs/complete copy-report and mechanical runners retained at
  `.tmp-b3h-eng-review/{RUN.log,NATIVE-RUN.log,NATIVE-RESUME-RUN.log,
  native-resume-stdout.jsonl,13-B3H-SESSION-STORE-SPEC.md}`.
  Source input Spec/DDL hashes were unchanged throughout the reviewer run.
- No application tests, DB/service, source/shared-plan edit, install or nested
  model pass. Outside voice used the prior blind GPT-6.1 Sol opinion ONLY:
  it was not a fresh challenge against this exact Spec. That gap remains explicit.

## Decisions

1. Adopt the SQL-exit gateway extension. Existing PG begin_write really is READ
   COMMITTED, and SQL literals belong in sql_exit.rs. Add session-only RR helpers,
   do not change old transactions. The Spec described proposed PG behavior, not
   shipped code; nevertheless the missing gateway plan was a real precision gap.
   New helpers must preserve private SQLSTATE until static classification; old
   StoreError wrappers erase that detail. No error-string parsing/logging.
2. Keep durations as upper bounds and document actual evidence limits, with a
   test for configured absolute >900. Do NOT reject it merely for exceeding 900,
   and do NOT refresh original times. Issued+900 can expire earlier than verified
   +900, so even "15 minutes after login" is not a guaranteed duration.
3. Clarify context provenance, but DO NOT duplicate crypto's AAD protocol. The
   quoted source has ELEVEN fields, not ten; seven are caller context inputs and
   four are supplied by core crypto. Store reconstructs original immutable fields
   via SnapshotContext::new; no created/absolute recomputation on restore.
4. Adopt PG FOR UPDATE before fresh clock, and separate revoke's minimal reader.
   Shared error/context helpers must not force decryption or valid claims to revoke.
5. Adopt explicit static error mapping but REJECT ContextMismatch ->
   InvalidConfiguration: it can mean untrusted row/DTO substitution, not proven
   operator misconfiguration. Preserve the invalid-session diagnostic boundary.
6. Revoke zero rows means restart in a NEW tx; absent/already-revoked on that fresh
   view succeeds. Re-reading the SAME RR snapshot is not current state. At MAX,
   terminal revocation MUST retain MAX plus marker; no wrap or implicit delete.
7. REJECT accepting stored deadline <= derived as a new feature. It is an exact
   immutable derived cache in this schema, not an independently editable timeout.
   Require equality, fail closed in both directions; use one computation helper.
8. REJECT redefining decision start as the validation clock. Request/operation
   entry is the snapshot freshness lower bound; clock checks occur later. These
   are different concepts, not contradictory definitions of one timestamp.
9. Keep payload-free SessionClockError. std::time::SystemTimeError carries a
   duration and does not cover out-of-i64 conversion/test-clock failure. Explicit
   secret exposure is necessary for HTTP delivery; add must_use and trust docs,
   do not claim secret types prevent deliberate copying after exposure.
10. Adopt one guarded batched DELETE instead of a per-row round-trip loop. Keep
    the expiry indexes/shared predicate builder; no fragile golden planner test.
    LIMIT does not bound scanned work/time, contrary to the review's prose.
    Administrative principal index/listing and cleanup scheduling stay deferred.
11. Counter-boundary fixtures use accepted auth sealing with independently
    specified context/byte expectations. "Independent" means from the STORAGE
    implementation, not a second unreviewed SIED/AEAD implementation.
12. Add explicit missing test cases plus internal SQL-exit RR conformance, keeping
    public business-seam tests. Don't fake ACK-loss, OOM or entropy-failure coverage.
    No full authorization-frame/crypto-certification/runtime-cleanup acceptance.

The reviewer-produced tasks JSONL, coverage percentages, issue counts, priorities
and estimates are advisory, not authoritative measurements/implementation tasks.
In particular, do not implement its changed deadline/error semantics by accident.
Proceed only from the revised lead Spec/DDL, not those generated tasks.

## Exact-plan Challenge Closure

Lead read the entire `.tmp-b3h-exact-plan/stdout.txt`. Actual export metadata:
GPT-6.1 Sol Low Thinking, exit 0, 0 tool calls. Recipe:
`devin -p --model gpt-6-1-sol --permission-mode auto --prompt-file
D:/DataSpellProjects/ontoforge/.planning/phases/13-admin-console-contract/13-B3H-EXACT-PLAN-CHALLENGE-INPUT.md
--export D:/DataSpellProjects/ontoforge/.tmp-b3h-exact-plan/session.json`.
Input SHA256: 6d12d2fc8c80a7a4c544e996dbe201b49f2cb2046096c15e478c4126593ac266.
Raw output/export/run log remain there. This is an additional exact-plan challenge,
not a replacement for or rerun of the earlier blind opinion.

No demonstrated blocker/product decision. Adopt all four nonblocking clarifications:
corrupt cleanup handles can require repair and stall batches; explicit reachable
concurrency oracles; errors may follow committed mutations; public rejection alone
does not prove bounded allocation, so actual SQL-exit projection review is required.
Clarified no-op final check and clear principal metadata versus encrypted claims.
These are evidence/wording precisions, not a changed architecture; no repeat pass.

Seams for TDD: public browser_sessions business operations, versioned persisted
representation (inspection/corruption fixtures), SQL-exit transaction adapter.
The last two exercise actual adapter contracts, not mocked private collaborators.
Default seams selected under the user's explicit continue-without-routine-questions
direction. Current implementation plan: 13-B3H-01-PLAN.md (create-only first slice).
