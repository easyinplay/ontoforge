//! T6b fresh-store reopen coverage: persisted revocation and idle expiry
//! survive opening a NEW `EditStore` on the same DB/schema. GREEN-on-add
//! coverage of existing storage semantics -- the label is a fresh `EditStore`
//! reopen, NOT creator exit, PG-server restart, process restart, or a full
//! browser login.

use super::super::restore::{COOKIE_LITERAL, sealed_fixture};
use super::super::*;
use super::cookie::assert_fixture;

/// Inserts a fresh gen7/rev9 sealed fixture, no-op restores it publicly at
/// 1000, then publicly revokes the literal cookie at 1001. Returns the
/// ORIGINAL input fixture (never post-row data or a re-sealed fixture).
async fn prepare_revoked(edit: &EditStore, inspect: &Inspect) -> FixtureRow {
    let fixture = prepare_common(edit, inspect).await;
    let keys = ring();
    let pol = policy();
    let clock = Fixed(1001);
    BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock)
        .revoke_cookie(COOKIE_LITERAL)
        .await
        .expect("revocation must succeed on the prepared row");
    fixture
}

/// Same insert + baseline no-op restore at 1000 without the revoke step;
/// the returned fixture is the original input.
async fn prepare_expired(edit: &EditStore, inspect: &Inspect) -> FixtureRow {
    prepare_common(edit, inspect).await
}

async fn prepare_common(edit: &EditStore, inspect: &Inspect) -> FixtureRow {
    let fixture = sealed_fixture();
    inspect.insert_session(&fixture).await;
    let keys = ring();
    let pol = policy();
    let clock = Fixed(1000);
    BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock)
        .restore_and_touch(COOKIE_LITERAL)
        .await
        .expect("fresh fixture must no-op restore before reopen");
    fixture
}

/// Reopened-store assertions for the revoked case: restore at 1100 is
/// `InvalidSession` (every other timeline bound still valid), a `Failing` clock
/// `revoke_cookie` stays an acknowledged Ok preserving marker/revision, and
/// the row is byte-exact the original fixture with revision 10/marker 1001.
async fn assert_revoked(edit: &EditStore, inspect: &Inspect, original: &FixtureRow) {
    let keys = ring();
    let pol = policy();
    let clock = Fixed(1100);
    assert_eq!(
        BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock)
            .restore_and_touch(COOKIE_LITERAL)
            .await
            .unwrap_err(),
        SessionStoreError::InvalidSession
    );
    let keys = ring();
    let pol = policy();
    BrowserSessionEvidenceStore::new(edit, &keys, &pol, &Failing)
        .revoke_cookie(COOKIE_LITERAL)
        .await
        .expect("revocation is an acknowledged no-op without a clock read");
    let rows = inspect.stored().await;
    assert_eq!(rows.len(), 1);
    assert_fixture(&rows[0], original, [0, 0, 0, 0, 0, 0, 0, 10], Some(1001));
}

/// Reopened-store assertions for the expired case: restore at exactly the
/// old idle boundary 1300 is `InvalidSession` (identity 1800 and absolute
/// 87400 still valid, so only idle expiry masks), and the row is byte-exact
/// the original fixture at revision 9 with no marker, no renewal and no
/// snapshot rewrite.
async fn assert_expired(edit: &EditStore, inspect: &Inspect, original: &FixtureRow) {
    let keys = ring();
    let pol = policy();
    let clock = Fixed(1300);
    assert_eq!(
        BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock)
            .restore_and_touch(COOKIE_LITERAL)
            .await
            .unwrap_err(),
        SessionStoreError::InvalidSession
    );
    let rows = inspect.stored().await;
    assert_eq!(rows.len(), 1);
    assert_fixture(&rows[0], original, [0, 0, 0, 0, 0, 0, 0, 9], None);
}

#[tokio::test]
async fn reopen_revoked_sqlite() {
    let t = support::sqlite_store().await;
    let inspect = Inspect::Sqlite(t.side_pool().await);
    let original = prepare_revoked(&t.store, &inspect).await;
    // Reopen only AFTER the persisted mutation; original store stays alive.
    let reopened = t.reopen().await;
    assert_revoked(&reopened, &inspect, &original).await;
}

#[tokio::test]
async fn reopen_expired_sqlite() {
    let t = support::sqlite_store().await;
    let inspect = Inspect::Sqlite(t.side_pool().await);
    let original = prepare_expired(&t.store, &inspect).await;
    let reopened = t.reopen().await;
    assert_expired(&reopened, &inspect, &original).await;
}

#[cfg(feature = "embedded-pg")]
mod pg {
    use super::*;

    #[tokio::test]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn reopen_revoked_pg() {
        let (_pg, url) = crate::pg::start_pg().await;
        let (store, inspect, settings) = crate::pg::pg_store_full(&url).await;
        let original = prepare_revoked(&store, &inspect).await;
        let reopened = EditStore::open(settings).await.expect("reopen pg store");
        assert_revoked(&reopened, &inspect, &original).await;
    }

    #[tokio::test]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn reopen_expired_pg() {
        let (_pg, url) = crate::pg::start_pg().await;
        let (store, inspect, settings) = crate::pg::pg_store_full(&url).await;
        let original = prepare_expired(&store, &inspect).await;
        let reopened = EditStore::open(settings).await.expect("reopen pg store");
        assert_expired(&reopened, &inspect, &original).await;
    }
}
