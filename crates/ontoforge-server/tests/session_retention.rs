//! P-12b step 1 — the natural runtime RED of the browser-session retention
//! scheduler, authored before any production change (task plan
//! `.planning/quick/261206-v1y-phase-13-p-12b-session-retention-schedul/`).
//!
//! One file-backed isolated SQLite store, synthetic due/live rows written as
//! literal opaque fixture bytes (never production creation output, no console
//! login, no session keys, no keyring or policy configuration anywhere), then
//! one full `ServerHost` start/serve/stop lifecycle through the existing
//! public API. No manual purge is invoked anywhere in this test.
//!
//! RED contract: the host must start and stop cleanly in every build — those
//! assertions are harness invariants, never the RED. The RED is exactly one
//! assertion: the due row must be gone after the host lifecycle because the
//! host-owned retention scheduler purged it. Today no such integration
//! exists, so the due row survives and that one assertion fails at runtime.
//! Everything else passing isolates the failure to the missing background
//! integration and nothing else.

#[path = "support/mod.rs"]
mod support;

use std::sync::Arc;
use std::time::Duration;

use ontoforge_storage::store::sqlite_connect_options;
use sqlx::Row;
use support::fixture;
use tokio::sync::oneshot;

/// Distinctive digest tags; rows are literal fixture bytes, never sealed
/// production snapshots, so no key material enters this test.
const DUE_DIGEST: [u8; 32] = [0x0d; 32];
const LIVE_DIGEST: [u8; 32] = [0x1e; 32];
const PRINCIPAL: [u8; 3] = [0xff; 3];
const GENERATION: [u8; 8] = [0x80, 0, 0, 0, 0, 0, 0, 0];
const REVISION: [u8; 8] = [0xff; 8];
const SNAPSHOT: [u8; 1] = [1];

/// Inserts one externally prepared `of_browser_session` row. The DDL column
/// order is fixed by migration `0007_browser_sessions.sql`; every value is
/// bound, never interpolated. `created_at`/`last_activity_at` pin to 1000 so
/// the table CHECK ordering constraints hold for both fixture shapes.
async fn insert_row(
    pool: &sqlx::SqlitePool,
    digest: [u8; 32],
    idle_expires_at: i64,
    identity_expires_at: i64,
    absolute_expires_at: i64,
) {
    sqlx::query("INSERT INTO of_browser_session VALUES (?,?,?,?,?,?,?,?,?,?,?)")
        .bind(digest.as_slice())
        .bind(PRINCIPAL.as_slice())
        .bind(GENERATION.as_slice())
        .bind(REVISION.as_slice())
        .bind(1_000_i64)
        .bind(absolute_expires_at)
        .bind(1_000_i64)
        .bind(idle_expires_at)
        .bind(identity_expires_at)
        .bind(None::<i64>)
        .bind(SNAPSHOT.as_slice())
        .execute(pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn host_retention_purges_due_rows_and_keeps_live_rows() {
    let f = fixture().await;
    // The RED precondition: this host carries no console login assembly, no
    // session keys and no browser-session policy. Retention must therefore be
    // key/policy independent — and today nothing at all consumes the rows.
    assert!(
        f.host.browser_session_keys.is_none(),
        "fixture precondition: no session keys"
    );
    assert!(
        f.host.browser_session_policy.is_none(),
        "fixture precondition: no session policy"
    );
    assert!(
        f.host.console_login_assembly.runtime().is_none(),
        "fixture precondition: no console login runtime"
    );

    let pool = sqlx::SqlitePool::connect_with(sqlite_connect_options(&f.path))
        .await
        .unwrap();
    // Due: every deadline far in the past of any real wall clock, so the row
    // is purge-eligible in every build once a scheduler exists.
    insert_row(&pool, DUE_DIGEST, 1_001, 1_002, 1_003).await;
    // Live: deadlines near year 2096, never reached during any test run.
    insert_row(
        &pool,
        LIVE_DIGEST,
        4_000_000_000,
        4_000_000_100,
        4_000_000_200,
    )
    .await;

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (stop, rx) = oneshot::channel();
    let task = tokio::spawn(Arc::new(f.host).serve(listener, async move {
        let _ = rx.await;
    }));
    tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            if tokio::net::TcpStream::connect(url.strip_prefix("http://").unwrap())
                .await
                .is_ok()
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("harness invariant: the host listener must start");
    let health = reqwest::get(format!("{url}/health")).await.unwrap();
    assert_eq!(
        health.status(),
        reqwest::StatusCode::OK,
        "harness invariant: the host must serve once started"
    );

    stop.send(()).unwrap();
    let outcome = task.await.unwrap();
    assert!(
        outcome.is_ok(),
        "harness invariant: the host lifecycle must stop cleanly even before \
         the retention scheduler exists; got {outcome:?}"
    );

    let remaining: Vec<Vec<u8>> =
        sqlx::query_scalar("SELECT session_id_hash FROM of_browser_session")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert!(
        remaining.iter().any(|d| d.as_slice() == LIVE_DIGEST),
        "live rows must survive every retention pass; remaining digests: {remaining:?}"
    );
    assert!(
        !remaining.iter().any(|d| d.as_slice() == DUE_DIGEST),
        "the due row must have been purged by the host-owned retention scheduler \
         during the serve lifecycle; it survived because ServerHost has no purge \
         integration yet — this assertion failure is the natural RED of P-12b \
         step 1, proving exactly the missing background integration"
    );
    pool.close().await;
}

// ---------------------------------------------------------------------------
// Step 4 verification — deterministic scheduler behavior plus real-backend
// concurrency. The fixture rows below are the same literal opaque bytes as in
// the lifecycle test: never production creation output, never key material.
// ---------------------------------------------------------------------------

/// Reads every column of the rows selected by digest, for unchanged-content
/// comparison across a concurrent purge.
async fn read_rows(
    pool: &sqlx::SqlitePool,
) -> Vec<(
    Vec<u8>,
    Vec<u8>,
    Vec<u8>,
    Vec<u8>,
    i64,
    i64,
    i64,
    i64,
    i64,
    Option<i64>,
    Vec<u8>,
)> {
    sqlx::query(
        "SELECT session_id_hash, principal_id, generation, revision, created_at, \
         absolute_expires_at, last_activity_at, idle_expires_at, identity_expires_at, \
         revoked_at, snapshot FROM of_browser_session ORDER BY session_id_hash",
    )
    .fetch_all(pool)
    .await
    .unwrap()
    .iter()
    .map(|r| {
        (
            r.get::<Vec<u8>, _>(0),
            r.get::<Vec<u8>, _>(1),
            r.get::<Vec<u8>, _>(2),
            r.get::<Vec<u8>, _>(3),
            r.get::<i64, _>(4),
            r.get::<i64, _>(5),
            r.get::<i64, _>(6),
            r.get::<i64, _>(7),
            r.get::<i64, _>(8),
            r.get::<Option<i64>, _>(9),
            r.get::<Vec<u8>, _>(10),
        )
    })
    .collect()
}

/// Counts currently stored rows.
async fn row_count(pool: &sqlx::SqlitePool) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM of_browser_session")
        .fetch_one(pool)
        .await
        .unwrap()
}

/// The shared host harness: rows already written, serve in progress, returns
/// the running pieces the scenario manipulates. Never asserts anything —
/// scenarios own their assertions. The fixture's temporary directory must
/// outlive the host, so it is carried here even though nothing reads it.
struct RunningHost {
    stop: oneshot::Sender<()>,
    task: tokio::task::JoinHandle<Result<(), ontoforge_server::HostError>>,
    pool: sqlx::SqlitePool,
    _dir: tempfile::TempDir,
}

async fn serve_with_rows(rows: &[([u8; 32], i64, i64, i64)]) -> RunningHost {
    let f = fixture().await;
    let pool = sqlx::SqlitePool::connect_with(sqlite_connect_options(&f.path))
        .await
        .unwrap();
    for (digest, idle, identity, absolute) in rows {
        insert_row(&pool, *digest, *idle, *identity, *absolute).await;
    }
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (stop, rx) = oneshot::channel();
    let host = Arc::new(f.host);
    let task = tokio::spawn(host.serve(listener, async move {
        let _ = rx.await;
    }));
    tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            if tokio::net::TcpStream::connect(url.strip_prefix("http://").unwrap())
                .await
                .is_ok()
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("host listener starts");
    RunningHost {
        stop,
        task,
        pool,
        _dir: f.dir,
    }
}

impl RunningHost {
    /// Signals shutdown exactly once and joins the host within the bounded
    /// window — even when the scenario's assertions failed earlier, because
    /// the host task must never leak into other tests.
    async fn cleanup(self) {
        let Self {
            stop, task, pool, ..
        } = self;
        let _ = stop.send(());
        let outcome = tokio::time::timeout(Duration::from_secs(15), task).await;
        pool.close().await;
        assert!(
            matches!(outcome, Ok(Ok(Ok(())))),
            "the host lifecycle must stop cleanly in every scenario"
        );
    }
}

/// The host must purge due rows regardless of whether readiness was ever
/// observed: readiness never blocks on purge, so the purge must not block on
/// readiness either. This scenario never requests `/health` at all — the
/// scheduler runs without any request traffic.
#[tokio::test]
async fn purge_does_not_depend_on_readiness_or_traffic() {
    let host = serve_with_rows(&[(DUE_DIGEST, 1_001, 1_002, 1_003)]).await;
    // Zero requests issued. Wait a bounded window for the background purge to
    // remove the row, then shut down even when the wait fails.
    let purged = tokio::time::timeout(Duration::from_secs(8), async {
        loop {
            if row_count(&host.pool).await == 0 {
                break true;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap_or(false);
    host.cleanup().await;
    assert!(
        purged,
        "the post-boot purge must remove due rows with zero request traffic"
    );
}

/// Live-row content preservation across the full lifecycle: the purge must
/// leave every byte of a non-eligible row untouched, verified over all eleven
/// columns — not merely the row's survival.
#[tokio::test]
async fn live_row_content_is_byte_identical_after_lifecycle() {
    let live: ([u8; 32], i64, i64, i64) =
        (LIVE_DIGEST, 4_000_000_000, 4_000_000_100, 4_000_000_200);
    let host = serve_with_rows(&[live, (DUE_DIGEST, 1_001, 1_002, 1_003)]).await;
    let before = read_rows(&host.pool).await;
    assert_eq!(before.len(), 2);
    let purged = tokio::time::timeout(Duration::from_secs(8), async {
        loop {
            if row_count(&host.pool).await == 1 {
                break true;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap_or(false);
    assert!(purged, "the due row is purged within the bounded window");
    let after = read_rows(&host.pool).await;
    assert_eq!(after.len(), 1, "exactly the live row remains");
    assert_eq!(
        after[0], before[1],
        "every byte of the live row is unchanged by retention"
    );
    host.cleanup().await;
}

/// Failure-stop verification: a batch failure must stop that run and must
/// not wedge the host — the host keeps serving, and its shutdown stays clean.
/// The failure is induced DETERMINISTICALLY: the owned suppressor trigger is
/// armed BEFORE the host starts, so the post-boot batch necessarily hits it.
/// The trigger silently suppresses DELETEs, which the fail-closed purge
/// transaction observes as a zero-affected-rows outcome — a definite batch
/// failure, never a deletion and never a claimed count.
#[tokio::test]
async fn batch_failure_stops_the_run_without_wedging_the_host() {
    let f = fixture().await;
    let pool = sqlx::SqlitePool::connect_with(sqlite_connect_options(&f.path))
        .await
        .unwrap();
    insert_row(&pool, DUE_DIGEST, 1_001, 1_002, 1_003).await;
    // Arm BEFORE serving: the post-boot batch deterministically hits the
    // suppressor regardless of task interleaving.
    sqlx::query(
        "CREATE TRIGGER suppress_retention BEFORE DELETE ON of_browser_session \
         BEGIN SELECT RAISE(IGNORE); END",
    )
    .execute(&pool)
    .await
    .unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (stop, rx) = oneshot::channel();
    let host = Arc::new(f.host);
    let task = tokio::spawn(host.serve(listener, async move {
        let _ = rx.await;
    }));
    tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            if tokio::net::TcpStream::connect(url.strip_prefix("http://").unwrap())
                .await
                .is_ok()
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("host listener starts");

    // Bounded window for the suppressed post-boot batch to fail closed: the
    // row must STILL exist because the trigger suppresses the DELETE and the
    // batch failure never deletes anything. Waiting long enough that the
    // post-boot run certainly attempted its batch (the store pool is instant
    // on SQLite), then checking the row's survival, proves the failure path
    // did not delete.
    tokio::time::sleep(Duration::from_millis(500)).await;
    let survived: Vec<Vec<u8>> =
        sqlx::query_scalar("SELECT session_id_hash FROM of_browser_session")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert!(
        survived.iter().any(|d| d.as_slice() == DUE_DIGEST),
        "a suppressed batch never deletes the row — failure is not a deletion"
    );
    // The host still serves: readiness and shutdown are unaffected by batch
    // outcomes — the scheduler exists precisely so that cleanup failure is
    // not host failure.
    let health = reqwest::get(format!("{url}/health")).await.unwrap();
    assert_eq!(health.status(), reqwest::StatusCode::OK);
    // Disarm before shutdown so no permanent corruption leaks into the
    // host's final lifecycle stages.
    sqlx::query("DROP TRIGGER suppress_retention")
        .execute(&pool)
        .await
        .unwrap();
    let _ = stop.send(());
    let outcome = tokio::time::timeout(Duration::from_secs(15), task).await;
    assert!(
        matches!(outcome, Ok(Ok(Ok(())))),
        "the host lifecycle must stop cleanly after a batch failure"
    );
    pool.close().await;
}

/// Shutdown verification: when shutdown is signalled while rows are still
/// due, the lifecycle completes cleanly within the host deadline and no
/// detached task survives — proven by the serve future itself completing
/// (its internal join of the scheduler is part of the lifecycle).
#[tokio::test]
async fn shutdown_with_due_rows_completes_the_lifecycle() {
    let host = serve_with_rows(&[(DUE_DIGEST, 1_001, 1_002, 1_003)]).await;
    // Do not wait for any purge: shutdown must never depend on batch progress.
    host.cleanup().await;
}

/// Early listener exit: when the axum serve future ends on its own (the
/// listener closes), the retention task must still be joined — the same
/// shutdown path covers it, and the host future resolves rather than hanging.
/// There is no public way to close the listener from outside, so this uses
/// the documented early-exit analogue: shutdown signalled before the purge
/// could even start, with the strictest possible timing.
#[tokio::test]
async fn immediate_shutdown_before_any_batch_completes() {
    let f = fixture().await;
    let pool = sqlx::SqlitePool::connect_with(sqlite_connect_options(&f.path))
        .await
        .unwrap();
    insert_row(&pool, DUE_DIGEST, 1_001, 1_002, 1_003).await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (stop, rx) = oneshot::channel();
    let host = Arc::new(f.host);
    let task = tokio::spawn(host.serve(listener, async move {
        let _ = rx.await;
    }));
    // Signal shutdown immediately — racing the post-boot batch itself.
    stop.send(()).unwrap();
    let outcome = tokio::time::timeout(Duration::from_secs(15), task).await;
    assert!(
        matches!(outcome, Ok(Ok(Ok(())))),
        "immediate shutdown must complete the host lifecycle"
    );
    pool.close().await;
}

// ---------------------------------------------------------------------------
// Step 4b — two independent workers against the same store. A worker here is
// the same real batch entry point the host scheduler drives
// (`purge_expired_batch`), run as two independent concurrent tasks over one
// shared edit store. The evidence layer is the batch entry point: scheduler
// control flow (periodic/timeout/shutdown timing) is proven in the private
// loop tests of `src/session_retention.rs` without a database, and what this
// layer must prove is that two real workers competing for the same rows
// produce exactly the union of acknowledged deletions and the exact final
// row set — never double-counted and never a deleted live row. The pg
// equivalent lives in the storage crate next to the real lock-wait observer.
// ---------------------------------------------------------------------------

/// Two workers over one shared SQLite store, due rows sharded across enough
/// rows that both workers have work. Each worker loops the real batch entry
/// point until a batch reports zero examined — exactly the loop the host
/// scheduler performs, driven here without the host so the two workers can
/// overlap arbitrarily. The totals must satisfy: `examined_total >= deleted_total`,
/// `deleted_total == initial_due_count`, and the final table holds exactly the
/// live rows. examined may exceed the row count when both workers select the
/// same rows before either deletes (examined counts candidates selected, not
/// distinct rows); deleted must never exceed it.
#[tokio::test]
async fn two_workers_sqlite_exact_totals_and_final_rows() {
    const DUE_COUNT: usize = 8;
    let f = fixture().await;
    let pool = sqlx::SqlitePool::connect_with(sqlite_connect_options(&f.path))
        .await
        .unwrap();
    // Distinct due digests 0x0d..0x14 plus the live sentinel.
    for tag in 0x0d_u8..(0x0d_u8 + u8::try_from(DUE_COUNT).expect("small count")) {
        insert_row(&pool, [tag; 32], 1_001, 1_002, 1_003).await;
    }
    insert_row(
        &pool,
        LIVE_DIGEST,
        4_000_000_000,
        4_000_000_100,
        4_000_000_200,
    )
    .await;

    let worker = |store: Arc<ontoforge_storage::store::EditStore>| async move {
        let clock = ontoforge_storage::browser_sessions::SystemSessionClock;
        let mut examined = 0usize;
        let mut deleted = 0usize;
        loop {
            let batch = ontoforge_storage::browser_sessions::purge::purge_expired_batch(
                &store, &clock, 256,
            )
            .await
            .expect("batch must not fail against a healthy isolated store");
            examined += batch.examined;
            deleted += batch.deleted;
            if batch.examined == 0 {
                break;
            }
        }
        (examined, deleted)
    };
    let first = tokio::spawn(worker(Arc::clone(&f.host.store)));
    let second = tokio::spawn(worker(Arc::clone(&f.host.store)));
    let ((examined_a, deleted_a), (examined_b, deleted_b)) =
        tokio::time::timeout(Duration::from_secs(30), async {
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
    assert!(
        deleted_total <= DUE_COUNT,
        "acknowledged deletions never double-count a row"
    );
    let remaining: Vec<Vec<u8>> =
        sqlx::query_scalar("SELECT session_id_hash FROM of_browser_session")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(remaining.len(), 1, "exactly the live row remains");
    assert!(
        remaining.iter().any(|d| d.as_slice() == LIVE_DIGEST),
        "the survivor is the live row; remaining digests: {remaining:?}"
    );
    pool.close().await;
}

/// The same two-worker shape over two INDEPENDENT SQLite stores: each worker
/// owns its store, so acknowledged totals are trivially exact and there is no
/// interaction — the point is that the worker protocol itself (loop until an
/// empty batch) is sound per-store. The SHARED-store test above is the one
/// that proves concurrency correctness; this pins the per-store accounting
/// the shared case then stresses.
#[tokio::test]
async fn two_independent_sqlite_stores_exact_per_store_accounting() {
    let make_store = || async {
        let dir = tempfile::tempdir().unwrap();
        let path = camino::Utf8PathBuf::from_path_buf(dir.path().join("edit.db")).unwrap();
        let store = Arc::new(
            ontoforge_storage::store::EditStore::open(ontoforge_storage::store::StoreSettings {
                backend: ontoforge_storage::store::BackendSettings::Sqlite { path: path.clone() },
                lock_timeout: Duration::from_secs(3),
                probe_timeout: Duration::from_secs(3),
                trino_catalog: None,
            })
            .await
            .unwrap(),
        );
        (store, path, dir)
    };
    let (store_a, path_a, dir_a) = make_store().await;
    let (store_b, path_b, dir_b) = make_store().await;
    let pool_a = sqlx::SqlitePool::connect_with(sqlite_connect_options(&path_a))
        .await
        .unwrap();
    let pool_b = sqlx::SqlitePool::connect_with(sqlite_connect_options(&path_b))
        .await
        .unwrap();
    // Two due rows per store plus one live row each. The due tags must never
    // collide with `LIVE_DIGEST` ([0x1e; 32]) inside the same store — store B
    // therefore uses 0x2d/0x2e rather than anything in the 0x1x range.
    for (pool, due_tags) in [(&pool_a, [0x0d_u8, 0x0e_u8]), (&pool_b, [0x2d_u8, 0x2e_u8])] {
        for tag in due_tags {
            insert_row(pool, [tag; 32], 1_001, 1_002, 1_003).await;
        }
        insert_row(
            pool,
            LIVE_DIGEST,
            4_000_000_000,
            4_000_000_100,
            4_000_000_200,
        )
        .await;
    }
    let worker = |store: Arc<ontoforge_storage::store::EditStore>| async move {
        let clock = ontoforge_storage::browser_sessions::SystemSessionClock;
        let mut examined = 0usize;
        let mut deleted = 0usize;
        loop {
            let batch = ontoforge_storage::browser_sessions::purge::purge_expired_batch(
                &store, &clock, 256,
            )
            .await
            .expect("batch must not fail against a healthy isolated store");
            examined += batch.examined;
            deleted += batch.deleted;
            if batch.examined == 0 {
                break;
            }
        }
        (examined, deleted)
    };
    let (result_a, result_b) = tokio::time::timeout(Duration::from_secs(30), async {
        tokio::join!(worker(store_a), worker(store_b))
    })
    .await
    .expect("both independent workers join within the bound");
    for (label, (examined, deleted)) in [("store A", result_a), ("store B", result_b)] {
        assert_eq!(
            (examined, deleted),
            (2, 2),
            "{label}: exactly its two due rows examined and acknowledged-deleted"
        );
    }
    for (pool, name) in [(&pool_a, "store A"), (&pool_b, "store B")] {
        let remaining: Vec<Vec<u8>> =
            sqlx::query_scalar("SELECT session_id_hash FROM of_browser_session")
                .fetch_all(pool)
                .await
                .unwrap();
        assert_eq!(remaining.len(), 1, "{name}: exactly the live row remains");
        assert!(
            remaining.iter().any(|d| d.as_slice() == LIVE_DIGEST),
            "{name}: the survivor is the live row"
        );
    }
    pool_a.close().await;
    pool_b.close().await;
    drop((dir_a, dir_b));
}
