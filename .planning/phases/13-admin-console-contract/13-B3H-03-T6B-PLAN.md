# H3 T6b Fresh-Store Reopen Coverage

Status: full delta/raw/native readback accepted; fresh-store scope only.

Prerequisite T6a full delta/raw/native readback. Parent frozen reopen limits
remain: NOT creator-exit/PG-server restart or complete browser login.
Existing TestStore.reopen() and pg_store_full()->settings are sufficient.
No new production interface, generic async factory or cookie/key IPC.
GREEN-on-add coverage; no fake RED or source behavior changes expected.

## Exact Two-Stage Test Structure

New test-only revoke/reopen.rs<200L, parent declaration only.
Shared prepare_revoked(edit,inspect)->FixtureRow and prepare_expired(...) use
fresh sealed_fixture(gen7/rev9), insert, normal public restore@1000 no-op
baseline. Only prepare_revoked then calls public revoke_cookie@1001.
Return original input fixture (not post-call data). Wrapper ONLY THEN opens a
new EditStore on exact same DB/schema, and calls shared assertion helper with
new store/Inspect/original. No fresh-store opening before the operation being
persisted. Original store may remain alive, explicitly labeled.

SQLite each wrapper owns fresh TestStore and side Inspect; after prepare call
`t.reopen().await`, retaining t/TempDir through assertions.
PG cfg ignored wrappers each owns cached18.6.1 server plus fresh schema/store/
Inspect/settings from pg_store_full; after prepare `EditStore::open(settings)`.
No existing pool/schema getters or constructor changes.

## Revoked

Wrapper names reopen_revoked_{sqlite,pg}.
- Fresh store view normal ring/policy/Fixed1100 -> restore literal InvalidSession.
  Every other timeline condition is still valid; revocation not masked by expiry.
- New view on same reopened store with Failing clock -> revoke_cookie literal Ok
  preserves existing marker/revision without clock. Normal ring/policy unchanged.
- Inspect rows1, use accepted cookie::assert_fixture(original, literalBE10,
  Some1001); all digest/PID/gen/cipher/times remain exact original.

## Expired

Wrapper names reopen_expired_{sqlite,pg}.
- Reopened store view normal ring/policy/Fixed1300 -> restore literal
  InvalidSession at exact OLD idle boundary. Identity deadline1800 and absolute
  87400 otherwise valid, so no broader age/absolute rule masks idle expiry.
- Rows1, assert_fixture(original,literalBE9,None), all fields unchanged:
  no idle/activity renewal, revision/marker change or snapshot rewrite.
- Do not add extra post-expiry mutations or new purge semantics in this task.

## Evidence And Limits

Four wrappers total, no broad/H2/actor rerun or conformance/clippy/docs. Native
pre-edit intent/start under t6b-native-home, before snapshots/full unified.diff,
all command attempts unique/no overwrite, fmt/diffcheck at end, native active
until lead complete diff/raw review. Source/tests ASCII/imports top; bool/static
secret comparisons via existing helper, errors only closed variants, no URL/
cookie/claim/cipher printing. No source/Cargo/model/network/token/config/
commit/push. Full H3 SQLite/PG gate reserved for afterward, not phase acceptance.
