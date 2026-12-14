//! Bounded projection and all-or-nothing rejection; never skip a bad handle.

use super::fixtures::{row, unconstrained};
use super::*;

const COLUMNS: [&str; 3] = ["session_id_hash", "generation", "revision"];

async fn sc_corrupt(edit: &EditStore, inspect: &Inspect, column: &str, value: BindVal) {
    unconstrained(inspect).await;
    let mut bad = row(1);
    bad.idle_expires_at = 1001;
    bad.identity_expires_at = 1001;
    bad.revoked_at = Some(-9);
    let mut good = row(2);
    good.idle_expires_at = 1001;
    good.identity_expires_at = 1002;
    inspect.insert_session(&bad).await;
    inspect.insert_session(&good).await;
    inspect
        .exec_val(
            &format!("UPDATE of_browser_session SET {column}=$1 WHERE revoked_at IS NOT NULL"),
            &value,
        )
        .await;
    let mut before = inspect.stored().await;
    before.sort_by(|a, b| a.session_id_hash.cmp(&b.session_id_hash));
    let keys = SnapshotKeyRing::new(None, vec![]).unwrap();
    let pol = policy();
    let clock = Fixed(1001);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    for limit in [256, 1] {
        assert_eq!(
            view.purge_expired(limit).await,
            Err(SessionStoreError::Unavailable)
        );
        let mut after = inspect.stored().await;
        after.sort_by(|a, b| a.session_id_hash.cmp(&b.session_id_hash));
        assert!(after == before, "purge changed a rejected batch");
    }
}

#[tokio::test]
async fn purge_corruption_sqlite() {
    for column in COLUMNS {
        let short = if column == "session_id_hash" { 31 } else { 7 };
        for size in [short, short + 2, 1_048_576] {
            let t = support::sqlite_store().await;
            let inspect = Inspect::Sqlite(t.side_pool().await);
            sc_corrupt(&t.store, &inspect, column, BindVal::Blob(vec![0x55; size])).await;
        }
    }
    // SQLite permits TEXT through the constraint-free fixture. Do not use
    // stored() for this case: its Vec decode would fail before the SUT.
    for column in COLUMNS {
        let t = support::sqlite_store().await;
        let inspect = Inspect::Sqlite(t.side_pool().await);
        unconstrained(&inspect).await;
        let mut input = row(1);
        input.revoked_at = Some(-9);
        inspect.insert_session(&input).await;
        let text = if column == "session_id_hash" {
            "0123456789abcdef0123456789abcdef"
        } else {
            "abcdefgh"
        };
        inspect
            .exec_val(
                &format!("UPDATE of_browser_session SET {column}=$1"),
                &BindVal::Text(text.into()),
            )
            .await;
        let keys = SnapshotKeyRing::new(None, vec![]).unwrap();
        let pol = policy();
        let clock = Fixed(1001);
        let view = BrowserSessionEvidenceStore::new(&t.store, &keys, &pol, &clock);
        assert_eq!(
            view.purge_expired(256).await,
            Err(SessionStoreError::Unavailable)
        );
        assert_eq!(
            inspect
                .scalar_i64("SELECT COUNT(*) FROM of_browser_session")
                .await,
            1
        );
    }
}

#[cfg(feature = "embedded-pg")]
#[tokio::test]
#[ignore = "needs --features embedded-pg; uses only cached local binaries"]
async fn purge_corruption_pg() {
    let (_pg, url) = crate::pg::start_pg().await;
    for column in COLUMNS {
        let short = if column == "session_id_hash" { 31 } else { 7 };
        for size in [short, short + 2, 1_048_576] {
            let (store, inspect) = crate::pg::pg_store(&url).await;
            sc_corrupt(&store, &inspect, column, BindVal::Blob(vec![0x55; size])).await;
        }
    }
}
