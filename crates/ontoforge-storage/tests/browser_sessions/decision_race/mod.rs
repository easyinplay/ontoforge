//! P-06 task 2 deterministic coherence race harness (261202-l5t): the driven
//! interleavings of adjudication 261201-dws §8 covering CR-2 (mid-window
//! revocation), CR-3 (single-generation scope under driven interleaving) and
//! CR-6 (retry freshness), completing the CR-8 parity matrix.
//!
//! TEST-ONLY. No production seam is modified; suspension is entirely through
//! the external `SessionClock` injection seam (the T6a GateClock/CountingClock
//! idiom — external seams, not production observation hooks). The decisive
//! design fact (§1 of the plan): the decision's first clock read (`now1`) sits
//! strictly after the session row lock and strictly before every metadata
//! read, because it IS the shared `locked_inner` code of restore. One gate
//! therefore simultaneously proves the row lock held, freezes the metadata-read
//! sequence, and (on PG-RR) oracles the snapshot position.
//!
//! Outcome sets are closed and verbatim: CR-2 outcomes ∈ {deny,
//! licensed-completion}; CR-3 outcomes ∈ {full generation N, full generation
//! N+1, denial, Conflict-retry}; the mixed tuple NEVER occurs. Exact members
//! are asserted wherever the driven position pre-computes them; the observed
//! member is always printed as a static `case` label.

use std::future::poll_fn;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, OnceLock};
use std::task::Poll;
use std::time::Duration;

use ontoforge_auth::scope::{ScopeInputs, compile_scope};
use ontoforge_schema::ir::{
    ActionTypeName, AttrType, ObjectTypeName, Ontology, PropertyName, Role, RoleBinding, RoleName,
    ScopeSet, Subject, TypeGrant,
};
use ontoforge_schema::load_dir;
use ontoforge_schema::load_scope_dir;
use ontoforge_storage::reload::{ReloadOptions, reload};
use ontoforge_storage::scope_store::normalize_scope;
use std::collections::BTreeMap;

use super::restore::{COOKIE_LITERAL, sealed_fixture};
use super::*;

#[path = "retry_races.rs"]
mod retry_races;
#[path = "revoke_races.rs"]
mod revoke_races;
#[path = "scope_races.rs"]
mod scope_races;

const AVIATION: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/ontologies/aviation"
);
const AVIATION_SCOPE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/scopes/aviation"
);

pub(super) fn aviation() -> Ontology {
    let out = load_dir(camino::Utf8Path::new(AVIATION));
    assert!(out.diagnostics.is_empty(), "{:#?}", out.diagnostics);
    out.ontology.expect("aviation ontology")
}

pub(super) fn aviation_scope() -> ScopeSet {
    let out = load_scope_dir(camino::Utf8Path::new(AVIATION_SCOPE));
    assert!(out.diagnostics.is_empty(), "{:#?}", out.diagnostics);
    out.scope.expect("aviation scope")
}

// ---------------------------------------------------------------------------
// Clock injection seams (T6a idiom, test-helper duplication across modules).
// ---------------------------------------------------------------------------

/// First call announces entry (retained permit), then blocks on the release
/// channel; every successful call returns `now`, later calls never block.
/// Blocks ONLY the first clock read — which in the decision seam is `now1`,
/// read strictly after the row lock and before every metadata read.
pub(super) struct GateClock {
    pub(super) entered: tokio::sync::Notify,
    calls: AtomicUsize,
    rx: Mutex<Receiver<()>>,
    now: i64,
}

impl GateClock {
    pub(super) fn pair(now: i64) -> (Arc<Self>, Release) {
        let (tx, rx) = channel();
        (
            Arc::new(Self {
                entered: tokio::sync::Notify::new(),
                calls: AtomicUsize::new(0),
                rx: Mutex::new(rx),
                now,
            }),
            Release(Some(tx)),
        )
    }
}

impl SessionClock for GateClock {
    fn unix_seconds(&self) -> Result<i64, SessionClockError> {
        if self.calls.fetch_add(1, Ordering::SeqCst) == 0 {
            self.entered.notify_one();
            // Bounded so a genuinely hung gate fails rather than hangs, but
            // generous: the CR-3/CR-6 PG drives interpose a full `scope_apply`
            // writer commit between gate-entry and release, which on a loaded
            // embedded-PG machine can take tens of seconds. The bound is a
            // backstop, never a timing assertion.
            self.rx
                .lock()
                .map_err(|_| SessionClockError)?
                .recv_timeout(Duration::from_secs(60))
                .map_err(|_| SessionClockError)?;
        }
        Ok(self.now)
    }
}

/// One-shot gate release: `open` sends exactly once; Drop sends if not yet
/// opened. A closed receiver never panics. Release ALWAYS happens — Drop is
/// the backstop even if the driver path exits early.
pub(super) struct Release(Option<Sender<()>>);

impl Release {
    pub(super) fn open(&mut self) {
        if let Some(tx) = self.0.take() {
            let _ = tx.send(());
        }
    }
}

impl Drop for Release {
    fn drop(&mut self) {
        self.open();
    }
}

/// Counting clock: counts every read (`SeqCst`); `fail` returns Err, otherwise
/// Ok(`now`). The exact-read-count oracle is the executable proof that a
/// `Conflict` retry re-entered the transaction rather than reusing state.
pub(super) struct CountingClock {
    fail: bool,
    now: i64,
    reads: AtomicUsize,
}

impl CountingClock {
    pub(super) fn new(now: i64, fail: bool) -> Self {
        Self {
            fail,
            now,
            reads: AtomicUsize::new(0),
        }
    }
    pub(super) fn reads(&self) -> usize {
        self.reads.load(Ordering::SeqCst)
    }
}

impl SessionClock for CountingClock {
    fn unix_seconds(&self) -> Result<i64, SessionClockError> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        if self.fail {
            Err(SessionClockError)
        } else {
            Ok(self.now)
        }
    }
}

// ---------------------------------------------------------------------------
// Bounded task-cleanup seam (mirrors actors_cleanup.rs verbatim shape).
// ---------------------------------------------------------------------------

/// Closed outcome of joining a spawned task. Neither `TimedOut` nor
/// `CancelTimedOut` is a success; encoding join outcomes lets the driver
/// always release gates and join remaining handles before asserting.
pub(super) enum Joined<T> {
    Value(T),
    Failed,
    TimedOut,
    CancelTimedOut,
}

/// Joins `task` for up to `wait`; on timeout requests abort and awaits the
/// cancellation for up to `cancel`, never panicking and never silently
/// dropping a live handle.
pub(super) async fn join_task<T>(
    mut task: tokio::task::JoinHandle<T>,
    wait: Duration,
    cancel: Duration,
) -> Joined<T> {
    match tokio::time::timeout(wait, &mut task).await {
        Ok(Ok(value)) => Joined::Value(value),
        Ok(Err(_)) => Joined::Failed,
        Err(_) => {
            task.abort();
            match tokio::time::timeout(cancel, &mut task).await {
                Ok(_) => Joined::TimedOut,
                Err(_) => Joined::CancelTimedOut,
            }
        }
    }
}

// ---------------------------------------------------------------------------
// SQLite second-actor driver: poll EXACTLY once, record Pending + pre-release
// clock reads, always release, then await with a 30s bound.
// ---------------------------------------------------------------------------

/// Drives the pinned second future on SQLite: single-poll Pending proof plus
/// zero-clock-read proof, then release and a bounded await. Never re-polls a
/// completed future; a timeout is encoded, never panicked.
pub(super) async fn drive_second_sqlite<F: std::future::Future>(
    second: F,
    cc: &CountingClock,
    release: &mut Release,
) -> (bool, usize, Joined<F::Output>) {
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

// ---------------------------------------------------------------------------
// PG observer: a Lock-waiting peer on our session table, EXISTS oracle.
// ---------------------------------------------------------------------------

/// Root-authored observer SQL, ONLY against the owned ephemeral local PG:
/// is another backend actively Lock-waiting on a SELECT that names our
/// session table? Both CR-2 actors block at their row-load SELECT FOR UPDATE,
/// so the SELECT-matching observer shape is reusable verbatim for both orders.
#[cfg(feature = "embedded-pg")]
pub(super) const OBSERVER_SQL: &str = "SELECT EXISTS ( \
 SELECT 1 FROM pg_stat_activity \
 WHERE datname=current_database() AND pid<>pg_backend_pid() \
 AND state='active' AND wait_event_type='Lock' AND query ILIKE 'SELECT%' \
 AND position('of_browser_session' in query)>0 \
)";

/// Returns true once a Lock-waiting peer is observed; otherwise polls until
/// the caller's bound cancels it.
#[cfg(feature = "embedded-pg")]
pub(super) async fn observe_lock_waiter(pool: sqlx::PgPool) -> bool {
    loop {
        if let Ok(true) =
            sqlx::query_scalar::<_, bool>(sqlx::AssertSqlSafe(OBSERVER_SQL.to_owned()))
                .fetch_one(&pool)
                .await
        {
            return true;
        }
        tokio::task::yield_now().await;
    }
}

/// On PG the second runs on its own task while the observer watches for a
/// Lock-waiting peer. Blocked flag and clock reads are recorded before
/// release; the gate is then released whether the observer succeeded, failed,
/// or timed out, and the second task is joined via `join_task`.
#[cfg(feature = "embedded-pg")]
pub(super) async fn drive_second_pg<F>(
    pool: sqlx::PgPool,
    second: F,
    cc: &CountingClock,
    release: &mut Release,
) -> (bool, usize, Joined<F::Output>)
where
    F: std::future::Future + Send + 'static,
    F::Output: Send + 'static,
{
    let second_task = tokio::spawn(second);
    let observer = tokio::spawn(observe_lock_waiter(pool));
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

// ---------------------------------------------------------------------------
// Break-glass `of_user` writer (test-fixture path, D-02 shape by construction).
// Duplicated here because task-1's `write_user_row` is private to decision.rs
// and D1–D7 are byte-identical — test-helper duplication is the established
// idiom.
// ---------------------------------------------------------------------------

/// Writes an `of_user` row through the test fixture path: all five original
/// columns plus `disabled_at`. `disabled` is the timestamp text or None for
/// NULL.
pub(super) async fn write_user_row(inspect: &Inspect, disabled: Option<&str>) {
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
// The wide-role-narrowing fixture — the literal §3.2 construction.
// ---------------------------------------------------------------------------

fn role_name(s: &str) -> RoleName {
    RoleName::try_from(s.to_owned()).expect("role name")
}
fn object_name(s: &str) -> ObjectTypeName {
    ObjectTypeName::try_from(s.to_owned()).expect("object type name")
}
fn prop_name(s: &str) -> PropertyName {
    PropertyName::try_from(s.to_owned()).expect("property name")
}
fn action_name(s: &str) -> ActionTypeName {
    ActionTypeName::try_from(s.to_owned()).expect("action type name")
}

/// The WIDE `raceWide` role: union of dispatcher+crewScheduler Flight
/// properties, no rowFilter, and the dangerous action `recordMaintenance`.
/// Constructed in Rust through the `ir` types — no file-based fixture.
fn race_wide_role_wide() -> Role {
    let mut object_types = BTreeMap::new();
    object_types.insert(
        object_name("Flight"),
        TypeGrant {
            properties: [
                "flightId",
                "flightNumber",
                "status",
                "delayMinutes",
                "departureAirportCode",
                "aircraftTailNumber",
                "scheduledDeparture",
            ]
            .iter()
            .map(|p| prop_name(p))
            .collect(),
            row_filter: None,
        },
    );
    Role {
        api_name: role_name("raceWide"),
        display_name: None,
        description: None,
        object_types,
        actions: vec![
            action_name("assignPilot"),
            action_name("delayFlight"),
            action_name("recordMaintenance"),
        ],
        sql_levels: Vec::new(),
        l2: ontoforge_schema::ir::L2Grant::default(),
        toolsets: Vec::new(),
        management: Vec::new(),
    }
}

/// The NARROW `raceWide` role: Flight reduced to `[flightId]`, actions reduced
/// to `[assignPilot]` — `recordMaintenance` removed.
fn race_wide_role_narrow() -> Role {
    let mut object_types = BTreeMap::new();
    object_types.insert(
        object_name("Flight"),
        TypeGrant {
            properties: vec![prop_name("flightId")],
            row_filter: None,
        },
    );
    Role {
        api_name: role_name("raceWide"),
        display_name: None,
        description: None,
        object_types,
        actions: vec![action_name("assignPilot")],
        sql_levels: Vec::new(),
        l2: ontoforge_schema::ir::L2Grant::default(),
        toolsets: Vec::new(),
        management: Vec::new(),
    }
}

/// Generation N: the aviation scope PLUS wide `raceWide`, NO binding. The
/// principal `iss_test|sub_test` is unbound — correctly without access.
pub(super) fn generation_n() -> ScopeSet {
    let mut scope = aviation_scope();
    scope
        .roles
        .insert(role_name("raceWide"), race_wide_role_wide());
    scope
}

/// Generation N+1: narrows `raceWide` AND adds the binding to the principal,
/// in one atomic `scope_apply` commit.
pub(super) fn generation_n1() -> ScopeSet {
    let mut scope = aviation_scope();
    scope
        .roles
        .insert(role_name("raceWide"), race_wide_role_narrow());
    scope.bindings.insert(
        role_name("raceWide"),
        RoleBinding {
            role: role_name("raceWide"),
            subjects: vec![Subject::User("iss_test|sub_test".to_owned())],
        },
    );
    scope
}

/// Compiles a scope through the identical recipe as `prepare_metadata`
/// (`compile_scope` → `row_filter_properties`), returning the properties the
/// row predicates read.
pub(super) fn compile_props(
    ontology: &Ontology,
    scope: &ScopeSet,
) -> BTreeMap<ObjectTypeName, std::collections::BTreeSet<PropertyName>> {
    let compiled = compile_scope(&ScopeInputs {
        ontology,
        profile: None,
        attrs: &BTreeMap::from([("homeAirports".to_owned(), AttrType::StringList)]),
        scope,
        sources: None,
    })
    .expect("compile scope");
    compiled.row_filter_properties()
}

/// Reloads the aviation ontology and applies `scope` (generation N) exactly
/// as `prepare_metadata` does. Returns the normalized stored scope the
/// decision must report verbatim.
pub(super) async fn prepare_generation_n(edit: &EditStore) -> ScopeSet {
    let ontology = aviation();
    reload(edit, &ontology, &ReloadOptions::default())
        .await
        .expect("reload aviation");
    let scope = generation_n();
    let props = compile_props(&ontology, &scope);
    let plan = edit.scope_plan(&scope, &props).await.expect("scope plan");
    edit.scope_apply(&scope, &props, &plan.hash, "race-harness")
        .await
        .expect("scope apply generation N");
    normalize_scope(&scope)
}

/// Plans generation N+1 and applies it as one atomic writer commit.
pub(super) async fn apply_generation_n1(edit: &EditStore) {
    let ontology = aviation();
    let scope = generation_n1();
    let props = compile_props(&ontology, &scope);
    let plan = edit
        .scope_plan(&scope, &props)
        .await
        .expect("generation N+1 plan");
    edit.scope_apply(&scope, &props, &plan.hash, "race-harness")
        .await
        .expect("scope apply generation N+1");
}

/// Inserts the sealed gen7/rev9 fixture and applies generation N; returns the
/// normalized generation-N scope.
pub(super) async fn race_fixture(edit: &EditStore, inspect: &Inspect) -> ScopeSet {
    inspect.insert_session(&sealed_fixture()).await;
    prepare_generation_n(edit).await
}

/// Reloads the aviation ontology and applies the PLAIN aviation scope (no
/// raceWide) — the metadata base CR-2 needs so the decision seam has a
/// definition and scope to read. CR-2 is about revocation, not scope content;
/// any non-empty coherent scope suffices.
pub(super) async fn prepare_aviation_metadata(edit: &EditStore) {
    let ontology = aviation();
    reload(edit, &ontology, &ReloadOptions::default())
        .await
        .expect("reload aviation");
    let scope = aviation_scope();
    let props = compile_props(&ontology, &scope);
    let plan = edit.scope_plan(&scope, &props).await.expect("scope plan");
    edit.scope_apply(&scope, &props, &plan.hash, "race-harness")
        .await
        .expect("scope apply aviation");
}

/// Inserts the sealed fixture plus plain aviation metadata (the CR-2 setup).
/// Returns the exact inserted fixture row: the envelope nonce is random per
/// seal, so the SAME object must be the comparison baseline — never a fresh
/// `sealed_fixture()` call.
pub(super) async fn decision_fixture(edit: &EditStore, inspect: &Inspect) -> FixtureRow {
    let fixture = sealed_fixture();
    let snapshot = fixture.snapshot.clone();
    inspect.insert_session(&fixture).await;
    prepare_aviation_metadata(edit).await;
    FixtureRow {
        snapshot,
        ..sealed_fixture()
    }
}

// ---------------------------------------------------------------------------
// Mixed-tuple assertion helpers (both directions, whole-scope equality).
// ---------------------------------------------------------------------------

/// The normalized full generation N and N+1, computed once per process. The
/// ontology inputs are constant, so caching the immutable normalized forms is
/// sound; the `OnceLock` never re-reads the store.
fn normalized_n() -> &'static ScopeSet {
    static CELL: OnceLock<ScopeSet> = OnceLock::new();
    CELL.get_or_init(|| normalize_scope(&generation_n()))
}
fn normalized_n1() -> &'static ScopeSet {
    static CELL: OnceLock<ScopeSet> = OnceLock::new();
    CELL.get_or_init(|| normalize_scope(&generation_n1()))
}

/// The generation discriminator is never emptiness (LOW-1 avoidance): both
/// generations are non-empty and differ in exactly the width of `raceWide`
/// plus the binding presence.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Generation {
    N,
    N1,
    Mixed,
    Neither,
}

/// Classifies a decision scope against the two whole-scope normalized
/// generations — exact equality, never property-subset matching. The mixed
/// tuple is the width/binding disagreement; `Neither` is a partial/corrupt
/// write (itself a never-existent state).
pub(super) fn classify_scope(scope: &ScopeSet) -> Generation {
    if scope == normalized_n() {
        return Generation::N;
    }
    if scope == normalized_n1() {
        return Generation::N1;
    }
    // Neither full generation. The mixed forms are exactly two: (wide-R ×
    // binding-present) or (narrow-R × binding-absent).
    let wide = race_actions_wide(scope);
    let bound = race_binding_present(scope);
    if wide == bound {
        Generation::Neither
    } else {
        Generation::Mixed
    }
}

/// Whether the stored `raceWide` carries the WIDE action set (contains
/// `recordMaintenance`); false when narrow or absent.
fn race_actions_wide(scope: &ScopeSet) -> bool {
    scope
        .roles
        .get(&role_name("raceWide"))
        .is_some_and(|r| r.actions.iter().any(|a| a.as_str() == "recordMaintenance"))
}

/// Whether the `raceWide`→`iss_test|sub_test` binding is present.
fn race_binding_present(scope: &ScopeSet) -> bool {
    scope.bindings.get(&role_name("raceWide")).is_some_and(|b| {
        b.subjects
            .iter()
            .any(|s| matches!(s, Subject::User(u) if u == "iss_test|sub_test"))
    })
}

/// Asserts the scope is a full single generation (N or N+1) by whole-scope
/// equality, never the mixed tuple in either direction, never a partial write.
/// Prints the static member label. Returns which full generation occurred.
pub(super) fn assert_single_generation(scope: &ScopeSet, context: &'static str) -> Generation {
    // Explicit both-direction mixed check first (mirrors D5's mixed_one/
    // mixed_two): wide-R×binding-present and narrow-R×binding-absent are the
    // two never-existent forms.
    let wide = race_actions_wide(scope);
    let bound = race_binding_present(scope);
    assert!(
        !(wide && bound),
        "the mixed tuple never occurs ({context}): wide raceWide WITH the binding present"
    );
    let narrow_present = scope
        .roles
        .get(&role_name("raceWide"))
        .is_some_and(|r| !r.actions.iter().any(|a| a.as_str() == "recordMaintenance"));
    assert!(
        !(narrow_present && !bound && scope != normalized_n()),
        "the mixed tuple never occurs ({context}): narrow raceWide WITHOUT the binding"
    );
    match classify_scope(scope) {
        Generation::N => {
            println!("case generation_n {context}");
            Generation::N
        }
        Generation::N1 => {
            println!("case generation_n1 {context}");
            Generation::N1
        }
        Generation::Mixed => panic!("the mixed tuple occurred ({context})"),
        Generation::Neither => panic!(
            "scope is neither full generation N nor full generation N+1 ({context}): a partial \
             or corrupt write is itself a never-existent state"
        ),
    }
}
