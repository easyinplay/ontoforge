//! Bounded expired-evidence cleanup; no runtime scheduling or authorization.

use sea_query::{Alias, Condition, Expr, ExprTrait, Order, Query};

use super::{
    BrowserSessionEvidenceStore, MAX_ATTEMPTS, SessionClock, SessionStoreError, TABLE,
    classify_sqlx,
};
use crate::sql_exit;
use crate::store::{EditStore, WriteTx};

impl BrowserSessionEvidenceStore<'_> {
    /// Purges at most `limit` eligible evidence rows.
    ///
    /// The inclusive limit is `1..=256`. Eligibility means any revocation
    /// marker or an idle, identity, or absolute deadline at/before the fresh
    /// clock. Rows are selected by identity deadline then stored digest and
    /// deleted only with their exact binary generation/revision and current
    /// eligibility. Keys and identity/ciphertext contents are not consulted.
    /// A malformed selected handle refuses the batch; it is not skipped.
    /// This does not schedule cleanup or erase WAL, old pages, or backups.
    ///
    /// # Errors
    /// Invalid limits are configuration errors. Other failures are closed
    /// [`SessionStoreError`] values; an error does not prove no mutation.
    /// A count describes this acknowledged invocation only, never cumulative
    /// deletions across unknown commit outcomes.
    pub async fn purge_expired(&self, limit: usize) -> Result<usize, SessionStoreError> {
        purge_expired_in(self.store, self.clock, limit).await
    }
}

/// The acknowledged outcome of one purge batch whose final attempt committed.
///
/// `examined` counts the candidate rows selected in that final acknowledged
/// attempt — never a database-engine scan and never an accumulation over the
/// retried attempts that preceded it. `deleted` counts the rows whose DELETE
/// that attempt acknowledged. `examined - deleted` covers rows concurrently
/// revived between selection and the guarded delete; it is not a failure
/// count and never double-counts acknowledged deletions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PurgeBatch {
    /// Candidate rows selected in the final acknowledged attempt.
    pub examined: usize,
    /// Rows whose DELETE the final acknowledged attempt acknowledged.
    pub deleted: usize,
}

/// The key/policy-independent batch entry point of expiry cleanup (L-01).
///
/// Purge selection and deletion never consult key material, the trusted
/// policy, or identity/ciphertext contents, so the batch is driven directly
/// by an edit store and a wall clock — the same guarded transaction,
/// fail-closed behavior, bounded retries and fresh in-transaction clock as
/// [`BrowserSessionEvidenceStore::purge_expired`], which delegates here.
///
/// # Errors
/// Invalid limits are configuration errors. Other failures are closed
/// [`SessionStoreError`] values; an error does not prove no mutation, and a
/// batch that fails carries no deletion count — neither zero nor a guess.
pub async fn purge_expired_batch(
    store: &EditStore,
    clock: &dyn SessionClock,
    limit: usize,
) -> Result<PurgeBatch, SessionStoreError> {
    if !(1..=256).contains(&limit) {
        return Err(SessionStoreError::InvalidConfiguration);
    }
    for attempt in 0..MAX_ATTEMPTS {
        match purge_attempt(store, clock, limit).await {
            Err(SessionStoreError::Conflict) if attempt + 1 < MAX_ATTEMPTS => {
                tokio::task::yield_now().await;
            }
            out => return out,
        }
    }
    unreachable!("attempt bound returns")
}

/// The count-only form of [`purge_expired_batch`] shared by both entry
/// points: the batch's acknowledged deletions, nothing about the rows
/// examined and revived in between.
async fn purge_expired_in(
    store: &EditStore,
    clock: &dyn SessionClock,
    limit: usize,
) -> Result<usize, SessionStoreError> {
    purge_expired_batch(store, clock, limit)
        .await
        .map(|batch| batch.deleted)
}

async fn purge_attempt(
    store: &EditStore,
    clock: &dyn SessionClock,
    limit: usize,
) -> Result<PurgeBatch, SessionStoreError> {
    let mut tx = sql_exit::begin_session_write(&store.db)
        .await
        .map_err(|e| classify_sqlx(&e))?;
    let batch = match purge_locked(store, clock, &mut tx, limit).await {
        Ok(batch) => batch,
        Err(error) => {
            sql_exit::rollback(tx).await;
            return Err(error);
        }
    };
    sql_exit::commit_session(tx)
        .await
        .map_err(|e| classify_sqlx(&e))?;
    Ok(batch)
}

async fn purge_locked(
    store: &EditStore,
    clock: &dyn SessionClock,
    tx: &mut WriteTx<'_>,
    limit: usize,
) -> Result<PurgeBatch, SessionStoreError> {
    sql_exit::set_session_lock_timeout(tx, lock_timeout_millis(store))
        .await
        .map_err(|e| classify_sqlx(&e))?;
    let now = clock
        .unix_seconds()
        .map_err(|_| SessionStoreError::Unavailable)?;
    if now < 0 {
        return Err(SessionStoreError::Unavailable);
    }
    let mut select = Query::select();
    for (projection, name) in sql_exit::purge_handle_projection(tx.backend())
        .into_iter()
        .zip(["session_id_hash", "generation", "revision"])
    {
        select.expr_as(projection, Alias::new(name));
    }
    select
        .from(Alias::new(TABLE))
        .cond_where(expiry_condition(now))
        .order_by(Alias::new("identity_expires_at"), Order::Asc)
        // Qualify the stored digest: the CASE output alias can be NULL.
        .order_by(
            (Alias::new(TABLE), Alias::new("session_id_hash")),
            Order::Asc,
        )
        .limit(
            limit
                .try_into()
                .map_err(|_| SessionStoreError::InvalidConfiguration)?,
        );
    let built = sql_exit::build(&select, &*tx);
    let rows = sql_exit::fetch_purge_handles(tx, built)
        .await
        .map_err(|e| classify_sqlx(&e))?;
    if rows.is_empty() {
        return Ok(PurgeBatch {
            examined: 0,
            deleted: 0,
        });
    }
    let selected_count = rows.len();
    let mut handles = Vec::with_capacity(selected_count);
    for row in rows {
        let [Some(digest), Some(generation), Some(revision)] = row else {
            return Err(SessionStoreError::Unavailable);
        };
        if digest.len() != 32 || generation.len() != 8 || revision.len() != 8 {
            return Err(SessionStoreError::Unavailable);
        }
        handles.push((digest, generation, revision));
    }
    let delete = Query::delete()
        .from_table(Alias::new(TABLE))
        .and_where(
            Expr::tuple([
                Expr::col(Alias::new("session_id_hash")),
                Expr::col(Alias::new("generation")),
                Expr::col(Alias::new("revision")),
            ])
            .in_tuples(handles),
        )
        .cond_where(expiry_condition(now))
        .to_owned();
    let built = sql_exit::build(&delete, &*tx);
    let affected = sql_exit::execute_session(tx, built)
        .await
        .map_err(|e| classify_sqlx(&e))?;
    let affected = usize::try_from(affected).map_err(|_| SessionStoreError::Unavailable)?;
    if affected > selected_count {
        return Err(SessionStoreError::Unavailable);
    }
    Ok(PurgeBatch {
        examined: selected_count,
        deleted: affected,
    })
}

fn lock_timeout_millis(store: &EditStore) -> u64 {
    u64::try_from(store.settings.lock_timeout.as_millis()).unwrap_or(u64::MAX)
}

fn expiry_condition(now: i64) -> Condition {
    Condition::any()
        .add(Expr::col(Alias::new("revoked_at")).is_not_null())
        .add(Expr::col(Alias::new("idle_expires_at")).lte(now))
        .add(Expr::col(Alias::new("identity_expires_at")).lte(now))
        .add(Expr::col(Alias::new("absolute_expires_at")).lte(now))
}
