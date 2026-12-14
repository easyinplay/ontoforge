# H3 T6 Investigation Sketch (Not Dispatched)

Root inspected H2 source; actor architecture is ALREADY frozen in parent H3
PLAN169+ (DEV Tokio rt-multi-thread/2workers,10s GateClock+RAII, no new production
hook). This sketch is only investigation pointers, NOT an alternative architecture
or implementation authorization. Exact case/file layout needs refinement:
- tests/browser_sessions/restore.rs GateClock/WAITING_SELECT_SQL/pg_queue near
  original1295+, now shifted by parser extraction. Queue/race tests are inline,
  NOT a standalone browser_sessions_concurrency.rs (failed filename guess).
- Existing PG queue tests prove post-row-lock clock, real RR conflict/retry,
  bounded lock timeout and deferred commit rejection. Reuse pattern, not full
  accepted H2 rerun. Existing wait predicate is EXISTS, not an exact count.
- src/sql_exit.rs session_queue_tests near1192+ holds every SQLite pool permit
  via owned fixture access, polls public restore Pending and asserts no clock
  read before release. This avoids new production pool getter/hook.
- Existing restore_fresh_process_sqlite uses real public create/random cookie,
  stdin64 into SecretBox child, no cookie argv/env/file/output forwarding.
  Parent remains alive; do NOT relabel as creator-exit or DB-server restart.

Likely next oracles to refine against frozen Spec before dispatch:
1. SQLite exhausted-pool public revoke: zero clock reads while Pending, release
   at2000 (identity/idle expired), Ok marker2000/rev10, no time/cipher renewal;
   exactly1 clock read detects forbidden postcommit eligibility reads.
2. PG held row, clock advance while actual server reports waiting SELECT, then
   release: marker uses post-lock time, even if lifetime elapsed.
3. PG blocker commits touch-like last1001/idle1301/rev10; RR waiter retries and
   revokes at1002/rev11 while preserving newly committed activity values.
4. Both orderings of real public touch versus revoke with controlled first-clock
   gate, not sleeps: touch-first may finish its coherent view; revoke-first
   causes later touch denial. Every future restore denies after revoke commit.
   Sync SessionClock gate must run on a separate execution thread and release
   safely on test failure; do not deadlock a single-thread Tokio runtime.
5. Reopen-store revocation durability, precisely labeled; whole creator-exit/
   PostgreSQL-server restart/ACK-loss acceptance remains separate pending.

No new hooks, query text or actor implementation authorized by this sketch.
Root must pin exact SQL/clock coordination and file layout before delegation.
All queries restricted to fresh owned local fixture schemas. New files<200L.
