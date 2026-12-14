# B3h3: terminal, key-independent revocation

Status: T1/T2 accepted, T3 FUNCTIONAL claim accepted (strict-order audit still open).
T4/T5R/T5a/b/c/d/T6a/b and final functional gate accepted; independent review blocked.
Parent Spec/DDL/ADR0033/0034 remain authoritative. This is
next lifecycle work, not new strategic/phase scope or authentication enablement.

## Scope And Settled Interface

Private browser_sessions/revoke.rs, two public operations exactly as parent:
`revoke_cookie(&self, cookie: &str) -> async Result<(), SessionStoreError>`
`revoke_digest(&self, digest: &[u8;32]) -> async Result<(), SessionStoreError>`.
No purge, audit/authorization-frame, HTTP/logout/login/CSRF/MCP, key-loading wiring.
Admin callers still require a future protected management Action; a digest handle
is NOT a credential. This evidence module grants no permission.

Small shared private helpers belong in parent mod.rs:
- `digest_from_cookie(&str) -> Option<[u8;32]>`: move existing strict secret-owned
  parse/hash out of restore.rs, drop raw32 before return; no public raw getter.
  Restore returns InvalidSession on None; revoke_cookie treats None as no-op Ok,
  before DB/clock. Valid cookie delegates to revoke_digest.
- `session_handle_guard(&[u8;32], generation:u64, revision:u64) -> sea_query::Condition`
  holds exact three binary-bound predicates. Reuse in touch/revoke (and later purge).
  Moving those existing predicates is not permission to change the other touch guards.

## Revocation Contract Clarifications

These settle parent "invalid/absent/already-revoked is idempotent" precisely:
- Malformed cookie/unknown digest/absent row/already marked revoked => Ok, never
  create/delete a session. Do not consult encryption keys, PID, evidence or TTL.
- Existing row's malformed bounded gen/rev prevents guarded revoke => Unavailable,
  not acknowledged revocation. Operator repair needed; never silently skip/repair.
- Any existing non-NULL marker wins, even future/negative marker or corrupt other
  columns; preserve it and its revision exactly without decrypting or reading it.
- Missing/already-revoked rows need no clock; finish their coherent no-op tx.
- Needed write reads fresh clock only AFTER reservation/FOR UPDATE. Clock error or
  negative supplied clock => Unavailable; positive clock may be earlier than
  creation (revocation must not be prevented by lifetime/identity eligibility).
- Expired/undecryptable/wrong-epoch/FP sessions can always be revoked by handle.
- All branches require acknowledged commit. No post-commit clock/eligibility check
  for revoke, since it returns no credential/evidence and cannot renew a deadline.
- A concurrent started touch may finish on its older coherent view; next restore
  decision after committed revoke must deny. No retroactive cancellation promise.

## Transaction And Projection

Same MAX_ATTEMPTS=3 whole fresh RR/IMMEDIATE attempts, PG LOCAL timeout, classifier.
Every precommit failure rolls back before retry; commit error => Unavailable/no
retry, never claim failed return proves rollback.

Private sql_exit `load_revocation_for_update(tx,digest)` returns
Option<RevocationRow> with bounded Option<Vec<u8>> gen/rev, bool revoked only.
No PID, lifetime, snapshot, key id or identity projection.

```sql
SELECT
 CASE WHEN typeof(generation)='blob' AND length(generation)=8
      THEN generation ELSE NULL END AS generation,
 CASE WHEN typeof(revision)='blob' AND length(revision)=8
      THEN revision ELSE NULL END AS revision,
 revoked_at IS NOT NULL AS revoked
FROM of_browser_session WHERE session_id_hash=?1 LIMIT 1
```

PG replaces typeof/length with octet_length=8, uses $1 and LIMIT1 FOR UPDATE.
Read returns absence/revoked => no mutation; otherwise decode FULL u64 BE. Normal
revision+1 checked; final required behavior at MAX keeps MAX while setting marker.
SeaQuery UPDATE sets ONLY revoked_at and revision; exact handle guard + revoked
IS NULL. Exactly1 row required; zero=>Conflict/retry, >1=>Unavailable/rollback. At retry
fresh absent/already-revoked may legitimately become idempotent success.
No delete, ciphertext erasure, saturating timestamps or same-row generation rewrite.

## TDD Tracers (Do Not Preimplement Later Behaviors)

Use current shared fixture (gen7/rev9, seal context/key accepted auth helper) and
persisted-format inspection. Real behavior RED before new implementation, don't
fake RED by stripping already accepted guards. Do NOT repeat H1/H2's premature
implementation. Source/ledger must agree; no self-acceptance/COMPLETE.

T1 is deliberately limited to revoke_digest, bounded metadata loader and guarded
normal advancement. No revoke_cookie/parser move, terminal MAX, idempotent success
or actor dev-feature yet. Existing exact inline digest/gen/rev/NULL predicates
suffice for first GREEN; shared guard extraction/touch refactor belongs in later
review, not initial RED/GREEN. Absent/revoked may initially return a closed
InvalidSession; checked MAX advancement may return Conflict until later tracers.
Never acknowledge a write without exact1+commit. No enabled route consumes this WIP.

1. ONLY normal revoke_digest present row at1001: marker1001/rev10, all other fields
   unchanged; subsequent public restore denies. Initially unsupported absent/revoked
   may return a closed error; MAX initial checked_add may return Conflict. Do NOT
   ship terminal-MAX or cookie method before their tests. Retain exact raw RED/GREEN.
2. Add idempotent absent + repeat revoke, preserve FIRST marker/rev and encrypted
   bytes. Missing/already-revoked + failing clock still succeeds (no mutation).
3. Add MAX terminal revoke (must first fail current checked_add), revision remains
   FF8, marker set; restore denies. Also gen0/signed-boundary/MAX exact byte fixtures.
4. Empty ring `SnapshotKeyRing::new(None, vec![])`, wrong policy epoch/FP, expired
   evidence and malformed/oversized snapshot/PID do not prevent revoke. Corrupt
   gen/rev => bounded Unavailable, never false success. Reuse owned shadow-table
   fixtures, no DROP. Clock failure rolls back, no marker.
   Refined owned-fixture cases/Root-authored row comparison: 13-B3H-03-T4-PLAN.md.
5. Public revoke_cookie strict lower-hex + digest delegation, invalid/digest-replay/
   unknown no-op, no raw cookie persistence/log. Same parser used by restore; don't
   weaken its rejection taxonomy. BEFORE UPDATE suppress triggers -> Conflict,
   deferred PG COMMIT rejection -> Unavailable, no false acknowledged success.
6. Restart/lifetime and both overlapping commit orders below; full shared SQLite
   and explicit cached PG suites. Purge remains next task.

### T2 Refinement (Selected After T1 Native Readback)

Same public revoke_digest seam and approved persisted-format Inspect adapter.
Two separate sequential cycles, not bulk tests then bulk code:
- T2a sc_revoke_idempotent_absent: fresh empty store, public view with existing
  Failing clock + normal ring/policy, digest literal [0xa5;32]. Revoke returns Ok
  and table remains empty. SQLite/PG exact wrappers named
  revoke_idempotent_absent_{sqlite,pg}. Both must first fail current None branch's
  InvalidSession. GREEN changes ONLY that branch to Ok; still commits outer tx.
- T2b sc_revoke_idempotent_repeat: fresh sealed gen7/rev9 fixture, first public
  revoke at1001 (already-covered normal path), then a new public view with Failing
  clock repeats the same digest. Second call must return Ok, preserve first
  marker1001/rev10 and all other fields/ciphertext exactly; final Fixed(1100)
  restore denies InvalidSession. Separate exact wrappers
  revoke_idempotent_repeat_{sqlite,pg}. Before GREEN both adapters must fail
  current row.revoked branch's InvalidSession, not a fixture/clock error.
  GREEN changes ONLY row.revoked branch to Ok; no new snapshot/clock work.

No MAX, cookie, malformed metadata or actor implementation until their own cycles.
Use static boolean messages for encrypted/identity comparisons. Reuse test Failing,
no private-method tests or production getter. After both cycles run only the four
new cases, fmt/diffcheck. Existing T1 behavior unchanged, final full session gate
remains reserved. Correct stale module/test-suite introductory docs while here:
store has creation/restore and WIP revoke, not "does not provide revoke"; the
parent suite no longer only tests creation. No broader refactor in RED/GREEN.
Then lead full-delta/raw review followed by scoped native T2 delivery, not full
revoke or Phase13 acceptance. Evidence t2a/ and t2b/ must not overwrite T1 logs.

### T3 Refinement (Selected After T2 Native Readback)

Only new production behavior: MAX revision no longer blocks terminal revocation.
Change revoke's checked_add/Conflict to u64 saturating_add(1), NOT timestamp
saturation, generation rewrite or touch behavior. Keep exact guard/rows1/commit.
Public doc states normal revision advances, MAX remains MAX while marker is set.

Use a new test-only revoke/terminal.rs child (parent revoke.rs168L; avoid >200L).
Shared public scenario accepts literal generation/revision/expected byte arrays,
fresh sealed_fixture with only those counter fields replaced; no decrypt needed.
At1001 revoke => marker1001, expected revision, exact generation/PID/digest/times/
cipher preserved, rowcount1, subsequent public restore InvalidSession.

FIRST run ONLY gen7/revFF8/expectedFF8 terminal case SQLite+PG. Both must genuinely
RED Conflict before changing code; then minimal GREEN for those two wrappers.
Only AFTER that GREEN add counter-byte coverage, honestly GREEN-on-add for guards
that already existed in T1, not a fabricated new RED:
- generation00x8, revision00x8 -> [0,0,0,0,0,0,0,1].
- generation/revision [7f,ff,ff,ff,ff,ff,ff,ff] -> [80,0,0,0,0,0,0,0].
- generation/revision [80,0,0,0,0,0,0,0] -> [80,0,0,0,0,0,0,1].
- generationFFx8, revision[0,0,0,0,0,0,0,9] -> [0,0,0,0,0,0,0,10].

Each matrix row needs a fresh SQLite store/PG schema (PG server may be reused).
Changed generation intentionally need not match the opaque encrypted context;
revocation is handle-only, not a claim these snapshots would restore beforehand.
No expected-counter calculation reusing production/checked/saturating_add.
Static boolean identity/cipher assertions; no secret/cookie copies/getters.
Wrappers revoke_terminal_max_{sqlite,pg}, revoke_counter_bytes_{sqlite,pg}.
Native checkpoint start before code, complete only after lead full delta/raw
review. Narrow T3 cases, fmt/diffcheck only; final H3 suite remains reserved.

## Deterministic Actor Tests (No Production Hook)

Workspace Tokio currently has rt/time/sync, NOT rt-multi-thread. Add only a storage
DEV-dependency Tokio feature rt-multi-thread (same workspace version, no new crate/
download). This supports test-only bounded blocking clock, not production threads.
Use #[tokio::test(flavor="multi_thread", worker_threads=2)].

Test-only GateClock implements public Send+Sync SessionClock: first invocation
notifies tokio::Notify then blocks in Mutex<std::sync::mpsc::Receiver<()>>::recv_timeout
(10s maximum), subsequent invocations return1001. Controller owns bounded-release
sender/RAII release guard. Arc<EditStore>, owned ring/policy inside spawned actor;
all values outlive operation. No Arc-keyring clone/public pool getter.

- Touch-first: hold PUBLIC touch at first clock (row already locked). Start public
  revoke during hold. PG drive future concurrently with server wait-event observer
  (reuse owned WAITING_SELECT_SQL recipe); prove revoke clock reads0 while waiting,
  then release touch. Touch may return evidence, revoke must succeed with marker/
  final rev11. Next restore after both complete denies. SQLite drive/poll competitor
  once Pending with zero clock reads while first actor holds IMMEDIATE reservation;
  do not claim independently instrumented SQLite BUSY error from this.
- Revoke-first: hold PUBLIC revoke at its first clock with row lock. Start touch
  similarly, prove clock0 pending, release revoke. Revoke Ok/rev10, touch returns
  InvalidSession (PG may fully retry serialization), subsequent restore denies.
- No detached tasks: join both owned tasks, all waits bounded; release clock on
  cleanup. No ordinary generation replacement or invented direct SQLSTATE counts.
- Sequential/concurrent repeated revokes preserve first marker; write guard0 retried
  against fresh view, never ignored. Raw retry source proof is distinct from test
  outcome counts.

Test fixture private helpers/constants may be pub(super) ONLY under tests to reuse
golden row/current cached-PG setup. Cookie/claim/cipher comparisons use boolean
assertions with static messages instead of echoing sensitive operands.

## Restart And Enablement Limits

Existing H2 real-create/live-parent/new-child test proves cross-process reopen,
not creator exits THEN a new process, nor PG process restart. Retain those final
enablement gaps until an approved private IPC fixture proves them; no credential
argv/env/file/stdout and no new network service solely to hide the missing proof.
Second EditStore on same owned SQLite/PG DB can already prove revoked/expired
evidence stays invalid on reopen; label precisely, not full restart authentication.

Narrow per tracer, then one final changed session SQLite/PG, affected conformance/
SQL guard/fmt/default+embedded all-target clippy/lib/strict-docs/diffcheck. No OIDC/
workspace mega-suite, no model/Claude/global config/commit/push/deployment change.
Native Ralph/typedGSD/Warp evidence and earlier TDD history remain explicit gaps;
this plan does not waive them. Lead must read whole landing before next task.
