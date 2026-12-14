# H3 T2 Idempotent Digest Revocation

Scope: absent and repeated digest revocation only. Lead functional review:
13-B3H-03-REVIEW.md (T2 Functional Verdict).

Two sequential public-seam TDD cycles, shared SQLite/PG scenarios:
- T2a raw .tmp-b3h-revoke/t2a/red-{sqlite,pg}.txt: InvalidSession on absent row.
  GREEN green-{sqlite,pg}.txt: each1 passed, zero failures, exit0.
- T2b raw .tmp-b3h-revoke/t2b/red-{sqlite,pg}.txt: InvalidSession on second revoke.
  Combined GREEN green-{sqlite,pg}.txt (actual quoted output):

```text
SQLite: test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 44 filtered out
PG:     test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 52 filtered out
```

Each final log names both absent and repeat cases. Scope is4 backend cases, not4
distinct scenarios. Failing-clock/no-mutation and first-marker/revision/cipher
invariants are asserted in tests/browser_sessions/revoke.rs. No payload printing.
fmt and diffcheck exit0, artifacts t2b. T1/H2/full suites deliberately not rerun;
one final H3 gate remains reserved. Warp-host ancestry already recorded by the
same terminal execution unit in the T1 native evidence, not a claim of new trace.
No MAX/cookie/concurrency/purge/login/whole Phase13 acceptance. Native status
before completion: .tmp-b3h-revoke/t2-native-start.txt intent0/start0 (pre-code).
Paths above are relative to D:/DataSpellProjects/ontoforge.
