//! `revoke_digest`: guarded terminal revocation of a persisted session row
//! (ADR-0033). The digest handle is not a credential; this module grants no
//! authentication, authorization, login/cookie route, purge or audit. Only
//! the bounded generation/revision/revoked metadata is ever loaded: keys,
//! principal, lifetime and ciphertext are never consulted.

use sea_query::ExprTrait as _;

use super::{
    BrowserSessionEvidenceStore, MAX_ATTEMPTS, SessionStoreError, TABLE, classify_sqlx,
    digest_from_cookie, session_handle_guard,
};
use crate::sql_exit;
use crate::store::WriteTx;

impl BrowserSessionEvidenceStore<'_> {
    /// Sets the `revoked_at` marker and advances `revision` on the session
    /// `digest` names; a revision already at `u64::MAX` stays at `MAX` while
    /// the marker is set. Every other persisted field stays unchanged.
    /// Missing or already-revoked rows are acknowledged no-ops: no clock read
    /// or mutation, and an existing marker/revision is preserved.
    ///
    /// The digest is a storage handle, not a secret: this method accepts a
    /// digest only and never parses a cookie. A commit whose outcome is
    /// uncertain is `Unavailable`, never retried into a second acknowledged
    /// write.
    ///
    /// # Errors
    /// [`SessionStoreError`] per the closed variants; an error does not imply
    /// no mutation happened.
    pub async fn revoke_digest(&self, digest: &[u8; 32]) -> Result<(), SessionStoreError> {
        for attempt in 0..MAX_ATTEMPTS {
            match self.revoke_attempt(digest).await {
                Err(SessionStoreError::Conflict) if attempt + 1 < MAX_ATTEMPTS => {
                    tokio::task::yield_now().await;
                }
                out => return out,
            }
        }
        unreachable!("attempt bound returns")
    }

    /// Revokes the session the canonical v1 `cookie` names: the private
    /// parser digests it, then this delegates to `revoke_digest`. Malformed
    /// input is an acknowledged no-op that returns before any database I/O
    /// or clock read; this is a storage facade, not a login/logout or
    /// authorization route.
    ///
    /// # Errors
    /// [`SessionStoreError`] per the closed variants; an error does not imply
    /// no mutation happened.
    pub async fn revoke_cookie(&self, cookie: &str) -> Result<(), SessionStoreError> {
        let Some(digest) = digest_from_cookie(cookie) else {
            return Ok(());
        };
        self.revoke_digest(&digest).await
    }

    async fn revoke_attempt(&self, digest: &[u8; 32]) -> Result<(), SessionStoreError> {
        let mut tx = sql_exit::begin_session_write(&self.store.db)
            .await
            .map_err(|e| classify_sqlx(&e))?;
        match self.revoke_locked(&mut tx, digest).await {
            Ok(()) => {}
            Err(e) => {
                sql_exit::rollback(tx).await;
                return Err(e);
            }
        }
        // Commit uncertainty is Unavailable; a commit error never proves the
        // marker was rolled back, so it is never retried.
        sql_exit::commit_session(tx)
            .await
            .map_err(|_| SessionStoreError::Unavailable)
    }

    /// Bounded metadata load, fresh post-lock clock and the single guarded
    /// UPDATE inside `tx`. Every failure leaves the rollback to the caller.
    async fn revoke_locked(
        &self,
        tx: &mut WriteTx<'_>,
        digest: &[u8; 32],
    ) -> Result<(), SessionStoreError> {
        sql_exit::set_session_lock_timeout(tx, self.lock_timeout_millis())
            .await
            .map_err(|e| classify_sqlx(&e))?;
        let Some(row) = sql_exit::load_revocation_for_update(tx, digest)
            .await
            .map_err(|e| classify_sqlx(&e))?
        else {
            // Absent digest is an idempotent no-op: no mutation, no clock
            // read, still committed coherently.
            return Ok(());
        };
        if row.revoked {
            // Any existing non-NULL marker wins, even a future or negative
            // one: preserve it and its revision exactly without reading the
            // marker value, decrypting or touching any other column.
            return Ok(());
        }
        // The guarded write needs exact u64 generation/revision; a bounded
        // projection that lost either is operator-repair territory, never a
        // silent skip.
        let generation =
            exact_u64(row.generation.as_deref()).ok_or(SessionStoreError::Unavailable)?;
        let revision = exact_u64(row.revision.as_deref()).ok_or(SessionStoreError::Unavailable)?;
        // Fresh clock only after the row lock is held; a failing or negative
        // clock denies the write.
        let now = self
            .clock
            .unix_seconds()
            .map_err(|_| SessionStoreError::Unavailable)?;
        if now < 0 {
            return Err(SessionStoreError::Unavailable);
        }
        // Terminal hold: a row already at u64::MAX keeps FF8 while the
        // marker is set; it never wraps and never loses the revocation.
        let next_revision = revision.saturating_add(1);
        let update = sea_query::Query::update()
            .table(sea_query::Alias::new(TABLE))
            .value(sea_query::Alias::new("revoked_at"), now)
            .value(
                sea_query::Alias::new("revision"),
                next_revision.to_be_bytes().to_vec(),
            )
            .cond_where(session_handle_guard(digest, generation, revision))
            .and_where(sea_query::Expr::col(sea_query::Alias::new("revoked_at")).is_null())
            .to_owned();
        let built = sql_exit::build(&update, &*tx);
        let affected = sql_exit::execute_session(tx, built)
            .await
            .map_err(|e| classify_sqlx(&e))?;
        match affected {
            1 => Ok(()),
            // The row was locked FOR UPDATE, so zero means a suppressing
            // trigger or a lost optimistic guard: never a stale success.
            0 => Err(SessionStoreError::Conflict),
            _ => Err(SessionStoreError::Unavailable),
        }
    }
}

/// Decodes an exact 8-byte big-endian u64 from the bounded projection;
/// `None` when the column fell outside its type/length guard.
fn exact_u64(bytes: Option<&[u8]>) -> Option<u64> {
    Some(u64::from_be_bytes(bytes?.try_into().ok()?))
}
