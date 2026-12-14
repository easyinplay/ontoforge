//! CR-2 (mid-window revocation): a revocation committing INSIDE the decision
//! window — after decision start — either denies that decision or the decision
//! completes on the pre-revocation snapshot (licensed by decision 10), AND the
//! revocation is never overwritten or revived. What is prohibited in all
//! cases: a completed decision that STARTED after the revocation commit
//! returning success (the terminal next-decision-denies assertion).
//!
//! Two protocol orders in a closed enum, mirroring T6a:
//! - `DecisionFirst` (R1/R2): the decision is gated frozen at now1 holding the
//!   row lock; the revocation commits inside the window. On both backends the
//!   decision necessarily wins the lock-ordering race, so the expected member
//!   is licensed-completion — the deny disjunct is structurally unreachable in
//!   this interleaving shape (the honest pre-computation of plan §2.3/§2.4).
//! - `RevokeFirst` (R3/R4): the revoker is gated first; the decision blocks
//!   behind the committing revocation and MUST deny (the row-lock-ordering
//!   disjunct). R4 exercises the `40001`-on-`FOR UPDATE` step in isolation —
//!   the adjudication §11 isolation evidence item.
//!
//! All four assert the terminal invariants identically: exactly one row,
//! revocation marker intact, revision exactly advanced per member, next
//! decision denies.

use std::sync::Arc;
use std::time::Duration;

use super::*;

/// Closed protocol orders; only static labels are printed.
#[derive(Clone, Copy)]
pub(super) enum Order {
    DecisionFirst,
    RevokeFirst,
}

impl Order {
    fn label(self) -> &'static str {
        match self {
            Self::DecisionFirst => "decision_first",
            Self::RevokeFirst => "revoke_first",
        }
    }
}

const ORDERS: [Order; 2] = [Order::DecisionFirst, Order::RevokeFirst];

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cr2_revoke_races_sqlite() {
    for order in ORDERS {
        println!("case {}", order.label());
        let t = support::sqlite_store().await;
        let i = Inspect::Sqlite(t.side_pool().await);
        run_cr2(t.store.clone(), &i, order).await;
    }
}

/// Drives one CR-2 protocol case on a fresh owned store/schema. Assertions
/// follow gate release and bounded cleanup; release ALWAYS happens (Drop is
/// the backstop), joins are encoded, assertions come last.
#[allow(
    clippy::too_many_lines,
    reason = "single test driver keeps cross-adapter release/join ordering auditable"
)]
async fn run_cr2(edit: Arc<EditStore>, inspect: &Inspect, order: Order) {
    let baseline = decision_fixture(&edit, inspect).await;
    // Baseline health: a fresh decision at Fixed(1000) succeeds, mirroring the
    // actors_run.rs fresh-fixture-must-no-op control.
    {
        let keys = ring();
        let pol = policy();
        let clock = Fixed(1000);
        BrowserSessionEvidenceStore::new(&edit, &keys, &pol, &clock)
            .session_decision(COOKIE_LITERAL)
            .await
            .expect("fresh fixture must yield a baseline decision");
    }
    // The baseline decision touched the row: revision is now 10, last_activity
    // 1000 (a no-op touch at the same instant — 1000 == fixture last_activity,
    // so NO advance; verify the baseline was a true no-op).
    let base_rev = inspect.stored().await[0].revision.clone();
    assert_eq!(
        base_rev,
        vec![0, 0, 0, 0, 0, 0, 0, 9],
        "baseline decision at the same instant is a no-op touch"
    );

    match order {
        Order::DecisionFirst => run_decision_first(edit, inspect, &baseline).await,
        Order::RevokeFirst => run_revoke_first(edit, inspect, &baseline).await,
    }
}

/// R1/R2: the decision is the FIRST actor, gated frozen at now1 holding the
/// row lock; the revocation (SECOND actor) commits inside the decision window.
async fn run_decision_first(edit: Arc<EditStore>, inspect: &Inspect, baseline: &FixtureRow) {
    let (gate, mut release) = GateClock::pair(1001);
    let edit_d = edit.clone();
    let gate_d = gate.clone();
    let decision = tokio::spawn(async move {
        let keys = ring();
        let pol = policy();
        let view = BrowserSessionEvidenceStore::new(&edit_d, &keys, &pol, gate_d.as_ref());
        view.session_decision(COOKIE_LITERAL).await
    });

    let gate_seen = tokio::time::timeout(Duration::from_secs(10), gate.entered.notified())
        .await
        .is_ok();

    let cc = Arc::new(CountingClock::new(1002, false));
    let mut outcomes = None;
    if gate_seen {
        let edit_r = edit.clone();
        let cc_r = cc.clone();
        let revoke = async move {
            let keys = ring();
            let pol = policy();
            let view = BrowserSessionEvidenceStore::new(&edit_r, &keys, &pol, cc_r.as_ref());
            view.revoke_cookie(COOKIE_LITERAL).await
        };
        #[cfg(feature = "embedded-pg")]
        let triple = if let Inspect::Pg(pool) = inspect {
            drive_second_pg(pool.clone(), revoke, &cc, &mut release).await
        } else {
            drive_second_sqlite(revoke, &cc, &mut release).await
        };
        #[cfg(not(feature = "embedded-pg"))]
        let triple = drive_second_sqlite(revoke, &cc, &mut release).await;
        outcomes = Some(triple);
    }
    release.open();
    let decision_joined =
        join_task(decision, Duration::from_secs(30), Duration::from_secs(10)).await;

    // Both actor cleanup outcomes are recorded; only now assert them.
    assert!(gate_seen, "the decision never entered the gate");
    let (observed, pre_reads, revoke_joined) = outcomes.expect("gate entry launches the revoker");
    assert!(observed, "the revoker must wait on the locked row");
    assert_eq!(
        pre_reads, 0,
        "the revoker must not read its clock while blocked"
    );

    let Joined::Value(decision_res) = decision_joined else {
        panic!("the decision actor did not join cleanly")
    };
    let Joined::Value(revoke_res) = revoke_joined else {
        panic!("the revoker actor did not join cleanly")
    };

    // The decision necessarily wins the lock-ordering race on both backends:
    // licensed-completion is the expected member (plan §2.3/§2.4). Assert the
    // member-specific invariants of a licensed completion.
    let decision = decision_res
        .expect("licensed-completion: the decision completes on the pre-revocation snapshot");
    println!("case licensed_completion");
    assert!(
        !decision.principal_disabled(),
        "pre-revocation snapshot: the principal is not disabled"
    );
    revoke_res.expect("the revocation commits after the decision releases the row");

    // Terminal row state invariants (the never-overwritten-or-revived half).
    let rows = inspect.stored().await;
    assert_eq!(rows.len(), 1, "exactly one session row exists");
    let row = &rows[0];
    assert_eq!(
        row.revoked_at,
        Some(1002),
        "the revocation marker landed and is intact (never overwritten by the touch)"
    );
    assert_eq!(
        row.revision,
        vec![0, 0, 0, 0, 0, 0, 0, 11],
        "licensed-completion exact revision: touch rev9->rev10, revoke rev10->rev11"
    );
    assert_eq!(
        row.last_activity_at, 1001,
        "the touch advanced activity inside the licensed completion"
    );
    assert_eq!(row.idle_expires_at, 1301);
    // Never revived: no field other than revoked_at/revision/activity/idle differs.
    assert_eq!(row.generation, baseline.generation.to_vec());
    assert_eq!(
        row.snapshot, baseline.snapshot,
        "sealed evidence must not move"
    );
    assert_eq!(row.created_at, 1000);
    assert_eq!(row.identity_expires_at, 1800);

    // The next decision denies: a completed decision that STARTED after the
    // revocation commit returning success is prohibited in all cases.
    let keys = ring();
    let pol = policy();
    let clock = Fixed(1100);
    assert_eq!(
        BrowserSessionEvidenceStore::new(&edit, &keys, &pol, &clock)
            .session_decision(COOKIE_LITERAL)
            .await
            .unwrap_err(),
        SessionStoreError::InvalidSession,
        "the next decision after the revocation commit must deny"
    );
}

/// R3/R4: the revoker is the FIRST actor, gated first holding the row lock;
/// the decision (SECOND actor) blocks behind the committing revocation and
/// MUST deny. The decision never reaches a validation clock read: the deny
/// path is structurally 0-clock (the revocation denial precedes now1).
async fn run_revoke_first(edit: Arc<EditStore>, inspect: &Inspect, baseline: &FixtureRow) {
    let (gate, mut release) = GateClock::pair(1002);
    let edit_r = edit.clone();
    let gate_r = gate.clone();
    let revoke = tokio::spawn(async move {
        let keys = ring();
        let pol = policy();
        let view = BrowserSessionEvidenceStore::new(&edit_r, &keys, &pol, gate_r.as_ref());
        view.revoke_cookie(COOKIE_LITERAL).await
    });

    let gate_seen = tokio::time::timeout(Duration::from_secs(10), gate.entered.notified())
        .await
        .is_ok();

    let cc = Arc::new(CountingClock::new(1001, false));
    let mut outcomes = None;
    if gate_seen {
        let edit_d = edit.clone();
        let cc_d = cc.clone();
        let decision = async move {
            let keys = ring();
            let pol = policy();
            let view = BrowserSessionEvidenceStore::new(&edit_d, &keys, &pol, cc_d.as_ref());
            view.session_decision(COOKIE_LITERAL).await
        };
        #[cfg(feature = "embedded-pg")]
        let triple = if let Inspect::Pg(pool) = inspect {
            drive_second_pg(pool.clone(), decision, &cc, &mut release).await
        } else {
            drive_second_sqlite(decision, &cc, &mut release).await
        };
        #[cfg(not(feature = "embedded-pg"))]
        let triple = drive_second_sqlite(decision, &cc, &mut release).await;
        outcomes = Some(triple);
    }
    release.open();
    let revoke_joined = join_task(revoke, Duration::from_secs(30), Duration::from_secs(10)).await;

    assert!(gate_seen, "the revoker never entered the gate");
    let (observed, pre_reads, decision_joined) =
        outcomes.expect("gate entry launches the decision");
    assert!(observed, "the decision must wait on the locked row");
    assert_eq!(
        pre_reads, 0,
        "the decision must not read its clock while blocked"
    );

    let Joined::Value(revoke_res) = revoke_joined else {
        panic!("the revoker actor did not join cleanly")
    };
    let Joined::Value(decision_res) = decision_joined else {
        panic!("the decision actor did not join cleanly")
    };

    revoke_res.expect("the revocation commits first");
    // The deny member: the public outcome is a denial — InvalidSession is the
    // expected member (Conflict-retries-exhausted is still a denial, never a
    // success). Print the observed member as a case label.
    let deny_err =
        decision_res.expect_err("the decision must deny behind the committed revocation");
    match deny_err {
        SessionStoreError::InvalidSession => println!("case deny_invalid_session"),
        SessionStoreError::Conflict => println!("case deny_conflict_retries_exhausted"),
        other => panic!("the deny outcome must be a denial, never {other:?}"),
    }
    assert!(
        matches!(
            deny_err,
            SessionStoreError::InvalidSession | SessionStoreError::Conflict
        ),
        "the final error is a denial"
    );

    // The deny path never reaches a validation clock read: total decision clock
    // reads == 0. On PG the attempt-1 FOR UPDATE raises before now1; the retry
    // denies at the revoked-row check which precedes now1. On SQLite the first
    // read already sees the revoked row before any clock read.
    assert_eq!(
        cc.reads(),
        0,
        "the deny path never reaches a validation clock read (0 total)"
    );

    // Terminal invariants: revocation intact, revision advanced by the revoke
    // alone (no touch committed), next decision denies.
    let rows = inspect.stored().await;
    assert_eq!(rows.len(), 1);
    let row = &rows[0];
    assert_eq!(
        row.revoked_at,
        Some(1002),
        "the revocation marker is intact"
    );
    assert_eq!(
        row.revision,
        vec![0, 0, 0, 0, 0, 0, 0, 10],
        "deny exact revision: the revoke alone advanced rev9->rev10"
    );
    assert_eq!(row.last_activity_at, baseline.last_activity_at);
    assert_eq!(row.idle_expires_at, baseline.idle_expires_at);

    let keys = ring();
    let pol = policy();
    let clock = Fixed(1100);
    assert_eq!(
        BrowserSessionEvidenceStore::new(&edit, &keys, &pol, &clock)
            .session_decision(COOKIE_LITERAL)
            .await
            .unwrap_err(),
        SessionStoreError::InvalidSession,
        "the next decision after the revocation commit must deny"
    );
}

#[cfg(feature = "embedded-pg")]
mod pg {
    use super::*;

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn cr2_revoke_races_pg() {
        let (_pg, url) = crate::pg::start_pg().await;
        for order in ORDERS {
            println!("case {}", order.label());
            let (store, inspect) = crate::pg::pg_store(&url).await;
            run_cr2(std::sync::Arc::new(store), &inspect, order).await;
        }
    }
}
