//! Four independent OR branches, exact deadlines, and an untouched live row.

use super::fixtures::{assert_unchanged, row, unconstrained};
use super::*;

async fn sc_eligible(edit: &EditStore, inspect: &Inspect) {
    // Normal timeline CHECKs imply idle <= identity <= absolute. Deliberately
    // corrupt timelines in this owned fixture to discriminate the latter two.
    unconstrained(inspect).await;
    let mut revoked = row(1);
    revoked.revoked_at = Some(-9);
    let mut idle = row(2);
    idle.idle_expires_at = 1001;
    let mut identity = row(3);
    identity.identity_expires_at = 1001;
    let mut absolute = row(4);
    absolute.absolute_expires_at = 1001;
    for input in [revoked, idle, identity, absolute] {
        inspect.insert_session(&input).await;
    }
    let live = row(5);
    inspect.insert_session(&live).await;
    let keys = SnapshotKeyRing::new(None, vec![]).unwrap();
    let pol = policy();
    let clock = Fixed(1001);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    assert_eq!(view.purge_expired(256).await, Ok(4));
    let remaining = inspect.stored().await;
    assert_eq!(remaining.len(), 1);
    assert_unchanged(&remaining[0], &live);
    assert_eq!(view.purge_expired(256).await, Ok(0));
    let remaining = inspect.stored().await;
    assert_eq!(remaining.len(), 1);
    assert_unchanged(&remaining[0], &live);
}

#[tokio::test]
async fn purge_eligible_sqlite() {
    let t = support::sqlite_store().await;
    let inspect = Inspect::Sqlite(t.side_pool().await);
    sc_eligible(&t.store, &inspect).await;
}

#[cfg(feature = "embedded-pg")]
#[tokio::test]
#[ignore = "needs --features embedded-pg; uses only cached local binaries"]
async fn purge_eligible_pg() {
    let (_pg, url) = crate::pg::start_pg().await;
    let (store, inspect) = crate::pg::pg_store(&url).await;
    sc_eligible(&store, &inspect).await;
}
