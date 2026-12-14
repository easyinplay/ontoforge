//! T6a race driver: FIRST public operation holds the row lock while its
//! gated clock blocks; SECOND is observed Pending (SQLite, single poll) or
//! Lock-waiting (PG, `pg_stat_activity` EXISTS) with zero clock reads before
//! release. Every handle is consumed through `cleanup::join_task`; all
//! assertions run only after release and join cleanup.

use std::future::poll_fn;
use std::sync::Arc;
use std::task::Poll;
use std::time::Duration;

use super::super::super::restore::{COOKIE_LITERAL, sealed_fixture};
use super::super::super::*;
use super::super::cookie::assert_fixture;
use super::Order;
use super::cleanup::{Joined, join_task};
use super::clock::{CountingClock, GateClock, Release};

type OpResult = Result<(), SessionStoreError>;

/// Drives the pinned second future on SQLite: poll EXACTLY once, record
/// Pending and pre-release clock reads, always release, then await the same
/// future with a 30s bound. Never re-polls a completed future; a timeout is
/// encoded, never panicked.
async fn drive_second_sqlite<F: std::future::Future<Output = OpResult>>(
    second: F,
    cc: &CountingClock,
    release: &mut Release,
) -> (bool, usize, Joined<OpResult>) {
    let mut second = std::pin::pin!(second);
    let first_poll = poll_fn(|cx| Poll::Ready(second.as_mut().poll(cx))).await;
    let observed_pending = first_poll.is_pending();
    let pre_reads = cc.reads();
    release.open();
    let res = match first_poll {
        Poll::Ready(res) => Joined::Value(res),
        Poll::Pending => match tokio::time::timeout(Duration::from_secs(30), second).await {
            Ok(res) => Joined::Value(res),
            Err(_) => Joined::TimedOut,
        },
    };
    (observed_pending, pre_reads, res)
}

/// On PG the second runs on its own task while the observer (Root-authored
/// EXISTS on `pg_stat_activity`, `join_task` bound 5s + 1s cancellation)
/// watches for a Lock-waiting peer. Blocked flag and clock reads are
/// recorded before release; the gate is then released whether the observer
/// succeeded, failed, or timed out, and the second task is joined via
/// `join_task` (30s + 10s cancellation).
#[cfg(feature = "embedded-pg")]
async fn drive_second_pg<F>(
    pool: sqlx::PgPool,
    second: F,
    cc: &CountingClock,
    release: &mut Release,
) -> (bool, usize, Joined<OpResult>)
where
    F: std::future::Future<Output = OpResult> + Send + 'static,
{
    let second_task = tokio::spawn(second);
    let observer = tokio::spawn(super::pg_obs::observe(pool));
    let blocked = matches!(
        join_task(observer, Duration::from_secs(5), Duration::from_secs(1)).await,
        Joined::Value(true)
    );
    let pre_reads = cc.reads();
    release.open();
    let res = join_task(
        second_task,
        Duration::from_secs(30),
        Duration::from_secs(10),
    )
    .await;
    (blocked, pre_reads, res)
}

/// One protocol case on a fresh owned store/schema. Assertions follow gate
/// release and bounded cleanup attempts; cancellation timeouts still fail.
#[allow(
    clippy::too_many_lines,
    reason = "single test driver keeps cross-adapter release/join ordering auditable"
)]
pub(super) async fn run(edit: Arc<EditStore>, inspect: &Inspect, order: Order) {
    let fixture = sealed_fixture();
    inspect.insert_session(&fixture).await;
    {
        let keys = ring();
        let pol = policy();
        let clock = Fixed(1000);
        BrowserSessionEvidenceStore::new(&edit, &keys, &pol, &clock)
            .restore_and_touch(COOKIE_LITERAL)
            .await
            .expect("fresh fixture must no-op restore before tasks");
    }

    let (gate, mut release) = GateClock::pair();
    let edit_first = edit.clone();
    let gate_first = gate.clone();
    let first = tokio::spawn(async move {
        let keys = ring();
        let pol = policy();
        let view = BrowserSessionEvidenceStore::new(&edit_first, &keys, &pol, gate_first.as_ref());
        match order {
            Order::TouchFirst => view.restore_and_touch(COOKIE_LITERAL).await.map(|_| ()),
            _ => view.revoke_cookie(COOKIE_LITERAL).await,
        }
    });

    let gate_seen = tokio::time::timeout(Duration::from_secs(10), gate.entered.notified())
        .await
        .is_ok();

    let cc = Arc::new(CountingClock::new(matches!(order, Order::Repeat)));
    let mut outcomes = None;
    if gate_seen {
        let edit_second = edit.clone();
        let cc_second = cc.clone();
        let second = async move {
            let keys = ring();
            let pol = policy();
            let view =
                BrowserSessionEvidenceStore::new(&edit_second, &keys, &pol, cc_second.as_ref());
            match order {
                Order::RevokeFirst => view.restore_and_touch(COOKIE_LITERAL).await.map(|_| ()),
                _ => view.revoke_cookie(COOKIE_LITERAL).await,
            }
        };
        #[cfg(feature = "embedded-pg")]
        let triple = if let Inspect::Pg(pool) = inspect {
            drive_second_pg(pool.clone(), second, &cc, &mut release).await
        } else {
            drive_second_sqlite(second, &cc, &mut release).await
        };
        #[cfg(not(feature = "embedded-pg"))]
        let triple = drive_second_sqlite(second, &cc, &mut release).await;
        outcomes = Some(triple);
    }
    release.open();
    let first_joined = join_task(first, Duration::from_secs(30), Duration::from_secs(10)).await;

    // Both actor cleanup outcomes are recorded; only now assert them.
    assert!(gate_seen, "first actor never entered the gate");
    let (observed, pre_reads, second_joined) =
        outcomes.expect("gate entry launches the second actor");
    assert!(observed, "second must wait on the locked row");
    assert_eq!(pre_reads, 0, "second must not read the clock while waiting");

    let Joined::Value(first_res) = first_joined else {
        panic!("first actor did not join cleanly")
    };
    let Joined::Value(second_res) = second_joined else {
        panic!("second actor did not join cleanly")
    };

    let rows = inspect.stored().await;
    assert_eq!(rows.len(), 1);
    match order {
        Order::TouchFirst => {
            first_res.unwrap();
            second_res.unwrap();
            let expected = FixtureRow {
                last_activity_at: 1001,
                idle_expires_at: 1301,
                ..fixture
            };
            assert_fixture(&rows[0], &expected, [0, 0, 0, 0, 0, 0, 0, 11], Some(1002));
        }
        Order::RevokeFirst => {
            first_res.unwrap();
            assert_eq!(second_res.unwrap_err(), SessionStoreError::InvalidSession);
            assert_fixture(&rows[0], &fixture, [0, 0, 0, 0, 0, 0, 0, 10], Some(1001));
        }
        Order::Repeat => {
            first_res.unwrap();
            second_res.unwrap();
            assert_fixture(&rows[0], &fixture, [0, 0, 0, 0, 0, 0, 0, 10], Some(1001));
            assert_eq!(cc.reads(), 0, "failing second clock must never be read");
        }
    }

    let keys = ring();
    let pol = policy();
    let clock = Fixed(1100);
    assert_eq!(
        BrowserSessionEvidenceStore::new(&edit, &keys, &pol, &clock)
            .restore_and_touch(COOKIE_LITERAL)
            .await
            .unwrap_err(),
        SessionStoreError::InvalidSession
    );
}
