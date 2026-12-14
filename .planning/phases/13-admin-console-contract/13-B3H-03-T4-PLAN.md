# H3 T4: Revocation Robustness Coverage

Status: coverage source/native readback accepted; T3 strict-order audit open.
Parent: 13-B3H-03-PLAN.md, frozen SESSION-STORE-SPEC. No new public interface.
This checks existing T1/T2 metadata-only guards, not new production behavior.
Expected GREEN-on-add must be recorded honestly; do not fabricate RED or weaken
accepted behavior. Any actual defect needs its own failing public-seam regression.

## Confirmed Seam And Fixture

Public revoke_digest; existing test Inspect::{exec,exec_val,scalar_i64}, BindVal.
Root read restore.rs989..1114: owned fresh table rename+CTAS, no DROP, valid no-op
restore after last DDL prevents prepared-statement/fixture ambiguity.
No new production getter or test adapter required. Use a new robustness child
test module and case-data sibling if needed, each new file below200 lines.

Per case use fresh owned SQLite store/PG schema (one PG server may serve cases):
1. insert sealed_fixture gen7/rev9. For corruption cases ONLY, rename original
   to of_browser_session_src and KEEP; CTAS of_browser_session from it.
   Non-corruption key/policy/clock cases keep the original constrained table,
   so production DDL cannot be accidentally bypassed (especially clock999).
   Always CTAS of_browser_session_expected from actual table. All DDL before
   first public operation.
2. Normal ring/policy/Fixed1000 public restore proves the copied table works,
   no touch. Only after this precondition, bound each declared corruption into
   BOTH actual and expected tables. Columns closed enum, table names fixed.
3. For expected mutation, independently bind expected marker literal and
   expected revision [0,0,0,0,0,0,0,10] into EXPECTED table only, before revoke.
   Otherwise expected table stays byte-for-byte the pre-revoke state.
4. Public revoke with declared clock/ring/policy must match exact result.
   Both tables rowcount1 and full persisted-row equality count1 afterward.
   Positive revocation then denies public restore with normal ring/policy/1001.
   No raw cookie/claims/key/cipher printing; clock error does not require a spy.

Exact Root-authored full-row comparison SQL (only this fresh owned test schema):

```sql
SELECT COUNT(*) FROM of_browser_session AS a
JOIN of_browser_session_expected AS b ON a.session_id_hash=b.session_id_hash
WHERE a.principal_id=b.principal_id AND a.generation=b.generation
AND a.revision=b.revision AND a.created_at=b.created_at
AND a.absolute_expires_at=b.absolute_expires_at
AND a.last_activity_at=b.last_activity_at
AND a.idle_expires_at=b.idle_expires_at
AND a.identity_expires_at=b.identity_expires_at
AND ((a.revoked_at IS NULL AND b.revoked_at IS NULL) OR a.revoked_at=b.revoked_at)
AND a.snapshot=b.snapshot
```

## Literal Cases

Normal ring/policy and Fixed1001 unless specified. "mutN" means Ok plus only
markerN/revision10; "same" means Ok with no persisted change; "err" is Unavailable
and no persisted change. Patch values are bound, never interpolated.

| Case | Change | Expected |
|---|---|---|
| no_key | SnapshotKeyRing::new(None, vec![]) | mut1001 |
| wrong_epoch | policy epoch mismatch, correct FP | mut1001 |
| wrong_fp | correct epoch, FP mismatch | mut1001 |
| expired | Fixed90000 (all deadlines elapsed) | mut90000 |
| earlier_clock | Fixed999 before created1000 | mut999 |
| bad_pid_utf8 | principal_id blob [ff,80] | mut1001 |
| huge_pid | principal_id blob zero8194 | mut1001 |
| empty_snapshot | snapshot blob empty | mut1001 |
| huge_snapshot | snapshot blob zero262255 | mut1001 |
| created_negative | created_at=-1 | mut1001 |
| bad_generation | generation blob zero7 | err |
| bad_revision | revision blob zero9 | err |
| clock_failure | existing Failing clock | err |
| negative_clock | Fixed(-1) | err |
| marked_negative | gen zero7/rev zero9/marker=-1, Failing | same |
| marked_future | gen zero7/rev zero9/marker5000, Failing | same |
| generation_text (SQLite only) | generation Text("notablob"), exactly8 chars | err |
| revision_text (SQLite only) | revision Text("notablob"), exactly8 chars | err |

No snapshot/PID eligibility check is allowed on revocation. NULL-safe equality
and COUNT avoid decoding corrupt fields or returning ciphertext to assertion
output; CTAS expected table is populated BEFORE the tested mutation, not copied
from its result. Unchanged counter fixtures are intentionally malformed.

## Delivery

Native bundled intent/start before coverage, complete only after lead readback.
Add one shared-case driver, SQLite wrapper and ignored PG wrapper. Run each
new batch narrowly, fmt/diffcheck, preserve exact cases/logs under t4/. No T1/T2/
H2 or full suites until final H3 gate. No cookie, actor, purge or auth integration.
