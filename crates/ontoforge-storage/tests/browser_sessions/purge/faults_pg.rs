//! Cached owned PG only: statement/commit failures and bounded conflict retry.

use super::faults::{insert_expired, overcount, unchanged_outcome};
use super::*;

#[tokio::test]
#[ignore = "needs --features embedded-pg; uses only cached local binaries"]
async fn purge_faults_pg() {
    let (_pg, url) = crate::pg::start_pg().await;
    let (store, inspect) = crate::pg::pg_store(&url).await;
    insert_expired(&inspect).await;
    inspect.exec("CREATE FUNCTION suppress_purge() RETURNS TRIGGER LANGUAGE plpgsql AS $$ BEGIN RETURN NULL; END; $$").await;
    inspect.exec("CREATE TRIGGER suppress_purge BEFORE DELETE ON of_browser_session FOR EACH ROW EXECUTE FUNCTION suppress_purge()").await;
    unchanged_outcome(&store, &inspect, Ok(0)).await;

    let (store, inspect) = crate::pg::pg_store(&url).await;
    overcount(&inspect).await;
    unchanged_outcome(&store, &inspect, Err(SessionStoreError::Unavailable)).await;

    let (store, inspect) = crate::pg::pg_store(&url).await;
    insert_expired(&inspect).await;
    inspect.exec("CREATE FUNCTION reject_purge_commit() RETURNS TRIGGER LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'owned commit rejection'; RETURN NULL; END; $$").await;
    inspect.exec("CREATE CONSTRAINT TRIGGER reject_purge_commit AFTER DELETE ON of_browser_session DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION reject_purge_commit()").await;
    unchanged_outcome(&store, &inspect, Err(SessionStoreError::Unavailable)).await;
}

#[tokio::test]
#[ignore = "needs --features embedded-pg; uses only cached local binaries"]
async fn purge_retry_pg() {
    let (_pg, url) = crate::pg::start_pg().await;
    for recover in [false, true] {
        let (store, inspect) = crate::pg::pg_store(&url).await;
        insert_expired(&inspect).await;
        inspect.exec("CREATE SEQUENCE purge_attempt_sequence").await;
        let body = if recover {
            "IF nextval('purge_attempt_sequence') <= 2 THEN RAISE EXCEPTION USING ERRCODE='40001', MESSAGE='owned conflict'; END IF;"
        } else {
            "PERFORM nextval('purge_attempt_sequence'); RAISE EXCEPTION USING ERRCODE='40001', MESSAGE='owned conflict';"
        };
        inspect.exec(&format!("CREATE FUNCTION conflict_purge() RETURNS TRIGGER LANGUAGE plpgsql AS $$ BEGIN {body} RETURN OLD; END; $$")).await;
        inspect.exec("CREATE TRIGGER conflict_purge BEFORE DELETE ON of_browser_session FOR EACH ROW EXECUTE FUNCTION conflict_purge()").await;
        let keys = SnapshotKeyRing::new(None, vec![]).unwrap();
        let pol = policy();
        let clock = CountingTime {
            now: 1001,
            reads: AtomicUsize::new(0),
        };
        let view = BrowserSessionEvidenceStore::new(&store, &keys, &pol, &clock);
        let expected_rows = usize::from(!recover);
        let expected = if recover {
            Ok(1)
        } else {
            Err(SessionStoreError::Conflict)
        };
        assert_eq!(view.purge_expired(1).await, expected);
        assert_eq!(clock.reads.load(Ordering::SeqCst), 3);
        assert_eq!(
            inspect
                .scalar_i64("SELECT last_value FROM purge_attempt_sequence")
                .await,
            3
        );
        assert_eq!(inspect.stored().await.len(), expected_rows);
    }
}
