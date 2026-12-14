//! T5c GREEN-on-add coverage of existing revoke failure guards through the
//! public `revoke_cookie` facade: suppressed UPDATE -> bounded Conflict,
//! more-than-one affected row -> Unavailable without retry, and an owned PG
//! deferred commit rejection -> Unavailable without retry. No new production
//! behavior is specified here; fixture SQL is the Root-authored closed set.

use super::super::restore::{COOKIE_LITERAL, install_update_suppressor, sealed_fixture};
use super::super::*;
use super::cookie::assert_fixture;

const REV9: [u8; 8] = [0, 0, 0, 0, 0, 0, 0, 9];

/// The injected clock queue must be fully consumed: every supplied sample
/// was needed and no extra read happened.
fn assert_clock_empty(clock: &Seq) {
    assert!(
        clock.0.lock().unwrap().is_empty(),
        "clock queue must be exhausted"
    );
}

/// Baseline: a normal public restore at 1000 is a no-op on the fresh fixture
/// after all fixture DDL, proving the row is restorable before the guarded
/// operation under test.
async fn baseline_restore(edit: &EditStore) {
    let keys = ring();
    let pol = policy();
    let clock = Fixed(1000);
    BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock)
        .restore_and_touch(COOKIE_LITERAL)
        .await
        .expect("fresh fixture must no-op restore after fixture DDL");
}

/// A suppressed UPDATE (BEFORE UPDATE RAISE(IGNORE) / RETURN NULL) makes the
/// guarded write affect zero rows: exactly three clock samples are consumed
/// under the bounded attempts contract, the result is Conflict, and the row
/// keeps marker NULL / literal rev9 with every other field identical.
async fn sc_revoke_cookie_zero_update(edit: &EditStore, inspect: &Inspect) {
    let fixture = sealed_fixture();
    inspect.insert_session(&fixture).await;
    install_update_suppressor(inspect).await;
    baseline_restore(edit).await;

    let keys = ring();
    let pol = policy();
    let clock = Seq::of(&[Ok(1001), Ok(1001), Ok(1001)]);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    assert_eq!(
        view.revoke_cookie(COOKIE_LITERAL).await.unwrap_err(),
        SessionStoreError::Conflict
    );
    assert_clock_empty(&clock);

    let rows = inspect.stored().await;
    assert_eq!(rows.len(), 1);
    assert_fixture(&rows[0], &fixture, REV9, None);
}

/// Two rows sharing digest/generation/revision (CTAS removes uniqueness):
/// the guarded UPDATE affects more than one row, so the attempt must roll
/// back as Unavailable after a single clock sample - no retry, both rows
/// still marker NULL / rev9 with all original fields.
async fn sc_revoke_cookie_multi_update(edit: &EditStore, inspect: &Inspect) {
    let fixture = sealed_fixture();
    inspect.insert_session(&fixture).await;
    inspect
        .exec("ALTER TABLE of_browser_session RENAME TO of_browser_session_src")
        .await;
    inspect
        .exec("CREATE TABLE of_browser_session AS SELECT * FROM of_browser_session_src")
        .await;
    inspect
        .exec("INSERT INTO of_browser_session SELECT * FROM of_browser_session_src")
        .await;
    baseline_restore(edit).await;

    let keys = ring();
    let pol = policy();
    let clock = Seq::of(&[Ok(1001)]);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    assert_eq!(
        view.revoke_cookie(COOKIE_LITERAL).await.unwrap_err(),
        SessionStoreError::Unavailable
    );
    assert_clock_empty(&clock);

    let rows = inspect.stored().await;
    assert_eq!(rows.len(), 2);
    for row in &rows {
        assert_fixture(row, &fixture, REV9, None);
    }
}

#[tokio::test]
async fn revoke_zero_update_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_revoke_cookie_zero_update(&t.store, &i).await;
}

#[tokio::test]
async fn revoke_multi_update_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_revoke_cookie_multi_update(&t.store, &i).await;
}

#[cfg(feature = "embedded-pg")]
mod pg {
    use super::*;

    /// An owned deferred constraint trigger rejects COMMIT deterministically:
    /// the statement UPDATE succeeds but commit returns Unavailable without
    /// a second clock sample, and the row stays marker NULL / rev9. This
    /// proves this concrete rejection rolls back - nothing more general.
    async fn sc_revoke_cookie_commit_rejection(edit: &EditStore, inspect: &Inspect) {
        let fixture = sealed_fixture();
        inspect.insert_session(&fixture).await;
        inspect
            .exec(
                "CREATE FUNCTION reject_session_commit() RETURNS TRIGGER LANGUAGE \
                 plpgsql AS $$ BEGIN RAISE EXCEPTION 'owned test commit failure'; \
                 RETURN NULL; END; $$;",
            )
            .await;
        inspect
            .exec(
                "CREATE CONSTRAINT TRIGGER reject_session_commit AFTER UPDATE ON \
                 of_browser_session DEFERRABLE INITIALLY DEFERRED FOR EACH ROW \
                 EXECUTE FUNCTION reject_session_commit();",
            )
            .await;
        baseline_restore(edit).await;

        let keys = ring();
        let pol = policy();
        let clock = Seq::of(&[Ok(1001)]);
        let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
        assert_eq!(
            view.revoke_cookie(COOKIE_LITERAL).await.unwrap_err(),
            SessionStoreError::Unavailable
        );
        assert_clock_empty(&clock);

        let rows = inspect.stored().await;
        assert_eq!(rows.len(), 1);
        assert_fixture(&rows[0], &fixture, REV9, None);
    }

    #[tokio::test]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn revoke_zero_update_pg() {
        let (_pg, url) = crate::pg::start_pg().await;
        let (store, inspect) = crate::pg::pg_store(&url).await;
        sc_revoke_cookie_zero_update(&store, &inspect).await;
    }

    #[tokio::test]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn revoke_multi_update_pg() {
        let (_pg, url) = crate::pg::start_pg().await;
        let (store, inspect) = crate::pg::pg_store(&url).await;
        sc_revoke_cookie_multi_update(&store, &inspect).await;
    }

    #[tokio::test]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn revoke_commit_rejection_pg() {
        let (_pg, url) = crate::pg::start_pg().await;
        let (store, inspect) = crate::pg::pg_store(&url).await;
        sc_revoke_cookie_commit_rejection(&store, &inspect).await;
    }
}
