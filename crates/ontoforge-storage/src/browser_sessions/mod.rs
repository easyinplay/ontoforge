//! Durable browser-session identity evidence store (ADR-0033, ADR-0034).
//!
//! This module persists sealed identity evidence rows for browser sessions on
//! the edit store. It is evidence storage only: it grants no authentication or
//! authorization and enables no cookie route. Session lifecycle storage
//! primitives exist for create, restore, revocation via digest or canonical
//! cookie, and bounded expiry cleanup; full session integration, OIDC, CSRF, MCP and
//! login are not provided. Creation accepts a validated console ID token or,
//! via the low-level `create` interface, independently verified evidence.

mod cookie;
mod decision;
mod policy;
pub mod purge;
mod restore;
mod revoke;

use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use ontoforge_auth::PrincipalId;
use ontoforge_auth::console_id_token::ValidatedIdToken;
use ontoforge_auth::session::{MAX_IDENTITY_AGE_SECONDS, SessionTimeline, check_session_time};
use ontoforge_auth::session_crypto::SnapshotContext;
use ontoforge_auth::session_identity::{IdentityEvidenceTimes, SessionIdentityEvidence};
use ontoforge_auth::session_keys::SnapshotKeyRing;
use ontoforge_auth::session_snapshot::{IdentitySnapshotError, seal_identity_snapshot};
use secrecy::{ExposeSecret, ExposeSecretMut, SecretBox};
use sha2::{Digest, Sha256};

use cookie::digest_from_cookie;

use crate::sql_exit;
use crate::store::EditStore;

/// Wall-clock source for session lifecycle decisions.
///
/// Implementations are called fresh after pool/lock waits; a captured caller
/// `now` is never substituted for an internal read.
pub trait SessionClock: Send + Sync {
    /// Current Unix time in integral seconds.
    ///
    /// # Errors
    /// [`SessionClockError`] on any failure; no payload is carried.
    fn unix_seconds(&self) -> Result<i64, SessionClockError>;
}

/// The operating system wall clock, rejecting pre-epoch and out-of-`i64`
/// results rather than substituting zero.
pub struct SystemSessionClock;

impl SessionClock for SystemSessionClock {
    fn unix_seconds(&self) -> Result<i64, SessionClockError> {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| SessionClockError)?
            .as_secs();
        i64::try_from(secs).map_err(|_| SessionClockError)
    }
}

impl fmt::Debug for SystemSessionClock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SystemSessionClock")
    }
}

/// Clock failure: closed, static, never carrying a duration or source.
#[derive(Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("session clock failed")]
pub struct SessionClockError;

impl fmt::Debug for SessionClockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SessionClockError([redacted])")
    }
}

/// Errors of the durable session evidence store. Closed, static, never
/// carrying driver errors, identity values, timestamps or payloads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SessionStoreError {
    /// A stored session is absent, malformed, revoked or expired.
    #[error("session is not usable")]
    InvalidSession,
    /// Supplied identity evidence is unusable for creation.
    #[error("identity evidence is not acceptable")]
    InvalidEvidence,
    /// Trusted policy configuration is invalid or cannot be applied.
    #[error("session configuration is invalid")]
    InvalidConfiguration,
    /// A retryable write conflict occurred and retries are exhausted.
    #[error("session store conflict")]
    Conflict,
    /// The store, clock, key material or entropy source is unavailable.
    #[error("session store is unavailable")]
    Unavailable,
    /// The principal's account record carries a committed nonnull
    /// `disabled_at`: validated-token issuance denies before any session row
    /// or bookkeeping mutation commits. Never constructed by the raw
    /// [`BrowserSessionEvidenceStore::create`] path — the raw path has no
    /// disabled concept. Carries no principal, timestamp or detail.
    #[error("principal is disabled")]
    PrincipalDisabled,
}

/// Trusted session policy: deployment epoch, policy fingerprint and the
/// upper-bound idle/absolute durations.
///
/// Durations are UPPER BOUNDS, not promised login length: token expiry and
/// the original issued/verified `+ 900` caps can end a session earlier.
/// There is no identity renewal in this slice.
#[derive(PartialEq, Eq)]
pub struct BrowserSessionPolicy {
    epoch: String,
    fingerprint: [u8; 32],
    idle_seconds: i64,
    absolute_seconds: i64,
}

impl BrowserSessionPolicy {
    /// Builds a checked policy. Epoch is bounded ASCII `[A-Za-z0-9_-]` of
    /// length 1..=64, matching [`SnapshotContext`]'s shape restriction;
    /// durations must be positive with `idle <= absolute`.
    ///
    /// # Errors
    /// [`SessionStoreError::InvalidConfiguration`] on any violation.
    pub fn new(
        epoch: &str,
        fingerprint: [u8; 32],
        idle_seconds: i64,
        absolute_seconds: i64,
    ) -> Result<Self, SessionStoreError> {
        let epoch_ok = (1..=64).contains(&epoch.len())
            && epoch
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
        if !epoch_ok
            || idle_seconds <= 0
            || absolute_seconds <= 0
            || idle_seconds > absolute_seconds
        {
            return Err(SessionStoreError::InvalidConfiguration);
        }
        Ok(Self {
            epoch: epoch.to_owned(),
            fingerprint,
            idle_seconds,
            absolute_seconds,
        })
    }
}

impl fmt::Debug for BrowserSessionPolicy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("BrowserSessionPolicy([redacted])")
    }
}

/// Domain of the session identifier digest; the raw 32 secret bytes are
/// hashed, never the presentation text.
const DIGEST_DOMAIN: &[u8] = b"ontoforge.browser-session-id.v1\0";

fn digest_of_raw(raw: &[u8; 32]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(DIGEST_DOMAIN);
    h.update(raw);
    h.finalize().into()
}

fn session_handle_guard(digest: &[u8; 32], generation: u64, revision: u64) -> sea_query::Condition {
    sea_query::Condition::all()
        .add(sea_query::ExprTrait::eq(
            sea_query::Expr::col(sea_query::Alias::new("session_id_hash")),
            digest.to_vec(),
        ))
        .add(sea_query::ExprTrait::eq(
            sea_query::Expr::col(sea_query::Alias::new("generation")),
            generation.to_be_bytes().to_vec(),
        ))
        .add(sea_query::ExprTrait::eq(
            sea_query::Expr::col(sea_query::Alias::new("revision")),
            revision.to_be_bytes().to_vec(),
        ))
}

/// An issued browser session: the one-time cookie secret and its
/// administrative digest. Deliberately not `Clone`, `Display` or
/// serializable; `Debug` is wholly redacted.
///
/// The cookie is the only credential materialization; it is not recoverable
/// later. Trusted callers obtain it through
/// [`IssuedBrowserSession::expose_cookie_value`] solely for HTTP delivery and
/// must not log, copy or serialize it.
pub struct IssuedBrowserSession {
    cookie: SecretBox<[u8; 64]>,
    digest: [u8; 32],
}

impl IssuedBrowserSession {
    /// The ASCII lowercase-hex cookie value for trusted delivery. Redacted
    /// `Debug` cannot protect a deliberately exposed `&str`.
    #[must_use]
    pub fn expose_cookie_value(&self) -> &str {
        std::str::from_utf8(self.cookie.expose_secret())
            .expect("cookie is ASCII hex by construction")
    }

    /// The non-credential administrative lookup handle; never a cookie
    /// substitute.
    #[must_use]
    pub fn digest(&self) -> &[u8; 32] {
        &self.digest
    }
}

impl fmt::Debug for IssuedBrowserSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("IssuedBrowserSession([redacted])")
    }
}

/// A borrowed view over the edit store, key ring, trusted policy and clock.
///
/// Construction binds authoritative references only; no connection, key
/// material or network access happens until an operation runs.
pub struct BrowserSessionEvidenceStore<'a> {
    store: &'a EditStore,
    keys: &'a SnapshotKeyRing,
    policy: &'a BrowserSessionPolicy,
    clock: &'a dyn SessionClock,
}

impl<'a> BrowserSessionEvidenceStore<'a> {
    /// Binds the authoritative inputs. Returns the view itself; all fallible
    /// work happens in operations.
    #[must_use]
    pub fn new(
        store: &'a EditStore,
        keys: &'a SnapshotKeyRing,
        policy: &'a BrowserSessionPolicy,
        clock: &'a dyn SessionClock,
    ) -> Self {
        Self {
            store,
            keys,
            policy,
            clock,
        }
    }

    /// Checks the store's bound policy, not the provenance of its other inputs.
    pub fn uses_policy(&self, expected: &BrowserSessionPolicy) -> bool {
        self.policy == expected
    }

    /// Consumes a validated console ID token and issues a durable browser session.
    ///
    /// The caller must use a validator trusted for this store's policy. The store
    /// captures evidence with its own policy fingerprint and clock, then uses
    /// [`Self::create`] to recheck eligibility after acquiring the write lock
    /// and after commit before returning the cookie.
    ///
    /// # Errors
    /// [`SessionStoreError`] if evidence is ineligible, or policy, clock or
    /// persistence checks fail. As in [`Self::create`], an error does not imply
    /// no mutation happened.
    pub async fn create_from_validated_id_token(
        &self,
        token: ValidatedIdToken,
    ) -> Result<IssuedBrowserSession, SessionStoreError> {
        let now = self
            .clock
            .unix_seconds()
            .map_err(|_| SessionStoreError::Unavailable)?;
        let (principal, times) = token.into_parts();
        let timeline = self.creation_timeline(times, now)?;
        let evidence = SessionIdentityEvidence::capture(
            principal,
            &timeline.timeline,
            self.policy.fingerprint,
            now,
        )
        .map_err(|_| SessionStoreError::InvalidEvidence)?;
        self.issue_validated_evidence(&evidence).await
    }

    /// The validated-token issuance path (D-01 point 2, 261204-u1i). One
    /// session-write transaction atomically: re-derives the time timeline,
    /// performs the account login upsert, reads the principal's disabled
    /// state in the same snapshot the upsert write-conflicts synchronised,
    /// and inserts the session row. The ordering is the correctness
    /// mechanism: the upsert FIRST makes the transaction write-conflict with
    /// any concurrent disable of the same row, so the lock-free read after it
    /// can never miss a disable committed before the transaction's
    /// serialization point (PLAN §3). A committed nonnull `disabled_at`
    /// denies with [`SessionStoreError::PrincipalDisabled`], aborting the
    /// transaction — zero session rows, zero net bookkeeping mutation.
    ///
    /// The credential material, retry cadence, commit-uncertainty handling
    /// and post-commit clock protocol are identical to [`Self::create`]: the
    /// secret is generated once, an uncertain commit is never retried into a
    /// second acknowledged session, and the post-commit time check is a
    /// freshness gate, never a disabled recheck. The raw `create` path is
    /// behaviorally untouched and performs no account-table contact.
    ///
    /// This seam is crate-private — never a public or test-hook API; only the
    /// crate's own code and its internal `#[cfg(test)]` tests reach it.
    async fn issue_validated_evidence(
        &self,
        evidence: &SessionIdentityEvidence,
    ) -> Result<IssuedBrowserSession, SessionStoreError> {
        // One-time credential material, generated once — identical to create.
        let mut raw = SecretBox::new(Box::new([0u8; 32]));
        getrandom::fill(raw.expose_secret_mut()).map_err(|_| SessionStoreError::Unavailable)?;
        let digest = digest_of_raw(raw.expose_secret());
        let cookie = hex_cookie(raw.expose_secret());

        for attempt in 0..MAX_ATTEMPTS {
            match self.issue_attempt(&digest, evidence).await {
                Err(SessionStoreError::Conflict) if attempt + 1 < MAX_ATTEMPTS => {
                    tokio::task::yield_now().await;
                }
                out => {
                    let () = out?;
                    return Ok(IssuedBrowserSession { cookie, digest });
                }
            }
        }
        unreachable!("attempt bound returns")
    }

    async fn issue_attempt(
        &self,
        digest: &[u8; 32],
        evidence: &SessionIdentityEvidence,
    ) -> Result<(), SessionStoreError> {
        let mut tx = sql_exit::begin_session_write(&self.store.db)
            .await
            .map_err(|e| classify_sqlx(&e))?;
        let locked = sql_exit::set_session_lock_timeout(&mut tx, self.lock_timeout_millis()).await;
        if let Err(e) = locked {
            let mapped = classify_sqlx(&e);
            sql_exit::rollback(tx).await;
            return Err(mapped);
        }
        // Fresh clock after pool/lock wait; a captured `now` is never reused.
        let now = self
            .clock
            .unix_seconds()
            .map_err(|_| SessionStoreError::Unavailable)?;
        let timeline = match self.creation_timeline(evidence.times(), now) {
            Ok(t) => t,
            Err(e) => {
                sql_exit::rollback(tx).await;
                return Err(e);
            }
        };
        if let Err(e) = check_session_time(&timeline.timeline, now)
            .map_err(|_| SessionStoreError::InvalidEvidence)
        {
            sql_exit::rollback(tx).await;
            return Err(e);
        }
        let outcome = async {
            // The upsert FIRST: it is the write-conflict synchronisation point
            // that makes the lock-free disabled read correct on PostgreSQL
            // (a concurrent committed disable of the same row forces either
            // visibility or a serialization failure the retry re-reads). Raw
            // SQLSTATE is retained through `execute_session` and classified by
            // `classify_sqlx`, exactly like the session insert. A suppressed
            // or partial upsert acknowledging anything but one row fails
            // closed — a session without its bookkeeping is a torn state.
            let built = crate::scope_store::login_upsert_built(&tx, evidence.principal());
            let affected = sql_exit::execute_session(&mut tx, built)
                .await
                .map_err(|e| classify_sqlx(&e))?;
            if affected != 1 {
                return Err(SessionStoreError::Unavailable);
            }
            // The disabled read AFTER the upsert, inside the same transaction.
            // An absent row is active (the flag only ever denies).
            let disabled =
                crate::scope_store::read_disabled_in(&mut tx, evidence.principal().id.as_str())
                    .await
                    .map_err(|_| SessionStoreError::Unavailable)?;
            if disabled {
                return Err(SessionStoreError::PrincipalDisabled);
            }
            self.insert_session_in(&mut tx, digest, evidence, &timeline)
                .await
        }
        .await;
        if let Err(e) = outcome {
            // Explicit known rollback: denial, time-ineligibility, suppressed
            // writes and classified conflicts all land here before commit.
            sql_exit::rollback(tx).await;
            return Err(e);
        }
        // Commit uncertainty: an error here is never retried into a second
        // session and never reported as a proven rollback.
        sql_exit::commit_session(tx)
            .await
            .map_err(|_| SessionStoreError::Unavailable)?;
        // Post-commit fresh clock + validation before the secret is delivered:
        // freshness only, never a disabled recheck.
        let now2 = self
            .clock
            .unix_seconds()
            .map_err(|_| SessionStoreError::Unavailable)?;
        check_session_time(&timeline.timeline, now2).map_err(|_| SessionStoreError::InvalidEvidence)
    }

    /// The session-row insert shared by the raw and the guarded paths, inside
    /// the caller-owned transaction `tx`: seal the snapshot against the
    /// derived creation timeline and insert exactly one acknowledged row.
    /// Exactly what the raw `create` write performs; the guarded path reuses
    /// it verbatim after its eligibility adjudication.
    async fn insert_session_in(
        &self,
        tx: &mut crate::store::WriteTx<'_>,
        digest: &[u8; 32],
        evidence: &SessionIdentityEvidence,
        timeline: &CreationTimeline,
    ) -> Result<(), SessionStoreError> {
        let pid = PrincipalId::new(&evidence.principal().issuer, &evidence.principal().subject);
        let ctx = SnapshotContext::new(
            &self.policy.epoch,
            digest,
            &pid,
            GENERATION,
            timeline.timeline.created_at,
            timeline.timeline.absolute_expires_at,
            &self.policy.fingerprint,
        )
        .map_err(|_| SessionStoreError::InvalidEvidence)?;
        let envelope =
            seal_identity_snapshot(self.keys, &ctx, evidence).map_err(map_snapshot_error)?;
        let stmt = sea_query::Query::insert()
            .into_table(sea_query::Alias::new(TABLE))
            .columns(
                COLUMNS
                    .iter()
                    .map(|c| sea_query::Alias::new(*c))
                    .collect::<Vec<_>>(),
            )
            .values_panic([
                sea_query::Expr::val(digest.to_vec()),
                sea_query::Expr::val(pid.as_str().as_bytes().to_vec()),
                sea_query::Expr::val(GENERATION.to_be_bytes().to_vec()),
                sea_query::Expr::val(REVISION.to_be_bytes().to_vec()),
                sea_query::Expr::val(timeline.timeline.created_at),
                sea_query::Expr::val(timeline.timeline.absolute_expires_at),
                sea_query::Expr::val(timeline.timeline.last_activity_at),
                sea_query::Expr::val(timeline.timeline.idle_expires_at),
                sea_query::Expr::val(timeline.identity_deadline),
                sea_query::Expr::val(Option::<i64>::None),
                sea_query::Expr::val(envelope.as_bytes().to_vec()),
            ])
            .to_owned();
        let built = sql_exit::build(&stmt, tx);
        let affected = sql_exit::execute_session(tx, built)
            .await
            .map_err(|e| classify_sqlx(&e))?;
        // Exactly one row must be acknowledged; a trigger-suppressed or
        // partial insert is never a created session.
        if affected != 1 {
            return Err(SessionStoreError::Unavailable);
        }
        Ok(())
    }

    /// Persists `evidence` as a new sealed session row and issues its
    /// one-time cookie.
    ///
    /// The row is committed before the credential is returned; a post-commit
    /// validation failure returns no secret and leaves the orphan row for
    /// bounded cleanup. A commit whose outcome is uncertain is never retried
    /// into a second acknowledged session.
    ///
    /// # Errors
    /// [`SessionStoreError`] per the closed variants; an error does not imply
    /// no mutation happened.
    pub async fn create(
        &self,
        evidence: &SessionIdentityEvidence,
    ) -> Result<IssuedBrowserSession, SessionStoreError> {
        // One-time credential material, generated once: an uncertain commit is
        // never retried into a second acknowledged session.
        let mut raw = SecretBox::new(Box::new([0u8; 32]));
        getrandom::fill(raw.expose_secret_mut()).map_err(|_| SessionStoreError::Unavailable)?;
        let digest = digest_of_raw(raw.expose_secret());
        let cookie = hex_cookie(raw.expose_secret());

        for attempt in 0..MAX_ATTEMPTS {
            match self.create_attempt(&digest, evidence).await {
                Err(SessionStoreError::Conflict) if attempt + 1 < MAX_ATTEMPTS => {
                    tokio::task::yield_now().await;
                }
                out => {
                    let () = out?;
                    return Ok(IssuedBrowserSession { cookie, digest });
                }
            }
        }
        unreachable!("attempt bound returns")
    }

    async fn create_attempt(
        &self,
        digest: &[u8; 32],
        evidence: &SessionIdentityEvidence,
    ) -> Result<(), SessionStoreError> {
        let mut tx = sql_exit::begin_session_write(&self.store.db)
            .await
            .map_err(|e| classify_sqlx(&e))?;
        let locked = sql_exit::set_session_lock_timeout(&mut tx, self.lock_timeout_millis()).await;
        if let Err(e) = locked {
            let mapped = classify_sqlx(&e);
            sql_exit::rollback(tx).await;
            return Err(mapped);
        }
        // Fresh clock after pool/lock wait; a captured `now` is never reused.
        let now = self
            .clock
            .unix_seconds()
            .map_err(|_| SessionStoreError::Unavailable)?;
        let timeline = match self.creation_timeline(evidence.times(), now) {
            Ok(t) => t,
            Err(e) => {
                sql_exit::rollback(tx).await;
                return Err(e);
            }
        };
        if let Err(e) = check_session_time(&timeline.timeline, now)
            .map_err(|_| SessionStoreError::InvalidEvidence)
        {
            sql_exit::rollback(tx).await;
            return Err(e);
        }
        let inserted = self
            .insert_session_in(&mut tx, digest, evidence, &timeline)
            .await;
        if let Err(e) = inserted {
            sql_exit::rollback(tx).await;
            return Err(e);
        }
        // Commit uncertainty: an error here is never retried into a second
        // session and never reported as a proven rollback.
        sql_exit::commit_session(tx)
            .await
            .map_err(|_| SessionStoreError::Unavailable)?;
        // Post-commit fresh clock + validation before the secret is delivered.
        let now2 = self
            .clock
            .unix_seconds()
            .map_err(|_| SessionStoreError::Unavailable)?;
        check_session_time(&timeline.timeline, now2).map_err(|_| SessionStoreError::InvalidEvidence)
    }

    /// Derives the creation timeline from trusted policy and original evidence
    /// times. The fresh timeline from the write attempt supplies stored deadlines.
    fn creation_timeline(
        &self,
        times: IdentityEvidenceTimes,
        now: i64,
    ) -> Result<CreationTimeline, SessionStoreError> {
        // Config-duration addition overflow is InvalidConfiguration; caps
        // derived from evidence overflow into evidence rejection.
        let absolute = now
            .checked_add(self.policy.absolute_seconds)
            .ok_or(SessionStoreError::InvalidConfiguration)?;
        let identity_deadline = derived_identity_deadline(times, absolute)
            .map_err(|()| SessionStoreError::InvalidEvidence)?;
        let idle_base = now
            .checked_add(self.policy.idle_seconds)
            .ok_or(SessionStoreError::InvalidConfiguration)?;
        let idle_expires_at = idle_base.min(absolute).min(identity_deadline);
        Ok(CreationTimeline {
            timeline: SessionTimeline {
                issued_at: times.issued_at,
                verified_at: times.verified_at,
                created_at: now,
                last_activity_at: now,
                token_expires_at: times.token_expires_at,
                absolute_expires_at: absolute,
                idle_expires_at,
                revoked_at: None,
            },
            identity_deadline,
        })
    }

    fn lock_timeout_millis(&self) -> u64 {
        u64::try_from(self.store.settings.lock_timeout.as_millis()).unwrap_or(u64::MAX)
    }
}

/// The immutable evidence-age deadline stored as `identity_expires_at`:
/// `min(token_expiry, issued+MAX_IDENTITY_AGE, verified+MAX_IDENTITY_AGE,
/// absolute)` with every addition checked. Shared by create and restore so
/// both sides derive the identical value.
fn derived_identity_deadline(times: IdentityEvidenceTimes, absolute: i64) -> Result<i64, ()> {
    let issued_cap = times
        .issued_at
        .checked_add(MAX_IDENTITY_AGE_SECONDS)
        .ok_or(())?;
    let verified_cap = times
        .verified_at
        .checked_add(MAX_IDENTITY_AGE_SECONDS)
        .ok_or(())?;
    Ok(times
        .token_expires_at
        .min(issued_cap)
        .min(verified_cap)
        .min(absolute))
}

/// The derived immutable deadline stored for cleanup and SQL guards.
struct CreationTimeline {
    timeline: SessionTimeline,
    identity_deadline: i64,
}

/// Static SQLSTATE/errcode classification; the raw driver error is dropped,
/// never parsed by message or carried to callers.
fn classify_sqlx(e: &sqlx::Error) -> SessionStoreError {
    if let Some(db) = e.as_database_error()
        && let Some(code) = db.code()
        && matches!(
            code.as_ref(),
            // PostgreSQL serialization / deadlock / lock-not-available,
            // SQLite BUSY and BUSY_SNAPSHOT.
            "40001" | "40P01" | "55P03" | "5" | "517" | "261"
        )
    {
        return SessionStoreError::Conflict;
    }
    SessionStoreError::Unavailable
}

fn map_snapshot_error(e: IdentitySnapshotError) -> SessionStoreError {
    match e {
        IdentitySnapshotError::ResourceUnavailable => SessionStoreError::Unavailable,
        IdentitySnapshotError::EnvelopeRejected
        | IdentitySnapshotError::InvalidEvidence
        | IdentitySnapshotError::ContextMismatch
        | IdentitySnapshotError::SessionRejected => SessionStoreError::InvalidEvidence,
    }
}

/// Lowercase ASCII hex of the raw 32 secret bytes, written in place into a
/// zero-initialized secret container (no plain intermediate copy).
fn hex_cookie(raw: &[u8; 32]) -> SecretBox<[u8; 64]> {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = SecretBox::new(Box::new([0u8; 64]));
    let buf = out.expose_secret_mut();
    for (i, b) in raw.iter().enumerate() {
        buf[2 * i] = HEX[usize::from(b >> 4)];
        buf[2 * i + 1] = HEX[usize::from(b & 0x0f)];
    }
    out
}

const TABLE: &str = "of_browser_session";
const COLUMNS: [&str; 11] = [
    "session_id_hash",
    "principal_id",
    "generation",
    "revision",
    "created_at",
    "absolute_expires_at",
    "last_activity_at",
    "idle_expires_at",
    "identity_expires_at",
    "revoked_at",
    "snapshot",
];
const GENERATION: u64 = 1;
const REVISION: u64 = 1;
const MAX_ATTEMPTS: usize = 3;

#[cfg(test)]
mod issuance_atomicity_tests {
    //! 261204-u1i — crate-internal transactional RED tests driving the private
    //! issuance helper `issue_validated_evidence`. The thin public wrapper
    //! `create_from_validated_id_token` captures evidence and delegates to
    //! exactly this helper; the raw `create` stays behaviorally untouched.
    //! Every test below drives the SAME private helper — never raw `create` —
    //! so the exercised seam is precisely the one the atomicity implementation
    //! will change.
    //!
    //! The tests prove the ORDERING GAP of the pre-atomicity seam: they place
    //! a committed or in-flight disable of the principal's account row in a
    //! deterministic position relative to the issuance transaction's write,
    //! and assert the outcome the locked design requires — denial, zero
    //! session rows, zero net bookkeeping mutation. Against the pre-atomicity
    //! build the helper never reads `disabled_at` and never performs the
    //! account upsert, so every assertion below fails at RUNTIME with the
    //! issuance wrongly completing (`Ok`) or committing torn/missing
    //! bookkeeping. That genuine runtime failure is the RED; no atomicity
    //! logic exists yet.
    //!
    //! Evidence rows are constructed here rather than imported from the
    //! signing-capable query-crate fixture: a crate-internal test cannot hold
    //! a real `ValidatedIdToken` (the validator lives downstream). The capture
    //! half is reproduced verbatim — identical principal, timeline shape and
    //! capture call to what the public wrapper produces for the same token at
    //! the same clock — and handed to the same private helper, so only the
    //! evidence construction is local. The frozen clock fixture mirrors the
    //! external harness exactly (iat 900 / verified 1000 / expiry 5000,
    //! policy idle 300 / absolute 86400).
    //!
    //! CLOCK PROTOCOL of the helper path (the ordinal basis of the PG gate):
    //! the private helper itself reads the clock ZERO times outside the write
    //! transaction — the pre-transaction capture sample belongs to the public
    //! wrapper, which these tests bypass by constructing evidence directly.
    //! Inside the helper-driven write (`create` today, the atomic transaction
    //! later) the reads are: sample 1 = the in-transaction fresh read after
    //! the lock/pool wait, sample 2 = the post-commit delivery recheck. The
    //! PG gate therefore suspends ordinal 1 — the in-transaction position —
    //! exactly where the atomic write will later sit.

    #[cfg(feature = "embedded-pg")]
    use std::sync::mpsc::{Receiver, Sender, channel};
    #[cfg(feature = "embedded-pg")]
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use ontoforge_auth::session::SessionTimeline;
    use ontoforge_expr::rowpred::Attrs;

    use super::*;
    use crate::store::{BackendSettings, StoreSettings};

    const FP_TEST: [u8; 32] = [3; 32];
    const ISSUER: &str = "https://issuer.example";
    const SUBJECT: &str = "sub_test";
    const FIXTURE_LOGIN_AT: &str = "2024-01-01T00:00:00.000Z";
    const DISABLED_AT: &str = "2024-06-01T00:00:00.000Z";

    /// The frozen wall clock of every scenario: 1001 is within the identity
    /// age (verified 1000 + 900) and the token expiry 5000, so only the
    /// disabled state or a missing bookkeeping write can change the outcome.
    struct Fixed(i64);

    impl SessionClock for Fixed {
        fn unix_seconds(&self) -> Result<i64, SessionClockError> {
            Ok(self.0)
        }
    }

    fn test_ring() -> SnapshotKeyRing {
        let id = ontoforge_auth::session_keys::SnapshotKeyId::parse("b3h-test-key").unwrap();
        SnapshotKeyRing::new(
            Some(id.clone()),
            vec![ontoforge_auth::session_keys::SnapshotKey::new(
                id,
                SecretBox::new(Box::new([0x55; 32])),
            )],
        )
        .unwrap()
    }

    fn test_policy() -> BrowserSessionPolicy {
        BrowserSessionPolicy::new("u1i_issuance", FP_TEST, 300, 86_400).unwrap()
    }

    /// Evidence capture identical in shape to what the validated-token path
    /// produces for `https://issuer.example|sub_test` at clock 1001: iat 900,
    /// verified 1000, expiry 5000, creation/activity at `capture_now`.
    fn evidence_at(capture_now: i64) -> SessionIdentityEvidence {
        let principal = ontoforge_auth::Principal {
            id: PrincipalId::new(ISSUER, SUBJECT),
            issuer: ISSUER.to_owned(),
            subject: SUBJECT.to_owned(),
            groups: std::collections::BTreeSet::new(),
            attrs: Attrs::new(),
        };
        let timeline = SessionTimeline {
            issued_at: 900,
            verified_at: 1000,
            created_at: capture_now,
            last_activity_at: capture_now,
            token_expires_at: 5000,
            absolute_expires_at: capture_now + 86_400,
            idle_expires_at: capture_now + 300,
            revoked_at: None,
        };
        SessionIdentityEvidence::capture(principal, &timeline, FP_TEST, capture_now).unwrap()
    }

    /// A bounded one-shot gate: the Nth clock read (1-based `ordinal`) blocks
    /// on the release channel, every other read answers `now` immediately.
    /// The release itself is a counted pair of `Sender`s: the test must call
    /// `open` exactly once; Drop is the backstop. Only the PostgreSQL conflict
    /// harness suspends the issuance mid-transaction, so the gate is compiled
    /// with the embedded-pg feature.
    #[cfg(feature = "embedded-pg")]
    struct OrdinalGate {
        ordinal: usize,
        calls: std::sync::atomic::AtomicUsize,
        rx: Mutex<Receiver<()>>,
        now: i64,
    }

    #[cfg(feature = "embedded-pg")]
    impl OrdinalGate {
        fn pair(now: i64, ordinal: usize) -> (Arc<Self>, Release) {
            let (tx, rx) = channel();
            (
                Arc::new(Self {
                    ordinal,
                    calls: std::sync::atomic::AtomicUsize::new(0),
                    rx: Mutex::new(rx),
                    now,
                }),
                Release(Some(tx)),
            )
        }
    }

    #[cfg(feature = "embedded-pg")]
    impl SessionClock for OrdinalGate {
        fn unix_seconds(&self) -> Result<i64, SessionClockError> {
            let n = self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
            if n == self.ordinal {
                self.rx
                    .lock()
                    .map_err(|_| SessionClockError)?
                    .recv_timeout(Duration::from_secs(60))
                    .map_err(|_| SessionClockError)?;
            }
            Ok(self.now)
        }
    }

    #[cfg(feature = "embedded-pg")]
    struct Release(Option<Sender<()>>);

    #[cfg(feature = "embedded-pg")]
    impl Release {
        fn open(&mut self) {
            if let Some(tx) = self.0.take() {
                let _ = tx.send(());
            }
        }
    }

    #[cfg(feature = "embedded-pg")]
    impl Drop for Release {
        fn drop(&mut self) {
            self.open();
        }
    }

    /// Writes the principal-account fixture row with `created_at`/`last_login_at`
    /// frozen and the disabled flag present or absent. The SQL lives in the
    /// `scope_store` test gateway (SCOPE-07/D-03 pins the table there); these
    /// helpers are thin forwarding shims so the scenarios read as fixture
    /// operations.
    async fn write_user_row(pool: &sqlx::SqlitePool, disabled: bool) {
        crate::scope_store::user_fixture_gateway::sqlite_write_user_row(pool, disabled).await;
    }

    /// `(created_at, last_login_at, disabled_at)` of the fixture principal as
    /// text cells, or `None` when the row is absent.
    async fn user_row(pool: &sqlx::SqlitePool) -> Option<(String, String, Option<String>)> {
        crate::scope_store::user_fixture_gateway::sqlite_user_row(pool).await
    }

    async fn session_row_count(pool: &sqlx::SqlitePool) -> i64 {
        crate::scope_store::user_fixture_gateway::sqlite_session_count(pool).await
    }

    struct SqliteFixture {
        _dir: tempfile::TempDir,
        store: crate::store::EditStore,
        pool: sqlx::SqlitePool,
    }

    async fn sqlite_fixture() -> SqliteFixture {
        let dir = tempfile::tempdir().unwrap();
        let path =
            camino::Utf8PathBuf::from_path_buf(dir.path().join("edit.db")).expect("utf8 path");
        let store = crate::store::EditStore::open(StoreSettings {
            backend: BackendSettings::Sqlite { path: path.clone() },
            lock_timeout: Duration::from_secs(5),
            probe_timeout: Duration::from_secs(5),
            trino_catalog: None,
        })
        .await
        .expect("open sqlite store");
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(2)
            .connect_with(crate::store::sqlite_connect_options(&path))
            .await
            .expect("side pool");
        SqliteFixture {
            _dir: dir,
            store,
            pool,
        }
    }

    // -----------------------------------------------------------------------
    // SQLite disable-first: the disable COMMITS before the issuance write
    // begins. The correct seam must deny — zero session rows, zero net
    // bookkeeping mutation (`created_at`/`last_login_at` byte-identical to the
    // fixture, `disabled_at` preserved). RED: the pre-atomicity helper issues
    // the session (`Ok`) — the genuine wrong-behavior failure.
    // -----------------------------------------------------------------------

    #[tokio::test]
    async fn sqlite_disable_first_precommitted_denies_issuance() {
        let fx = sqlite_fixture().await;
        write_user_row(&fx.pool, true).await;

        // Fixed clock at 1001: within identity age (verified 1000 + 900) and
        // token expiry 5000, so only the disabled state can deny.
        let keys = test_ring();
        let pol = test_policy();
        let view = BrowserSessionEvidenceStore::new(&fx.store, &keys, &pol, &Fixed(1001));
        let outcome = view.issue_validated_evidence(&evidence_at(1001)).await;

        assert!(
            outcome.is_err(),
            "a principal whose disable committed before issuance must be denied; \
             the pre-atomicity build wrongly issues the session (runtime RED)"
        );
        assert_eq!(
            session_row_count(&fx.pool).await,
            0,
            "denial leaves zero session rows"
        );
        let row = user_row(&fx.pool).await.expect("the fixture row remains");
        assert_eq!(
            (row.0.as_str(), row.1.as_str()),
            (FIXTURE_LOGIN_AT, FIXTURE_LOGIN_AT),
            "denial leaves the bookkeeping columns byte-identical — no upsert mutation"
        );
        assert_eq!(
            row.2.as_deref(),
            Some(DISABLED_AT),
            "the committed disable is preserved verbatim"
        );
    }

    // -----------------------------------------------------------------------
    // SQLite active-first-login control: the disable never exists. Issuance
    // must succeed with exactly one session row AND exactly one bookkeeping
    // row committed atomically (`created_at == last_login_at`, disabled NULL).
    // RED: the pre-atomicity build writes NO bookkeeping row — the torn-state
    // assertion `user_row exists` fails even though the session committed.
    // -----------------------------------------------------------------------

    #[tokio::test]
    async fn sqlite_active_first_login_commits_bookkeeping_atomically() {
        let fx = sqlite_fixture().await;

        let keys = test_ring();
        let pol = test_policy();
        let view = BrowserSessionEvidenceStore::new(&fx.store, &keys, &pol, &Fixed(1001));
        let outcome = view.issue_validated_evidence(&evidence_at(1001)).await;

        assert!(outcome.is_ok(), "active first-login issuance completes");
        assert_eq!(
            session_row_count(&fx.pool).await,
            1,
            "exactly one session row commits"
        );
        let row = user_row(&fx.pool).await.expect(
            "the bookkeeping row commits in the SAME atomic transaction as the \
             session row; the pre-atomicity build writes none (runtime RED)",
        );
        assert_eq!(
            row.0, row.1,
            "first login stamps created_at == last_login_at in the one transaction"
        );
        assert_eq!(
            row.2, None,
            "disabled_at stays NULL for the active principal"
        );
    }

    // -----------------------------------------------------------------------
    // SQLite disable-first under writer serialization: the operator disables
    // through a `BEGIN IMMEDIATE` writer transaction that commits BEFORE the
    // issuance's own writer transaction can begin. SQLite serializes writers
    // at the database level, so the ordering is total: the issuance write
    // necessarily starts after the committed disable. The correct seam denies.
    // RED: the pre-atomicity build issues anyway.
    // -----------------------------------------------------------------------

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn sqlite_disable_first_writer_serialized() {
        let fx = sqlite_fixture().await;
        write_user_row(&fx.pool, false).await;

        // The operator writer: a transaction that updates `disabled_at` and
        // commits before the issuance begins. The store's pool uses the WAL
        // SQLite options with `BEGIN` deferred; because the UPDATE is itself a
        // writer statement the transaction upgrades to the writer reservation
        // at once, so the commit lands atomically before the issuance's own
        // `BEGIN IMMEDIATE` transaction can start — the ordering is total.
        let mut op = fx.pool.begin().await.expect("operator writer begin");
        crate::scope_store::user_fixture_gateway::sqlite_disable_in(&mut op).await;
        op.commit()
            .await
            .expect("disable commits before issuance begins");

        let keys = test_ring();
        let pol = test_policy();
        let view = BrowserSessionEvidenceStore::new(&fx.store, &keys, &pol, &Fixed(1001));
        let outcome = view.issue_validated_evidence(&evidence_at(1001)).await;

        assert!(
            outcome.is_err(),
            "the writer-serialized committed disable must deny issuance; \
             the pre-atomicity build wrongly issues (runtime RED)"
        );
        assert_eq!(session_row_count(&fx.pool).await, 0, "zero session rows");
        let row = user_row(&fx.pool).await.expect("fixture row remains");
        assert_eq!(
            row.1.as_str(),
            FIXTURE_LOGIN_AT,
            "no bookkeeping mutation — the rolled-back upsert never lands"
        );
        assert_eq!(row.2.as_deref(), Some(DISABLED_AT));
    }

    // -----------------------------------------------------------------------
    // SQLite fail-closed rollback: a fixture-owned trigger silently suppresses
    // the account insert for BOTH the new-account branch (no row pre-exists)
    // and, because UPDATEs are not suppressed, only the insert branch is
    // proven here (honest bounded coverage — the ON CONFLICT update branch has
    // no clean fixture mechanism without a production seam). A bookkeeping
    // write acknowledging zero rows must fail issuance closed — Err, zero
    // session rows — because a session without its bookkeeping is the torn
    // state the owner forbade. RED: the pre-atomicity build performs no upsert
    // at all and issues happily.
    // -----------------------------------------------------------------------

    async fn sqlite_account_insert_suppressed(preexisting: bool) {
        let fx = sqlite_fixture().await;
        if preexisting {
            write_user_row(&fx.pool, false).await;
        }
        crate::scope_store::user_fixture_gateway::sqlite_user_suppressor(&fx.pool, true).await;

        let keys = test_ring();
        let pol = test_policy();
        let view = BrowserSessionEvidenceStore::new(&fx.store, &keys, &pol, &Fixed(1001));
        let outcome = view.issue_validated_evidence(&evidence_at(1001)).await;

        crate::scope_store::user_fixture_gateway::sqlite_user_suppressor(&fx.pool, false).await;

        assert!(
            outcome.is_err(),
            "a silently suppressed account upsert must fail issuance closed; \
             the pre-atomicity build performs no upsert and wrongly issues (runtime RED)"
        );
        assert_eq!(
            session_row_count(&fx.pool).await,
            0,
            "no session row may exist when its bookkeeping could not commit"
        );
    }

    #[tokio::test]
    async fn sqlite_account_insert_suppressed_new_account_fails_closed() {
        sqlite_account_insert_suppressed(false).await;
    }

    // -----------------------------------------------------------------------
    // SQLite atomic-rollback oracle on session INSERT suppression, WITH an
    // active pre-existing account. A fixture trigger silently suppresses the
    // `of_browser_session` insert itself. The correct atomic seam performs the
    // account upsert FIRST and the session insert SECOND inside the one
    // transaction, so the suppressed session insert must fail the transaction
    // and roll the upsert back: `last_login_at` byte-identical to the frozen
    // fixture value. The pre-atomicity build performs no upsert at all — the
    // value is trivially frozen for the WRONG reason, so this scenario is NOT
    // a RED discriminator by itself; its load-bearing assertion is the
    // outcome: the pre-atomicity `create` returns Err(Unavailable) from its
    // own affected-row check, while the correct atomic seam must roll back
    // the bookkeeping write in the SAME transaction rather than commit it
    // alone. The test therefore asserts BOTH the error outcome AND the
    // no-torn-bookkeeping invariant, and its comment records that the RED
    // discriminators are the other scenarios.
    // -----------------------------------------------------------------------

    #[tokio::test]
    async fn sqlite_session_insert_suppressed_rolls_back_bookkeeping_active_account() {
        let fx = sqlite_fixture().await;
        write_user_row(&fx.pool, false).await;
        crate::scope_store::user_fixture_gateway::sqlite_session_suppressor(&fx.pool, true).await;

        let keys = test_ring();
        let pol = test_policy();
        let view = BrowserSessionEvidenceStore::new(&fx.store, &keys, &pol, &Fixed(1001));
        let outcome = view.issue_validated_evidence(&evidence_at(1001)).await;

        crate::scope_store::user_fixture_gateway::sqlite_session_suppressor(&fx.pool, false).await;

        assert!(
            outcome.is_err(),
            "a suppressed session insert fails issuance closed — no cookie may be \
             delivered for a row that does not exist"
        );
        assert_eq!(
            session_row_count(&fx.pool).await,
            0,
            "the suppressed insert leaves zero session rows"
        );
        let row = user_row(&fx.pool)
            .await
            .expect("the active account row remains");
        assert_eq!(
            row.1.as_str(),
            FIXTURE_LOGIN_AT,
            "the upsert must roll back WITH the failed session insert in the one \
             atomic transaction — a committed bookkeeping write beside a missing \
             session row is the torn state the owner forbade"
        );
        assert_eq!(
            row.2, None,
            "disabled_at stays NULL for the active principal"
        );
    }

    // -----------------------------------------------------------------------
    // PostgreSQL — cached embedded fixture, disable-first conflict driven
    // through the operator transaction's row lock. The tests are `#[ignore]`d
    // exactly like the existing suite and use only cached local binaries.
    //
    // The server is per-test (the `pg::start_pg` idiom of the external
    // harness): the state lives in the test task's own fixture guard, never
    // in a leaked static, so the workspace's unsafe-free lint holds and the
    // server lifetime is exactly the test's.
    // -----------------------------------------------------------------------

    #[cfg(feature = "embedded-pg")]
    mod pg {
        use super::*;
        use postgresql_embedded::{PostgreSQL, Settings, VersionReq};

        /// One cached embedded server plus the store fixture of one scenario.
        /// Dropping the guard stops the server — the value lives exactly as
        /// long as the test that owns it.
        struct PgServer {
            _pg: PostgreSQL,
            url: String,
        }

        async fn start_pg() -> PgServer {
            let settings = Settings {
                version: VersionReq::parse("=18.6.1").unwrap(),
                timeout: Some(Duration::from_secs(180)),
                ..Settings::default()
            };
            let pg = PostgreSQL::new(settings);
            let install_dir = pg.settings().installation_dir.clone();
            let bin = install_dir.join("bin");
            assert!(
                ["postgres", "postgres.exe"]
                    .iter()
                    .any(|n| bin.join(n).is_file()),
                "cached PostgreSQL binaries are missing under {}; setup is not \
                 allowed to download",
                install_dir.display()
            );
            let mut pg = pg;
            pg.setup().await.expect("embedded pg setup");
            pg.start().await.expect("embedded pg start");
            let url = pg.settings().url("postgres");
            PgServer { _pg: pg, url }
        }

        struct PgFixture {
            store: crate::store::EditStore,
            schema_sys: String,
            url: String,
        }

        /// A fresh schema pair on the scenario's own server: the store runs
        /// its migrations into its own schemas.
        async fn pg_fixture(server: &PgServer) -> PgFixture {
            let unique = ulid::Ulid::generate().to_string().to_lowercase();
            let schema_sys = format!("of_u1i_{unique}_sys");
            let schema_edit = format!("of_u1i_{unique}_edit");
            let settings = StoreSettings {
                backend: BackendSettings::Postgres {
                    url: secrecy::SecretString::from(server.url.clone()),
                    schema_edit: schema_edit.clone(),
                    schema_sys: schema_sys.clone(),
                },
                lock_timeout: Duration::from_secs(5),
                probe_timeout: Duration::from_secs(5),
                trino_catalog: None,
            };
            let store = crate::store::EditStore::open(settings)
                .await
                .expect("open pg store");
            PgFixture {
                store,
                schema_sys,
                url: server.url.clone(),
            }
        }

        impl PgFixture {
            /// A side pool pinned to the system schema, for fixture writes,
            /// the concurrent operator actuation and the lock observer.
            async fn side_pool(&self) -> sqlx::PgPool {
                let opts: sqlx::postgres::PgConnectOptions = self.url.parse().unwrap();
                sqlx::PgPool::connect_with(
                    opts.options([("search_path", self.schema_sys.as_str())]),
                )
                .await
                .expect("pg side pool")
            }

            async fn write_user_row(&self, disabled: bool) {
                let pool = self.side_pool().await;
                crate::scope_store::user_fixture_gateway::pg_write_user_row(&pool, disabled).await;
                pool.close().await;
            }

            async fn user_row(&self) -> Option<(String, String, Option<String>)> {
                let pool = self.side_pool().await;
                let row = crate::scope_store::user_fixture_gateway::pg_user_row(&pool).await;
                pool.close().await;
                row
            }

            async fn session_row_count(&self) -> i64 {
                let pool = self.side_pool().await;
                let n = crate::scope_store::user_fixture_gateway::pg_session_count(&pool).await;
                pool.close().await;
                n
            }
        }

        /// The scoped lock-wait observer: true once another backend of the
        /// SAME database is actively Lock-waiting on a statement that names
        /// the user or session table. The observer SQL lives in the `sql_exit`
        /// test gateway; this loop only polls it. `pg_stat_activity` is never
        /// restricted on the owned ephemeral local server; because this server
        /// belongs to this one test, the observation is scoped to the
        /// scenario — no other test can produce a false positive.
        async fn observe_lock_waiter(pool: sqlx::PgPool) -> bool {
            loop {
                if crate::scope_store::user_fixture_gateway::pg_observe_once(&pool).await {
                    return true;
                }
                tokio::task::yield_now().await;
            }
        }

        /// The operator actuation: inside ONE transaction — first a lock-free
        /// SELECT (the server's default READ COMMITTED is enough here; the
        /// operator only needs the row lock), then UPDATE the target row's
        /// `disabled_at` and hold the transaction OPEN and uncommitted. The
        /// returned handle keeps the row lock until the test commits or drops
        /// it.
        async fn hold_row_lock(pool: &sqlx::PgPool) -> sqlx::Transaction<'static, sqlx::Postgres> {
            let mut tx = pool.begin().await.expect("operator tx begin");
            crate::scope_store::user_fixture_gateway::pg_user_snapshot(&mut tx).await;
            crate::scope_store::user_fixture_gateway::pg_user_disable(&mut tx).await;
            tx
        }

        /// PG disable-first conflict with the REAL row-lock wait. Shape and
        /// ordering, exact:
        ///
        /// 1. the operator transaction UPDATEs the target row's `disabled_at`
        ///    and holds the row lock OPEN and uncommitted;
        /// 2. the issuance spawns suspended inside its write transaction at
        ///    the in-transaction clock read — `OrdinalGate` ordinal 1 of the
        ///    private helper's clock protocol (the helper itself performs no
        ///    pre-transaction read; the public wrapper's capture sample does
        ///    not exist on this direct drive, so within the helper the
        ///    in-transaction fresh read IS the first sample). The transaction
        ///    is open, its snapshot not yet frozen;
        /// 3. the gate OPENS: the issuance proceeds into its write sequence.
        ///    In the correct atomic build the account upsert now blocks on
        ///    the operator's uncommitted row lock — and ONLY NOW, with the
        ///    gate open and the issuance free-running, does the scoped
        ///    observer watch for the waiter. A wait can only exist after
        ///    release, never before it;
        /// 4. the operator COMMITS the disable only after the observation
        ///    window. In the correct build the blocked write then either
        ///    fails with serialization `40001` (the concurrent update
        ///    committed) whose retry re-reads the committed disable and
        ///    denies, or — on orderings where the wait resolves differently —
        ///    the lock-free disabled read after the upsert sees it. Either
        ///    way the issuance MUST end in a definitive denial.
        ///
        /// RED (pre-atomicity): the helper performs no account write, so it
        /// never contends for the lock, never waits and never reads
        /// `disabled_at` — it completes `Ok` even though the disable committed
        /// before its serialization point. The wrong success is the behavioral
        /// RED. `observed=false` is recorded honestly and is NEVER the RED
        /// evidence: no wait can exist when no conflicting write exists.
        ///
        /// GREEN (post-atomicity, what this same test must then prove): the
        /// scoped observer sees the actual row-lock wait (`observed == true`)
        /// AND the issuance resolves to a definitive disabled denial — never
        /// a timeout shape. A timeout of the observer or the issuance join is
        /// a harness failure to surface, never evidence.
        #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
        #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
        async fn pg_disable_first_lock_wait_then_rollback() {
            let server = start_pg().await;
            let fx = pg_fixture(&server).await;
            fx.write_user_row(false).await;

            // Step 1: the operator transaction takes the row lock on the
            // target row and holds it uncommitted.
            let operator_pool = fx.side_pool().await;
            let operator_tx = hold_row_lock(&operator_pool).await;

            // Step 2: the issuance runs on its own task, suspended inside its
            // open transaction at the in-transaction clock read (ordinal 1 of
            // the private helper's clock protocol). The spawned task needs
            // its own store handle on the same schema pair: `&fx.store`
            // cannot cross the spawn boundary.
            let (gate, mut release) = OrdinalGate::pair(1001, 1);
            let store_url = fx.url.clone();
            let schema_sys = fx.schema_sys.clone();
            let schema_edit = fx.store.schema_edit().map(str::to_owned);
            let issuance_task = tokio::spawn(async move {
                let settings = StoreSettings {
                    backend: BackendSettings::Postgres {
                        url: secrecy::SecretString::from(store_url),
                        schema_edit: schema_edit.unwrap_or_default(),
                        schema_sys,
                    },
                    lock_timeout: Duration::from_secs(5),
                    probe_timeout: Duration::from_secs(5),
                    trino_catalog: None,
                };
                let store = crate::store::EditStore::open(settings)
                    .await
                    .expect("issuance store");
                let keys = test_ring();
                let pol = test_policy();
                let view = BrowserSessionEvidenceStore::new(&store, &keys, &pol, gate.as_ref());
                view.issue_validated_evidence(&evidence_at(1001)).await
            });

            // Step 3: OPEN the gate FIRST — the issuance proceeds into its
            // write sequence while the operator still holds the row lock.
            // Only now can a lock wait exist, so only now does the observer
            // watch. In the pre-atomicity build there is no conflicting write
            // at all: the issuance completes without ever waiting.
            release.open();
            let observer_pool = fx.side_pool().await;
            let observe = tokio::spawn(observe_lock_waiter(observer_pool));
            let observed_wait = matches!(
                tokio::time::timeout(Duration::from_secs(5), observe).await,
                Ok(Ok(true))
            );
            println!("case pg_lock_wait_observed={observed_wait}");

            // Step 4: ONLY NOW commit the operator's disable — after the
            // observation window — then join the issuance.
            //
            // ORDERING NOTE, recorded honestly. This ordering deliberately
            // does NOT attempt to pin "disable commits strictly before the
            // issuance's write position" in the pre-atomicity build: there is
            // no write position to order against — the helper never writes
            // account table. The RED is therefore purely behavioral: the disable
            // is committed in the database before the issuance's session-row
            // commit is observed through the join, and the locked design
            // requires such an issuance to deny. In GREEN the same test body
            // is a DIFFERENT race: the atomic upsert blocks on the row lock
            // (`observed_wait` must be true) and the operator's commit is
            // what releases it, so the disable genuinely lands inside the
            // issuance transaction's lifetime and the serialization-failure
            // plus denial path is the adjudicated outcome. The test asserts
            // both the denial invariant (shared across builds) and — as a
            // separate recorded line — the observed wait, which flips true
            // only once the atomic write exists.
            operator_tx.commit().await.expect("disable commits");
            operator_pool.close().await;

            let issuance_res = tokio::time::timeout(Duration::from_secs(15), issuance_task)
                .await
                .expect(
                    "issuance joins within the bound — a timeout here is a \
                         harness failure, never RED evidence",
                )
                .expect("issuance task did not panic");

            // RED assertion: the disable committed before the issuance's
            // completion — the locked design requires denial. The
            // pre-atomicity build wrongly returns Ok.
            assert!(
                issuance_res.is_err(),
                "the committed disable must deny issuance; the pre-atomicity build \
                 wrongly issues the session (runtime RED, lock-wait observed: {observed_wait})"
            );
            // GREEN witness pin: once the atomic write exists, the wait the
            // observer records must be the actual row-lock wait of the
            // issuance's own upsert — without it the disable could not have
            // ordered against the write, and the denial above would rest on
            // nothing. The pre-atomicity build never reaches this assertion
            // because the denial assertion above fails first; in GREEN both
            // hold together.
            assert!(
                observed_wait,
                "GREEN witness: the issuance's atomic upsert must observably wait \
                 on the operator row lock — without the wait there is no ordered \
                 conflict and the denial is unproven (never assertable as a timeout)"
            );
            assert_eq!(
                fx.session_row_count().await,
                0,
                "denial leaves zero session rows"
            );
            let row = fx.user_row().await.expect("the fixture row remains");
            assert_eq!(
                row.1.as_str(),
                FIXTURE_LOGIN_AT,
                "denial leaves last_login_at byte-identical — no net bookkeeping mutation"
            );
            assert_eq!(
                row.2.as_deref(),
                Some(DISABLED_AT),
                "the committed disable is preserved verbatim"
            );
        }

        /// PG active-first-login atomic control: no operator actuation at all.
        /// RED: the pre-atomicity build commits the session row but NO
        /// bookkeeping row — the torn-state assertion fails.
        #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
        #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
        async fn pg_active_first_login_commits_bookkeeping_atomically() {
            let server = start_pg().await;
            let fx = pg_fixture(&server).await;
            let keys = test_ring();
            let pol = test_policy();
            let view = BrowserSessionEvidenceStore::new(&fx.store, &keys, &pol, &Fixed(1001));
            let outcome = view.issue_validated_evidence(&evidence_at(1001)).await;

            assert!(outcome.is_ok(), "active first-login issuance completes");
            assert_eq!(fx.session_row_count().await, 1, "one session row");
            let row = fx.user_row().await.expect(
                "the bookkeeping row commits in the SAME atomic transaction; \
                 the pre-atomicity build writes none (runtime RED)",
            );
            assert_eq!(row.0, row.1, "created_at == last_login_at");
            assert_eq!(row.2, None, "disabled_at NULL");
        }

        /// Observer-mechanism control: independent of the issuance path, a raw
        /// `UPDATE` of the same target row from a third connection MUST block on
        /// the operator's uncommitted row lock, and the scoped observer MUST see
        /// that waiter. This control pins the observation pipeline itself — the
        /// `pg_lock_wait_observed=false` of the RED test is then meaningful (the
        /// pre-atomicity issuance genuinely never contends), never the artifact
        /// of a blind observer. The control passes in EVERY build, pre- and
        /// post-atomicity alike, because it exercises no production code.
        #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
        #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
        async fn observer_control_raw_update_is_seen_lock_waiting() {
            let server = start_pg().await;
            let fx = pg_fixture(&server).await;
            fx.write_user_row(false).await;

            // The operator transaction takes and holds the row lock.
            let operator_pool = fx.side_pool().await;
            let operator_tx = hold_row_lock(&operator_pool).await;

            // A third connection runs the same row-locking UPDATE — it must
            // block on the operator's uncommitted lock.
            let contender_pool = fx.side_pool().await;
            let contender = tokio::spawn(async move {
                let mut tx = contender_pool.begin().await.expect("contender tx");
                crate::scope_store::user_fixture_gateway::pg_user_disable(&mut tx).await;
                // Never reached before the operator commits; the test drops
                // the transaction instead of committing it.
                tx
            });

            // The observer must see the contender's lock wait. Absence here
            // means the observation pipeline is blind — a test-infrastructure
            // failure, never evidence about the issuance seam.
            let observer_pool = fx.side_pool().await;
            let observed =
                tokio::time::timeout(Duration::from_secs(10), observe_lock_waiter(observer_pool))
                    .await;
            assert!(
                matches!(observed, Ok(true)),
                "the scoped observer must see the raw contending UPDATE's row-lock \
                 wait — if this fails the observation pipeline itself is broken"
            );
            println!("case pg_observer_control_wait_seen=true");

            // Cleanup: commit the operator so the contender unblocks; drop the
            // contender transaction (rollback — the fixture row keeps the
            // operator's committed disable only once; here the operator tx is
            // dropped uncommitted so the row stays clean for isolation).
            drop(operator_tx);
            operator_pool.close().await;
            let contender_tx = tokio::time::timeout(Duration::from_secs(10), contender)
                .await
                .expect("contender joins after the operator released the lock")
                .expect("contender task did not panic");
            drop(contender_tx);
        }
    }
}
