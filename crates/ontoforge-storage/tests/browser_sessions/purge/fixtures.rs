//! Literal opaque rows, not production creation/sealing output.

use super::*;

pub(super) fn row(tag: u8) -> FixtureRow {
    FixtureRow {
        session_id_hash: vec![tag; 32],
        principal_id: vec![0xff; 3],
        generation: [0x80, 0, 0, 0, 0, 0, 0, 0],
        revision: [0xff; 8],
        created_at: 1000,
        absolute_expires_at: 2000,
        last_activity_at: 1000,
        idle_expires_at: 2000,
        identity_expires_at: 2000,
        revoked_at: None,
        snapshot: vec![1],
    }
}

pub(super) async fn unconstrained(inspect: &Inspect) {
    inspect
        .exec("ALTER TABLE of_browser_session RENAME TO of_browser_session_original")
        .await;
    inspect.exec("CREATE TABLE of_browser_session AS SELECT * FROM of_browser_session_original WHERE 1=0").await;
}

pub(super) fn assert_unchanged(actual: &StoredSession, expected: &FixtureRow) {
    assert!(
        actual.session_id_hash == expected.session_id_hash,
        "digest changed"
    );
    assert!(
        actual.principal_id == expected.principal_id,
        "principal changed"
    );
    assert!(
        actual.generation == expected.generation,
        "generation changed"
    );
    assert!(actual.revision == expected.revision, "revision changed");
    assert!(actual.snapshot == expected.snapshot, "snapshot changed");
    assert_eq!(actual.created_at, expected.created_at);
    assert_eq!(actual.absolute_expires_at, expected.absolute_expires_at);
    assert_eq!(actual.last_activity_at, expected.last_activity_at);
    assert_eq!(actual.idle_expires_at, expected.idle_expires_at);
    assert_eq!(actual.identity_expires_at, expected.identity_expires_at);
    assert_eq!(actual.revoked_at, expected.revoked_at);
}
