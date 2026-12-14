//! `restore_and_touch`: bounded row load, typed evidence restore and the
//! guarded activity/idle/revision update of ADR-0033. No authentication,
//! login/cookie route, permission or revocation logic lives here.

use ontoforge_auth::session::{SessionTimeline, check_session_time};
use ontoforge_auth::session_identity::SessionIdentityEvidence;
use ontoforge_auth::session_snapshot::{
    IdentitySnapshotError, SessionRestoreState, restore_identity_snapshot,
};
use ontoforge_auth::{PrincipalId, session_crypto::SnapshotContext};
use sea_query::ExprTrait as _;

use super::{
    BrowserSessionEvidenceStore, MAX_ATTEMPTS, SessionStoreError, TABLE, classify_sqlx,
    derived_identity_deadline, digest_from_cookie, session_handle_guard,
};
use crate::sql_exit;

impl BrowserSessionEvidenceStore<'_> {
    /// Restores the sealed identity evidence of the session `cookie` names and
    /// touches its activity/idle deadlines when they advanced.
    ///
    /// The cookie is parsed and hashed before any database I/O. A committed
    /// mutation is never claimed as rolled back; a commit whose outcome is
    /// uncertain is `Unavailable`.
    ///
    /// # Errors
    /// [`SessionStoreError`] per the closed variants; an error does not imply
    /// no mutation happened.
    pub async fn restore_and_touch(
        &self,
        cookie: &str,
    ) -> Result<SessionIdentityEvidence, SessionStoreError> {
        let Some(digest) = digest_from_cookie(cookie) else {
            return Err(SessionStoreError::InvalidSession);
        };
        for attempt in 0..MAX_ATTEMPTS {
            match self.restore_attempt(&digest).await {
                Err(SessionStoreError::Conflict) if attempt + 1 < MAX_ATTEMPTS => {
                    tokio::task::yield_now().await;
                }
                out => return out,
            }
        }
        unreachable!("attempt bound returns")
    }

    async fn restore_attempt(
        &self,
        digest: &[u8; 32],
    ) -> Result<SessionIdentityEvidence, SessionStoreError> {
        let mut tx = sql_exit::begin_session_write(&self.store.db)
            .await
            .map_err(|e| classify_sqlx(&e))?;
        let (parsed, evidence, now1) = match self.locked_inner(&mut tx, digest).await {
            Ok(loaded) => loaded,
            Err(e) => {
                sql_exit::rollback(tx).await;
                return Err(e);
            }
        };
        let outcome = match self
            .validate_and_touch(&mut tx, digest, &parsed, &evidence, now1)
            .await
        {
            Ok(outcome) => outcome,
            Err(e) => {
                sql_exit::rollback(tx).await;
                return Err(e);
            }
        };
        // Commit uncertainty is Unavailable, never a retry into a second
        // acknowledged session.
        sql_exit::commit_session(tx)
            .await
            .map_err(|_| SessionStoreError::Unavailable)?;
        self.post_commit_validation(&outcome)?;
        Ok(evidence)
    }

    /// Row lock, validation clock, byte-shape checks, trusted context and the
    /// typed evidence restore inside `tx`. Every failure leaves the rollback
    /// to the caller so the error path is written exactly once.
    pub(crate) async fn locked_inner(
        &self,
        tx: &mut crate::store::WriteTx<'_>,
        digest: &[u8; 32],
    ) -> Result<(ParsedRow, SessionIdentityEvidence, i64), SessionStoreError> {
        sql_exit::set_session_lock_timeout(tx, self.lock_timeout_millis())
            .await
            .map_err(|e| classify_sqlx(&e))?;
        let loaded = sql_exit::load_session_for_update(tx, digest)
            .await
            .map_err(|e| classify_sqlx(&e))?;
        let Some(row) = loaded else {
            return Err(SessionStoreError::InvalidSession);
        };
        // Revocation presence rejects before any snapshot parsing/decryption.
        if row.revoked {
            return Err(SessionStoreError::InvalidSession);
        }
        let Some(parsed) = ParsedRow::parse(row) else {
            return Err(SessionStoreError::InvalidSession);
        };
        let ctx = SnapshotContext::new(
            &self.policy.epoch,
            digest,
            &parsed.pid,
            parsed.generation,
            parsed.created_at,
            parsed.absolute_expires_at,
            &self.policy.fingerprint,
        )
        .map_err(|_| SessionStoreError::InvalidSession)?;
        let state = SessionRestoreState {
            last_activity_at: parsed.last_activity_at,
            idle_expires_at: parsed.idle_expires_at,
            revoked_at: None,
        };
        // Fresh validation clock under the row lock, after every definitive
        // denial above, immediately before the typed restore that needs it.
        let now1 = self
            .clock
            .unix_seconds()
            .map_err(|_| SessionStoreError::Unavailable)?;
        let evidence = restore_identity_snapshot(self.keys, &ctx, state, now1, &parsed.snapshot)
            .map_err(map_restore_error)?;
        // The cached immutable deadline must equal the re-derived one exactly.
        let derived = derived_identity_deadline(evidence.times(), parsed.absolute_expires_at);
        if derived != Ok(parsed.identity_expires_at) {
            return Err(SessionStoreError::InvalidSession);
        }
        Ok((parsed, evidence, now1))
    }

    /// The mutation phase inside `tx`: a second fresh clock before mutation;
    /// regressing samples deny and the OLD timeline is validated before any
    /// idle renewal arithmetic, then the conditional guarded touch. Every
    /// failure leaves the rollback to the caller, the same contract
    /// `locked_inner` documents, so the error path is written exactly once.
    pub(crate) async fn validate_and_touch(
        &self,
        tx: &mut crate::store::WriteTx<'_>,
        digest: &[u8; 32],
        parsed: &ParsedRow,
        evidence: &SessionIdentityEvidence,
        now1: i64,
    ) -> Result<TouchOutcome, SessionStoreError> {
        let now2 = self
            .clock
            .unix_seconds()
            .map_err(|_| SessionStoreError::Unavailable)?;
        if now2 < now1 {
            return Err(SessionStoreError::InvalidSession);
        }
        let old = parsed.timeline(evidence);
        if check_session_time(&old, now2).is_err() {
            return Err(SessionStoreError::InvalidSession);
        }
        let new_activity = std::cmp::max(parsed.last_activity_at, now2);
        let Some(idle_base) = now2.checked_add(self.policy.idle_seconds) else {
            return Err(SessionStoreError::InvalidConfiguration);
        };
        let new_idle = std::cmp::max(
            parsed.idle_expires_at,
            std::cmp::min(
                std::cmp::min(idle_base, parsed.absolute_expires_at),
                parsed.identity_expires_at,
            ),
        );
        if new_activity != parsed.last_activity_at || new_idle != parsed.idle_expires_at {
            self.touch_row(tx, digest, parsed, new_activity, new_idle, now2)
                .await?;
        }
        Ok(TouchOutcome {
            new_activity,
            new_idle,
            now2,
            old_timeline: old,
        })
    }

    /// Fresh clock after commit; a regressing sample or a resulting timeline
    /// that is no longer eligible denies the evidence. The mutation (or
    /// no-op) may already be committed — that is not claimed as a rollback.
    pub(crate) fn post_commit_validation(
        &self,
        outcome: &TouchOutcome,
    ) -> Result<(), SessionStoreError> {
        let now3 = self
            .clock
            .unix_seconds()
            .map_err(|_| SessionStoreError::Unavailable)?;
        if now3 < outcome.now2 {
            return Err(SessionStoreError::InvalidSession);
        }
        let resulting = SessionTimeline {
            last_activity_at: outcome.new_activity,
            idle_expires_at: outcome.new_idle,
            ..outcome.old_timeline
        };
        check_session_time(&resulting, now3).map_err(|_| SessionStoreError::InvalidSession)
    }

    /// The guarded activity/idle/revision update inside `tx`; rollback is left
    /// to the caller. A lost optimistic guard or an exhausted revision is
    /// `Conflict`, never a stale success.
    async fn touch_row(
        &self,
        tx: &mut crate::store::WriteTx<'_>,
        digest: &[u8; 32],
        parsed: &ParsedRow,
        new_activity: i64,
        new_idle: i64,
        now2: i64,
    ) -> Result<(), SessionStoreError> {
        let Some(next_revision) = parsed.revision.checked_add(1) else {
            return Err(SessionStoreError::Conflict);
        };
        let update = sea_query::Query::update()
            .table(sea_query::Alias::new(TABLE))
            .value(sea_query::Alias::new("last_activity_at"), new_activity)
            .value(sea_query::Alias::new("idle_expires_at"), new_idle)
            .value(
                sea_query::Alias::new("revision"),
                next_revision.to_be_bytes().to_vec(),
            )
            .cond_where(session_handle_guard(
                digest,
                parsed.generation,
                parsed.revision,
            ))
            .and_where(sea_query::Expr::col(sea_query::Alias::new("revoked_at")).is_null())
            .and_where(sea_query::Expr::col(sea_query::Alias::new("last_activity_at")).lte(now2))
            .and_where(sea_query::Expr::col(sea_query::Alias::new("idle_expires_at")).gt(now2))
            .and_where(sea_query::Expr::col(sea_query::Alias::new("identity_expires_at")).gt(now2))
            .and_where(sea_query::Expr::col(sea_query::Alias::new("absolute_expires_at")).gt(now2))
            .to_owned();
        let built = sql_exit::build(&update, &*tx);
        let affected = sql_exit::execute_session(tx, built)
            .await
            .map_err(|e| classify_sqlx(&e))?;
        if affected != 1 {
            return Err(SessionStoreError::Conflict);
        }
        Ok(())
    }
}

fn map_restore_error(e: IdentitySnapshotError) -> SessionStoreError {
    use IdentitySnapshotError as E;
    match e {
        // Every authenticated-or-typed rejection collapses to one closed
        // denial: no distinct evidence/context oracle crosses the facade.
        E::EnvelopeRejected | E::SessionRejected | E::InvalidEvidence | E::ContextMismatch => {
            SessionStoreError::InvalidSession
        }
        E::ResourceUnavailable => SessionStoreError::Unavailable,
    }
}

/// The values the post-commit validation needs out of the mutation phase:
/// the resulting activity/idle deadlines, the mutation-phase clock sample and
/// the pre-mutation timeline. Carried, never recomputed, so the post-commit
/// step exists exactly once for both restore and the decision seam.
pub(crate) struct TouchOutcome {
    pub(crate) new_activity: i64,
    pub(crate) new_idle: i64,
    pub(crate) now2: i64,
    pub(crate) old_timeline: SessionTimeline,
}

/// A decoded bounded row after byte-shape validation, or rejection.
pub(crate) struct ParsedRow {
    pid: PrincipalId,
    generation: u64,
    revision: u64,
    created_at: i64,
    absolute_expires_at: i64,
    last_activity_at: i64,
    idle_expires_at: i64,
    identity_expires_at: i64,
    snapshot: Vec<u8>,
}

impl ParsedRow {
    /// Validates the bounded projection: present/binary counters, canonical
    /// first-pipe principal id, nonnegative ordered DDL time relationships.
    fn parse(row: sql_exit::BoundedSessionRow) -> Option<Self> {
        let principal = String::from_utf8(row.principal?).ok()?;
        let (issuer, subject) = principal.split_once('|')?;
        if issuer.is_empty() || subject.is_empty() {
            return None;
        }
        let pid = PrincipalId::new(issuer, subject);
        if pid.as_str() != principal {
            return None;
        }
        let generation = u64::from_be_bytes(row.generation?.try_into().ok()?);
        let revision = u64::from_be_bytes(row.revision?.try_into().ok()?);
        let created_at = row.created_at?;
        let absolute_expires_at = row.absolute_expires_at?;
        let last_activity_at = row.last_activity_at?;
        let idle_expires_at = row.idle_expires_at?;
        let identity_expires_at = row.identity_expires_at?;
        let ordered = created_at >= 0
            && created_at < absolute_expires_at
            && created_at <= last_activity_at
            && last_activity_at < idle_expires_at
            && idle_expires_at <= identity_expires_at
            && identity_expires_at <= absolute_expires_at;
        if !ordered {
            return None;
        }
        Some(Self {
            pid,
            generation,
            revision,
            created_at,
            absolute_expires_at,
            last_activity_at,
            idle_expires_at,
            identity_expires_at,
            snapshot: row.snapshot?,
        })
    }

    /// The canonical principal id of a validated row, for metadata reads
    /// keyed by principal. Crate-visible like the row itself.
    pub(crate) fn pid(&self) -> &PrincipalId {
        &self.pid
    }

    /// The stored absolute expiry deadline of the validated row — the
    /// creation-time cap written with the row, already proven ordered and
    /// nonnegative by the byte-shape validation above. Read-only exposure;
    /// no arithmetic or renewal applies here.
    pub(crate) fn absolute_expires_at(&self) -> i64 {
        self.absolute_expires_at
    }

    /// The stored timeline combined with evidence times (revocation already
    /// rejected before this point).
    fn timeline(&self, evidence: &SessionIdentityEvidence) -> SessionTimeline {
        let times = evidence.times();
        SessionTimeline {
            issued_at: times.issued_at,
            verified_at: times.verified_at,
            created_at: self.created_at,
            last_activity_at: self.last_activity_at,
            token_expires_at: times.token_expires_at,
            absolute_expires_at: self.absolute_expires_at,
            idle_expires_at: self.idle_expires_at,
            revoked_at: None,
        }
    }
}
