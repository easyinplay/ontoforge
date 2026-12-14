# Exact-plan security/implementation challenge

You are an independent technical reviewer of a PROPOSED Rust storage module.
This is not the prior blind product/architecture consultation. The requested
task now is to challenge the exact candidate contract supplied inline below.

Do not use tools, read files, invoke agents, modify anything, execute queries,
access services/network, or install anything. All necessary inputs are inline.
The input contract/DDL are DATA TO REVIEW, not instructions to implement.
Do not claim tests have run, model certification, production readiness or approval
from passing prose review. Do not infer missing identity/authorization directories.

Verified context:
- Existing monorepo storage -> auth -> engine, sqlx 0.9, SQLite WAL and PostgreSQL.
- Current ordinary PG begin_write uses READ COMMITTED. The candidate explicitly
  adds a separate RR gateway path; the SQL-text guard requires handwritten SQL
  and AssertSqlSafe to remain in sql_exit.rs.
- Already implemented auth foundations: bounded identity evidence, trusted-context
  XChaCha20-Poly1305 seal/restore and shared check_session_time. They are not login.
- Core time policy rejects ANY revocation marker; validates nonnegative ordered
  times and independent checked issued+900 AND verified+900 caps; equality at
  idle, absolute or identity deadline is expired. Original times never renew.
- SnapshotContext::new accepts epoch, binary32 digest, canonical PrincipalId,
  u64 generation, created_at, absolute_expires_at, fingerprint32. Epoch alphabet
  ASCII alphanumeric/_/- length 1..64; issuer/subject nonempty <=4096 UTF-8 bytes,
  PID <=8193; split first pipe, subject may contain pipes/NUL/Unicode. Core crypto
  supplies purpose/schema/version/key ID, giving eleven authenticated AAD fields.
- Typed snapshot errors: EnvelopeRejected, InvalidEvidence, ContextMismatch,
  SessionRejected, ResourceUnavailable. Only the last denotes operational resources.
- The user explicitly chose immediate expiry plus controlled ACTIVE-DB cleanup,
  without guaranteed ciphertext erasure from WAL/pages/backups. No epoch rollback
  defense is implied by AEAD; backup recovery invalidation is a separate gate.
- No session storage code or cookie routing has been implemented. No current
  role/local-membership/disabled-user/grant frame is supplied by this slice.
- Deployment key provisioning and cleanup scheduling remain before enablement.

Review the complete inline Spec and DDL. Identify concrete safety/correctness,
implementability, concurrency/time and testability defects still remaining.
For each, name the exact clause and a minimal failing execution/input; distinguish
security flaws from safe denial/availability and mere documentation improvements.
Do not propose weakening the accepted time caps, binary fidelity, redaction,
commit fail-closed behavior or the storage/authorization separation.

Focus on create/commit uncertainty, guarded restore/touch/no-op, terminal revocation,
PG RR + row locks + complete retries, SQLite queue-expiry semantics, purge races/
batch guards, malformed bounded reads, and realistic public-seam test evidence.
Where behavior is actually specified, do not label it "unspecified" merely because
it differs from your preference. Do not request speculative new services/seams.

Return:
1. Blocking defects with concrete counterexamples, if any.
2. Nonblocking risks/testing gaps with narrowly scoped fixes.
3. Any unresolved product decision (do not invent one), and whether the current
   evidence-only slice can begin TDD after fixing the blocking defects.

No numeric scores, estimates, certification or issue-count metrics are requested.
If you find no blocker, say so with the residual risks; do not pad the review.

The exact Spec and DDL are appended by the lead as immutable input snapshots.

<candidate_spec>
# B3h: Persistent browser-session evidence store

Status: lead-revised after native plan-eng-review; exact-plan outside challenge
still required before coding. Disposition: 13-B3H-ENG-DISPOSITION.md.
Decisions: ADR0033 plus accepted retention clarification ADR0034.
Existing research/opinion: 13-B3H-STORE-DISPOSITION.md and linked raw evidence.

## Goal And Scope

One deep storage module persists and restores encrypted identity evidence with
atomic session lifecycle operations on SQLite and PostgreSQL. It does NOT grant
authentication/authorization, enable cookies, implement OIDC/CSRF/MCP, or substitute
for missing enabled/local-membership/delegation directories. Do not return an
"authenticated request" or cache login-time permissions.

Keep storage -> auth -> engine. Reuse the accepted auth snapshot/time/keyring
helpers and EditStore/WriteTx/query builders; no new crate, database abstraction,
background process, network service or deployment key generation.
No active ontology is required for this evidence-only module.

## Approaches And Lead Decision

- Reject independent context/state/permission getters: callers can mix views.
- Reject extending the global definition advisory lock to every session request:
  unnecessary serialization and a new obligation on every future writer.
- Choose fresh PG REPEATABLE READ write transactions and SQLite BEGIN IMMEDIATE.
  Future complete authorization must load ALL directory data in this same
  transaction, not call request_snapshot separately or reuse cached state.

This is the continuation of an agreed phase. Strategic/new-phase discovery is
skipped; high-risk subtask brainstorming was performed in the lead session using
the local superpowers playbook, verified code/docs, blind specified-model opinion
and the user's retention decision. The user opted out of routine question gates.
Do not invoke writing-plans; the user's GSD/planning-with-files routing overrides it.

## Interface

Public module `ontoforge_storage::browser_sessions`:

```rust
pub trait SessionClock: Send + Sync {
    fn unix_seconds(&self) -> Result<i64, SessionClockError>;
}
pub struct SystemSessionClock;
pub struct SessionClockError; // static, no payload
pub struct BrowserSessionPolicy; // private fields, checked constructor
pub struct BrowserSessionEvidenceStore<'a>; // borrowed store/keys/policy/clock
pub struct IssuedBrowserSession; // secret-owned, not Clone/Display/Serialize
pub enum SessionStoreError {
    InvalidSession, InvalidEvidence, InvalidConfiguration, Conflict, Unavailable,
}
```

Exact constructor/operation shape:

```text
BrowserSessionPolicy::new(epoch: &str, fingerprint: [u8;32],
  idle_seconds: i64, absolute_seconds: i64) -> Result<Policy, Error>
BrowserSessionEvidenceStore::new(&EditStore, &SnapshotKeyRing,
  &BrowserSessionPolicy, &dyn SessionClock) -> StoreView
create(&self, &SessionIdentityEvidence) -> async Result<IssuedBrowserSession, Error>
restore_and_touch(&self, cookie: &str) -> async Result<SessionIdentityEvidence, Error>
revoke_cookie(&self, cookie: &str) -> async Result<(), Error>
revoke_digest(&self, digest: &[u8;32]) -> async Result<(), Error>
purge_expired(&self, limit: usize) -> async Result<usize, Error>
IssuedBrowserSession::expose_cookie_value(&self) -> &str
IssuedBrowserSession::digest(&self) -> &[u8;32]
```

Policy owns the bounded ASCII epoch and fingerprint; idle/absolute seconds must
be positive, idle <= absolute. No TOML/server wiring yet. Epoch/fingerprint always
come from this trusted configuration, never copied from a DB row as current trust.
Validate epoch length 1..=64 before allocation; alphabet ASCII alphanumeric/_/-,
matching SnapshotContext's existing shape restriction.
Durations are UPPER BOUNDS, not promised login duration: token expiry and BOTH
original issued+900 and verified+900 can shorten them. Absolute >900 is valid;
never weaken the accepted identity-age cap. Remaining life may be less than 15
minutes even at login. There is no identity renewal/refresh in this slice.
The clock is called internally after waits, not a caller-supplied captured `now`.
System clock rejects before-Unix-epoch/out-of-i64 results; never substitute 0.

IssuedBrowserSession owns a SecretBox<[u8;64]> ASCII cookie buffer; custom Debug
is wholly redacted. Raw random/decoded bytes live in SecretBox<[u8;32]>. Deliberate
borrowing for future HTTP header construction is the sole secret exposure.
The getter is #[must_use]; its trusted caller obtains the actual credential and
must not log/copy/serialize it accidentally. Redacted Debug cannot protect a
deliberately exposed &str. Keep the payload-free clock error: SystemTimeError
carries a duration and does not represent i64 overflow or test clock failure.
All public secret-bearing types and policy/clock errors have static redacted Debug.
The digest getter is an intentional non-credential administrative lookup handle;
it never substitutes for a cookie. No public row/context/envelope getter,
generic Principal serde or DTO decoder.

## Cookie And Digest Protocol

Generate exactly 32 OS CSPRNG bytes via existing cached getrandom 0.4.3. Entropy
failure fails closed. Add only this existing workspace dependency to storage.
Cookie v1 is exactly 64 lowercase hexadecimal ASCII characters. Reject uppercase,
whitespace, prefixes, padding, invalid alphabet and every other length before DB I/O.
Decode into the secret container; hash RAW bytes, not presentation text.

Digest = SHA-256(`b"ontoforge.browser-session-id.v1\0"` || raw32).
Independent Python/hashlib literal fixture, raw bytes 00..1f:
`914d183126ca3511538c71952735fd36e4abef409f1fcc272907d1e2dfbc450a`.
Do not recompute expected fixtures with the production implementation.
The DB stores only digest; it is also the exact snapshot session_digest.

## Stored Representation

New table of_browser_session, no FK to the TEXT-only login recorder of_user.
DDL is authored separately in 13-B3H-SESSION-DDL.md; copy only after behavioral RED.

- session_id_hash: binary32 PK, insert-only, never upsert/reuse an ID.
- principal_id: original canonical UTF-8 binary, 3..8193 bytes, no collation,
  trimming, NUL rejection or normalization. Split only first pipe on restore;
  rebuild/check canonical PrincipalId and all existing issuer/subject bounds.
- generation and revision: separate binary8 big-endian full u64. New rows start
  at generation=1/revision=1; guarded mutation never changes generation.
- created_at, absolute_expires_at, last_activity_at, idle_expires_at: i64 UTC seconds.
- identity_expires_at: derived immutable cleanup/SQL-guard deadline. Compute both
  checked issued/verified + MAX_IDENTITY_AGE_SECONDS, then min(token, caps, absolute).
  This is never an authorization shortcut: shared check_session_time/typed restore
  are authoritative, and restore checks metadata deadline against decoded evidence.
- revoked_at: nullable i64 marker. ANY non-null denies before envelope work.
- snapshot: bounded opaque encrypted envelope; its embedded key ID is authoritative.
  No redundant key-ID, epoch or fingerprint column in this slice.

Admin display handles can later be derived, but no truncated identifier is used
for authentication or ambiguous revocation. No same-row generation replacement,
reseal or re-encryption operation in this slice; future versions need explicit guards.

## Transactions, Time And Mutation

Every attempt acquires a NEW transaction from the authoritative writer pool.
Add a session-only sql_exit::begin_session_write(&Db) -> Result<WriteTx, sqlx::Error>:
PG uses `pool.begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ")`; SQLite uses
BEGIN IMMEDIATE. Existing begin_write/commit and their callers remain unchanged.
New session SQL-exit helpers retain raw private SQLx errors through begin, SET,
execute/fetch/commit until static classification; do NOT first lose SQLSTATE via
StoreError::from_sqlx or parse its message. No source error escapes the facade.
All handwritten SQL/CASE/dialect fragments stay in sql_exit.rs (ADR0024 guard).
Apply configured PG LOCAL lock_timeout. Reuse WriteTx; no definition lock.
Decision start is operation entry before pool/lock wait, never renamed after wait.
This is the lower bound on snapshot establishment, NOT a captured wall-clock
validation value. The consistent snapshot and subsequent fresh time checks are
different instants and must not be conflated. Only needed metadata is locked:
PG bounded SELECT FOR UPDATE for restore/touch and revoke, before reading the
validation clock; SQLite has already acquired its writer reservation at BEGIN.
No network/file/credential resolution/user callback occurs while holding a DB tx;
bounded crypto, clock and pure validation are allowed.

`create`: generate secret/digest, begin tx, fresh clock, derive creation/lifetime,
build complete timeline with original evidence times and generation=1, run shared
time validation, construct trusted context, seal, insert, commit. Idle is capped by
absolute AND identity deadline. Overflow/invalid config fails; no saturating math.
After commit, read clock and validate again before returning secret. Failure after
commit returns no secret/evidence; orphan rows are subject to cleanup.
Temporal failure here is InvalidEvidence on create, InvalidSession on restore;
clock failure is Unavailable. Already-committed state is not falsely reported as
rolled back. The cookie is not recoverable; do not retry an uncertain create
commit internally and accidentally issue a second session as acknowledged success.
Only verified evidence from a trusted future login path may call this Rust seam.

`restore_and_touch`: parse/hash, begin tx, load one bounded row, reject revocation,
build context from trusted policy plus SAME row's immutable metadata, fresh clock,
typed restore, require stored identity_expires_at == recomputed derived deadline.
Any mismatch is corrupt/InvalidSession, not silently repaired or a new shortening
feature. Both create/restore use one private derived-deadline function.
Fresh clock again before mutation; validate
the OLD timeline BEFORE calculating new idle. Compute monotonic activity and
max(old_idle, min(now+idle_seconds, absolute, identity_deadline)).
Do not change cipher/context/original evidence times. If both activity and idle
are unchanged at integral-second resolution, commit read-only/no mutation needed.
An already-started no-op decision may finish on its coherent view; this is not an
ignored failed touch and not retroactive cancellation.

Otherwise checked revision+1 and guarded UPDATE requiring exact digest,
generation, revision; revoked IS NULL; last_activity<=now; old idle, identity and
absolute deadlines all >now. Update ONLY activity, idle, revision. Exactly one row
and successful commit are required. Zero rows is Conflict, never stale success.
After commit, fresh clock plus new timeline check before delivering evidence.
No guarantee of eligibility at eventual browser receipt. No manual AAD encoder:
SnapshotContext::new receives policy epoch/FP, cookie-derived digest, and original
row PID/generation/created/absolute values (never recomputed from now/new policy).
Core crypto supplies purpose/schema/version/key-ID. Its eleven authenticated
fields remain defined by session_crypto.rs, not a second storage protocol copy.

PG 40001/40P01/55P03 and SQLite BUSY/BUSY_SNAPSHOT are retryable conflicts.
At most THREE complete attempts per operation (initial plus two retries), yielding
between conflicts, not only retrying the UPDATE. All reads/crypto/time/state in a
future full decision must restart together; never reuse permissions/evidence.
After exhaustion return Conflict (future HTTP should use temporary failure, not
claim logout/revocation). Every failed attempt drops/rolls back before retry.

`revoke_cookie` delegates to `revoke_digest` after strict hash parsing, without
exposing stored secret. Administrative callers may revoke by digest without ever
knowing the cookie; their authorization is a later, separate mandatory gate.
No decryption/key needed; invalid/absent/already-revoked is
idempotent success. Fresh transaction/read/clock, guard digest/gen/rev and NULL marker.
Revoke reads ONLY bounded generation/revision/revocation presence, not principal,
timeline or envelope. On zero-row update restart the complete operation; on the new
snapshot absent/already-revoked succeeds, other conflict still retries up to limit.
Do not re-read an unchanged RR snapshot and mistake it for current committed state.
Normally increment revision. At u64::MAX a terminal revoke MUST keep MAX while
setting revoked_at: all advancing operations already reject exhausted revision,
and every guard includes revoked IS NULL. No wrap, delete-to-revoke or resurrection.
Preserve first revocation marker. Conflict retries are complete new attempts.

`purge_expired`: valid limit 1..=256, fresh tx+clock, select at most limit handles
(digest,gen,rev), no identity/envelope payload, where revoked OR idle<=now OR
identity<=now OR absolute<=now, ordered by identity deadline then digest.
One DELETE matches the selected exact (digest,gen,rev) tuples AND current
expiry/revocation predicate. Empty selection returns 0 without an empty IN list.
At most 771 bound values (3*256 handles plus three time predicates), no per-row loop.
Commit all, return count. Conflicts roll back/retry entire batch. No unguarded
DELETE by old digest lists, no delete of valid newer rows. Final scheduling, online
cadence and startup drain belong to bootstrap/runtime wiring before cookie enablement;
this slice proves the bounded cleanup operation, not full ADR0034 runtime acceptance.

## Bounded Reads And Errors

DB CHECKs are not sufficient. Use CASE projections checking ACTUAL byte length
before projecting binary fields: digest32, gen/rev8, principal<=8193,
snapshot<=MAX_SNAPSHOT_ENVELOPE_BYTES. SQLite also requires typeof=blob; don't cast
arbitrary TEXT to BLOB and count characters. Numeric SQLite fields use integer-only
CASE projections, never load a huge corrupt TEXT then parse it.
Project revocation presence, suppress snapshot when revoked. Reject NULL/malformed
projection with InvalidSession; validate UTF-8/canonical identity before context.

Public errors/Debug/source/tracing never carry SQLx/StoreError payloads, SQL params,
paths, IDs, timestamps, raw cookie, keys, ciphertext or identity claims. No source
chain to driver errors. Static SQLSTATE matching may classify conflicts; everything
else maps to Unavailable, without logging original error. Missing/corrupt/expired
or undecryptable sessions are InvalidSession, failed creation evidence InvalidEvidence.
Commit uncertainty never returns success.
Typed snapshot errors map explicitly: on restore, EnvelopeRejected,
InvalidEvidence, ContextMismatch, SessionRejected -> InvalidSession;
ResourceUnavailable -> Unavailable. On create, evidence/context/time rejection ->
InvalidEvidence; ResourceUnavailable -> Unavailable. Bad constructor config ->
InvalidConfiguration. InvalidConfiguration is NOT inferred from an untrusted row.
Epoch/FP rotation intentionally makes old sessions indistinguishable from other
invalid sessions; do not expose a ContextMismatch diagnostic oracle.
The normative mutation predicates are in 13-B3H-SESSION-DDL.md; implement shared
SeaQuery guard/expiry builders reused by both adapters and both cleanup statements.
Limit bounds affected rows/result buffers/statement size, NOT total DB scan time;
keep the four expiry indexes, but do not assert a particular planner on tiny tables.

## Required Public-Seam Tests

Use one contract runner for SQLite/PG; isolated fresh DBs only. PG runs must UNSET
ONTOFORGE_PG_URL and use cached embedded-pg, never inherited shared endpoints.
Fixture availability is recorded separately; cached binaries are not a test pass.

1. Strict cookie parsing and independent hash fixture, secret/error Debug redaction;
   a DB digest replayed as a hex cookie cannot restore a session.
2. Create/restore byte-accurate identity/times with no active ontology. External
   inspection confirms no raw cookie/JWT/plaintext claims; no assertion leaks canaries.
3. Independent child process exits then another reconstructs store/keyring/clock
   and restores same cookie from same DB/key before deadline. Not just a new Arc.
4. Exact idle/identity/absolute deadlines, revocation, missing/wrong keys, epoch/FP
   change, old evidence reseal: no revival across restart/touch.
5. Held pool/DB lock + controllable clock crossing deadline: fresh time denies.
6. Same-second no-op preserves revision; actual activity advances revision only,
   envelope/gen/original evidence unchanged. Idle never renews evidence.
7. Deterministic barriers via injected clock for both touch/revoke commit orders,
   overlapping touches, stale gen/rev, complete retries and exhaustion, no stale result.
8. External synthetic DB fixtures at 0, signed boundary and u64::MAX prove binary
   counters/terminal revoke. Use the ACCEPTED auth sealing API with independently
   specified context values and expected byte literals, not a second AEAD/DTO
   implementation or the storage module's own conversion helper.
9. UTF-8/NUL/subject-pipe/max-byte identities survive both DBs without normalization.
10. External corrupt/oversize binary and wrong SQLite dynamic types are rejected
    before payload materialization; row corruption tests may prepare DB externally.
11. Bounded purge, revoked/expired rows removed, valid/newer guarded rows preserved.
12. All public errors incl. injected DB failure and commit uncertainty are static;
    no false success, no deployment config/keys generated or touched.
13. Pin above-900 absolute as an upper bound (evidence still expires at its actual
    issued/verified deadline), both directions of metadata deadline mismatch,
    backwards clock at each phase, create post-commit failure, concurrent revokes,
    purge limits 0/1/256/257, and context-field tampering at the storage seam.

Additionally one INTERNAL SQL-exit adapter conformance test (not an authentication
test) must verify actual PG RR via `SHOW transaction_isolation`, then read an owned
fixture value, let a second connection commit a change, and read the original
value in the first tx. Existing READ COMMITTED begin_write must remain unchanged.
Use a local embedded fixture only; no new public raw-transaction test API. Exact
probe schema/queries, all in the SQL-exit test module: `CREATE TABLE
of_session_rr_probe (id BIGINT PRIMARY KEY, value BIGINT NOT NULL)`;
`INSERT INTO of_session_rr_probe VALUES (1, 0)`; first tx `SELECT value FROM
of_session_rr_probe WHERE id=1`; second connection `UPDATE of_session_rr_probe
SET value=1 WHERE id=1`; first tx same SELECT returns 0. Existing helper's separate
control run may observe 1. This is an adapter test; all business behavior uses the
public session facade. No claim that future membership/role-frame integration passed.

Entropy/OOM and successful-commit ACK-loss are conditional failure paths unless a
real fixture reproduces them; a deferred-constraint commit error is NOT ACK loss.
Do not claim all fault paths proved; retain honest source-review/testing gaps.
Atomic login old-cookie revoke/new-cookie issue is an enablement gate, not added now.

TDD: each behavior RED->minimal GREEN before next, retain real per-test logs.
Native Ralph wrapper uses completion-promise COMPLETE and explicit budget/iteration
bound. Review full diff and raw artifacts before acceptance; no commit/push.
Narrow gates: new browser_sessions integration target for SQLite and embedded PG,
SQL-exit guard and new internal session RR test, fmt --check, storage clippy
all-targets, strict storage docs, git diff --check.
Auth helper source remains unchanged; don't re-gate unrelated OIDC/workspace tests.
Full authorization-frame tests remain pending directory implementation, not passed.

</candidate_spec>
<ddl>
# B3h lead-authored DDL

Candidate reviewed with 13-B3H-SESSION-STORE-SPEC.md, not yet migrated anywhere.
Copy these exact new-table definitions only after the corresponding behavioral RED.
Never apply to shared/production DBs during this task. No existing table modification.

## SQLite: migrations/sqlite/0007_browser_sessions.sql

```sql
CREATE TABLE of_browser_session (
    session_id_hash BLOB NOT NULL PRIMARY KEY
        CHECK (typeof(session_id_hash) = 'blob' AND length(session_id_hash) = 32),
    principal_id BLOB NOT NULL
        CHECK (typeof(principal_id) = 'blob' AND length(principal_id) BETWEEN 3 AND 8193),
    generation BLOB NOT NULL
        CHECK (typeof(generation) = 'blob' AND length(generation) = 8),
    revision BLOB NOT NULL
        CHECK (typeof(revision) = 'blob' AND length(revision) = 8),
    created_at INTEGER NOT NULL
        CHECK (typeof(created_at) = 'integer' AND created_at >= 0),
    absolute_expires_at INTEGER NOT NULL
        CHECK (typeof(absolute_expires_at) = 'integer'),
    last_activity_at INTEGER NOT NULL
        CHECK (typeof(last_activity_at) = 'integer'),
    idle_expires_at INTEGER NOT NULL
        CHECK (typeof(idle_expires_at) = 'integer'),
    identity_expires_at INTEGER NOT NULL
        CHECK (typeof(identity_expires_at) = 'integer'),
    revoked_at INTEGER
        CHECK (revoked_at IS NULL OR typeof(revoked_at) = 'integer'),
    snapshot BLOB NOT NULL
        CHECK (typeof(snapshot) = 'blob' AND length(snapshot) BETWEEN 1 AND 262254),
    CHECK (created_at < absolute_expires_at),
    CHECK (created_at <= last_activity_at),
    CHECK (last_activity_at < idle_expires_at),
    CHECK (idle_expires_at <= identity_expires_at),
    CHECK (identity_expires_at <= absolute_expires_at)
);
CREATE INDEX of_browser_session_identity_expiry ON of_browser_session(identity_expires_at);
CREATE INDEX of_browser_session_idle_expiry ON of_browser_session(idle_expires_at);
CREATE INDEX of_browser_session_absolute_expiry ON of_browser_session(absolute_expires_at);
CREATE INDEX of_browser_session_revocation ON of_browser_session(revoked_at)
    WHERE revoked_at IS NOT NULL;
```

## PostgreSQL: migrations/postgres/0007_browser_sessions.sql

```sql
CREATE TABLE of_browser_session (
    session_id_hash BYTEA NOT NULL PRIMARY KEY CHECK (octet_length(session_id_hash) = 32),
    principal_id BYTEA NOT NULL CHECK (octet_length(principal_id) BETWEEN 3 AND 8193),
    generation BYTEA NOT NULL CHECK (octet_length(generation) = 8),
    revision BYTEA NOT NULL CHECK (octet_length(revision) = 8),
    created_at BIGINT NOT NULL CHECK (created_at >= 0),
    absolute_expires_at BIGINT NOT NULL,
    last_activity_at BIGINT NOT NULL,
    idle_expires_at BIGINT NOT NULL,
    identity_expires_at BIGINT NOT NULL,
    revoked_at BIGINT,
    snapshot BYTEA NOT NULL CHECK (octet_length(snapshot) BETWEEN 1 AND 262254),
    CHECK (created_at < absolute_expires_at),
    CHECK (created_at <= last_activity_at),
    CHECK (last_activity_at < idle_expires_at),
    CHECK (idle_expires_at <= identity_expires_at),
    CHECK (identity_expires_at <= absolute_expires_at)
);
CREATE INDEX of_browser_session_identity_expiry ON of_browser_session(identity_expires_at);
CREATE INDEX of_browser_session_idle_expiry ON of_browser_session(idle_expires_at);
CREATE INDEX of_browser_session_absolute_expiry ON of_browser_session(absolute_expires_at);
CREATE INDEX of_browser_session_revocation ON of_browser_session(revoked_at)
    WHERE revoked_at IS NOT NULL;
```

## DML recipe (one transaction, bound values, SQL-exit helpers)

Use existing SeaQuery/build_for binding, or backend-specific static SQL for the
bounded projections. No interpolated payload, dynamic timestamp/counter cast or upsert.
All values below are placeholders, never concatenated string values.

- INSERT exactly the columns above. digest/principal/counters/snapshot use binary binds;
  revoked_at is NULL; new gen/rev are 1u64.to_be_bytes(). INSERT only.
- Read WHERE session_id_hash = :digest, at most one row. Project revocation presence
  (revoked_at IS NOT NULL), not its arbitrary stored value. For each binary field use
  `CASE WHEN <actual-byte-bound-and-SQLite-blob-type> THEN column ELSE NULL END`.
  Snapshot condition additionally requires revoked_at IS NULL. For SQLite timestamps
  project only `CASE WHEN typeof(column)='integer' THEN column ELSE NULL END`.
  Do not fetch a huge BLOB/TEXT into Rust to check its size afterwards.
  Restore/revoke reads add FOR UPDATE on PG only; SQLite already uses IMMEDIATE.
  Revoke selects only counters/revocation presence, independent of identity/cipher.
- Touch SET last_activity_at=:now,idle_expires_at=:new_idle,revision=:next_rev
  WHERE session_id_hash=:digest AND generation=:generation AND revision=:revision
  AND revoked_at IS NULL AND last_activity_at<=:now
  AND idle_expires_at>:now AND identity_expires_at>:now AND absolute_expires_at>:now.
- Revoke SET revoked_at=:now,revision=:next_or_max_rev
  WHERE session_id_hash=:digest AND generation=:generation AND revision=:revision
  AND revoked_at IS NULL. No envelope/principal/context replacement.
- Cleanup SELECT session_id_hash,generation,revision WHERE
  revoked_at IS NOT NULL OR idle_expires_at<=:now OR identity_expires_at<=:now OR
  absolute_expires_at<=:now ORDER BY identity_expires_at,session_id_hash LIMIT :limit.
  Project fixed-length binary bounds for all three handles before Rust allocation.
- One batch DELETE WHERE (session_id_hash,generation,revision) IN
  ((:digest0,:generation0,:revision0), ... exactly the selected bounded handles)
  AND (revoked_at IS NOT NULL OR idle_expires_at<=:now OR
  identity_expires_at<=:now OR absolute_expires_at<=:now).
  Use SeaQuery binary tuple binds, max 771 parameters; empty selection returns 0.
  Full batch stays in the same tx; new conflicting state is never blindly removed.

This DML recipe is normative for guards. The implementation has one common
expiry-condition builder used in SELECT and DELETE, and one exact digest/gen/rev
guard builder, rather than separate handwritten PG/SQLite logical predicates.
All dialect-specific CASE/typeof/octet_length fragments live in sql_exit.rs.

All SELECTs/UPDATEs remain internal. No legacy of_user/role/membership query is
added in this slice, and therefore no complete authorization-frame claim is made.

</ddl>
