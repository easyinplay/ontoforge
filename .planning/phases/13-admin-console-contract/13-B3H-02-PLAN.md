# B3h2: restore and guarded touch

Status: SELECTED for implementation, after H1 functional diff/evidence/peer review.
Parent Spec/DDL and ADR0033/0034 are authoritative. No new architecture round,
strategic/phase discovery or alternate Interface: this continues the frozen module.
13-B3H-02-SKETCH.md is superseded by this task plan, not another authority.

## Interface And Locality

Add only `restore_and_touch(&self, cookie: &str)` returning
`async Result<SessionIdentityEvidence, SessionStoreError>`.
No authentication, permissions, login/cookies, revoke/purge or deployment wiring.
Keep a private `browser_sessions/restore.rs` submodule; no public getter/test hook.
Use existing writer tx/error classifier, crypto and clock, not a new DB abstraction.
SQL-exit owns all handwritten dialect/CASE SQL and private bounded row projection.
The public facade and approved durable format inspection remain the test Seams;
internal SQL-exit Adapter conformance may set up pool contention, not assert private
business methods. No production raw-pool exposure or facade-only mocks.

## Settled Protocol

1. Parse strict ASCII lower-hex64 before DB I/O; use SecretBox raw32, compute the
   existing domain digest, drop decoded bytes before transaction work.
2. Whole-attempt retry max3, same classification as H1. Begin writer transaction
   and PG LOCAL lock timeout. Bound/lock one row, then read the validation clock.
   Decision start remains OPERATION ENTRY, not this clock (parent Spec distinction).
3. Revocation presence rejects before parsing/decrypting snapshot. Parse bounded
   UTF-8/canonical PID by FIRST pipe, full binary8 BE generation/revision, integer
   metadata; recheck DDL time relationships. SnapshotContext uses current policy
   epoch/FP plus same row's original PID/gen/created/absolute and cookie digest.
4. Typed auth restore using original mutable state and fresh now1. Derive identity
   deadline via ONE private pure helper shared with create:
   `derived_identity_deadline(IdentityEvidenceTimes, absolute: i64) -> Result<i64, ()>`
   (type is already in auth::session_identity); checked iat+900 and verified+900,
   min with token/absolute. Restore requires cached deadline EXACT equality,
   never <= or a shortening feature. Failure maps InvalidSession on restore.
5. Read fresh now2 after crypto; require now2>=now1 and validate OLD timeline first.
   Regressing samples deny InvalidSession, failed clock Unavailable.
   Checked now2+idle config overflow is InvalidConfiguration.
   New activity=max(old,now2), idle=max(old,min(now2+idle,original absolute,identity)).
6. If activity/idle unchanged, commit no-op without revision advancement.
   Otherwise checked revision+1; MAX required advance returns Conflict, no wrap/
   evidence. Normal conflict loop may retry up to3; MAX no-op remains possible.
   Guard update exactly as parent DML: digest/gen/rev equality, NULL revocation,
   last_activity<=now2 and old idle/identity/absolute all>now2. ONLY three mutable
   columns change; affected rows must be exactly1, zero is Conflict.
7. Commit error is Unavailable (not retried). BOTH no-op/mutation read fresh now3,
   require now3>=now2 and validate RESULTING timeline before delivering evidence.
   Later failure may leave committed touch, not a proven rollback.
8. Typed snapshot mapping on restore: EnvelopeRejected/SessionRejected/
   InvalidEvidence/ContextMismatch -> InvalidSession; ResourceUnavailable ->
   Unavailable. The parent Spec is normative; row content cannot diagnose trusted
   configuration. An earlier version of THIS plan misstated these two categories;
   lead correction/evidence is tracked in 13-B3H-02-REVIEW.md.
   Missing active sealing key alone must NOT prevent old-key restoration.
9. Every retry gets a new row/crypto/time view; no reuse of decoded evidence.
   No callback except the injected trusted clock, bounded crypto/pure validation.

## SQL Projection Contract

Private sql_exit `load_session_for_update(tx, digest)` returns at most one
private `BoundedSessionRow`: principal/generation/revision/snapshot are
Option<Vec<u8>>, the five non-nullable time columns are Option<i64>, revoked is bool
(revoked_at itself is never materialized).
Do not project/allocate an unbounded native driver field then check its size.
Native try_get errors remain private SQLx errors; projected NULL means corrupt row.
The lookup digest is already trusted binary32, so it need not be re-materialized.

SQLite SELECT (bind ?1 to raw digest; IMMEDIATE already reserves the writer):

```sql
SELECT
 CASE WHEN typeof(principal_id)='blob' AND length(principal_id) BETWEEN 3 AND 8193
      THEN principal_id ELSE NULL END AS principal_id,
 CASE WHEN typeof(generation)='blob' AND length(generation)=8
      THEN generation ELSE NULL END AS generation,
 CASE WHEN typeof(revision)='blob' AND length(revision)=8
      THEN revision ELSE NULL END AS revision,
 CASE WHEN typeof(created_at)='integer' THEN created_at ELSE NULL END AS created_at,
 CASE WHEN typeof(absolute_expires_at)='integer'
      THEN absolute_expires_at ELSE NULL END AS absolute_expires_at,
 CASE WHEN typeof(last_activity_at)='integer'
      THEN last_activity_at ELSE NULL END AS last_activity_at,
 CASE WHEN typeof(idle_expires_at)='integer'
      THEN idle_expires_at ELSE NULL END AS idle_expires_at,
 CASE WHEN typeof(identity_expires_at)='integer'
      THEN identity_expires_at ELSE NULL END AS identity_expires_at,
 revoked_at IS NOT NULL AS revoked,
 CASE WHEN revoked_at IS NULL AND typeof(snapshot)='blob'
           AND length(snapshot) BETWEEN 1 AND 262254
      THEN snapshot ELSE NULL END AS snapshot
FROM of_browser_session WHERE session_id_hash=?1 LIMIT 1
```

PostgreSQL SELECT is the same projection except: replace blob/length CASE guards
with octet_length only (BYTEA schema types); select BIGINT time columns directly;
bind $1; append `FOR UPDATE` AFTER `LIMIT 1`. No cast-to-text/bytea fallback.
Build guarded UPDATE using the existing SeaQuery/execute_session path, not new
unsafe literal SQL in the facade.

## Fixture And TDD Order

One new behavior, behavioral RED, minimal implementation, raw GREEN, then next.
Do not preimplement touch/final-recheck before its tracer. Already-accepted auth
helper rejection cases may be green-on-add; label honestly, never manufacture RED.
Keep raw stdout/stderr/exit per cycle, not only narrative. No value-echo assertions.
Reuse the H1 shared Inspect/StoredSession and fresh SQLite/PG fixture pattern.

1. External known-cookie fixture, raw00..1f, cookie literal
   `000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f`.
   Digest literal from existing frozen Python fixture:
   `914d183126ca3511538c71952735fd36e4abef409f1fcc272907d1e2dfbc450a`.
   Use accepted auth seal helper with explicit ctx, not production create/parser
   to construct expectations. Times/metadata same H1, gen7/rev9 literal BE bytes.
   Restore at1000 returns exact evidence and leaves bytes/times/revision unchanged.
2. No-op final-clock boundary (sequence1000,1000,1300: idle reached), and clock
   error; errors deliver no evidence, row unchanged. Add final-check implementation
   only after genuine failure. Test backwards sampled time separately.
3. Touch at1001: last1001/idle1301/revision10; gen7/envelope/created/absolute/
   identity/original evidence unchanged. Repeated touch chain clamps idle at1800;
   don't claim final denial alone independently isolates idle vs identity.
4. Old idle at1300 rejects before renewal even though now+idle would be later.
   MAX revision no-op succeeds, advance fails Conflict, unchanged MAX. Cover
   complete u64 representation with valid generation and revision fixtures.
5. Invalid cookies/unknown digest/digest-as-cookie replay; current epoch/FP/
   wrong or missing key/AAD swap/mismatched cached deadlines fail closed.
   Retained decrypt key with NO active key succeeds. Unicode/NUL/pipe plus maximum
   issuer4096+subject4096 => PID8193 survives both Adapters.
6. External corrupt bytes and SQLite wrong dynamic types. Each owned fixture may
   first relax its table without losing old data using these exact statements:
   `ALTER TABLE of_browser_session RENAME TO of_browser_session_fixture_original`
   then `CREATE TABLE of_browser_session AS SELECT * FROM of_browser_session_fixture_original`.
   Do this BEFORE first restore (prepared-name ambiguity avoided); demonstrate
   valid row restores, then mutate ONE field. Never touch shared/prod schema.
   Oversize principal/snapshot, wrong 7/9-byte counters, invalid UTF-8/timelines,
   SQLite TEXT instead of blob/integer reject without usable evidence.
   Public failure alone is NOT proof of no driver allocation: lead must also
   inspect exact CASE projection. No allocator/OOM-proof claim.
7. Fresh-process SQLite restore: reuse one test function as child entry via a
   nonsecret env marker/path and current_exe --exact filter. Parent owns real
   create cookie and sends only through piped stdin; child reads exact64 into
   SecretBox, reopens same DB with same provisioned fixture key/policy, restores.
   No cookie in argv/env/file/stdout/assertions, no subprocess output forwarding.
   PG fresh EditStore instance on same owned schema separately. Don't claim OS
   power-loss, parent-process termination or real deployment key wiring.
8. Concurrency oracles below. Must report actual reachable outcomes, not simulated
   ACK-loss or same-row generation replacement as ordinary session concurrency.

## Deterministic Queue And Retry Oracles

- SQLite held-pool fixture in SQL-exit's test-only Adapter conformance module
  (SQL guard forbids handwritten SQL elsewhere under src). Own store, borrow
  existing internal pool only for setup, hold ALL max connections. Pin/poll the
  PUBLIC restore future once: acquisition is definitively Pending, injected clock
  reads must still be0. Advance synthetic clock past old idle, release leases,
  await InvalidSession and unchanged row. This tests public behavior, adds no
  production getter/hook and uses no sleep as proof of a blocked writer.
- PG held-row: side tx executes
  `SELECT 1 FROM of_browser_session WHERE session_id_hash=$1 FOR UPDATE`.
  Drive public restore concurrently with controller using join!, not detached task.
  Controller polls this exact query on a separate connection, bounded timeout:
  `SELECT EXISTS (SELECT 1 FROM pg_stat_activity WHERE datname=current_database()
   AND pid<>pg_backend_pid() AND state='active' AND wait_event_type='Lock'
   AND query ILIKE 'SELECT%')`.
  Dedicated owned PG suite has exactly one waiting SELECT; no table-name/FOR UPDATE
  substring filter (projection query may exceed query text tracking limit).
  Once server proves blocked, injected clock count must be0. Advance to1300,
  commit blocker: restore rejects old idle, row unchanged.
- PG full retry: same blocked RR SELECT, but blocker performs exactly
  `UPDATE of_browser_session SET last_activity_at=1001,idle_expires_at=1301,
   revision=$2 WHERE session_id_hash=$1` with literal BE revision10, then commits.
  Set clock1002 before release. RR SELECT conflicts, whole retry sees new row,
  successful public result must leave last1002/idle1302/revision11, same generation/
  envelope. No 7->new-generation mutation. This is actual touch-like contention.
- Exhaustion: hold row beyond configured lock_timeout for all3 attempts; after
  bounded Conflict, release it and prove unchanged row. No clock/evidence reuse.
- PG deferred COMMIT rejection may use only this owned-fixture recipe:
  `CREATE FUNCTION reject_touch_commit() RETURNS TRIGGER LANGUAGE plpgsql AS
   $$ BEGIN RAISE EXCEPTION 'fixture commit rejected'; END $$`
  then `CREATE CONSTRAINT TRIGGER reject_touch_commit AFTER UPDATE ON
   of_browser_session DEFERRABLE INITIALLY DEFERRED FOR EACH ROW
   EXECUTE FUNCTION reject_touch_commit()`.
  Expect Unavailable/no evidence and unchanged row. This is real deferred server
  rejection, NOT successful-commit ACK loss. An already-green inherited error
  mapping is labelled green-on-add, not a fabricated new RED.

## Gate And Report

Only changed storage targets, offline/unset inherited ONTOFORGE_PG_URL, cached PG.
Per tracer narrow tests, then one final public session target SQLite + explicit PG
ignored suite, new queue conformance target, SQL guard, fmt, storage clippy all
targets, lib check, strict docs and diffcheck. No OIDC/workspace mega-suite rerun.
No commit/push, no global settings, no downloads or Claude/model launch.
No fake Ralph/typed-GSD proof or COMPLETE. Existing workflow gaps remain explicit.
Return full changed-file diff/paths, raw ledger, reachable failure-path matrix and
remaining conditional gaps. Lead reviews the whole landing before next dispatch.
