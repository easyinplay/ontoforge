# H3 T5c Existing Failure-Guard Coverage

Root reviewed full before/after unified.diff and raw logs under:
D:/DataSpellProjects/ontoforge/.tmp-b3h-revoke/t5c/

```text
green-sqlite-attempt-1.txt: 3 passed; 0 failed; 53 filtered out
green-pg-attempt-1.txt:     4 passed; 0 failed; 71 filtered out
```

Five new public-cookie wrapper cases: zero UPDATE SQLite/PG -> Conflict after
exact3 clock samples; duplicate CTAS rows SQLite/PG -> Unavailable after1 sample;
owned PG deferred COMMIT rejection -> Unavailable after1 sample, no retry.
All rows/counters/markers/cipher exactly pre-call state in these concrete
rejections. The commit fixture does NOT prove ACK loss/universal rollback.
Two existing valid-cookie wrappers rerun because test-only shared assertion
now supports exact Option marker; no assertion weakening.

No runtime source changes, no fabricated RED; GREEN-on-add coverage of existing
guards. Root-authored SQL in T5C-PLAN copied exactly to fresh owned schemas.
fmt.txt/diffcheck.txt exit0; native intent/start pre-edits recorded separately.
T5b archived13-B3H-03-T5B-VERIFICATION.md. No full H3/Phase13/UAT/release,
historical TDD chronology or SDK-host acceptance.
