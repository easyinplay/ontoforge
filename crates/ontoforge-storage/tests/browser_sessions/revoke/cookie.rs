//! T5a valid-cookie revocation tracer: the same literal cookie that a valid
//! restore accepts is revoked through the public `revoke_cookie` facade.
//! Exact scope: one valid cookie only; no malformed, unknown or replay
//! matrix; those belong to later tracers.

use super::super::restore::{COOKIE_LITERAL, sealed_fixture};
use super::super::*;

/// The post-call row must equal the original fixture except for the marker
/// and revision, whose expected literals are supplied independently here,
/// never derived from the actual row itself.
pub(super) fn assert_fixture(
    row: &StoredSession,
    original: &FixtureRow,
    expected_revision: [u8; 8],
    marker: Option<i64>,
) {
    assert_eq!(row.revoked_at, marker);
    assert_eq!(row.revision, expected_revision.to_vec());
    assert!(
        row.session_id_hash == original.session_id_hash,
        "digest must not move"
    );
    assert!(
        row.principal_id == original.principal_id,
        "principal must not move"
    );
    assert!(
        row.generation == original.generation.to_vec(),
        "generation must not move"
    );
    assert!(
        row.snapshot == original.snapshot,
        "sealed evidence must not move"
    );
    assert_eq!(row.created_at, original.created_at);
    assert_eq!(row.absolute_expires_at, original.absolute_expires_at);
    assert_eq!(row.last_activity_at, original.last_activity_at);
    assert_eq!(row.idle_expires_at, original.idle_expires_at);
    assert_eq!(row.identity_expires_at, original.identity_expires_at);
}

/// sealed fixture -> valid public restore at 1000 (real no-op baseline) ->
/// public `revoke_cookie` at 1001 -> marker/revision move, every other
/// persisted byte identical -> public restore at 1100 denies.
async fn sc_revoke_cookie_literal(edit: &EditStore, inspect: &Inspect) {
    let fixture = sealed_fixture();
    inspect.insert_session(&fixture).await;
    let keys = ring();
    let pol = policy();

    let clock = Fixed(1000);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    view.restore_and_touch(COOKIE_LITERAL).await.unwrap();

    let clock = Fixed(1001);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    view.revoke_cookie(COOKIE_LITERAL).await.unwrap();

    let rows = inspect.stored().await;
    assert_eq!(rows.len(), 1);
    assert_fixture(&rows[0], &fixture, [0, 0, 0, 0, 0, 0, 0, 10], Some(1001));

    let clock = Fixed(1100);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    assert_eq!(
        view.restore_and_touch(COOKIE_LITERAL).await.unwrap_err(),
        SessionStoreError::InvalidSession
    );
}

#[tokio::test]
async fn revoke_cookie_literal_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_revoke_cookie_literal(&t.store, &i).await;
}

#[cfg(feature = "embedded-pg")]
mod pg {
    use super::*;

    #[tokio::test]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn revoke_cookie_literal_pg() {
        let (_pg, url) = crate::pg::start_pg().await;
        let (store, inspect) = crate::pg::pg_store(&url).await;
        sc_revoke_cookie_literal(&store, &inspect).await;
    }
}
