//! `session_decision` contract tests: the coherent single-transaction
//! authorization-decision seam (P-06 task 1; 261201-dws adjudication §5/§8).
//! Shared scenarios run on SQLite and PostgreSQL through the same `Inspect`
//! adapter; the fixture and clock protocol are the restore suite's verbatim.
//!
//! CR coverage of this file: CR-1 (D1), the positive control (D2), CR-4
//! (D3/D4), CR-5 structural evidence (D5 PG / D6 SQLite), CR-8 parity (D7).
//! CR-2/CR-3/CR-6 driven interleavings are task 2, explicitly out of scope.

use super::restore::{COOKIE_LITERAL, sealed_fixture};
#[cfg(feature = "embedded-pg")]
use super::restore::{DIGEST_LITERAL, hex32};
use super::*;

use ontoforge_auth::scope::{ScopeInputs, compile_scope};
use ontoforge_schema::ir::{AttrType, Ontology, ScopeSet};
use ontoforge_schema::load_dir;
use ontoforge_schema::load_scope_dir;
use ontoforge_storage::reload::{ReloadOptions, reload};
use ontoforge_storage::scope_store::normalize_scope;
use std::collections::BTreeMap;

const AVIATION: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/ontologies/aviation"
);
const AVIATION_SCOPE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/scopes/aviation"
);

fn aviation() -> Ontology {
    let out = load_dir(camino::Utf8Path::new(AVIATION));
    assert!(out.diagnostics.is_empty(), "{:#?}", out.diagnostics);
    out.ontology.expect("aviation ontology")
}

fn aviation_scope() -> ScopeSet {
    let out = load_scope_dir(camino::Utf8Path::new(AVIATION_SCOPE));
    assert!(out.diagnostics.is_empty(), "{:#?}", out.diagnostics);
    out.scope.expect("aviation scope")
}

/// The normalized applied scope of the aviation fixture, or a test panic.
/// Kept in a cell because `scope()` comparisons must not re-read the store.
struct DecisionFixture {
    normalized: ScopeSet,
}

/// Reloads the aviation ontology and applies the aviation scope exactly as
/// `tests/request_snapshot.rs` does (the verified recipe): compile the scope
/// for row-filter properties, plan, apply. Returns the normalized stored
/// scope the decision must report verbatim.
async fn prepare_metadata(edit: &EditStore) -> DecisionFixture {
    let ontology = aviation();
    reload(edit, &ontology, &ReloadOptions::default())
        .await
        .expect("reload aviation");
    let scope = aviation_scope();
    let compiled = compile_scope(&ScopeInputs {
        ontology: &ontology,
        profile: None,
        attrs: &BTreeMap::from([("homeAirports".to_owned(), AttrType::StringList)]),
        scope: &scope,
        sources: None,
    })
    .expect("compile scope");
    let props = compiled.row_filter_properties();
    let plan = edit.scope_plan(&scope, &props).await.expect("scope plan");
    edit.scope_apply(&scope, &props, &plan.hash, "decision-test")
        .await
        .expect("scope apply");
    DecisionFixture {
        normalized: normalize_scope(&scope),
    }
}

/// Inserts the sealed gen7/rev9 fixture and prepares definition + scope.
async fn decision_fixture(edit: &EditStore, inspect: &Inspect) -> DecisionFixture {
    inspect.insert_session(&sealed_fixture()).await;
    prepare_metadata(edit).await
}

/// Writes an `of_user` row through the test fixture path (the D-02
/// break-glass shape by construction): all five original columns plus
/// `disabled_at`. `disabled` is the timestamp text or None for NULL.
async fn write_user_row(inspect: &Inspect, disabled: Option<&str>) {
    let sqlite = matches!(inspect, Inspect::Sqlite(_));
    let sql = match (sqlite, disabled) {
        (true, Some(_)) => {
            "INSERT INTO of_user (principal_id, issuer, subject, created_at, last_login_at, disabled_at) \
             VALUES ($1, 'iss_test', 'sub_test', $2, $2, $3)"
        }
        (false, Some(_)) => {
            "INSERT INTO of_user (principal_id, issuer, subject, created_at, last_login_at, disabled_at) \
             VALUES ($1, 'iss_test', 'sub_test', CAST($2 AS timestamptz), CAST($2 AS timestamptz), CAST($3 AS timestamptz))"
        }
        (true, None) => {
            "INSERT INTO of_user (principal_id, issuer, subject, created_at, last_login_at, disabled_at) \
             VALUES ($1, 'iss_test', 'sub_test', $2, $2, NULL)"
        }
        (false, None) => {
            "INSERT INTO of_user (principal_id, issuer, subject, created_at, last_login_at, disabled_at) \
             VALUES ($1, 'iss_test', 'sub_test', CAST($2 AS timestamptz), CAST($2 AS timestamptz), NULL)"
        }
    };
    exec_user_insert(inspect, sql, disabled).await;
}

/// Runs one fixture insert with two always-bound text values plus the
/// optional `disabled_at` text. Fixture setup only; values are bound, never
/// interpolated.
async fn exec_user_insert(inspect: &Inspect, sql: &str, disabled: Option<&str>) {
    match inspect {
        Inspect::Sqlite(pool) => {
            let query = sqlx::query(sqlx::AssertSqlSafe(sql.to_owned()))
                .bind("iss_test|sub_test")
                .bind("2024-01-01T00:00:00.000Z");
            let query = match disabled {
                Some(ts) => query.bind(ts),
                None => query,
            };
            query.execute(pool).await.unwrap();
        }
        #[cfg(feature = "embedded-pg")]
        Inspect::Pg(pool) => {
            let query = sqlx::query(sqlx::AssertSqlSafe(sql.to_owned()))
                .bind("iss_test|sub_test")
                .bind("2024-01-01T00:00:00.000Z");
            let query = match disabled {
                Some(ts) => query.bind(ts),
                None => query,
            };
            query.execute(pool).await.unwrap();
        }
    }
}

// ---------------------------------------------------------------------------
// CR-1 (fresh revocation) and the positive control.
// ---------------------------------------------------------------------------

/// D1: baseline decision succeeds at 1000; after `revoke_cookie` at 1001 the
/// same seam denies with `InvalidSession` — the seam inherits revocation
/// semantics rather than reimplementing them.
pub(super) async fn sc_decision_denies_after_fresh_revocation(edit: &EditStore, inspect: &Inspect) {
    decision_fixture(edit, inspect).await;
    let keys = ring();
    let pol = policy();

    let clock = Fixed(1000);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    view.session_decision(COOKIE_LITERAL)
        .await
        .expect("baseline decision succeeds");

    let clock = Fixed(1001);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    view.revoke_cookie(COOKIE_LITERAL).await.expect("revoke");

    let row = &inspect.stored().await[0];
    assert_eq!(row.revoked_at, Some(1001), "revocation marker landed");
    assert_eq!(row.revision, vec![0, 0, 0, 0, 0, 0, 0, 10]);
    assert_eq!(
        row.last_activity_at, 1000,
        "no touch mutation besides revoke"
    );
    assert_eq!(row.idle_expires_at, 1300);

    let clock = Fixed(1001);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    assert_eq!(
        view.session_decision(COOKIE_LITERAL).await.unwrap_err(),
        SessionStoreError::InvalidSession,
        "a revocation committed before decision start must deny"
    );
}

/// D2: the positive control — a successful decision returns the fixture's
/// evidence verbatim, reports not-disabled with NO `of_user` row at all
/// (the absent-row half of CR-4), carries `def_version` 1 and the normalized
/// applied scope, and commits the guarded touch exactly as restore would.
pub(super) async fn sc_decision_success_shape_is_complete(edit: &EditStore, inspect: &Inspect) {
    let fixture = decision_fixture(edit, inspect).await;
    let keys = ring();
    let pol = policy();
    let clock = Fixed(1001);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    let decision = view
        .session_decision(COOKIE_LITERAL)
        .await
        .expect("decision");

    let ev = decision.evidence();
    let p = ev.principal();
    assert_eq!(p.issuer, "iss_test");
    assert_eq!(p.subject, "sub_test");
    assert!(p.groups.contains("grp_ALPHA_canary_9f1"));
    assert_eq!(ev.times().issued_at, 900);
    assert_eq!(ev.times().verified_at, 1000);
    assert_eq!(ev.times().token_expires_at, 5000);
    assert_eq!(ev.policy_fingerprint(), &FP);

    assert!(
        !decision.principal_disabled(),
        "no of_user row exists: absent means NOT disabled"
    );
    assert_eq!(decision.active().def_version, 1);
    assert_eq!(decision.scope(), &fixture.normalized);
    assert!(
        format!("{decision:?}") == "SessionDecision([redacted])",
        "decision debug must be the static redacted form"
    );

    // The guarded touch committed inside the decision exactly as restore's.
    let row = &inspect.stored().await[0];
    assert_eq!(row.last_activity_at, 1001);
    assert_eq!(row.idle_expires_at, 1301);
    assert_eq!(row.revision, vec![0, 0, 0, 0, 0, 0, 0, 10]);
    assert_eq!(row.generation, vec![0, 0, 0, 0, 0, 0, 0, 7]);
}

// ---------------------------------------------------------------------------
// CR-4 (fresh disable + absent-row semantics).
// ---------------------------------------------------------------------------

/// D3: baseline success; then the break-glass write sets `disabled_at` and
/// the seam SUCCEEDS while REPORTING `principal_disabled() == true`. The seam
/// never denies on the flag — enforcement (401 + revocation) is P-05's
/// mapping, and a denying seam would be over-implementation.
pub(super) async fn sc_decision_reports_disabled_after_breakglass_write(
    edit: &EditStore,
    inspect: &Inspect,
) {
    decision_fixture(edit, inspect).await;
    let keys = ring();
    let pol = policy();

    let clock = Fixed(1000);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    let baseline = view
        .session_decision(COOKIE_LITERAL)
        .await
        .expect("baseline");
    assert!(!baseline.principal_disabled());

    write_user_row(inspect, Some("2024-06-01T00:00:00.000Z")).await;

    let clock = Fixed(1000);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    let decision = view
        .session_decision(COOKIE_LITERAL)
        .await
        .expect("the seam reports the flag; it never denies on it");
    assert!(
        decision.principal_disabled(),
        "nonnull disabled_at must be reported as disabled"
    );
}

/// D4: both halves of the locked absent-row semantics in one place — no row
/// at all is not disabled, and a row with NULL `disabled_at` is not disabled.
pub(super) async fn sc_decision_absent_user_row_is_not_disabled(
    edit: &EditStore,
    inspect: &Inspect,
) {
    decision_fixture(edit, inspect).await;
    let keys = ring();
    let pol = policy();

    // Half one: no of_user row exists at all.
    let clock = Fixed(1000);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    let decision = view
        .session_decision(COOKIE_LITERAL)
        .await
        .expect("absent row");
    assert!(
        !decision.principal_disabled(),
        "absent of_user row is NOT disabled"
    );

    // Half two: the row exists with disabled_at NULL.
    write_user_row(inspect, None).await;
    let clock = Fixed(1000);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    let decision = view
        .session_decision(COOKIE_LITERAL)
        .await
        .expect("null row");
    assert!(
        !decision.principal_disabled(),
        "NULL disabled_at is NOT disabled"
    );
}

// ---------------------------------------------------------------------------
// SQLite wrappers: each scenario gets a fresh owned store.
// ---------------------------------------------------------------------------

#[tokio::test]
async fn decision_denies_after_fresh_revocation() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_decision_denies_after_fresh_revocation(&t.store, &i).await;
}

#[tokio::test]
async fn decision_success_shape_is_complete() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_decision_success_shape_is_complete(&t.store, &i).await;
}

#[tokio::test]
async fn decision_reports_disabled_after_breakglass_write() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_decision_reports_disabled_after_breakglass_write(&t.store, &i).await;
}

#[tokio::test]
async fn decision_absent_user_row_is_not_disabled() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_decision_absent_user_row_is_not_disabled(&t.store, &i).await;
}

// ---------------------------------------------------------------------------
// CR-5 structural evidence — backend-specific shapes (D5 PG, D6 SQLite).
// ---------------------------------------------------------------------------

/// D6: a side-pool `BEGIN IMMEDIATE` write reservation makes the decision
/// future definitively Pending with zero clock reads (the queue-conformance
/// shape of `sql_exit.rs`'s SQLite test); after release the decision
/// completes. A read-only deferred transaction WOULD proceed under the
/// reservation in WAL mode, so Pending is genuine evidence of the
/// immediate-write shape.
#[tokio::test]
async fn decision_sqlite_writer_exclusion() {
    use std::future::Future;
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    decision_fixture(&t.store, &i).await;

    // The side pool holds the write reservation of the whole database file.
    let side = t.side_pool().await;
    let held = side
        .begin_with("BEGIN IMMEDIATE")
        .await
        .expect("side write reservation");

    let clock = GateClockLite::new(1000);
    let keys = ring();
    let pol = policy();
    let view = BrowserSessionEvidenceStore::new(&t.store, &keys, &pol, &clock);
    let mut fut = std::pin::pin!(view.session_decision(COOKIE_LITERAL));
    let waker = futures_util::task::noop_waker();
    let mut cx = std::task::Context::from_waker(&waker);
    assert!(
        fut.as_mut().poll(&mut cx).is_pending(),
        "the decision must be Pending under the held write reservation"
    );
    assert_eq!(
        clock.reads(),
        0,
        "no clock read may precede acquisition of the write reservation"
    );

    // Release the reservation; a fresh decision completes. The pinned future
    // is dropped with `fut` here (scope end), before the commit.
    held.commit().await.expect("release reservation");
    let clock = Fixed(1000);
    let view = BrowserSessionEvidenceStore::new(&t.store, &keys, &pol, &clock);
    view.session_decision(COOKIE_LITERAL)
        .await
        .expect("decision completes after the reservation is released");
}

/// A counting clock without PG-only cfgs: reads are counted so a blocked
/// future provably performs no validation read (mirrors the restore suite's
/// `GateClock` shape, available on every feature set).
struct GateClockLite {
    now: std::sync::atomic::AtomicI64,
    reads: std::sync::atomic::AtomicUsize,
}

impl GateClockLite {
    fn new(now: i64) -> Self {
        Self {
            now: std::sync::atomic::AtomicI64::new(now),
            reads: std::sync::atomic::AtomicUsize::new(0),
        }
    }
    fn reads(&self) -> usize {
        self.reads.load(std::sync::atomic::Ordering::SeqCst)
    }
}

impl SessionClock for GateClockLite {
    fn unix_seconds(&self) -> Result<i64, SessionClockError> {
        self.reads.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(self.now.load(std::sync::atomic::Ordering::SeqCst))
    }
}

// ---------------------------------------------------------------------------
// CR-8 parity: the PG scenario loop mirroring D1–D4 in fresh schema pairs,
// plus the PG-only D5 coherence evidence.
// ---------------------------------------------------------------------------

#[cfg(feature = "embedded-pg")]
pub(crate) mod pg {
    use super::*;

    /// D5: the RR coherence evidence of the decision's FULL input set. A side
    /// transaction holds the session row FOR UPDATE; while the decision is
    /// blocked in a Lock wait on that row, external commits land (the
    /// break-glass disable write and a full-sync scope replacement). After
    /// release the decision completes and its output tuple is
    /// generation-coherent: pre-change (not disabled, original scope) or
    /// post-change — under RR semantics the snapshot was fixed before the
    /// external commits, so pre-change is the expected outcome. The mixed
    /// tuple (disabled=false × new scope, or disabled=true × old scope) must
    /// never occur. Structural evidence only; the driven interleaving matrix
    /// is task 2.
    async fn sc_decision_pg_rr_conformance(url: &str) {
        let (store, inspect) = crate::pg::pg_store(url).await;
        let fixture = decision_fixture(&store, &inspect).await;
        let Inspect::Pg(side) = &inspect else {
            panic!("pg adapter")
        };
        let digest = hex32(DIGEST_LITERAL);
        let mut blocker = side.begin().await.expect("blocker tx");
        sqlx::query("SELECT 1 FROM of_browser_session WHERE session_id_hash=$1 FOR UPDATE")
            .bind(digest.to_vec())
            .fetch_one(&mut *blocker)
            .await
            .expect("blocker lock");

        let clock = GateClockLite::new(1000);
        let keys = ring();
        let pol = policy();
        let view = BrowserSessionEvidenceStore::new(&store, &keys, &pol, &clock);
        let fut = view.session_decision(COOKIE_LITERAL);
        let (result, ()) = tokio::join!(fut, async {
            // (i) the decision is blocked in a Lock wait on the session row —
            // inside a transaction waiting on the row lock.
            await_lock_blocked(side).await;
            assert_eq!(
                clock.reads(),
                0,
                "no validation clock read while blocked on the row lock"
            );
            // (ii) external commits land while the decision is blocked: the
            // break-glass disable write and a full-sync scope replacement.
            write_user_row(&inspect, Some("2024-06-01T00:00:00.000Z")).await;
            let revoked = ScopeSet::default();
            let ontology = aviation();
            let scope = aviation_scope();
            let compiled = compile_scope(&ScopeInputs {
                ontology: &ontology,
                profile: None,
                attrs: &BTreeMap::from([("homeAirports".to_owned(), AttrType::StringList)]),
                scope: &scope,
                sources: None,
            })
            .expect("compile scope");
            let props = compiled.row_filter_properties();
            let plan = store
                .scope_plan(&revoked, &props)
                .await
                .expect("revoke-generation plan");
            store
                .scope_apply(&revoked, &props, &plan.hash, "decision-d5")
                .await
                .expect("external scope replacement commits");
            // (iii) release the row lock: the decision completes.
            blocker.commit().await.expect("release blocker");
        });
        let decision = result.expect("the decision must complete after release");
        let mixed_one = !decision.principal_disabled() && decision.scope() == &ScopeSet::default();
        let mixed_two = decision.principal_disabled() && decision.scope() == &fixture.normalized;
        assert!(
            !mixed_one && !mixed_two,
            "the mixed-generation tuple never occurs: disabled flag and scope \
             must agree on one generation"
        );
        assert!(
            !decision.principal_disabled() && decision.scope() == &fixture.normalized,
            "RR snapshot fixed before the external commits: the pre-change \
             generation is the expected outcome (disabled={} scope-eq-normalized={})",
            decision.principal_disabled(),
            decision.scope() == &fixture.normalized
        );
    }

    /// Waits until the server reports one lock-blocked SELECT naming the
    /// session table, bounded (the `WAITING_SELECT_SQL` shape of the restore
    /// suite, restricted to the owned ephemeral instance).
    async fn await_lock_blocked(side: &sqlx::PgPool) {
        const SQL: &str = "SELECT EXISTS (SELECT 1 FROM pg_stat_activity \
             WHERE datname=current_database() AND pid<>pg_backend_pid() \
             AND state='active' AND wait_event_type='Lock' AND query ILIKE 'SELECT%' \
             AND position('of_browser_session' in query)>0)";
        let mut conn = side.acquire().await.expect("probe conn");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        loop {
            let blocked: bool = sqlx::query_scalar(SQL)
                .fetch_one(&mut *conn)
                .await
                .expect("activity probe");
            if blocked {
                return;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "the decision never became lock-blocked on the session row"
            );
            tokio::task::yield_now().await;
        }
    }

    /// D5 entry: PG-only structural coherence evidence.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn decision_pg_rr_conformance() {
        let (_pg, url) = crate::pg::start_pg().await;
        sc_decision_pg_rr_conformance(&url).await;
    }

    /// D7: the PG parity loop mirroring D1–D4 in fresh schema pairs — the
    /// `restore_scenarios_pg` idiom (single embedded server, `pg_store()`
    /// per scenario).
    #[tokio::test]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn decision_parity_scenarios_pg() {
        let (_pg, url) = crate::pg::start_pg().await;
        for scenario in 0..4 {
            let (store, inspect) = crate::pg::pg_store(&url).await;
            match scenario {
                0 => sc_decision_denies_after_fresh_revocation(&store, &inspect).await,
                1 => sc_decision_success_shape_is_complete(&store, &inspect).await,
                2 => sc_decision_reports_disabled_after_breakglass_write(&store, &inspect).await,
                _ => sc_decision_absent_user_row_is_not_disabled(&store, &inspect).await,
            }
        }
    }
}
