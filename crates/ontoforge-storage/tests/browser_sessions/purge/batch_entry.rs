//! The key/policy-independent batch entry point (L-01): direct store+clock
//! drive, examined/deleted semantics, and concurrency with a valid touch.

use std::sync::atomic::{AtomicUsize, Ordering};

use super::fixtures::{assert_unchanged, row};
use super::*;
use ontoforge_storage::browser_sessions::purge::{PurgeBatch, purge_expired_batch};

/// The batch entry point works with NO key ring and NO policy at all — the
/// keys/policy independence is proven structurally: the function signature
/// takes neither, and the scenario uses literal fixture rows whose bytes no
/// production sealing ever produced. Counting clock reads proves exactly one
/// fresh in-transaction sample per attempt.
async fn sc_batch_entry_independent(edit: &EditStore, inspect: &Inspect) {
    let mut due = row(1);
    due.idle_expires_at = 1001;
    let live = row(5);
    inspect.insert_session(&due).await;
    inspect.insert_session(&live).await;
    let clock = CountingTime {
        now: 1001,
        reads: AtomicUsize::new(0),
    };
    // No keys, no policy: the signature cannot even express them.
    let batch = purge_expired_batch(edit, &clock, 256).await;
    assert_eq!(
        batch,
        Ok(PurgeBatch {
            examined: 1,
            deleted: 1
        })
    );
    assert_eq!(
        clock.reads.load(Ordering::SeqCst),
        1,
        "one fresh clock read"
    );
    let remaining = inspect.stored().await;
    assert_eq!(remaining.len(), 1);
    assert_unchanged(&remaining[0], &live);
    // A second run finds nothing: examined/deleted are both zero and the
    // clock was read exactly once more — never cumulative across invocations.
    let batch = purge_expired_batch(edit, &clock, 256).await;
    assert_eq!(
        batch,
        Ok(PurgeBatch {
            examined: 0,
            deleted: 0
        })
    );
    assert_eq!(clock.reads.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn purge_batch_entry_independent_sqlite() {
    let t = support::sqlite_store().await;
    let inspect = Inspect::Sqlite(t.side_pool().await);
    sc_batch_entry_independent(&t.store, &inspect).await;
}

/// Two due rows in one batch: `examined == deleted == 2` is the baseline
/// shape. The `examined > deleted` case is inherently concurrent — a row must
/// be revived between the batch's own selection and its guarded delete — so
/// it cannot exist in a single-threaded SQLite scenario and is verified only
/// in the real-lock-wait PostgreSQL concurrency test below; no weaker shape
/// is claimed here.
async fn sc_two_due_rows_baseline(edit: &EditStore, inspect: &Inspect) {
    let mut first = row(1);
    first.idle_expires_at = 1001;
    let mut second = row(2);
    second.idle_expires_at = 1001;
    inspect.insert_session(&first).await;
    inspect.insert_session(&second).await;
    let clock = CountingTime {
        now: 1001,
        reads: AtomicUsize::new(0),
    };
    let batch = purge_expired_batch(edit, &clock, 256).await.unwrap();
    assert_eq!(
        (batch.examined, batch.deleted),
        (2, 2),
        "both rows are expired at 1001"
    );
    assert!(inspect.stored().await.is_empty());
}

#[tokio::test]
async fn purge_examined_deleted_baseline_sqlite() {
    let t = support::sqlite_store().await;
    let inspect = Inspect::Sqlite(t.side_pool().await);
    sc_two_due_rows_baseline(&t.store, &inspect).await;
}

/// The public method delegates to the same batch: identical outcome and
/// identical clock protocol as the direct entry point, and the counts are
/// its `deleted` projection — never double-counted across retries, since
/// only the final acknowledged attempt reports anything.
#[tokio::test]
async fn purge_method_delegates_with_identical_semantics_sqlite() {
    let t = support::sqlite_store().await;
    let inspect = Inspect::Sqlite(t.side_pool().await);
    let mut due = row(1);
    due.idle_expires_at = 1001;
    let live = row(5);
    inspect.insert_session(&due).await;
    inspect.insert_session(&live).await;
    let keys = SnapshotKeyRing::new(None, vec![]).unwrap();
    let pol = policy();
    let clock = CountingTime {
        now: 1001,
        reads: AtomicUsize::new(0),
    };
    let view = BrowserSessionEvidenceStore::new(&t.store, &keys, &pol, &clock);
    assert_eq!(view.purge_expired(256).await, Ok(1));
    assert_eq!(clock.reads.load(Ordering::SeqCst), 1);
    let remaining = inspect.stored().await;
    assert_eq!(remaining.len(), 1);
    assert_unchanged(&remaining[0], &live);
}

/// Invalid limits are configuration errors identical to the public method's,
/// with no clock read and no statement — including the zero and overflow
/// shapes, even when the table itself is missing.
async fn sc_batch_invalid_limit(edit: &EditStore, inspect: &Inspect, limit: usize) {
    inspect
        .exec("ALTER TABLE of_browser_session RENAME TO of_browser_session_unavailable")
        .await;
    let clock = CountingFailure(AtomicUsize::new(0));
    assert_eq!(
        purge_expired_batch(edit, &clock, limit).await.unwrap_err(),
        SessionStoreError::InvalidConfiguration
    );
    assert_eq!(clock.0.load(Ordering::SeqCst), 0, "must not read the clock");
}

#[tokio::test]
async fn purge_batch_invalid_limits_sqlite() {
    for limit in [0, 257, usize::MAX] {
        let t = support::sqlite_store().await;
        let inspect = Inspect::Sqlite(t.side_pool().await);
        sc_batch_invalid_limit(&t.store, &inspect, limit).await;
    }
}

/// A failing clock and a negative clock fail closed identically through the
/// batch entry point — and a missing table is Unavailable, never a deletion.
#[tokio::test]
async fn purge_batch_fail_closed_sqlite() {
    let t = support::sqlite_store().await;
    let inspect = Inspect::Sqlite(t.side_pool().await);
    let mut due = row(1);
    due.revoked_at = Some(-9);
    inspect.insert_session(&due).await;
    let before = inspect.stored().await;

    let failing = CountingFailure(AtomicUsize::new(0));
    assert_eq!(
        purge_expired_batch(&t.store, &failing, 1).await,
        Err(SessionStoreError::Unavailable)
    );
    assert_eq!(failing.0.load(Ordering::SeqCst), 1);

    let negative = CountingTime {
        now: -1,
        reads: AtomicUsize::new(0),
    };
    assert_eq!(
        purge_expired_batch(&t.store, &negative, 1).await,
        Err(SessionStoreError::Unavailable)
    );

    inspect
        .exec("ALTER TABLE of_browser_session RENAME TO of_browser_session_unavailable")
        .await;
    let clock = CountingTime {
        now: 1001,
        reads: AtomicUsize::new(0),
    };
    assert_eq!(
        purge_expired_batch(&t.store, &clock, 1).await,
        Err(SessionStoreError::Unavailable)
    );
    // Nothing was deleted through any of the failures.
    inspect
        .exec("ALTER TABLE of_browser_session_unavailable RENAME TO of_browser_session")
        .await;
    let after = inspect.stored().await;
    assert_eq!(after.len(), before.len());
    for (actual, expected) in after.iter().zip(before.iter()) {
        assert_unchanged(
            actual,
            &FixtureRow {
                session_id_hash: expected.session_id_hash.clone(),
                principal_id: expected.principal_id.clone(),
                generation: expected.generation.clone().try_into().unwrap(),
                revision: expected.revision.clone().try_into().unwrap(),
                created_at: expected.created_at,
                absolute_expires_at: expected.absolute_expires_at,
                last_activity_at: expected.last_activity_at,
                idle_expires_at: expected.idle_expires_at,
                identity_expires_at: expected.identity_expires_at,
                revoked_at: expected.revoked_at,
                snapshot: expected.snapshot.clone(),
            },
        );
    }
}

#[cfg(feature = "embedded-pg")]
mod pg {
    use super::*;

    #[tokio::test]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn purge_batch_entry_independent_pg() {
        let (_pg, url) = crate::pg::start_pg().await;
        let (store, inspect) = crate::pg::pg_store(&url).await;
        sc_batch_entry_independent(&store, &inspect).await;
    }

    /// Real-PostgreSQL concurrency: a valid touch committing inside the
    /// purge batch's own conflict window must never be double-counted and
    /// never be deleted — the exact scenario of `concurrency_pg` driven
    /// through the key/policy-independent entry point, proving the same
    /// guarded transaction backs both. The observer proves the real lock
    /// wait; the final row content is byte-identical to the touched shape.
    #[tokio::test]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn purge_batch_concurrent_touch_never_double_counts_pg() {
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
        let clock = std::sync::Arc::new(CountingTime {
            now: 1001,
            reads: AtomicUsize::new(0),
        });
        let actor_clock = std::sync::Arc::clone(&clock);
        let mut actor =
            tokio::spawn(async move { purge_expired_batch(&store, &*actor_clock, 1).await });
        // Observe the real DELETE lock wait before mutating the row.
        let observer_pool = sqlx::PgPool::connect(&url).await.unwrap();
        let observed = matches!(
            tokio::time::timeout(
                std::time::Duration::from_secs(10),
                async {
                    loop {
                        if let Ok(true) = sqlx::query_scalar::<_, bool>(
                            sqlx::AssertSqlSafe(
                                "SELECT EXISTS (SELECT 1 FROM pg_stat_activity \
                                 WHERE datname=current_database() AND pid<>pg_backend_pid() \
                                 AND state='active' AND wait_event_type='Lock' AND query ILIKE 'DELETE%' \
                                 AND position('of_browser_session' in query)>0)"
                                    .to_owned(),
                            ),
                        )
                        .fetch_one(&observer_pool)
                        .await
                        {
                            return true;
                        }
                        tokio::task::yield_now().await;
                    }
                },
            )
            .await,
            Ok(true)
        );
        // The valid touch: revision bump plus idle extension, committed before
        // the batch can proceed — precisely the concurrent revival of L-01.
        let changed = sqlx::query(sqlx::AssertSqlSafe(
            "UPDATE of_browser_session SET revision=$1, idle_expires_at=1300 \
             WHERE session_id_hash=$2"
                .to_owned(),
        ))
        .bind(vec![0u8, 0, 0, 0, 0, 0, 0, 10])
        .bind(&input.session_id_hash)
        .execute(&mut *blocker)
        .await
        .is_ok_and(|result| result.rows_affected() == 1);
        if changed {
            blocker.commit().await.unwrap();
        } else {
            blocker.rollback().await.unwrap();
        }
        let joined = tokio::time::timeout(std::time::Duration::from_secs(15), &mut actor).await;
        assert!(changed, "owned writer failed");
        assert!(observed, "the batch's DELETE lock wait was not observed");
        let batch = joined
            .expect("batch joins within the bound")
            .expect("batch task did not panic")
            .expect("the batch itself resolves successfully");
        // The examined/deleted semantics under concurrency, exactly: the final
        // acknowledged attempt either re-selected nothing after the conflict
        // retry or saw only already-revived content — in no build may a
        // deletion of the revived row be acknowledged, and never counted twice.
        assert_eq!(
            batch.deleted, 0,
            "the concurrently touched row is never deleted; examined/deleted: {batch:?}"
        );
        assert!(
            batch.deleted <= batch.examined,
            "deleted never exceeds examined: {batch:?}"
        );
        let remaining = inspect.stored().await;
        assert_eq!(remaining.len(), 1);
        assert_unchanged(&remaining[0], &expected);
        observer_pool.close().await;
    }

    /// Two independent purge workers over ONE shared PostgreSQL schema pair,
    /// each opening its own `EditStore` as a separate process would. Every
    /// worker loops the real batch entry point until an empty batch — the
    /// exact loop the host scheduler performs, driven here without the host
    /// so the two workers overlap arbitrarily against the real lock manager.
    /// The evidence layer is the batch entry point itself: what must hold is
    /// that the union of acknowledged deletions equals exactly the initial
    /// due-row count (never double-counted, never a live row) and the final
    /// table contains exactly the live rows. examined may legitimately exceed
    /// the row count because both workers can select the same candidates
    /// before either deletes; acknowledged deletions must not. Unlike
    /// `purge_batch_concurrent_touch_never_double_counts_pg`, which isolates
    /// ONE valid touch inside ONE batch's conflict window, this test proves
    /// the two-worker aggregate over real contention with no observer rigging.
    #[tokio::test]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn purge_two_workers_shared_pg_exact_totals_and_final_rows() {
        const DUE_COUNT: usize = 8;
        let (_pg, url) = crate::pg::start_pg().await;
        let (store, inspect, settings) = crate::pg::pg_store_full(&url).await;
        // One store per worker, as two processes would have. The schema pair
        // is shared: both workers contend over the same rows.
        let store_b = crate::pg::open_store_with(&settings).await;
        // Distinct due rows 1..=DUE_COUNT plus live rows with far-future
        // deadlines. Fixture tags must be distinct per row.
        for tag in 1_u8..=u8::try_from(DUE_COUNT).expect("small count") {
            let mut due = row(tag);
            due.idle_expires_at = 1001;
            inspect.insert_session(&due).await;
        }
        for tag in [0xf1_u8, 0xf2_u8] {
            let mut live = row(tag);
            live.idle_expires_at = 4_000_000_100;
            live.identity_expires_at = 4_000_000_200;
            live.absolute_expires_at = 4_000_000_300;
            inspect.insert_session(&live).await;
        }
        let worker = |store: std::sync::Arc<EditStore>| async move {
            let clock = CountingTime {
                now: 1001,
                reads: AtomicUsize::new(0),
            };
            let mut examined = 0usize;
            let mut deleted = 0usize;
            loop {
                let batch = purge_expired_batch(&store, &clock, 256)
                    .await
                    .expect("batch must not fail against a healthy pg store");
                examined += batch.examined;
                deleted += batch.deleted;
                if batch.examined == 0 {
                    break;
                }
            }
            (examined, deleted)
        };
        let first = tokio::spawn(worker(std::sync::Arc::new(store)));
        let second = tokio::spawn(worker(store_b));
        let ((examined_a, deleted_a), (examined_b, deleted_b)) =
            tokio::time::timeout(std::time::Duration::from_secs(60), async {
                (first.await.unwrap(), second.await.unwrap())
            })
            .await
            .expect("both workers join within the bound");
        let examined_total = examined_a + examined_b;
        let deleted_total = deleted_a + deleted_b;
        assert_eq!(
            deleted_total, DUE_COUNT,
            "every due row is acknowledged-deleted exactly once across both workers; \
             examined {examined_total}, deleted {deleted_total}"
        );
        assert!(
            examined_total >= deleted_total,
            "examined never trails deleted: examined {examined_total}, deleted {deleted_total}"
        );
        let remaining = inspect.stored().await;
        assert_eq!(remaining.len(), 2, "exactly the two live rows remain");
        for live_row in &remaining {
            assert!(
                live_row.idle_expires_at >= 4_000_000_000,
                "a survivor must be a live row, got idle_expires_at {}",
                live_row.idle_expires_at
            );
        }
    }
}
