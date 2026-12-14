//! T4 revocation robustness coverage: existing T1/T2 guards exercised
//! through the public `revoke_digest` seam and shadow expected tables.
//! GREEN-on-add coverage only; no new production behavior is specified here.

use super::super::restore::{COOKIE_LITERAL, DIGEST_LITERAL, hex32, sealed_fixture};
use super::super::*;

#[path = "robustness_cases.rs"]
mod cases;

use cases::{Case, Config, Outcome};

/// Root-authored full-row comparison, verbatim from 13-B3H-03-T4-PLAN.md.
const JOIN_COUNT_SQL: &str = "SELECT COUNT(*) FROM of_browser_session AS a \
 JOIN of_browser_session_expected AS b ON a.session_id_hash=b.session_id_hash \
 WHERE a.principal_id=b.principal_id AND a.generation=b.generation \
 AND a.revision=b.revision AND a.created_at=b.created_at \
 AND a.absolute_expires_at=b.absolute_expires_at \
 AND a.last_activity_at=b.last_activity_at \
 AND a.idle_expires_at=b.idle_expires_at \
 AND a.identity_expires_at=b.identity_expires_at \
 AND ((a.revoked_at IS NULL AND b.revoked_at IS NULL) OR a.revoked_at=b.revoked_at) \
 AND a.snapshot=b.snapshot";

const EXPECTED_REVISION: [u8; 8] = [0, 0, 0, 0, 0, 0, 0, 10];

fn case_keys(config: Config) -> SnapshotKeyRing {
    match config {
        Config::EmptyKeys => SnapshotKeyRing::new(None, vec![]).unwrap(),
        _ => ring(),
    }
}

fn case_policy(config: Config) -> BrowserSessionPolicy {
    match config {
        Config::WrongEpoch => BrowserSessionPolicy::new("other_epoch", FP, 300, 86_400).unwrap(),
        Config::WrongFingerprint => BrowserSessionPolicy::new(EPOCH, [9; 32], 300, 86_400).unwrap(),
        _ => policy(),
    }
}

/// One case on a fresh owned store/schema. All DDL finishes before the first
/// public operation; the valid no-op restore on the normal view proves the
/// copied (or original constrained) table before any patch is bound.
async fn sc_revoke_robustness(edit: &EditStore, inspect: &Inspect, case: &Case) {
    println!("case {}", case.name);
    inspect.insert_session(&sealed_fixture()).await;
    if !case.patches.is_empty() {
        inspect
            .exec("ALTER TABLE of_browser_session RENAME TO of_browser_session_src")
            .await;
        inspect
            .exec("CREATE TABLE of_browser_session AS SELECT * FROM of_browser_session_src")
            .await;
    }
    inspect
        .exec("CREATE TABLE of_browser_session_expected AS SELECT * FROM of_browser_session")
        .await;

    {
        let keys = ring();
        let pol = policy();
        let clock = Fixed(1000);
        BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock)
            .restore_and_touch(COOKIE_LITERAL)
            .await
            .expect("fresh fixture must no-op restore before patches");
    }

    for (field, value) in &case.patches {
        for table in ["of_browser_session", "of_browser_session_expected"] {
            let sql = format!("UPDATE {table} SET {} = $1", field.column());
            inspect.exec_val(&sql, value).await;
        }
    }
    if let Outcome::Mutated(marker) = case.outcome {
        inspect
            .exec_val(
                "UPDATE of_browser_session_expected SET revoked_at = $1",
                &BindVal::Int(marker),
            )
            .await;
        inspect
            .exec_val(
                "UPDATE of_browser_session_expected SET revision = $1",
                &BindVal::Blob(EXPECTED_REVISION.to_vec()),
            )
            .await;
    }

    let keys = case_keys(case.config);
    let pol = case_policy(case.config);
    let result = if let Some(n) = case.now {
        let clock = Fixed(n);
        BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock)
            .revoke_digest(&hex32(DIGEST_LITERAL))
            .await
    } else {
        let clock = Failing;
        BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock)
            .revoke_digest(&hex32(DIGEST_LITERAL))
            .await
    };
    match case.outcome {
        Outcome::Unavailable => assert_eq!(result.unwrap_err(), SessionStoreError::Unavailable),
        _ => result.unwrap(),
    }

    assert_eq!(
        inspect
            .scalar_i64("SELECT COUNT(*) FROM of_browser_session")
            .await,
        1
    );
    assert_eq!(
        inspect
            .scalar_i64("SELECT COUNT(*) FROM of_browser_session_expected")
            .await,
        1
    );
    assert_eq!(inspect.scalar_i64(JOIN_COUNT_SQL).await, 1);

    if let Outcome::Mutated(_) = case.outcome {
        let keys = ring();
        let pol = policy();
        let clock = Fixed(1001);
        assert_eq!(
            BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock)
                .restore_and_touch(COOKIE_LITERAL)
                .await
                .unwrap_err(),
            SessionStoreError::InvalidSession
        );
    }
}

#[tokio::test]
async fn revoke_robustness_sqlite() {
    for case in cases::common_cases()
        .iter()
        .chain(cases::sqlite_extra_cases().iter())
    {
        let t = support::sqlite_store().await;
        let i = Inspect::Sqlite(t.side_pool().await);
        sc_revoke_robustness(&t.store, &i, case).await;
    }
}

#[cfg(feature = "embedded-pg")]
mod pg {
    use super::*;

    #[tokio::test]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn revoke_robustness_pg() {
        let (_pg, url) = crate::pg::start_pg().await;
        for case in &cases::common_cases() {
            let (store, inspect) = crate::pg::pg_store(&url).await;
            sc_revoke_robustness(&store, &inspect, case).await;
        }
    }
}
