//! CR-6 (retry freshness): every `Conflict` retry re-establishes a new
//! snapshot — a commit landing between attempts is visible to the retry. The
//! seam retries at most `MAX_ATTEMPTS` with `yield_now` between; each attempt
//! is a complete new `begin_session_write`. The test proves this
//! compositionally: force attempt 1 to die with `Conflict`, land a
//! scope/disable commit before the retry, assert the retry reflects it.
//!
//! THE REFINED DETERMINISTIC SHAPE (C1, PG): the interleave is landed while
//! attempt 1 is STILL BLOCKED behind the toucher's row lock. This eliminates
//! the plan's T2 cascade and its FIFO lock-ordering assumptions — a
//! simplification the plan's own analysis pointed toward, strictly MORE
//! deterministic than the cascade it replaced. The snapshot-position argument
//! that satisfies CR-6's letter:
//!
//! - attempt 1's snapshot S1 is fixed at its first statement (SET LOCAL),
//!   BEFORE the interleave commits. The interleave is categorically invisible
//!   to attempt 1 — which then dies on the row conflict (the toucher's
//!   modification postdates S1, so the `FOR UPDATE` raises `40001`).
//! - the interleave commits BEFORE attempt 1 even fails, hence before
//!   attempt 2 begins. attempt 2's snapshot S2 postdates it — the retry
//!   genuinely reflects a commit the first attempt could not see.
//!
//! The timing control is the row lock itself: as long as the toucher holds it,
//! attempt 1 cannot proceed, so the interleave is landed at the test's leisure
//! with no racing. This mirrors the already-proven T6a blocked-retry mechanics
//! (`sc_pg_blocked_retry_advances_to_rev11`).
//!
//! CLOCK BUDGET, tightened from the plan's ∈{3,6} to exactly 3: under PG RR a
//! `40001` can only occur at the `FOR UPDATE` (the first operation touching the
//! row), which precedes now1 — once the `FOR UPDATE` succeeds no other writer
//! can modify the row, so the guarded touch UPDATE never conflicts. Every
//! failed attempt therefore reads 0 clocks and exactly one successful attempt
//! reads 3 (now1/now2/now3): total exactly 3 in this no-cascade shape. The
//! plan's range covered cascade shapes this design eliminates. The exact count
//! is the executable proof that the retry re-executed the full protocol rather
//! than resuming cached state.
//!
//! C2 (SQLite) is the weaker-but-meaningful shape the plan honest-bounds: no
//! `40001` exists and the writer reservation serializes everything, so the
//! forced-conflict shape cannot be constructed. The composition is attempted to
//! prove the identical blocking observable (0 reads while blocked), the first
//! attempt succeeds with exactly 3 total reads (no conflict mechanism), and the
//! asymmetry is mechanism-explained — see the SUMMARY honesty note.

use std::sync::Arc;
use std::time::Duration;

use super::*;

// ---------------------------------------------------------------------------
// C2 — SQLite: the composition attempted with the documented expectation that
// no conflict mechanically occurs. The interleave is pre-committed BEFORE the
// composition so its visibility is deterministic; the point is to prove the
// blocking observable is identical while the retry path is never entered.
// ---------------------------------------------------------------------------

async fn sc_retry_sqlite(edit: Arc<EditStore>, inspect: &Inspect) {
    race_fixture(&edit, inspect).await;
    // Pre-commit the interleave BEFORE the composition: the disable write and
    // the generation-N+1 scope apply. On SQLite the writer reservation makes
    // in-composition interleaving non-controllable, so the visibility half is
    // freshness-shaped here — the retry-path half is PG-only by mechanism.
    write_user_row(inspect, Some("2024-06-01T00:00:00.000Z")).await;
    apply_generation_n1(&edit).await;

    // Attempt the SAME T1-gate composition as PG: a toucher holds the writer
    // reservation frozen at now1 while the decision is spawned.
    let (gate, mut release) = GateClock::pair(1001);
    let edit_t = edit.clone();
    let gate_t = gate.clone();
    let toucher = tokio::spawn(async move {
        let keys = ring();
        let pol = policy();
        let view = BrowserSessionEvidenceStore::new(&edit_t, &keys, &pol, gate_t.as_ref());
        view.restore_and_touch(COOKIE_LITERAL).await.map(|_| ())
    });
    let gate_seen = tokio::time::timeout(Duration::from_secs(10), gate.entered.notified())
        .await
        .is_ok();
    assert!(gate_seen, "the toucher never entered the gate");

    // The decision is spawned and observed Pending with zero clock reads — the
    // identical blocking observable as PG (it cannot even BEGIN under the
    // reservation).
    let cc = Arc::new(CountingClock::new(1001, false));
    let edit_d = edit.clone();
    let cc_d = cc.clone();
    let decision = async move {
        let keys = ring();
        let pol = policy();
        let view = BrowserSessionEvidenceStore::new(&edit_d, &keys, &pol, cc_d.as_ref());
        view.session_decision(COOKIE_LITERAL).await
    };
    let (observed, pre_reads, decision_joined) =
        drive_second_sqlite(decision, &cc, &mut release).await;
    let toucher_joined = join_task(toucher, Duration::from_secs(30), Duration::from_secs(10)).await;

    assert!(observed, "the decision must wait on the writer reservation");
    assert_eq!(pre_reads, 0, "no clock read while the decision is blocked");

    let Joined::Value(toucher_res) = toucher_joined else {
        panic!("the toucher actor did not join cleanly")
    };
    let Joined::Value(decision_res) = decision_joined else {
        panic!("the decision actor did not join cleanly")
    };
    toucher_res.expect("the toucher commits");

    // No conflict mechanism exists on SQLite: the FIRST attempt succeeds
    // directly, reflecting the pre-committed interleave. Exactly 3 total clock
    // reads — a single attempt's full protocol — proves the retry path was
    // never entered (a retried execution would read more, a bypassed one fewer).
    let decision = decision_res.expect("the first attempt succeeds on SQLite");
    println!("case sqlite_first_attempt_success");
    assert_eq!(
        cc.reads(),
        3,
        "exactly one attempt's full clock protocol: no conflict, no retry on SQLite"
    );
    assert!(
        decision.principal_disabled(),
        "the pre-committed disable write is visible to the first attempt"
    );
    let observed = assert_single_generation(decision.scope(), "retry_sqlite");
    assert_eq!(
        observed,
        Generation::N1,
        "the pre-committed generation N+1 is visible to the first attempt"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cr6_c2_retry_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_retry_sqlite(t.store.clone(), &i).await;
}

#[cfg(feature = "embedded-pg")]
mod pg {
    use super::*;

    /// C1 — PG forced conflict + retry freshness, the refined deterministic
    /// shape. The interleave lands while attempt 1 is still blocked behind the
    /// toucher's row lock; the retry's fresh snapshot reflects it.
    async fn sc_retry_pg(url: &str) {
        let (store, inspect) = crate::pg::pg_store(url).await;
        let edit = Arc::new(store);
        race_fixture(&edit, &inspect).await;
        let Inspect::Pg(pg_pool) = &inspect else {
            panic!("pg adapter")
        };
        let pg_pool = pg_pool.clone();

        // Step 1: the toucher enters first, holds the session row lock frozen
        // at now1 (GateClock blocks its first validation clock read).
        let (gate, mut release) = GateClock::pair(1001);
        let edit_t = edit.clone();
        let gate_t = gate.clone();
        let toucher = tokio::spawn(async move {
            let keys = ring();
            let pol = policy();
            let view = BrowserSessionEvidenceStore::new(&edit_t, &keys, &pol, gate_t.as_ref());
            view.restore_and_touch(COOKIE_LITERAL).await.map(|_| ())
        });
        let gate_seen = tokio::time::timeout(Duration::from_secs(10), gate.entered.notified())
            .await
            .is_ok();
        assert!(gate_seen, "the toucher never entered the gate");

        // Step 2: the decision is spawned; it blocks at attempt-1's FOR UPDATE
        // behind the toucher's row lock, zero clock reads. Its snapshot S1 is
        // already fixed (at SET LOCAL) — BEFORE anything lands next.
        let cc = Arc::new(CountingClock::new(1001, false));
        let edit_d = edit.clone();
        let cc_d = cc.clone();
        let decision = tokio::spawn(async move {
            let keys = ring();
            let pol = policy();
            let view = BrowserSessionEvidenceStore::new(&edit_d, &keys, &pol, cc_d.as_ref());
            view.session_decision(COOKIE_LITERAL).await
        });
        // Observe the decision Lock-waiting on the session row, bounded.
        let observer = tokio::spawn(observe_lock_waiter(pg_pool.clone()));
        let blocked = matches!(
            join_task(observer, Duration::from_secs(5), Duration::from_secs(1)).await,
            Joined::Value(true)
        );
        assert!(
            blocked,
            "the decision must be Lock-waiting on the session row"
        );
        assert_eq!(
            cc.reads(),
            0,
            "no clock read while blocked at the FOR UPDATE"
        );

        // Step 3: land the interleave WHILE attempt 1 is still blocked. Neither
        // the disable write nor the scope apply touches the session row, so both
        // commit despite the held row lock. These commits are AFTER S1 (invisible
        // to attempt 1) and BEFORE attempt 2 begins (visible to the retry).
        write_user_row(&inspect, Some("2024-06-01T00:00:00.000Z")).await;
        apply_generation_n1(&edit).await;

        // Step 4: release the toucher. It touches the row (revision advances, a
        // real post-S1 modification) and commits.
        release.open();
        let toucher_joined =
            join_task(toucher, Duration::from_secs(30), Duration::from_secs(10)).await;
        let Joined::Value(toucher_res) = toucher_joined else {
            panic!("the toucher actor did not join cleanly")
        };
        toucher_res.expect("the toucher commits its real modification");

        // Step 5: the decision's attempt 1 unblocks into a `40001` (the row was
        // modified post-S1) -> Conflict -> retry. Attempt 2 re-begins with a
        // fresh snapshot S2 that INCLUDES the interleave. No further contention
        // exists, so attempt 2 succeeds.
        let decision_joined =
            join_task(decision, Duration::from_secs(30), Duration::from_secs(10)).await;
        let Joined::Value(decision_res) = decision_joined else {
            panic!("the decision actor did not join cleanly")
        };

        let decision = decision_res.expect(
            "the retry completes: no third contender exists, so the final attempt cannot conflict",
        );
        println!("case pg_retry_reflects_interleave");

        // Step 6: the CR-6 assertion core — the completing retry reflects BOTH
        // interleaved commits, and the exact clock count proves re-execution.
        assert!(
            decision.principal_disabled(),
            "the retry reflects the interleaved disable commit"
        );
        let gen_seen = assert_single_generation(decision.scope(), "retry_pg");
        assert_eq!(
            gen_seen,
            Generation::N1,
            "the retry reflects the interleaved generation N+1"
        );
        assert_eq!(
            cc.reads(),
            3,
            "exactly one successful attempt's full clock protocol; failed attempts read 0 \
             (they die at the FOR UPDATE before now1): the retry re-executed, never resumed"
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn cr6_c1_retry_pg() {
        let (_pg, url) = crate::pg::start_pg().await;
        sc_retry_pg(&url).await;
    }
}
