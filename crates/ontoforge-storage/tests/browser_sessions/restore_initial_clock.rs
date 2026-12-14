//! `restore_and_touch` initial-clock ordering (M2): the validation clock is
//! sampled only after the row exists and clears these early `InvalidSession`
//! denials, so a failing clock cannot mask them as `Unavailable`. Each case
//! inserts an optional independent fixture before the call, asserts the
//! closed error and the exact read count, then proves the stored row is
//! byte-identical to the input fixture (or absent). Byte assertions are
//! boolean/static-message only; no row bytes are ever printed.

use super::super::*;
use super::{COOKIE_LITERAL, sealed_fixture};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Counts every read in `SeqCst`, then always fails.
struct FailWithCount(AtomicUsize);

impl FailWithCount {
    fn new() -> Self {
        Self(AtomicUsize::new(0))
    }
    fn reads(&self) -> usize {
        self.0.load(Ordering::SeqCst)
    }
}

impl SessionClock for FailWithCount {
    fn unix_seconds(&self) -> Result<i64, SessionClockError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Err(SessionClockError)
    }
}

/// Shared initial-clock scenario: the fixture input is fixed before the
/// call; the call must deny with `expected_error` after exactly
/// `expected_reads` clock reads, and the stored row must equal the input
/// `FixtureRow` in every field (or stay absent).
async fn sc_initial_clock(
    edit: &EditStore,
    inspect: &Inspect,
    fixture: Option<FixtureRow>,
    expected_error: SessionStoreError,
    expected_reads: usize,
) {
    if let Some(f) = &fixture {
        inspect.insert_session(f).await;
    }
    let keys = ring();
    let pol = policy();
    let clock = FailWithCount::new();
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    match view.restore_and_touch(COOKIE_LITERAL).await {
        Err(e) => assert_eq!(e, expected_error),
        Ok(_) => panic!("initial-clock scenario must deny"),
    }
    assert_eq!(clock.reads(), expected_reads, "unexpected clock reads");
    let rows = inspect.stored().await;
    match &fixture {
        None => assert!(rows.is_empty(), "absent scenario leaves no row"),
        Some(f) => {
            assert_eq!(rows.len(), 1);
            let r = &rows[0];
            assert!(r.session_id_hash == f.session_id_hash, "hash moved");
            assert!(r.principal_id == f.principal_id, "principal moved");
            assert!(r.generation == f.generation.to_vec(), "generation moved");
            assert!(r.revision == f.revision.to_vec(), "revision moved");
            assert!(r.snapshot == f.snapshot, "snapshot moved");
            assert_eq!(r.created_at, f.created_at);
            assert_eq!(r.absolute_expires_at, f.absolute_expires_at);
            assert_eq!(r.last_activity_at, f.last_activity_at);
            assert_eq!(r.idle_expires_at, f.idle_expires_at);
            assert_eq!(r.identity_expires_at, f.identity_expires_at);
            assert_eq!(r.revoked_at, f.revoked_at);
        }
    }
}

#[tokio::test]
async fn restore_initial_clock_absent_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_initial_clock(&t.store, &i, None, SessionStoreError::InvalidSession, 0).await;
}

/// Control: a valid row with a failing validation clock is `Unavailable`
/// with exactly one read — never fabricated as RED.
#[tokio::test]
async fn restore_initial_clock_valid_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_initial_clock(
        &t.store,
        &i,
        Some(sealed_fixture()),
        SessionStoreError::Unavailable,
        1,
    )
    .await;
}

/// A revoked row is a definitive denial: it must never read the clock.
#[tokio::test]
async fn restore_initial_clock_revoked_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    let mut fixture = sealed_fixture();
    fixture.revoked_at = Some(1001);
    sc_initial_clock(
        &t.store,
        &i,
        Some(fixture),
        SessionStoreError::InvalidSession,
        0,
    )
    .await;
}

/// A same-length row whose `principal_id` first byte is not valid UTF-8 is a
/// definitive parse denial: it must never read the clock.
#[tokio::test]
async fn restore_initial_clock_malformed_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    let mut fixture = sealed_fixture();
    fixture.principal_id[0] = 0xff;
    sc_initial_clock(
        &t.store,
        &i,
        Some(fixture),
        SessionStoreError::InvalidSession,
        0,
    )
    .await;
}

#[cfg(feature = "embedded-pg")]
mod pg {
    use super::*;

    #[tokio::test]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn restore_initial_clock_absent_pg() {
        let (_pg, url) = crate::pg::start_pg().await;
        let (store, inspect) = crate::pg::pg_store(&url).await;
        sc_initial_clock(&store, &inspect, None, SessionStoreError::InvalidSession, 0).await;
    }

    #[tokio::test]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn restore_initial_clock_valid_pg() {
        let (_pg, url) = crate::pg::start_pg().await;
        let (store, inspect) = crate::pg::pg_store(&url).await;
        sc_initial_clock(
            &store,
            &inspect,
            Some(sealed_fixture()),
            SessionStoreError::Unavailable,
            1,
        )
        .await;
    }

    #[tokio::test]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn restore_initial_clock_revoked_pg() {
        let (_pg, url) = crate::pg::start_pg().await;
        let (store, inspect) = crate::pg::pg_store(&url).await;
        let mut fixture = sealed_fixture();
        fixture.revoked_at = Some(1001);
        sc_initial_clock(
            &store,
            &inspect,
            Some(fixture),
            SessionStoreError::InvalidSession,
            0,
        )
        .await;
    }

    #[tokio::test]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn restore_initial_clock_malformed_pg() {
        let (_pg, url) = crate::pg::start_pg().await;
        let (store, inspect) = crate::pg::pg_store(&url).await;
        let mut fixture = sealed_fixture();
        fixture.principal_id[0] = 0xff;
        sc_initial_clock(
            &store,
            &inspect,
            Some(fixture),
            SessionStoreError::InvalidSession,
            0,
        )
        .await;
    }
}
