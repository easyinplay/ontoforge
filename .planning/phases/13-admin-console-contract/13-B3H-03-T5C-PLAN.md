# H3 T5c: Existing Guard/Commit Coverage

Status: full test delta/raw/native readback accepted, coverage only.

Prerequisites: T5R and T5a/T5b reviewed; public cookie facade established.
No new production behavior expected. Exact query/fixture recipe below is
Root-authored for fresh owned local test stores ONLY. No real DB/proxy.
No fake RED for existing guards. Genuine semantic failure returns to lead.

## Zero Affected Rows

Root read existing restore.rs219..247 install_update_suppressor:
test-only helper can be made pub(super), used unchanged (no new production seam).
SQLite uses BEFORE UPDATE RAISE(IGNORE); PG BEFORE UPDATE RETURN NULL.
Fresh sealed_fixture gen7/rev9; install before first public operation, baseline
normal restore@1000 no-op proves fixture after DDL (no trigger mutation yet).
Public revoke_cookie uses injected Seq exactly [Ok1001,Ok1001,Ok1001].
Expect Conflict, all3 samples consumed (bounded MAX_ATTEMPTS=3 contract), marker
NULL/rev9/all other fields unchanged. Do not derive expected3 from private const.
No unused-sample proof by source timing. Fourth clock call must fail the test.

## More Than One Affected Row

Fresh own store, insert sealed_fixture, then BEFORE public operation:
```sql
ALTER TABLE of_browser_session RENAME TO of_browser_session_src;
CREATE TABLE of_browser_session AS SELECT * FROM of_browser_session_src;
INSERT INTO of_browser_session SELECT * FROM of_browser_session_src;
```
No DROP/DELETE. Original table retained. CTAS intentionally removes uniqueness.
Two identical rows cause guarded UPDATE affected2 after load LIMIT1. Public
revoke_cookie with one clock sample Ok1001 => Unavailable; no retry, both rows
still markerNULL/rev9 and original payload/times. Assert rowcount2 and each row.
One sample suffices; a second read must fail test (proves no retry on this case).

## PostgreSQL Deferred Commit Rejection

Own fresh PG schema only, after fixture insert and BEFORE public operation:
```sql
CREATE FUNCTION reject_session_commit() RETURNS TRIGGER LANGUAGE plpgsql
AS $$ BEGIN RAISE EXCEPTION 'owned test commit failure'; RETURN NULL; END; $$;
CREATE CONSTRAINT TRIGGER reject_session_commit
AFTER UPDATE ON of_browser_session
DEFERRABLE INITIALLY DEFERRED
FOR EACH ROW EXECUTE FUNCTION reject_session_commit();
```
Baseline normal restore@1000 no-op succeeds after last DDL (no UPDATE).
Public revoke_cookie uses one sample Ok1001. Statement UPDATE succeeds but
COMMIT must return Unavailable; markerNULL/rev9 after this deterministically
rejected commit, no second clock call/retry. This fixture proves a concrete
commit-time error, NOT TCP ACK loss or that every Unavailable means rollback.
No weakening/altering deferred trigger, no real credential or error echo.

## Verification And Limits

GREEN-on-add wrappers zero/multi on SQLite and PG, deferred PG only, isolated
store/schema each. Five wrappers total, not a full session suite. Static labels
only, bool ciphertext/identity comparisons and closed error variants. Preserve
all attempts in unique filenames. Native start before coverage; lead reads full
delta/raw before completion. No actor/restart/purge/Login/authz in this task.
Clock sample/counter implementations use existing public SessionClock seam;
test-owned Seq introspection is allowed, not private production field access.
Root refinement after reading Seq and accepted cookie helper:
- New test-only revoke/guarded.rs (<200L); parent module declaration only.
- Existing test-only install_update_suppressor becomes pub(super), no body edit.
- Existing test-only cookie::assert_fixture becomes pub(super), changes marker
  parameter from i64 to Option<i64> and assert to exact row.revoked_at==marker;
  existing valid-cookie call changes1001 -> Some1001. This is review-only test
  assertion reuse, not new production getter/refactor. Guard cases use literal
  rev[0,0,0,0,0,0,0,9]/None; comparison still includes every persisted field.
- Existing Seq.0 is Mutex<VecDeque<Result<i64,()>>>; exhausted pop panics.
  Assert its queue empty after each expected failure, proving all supplied
  samples consumed as well as no extra call. This is injected clock fixture
  state, not private production observation.
- Exact new wrappers revoke_zero_update_{sqlite,pg},
  revoke_multi_update_{sqlite,pg}, revoke_commit_rejection_pg.
- Run5 new wrappers plus existing revoke_cookie_literal_{sqlite,pg} because its
  shared assertion changed. No unrelated H2/actor/full suite repeat.
- Full before/after diff and every command attempt retained under t5c/. Native
  pre-code start; source/evidence review before completion. All cases expected
  GREEN-on-add, not fabricated historical RED for already-implemented guards.
