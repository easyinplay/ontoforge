//! Green-on-add coverage of the selected bounded-query protocol.

use super::fixtures::{assert_unchanged, row};
use super::*;

async fn sc_order(edit: &EditStore, inspect: &Inspect) {
    let mut later = row(1);
    later.idle_expires_at = 1001;
    later.identity_expires_at = 1002;
    let mut first = row(2);
    first.idle_expires_at = 1001;
    first.identity_expires_at = 1001;
    let mut second = row(3);
    second.idle_expires_at = 1001;
    second.identity_expires_at = 1001;
    for input in [&second, &later, &first] {
        inspect.insert_session(input).await;
    }
    let keys = SnapshotKeyRing::new(None, vec![]).unwrap();
    let pol = policy();
    let clock = Fixed(1001);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    assert_eq!(view.purge_expired(1).await, Ok(1));
    let remaining = inspect.stored().await;
    assert_eq!(remaining.len(), 2);
    for expected in [&later, &second] {
        let actual = remaining
            .iter()
            .find(|stored| stored.session_id_hash == expected.session_id_hash)
            .expect("expected survivor missing");
        assert_unchanged(actual, expected);
    }
    assert_eq!(view.purge_expired(1).await, Ok(1));
    let remaining = inspect.stored().await;
    assert_eq!(remaining.len(), 1);
    assert_unchanged(&remaining[0], &later);
    assert_eq!(view.purge_expired(1).await, Ok(1));
    assert_eq!(view.purge_expired(1).await, Ok(0));
    assert!(inspect.stored().await.is_empty());
}

async fn sc_cap(edit: &EditStore, inspect: &Inspect) {
    for index in 0u16..257 {
        let mut input = row(0);
        input.session_id_hash[..2].copy_from_slice(&index.to_be_bytes());
        input.idle_expires_at = 1001;
        inspect.insert_session(&input).await;
    }
    let live = row(0xff);
    inspect.insert_session(&live).await;
    let mut last = row(0);
    last.session_id_hash[0] = 1;
    last.idle_expires_at = 1001;
    let keys = SnapshotKeyRing::new(None, vec![]).unwrap();
    let pol = policy();
    let clock = Fixed(1001);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    assert_eq!(view.purge_expired(256).await, Ok(256));
    let remaining = inspect.stored().await;
    assert_eq!(remaining.len(), 2);
    for expected in [&last, &live] {
        let actual = remaining
            .iter()
            .find(|stored| stored.session_id_hash == expected.session_id_hash)
            .expect("expected survivor missing");
        assert_unchanged(actual, expected);
    }
    assert_eq!(view.purge_expired(256).await, Ok(1));
    assert_eq!(view.purge_expired(256).await, Ok(0));
    let remaining = inspect.stored().await;
    assert_eq!(remaining.len(), 1);
    assert_unchanged(&remaining[0], &live);
}

#[tokio::test]
async fn purge_bounds_sqlite() {
    let t = support::sqlite_store().await;
    let inspect = Inspect::Sqlite(t.side_pool().await);
    sc_order(&t.store, &inspect).await;
    let t = support::sqlite_store().await;
    let inspect = Inspect::Sqlite(t.side_pool().await);
    sc_cap(&t.store, &inspect).await;
}

#[cfg(feature = "embedded-pg")]
#[tokio::test]
#[ignore = "needs --features embedded-pg; uses only cached local binaries"]
async fn purge_bounds_pg() {
    let (_pg, url) = crate::pg::start_pg().await;
    let (store, inspect) = crate::pg::pg_store(&url).await;
    sc_order(&store, &inspect).await;
    let (store, inspect) = crate::pg::pg_store(&url).await;
    sc_cap(&store, &inspect).await;
}
