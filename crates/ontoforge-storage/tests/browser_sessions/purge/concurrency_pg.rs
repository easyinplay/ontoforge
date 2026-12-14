//! Observe a real owned PG DELETE lock wait, then change the selected row.
//! This proves stale-row survival/fresh retry, not each tuple-guard term alone.

use std::sync::Arc;
use std::time::Duration;

use super::fixtures::{assert_unchanged, row};
use super::*;

const OBSERVE_DELETE: &str = "SELECT EXISTS (SELECT 1 FROM pg_stat_activity \
    WHERE datname=current_database() AND pid<>pg_backend_pid() \
    AND state='active' AND wait_event_type='Lock' AND query ILIKE 'DELETE%' \
    AND position('of_browser_session' in query)>0)";

async fn observe(pool: &sqlx::PgPool) -> bool {
    loop {
        if let Ok(true) =
            sqlx::query_scalar::<_, bool>(sqlx::AssertSqlSafe(OBSERVE_DELETE.to_owned()))
                .fetch_one(pool)
                .await
        {
            return true;
        }
        tokio::task::yield_now().await;
    }
}

#[tokio::test]
#[ignore = "needs --features embedded-pg; uses only cached local binaries"]
async fn purge_stale_selection_pg() {
    let (_pg, url) = crate::pg::start_pg().await;
    let (store, inspect) = crate::pg::pg_store(&url).await;
    let mut input = row(1);
    input.idle_expires_at = 1001;
    input.identity_expires_at = 1800;
    input.revision = [0, 0, 0, 0, 0, 0, 0, 9];
    let mut expected = row(1);
    expected.identity_expires_at = 1800;
    expected.idle_expires_at = 1300;
    expected.revision = [0, 0, 0, 0, 0, 0, 0, 10];
    inspect.insert_session(&input).await;
    let Inspect::Pg(pool) = &inspect else {
        unreachable!()
    };
    let mut blocker = pool.begin().await.unwrap();
    // SHARE admits the candidate SELECT, but blocks DELETE's table lock.
    sqlx::query(sqlx::AssertSqlSafe(
        "LOCK TABLE of_browser_session IN SHARE MODE".to_owned(),
    ))
    .execute(&mut *blocker)
    .await
    .unwrap();
    sqlx::query(sqlx::AssertSqlSafe(
        "SELECT 1 FROM of_browser_session FOR UPDATE".to_owned(),
    ))
    .fetch_one(&mut *blocker)
    .await
    .unwrap();
    let clock = Arc::new(CountingTime {
        now: 1001,
        reads: AtomicUsize::new(0),
    });
    let actor_clock = Arc::clone(&clock);
    let mut actor = tokio::spawn(async move {
        let keys = SnapshotKeyRing::new(None, vec![]).unwrap();
        let session_policy = policy();
        BrowserSessionEvidenceStore::new(&store, &keys, &session_policy, &*actor_clock)
            .purge_expired(1)
            .await
    });
    // No panic/unwrap from here until the blocker and actor are reclaimed.
    let observed = matches!(
        tokio::time::timeout(Duration::from_secs(10), observe(pool)).await,
        Ok(true)
    );
    let first_attempt = clock.reads.load(Ordering::SeqCst) == 1;
    // Models a writer that locked/sampled before idle expiry, then committed
    // its valid touch while purge's RR snapshot still contained rev9.
    let changed = if observed && first_attempt {
        sqlx::query(sqlx::AssertSqlSafe(
            "UPDATE of_browser_session SET revision=$1, idle_expires_at=1300 \
             WHERE session_id_hash=$2"
                .to_owned(),
        ))
        .bind(vec![0u8, 0, 0, 0, 0, 0, 0, 10])
        .bind(&input.session_id_hash)
        .execute(&mut *blocker)
        .await
        .is_ok_and(|result| result.rows_affected() == 1)
    } else {
        false
    };
    let released = if changed {
        blocker.commit().await.is_ok()
    } else {
        blocker.rollback().await.is_ok()
    };
    let joined = if let Ok(result) = tokio::time::timeout(Duration::from_secs(15), &mut actor).await
    {
        Some(result)
    } else {
        actor.abort();
        let _ = actor.await;
        None
    };
    assert!(
        observed && first_attempt,
        "fixture did not observe the first DELETE wait"
    );
    assert!(changed && released, "owned writer/release failed");
    let Some(Ok(result)) = joined else {
        panic!("purge actor did not join cleanly")
    };
    assert_eq!(result, Ok(0));
    assert_eq!(clock.reads.load(Ordering::SeqCst), 2);
    let remaining = inspect.stored().await;
    assert_eq!(remaining.len(), 1);
    assert_unchanged(&remaining[0], &expected);
}
