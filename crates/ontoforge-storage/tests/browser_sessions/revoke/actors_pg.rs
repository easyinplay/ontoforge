//! T6a PG observer: polls the owned local embedded instance until another
//! backend is Lock-waiting on our session table, proving a waiter. The
//! caller bounds the whole observation via `join_task`; EXISTS is a
//! boolean oracle, not a retry count or SQLSTATE proof. No production hook.

/// Root-authored observer SQL, ONLY against the owned ephemeral local PG:
/// is another backend actively Lock-waiting on a SELECT that names our
/// session table? The first actor is idle-in-transaction while its clock
/// is blocked; this owned instance has no other actor or observer.
const OBSERVER_SQL: &str = "SELECT EXISTS ( \
 SELECT 1 FROM pg_stat_activity \
 WHERE datname=current_database() AND pid<>pg_backend_pid() \
 AND state='active' AND wait_event_type='Lock' AND query ILIKE 'SELECT%' \
 AND position('of_browser_session' in query)>0 \
)";

/// Returns true once a Lock-waiting peer is observed; otherwise polls until
/// the caller's bound cancels it.
pub(super) async fn observe(pool: sqlx::PgPool) -> bool {
    loop {
        if let Ok(true) =
            sqlx::query_scalar::<_, bool>(sqlx::AssertSqlSafe(OBSERVER_SQL.to_owned()))
                .fetch_one(&pool)
                .await
        {
            return true;
        }
        tokio::task::yield_now().await;
    }
}
