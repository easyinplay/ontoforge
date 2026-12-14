//! Bounded purge public seam; scenarios run identically on both adapters.

use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;

#[path = "purge/batch_entry.rs"]
mod batch_entry;
#[path = "purge/bounds.rs"]
mod bounds;
#[cfg(feature = "embedded-pg")]
#[path = "purge/commit_retry_pg.rs"]
mod commit_retry_pg;
#[cfg(feature = "embedded-pg")]
#[path = "purge/concurrency_pg.rs"]
mod concurrency_pg;
#[path = "purge/corruption.rs"]
mod corruption;
#[path = "purge/eligibility.rs"]
mod eligibility;
#[path = "purge/faults.rs"]
mod faults;
#[cfg(feature = "embedded-pg")]
#[path = "purge/faults_pg.rs"]
mod faults_pg;
#[path = "purge/fixtures.rs"]
mod fixtures;
#[path = "purge/order_projection.rs"]
mod order_projection;

struct CountingFailure(AtomicUsize);

impl SessionClock for CountingFailure {
    fn unix_seconds(&self) -> Result<i64, SessionClockError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Err(SessionClockError)
    }
}

struct CountingTime {
    now: i64,
    reads: AtomicUsize,
}

impl SessionClock for CountingTime {
    fn unix_seconds(&self) -> Result<i64, SessionClockError> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        Ok(self.now)
    }
}

async fn sc_empty(edit: &EditStore, inspect: &Inspect) {
    let keys = SnapshotKeyRing::new(None, vec![]).unwrap();
    let pol = policy();
    let clock = CountingTime {
        now: 1001,
        reads: AtomicUsize::new(0),
    };
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    for limit in [1, 256] {
        assert_eq!(view.purge_expired(limit).await, Ok(0));
    }
    assert_eq!(clock.reads.load(Ordering::SeqCst), 2);
    let failing = CountingFailure(AtomicUsize::new(0));
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &failing);
    assert_eq!(
        view.purge_expired(1).await,
        Err(SessionStoreError::Unavailable)
    );
    assert_eq!(failing.0.load(Ordering::SeqCst), 1);
    let negative = CountingTime {
        now: -1,
        reads: AtomicUsize::new(0),
    };
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &negative);
    assert_eq!(
        view.purge_expired(1).await,
        Err(SessionStoreError::Unavailable)
    );
    assert_eq!(negative.reads.load(Ordering::SeqCst), 1);
    inspect
        .exec("ALTER TABLE of_browser_session RENAME TO of_browser_session_unavailable")
        .await;
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    assert_eq!(
        view.purge_expired(1).await,
        Err(SessionStoreError::Unavailable)
    );
    assert_eq!(clock.reads.load(Ordering::SeqCst), 3);
}

#[tokio::test]
async fn purge_empty_sqlite() {
    let t = support::sqlite_store().await;
    let inspect = Inspect::Sqlite(t.side_pool().await);
    sc_empty(&t.store, &inspect).await;
}

async fn sc_invalid_limit(edit: &EditStore, inspect: &Inspect, limit: usize) {
    inspect
        .exec("ALTER TABLE of_browser_session RENAME TO of_browser_session_unavailable")
        .await;
    let keys = SnapshotKeyRing::new(None, vec![]).unwrap();
    let pol = policy();
    let clock = CountingFailure(AtomicUsize::new(0));
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    assert_eq!(
        view.purge_expired(limit).await.unwrap_err(),
        SessionStoreError::InvalidConfiguration
    );
    assert_eq!(clock.0.load(Ordering::SeqCst), 0, "must not read the clock");
}

#[tokio::test]
async fn purge_invalid_zero_sqlite() {
    let t = support::sqlite_store().await;
    let inspect = Inspect::Sqlite(t.side_pool().await);
    sc_invalid_limit(&t.store, &inspect, 0).await;
}

#[tokio::test]
async fn purge_invalid_overflow_sqlite() {
    for limit in [257, usize::MAX] {
        let t = support::sqlite_store().await;
        let inspect = Inspect::Sqlite(t.side_pool().await);
        sc_invalid_limit(&t.store, &inspect, limit).await;
    }
}

#[cfg(feature = "embedded-pg")]
mod pg {
    use super::*;

    #[tokio::test]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn purge_empty_pg() {
        let (_pg, url) = crate::pg::start_pg().await;
        let (store, inspect) = crate::pg::pg_store(&url).await;
        sc_empty(&store, &inspect).await;
    }

    #[tokio::test]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn purge_invalid_zero_pg() {
        let (_pg, url) = crate::pg::start_pg().await;
        let (store, inspect) = crate::pg::pg_store(&url).await;
        sc_invalid_limit(&store, &inspect, 0).await;
    }

    #[tokio::test]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn purge_invalid_overflow_pg() {
        let (_pg, url) = crate::pg::start_pg().await;
        for limit in [257, usize::MAX] {
            let (store, inspect) = crate::pg::pg_store(&url).await;
            sc_invalid_limit(&store, &inspect, limit).await;
        }
    }
}
