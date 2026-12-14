//! `revoke_digest` contract tests: shared scenarios run on SQLite and
//! PostgreSQL through the same `Inspect` adapter (H3 T1, per
//! 13-B3H-03-PLAN). The same literal gen7/rev9 fixture row drives a valid
//! restore, the guarded revoke and the post-revoke denial.

use super::restore::{COOKIE_LITERAL, DIGEST_LITERAL, hex32, sealed_fixture};
use super::*;

#[path = "revoke/actors.rs"]
mod actors;
#[path = "revoke/cookie.rs"]
mod cookie;
#[path = "revoke/guarded.rs"]
mod guarded;
#[path = "revoke/handle_regression.rs"]
mod handle_regression;
#[path = "revoke/malformed.rs"]
mod malformed;
#[path = "revoke/parser_regression.rs"]
mod parser_regression;
#[path = "revoke/reopen.rs"]
mod reopen;
#[path = "revoke/robustness.rs"]
mod robustness;
#[path = "revoke/terminal.rs"]
mod terminal;

/// Normal revocation of a live row: a valid restore at 1000 proves the
/// fixture, `revoke_digest` at 1001 sets marker 1001 and bumps the revision
/// to 10 while every other persisted byte stays identical; restore at 1001
/// must then deny.
async fn sc_revoke_marks_row(edit: &EditStore, inspect: &Inspect) {
    let fixture = sealed_fixture();
    let snapshot_before = fixture.snapshot.clone();
    inspect.insert_session(&fixture).await;
    let keys = ring();
    let pol = policy();

    let clock = Fixed(1000);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    view.restore_and_touch(COOKIE_LITERAL).await.unwrap();

    let clock = Fixed(1001);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    view.revoke_digest(&hex32(DIGEST_LITERAL)).await.unwrap();

    let row = &inspect.stored().await[0];
    assert_eq!(row.revoked_at, Some(1001));
    assert_eq!(row.revision, vec![0, 0, 0, 0, 0, 0, 0, 10]);
    assert!(
        row.session_id_hash == hex32(DIGEST_LITERAL).to_vec(),
        "digest must not move"
    );
    assert!(
        row.principal_id == b"iss_test|sub_test".to_vec(),
        "principal must not move"
    );
    assert!(
        row.generation == vec![0, 0, 0, 0, 0, 0, 0, 7],
        "generation must not move"
    );
    assert!(
        row.snapshot == snapshot_before,
        "sealed evidence must not move"
    );
    assert_eq!(row.created_at, 1000);
    assert_eq!(row.absolute_expires_at, 87_400);
    assert_eq!(row.last_activity_at, 1000);
    assert_eq!(row.idle_expires_at, 1300);
    assert_eq!(row.identity_expires_at, 1800);

    assert_eq!(
        view.restore_and_touch(COOKIE_LITERAL).await.unwrap_err(),
        SessionStoreError::InvalidSession
    );
}

/// Idempotent absent digest: revoking a digest that names no row succeeds
/// without any mutation and needs no clock read.
async fn sc_revoke_idempotent_absent(edit: &EditStore, inspect: &Inspect) {
    let keys = ring();
    let pol = policy();
    let clock = Failing;
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    view.revoke_digest(&[0xa5; 32]).await.unwrap();
    assert_eq!(inspect.stored().await.len(), 0);
}

#[tokio::test]
async fn revoke_marks_row_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_revoke_marks_row(&t.store, &i).await;
}

/// Idempotent repeat revoke: a second `revoke_digest` on an already-marked
/// row succeeds with no further mutation — the FIRST marker and revision are
/// preserved verbatim, ciphertext untouched, and needs no clock read.
async fn sc_revoke_idempotent_repeat(edit: &EditStore, inspect: &Inspect) {
    let fixture = sealed_fixture();
    let snapshot_before = fixture.snapshot.clone();
    inspect.insert_session(&fixture).await;
    let keys = ring();
    let pol = policy();

    let clock = Fixed(1001);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    view.revoke_digest(&hex32(DIGEST_LITERAL)).await.unwrap();

    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &Failing);
    view.revoke_digest(&hex32(DIGEST_LITERAL)).await.unwrap();

    let row = &inspect.stored().await[0];
    assert_eq!(row.revoked_at, Some(1001));
    assert_eq!(row.revision, vec![0, 0, 0, 0, 0, 0, 0, 10]);
    assert!(
        row.session_id_hash == hex32(DIGEST_LITERAL).to_vec(),
        "digest must not move"
    );
    assert!(
        row.principal_id == b"iss_test|sub_test".to_vec(),
        "principal must not move"
    );
    assert!(
        row.generation == vec![0, 0, 0, 0, 0, 0, 0, 7],
        "generation must not move"
    );
    assert!(
        row.snapshot == snapshot_before,
        "sealed evidence must not move"
    );
    assert_eq!(row.created_at, 1000);
    assert_eq!(row.absolute_expires_at, 87_400);
    assert_eq!(row.last_activity_at, 1000);
    assert_eq!(row.idle_expires_at, 1300);
    assert_eq!(row.identity_expires_at, 1800);

    let clock = Fixed(1100);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    assert_eq!(
        view.restore_and_touch(COOKIE_LITERAL).await.unwrap_err(),
        SessionStoreError::InvalidSession
    );
}

#[tokio::test]
async fn revoke_idempotent_absent_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_revoke_idempotent_absent(&t.store, &i).await;
}

#[tokio::test]
async fn revoke_idempotent_repeat_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_revoke_idempotent_repeat(&t.store, &i).await;
}

#[cfg(feature = "embedded-pg")]
mod pg {
    use super::*;

    #[tokio::test]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn revoke_marks_row_pg() {
        let (_pg, url) = crate::pg::start_pg().await;
        let (store, inspect) = crate::pg::pg_store(&url).await;
        sc_revoke_marks_row(&store, &inspect).await;
    }

    #[tokio::test]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn revoke_idempotent_absent_pg() {
        let (_pg, url) = crate::pg::start_pg().await;
        let (store, inspect) = crate::pg::pg_store(&url).await;
        sc_revoke_idempotent_absent(&store, &inspect).await;
    }

    #[tokio::test]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn revoke_idempotent_repeat_pg() {
        let (_pg, url) = crate::pg::start_pg().await;
        let (store, inspect) = crate::pg::pg_store(&url).await;
        sc_revoke_idempotent_repeat(&store, &inspect).await;
    }
}
