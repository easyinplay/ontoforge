# H3 T6a Deterministic Public Races

Lead read full original427L + review498L delta and final raw under:
D:/DataSpellProjects/ontoforge/.tmp-b3h-revoke/t6a/
- review-sqlite-attempt-2.txt: one wrapper,3 protocol orders passed.
- review-pg-attempt-2.txt: one wrapper,3 protocol orders passed,cached18.6.1.
- review-cleanup-attempt-2.txt: one pending-task cancellation smoke passed.
- fmt-review-attempt-2.txt empty expected fmt output; diffcheck raw only newline
  warnings. Final explicit exit-marker fmt/diffcheck gates before native.
- All initial compile/fixture/scheduling diagnostics and original GREEN logs
  preserved. No fake SUT RED; existing behavior GREEN-on-add.

No production/Cargo changes. Public touch-first/revoke-first/repeat order:
markers1002/1001/1001, revisions11/10/10, all remaining fields exact;
restore1100 denies afterward. Clock remains0 while waiting; Repeat failing
clock remains unread even at completion. SQLite only single-poll Pending;
owned PG observes real Lock-waiting SELECT EXISTS, not exact retry/SQLSTATE count.

Original driver early panic could drop FIRST handle before joining, rejected.
Review version encodes every outcome, release+both actor cleanup before asserts,
bounded observer/actor abort-await, mutex poison mapped. Pending-task smoke
proves join helper abort/await/destructor behavior, not every failure path.
CancelTimedOut is a failed, not a successfully joined, outcome. No production
deadlock claim from inline-vs-spawn test scheduling observation.

Pre-edit native intent/start raw t6a-native-start.txt; native completion pending.
Prior D archived13-B3H-03-T5D-VERIFICATION.md. T6b reopen/final H3 gate/exact-model
independent review outstanding. No Phase13/UAT/release, SDK-host or historical
ordered-TDD acceptance; no commit/push.

Lead read final explicit fmt/diffcheck0, actual t6a-native-complete.txt verified
EXIT0 and complete ledger. Coverage accepted. Later two actor comments only
clarify bounded cleanup ATTEMPTS, not successful joins on CancelTimedOut;
no behavior change, covered by subsequent fmt gate.
