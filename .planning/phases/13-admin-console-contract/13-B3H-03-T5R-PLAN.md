# H3 T5R: Canonical Cookie Parser Extraction

Status: source/baseline-after/native readback accepted; no public behavior change.
Review-stage preparatory refactor, no new public behavior. This must precede
new revoke_cookie RED/GREEN, not hide a refactor inside that loop.
Parent interface/grammar/hash-domain already frozen; no product decision open.

## Module And Interface

Current restore.rs244..263 owns strict parse_cookie -> SecretBox raw32; entry
lines35..39 hash via parent digest_of_raw then drop raw. Root read both and
mod.rs149..155 canonical domain-separated hash. Keep EXACT lower-hex64 behavior.

Private browser_sessions/cookie.rs:
`pub(super) fn digest_from_cookie(cookie: &str) -> Option<[u8;32]>`.
It contains the existing exact length/ASCII-lowerhex decoder and secret-owned
raw buffer, calls super::digest_of_raw, explicitly drops raw before return.
No public raw getter, serializer, alternate hashing, plaintext Vec or logging.
mod.rs declares private mod cookie and private use cookie::digest_from_cookie.
restore entry uses helper and maps None -> InvalidSession before DB; remove
only old parse_cookie + unused secrecy imports. Remaining timeline/DTO/commit
code unchanged. No cookie facade, guard extraction, actor or purge yet.

This earns locality across existing restore and the immediately planned revoke
facade, without growing parent mod.rs another30 lines or introducing a trait.
The same public restore seam remains the regression surface, not private parser.

## Narrow Baseline And Refactor Verification

Existing SQLite cases already cover literal valid cookie and malformed/replay:
restore_literal_noop_sqlite and restore_cookie_form_and_replay_sqlite.
The only existing PG route for those is a34-case aggregate; do NOT rerun it.

Make existing test-only sc_restore_literal_noop and sc_cookie_form_and_replay
pub(super), and add a small revoke/parser_regression.rs child with four wrappers:
cookie_parser_literal_{sqlite,pg}, cookie_parser_forms_{sqlite,pg}. Both adapters
call these unchanged shared scenarios, fresh stores/schema. PG cfg+ignored,
cached18.6.1. No new production seam. Existing tests stay present and unchanged.

1. Native completion wrapper intent/start BEFORE edits.
2. Add wrappers/visibility only; narrow4 GREEN baseline before any parser move.
3. Extract parser/hash helper exactly; rerun same4 regression cases afterward.
4. fmt/diffcheck; lead reads full delta and baseline/after logs before native
   functional result. No fake RED for this behavior-preserving review refactor.
   Any genuine regression remains its own failed run, never overwrite baseline.

No all-H2/OIDC/workspace gate. H3 final full session gate still reserved.
New files each<200L, no comments restating code, imports at top, ASCII.

## Next Tracers (Not Implemented In T5R)

- T5a valid revoke_cookie: public interface already specified; missing-method
  compile RED, Unavailable stub behavior RED, minimal delegate GREEN. Malformed
  may initially return InvalidSession until its OWN cycle (no preimplementation).
- T5b malformed no-op: true RED against that closed branch, then None -> Ok;
  unknown/digest-as-cookie cases reuse digest idempotence, honest coverage.
  Malformed with missing metadata table + failing clock must succeed; valid
  control must fail, label precisely (not independent transaction-count proof).
- T5c existing guarded-write/deferred-commit coverage, no new production hook.
  Suppressing UPDATE -> Conflict, duplicate owned-shadow rows -> Unavailable,
  owned PG deferred constraint rejection -> Unavailable, no commit retry.
  Exact fixture SQL and bounded clock proof require Root refinement first.
