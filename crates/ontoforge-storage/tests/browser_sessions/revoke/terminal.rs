//! Terminal revision and counter-byte coverage for `revoke_digest`: the same
//! shared scenario drives SQLite and PostgreSQL through the `Inspect`
//! adapter. `sc_revoke_counter_row` covers the T3 terminal-MAX behavior plus
//! green-on-add u64 boundary fixtures; literals are asserted verbatim, never
//! derived from production arithmetic. Generation bytes differing from the
//! sealed context are deliberate: digest revocation is opaque and
//! key-independent, so no restore precondition is asserted for those cases.

use super::super::restore::{COOKIE_LITERAL, DIGEST_LITERAL, hex32, sealed_fixture};
use super::super::*;

/// Fresh sealed fixture with caller-supplied generation/revision bytes:
/// revoke at 1001 must set the marker, land revision at `expected_revision`
/// verbatim, and leave every other persisted byte identical.
async fn sc_revoke_counter_row(
    edit: &EditStore,
    inspect: &Inspect,
    generation: [u8; 8],
    revision: [u8; 8],
    expected_revision: [u8; 8],
) {
    let mut fixture = sealed_fixture();
    fixture.generation = generation;
    fixture.revision = revision;
    let snapshot_before = fixture.snapshot.clone();
    inspect.insert_session(&fixture).await;
    let keys = ring();
    let pol = policy();
    let clock = Fixed(1001);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    view.revoke_digest(&hex32(DIGEST_LITERAL)).await.unwrap();

    let rows = inspect.stored().await;
    assert_eq!(rows.len(), 1);
    let row = &rows[0];
    assert_eq!(row.revoked_at, Some(1001));
    assert_eq!(row.revision, expected_revision.to_vec());
    assert!(
        row.generation == generation.to_vec(),
        "generation must not move"
    );
    assert!(
        row.session_id_hash == hex32(DIGEST_LITERAL).to_vec(),
        "digest must not move"
    );
    assert!(
        row.principal_id == b"iss_test|sub_test".to_vec(),
        "principal must not move"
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
}

/// Terminal hold: revision FF8 stays FF8 while the marker is set — never a
/// wrap to zero and never a lost revocation; a cookie-keyed restore at 1100
/// denies.
async fn sc_revoke_terminal_max(edit: &EditStore, inspect: &Inspect) {
    sc_revoke_counter_row(
        edit,
        inspect,
        [0, 0, 0, 0, 0, 0, 0, 7],
        [0xff; 8],
        [0xff; 8],
    )
    .await;
    let keys = ring();
    let pol = policy();
    let clock = Fixed(1100);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    assert_eq!(
        view.restore_and_touch(COOKIE_LITERAL).await.unwrap_err(),
        SessionStoreError::InvalidSession
    );
}

#[tokio::test]
async fn revoke_terminal_max_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_revoke_terminal_max(&t.store, &i).await;
}

/// Green-on-add u64 boundary matrix over the existing decoder/guards:
/// zero, both signed boundaries and mixed literal pairs. Each case gets a
/// fresh store so the single literal digest stays one row per fixture.
const COUNTER_CASES: [([u8; 8], [u8; 8], [u8; 8]); 4] = [
    // zero counters
    ([0; 8], [0; 8], [0, 0, 0, 0, 0, 0, 0, 1]),
    // signed-max boundary on both counters
    (
        [0x7f, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff],
        [0x7f, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff],
        [0x80, 0, 0, 0, 0, 0, 0, 0],
    ),
    // signed-min boundary on both counters
    (
        [0x80, 0, 0, 0, 0, 0, 0, 0],
        [0x80, 0, 0, 0, 0, 0, 0, 0],
        [0x80, 0, 0, 0, 0, 0, 0, 1],
    ),
    // max generation, normal revision
    (
        [0xff; 8],
        [0, 0, 0, 0, 0, 0, 0, 9],
        [0, 0, 0, 0, 0, 0, 0, 10],
    ),
];

#[tokio::test]
async fn revoke_counter_bytes_sqlite() {
    for (gen_bytes, rev, want) in COUNTER_CASES {
        let t = support::sqlite_store().await;
        let i = Inspect::Sqlite(t.side_pool().await);
        sc_revoke_counter_row(&t.store, &i, gen_bytes, rev, want).await;
    }
}

#[cfg(feature = "embedded-pg")]
mod pg {
    use super::*;

    #[tokio::test]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn revoke_terminal_max_pg() {
        let (_pg, url) = crate::pg::start_pg().await;
        let (store, inspect) = crate::pg::pg_store(&url).await;
        sc_revoke_terminal_max(&store, &inspect).await;
    }

    #[tokio::test]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn revoke_counter_bytes_pg() {
        let (_pg, url) = crate::pg::start_pg().await;
        for (gen_bytes, rev, want) in COUNTER_CASES {
            let (store, inspect) = crate::pg::pg_store(&url).await;
            sc_revoke_counter_row(&store, &inspect, gen_bytes, rev, want).await;
        }
    }
}
