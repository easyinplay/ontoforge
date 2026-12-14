//! `session_decision`: the coherent single-transaction authorization-decision
//! seam (261201-dws adjudication §5, ADR-0033 decision 9).
//!
//! One session-write transaction (PG `REPEATABLE READ` / SQLite `BEGIN
//! IMMEDIATE`) reads the decision's whole authoritative input tuple — the
//! session row (locked), the principal's disabled state, the active
//! definition and the stored scope — as one committed instant established
//! after decision start, and applies the guarded activity/idle touch exactly
//! as `restore_and_touch` does. The clock-ordering protocol exists exactly
//! once, in `restore.rs`'s shared helpers; the metadata reads sit between the
//! row-lock validation (`now1`) and the mutation phase (`now2`) without
//! reordering, duplicating or skipping any clock read.
//!
//! Two recorded design points, for the reviewer:
//!
//! - **The seam REPORTS `principal_disabled`; it never denies on it.** The
//!   401-plus-revocation enforcement mapping is P-05's concern (D-01 point
//!   3); a denying seam would hardcode enforcement into storage and make the
//!   piecemeal-cascade design point untestable. An absent principal record
//!   means NOT disabled — the flag only ever denies (D-01/D-03: `record_login`
//!   has no production caller yet, so rows may not exist).
//! - **Metadata-read failures map uniformly to `Unavailable`** with no
//!   `Conflict` differentiation. The read seams (`read_active_definition_in`,
//!   `load_scope_in`, `read_disabled_in`) return `StoreError`, which carries
//!   no SQLSTATE surface `classify_sqlx` could consume — and none is needed:
//!   RR serialization failure (`40001`) is impossible on lock-free snapshot
//!   reads that write nothing. The `40001` hazard attaches exclusively to the
//!   session row's `FOR UPDATE` plus guarded `UPDATE`, both of which travel
//!   the raw `sqlx::Error` path inside the shared helpers. Store corruption
//!   collapses to `Unavailable` for the same reason the restore facade
//!   collapses typed rejections: the decision facade must not distinguish
//!   "definition missing/corrupt" from "database down". An absent active
//!   definition (no reload ever run) is `Unavailable`, never
//!   `InvalidSession`: a missing definition is deployment state, not session
//!   state, and conflating them would let a reload gap masquerade as session
//!   denial.
//!
//! No advisory lock is taken (the RR snapshot provides coherence; the lock
//! would buy nothing and create inversion risk against `scope_apply`/`reload`)
//! and no compile happens here — `compile_scope`/`for_principal` are the
//! caller's post-commit concern. Nothing in this module grants authorization:
//! it carries the inputs of one decision, never the answer.

use std::fmt;
use std::sync::Arc;

use ontoforge_schema::ir::ScopeSet;

use super::{
    BrowserSessionEvidenceStore, MAX_ATTEMPTS, SessionStoreError, classify_sqlx, digest_from_cookie,
};
use crate::scope_store;
use crate::sql_exit;
use crate::store::ActiveDefinition;

/// The authoritative inputs of one authorization decision, read as one
/// committed instant: identity evidence, the principal's disabled state, the
/// active definition and the stored scope. No credential material beyond what
/// `restore_and_touch` returns.
pub struct SessionDecision {
    evidence: ontoforge_auth::session_identity::SessionIdentityEvidence,
    principal_disabled: bool,
    active: Arc<ActiveDefinition>,
    scope: ScopeSet,
    session_digest: [u8; 32],
    absolute_expires_at: i64,
    committed_idle_expires_at: i64,
}

impl SessionDecision {
    /// The restored identity evidence of the session, exactly as
    /// `restore_and_touch` returns it.
    #[must_use]
    pub fn evidence(&self) -> &ontoforge_auth::session_identity::SessionIdentityEvidence {
        &self.evidence
    }

    /// The trusted session-lookup digest this decision was taken against —
    /// the stable opaque identifier a session-bound proof is derived for.
    /// Carried only on a successful decision: a rejected or absent session
    /// yields no digest at all. Never the cookie, never logged.
    #[must_use]
    pub fn session_digest(&self) -> &[u8; 32] {
        &self.session_digest
    }

    /// Whether the principal record carries a nonnull `disabled_at` marker.
    /// An absent row is NOT disabled — the flag only ever denies.
    #[must_use]
    pub fn principal_disabled(&self) -> bool {
        self.principal_disabled
    }

    /// The active definition of the same committed instant.
    #[must_use]
    pub fn active(&self) -> &Arc<ActiveDefinition> {
        &self.active
    }

    /// The stored scope of the same committed instant.
    #[must_use]
    pub fn scope(&self) -> &ScopeSet {
        &self.scope
    }

    /// The stored absolute expiry deadline of the session row — the
    /// creation-time `created_at + absolute_seconds` cap the row was written
    /// with, validated by the byte-shape ordering rules before any use. A
    /// read-only fact of the same committed instant; no clock arithmetic and
    /// no renewal ever applies to it.
    #[must_use]
    pub fn absolute_expires_at(&self) -> i64 {
        self.absolute_expires_at
    }

    /// The committed post-touch idle deadline: the `new_idle` value the
    /// guarded mutation phase computed and committed (or retained when no
    /// renewal advanced it) inside this decision's transaction — the outcome
    /// the post-commit validation re-validated. Exactly the deadline the next
    /// request's expiry check will read; never recomputed and never derived
    /// from a second clock read.
    #[must_use]
    pub fn committed_idle_expires_at(&self) -> i64 {
        self.committed_idle_expires_at
    }
}

impl fmt::Debug for SessionDecision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SessionDecision([redacted])")
    }
}

impl BrowserSessionEvidenceStore<'_> {
    /// Restores the session `cookie` names and reads the decision's
    /// authoritative inputs in one transaction: the session row (locked), the
    /// principal's disabled state, the active definition and the stored scope
    /// — one committed instant on both backends (PG REPEATABLE READ / SQLite
    /// BEGIN IMMEDIATE). Applies the guarded activity/idle touch exactly as
    /// `restore_and_touch` does.
    ///
    /// An absent principal record means NOT disabled; the flag only ever denies.
    /// `None`-active-definition (no reload ever run) is `Unavailable` — a
    /// decision against no definition is no decision.
    ///
    /// # Errors
    /// [`SessionStoreError`] per the closed variants; an error does not imply
    /// no mutation happened.
    pub async fn session_decision(
        &self,
        cookie: &str,
    ) -> Result<SessionDecision, SessionStoreError> {
        let Some(digest) = digest_from_cookie(cookie) else {
            return Err(SessionStoreError::InvalidSession);
        };
        // The five-line retry idiom of create/restore, duplicated per the
        // project's established tolerance: a third extracted generic would
        // hide control flow behind a closure for no measurable win.
        for attempt in 0..MAX_ATTEMPTS {
            match self.decision_attempt(&digest).await {
                Err(SessionStoreError::Conflict) if attempt + 1 < MAX_ATTEMPTS => {
                    tokio::task::yield_now().await;
                }
                out => return out,
            }
        }
        unreachable!("attempt bound returns")
    }

    async fn decision_attempt(
        &self,
        digest: &[u8; 32],
    ) -> Result<SessionDecision, SessionStoreError> {
        let mut tx = sql_exit::begin_session_write(&self.store.db)
            .await
            .map_err(|e| classify_sqlx(&e))?;
        let outcome = async {
            // Step order inside one RR snapshot is content-irrelevant; this
            // sequence is cheapest-first and keeps the session row lock ahead
            // of every metadata read, exactly as the revocation-invalidation
            // protocol requires.
            let (parsed, evidence, now1) = self.locked_inner(&mut tx, digest).await?;
            let principal_disabled = scope_store::read_disabled_in(&mut tx, parsed.pid().as_str())
                .await
                .map_err(|_| SessionStoreError::Unavailable)?;
            let active = sql_exit::read_active_definition_in(&mut tx)
                .await
                .map_err(|_| SessionStoreError::Unavailable)?
                .ok_or(SessionStoreError::Unavailable)?;
            let scope = scope_store::load_scope_in(&mut tx)
                .await
                .map_err(|_| SessionStoreError::Unavailable)?;
            let outcome = self
                .validate_and_touch(&mut tx, digest, &parsed, &evidence, now1)
                .await?;
            Ok((
                evidence,
                principal_disabled,
                active,
                scope,
                outcome,
                parsed.absolute_expires_at(),
            ))
        }
        .await;
        let (evidence, principal_disabled, active, scope, outcome, absolute_expires_at) =
            match outcome {
                Ok(parts) => parts,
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
        Ok(SessionDecision {
            evidence,
            principal_disabled,
            active: Arc::new(active),
            scope,
            session_digest: *digest,
            absolute_expires_at,
            committed_idle_expires_at: outcome.new_idle,
        })
    }
}
