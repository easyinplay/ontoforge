//! CR-3 (single-generation scope): under a driven `scope_apply` interleaving,
//! every completed decision compiles roles+bindings+definition from exactly
//! one generation. Outcomes ∈ {full generation N, full generation N+1, denial,
//! Conflict-retry}; the mixed tuple of adjudication §3.2 (wide-R × new-binding,
//! or narrow-R × unbound) NEVER occurs. This is the central never-existent-
//! state test.
//!
//! The driving mechanism differs from CR-2 by necessity (plan §3.1): `scope_apply`
//! never touches the session row and the decision never locks any metadata row,
//! so there is no lock-ordering interference to exploit. The harness composes
//! `GateClock` suspension (the in-window freeze point) with the externally-held
//! metadata lock (`request_snapshot.rs` pattern) so the scope commit lands at a
//! controlled position relative to the frozen decision.
//!
//! Position coverage (plan §3.3), stated honestly:
//! - P0 (commit pre-decision): the freshness floor — a commit landing BEFORE
//!   the snapshot is fully visible. Deterministic, no racing.
//! - P1 (frozen at now1, commit in-window): on PG-RR the snapshot is FIXED
//!   pre-commit, so full N is the ONLY possible member — asserted exactly, not
//!   as set membership. On SQLite no in-window commit is even possible (the
//!   writer reservation is held for the decision's whole life), so full N is
//!   exact there too. One driven position covers the entire window because all
//!   in-window positions are observationally equivalent under correct snapshot
//!   semantics.
//! - boundary race ×20: the commit-vs-snapshot ordering is genuinely random;
//!   BOTH outcomes are licensed, so the assertion is licensed-membership plus
//!   the never-mixed invariant, repeated K=20 as a regression fuzz floor.

use std::future::poll_fn;
use std::sync::Arc;
use std::task::Poll;
use std::time::Duration;

use super::*;

// ---------------------------------------------------------------------------
// Fixture control: generation N applies, N+1 applies, the width/binding
// difference is directly observable in the stored scope with NO racing. This
// is gate 2 of the plan — evidence that the in-test generation construction
// compiles and round-trips cleanly BEFORE any interleaving is driven.
// ---------------------------------------------------------------------------

async fn sc_fixture_control(edit: &EditStore, inspect: &Inspect) {
    race_fixture(edit, inspect).await;
    let norm_n = normalize_scope(&generation_n());

    // Generation N is applied: raceWide is WIDE and UNBOUND.
    let stored = edit.load_scope().await.expect("load scope generation N");
    assert_eq!(
        stored, norm_n,
        "the stored scope round-trips to normalized generation N"
    );
    let race = stored
        .roles
        .get(&role_name("raceWide"))
        .expect("raceWide present");
    assert!(
        race.actions
            .iter()
            .any(|a| a.as_str() == "recordMaintenance"),
        "generation N raceWide is WIDE (carries recordMaintenance)"
    );
    assert!(
        !stored.bindings.contains_key(&role_name("raceWide")),
        "generation N has NO raceWide binding"
    );

    // Apply generation N+1: raceWide narrows AND the binding appears, atomically.
    apply_generation_n1(edit).await;
    let norm_n1 = normalize_scope(&generation_n1());
    let stored = edit.load_scope().await.expect("load scope generation N+1");
    assert_eq!(
        stored, norm_n1,
        "the stored scope round-trips to normalized generation N+1"
    );
    let race = stored
        .roles
        .get(&role_name("raceWide"))
        .expect("raceWide present");
    assert!(
        !race
            .actions
            .iter()
            .any(|a| a.as_str() == "recordMaintenance"),
        "generation N+1 raceWide is NARROW (recordMaintenance removed)"
    );
    assert!(
        stored.bindings.contains_key(&role_name("raceWide")),
        "generation N+1 has the raceWide binding"
    );

    // The two generations are distinct whole scopes (the discriminator is never
    // emptiness — LOW-1 avoidance).
    assert_ne!(
        norm_n, norm_n1,
        "the generations differ in width plus binding"
    );
}

#[tokio::test]
async fn cr3_scope_fixture_control_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_fixture_control(&t.store, &i).await;
}

// ---------------------------------------------------------------------------
// S1/S2 — P0: the N+1 commit completes BEFORE the decision starts. The decision
// must see full N+1 (the freshness floor). Deterministic, no racing.
// ---------------------------------------------------------------------------

async fn sc_p0_commit_predecision(edit: &EditStore, inspect: &Inspect) {
    race_fixture(edit, inspect).await;
    apply_generation_n1(edit).await;

    let keys = ring();
    let pol = policy();
    let clock = Fixed(1001);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    let decision = view
        .session_decision(COOKIE_LITERAL)
        .await
        .expect("decision after the pre-committed N+1");
    assert_eq!(
        decision.active().def_version,
        1,
        "definition leg is constant"
    );
    let observed = assert_single_generation(decision.scope(), "p0_predecision");
    assert_eq!(
        observed,
        Generation::N1,
        "a commit landing before decision start is fully visible: exact full N+1"
    );
}

#[tokio::test]
async fn cr3_s1_p0_predecision_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_p0_commit_predecision(&t.store, &i).await;
}

// ---------------------------------------------------------------------------
// S3 — P1 deterministic on SQLite: the decision is gated frozen at now1 holding
// the database-wide writer reservation; the writer cannot even BEGIN. Release
// the decision; it completes full N (no commit was possible during its life).
// The writer commits after; a terminal fresh decision sees full N+1.
// ---------------------------------------------------------------------------

async fn sc_p1_sqlite(edit: Arc<EditStore>, inspect: &Inspect) {
    race_fixture(&edit, inspect).await;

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
    assert!(gate_seen, "the decision never entered the gate");

    // The writer is driven while the decision holds the writer reservation:
    // single-poll assert Pending (it cannot even BEGIN). This IS the writer-
    // serialization control the adjudication's CR-3 text names.
    let edit_w = edit.clone();
    let writer = async move {
        apply_generation_n1(&edit_w).await;
    };
    let mut writer = std::pin::pin!(writer);
    let first_poll = poll_fn(|cx| Poll::Ready(writer.as_mut().poll(cx))).await;
    assert!(
        first_poll.is_pending(),
        "the writer must be Pending while the decision holds the writer reservation"
    );

    // Release the decision: it completes — necessarily full N (no commit was
    // possible during its life). The gate is ALWAYS released.
    release.open();
    let decision_joined =
        join_task(decision, Duration::from_secs(30), Duration::from_secs(10)).await;
    let writer_joined = match first_poll {
        Poll::Ready(()) => Joined::Value(()),
        Poll::Pending => match tokio::time::timeout(Duration::from_secs(30), writer).await {
            Ok(()) => Joined::Value(()),
            Err(_) => Joined::TimedOut,
        },
    };

    let Joined::Value(decision_res) = decision_joined else {
        panic!("the decision actor did not join cleanly")
    };
    let Joined::Value(()) = writer_joined else {
        panic!("the writer did not complete after the decision released the reservation")
    };

    let decision = decision_res.expect("the frozen decision completes");
    assert_eq!(
        decision.active().def_version,
        1,
        "definition leg is constant"
    );
    let observed = assert_single_generation(decision.scope(), "p1_sqlite");
    assert_eq!(
        observed,
        Generation::N,
        "exact full N: no in-window commit is possible under the writer reservation"
    );

    // Terminal freshness bracket: a fresh decision sees full N+1.
    let keys = ring();
    let pol = policy();
    let clock = Fixed(1100);
    let view = BrowserSessionEvidenceStore::new(&edit, &keys, &pol, &clock);
    let terminal = view
        .session_decision(COOKIE_LITERAL)
        .await
        .expect("terminal decision");
    let observed = assert_single_generation(terminal.scope(), "p1_sqlite_terminal");
    assert_eq!(
        observed,
        Generation::N1,
        "the terminal decision sees the committed N+1"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cr3_s3_p1_frozen_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_p1_sqlite(t.store.clone(), &i).await;
}

// ---------------------------------------------------------------------------
// S5/S6 — boundary race ×K: writer and decision launched together with no
// gating. Both outcomes are licensed; the assertion is licensed-membership
// plus the never-mixed invariant. The N/N+1 distribution is recorded.
// ---------------------------------------------------------------------------

const K: usize = 20;

/// One boundary-race iteration: the store is at generation N on entry. The
/// decision and the N+1 writer are launched together. The writer carries a
/// PRE-COMPUTED plan (props + hash) so its race-relevant work is the bare
/// `scope_apply` write transaction — without this the compile+plan preamble
/// makes the decision trivially win every time and the race is not genuine.
/// Returns the generation the decision saw (N or N+1), after asserting
/// never-mixed.
async fn race_once(
    edit: &Arc<EditStore>,
    scope_n1: &ScopeSet,
    props_n1: &BTreeMap<ObjectTypeName, std::collections::BTreeSet<PropertyName>>,
    hash_n1: &str,
) -> Generation {
    let edit_d = edit.clone();
    let edit_w = edit.clone();
    let scope_n1 = scope_n1.clone();
    let props_n1 = props_n1.clone();
    let hash_n1 = hash_n1.to_owned();
    let decision = tokio::spawn(async move {
        let keys = ring();
        let pol = policy();
        let clock = Fixed(1001);
        let view = BrowserSessionEvidenceStore::new(&edit_d, &keys, &pol, &clock);
        view.session_decision(COOKIE_LITERAL).await
    });
    let writer = tokio::spawn(async move {
        edit_w
            .scope_apply(&scope_n1, &props_n1, &hash_n1, "race-harness")
            .await
            .expect("boundary writer apply");
    });
    let decision_joined =
        join_task(decision, Duration::from_secs(30), Duration::from_secs(10)).await;
    let writer_joined = join_task(writer, Duration::from_secs(30), Duration::from_secs(10)).await;
    let Joined::Value(decision_res) = decision_joined else {
        panic!("boundary-race decision did not join cleanly")
    };
    let Joined::Value(()) = writer_joined else {
        panic!("boundary-race writer did not complete")
    };
    let decision = decision_res.expect("boundary-race decision completes");
    assert_eq!(
        decision.active().def_version,
        1,
        "definition leg is constant"
    );
    assert_single_generation(decision.scope(), "boundary_race")
}

/// Drives the K-fold boundary race on one store. After each race the store is
/// at N+1 (the writer always commits); it is reset to N with a real apply
/// before the next iteration. Returns `(count_before, count_after)` — how many
/// runs saw generation N versus N+1.
async fn drive_boundary(edit: Arc<EditStore>, inspect: &Inspect) -> (usize, usize) {
    race_fixture(&edit, inspect).await;
    let ontology = aviation();
    let scope_n1 = generation_n1();
    let props_n1 = compile_props(&ontology, &scope_n1);
    let mut count_before = 0;
    let mut count_after = 0;
    for iteration in 0..K {
        // Loop entry invariant: the store holds generation N. After the first
        // fixture apply this is trivially true; after each race the writer left
        // N+1, so reset with a real N+1->N apply.
        if iteration > 0 {
            reset_to_generation_n(&edit).await;
        }
        // Pre-compute the writer's plan in the MAIN task (before spawning), so
        // the racing writer's only work is the bare write transaction. This is
        // what makes the race genuine rather than a trivial decision win.
        let plan = edit
            .scope_plan(&scope_n1, &props_n1)
            .await
            .expect("boundary writer plan");
        match race_once(&edit, &scope_n1, &props_n1, &plan.hash).await {
            Generation::N => count_before += 1,
            Generation::N1 => count_after += 1,
            other => panic!("boundary race outcome must be a full generation, got {other:?}"),
        }
    }
    (count_before, count_after)
}

/// Applies generation N as a real transition (the store is at N+1 after a
/// race). Honest reset; never a no-op.
async fn reset_to_generation_n(edit: &EditStore) {
    let ontology = aviation();
    let scope = generation_n();
    let props = compile_props(&ontology, &scope);
    let plan = edit.scope_plan(&scope, &props).await.expect("reset plan");
    edit.scope_apply(&scope, &props, &plan.hash, "race-harness")
        .await
        .expect("reset to generation N");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cr3_s5_boundary_race_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    let (count_before, count_after) = drive_boundary(t.store.clone(), &i).await;
    println!("case boundary_distribution n={count_before} n1={count_after}");
    assert_eq!(
        count_before + count_after,
        K,
        "every boundary run yields a full generation"
    );
}

#[cfg(feature = "embedded-pg")]
mod pg {
    use super::*;
    use ontoforge_storage::store::{BackendSettings, definition_lock_key};

    /// S4 — P1 deterministic on PG: the externally-held advisory lock
    /// serializes the scope writer so its commit lands at a controlled position
    /// INSIDE the frozen decision's window. On PG-RR the decision's snapshot
    /// was fixed at its first statement (before now1), so the in-window commit
    /// is categorically invisible — full N is the ONLY possible member,
    /// asserted exactly (never set-membership, which would be vacuous here).
    ///
    /// Ordering precision (plan §3.4): the advisory lock is released, the
    /// writer is awaited to completion BEFORE the decision's gate is released,
    /// so the commit provably lands inside the window. `pg_store_full` is
    /// required (not `pg_store`) because the advisory key derives from
    /// `schema_edit`.
    async fn sc_p1_pg(url: &str) {
        let (store, inspect, settings) = crate::pg::pg_store_full(url).await;
        let edit = std::sync::Arc::new(store);
        race_fixture(&edit, &inspect).await;

        let schema_edit = match &settings.backend {
            BackendSettings::Postgres { schema_edit, .. } => schema_edit.clone(),
            BackendSettings::Sqlite { .. } => panic!("pg_store_full yields postgres settings"),
        };
        let key = definition_lock_key(&schema_edit);
        let Inspect::Pg(side_pool) = &inspect else {
            panic!("pg adapter")
        };

        // Step 1: externally hold the advisory lock in a side transaction.
        let mut hold = side_pool.begin().await.expect("advisory-hold transaction");
        sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(key)
            .execute(&mut *hold)
            .await
            .expect("advisory lock held");

        // Step 2: spawn the writer — it blocks inside apply_in at
        // advisory_xact_lock, BEFORE any write.
        let edit_w = edit.clone();
        let writer = tokio::spawn(async move {
            apply_generation_n1(&edit_w).await;
        });

        // Step 3: spawn the decision with a GateClock; await gate entry. The
        // decision is frozen at now1, row lock held, snapshot fixed pre-N+1
        // (the writer has not committed — it cannot even write).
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
        assert!(gate_seen, "the decision never entered the gate");

        // Step 4: release the advisory lock — the writer now runs to completion
        // and COMMITS INSIDE THE WINDOW while the decision is still frozen.
        hold.commit().await.expect("release advisory lock");

        // Step 5: await the writer to completion BEFORE releasing the decision
        // gate, so the commit provably lands inside the window.
        let writer_joined =
            join_task(writer, Duration::from_secs(30), Duration::from_secs(10)).await;
        let Joined::Value(()) = writer_joined else {
            panic!("the writer did not complete after the advisory lock was released")
        };

        // Step 6: release the decision gate — it completes on its pre-commit
        // snapshot. The gate is ALWAYS released (Drop is the backstop).
        release.open();
        let decision_joined =
            join_task(decision, Duration::from_secs(30), Duration::from_secs(10)).await;
        let Joined::Value(decision_res) = decision_joined else {
            panic!("the decision actor did not join cleanly")
        };

        // Step 7: exact full N — on PG-RR the only possible member.
        let decision = decision_res.expect("the frozen decision completes");
        assert_eq!(
            decision.active().def_version,
            1,
            "definition leg is constant"
        );
        let observed = assert_single_generation(decision.scope(), "p1_pg");
        assert_eq!(
            observed,
            Generation::N,
            "exact full N: the RR snapshot precedes the in-window commit categorically"
        );

        // Step 8: terminal freshness bracket — a fresh decision sees full N+1.
        let keys = ring();
        let pol = policy();
        let clock = Fixed(1100);
        let view = BrowserSessionEvidenceStore::new(&edit, &keys, &pol, &clock);
        let terminal = view
            .session_decision(COOKIE_LITERAL)
            .await
            .expect("terminal decision");
        let gen_seen = assert_single_generation(terminal.scope(), "p1_pg_terminal");
        assert_eq!(
            gen_seen,
            Generation::N1,
            "the terminal decision sees the committed N+1"
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn cr3_pg_scenarios() {
        let (_pg, url) = crate::pg::start_pg().await;

        // Fixture control on PG.
        {
            let (store, inspect) = crate::pg::pg_store(&url).await;
            sc_fixture_control(&store, &inspect).await;
        }
        // S2 — P0 on PG.
        {
            let (store, inspect) = crate::pg::pg_store(&url).await;
            sc_p0_commit_predecision(&store, &inspect).await;
        }
        // S4 — P1 frozen-at-now1 on PG with the externally-held advisory lock.
        {
            sc_p1_pg(&url).await;
        }
        // S6 — boundary race on PG.
        {
            let (store, inspect) = crate::pg::pg_store(&url).await;
            let (count_before, count_after) =
                drive_boundary(std::sync::Arc::new(store), &inspect).await;
            println!("case boundary_distribution n={count_before} n1={count_after}");
            assert_eq!(
                count_before + count_after,
                K,
                "every boundary run yields a full generation"
            );
        }
    }
}
