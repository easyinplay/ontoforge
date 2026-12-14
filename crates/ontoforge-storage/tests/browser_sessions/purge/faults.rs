//! Owned suppressor/overcount/commit fixtures; not a universal rollback claim.

use super::fixtures::{row, unconstrained};
use super::*;

pub(super) async fn insert_expired(inspect: &Inspect) {
    let mut input = row(1);
    input.revoked_at = Some(-9);
    inspect.insert_session(&input).await;
}

pub(super) async fn overcount(inspect: &Inspect) {
    unconstrained(inspect).await;
    insert_expired(inspect).await;
    insert_expired(inspect).await;
}

/// These specific fixtures either suppress the DELETE or provably reject
/// this transaction. Other Unavailable outcomes may have committed changes.
pub(super) async fn unchanged_outcome(
    edit: &EditStore,
    inspect: &Inspect,
    expected: Result<usize, SessionStoreError>,
) {
    let before = inspect.stored().await;
    let keys = SnapshotKeyRing::new(None, vec![]).unwrap();
    let pol = policy();
    let clock = CountingTime {
        now: 1001,
        reads: AtomicUsize::new(0),
    };
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    assert_eq!(view.purge_expired(1).await, expected);
    assert_eq!(clock.reads.load(Ordering::SeqCst), 1, "must not retry");
    assert!(
        inspect.stored().await == before,
        "owned rejection lost rows"
    );
}

#[tokio::test]
async fn purge_faults_sqlite() {
    let t = support::sqlite_store().await;
    let inspect = Inspect::Sqlite(t.side_pool().await);
    insert_expired(&inspect).await;
    inspect.exec(
        "CREATE TRIGGER suppress_purge BEFORE DELETE ON of_browser_session BEGIN SELECT RAISE(IGNORE); END"
    ).await;
    unchanged_outcome(&t.store, &inspect, Ok(0)).await;

    let t = support::sqlite_store().await;
    let inspect = Inspect::Sqlite(t.side_pool().await);
    overcount(&inspect).await;
    unchanged_outcome(&t.store, &inspect, Err(SessionStoreError::Unavailable)).await;

    let t = support::sqlite_store().await;
    let inspect = Inspect::Sqlite(t.side_pool().await);
    insert_expired(&inspect).await;
    inspect
        .exec("CREATE TABLE purge_parent (id INTEGER PRIMARY KEY)")
        .await;
    inspect.exec("CREATE TABLE purge_child (id INTEGER REFERENCES purge_parent(id) DEFERRABLE INITIALLY DEFERRED)").await;
    inspect.exec("CREATE TRIGGER reject_purge_commit AFTER DELETE ON of_browser_session BEGIN INSERT INTO purge_child(id) VALUES(999); END").await;
    unchanged_outcome(&t.store, &inspect, Err(SessionStoreError::Unavailable)).await;
}
