//! ORDER BY must name stored digest bytes, not the nullable CASE output alias.

use super::fixtures::{assert_unchanged, row, unconstrained};
use super::*;

async fn sc_order_projection(edit: &EditStore, inspect: &Inspect, high: bool) {
    unconstrained(inspect).await;
    let mut bad = row(1);
    bad.session_id_hash = vec![if high { 0xff } else { 0 }; 31];
    bad.idle_expires_at = 1001;
    bad.identity_expires_at = 1001;
    let mut good = row(0x80);
    good.idle_expires_at = 1001;
    good.identity_expires_at = 1001;
    inspect.insert_session(&bad).await;
    inspect.insert_session(&good).await;
    let keys = SnapshotKeyRing::new(None, vec![]).unwrap();
    let pol = policy();
    let clock = Fixed(1001);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    if high {
        // The valid smaller digest is selected first, even on SQLite.
        assert_eq!(view.purge_expired(1).await, Ok(1));
        let remaining = inspect.stored().await;
        assert_eq!(remaining.len(), 1);
        assert_unchanged(&remaining[0], &bad);
    } else {
        // The malformed smaller digest must stall this batch, even on PG.
        assert_eq!(
            view.purge_expired(1).await,
            Err(SessionStoreError::Unavailable)
        );
        let remaining = inspect.stored().await;
        assert_eq!(remaining.len(), 2);
        for expected in [&bad, &good] {
            let actual = remaining
                .iter()
                .find(|stored| stored.session_id_hash == expected.session_id_hash)
                .expect("expected survivor missing");
            assert_unchanged(actual, expected);
        }
    }
}

#[tokio::test]
async fn purge_order_projection_sqlite() {
    for high in [false, true] {
        let t = support::sqlite_store().await;
        let inspect = Inspect::Sqlite(t.side_pool().await);
        sc_order_projection(&t.store, &inspect, high).await;
    }
}

#[cfg(feature = "embedded-pg")]
#[tokio::test]
#[ignore = "needs --features embedded-pg; uses only cached local binaries"]
async fn purge_order_projection_pg() {
    let (_pg, url) = crate::pg::start_pg().await;
    for high in [false, true] {
        let (store, inspect) = crate::pg::pg_store(&url).await;
        sc_order_projection(&store, &inspect, high).await;
    }
}
