//! T5b malformed-cookie no-op tracer: every malformed input must be
//! acknowledged before any database I/O or clock read, so it succeeds even
//! with the metadata table renamed away and a failing clock. The valid
//! literal control afterward must be `Unavailable` - proving the metadata
//! path is really broken, not that every input is accepted.

use super::super::restore::{COOKIE_LITERAL, DIGEST_LITERAL, sealed_fixture};
use super::super::*;

/// Malformed samples by static label; all synthetic, none a real issued
/// cookie. Only labels are ever printed, never the input data.
fn malformed_samples() -> Vec<(&'static str, String)> {
    let hex64 = || "f".repeat(64);
    vec![
        ("empty", String::new()),
        ("length2", "ab".to_owned()),
        ("length63", "f".repeat(63)),
        ("length65", "f".repeat(65)),
        ("uppercase64", "F".repeat(64)),
        ("leading_whitespace", format!(" {}", hex64())),
        ("exact64_zz", format!("zz{}", "f".repeat(62))),
        ("exact64_nonhex", format!("fgg{}", "f".repeat(61))),
        ("exact64_0x", format!("0x{}", "f".repeat(62))),
        ("utf8_eacute32", "\u{e9}".repeat(32)),
    ]
}

/// Fresh owned store with the production table renamed away BEFORE the first
/// public storage operation; empty keyring and failing clock. Each malformed
/// `revoke_cookie` is `Ok`; the valid literal control is `Unavailable`.
async fn sc_revoke_cookie_malformed(edit: &EditStore, inspect: &Inspect) {
    inspect
        .exec("ALTER TABLE of_browser_session RENAME TO of_browser_session_unavailable")
        .await;

    let keys = SnapshotKeyRing::new(None, vec![]).unwrap();
    let pol = policy();
    let clock = Failing;
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    for (label, sample) in malformed_samples() {
        println!("case {label}");
        view.revoke_cookie(&sample)
            .await
            .unwrap_or_else(|e| panic!("malformed {label} must be Ok, got {e:?}"));
    }

    // Control uses a working Fixed(1001) clock on the same keys/policy so
    // the Unavailable can only come from the renamed-away metadata path,
    // never from a clock failure.
    let clock = Fixed(1001);
    let control = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    assert_eq!(
        control.revoke_cookie(COOKIE_LITERAL).await.unwrap_err(),
        SessionStoreError::Unavailable,
        "valid literal must fail on the renamed-away metadata table"
    );
}

/// GREEN-on-add coverage of existing digest idempotence through the cookie
/// facade: a well-formed unknown cookie is not a malformed no-op - it parses
/// to a digest, takes the coherent committed read, and acknowledges an
/// absent row. Marker stays `None`, revision stays the fixture's literal 9,
/// every other persisted field is untouched, and no clock is needed.
async fn sc_revoke_cookie_unknown(edit: &EditStore, inspect: &Inspect) {
    let fixture = sealed_fixture();
    inspect.insert_session(&fixture).await;
    let keys = ring();
    let pol = policy();

    let clock = Fixed(1000);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    view.restore_and_touch(COOKIE_LITERAL).await.unwrap();

    let clock = Failing;
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    println!("case unknown_lower_f64");
    view.revoke_cookie(&"f".repeat(64)).await.unwrap();
    println!("case digest_literal_as_cookie");
    view.revoke_cookie(DIGEST_LITERAL).await.unwrap();

    let rows = inspect.stored().await;
    assert_eq!(rows.len(), 1);
    let row = &rows[0];
    assert_eq!(row.revoked_at, None, "marker must not move");
    assert_eq!(row.revision, vec![0, 0, 0, 0, 0, 0, 0, 9]);
    assert!(
        row.session_id_hash == fixture.session_id_hash,
        "digest must not move"
    );
    assert!(
        row.principal_id == fixture.principal_id,
        "principal must not move"
    );
    assert!(
        row.generation == fixture.generation.to_vec(),
        "generation must not move"
    );
    assert!(
        row.snapshot == fixture.snapshot,
        "sealed evidence must not move"
    );
    assert_eq!(row.created_at, fixture.created_at);
    assert_eq!(row.absolute_expires_at, fixture.absolute_expires_at);
    assert_eq!(row.last_activity_at, fixture.last_activity_at);
    assert_eq!(row.idle_expires_at, fixture.idle_expires_at);
    assert_eq!(row.identity_expires_at, fixture.identity_expires_at);
}

#[tokio::test]
async fn revoke_cookie_malformed_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_revoke_cookie_malformed(&t.store, &i).await;
}

#[tokio::test]
async fn revoke_cookie_unknown_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_revoke_cookie_unknown(&t.store, &i).await;
}

#[cfg(feature = "embedded-pg")]
mod pg {
    use super::*;

    #[tokio::test]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn revoke_cookie_malformed_pg() {
        let (_pg, url) = crate::pg::start_pg().await;
        let (store, inspect) = crate::pg::pg_store(&url).await;
        sc_revoke_cookie_malformed(&store, &inspect).await;
    }

    #[tokio::test]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn revoke_cookie_unknown_pg() {
        let (_pg, url) = crate::pg::start_pg().await;
        let (store, inspect) = crate::pg::pg_store(&url).await;
        sc_revoke_cookie_unknown(&store, &inspect).await;
    }
}
