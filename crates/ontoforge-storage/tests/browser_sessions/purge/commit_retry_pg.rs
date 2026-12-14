//! Definite COMMIT-time aborts, not transport failures or lost acknowledgements.

use super::fixtures::{assert_unchanged, row};
use super::*;

#[tokio::test]
#[ignore = "needs --features embedded-pg; uses only cached local binaries"]
async fn purge_commit_retry_pg() {
    let (_pg, url) = crate::pg::start_pg().await;
    for recover in [false, true] {
        let (store, inspect) = crate::pg::pg_store(&url).await;
        let mut input = row(1);
        input.revoked_at = Some(-9);
        let expected_rows = usize::from(!recover);
        let expected = if recover {
            Ok(1)
        } else {
            Err(SessionStoreError::Conflict)
        };
        inspect.insert_session(&input).await;
        inspect
            .exec("CREATE SEQUENCE purge_commit_attempt_sequence")
            .await;
        let body = if recover {
            "IF nextval('purge_commit_attempt_sequence') <= 2 THEN RAISE EXCEPTION USING ERRCODE='40001', MESSAGE='owned commit conflict'; END IF;"
        } else {
            "PERFORM nextval('purge_commit_attempt_sequence'); RAISE EXCEPTION USING ERRCODE='40001', MESSAGE='owned commit conflict';"
        };
        inspect.exec(&format!("CREATE FUNCTION conflict_purge_commit() RETURNS TRIGGER LANGUAGE plpgsql AS $$ BEGIN {body} RETURN OLD; END; $$")).await;
        inspect.exec("CREATE CONSTRAINT TRIGGER conflict_purge_commit AFTER DELETE ON of_browser_session DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION conflict_purge_commit()").await;
        let keys = SnapshotKeyRing::new(None, vec![]).unwrap();
        let pol = policy();
        let clock = CountingTime {
            now: 1001,
            reads: AtomicUsize::new(0),
        };
        let view = BrowserSessionEvidenceStore::new(&store, &keys, &pol, &clock);
        assert_eq!(view.purge_expired(1).await, expected);
        assert_eq!(clock.reads.load(Ordering::SeqCst), 3);
        assert_eq!(
            inspect
                .scalar_i64("SELECT last_value FROM purge_commit_attempt_sequence")
                .await,
            3
        );
        let remaining = inspect.stored().await;
        assert_eq!(remaining.len(), expected_rows);
        if !recover {
            assert_unchanged(&remaining[0], &input);
        }
    }
}
