# H3 T6b Reopen Sketch (Not Dispatched)

After actor coverage, refine existing frozen reopen-store semantics only.
SQLite TestStore.reopen() and PG pg_store_full()->settings already exist.
Source store may remain alive; explicitly NOT creator-exit or PG-server restart.
No cookie/key argv/env/file/stdout, no new service, no fake full login acceptance.

Two independent scenarios per backend, fresh own stores/schemas:
- Revoked: sealed fixture + public restore1000 baseline -> public cookie revoke
  1001 -> ONLY THEN open another EditStore on same DB/schema. Public restore1100
  InvalidSession (all other deadlines otherwise valid), repeated revoke with
  failing clock Ok. Full row exactly fixture except marker1001/revBE10.
- Expired: sealed fixture + public restore1000 baseline -> ONLY THEN new
  EditStore, restore1300 InvalidSession at exact old idle boundary (identity1800/
  absolute87400 still valid), no touch/marker renewal. Full original row9/None.

Avoid generic async reopen-factory trait. Test-only two-stage helpers can prepare
fixture/public operation on original store, then wrapper calls real reopen, then
assert helper takes new store/Inspect/original fixture. SQLite retains TempDir
owner; PG owned cached instance fresh schema. Existing cookie::assert_fixture
supports exact Option marker and complete field comparison.

Target revoke/reopen.rs<200L, module declaration only. Existing behavior
GREEN-on-add, no fake RED. Proposed4 wrappers reopen_revoked_{sqlite,pg} and
reopen_expired_{sqlite,pg}. Native before edits, source snapshots/full diff,
raw unique attempts, fmt/diffcheck; review before complete. Refine immediately
before dispatch; no implementation authorized by this sketch.
