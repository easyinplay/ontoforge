# B3h: Persistent browser-session evidence store

Status: FROZEN for evidence-only TDD after native eng adjudication and exact-plan
GPT-6.1 Sol challenge. Disposition: 13-B3H-ENG-DISPOSITION.md.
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
time validation, construct trusted context, seal, insert exactly ONE row, commit.
Zero/multiple affected rows is Unavailable and rolls back, never issued success.
Idle is capped by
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
After commit, fresh clock plus new timeline check before delivering evidence,
on BOTH the no-op and mutating branches.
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
Here invalid cookie syntax is an early no-op; absent/already-marked rows need no
clock. Corrupt bounded gen/rev on an UNREVOKED row instead yields Unavailable
(no false acknowledgment; operator repair), while ANY non-NULL existing marker
wins and is preserved. A required write's clock error/negative sample is
Unavailable; no lifetime check may prevent marking an expired session.
Revoke reads ONLY bounded generation/revision/revocation presence, not principal,
timeline or envelope. On zero-row update restart the complete operation; on the new
snapshot absent/already-revoked succeeds, other conflict still retries up to limit.
More than one affected row is Unavailable with rollback, not a valid multi-revoke.
All successful branches require acknowledged commit; no postcommit evidence/time
validation is needed because revoke returns neither credential nor evidence.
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
An externally corrupted selected handle (e.g. seven-byte revision) yields bounded
Unavailable before deletion; it may stall later batches ordered behind it. Do not
silently skip it and claim cleanup complete. Operator repair remains necessary.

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
For EVERY operation, error does NOT imply rollback/no mutation: commit may have
succeeded, or a post-commit clock check failed. Purge counts describe ONLY an
acknowledged successful invocation, not cumulative deletions across unknown outcomes.
Checked config-duration addition overflow is InvalidConfiguration.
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
   inspection confirms no raw cookie/JWT/plaintext group/attribute values; principal
   ID is intentionally clear context metadata per ADR0033, not a secret snapshot.
3. Independent child process exits then another reconstructs store/keyring/clock
   and restores same cookie from same DB/key before deadline. Not just a new Arc.
4. Exact idle/identity/absolute deadlines, revocation, missing/wrong keys, epoch/FP
   change, old evidence reseal: no revival across restart/touch.
5. Held pool/DB lock + controllable clock crossing deadline: fresh time denies.
6. Same-second no-op preserves revision; actual activity advances revision only,
   envelope/gen/original evidence unchanged. Idle never renews evidence.
7. Deterministic barriers via injected clock for both touch/revoke commit orders,
   overlapping touches, stale gen/rev, complete retries and exhaustion, no stale result.
   Touch that establishes its view first MAY finish after a later revoke commits;
   the next decision MUST deny. Revoke committed before the touch view MUST deny.
   Do not manufacture normal same-row generation replacement (there is no such
   operation); externally forced stale fixtures and ordinary contention are distinct.
8. External synthetic DB fixtures at 0, signed boundary and u64::MAX prove binary
   counters/terminal revoke. Use the ACCEPTED auth sealing API with independently
   specified context values and expected byte literals, not a second AEAD/DTO
   implementation or the storage module's own conversion helper.
9. UTF-8/NUL/subject-pipe/max-byte identities survive both DBs without normalization.
10. External corrupt/oversize binary and wrong SQLite dynamic types are rejected
    before payload materialization; row corruption tests may prepare DB externally.
    Error assertions alone do NOT prove this: inspect the actual SQL projections
    too. The claim is no oversized driver RESULT payload, not bounded DB engine
    sort/scan/comparison memory. Include the corrupt-cleanup-handle stall case.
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
