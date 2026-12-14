//! T5d regression surface for the private session-handle-guard extraction:
//! the same public seams must behave identically before and after the pure
//! AND-guard move. Two rows sharing the same literal generation/revision 1
//! (frozen create contract) discriminate a correct AND guard from a
//! weakened OR over non-targets.

use super::super::restore::sc_touch_advances_activity_idle_revision;
use super::super::*;

/// Two freshly created sessions share generation/revision 1 (frozen create
/// contract) but distinct digests. Revoking the FIRST cookie must not
/// disturb the SECOND: first restore denies, second still returns subject.
async fn sc_handle_guard_isolation(edit: &EditStore, inspect: &Inspect) {
    let keys = ring();
    let pol = policy();
    let clock = Fixed(1000);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    let first = view.create(&evidence(1000, 1000)).await.unwrap();
    let second = view.create(&evidence(1000, 1000)).await.unwrap();

    let rows = inspect.stored().await;
    assert_eq!(rows.len(), 2);
    for row in &rows {
        assert_eq!(row.generation, vec![0, 0, 0, 0, 0, 0, 0, 1]);
        assert_eq!(row.revision, vec![0, 0, 0, 0, 0, 0, 0, 1]);
    }
    assert!(
        rows[0].session_id_hash != rows[1].session_id_hash,
        "two sessions must have distinct digests"
    );

    let clock = Fixed(1001);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    view.revoke_cookie(first.expose_cookie_value())
        .await
        .unwrap();

    assert_eq!(
        view.restore_and_touch(first.expose_cookie_value())
            .await
            .unwrap_err(),
        SessionStoreError::InvalidSession
    );
    let ev = view
        .restore_and_touch(second.expose_cookie_value())
        .await
        .unwrap();
    assert!(ev.principal().subject == "sub_test", "subject retained");
}

#[tokio::test]
async fn handle_guard_touch_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_touch_advances_activity_idle_revision(&t.store, &i).await;
}

#[tokio::test]
async fn handle_guard_isolation_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_handle_guard_isolation(&t.store, &i).await;
}

#[cfg(feature = "embedded-pg")]
mod pg {
    use super::*;

    #[tokio::test]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn handle_guard_touch_pg() {
        let (_pg, url) = crate::pg::start_pg().await;
        let (store, inspect) = crate::pg::pg_store(&url).await;
        sc_touch_advances_activity_idle_revision(&store, &inspect).await;
    }

    #[tokio::test]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn handle_guard_isolation_pg() {
        let (_pg, url) = crate::pg::start_pg().await;
        let (store, inspect) = crate::pg::pg_store(&url).await;
        sc_handle_guard_isolation(&store, &inspect).await;
    }
}
