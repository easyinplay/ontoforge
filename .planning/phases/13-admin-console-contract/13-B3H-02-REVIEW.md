# H2 lead landing review

Status: FUNCTIONAL SOURCE REVIEW PASSED after r4 cleanup; NOT full workflow/UAT
acceptance. Lead read complete production, parent/helper, SQL gateway/conformance,
tests, real RED/GREEN and specified-model peer. Historical requests below are
retained; final disposition is at the end. H3 first tracer may now be selected.

## Findings And Exact Rework

1. Fresh-process test violates the locked secret-container recipe: bare raw32
   arrays and a plain String, and seeds a known row rather than exercising real
   create->restore. Parent must call public create, hold Issued, send exposed ASCII
   64 directly to piped stdin. Child reads exactly64 into SecretBox<[u8;64]>, borrows
   UTF-8, reopens same owned DB/key/policy, calls public restore. No new String/raw32,
   credential argv/env/file/stdout/assertion. Nonsecret DB path env is fine.
   Add a finite child wait/owned-child cleanup; never timeout a blocking wait via
   an async timeout that cannot preempt it. Don't forward captured output.
2. Corruption coverage is SQLite-only and four cases; PG suite never invokes it.
   Existing rebuild_corrupt also leaks Strings and DROPs the preserved original
   contrary to plan. Replace with fresh owned store/schema PER corruption case:
   insert valid fixture, rename original KEEP it, CTAS exact copy BEFORE first
   restore, show valid no-op succeeds, mutate ONE field, expect InvalidSession and
   no touch. No DDL after first restore (prepared target ambiguity).
   Common cases both adapters: PID8194 bytes, invalid UTF-8 PID, generation7 bytes,
   revision9 bytes, snapshot262255 bytes, empty snapshot, created=-1, idle=500.
   SQLite additionally TEXT pid/generation/snapshot and nonnumeric large TEXT
   last_activity_at. Values are bound, field names are fixed enums, not user SQL.
   Retain exact CASE source review; negative results alone don't prove allocation.
   Inspect::exec may take &str with the existing test-only SQL-safe wrapper;
   remove Box::leak instead of preserving a fake static requirement.
3. Only NO-OP final-clock paths are tested. Add shared MUTATING cases:
   Seq[1001,1001,1301] -> InvalidSession with COMMITTED last1001/idle1301/rev10;
   Seq[1001,1001,Err] -> Unavailable with same committed state. Old-before-renewal
   expiry Seq[1000,1300] -> InvalidSession with unchanged old row/rev9.
   now2 regression use Seq[1001,1000,1000] (both otherwise eligible), not the current
   900 sample already invalid against original creation/verification timestamps.
4. Add shared zero-row UPDATE suppression. SQLite owned BEFORE UPDATE trigger
   RAISE(IGNORE), PG existing owned RETURN NULL trigger function on BEFORE UPDATE.
   At1001 expect bounded Conflict/no evidence/unchanged row; never stale success.
   This is NOT actual concurrent revoke or ACK loss. Add valid generation=MAX
   sealed under its matching context, plus config idle-addition overflow case.
5. PG lock-timeout exhaustion releases by a 3s sleep, potentially racing a slow
   scheduler. Await the public result WITH blocker still held, bounded by explicit
   timeout, then release. Expect Conflict and unchanged row; exact max3 bound is
   source-proven, do not claim directly observed internal attempt counts/SQLSTATE.
6. Default-feature test run emits GateClock dead_code warnings. cfg-gate its type,
   inherent impl and trait impl to embedded-pg. Run default all-target clippy too;
   feature-enabled clippy alone did not cover this output.
7. SQL-exit queue fixture hashes raw00..1f again with naked Vec. Use the already
   frozen literal digest (914d...450a) instead, no duplicated test-hash recipe.
   Public restore already checks golden protocol; queue fixture needs no new hash.
8. TDD report falsely says plan allowed green-on-add for new T3 touch. Plan and
   brief explicitly prohibited shipping touch with T1. Original gap remains;
   no guard-stripping or retroactive RED, no claiming strict process acceptance.
   Genuine T2 behavioral RED is verified in raw logs. Functional gates do not
   waive the failed workflow requirement; native Ralph/typedGSD remains unproved.

New UPDATE suppression fixture SQL (owned local DBs only):

```sql
CREATE TRIGGER ignore_session_touch BEFORE UPDATE ON of_browser_session
BEGIN SELECT RAISE(IGNORE); END;
```

```sql
CREATE FUNCTION ignore_session_touch() RETURNS TRIGGER LANGUAGE plpgsql AS
$$ BEGIN RETURN NULL; END; $$;
CREATE TRIGGER ignore_session_touch BEFORE UPDATE ON of_browser_session
FOR EACH ROW EXECUTE FUNCTION ignore_session_touch();
```

Production source currently implements these safe branches; added coverage may
be green-on-add and must be labelled so. Do not create artificial failures.
Fix any genuine defect found by the new case with actual test-first regression.
Narrow reruns: affected public SQLite/PG suites, changed queue conformance,
default+embedded clippy, fmt/diffcheck. No unchanged docs/lib/RR/SQL-guard rerun
unless actual production or corresponding gateway code changes.

No deployment/HTTP/permissions/Claude/remote model/commit/push. No real user-data
loss observed: existing destructive fixture statements only touched newly owned
synthetic temporary tables, but keep the original as the selected plan specified.
H2 specified-model code peer review has NOT run; author its input after corrections.

## R2/R3 Lead Disposition

Lead read the entire r2 changed test/fixture surfaces and raw r2 gates. The report
and ledger said exhaustion no longer used sleep, but source still did; do not
promote prose to evidence. Lead replaced this small owned-fixture wait, strengthened
corruption's marker check (the former immutable absolute field could never prove
no touch), and added owned-child reaping after timeout kill. No production change.
Fresh-process now exercises real random public create and SecretBox64 stdin restore.
Eight common corruption cases run on both adapters, four SQLite dynamic-type cases
are additional; shared mutating-postcommit/zero-row/MAXgen/config overflow covered.
R2 raw: public SQLite39; PG3 test functions (contract10, restore32, queue4);
default/embedded clippy and queue conformance green. R3 lead-owned corrective
run: public restore filter INCLUDING ignored PG suites and fmt passed;
raw `.tmp-b3h-restore/r3/`. Not simulated ACK loss or directly counted retries.
No substantive production finding from this full lead pass. Functional base awaits
scoped specified-model peer review; strict TDD/native workflow acceptance unchanged.

## Parent Contract Reconciliation Finding

P2 (confidence10): production restore.rs:236-237 maps typed InvalidEvidence to
public InvalidEvidence and typed ContextMismatch to InvalidConfiguration.
Parent frozen Spec says BOTH must fold to InvalidSession; untrusted row content
must not diagnose trusted configuration or expose a context-mismatch oracle.
This was introduced by a LEAD-AUTHORED error in H2 task plan item8, now corrected.
No privilege grant/fail-open established; still a real public-contract defect.
The current peer INPUT remains frozen, includes the correct parent Spec and the
old wrong code, so peer can independently review it. No code change mid-peer.

Exact regression design after reading that peer:
- Shared SQLite/PG valid gen7/rev9 row/context at1000.
- Use accepted encode_identity_evidence for a syntactically valid evidence with
  SAME principal/times but FP9. Seal these encoded bytes using the accepted
  byte-level seal_snapshot under CURRENT FP3 context (not typed seal, which
  intentionally rejects the mismatch). Valid AEAD, typed ContextMismatch path.
- Other fixture: encode valid FP3 evidence into SecretBox, mutate its SIED magic
  byte0 in-place, seal under the same trusted context. Valid AEAD, DTO InvalidEvidence.
- Public restore must return EXACT InvalidSession for both, unchanged rev/activity.
  Current implementation should produce genuine RED (InvalidConfiguration/
  InvalidEvidence respectively), then fold all four typed denial categories.
  No manual crypto/AAD/codec or private helper test, no guard removal.
- Tighten the ordinary live-FP rotation test to exact InvalidSession too.
Do not weaken the parent Spec to match the erroneous plan or invalidate real
config-duration overflow's InvalidConfiguration classification.

## Specified-Model Peer Adjudication

Lead read stdout.txt AND native session.json metadata, not just the handoff report:
GPT-6.1 Sol Low Thinking, exit0, tools0, input SHA unchanged
8f3ea2c4fd75a670c6b427134a5755e37b17a6667d31b0771aff32493a04652d.
Peer independently confirms the SAME P2 mapping defect above (confidence10),
no other established production flaw. Accepted; exact regressions and minimal fix
are required before H3. Raw artifacts remain .tmp-b3h-restore-peer/.

Residual adjudication:
- Existing create-parent/live-reader-child proves cross-process reopen, not
  creator-exits/then-new-process, nor PG process restart. Keep final enablement gap.
- Add simple winning TOKEN1250 and ABSOLUTE1150 public-create/restore fixtures
  beside existing winning ISSUED1800. Do not invent "verified cap wins": accepted
  session.rs requires issued<=verified<=created, so equal +900 means verified cap
  cannot be uniquely earlier. Both additions still must be checked independently.
- max3 retries is source-proven; no instrumented SQLSTATE count. Native RR/queue/
  docs/lib/fmt/clippy raw evidence was read by lead but only partly in peer input;
  peer correctly limits its claims. No need to re-run unchanged earlier gates.
- Original premature-touch TDD and native Ralph/typedGSD/Unix gaps remain. No
  independent-model opinion erases them; no full workflow/session acceptance.

## R4 Lead Readback

Lead read the complete new regression/winner helpers, changed mapper, exact FP
assertion, new PG wrappers/dispatch and raw SQLite/PG RED+GREEN. Both categories
independently failed with the exact former wrong variant on BOTH backends, then
passed after four-denials->InvalidSession. Public target43/43; explicit PG5/5.
No remaining production finding in this delta. Two new winner tests still copied
exposed random cookie into plain String via to_owned, and two regression comments
still said "currently leaks" after the fix: remove these before closing functional
review. Expected default clippy artifact is r4/clippy.txt, NOT clippy-default.txt;
diffcheck raw file was not present. Don't invent a missing gate artifact.
H3 plan is now DRAFT 13-B3H-03-PLAN.md only; no H3 implementation dispatched.

## Final Functional Disposition

Lead read final cookie-borrow/comment delta and actual default clippy.txt plus
final-cleanup/sqlite.txt (2/2), fmt.txt and diffcheck.txt. No naked random-cookie
String copies in those winners; no outstanding source finding. P2 peer finding
closed by the minimal mapper fix and independently observed dual-DB RED/GREEN.
H2 FUNCTIONAL base reviewed: SQLite public43 and PG ignored5, plus prior bounded
SQL/RR/held-pool source/raw conformance. Not a new peer rerun against changed bytes.
No full Phase13/login/authentication acceptance. Original TDD/native workflow,
creator-exit/full PG restart, Unix/ACK-loss/power/OOM and deployment gates remain.
Proceed to H3 FIRST normal revoke_digest tracer only, then review before later
idempotence/MAX/cookie/concurrency behaviors. No commit/push.
