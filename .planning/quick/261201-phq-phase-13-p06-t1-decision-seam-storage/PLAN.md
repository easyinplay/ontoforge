# 261201-phq: Phase 13 P-06 task 1 — migration 0008 + restore refactor + decision seam + unit/parity tests

Status: executor-ready implementation plan — no edits made during planning; the
executor performs RED → GREEN in the order specified below. Existing worktree
required. Branch context `gsd/phase-13-admin-console-contract` already carries
uncommitted Phase-13 groundwork; this task stays strictly additive inside that
scope and produces no commit of its own (final commit/PR remains the milestone
owner's decision, as with every preceding quick task in this chain).

Scope is exactly the task-1 half of the adjudicated P-06 implementation
(`261201-dws` §9.5): **migration 0008 (`of_user.disabled_at`, both backends) +
the restore-internal refactor extracting the row-lock → validate → decrypt →
touch sequence into one shared `pub(crate)` helper + the new public
`session_decision` seam + its unit/parity tests (CR-1, CR-4, CR-5, CR-7 floor,
CR-8 structure).** CR-2/CR-3/CR-6 deterministic race harness is task 2 and
explicitly out of scope. No server wiring (P-05), no login-issuance
enforcement (P-03/P-05), no bearer changes, no `AUTH_AMBIGUOUS`.

## Inputs read before authoring this plan (verbatim citations)

- `.planning/quick/261201-dws-phase-13-p06-coherent-read-adjudication/PLAN.md`
  — the complete adjudication: §1 decision 9/10 verbatim parse; §2 verified
  transaction topology (T-α..T-ζ); §3 threat model (freshness is a non-problem,
  coherence is the real gap); §4 candidate comparison; §5 adjudicated shape;
  §6 cost assessment ("one quick task for the storage seam + unit/parity
  tests, one quick task for the deterministic coherence race harness, each
  with review weight comparable to a B3H slice"); §7 disabled-check
  interaction (**absent row = not disabled**, locked, lines 562–568); §8 CR-1
  through CR-8 verbatim; §9 implementation outline verbatim (modules, seams,
  migration, isolation record, slicing); §10 non-goals; §11 UNVERIFIED items
  (the `40001`-on-`FOR UPDATE` step is asserted from documented PostgreSQL
  semantics, not yet isolated in a test).
- `.planning/quick/261201-dws-phase-13-p06-coherent-read-adjudication/SUMMARY.md`
  — owner approved the adjudicated shape 2026-12-01; locked semantics:
  absent `of_user` row = NOT disabled; compile stays post-commit; no
  retroactive cancellation claims.
- `.planning/adr/0033-persistent-browser-session-identity.md` lines 71–84 —
  decision 9 and decision 10 verbatim.
- `.planning/quick/261130-hmp-phase-13-p00-target-state-matrix-lock/PLAN.md`
  lines 252–255 — D-01 (`disabled_at` additive nullable column, NULL =
  active, timestamp shape matches `revoked_at`/`created_at` idiom; per-request
  enforcement → 401 plus revocation, **the revocation/401 mapping is P-05
  scope, not this task**), D-02 (break-glass SQL is the only writer in this
  phase), D-03 (bearer conditional — not this task), D-04 (piecemeal cascade,
  strengthened by coherence).
- `.planning/phases/13-admin-console-contract/13-01-CONTRACT.md` §2.6 line
  ~304 — "`ALTER TABLE ADD COLUMN` is the project's existing repair idiom"
  for system tables; §6.3 lines 566–588 — session-store contract ("Permissions
  are never cached on the session — scope + management grants compile per
  request from current bindings").
- `.planning/adr/0024-edit-store-physical-format.md` line 41 item 10 —
  `sqlx::migrate!("./migrations/<backend>")` manages system tables only;
  `_sqlx_migrations` lands in `schema_sys` on PG; line 71 — PostgreSQL DDL
  replayability posture. Line 38 — SQLite `ADD COLUMN` requires a default for
  `NOT NULL` columns (not applicable here: `disabled_at` is nullable).
- Code read in full unless noted:
  - `crates/ontoforge-storage/src/browser_sessions/restore.rs` (complete,
    305 lines) — `restore_and_touch` (30–46), `restore_attempt` (48–120),
    `locked_inner` (125–175), `touch_row` (180–219), `ParsedRow` (234–304),
    `map_restore_error` (222–232).
  - `crates/ontoforge-storage/src/browser_sessions/mod.rs` (complete) —
    `BrowserSessionEvidenceStore` struct (219–224), `SessionStoreError`
    closed taxonomy (81–97), `classify_sqlx` (479–492: `40001 | 40P01 |
    55P03 | 5 | 517 | 261` → `Conflict`, everything else → `Unavailable`),
    `MAX_ATTEMPTS = 3` (533).
  - `crates/ontoforge-storage/src/scope_store.rs` (complete) — `load_scope_in`
    (`pub(crate)`, line 406), `read_stored` (281), `USER_TABLE` (37), module
    doc lines 1–12 ("`of_user` keeps the identity of a principal that
    authenticated and its last login, nothing else (D-04)").
  - `crates/ontoforge-storage/src/sql_exit.rs` (complete) —
    `begin_session_write` (857–869: PG `BEGIN ISOLATION LEVEL REPEATABLE
    READ`, SQLite `BEGIN IMMEDIATE`), `read_active_definition_in`
    (`pub(crate)`, 800–808), `set_session_lock_timeout` (873–888),
    `load_session_for_update` (970–989), `execute_session` (895–912),
    `commit_session` (1140–1145), `rollback` (313–318), the embedded RR
    conformance test (1186–1245: `SHOW transaction_isolation` = `repeatable
    read`, external commit invisible inside the tx, control `begin_write` =
    `read committed`), the SQLite queue conformance test (1248–1415),
    `CellKind`/`Cell`/`fetch_cells`/`fetch_all_cells` cell machinery.
  - `crates/ontoforge-storage/src/store.rs` (complete) — `sqlx::migrate!`
    invocations at lines 213 (SQLite) and 327 (PG), pool size 5 both backends
    (208, 320), `WriteTx` enum (143–166), `ActiveDefinition` pub fields
    (170–174), `begin_write` (273–275).
  - `crates/ontoforge-storage/src/request_snapshot.rs` (complete, 47 lines)
    — the bearer-path shape this seam deliberately does **not** copy (no
    advisory lock in the decision tx).
  - `crates/ontoforge-storage/migrations/sqlite/0003_scope.sql` +
    `postgres/0003_scope.sql` — `of_user` DDL: SQLite `created_at TEXT NOT
    NULL` / PG `created_at timestamptz NOT NULL`; the timestamp idiom
    `disabled_at` must match. SQLite file carries a leading `--` comment
    header; PG file documents `search_path` behavior.
  - `migrations/{sqlite,postgres}/0007_browser_sessions.sql` — file naming
    and dialect-pairing idiom.
  - `crates/ontoforge-storage/tests/browser_sessions.rs` (complete) — test
    entry shape: shared `sc_*` scenario functions, `Inspect` adapter enum
    (Sqlite/Pg), `support::sqlite_store()`, the `pg` module with
    `start_pg()`/`pg_store()`/`pg_store_full()` (schema-per-test isolation,
    `of_b3h_{ulid}_sys`/`_edit`, cached embedded binaries pinned `=18.6.1`,
    binary-presence assertion before setup — no downloads), `#[ignore =
    "needs --features embedded-pg; uses only cached local binaries"]` idiom,
    scenario-loop structure (`for scenario in 0..N` match dispatch).
  - `crates/ontoforge-storage/tests/browser_sessions/restore.rs` (complete)
    — `sealed_fixture()` gen7/rev9 literal fixture, `COOKIE_LITERAL`/
    `DIGEST_LITERAL`/`hex32`, `Seq` clock queue usage, mutating/no-op
    scenarios, `sc_pg_blocked_retry_advances_to_rev11` (real RR contention
    evidence shape), `pg_queue` module.
  - `crates/ontoforge-storage/tests/browser_sessions/revoke/actors*.rs`
    (complete) — GateClock/CountingClock/Release harness, `join_task`
    bounded cleanup, `pg_stat_activity` Lock-waiting observation. **Not
    needed in task 1 beyond CR-7 floor re-run; the race harness itself is
    task 2.**
  - `crates/ontoforge-storage/tests/browser_sessions/revoke.rs` +
    `revoke/reopen.rs` (complete) — revoke contract and fresh-store reopen
    scenarios.
  - `crates/ontoforge-storage/tests/request_snapshot.rs` (complete) — the
    metadata-lock race harness pattern (externally held advisory lock /
    `BEGIN IMMEDIATE` hold, single-poll Pending assertions, `NeverMixes`
    generation assertions). Reference only; harness reuse is task 2.
  - `crates/ontoforge-storage/tests/support/mod.rs` (complete) —
    `TestStore`/`PgTestStore` helpers, `columns()` introspection helpers
    used for the migration assertion.
  - `crates/ontoforge-storage/tests/scope_store.rs` lines 480–620 — the
    `files_naming` SCOPE-07 test asserts `of_role`/`of_role_binding`/
    `of_admin_audit` are named in `scope_store.rs` only; **`of_user` is not
    in that assertion list** (verified line 501–505) but the module doc
    claims ownership of it. This determines where the `disabled_at` read
    helper must live — see "Module placement" below.
  - `crates/ontoforge-storage/src/lib.rs` — module inventory;
    `pub mod browser_sessions` line 6.
  - `crates/ontoforge-storage/Cargo.toml` — `embedded-pg` feature definition,
    dev-dependencies (`tempfile`, `ulid` available to tests).

## Locked semantics (non-negotiable, from the adjudication and the matrix)

1. **Absent `of_user` row = NOT disabled.** `record_login` has zero production
   callers today (D-03 verification); treating absence as disabled would
   self-deny every session of every principal. The flag only ever denies.
   One line of semantics; must be stated in the module doc and tested.
2. **`restore_and_touch`'s public contract is byte-identical before and
   after** — same signature, same error mapping, same observable behavior
   under every existing test. The refactor is extraction, not modification.
3. **The clock-ordering protocol exists exactly once** after the refactor:
   `now1` fresh after the row lock and after every definitive denial,
   immediately before the typed restore; `now2` before mutation with
   regression denial; `now3` post-commit with regression/boundary denial.
   No copy may exist in two places.
4. **Error taxonomy is closed**: `SessionStoreError` gains **no** new
   variants. Metadata read failures (`of_user`, definition, scope) map to
   `Unavailable` — never a distinct oracle, matching the facade discipline
   of `map_restore_error`. Store-corruption (`StoreError::Corrupt`) also
   collapses to `Unavailable`: the decision facade must not distinguish
   "definition missing/corrupt" from "database down".
5. **No advisory lock** in the decision transaction (adjudication §4.1/
   §5/§9.3). The RR snapshot provides coherence; taking the lock buys
   nothing and creates inversion risk against `scope_apply`/`reload`.
6. **Compile stays post-commit** and is the caller's concern — the seam
   returns `ScopeSet`, never a compiled scope.
7. **`disabled_at` NULL = active.** No backfill. Writers are break-glass SQL
   and test fixtures only (D-01 point 5).
8. **Decision-10 tolerance stands**: no claim about retroactive cancellation
   of in-flight decisions. Nothing in this task tests or asserts mid-window
   behavior — that is CR-2/CR-3/CR-6, task 2.

## 1. Migration 0008 — exact specification

### Files

- `crates/ontoforge-storage/migrations/sqlite/0008_user_disabled.sql` — new
- `crates/ontoforge-storage/migrations/postgres/0008_user_disabled.sql` — new

### Exact content — SQLite

```sql
-- Local principal disabled state of the SQLite edit store (D-01; plan 13-P06-t1).
--
-- NULL is active. Writers are the operator break-glass path and test fixtures
-- only; no API, CLI or UI writes this column in this phase. Timestamps are
-- `YYYY-MM-DDTHH:MM:SS.fffZ` (UTC), matching `created_at`/`last_login_at`.

ALTER TABLE of_user ADD COLUMN disabled_at TEXT;
```

### Exact content — PostgreSQL

```sql
-- Local principal disabled state of the PostgreSQL edit store (D-01; plan
-- 13-P06-t1). Runs with `search_path` set to the system schema, like 0003.
--
-- NULL is active. Writers are the operator break-glass path and test fixtures
-- only; no API, CLI or UI writes this column in this phase.

ALTER TABLE of_user ADD COLUMN disabled_at timestamptz;
```

### Idiom justification, verified against the tree

- **`ALTER TABLE ADD COLUMN` is the project's documented repair idiom** for
  system tables (contract §2.6 line ~304, cited verbatim above). 0006 is a
  constraint rebuild, not a counterexample — it widened a `CHECK`, which
  `ADD COLUMN` cannot express; adding a nullable column can.
- **Nullable, no default, no backfill**: NULL = active (D-01). SQLite
  `ADD COLUMN` restrictions (no non-constant default, no `NOT NULL` without
  default) are irrelevant because the column is nullable with no default.
  PG `timestamptz` matches the `created_at`/`last_login_at` type exactly
  (0003 postgres line 12–13); SQLite `TEXT` matches (0003 sqlite line 12–13).
- **No `IF NOT EXISTS`**: sqlx migrations run exactly once per database —
  the `_sqlx_migrations` bookkeeping table (in `schema_sys` on PG per
  ADR-0024 line 71) records applied migrations by version number and refuses
  dirty re-runs. The whole migration set 0001–0007 uses bare `CREATE TABLE`
  without `IF NOT EXISTS` for the same reason. Replay protection is the
  migrator's job, not the DDL's. Verified: no existing migration file uses
  `IF NOT EXISTS` on its primary object.
- **Pickup mechanism**: `sqlx::migrate!("./migrations/sqlite")` at
  `store.rs:213` and `sqlx::migrate!("./migrations/postgres")` at
  `store.rs:327` compile the directory listing into the binary at build
  time. Dropping the two files in is the **entirety** of the wiring — they
  run at every `EditStore::open` on stores whose `_sqlx_migrations` predates
  version 8, and fresh test stores run 0001–0008 in order. **No Rust code
  references migration file names anywhere.**
- **Version numbering**: files sort lexicographically; `0008_*` follows
  `0007_browser_sessions.sql` on both backends. Both files must exist —
  sqlx validates the directory as a unit per backend, and a version present
  in one backend's directory but not the other's is exactly the parity
  drift this project exists to prevent.

### Verification of the migration itself

The migration needs no dedicated test of its own — it is exercised by every
existing test that opens a store (the entire suite runs `EditStore::open`,
which runs migrations). The column-shape assertions live in the decision-seam
tests: `TestStore::columns("of_user")` (support/mod.rs:36) must report
`disabled_at` present, and the scope_store regression test at
`tests/scope_store.rs:549` — which asserts the exact column list
`["principal_id","issuer","subject","created_at","last_login_at"]` — **must
be updated** to include `"disabled_at"` as the sixth column. That test edit
is part of this task (see file inventory); its assertion comment "no groups,
claims or permissions are stored (D-04)" remains true — a disabled flag is
neither a group, a claim, nor a permission; it is the D-01 enforcement input
the module doc already anticipates ("`of_user` keeps the identity of a
principal ... and its last login" — the doc line 11–12 should gain a clause
naming the disabled flag, see file inventory).

## 2. The restore refactor — exact extraction structure

### Before (current shape, restore.rs verbatim structure)

```
restore_and_touch(cookie)                      pub
├── digest_from_cookie
└── loop attempts: restore_attempt(digest)     priv
    ├── begin_session_write                    sql_exit
    ├── locked_inner(tx, digest)               priv — row lock → byte-shape
    │   ├── set_session_lock_timeout               validation → context →
    │   ├── load_session_for_update                now1 → typed restore →
    │   ├── revoked? parse? ctx? state?            derived-deadline check
    │   ├── now1 = clock                           returns (parsed, evidence, now1)
    │   ├── restore_identity_snapshot
    │   └── derived == cached?
    ├── now2 = clock (regression deny)           — mutation-phase clock
    ├── check_session_time(old, now2)
    ├── compute new_activity/new_idle
    ├── touch_row(tx, ...) if advanced           priv — guarded UPDATE
    ├── commit_session                           — uncertainty → Unavailable
    └── now3 = clock (regression + boundary deny) — post-commit validation
    └── Ok(evidence)
```

### After (refactored shape — the whole of it)

Two extraction cuts, chosen so the clock protocol exists exactly once and the
metadata reads slot between validation and mutation **without altering any
clock ordering**:

```
restore_and_touch(cookie)                      pub — UNCHANGED signature/behavior
└── loop attempts: restore_attempt(digest)     priv
    └── decision_inner(tx-setup, digest, NO metadata reads)
        → shared helper, below

session_decision(cookie)                       pub — NEW (§3)
└── loop attempts: decision_attempt(digest)    priv
    └── decision_inner(tx-setup, digest, WITH metadata reads)
        → same shared helper

// --- the shared core, restore.rs internal, pub(crate) within the crate ---

pub(crate) struct LockedSession {
    parsed: ParsedRow,            // crate-visible for decision.rs
    evidence: SessionIdentityEvidence,
    now1: i64,
}

// tx-scoped helper — extracted from locked_inner, byte-identical logic:
pub(crate) async fn locked_inner(   // stays in restore.rs, becomes pub(crate)
    &self,
    tx: &mut WriteTx<'_>,
    digest: &[u8; 32],
) -> Result<(ParsedRow, SessionIdentityEvidence, i64), SessionStoreError>
   —OR— returns the LockedSession struct; executor picks ONE shape and
   holds it; the tuple-vs-struct choice is the only free variable here.

// mutation-phase helper — extracted from restore_attempt lines 62–96:
pub(crate) async fn validate_and_touch(   // NEW pub(crate) in restore.rs
    &self,
    tx: &mut WriteTx<'_>,
    digest: &[u8; 32],
    parsed: &ParsedRow,
    evidence: &SessionIdentityEvidence,
    now1: i64,
) -> Result<(), SessionStoreError>
// body = exactly the current lines 62–96:
//   now2 fresh clock; regression deny; old-timeline check; renewal
//   arithmetic; conditional touch_row. Every early return unchanged —
//   rollback remains the CALLER's responsibility exactly as today.
```

### Behavioral-equivalence argument (per function, for the reviewer)

- **`locked_inner`**: pure visibility change (`async fn` →
  `pub(crate) async fn`) plus optional tuple-to-struct repackaging. The body
  — lock timeout, bounded load, absent-row/revoked/parse denials, context
  construction, `now1` fresh-clock read placed after every definitive denial
  and immediately before the typed restore, typed restore, derived-deadline
  equality check — is **moved verbatim, not rewritten**. The reviewer verifies
  by diffing the function body against git HEAD: every statement in the same
  order, no expression re-authored.
- **`validate_and_touch`**: extracts the straight-line sequence now2-clock →
  regression check → old-timeline validation → renewal arithmetic →
  conditional touch. In the current code this sequence sits in
  `restore_attempt` between the `locked_inner` call and `commit_session`.
  The extraction is a cut-and-paste with exactly one mechanical adaptation:
  the early returns currently say `sql_exit::rollback(tx).await; return
  Err(e)` — inside the helper they become `return Err(e)` with rollback
  still owned by the caller, **which is already the contract `locked_inner`
  documents today** ("Every failure leaves the rollback to the caller so the
  error path is written exactly once", restore.rs:122–124). The caller-side
  adaptation is: each call site wraps the helper call in the same
  `match … { Err(e) => { rollback; return Err(e) }, Ok(v) => v }` shape
  `restore_attempt` already uses for `locked_inner` at lines 55–61.
  **No behavior change is possible from this transformation**: the rollback
  executes at the same logical point (before the error propagates past the
  attempt function), the transaction object dies in the same scope, and no
  new await point is introduced between the clock reads and the touch.
- **`restore_attempt`** after refactor: begin_tx → `locked_inner` →
  `validate_and_touch` → commit → now3 post-commit validation, with the same
  rollback-on-error arms. Statement-for-statement equivalent to HEAD.
- **`touch_row`**: untouched. Signature, guards, error mapping unchanged.
- **Clock protocol invariant**: `now1` is read inside `locked_inner` (after
  row lock + definitive denials, before typed restore); `now2` is read at
  the top of `validate_and_touch` (before any mutation arithmetic); `now3`
  is read post-commit in the attempt functions. Each read site exists once
  in the crate. The decision seam calls the same two helpers in the same
  order, inserting its metadata reads **between them** (see §3) — a position
  that is after `now1` and before `now2`, hence cannot reorder, duplicate,
  or skip any clock read.

### Why the metadata reads may sit between `now1` and `now2` without semantic drift

The clock protocol's correctness rests on two orderings: (a) `now1` must be
fresh w.r.t. the row lock so the typed restore validates against post-lock
time; (b) `now2` must postdate `now1` and be fresh w.r.t. the mutation so
the guarded write's `last_activity_at <= now2 < idle/identity/absolute`
WHERE-clauses evaluate against the same instant the renewal arithmetic used.
Inserting pure reads between them changes neither: `now1` still postdates
the lock acquisition; `now2` is still read after all reads complete and
before mutation. The additional latency (~µs for control-plane scans) is
inside the envelope the protocol already tolerates (pool/lock waits are
unbounded by comparison). **No clock value is compared against any metadata
content** — the reads feed the decision output, not the timeline arithmetic.

## 3. The decision seam — exact specification

### Module placement — resolution of the `of_user` ownership constraint

Verified constraint: `tests/scope_store.rs:501–505` asserts `of_role`,
`of_role_binding`, `of_admin_audit` are named in `scope_store.rs` only.
`of_user` is **not** in that assertion, but `scope_store.rs` line 11–12
documents ownership of `of_user` and `USER_TABLE` is a private const there.
The adjudication §9.1 says the `of_user` read helper lives in
"`scope_store.rs` or decision module". **Adjudicated here, locked for the
executor: the helper lives in `scope_store.rs` as a `pub(crate)` tx-generic
function, next to `login_in`** — because (a) the table's column shapes,
timestamp encoding (`YYYY-MM-DDTHH:MM:SS.fffZ` text vs `timestamptz`), and
naming are owned there, and a second module writing SQL against `of_user`
would recreate exactly the drift the SCOPE-07 discipline exists to prevent
(even though the letter of the current test doesn't cover `of_user`, its
spirit and the module doc do); (b) `login_in` already writes the table and
any future column addition must update one file's mental model, not two.
The decision module consumes the helper; it never writes SQL naming
`of_user` itself. **Executor must also extend the `files_naming` assertion
list to include `of_user`** (one-line test edit, see inventory) — closing
the gap this placement decision exposes, since the helper introduction is
exactly the moment the table gains a second reader whose location matters.

### New module: `crates/ontoforge-storage/src/browser_sessions/decision.rs`

Wired into `browser_sessions/mod.rs` as `mod decision;` (private module;
the public surface is the method on `BrowserSessionEvidenceStore`, matching
how `restore`/`revoke`/`purge` are private modules with pub methods).

### Exact public surface (the whole of it)

```rust
/// The authoritative inputs of one authorization decision, read as one
/// committed instant: identity evidence, the principal's disabled state,
/// the active definition and the stored scope. No credential material beyond
/// what `restore_and_touch` returns.
pub struct SessionDecision {
    evidence: SessionIdentityEvidence,       // private fields, accessors
    principal_disabled: bool,
    active: Arc<ActiveDefinition>,
    scope: ScopeSet,
}

impl SessionDecision {
    pub fn evidence(&self) -> &SessionIdentityEvidence;
    pub fn principal_disabled(&self) -> bool;
    pub fn active(&self) -> &Arc<ActiveDefinition>;
    pub fn scope(&self) -> &ScopeSet;
    // Debug: redacted idiom — "SessionDecision([redacted])" — the evidence
    // carries identity material. No Clone decision: add only if a consumer
    // needs it (karpathy minimal surface; P-05 wiring is not yet written).
}

impl BrowserSessionEvidenceStore<'_> {
    /// Restores the session `cookie` names and reads the decision's
    /// authoritative inputs in one transaction: the session row (locked),
    /// the principal's `of_user` disabled state, the active definition and
    /// the stored scope — one committed instant on both backends (PG
    /// REPEATABLE READ / SQLite BEGIN IMMEDIATE). Applies the guarded
    /// activity/idle touch exactly as `restore_and_touch` does.
    ///
    /// Absent `of_user` row means NOT disabled; the flag only ever denies.
    /// `None`-active-definition (no reload ever run) is `Unavailable` —
    /// a decision against no definition is no decision.
    ///
    /// # Errors
    /// [`SessionStoreError`] per the closed variants; an error does not imply
    /// no mutation happened.
    pub async fn session_decision(
        &self,
        cookie: &str,
    ) -> Result<SessionDecision, SessionStoreError>;
}
```

### Exact operation ordering inside one attempt (justification follows)

```
1. begin_session_write(db)                      PG RR / SQLite IMMEDIATE
2. locked_inner(tx, digest)                     — the shared helper:
   2a.   set_session_lock_timeout
   2b.   load_session_for_update (FOR UPDATE row lock on PG)
   2c.   revocation/parse/context denials
   2d.   now1 fresh clock
   2e.   typed restore + derived-deadline check
3. read principal_disabled:                     — in-tx, via new
   SELECT disabled_at FROM of_user                scope_store::read_disabled_in
   WHERE principal_id = parsed.pid                (tx, principal_id) helper
4. read_active_definition_in(tx)                — existing pub(crate) seam
   → None ⇒ rollback + Unavailable
5. load_scope_in(tx)                            — existing pub(crate) seam
6. validate_and_touch(tx, digest, ...)          — the shared helper:
   now2 → regression deny → old-timeline check → renewal → conditional touch
7. commit_session                               — uncertainty → Unavailable
8. now3 post-commit fresh clock + regression/boundary denial
   (SAME protocol as restore_attempt lines 106–118 — extracted into a small
   shared post-commit validation helper or duplicated NOWHERE: see below)
9. Ok(SessionDecision { evidence, disabled, active, scope })
```

**Step-8 extraction note**: the post-commit validation block (now3 clock,
regression check, resulting-timeline `check_session_time`) is currently
inline in `restore_attempt` lines 106–118 and operates on values
(`new_activity`, `new_idle`, `old` timeline) that `validate_and_touch` knows
but does not return. To avoid duplication without weakening either contract:
`validate_and_touch` returns `Result<TouchOutcome, SessionStoreError>` where
`TouchOutcome { new_activity: i64, new_idle: i64, old_timeline:
SessionTimeline }` carries exactly the three values the post-commit step
needs (it already computes all of them). A second `pub(crate)` free
function `post_commit_validation(clock, outcome) -> Result<(),
SessionStoreError>` in restore.rs holds the now3 logic verbatim. Both
`restore_attempt` and `decision_attempt` end with: commit →
`post_commit_validation` → build their respective outputs. Post-commit
validation is thus also written exactly once.

**Ordering justification (why steps 3–5 in this sequence, and why their
relative order is irrelevant):** under PG RR all reads in steps 2–5 evaluate
against one snapshot fixed at the first statement (2a/2b), so their relative
order cannot affect content — any permutation yields the same tuple. Two
non-ordering considerations fix the sequence as written: (a) `of_user` first
because it is keyed by `parsed.pid`, a value only `locked_inner` produces —
it is the shortest dependency chain and the cheapest scan (single-row
primary-key lookup); (b) definition before scope because `load_scope_in`'s
role deserialization is the most expensive of the three and ordering cheapest-
first minimizes worst-case work inside the row-lock window when a failure
occurs (e.g., absent definition short-circuits before scope parsing). On
SQLite the entire transaction holds the write reservation — no writer can
commit regardless. **The row lock on the session row is taken before any
metadata read**: this matters for the D9-R4 protocol (revocation invalidation
must win races exactly as it does today) and is why the helpers compose in
this order rather than metadata-first.

**Error mapping (closed taxonomy, no new oracle):**

| Failure site | Mapping |
|---|---|
| cookie malformed / row absent / revoked / parse / context / typed-restore / deadline | `InvalidSession` — inherited verbatim from `locked_inner` |
| `of_user` read SQL error | `classify_sqlx` → `Conflict` (retryable) or `Unavailable` |
| definition read: SQL error | as above; **`StoreError` flavor**: the read seams return `StoreError`, not `sqlx::Error` — see the adaptation note below |
| definition absent (`None`) | `Unavailable` — never `InvalidSession` (a missing definition is deployment state, not session state; conflating them would let a reload gap masquerade as session denial — different operator response) |
| scope read/parse failure (`StoreError::Corrupt` inside `load_scope_in`) | `Unavailable` — corruption of authoritative state is infrastructure, never a session oracle |
| clock failure at any step | `Unavailable` — unchanged from restore |
| renewal overflow | `InvalidConfiguration` — unchanged |
| touch guard loss / revision exhaustion | `Conflict` → outer retry loop — unchanged |
| commit error | `Unavailable` — unchanged |

**Adaptation note — the `StoreError`/`sqlx::Error` impedance mismatch:**
`read_active_definition_in` and `load_scope_in` return `Result<_, StoreError>`
(they are shared with `begin_write`-based callers). The session transaction
machinery uses raw `sqlx::Error` + `classify_sqlx` so SQLSTATE `40001` survives
to the retry loop. The adapter in decision.rs is mechanical and total:

```rust
fn map_store_error(e: StoreError) -> SessionStoreError {
    match e {
        StoreError::Sqlx(_) => SessionStoreError::Unavailable, // or as classified below
        _ => SessionStoreError::Unavailable,
    }
}
```

**BUT** — verified constraint: `StoreError` does not preserve SQLSTATE access
in a shape `classify_sqlx` can consume (it wraps via `StoreError::from_sqlx`;
check `error.rs` — executor must verify the variant shape at implementation
time). **Adjudicated resolution**: RR serialization failure (`40001`) is
impossible on the metadata reads themselves because they take no row locks
and write nothing — the RR `40001` hazard attaches exclusively to the
session row's `FOR UPDATE` + guarded `UPDATE`, both of which travel the raw
`sqlx::Error` path through `execute_session`/`load_session_for_update` inside
the existing helpers. Metadata-read failures therefore need no `Conflict`
differentiation: any `StoreError` from steps 4–5 maps uniformly to
`Unavailable`. This is written into the module doc so the reviewer evaluates
it as a decision, not an omission. Executor verification step: confirm by
reading `crates/ontoforge-storage/src/error.rs` that `StoreError` carries no
SQLSTATE surface; if it unexpectedly does, keep the uniform mapping anyway —
the argument above does not depend on the variant shape.

### Retry loop

`session_decision` uses the identical `MAX_ATTEMPTS`/`Conflict`/`yield_now`
loop shape as `restore_and_touch` (restore.rs:37–45). The loop shape itself
is small enough that duplicating its five lines across two public methods is
acceptable — **or** extract it as a private generic helper; executor's choice,
reviewer must not see a THIRD copy appear later. Recommendation: extract
`async fn run_attempts<F, T>(fut_factory) ` only if it stays readable;
the project's existing tolerance for the two-line retry idiom in create and
restore suggests simple duplication of the loop is the established idiom.
Default: duplicate the loop (5 lines), document why.

## 4. `scope_store.rs` addition — exact shape

```rust
/// The principal's disabled state read in the transaction `tx`: the
/// `disabled_at` column of `of_user`, present-and-nonnull meaning disabled.
/// An absent row is NOT disabled — the flag only ever denies (D-01/D-03:
/// `record_login` has no production caller yet, so rows may not exist).
pub(crate) async fn read_disabled_in(
    tx: &mut WriteTx<'_>,
    principal_id: &str,
) -> Result<bool, StoreError> {
    let backend = tx.backend();
    let select = Query::select()
        .expr(sql_exit::timestamp_text(backend, "disabled_at"))
        .from(Alias::new(USER_TABLE))
        .and_where(Expr::col(Alias::new("principal_id")).eq(principal_id))
        .to_owned();
    let built = sql_exit::build(&select, tx);
    let row = sql_exit::fetch_cells(tx, built, &[CellKind::Text]).await?;
    Ok(match row.as_deref() {
        Some([Cell::Text(_)]) => true,          // nonnull timestamp = disabled
        Some([Cell::Null]) | None => false,      // null or absent row = active
        _ => false — UNREACHABLE arm analysis required, see below
    })
}
```

Executor precision notes:

- `timestamp_text(backend, "disabled_at")` renders PG `timestamptz` as
  `YYYY-MM-DDTHH:MM:SS.fffZ` UTC text and passes SQLite TEXT through — the
  same read-back idiom the edit log uses. The test never compares text
  content; only null-ness matters. Reading as text (rather than as a
  backend-native type) keeps one code path for both dialects — the same
  reason `read_stored` uses `column_text` everywhere.
- The cell-shape match: `fetch_cells` yields `Option<Vec<Cell>>` —
  `None` for absent row, `Some(vec![Cell::Null])` for present row with NULL
  `disabled_at`, `Some(vec![Cell::Text(_)])` for disabled. Any other shape
  is impossible given the query projects exactly one column; the executor
  should write the match exhaustively with the impossible arm returning
  `StoreError::Corrupt` (defensive, matches project idiom at
  scope_store.rs:294: "a role row has the wrong shape") — and it still maps
  to `Unavailable` at the decision facade, so the closed taxonomy holds.
- **No `FOR UPDATE`, no lock clause**: a plain snapshot read. Under RR it
  cannot conflict; taking a lock on the user row would create a cross-table
  lock-ordering surface with zero coherence benefit (adjudication §4.1
  deadlock analysis).

## 5. Tests — TDD ordering and exact specification

This task has a genuine RED state: the decision seam does not exist, so
tests calling it fail to compile; migration-0008-dependent assertions fail
at runtime against a 7-migration database. Order is mandatory:

### Step RED-1 — migration + test skeleton, compile failure as RED evidence

Write the two migration files and the full test file (below), wire
`mod decision;` into `browser_sessions/mod.rs` **without** the implementation
(or with a bare `pub struct` stub insufficient for the tests). Capture
`cargo test -p ontoforge-storage --test browser_sessions decision --offline 2>&1`
compile-failure output as RED evidence. Do not write the implementation first.

**Exception to strict RED**: the CR-7 regression floor (existing suite) is
GREEN throughout by definition — it never goes red. The refactor itself is
behavior-preserving, so the honest TDD shape is: new-surface tests RED →
GREEN, regression suite continuously green, and any regression-suite failure
during the refactor is an automatic stop-and-revert signal. This matches how
the B3H chain handled extraction refactors.

### Test file: `crates/ontoforge-storage/tests/browser_sessions/decision.rs`

Wired into `tests/browser_sessions.rs` as `#[path = "browser_sessions/decision.rs"] mod decision;`
beside the existing purge/restore/revoke modules. Shared-scenario +
dual-backend idiom exactly as restore/revoke: `sc_*` functions taking
`(&EditStore, &Inspect)`, SQLite wrappers with fresh stores, PG entries in
the `pg` module behind `embedded-pg` with fresh schema pairs.

Fixture requirements beyond the restore fixtures: the decision reads
definition + scope, so tests need a **reload + scope_apply** setup. Verified
available test machinery: `ontoforge_storage::reload::reload` +
`ontoforge_storage::scope_store::normalize_scope` are public;
`tests/request_snapshot.rs` lines 134–153 demonstrate the exact recipe
(reload aviation ontology → compile scope → scope_plan → scope_apply) —
reuse that recipe, copying the aviation fixture pattern verbatim. The
`of_user` row is written by direct SQL through `inspect.exec`/`exec_val`
(test fixture = the D-02 break-glass path by construction).

Test battery (names are locks — the reviewer greps them):

**CR-1 (fresh revocation) — both backends:**
- **D1 `decision_denies_after_fresh_revocation`**: insert sealed fixture;
  baseline `session_decision` at 1000 succeeds (proves the fixture +
  definition + scope setup); `revoke_cookie` at 1001; `session_decision` at
  1001 or later → `InvalidSession`. Row assertions: revision advanced by
  revocation, no other mutation. Mirrors the revoke.rs denial assertion but
  through the NEW seam — this is the point: the seam inherits revocation
  semantics rather than reimplementing them.
- **D2 `decision_success_shape_is_complete`**: the positive control —
  successful decision returns evidence whose principal/times/fingerprint
  match the sealed fixture verbatim (same assertions as
  `sc_restore_literal_noop` lines 66–73), `principal_disabled()` is false
  (no `of_user` row — the absent-row half of CR-4 folded into the positive
  control), `active().def_version` is 1, `scope()` equals the normalized
  applied scope. Also asserts the touch committed: `last_activity_at`/
  `idle_expires_at`/revision advance exactly as restore would at the same
  clock — proving the guarded touch runs inside the decision.

**CR-4 (fresh disable + absent-row semantics) — both backends:**
- **D3 `decision_reports_disabled_after_breakglass_write`**: baseline
  success; then direct SQL `INSERT INTO of_user ... disabled_at = <now>`
  (fixture principal `iss_test|sub_test`, all five original columns plus
  the new one — statement shape fixed in the test, values bound);
  `session_decision` → **succeeds** with `principal_disabled() == true`.
  CRITICAL SEMANTIC: the seam reports the flag; the 401/revocation
  enforcement is P-05's mapping (M-16/D-01), not the store seam's behavior.
  The seam must NOT deny — denial would hardcode enforcement into storage
  and make the piecemeal-cascade design point untestable. This is the
  honest reading of adjudication §7 step 1 ("the disable flag and the
  session/scope state are one instant") — the adjudication locks coherent
  READING; D-01's enforcement is downstream. Flagged prominently for the
  reviewer because it is the easiest place to over-implement.
- **D4 `decision_absent_user_row_is_not_disabled`**: no `of_user` row at
  all → success, `principal_disabled() == false` (already in D2 as the
  positive control — this test makes it explicit with a NULL-disabled
  variant): insert `of_user` row with `disabled_at NULL` → success,
  `principal_disabled() == false`. Both halves of the locked semantics in
  one place.

**CR-5 (single-transaction structure) — backend-specific shapes:**
- **D5 `decision_pg_rr_conformance`** (PG-only, extends the
  `sql_exit.rs:1186` pattern): open the decision transaction's inputs under
  instrumentation — implementation note: this test cannot observe the
  transaction internally through the public seam, so it uses the same
  conformance technique as the existing embedded test: a probe transaction
  of the same constructor shape is NOT acceptable (that tests the
  constructor, not the seam). Instead: hold the session row `FOR UPDATE`
  in a side transaction; commit a `disabled_at` write and a scope_apply
  generation change from other connections; release the row lock; the
  decision must either (a) complete with ALL inputs from one generation —
  pre-write or post-write, never mixed — or (b) retry. **The simpler,
  stronger structural evidence the adjudication's CR-5 text actually
  requires**: "one backend PID, `SHOW transaction_isolation` = repeatable
  read for the decision tx". Achievable shape: GateClock frozen mid-decision
  (first clock read blocks — the T6a GateClock is already available in the
  test tree), then `pg_stat_activity` probe asserting the blocked backend
  runs `BEGIN ISOLATION LEVEL REPEATABLE READ`… — executor caution:
  `pg_stat_activity` does not expose transaction isolation directly; it
  exposes the current query and state. The implementable evidence is:
  (i) the decision is blocked in a Lock wait on the session row (proves
  it is inside a transaction holding/waiting on the row lock — reuse
  `WAITING_SELECT_SQL` shape at restore.rs:1330), (ii) while blocked, an
  external commit of a scope generation change + disable write lands,
  (iii) after release the decision completes and its output tuple is
  generation-coherent: EITHER fully pre-change (not disabled, old scope)
  or fully post-change — with the RR semantics making pre-change the
  expected outcome since the snapshot was fixed before the external commit.
  Assertion: `principal_disabled()` and `scope()` agree on one generation —
  the mixed tuple (disabled=false × new scope, or disabled=true × old
  scope) never occurs. That IS the CR-5 external-commit-invisibility
  property applied to the decision's full input set, and it is the exact
  extension of the `sql_exit.rs` conformance pattern the adjudication
  asks for. SQLite counterpart below.
- **D6 `decision_sqlite_writer_exclusion`**: hold a side-pool
  `BEGIN IMMEDIATE` write reservation against the SQLite file; the decision
  future is definitively Pending (single-poll, zero clock reads — the
  queue-conformance shape of `sql_exit.rs:1355`); release; decision
  completes. Proves the decision transaction participates in writer
  exclusion — i.e., it really is a `BEGIN IMMEDIATE` transaction, not a
  read-only pool checkout that would have proceeded under the reservation
  (a deferred-transaction reader WOULD proceed in WAL mode — so Pending
  is genuine evidence of the immediate-write shape).

**CR-7 (regression floor) — no new tests, mandatory re-run:**
- The complete existing `browser_sessions` suite: restore (all scenarios),
  revoke (all actors/guarded/reopen/robustness), purge, plus
  `sql_exit` internal conformance tests, `scope_store`, `request_snapshot`.
  Executor runs the full storage crate suite (see gates) — any failure is a
  stop signal, not a negotiation. Particular attention: the restore suite's
  `Seq`-clock tests are exquisitely sensitive to clock-read count and
  ordering — they are the executable form of the clock protocol, and they
  must pass unmodified. **If any existing test needs modification beyond
  the two enumerated in the inventory (scope_store columns assertion +
  files_naming list), the refactor is wrong — stop.**

**CR-8 (parity structure) — both backends:**
- **D7 `decision_parity_scenarios_pg`** — the PG scenario loop mirroring
  D1–D4 in fresh schema pairs, exactly the `restore_scenarios_pg` idiom
  (single embedded server, `pg_store()` per scenario, `#[ignore]` +
  feature-gated). D5/D6 are inherently backend-specific and exempt from
  parity; D1–D4 must produce identical public outcomes on both backends.

**Fixture-canary hygiene:** the decision output carries identity evidence;
the tests reuse the existing canary principal/groups/attrs
(`grp_ALPHA_canary_9f1` etc.). `SessionDecision`'s `Debug` must be the
redacted idiom — assert `format!("{decision:?}") ==
"SessionDecision([redacted])"` in D2. No test prints evidence contents.

### Step GREEN-1 — refactor first, seam second

Strict internal order:

1. **GREEN-1a — pure refactor**: extract `locked_inner` (visibility),
   `validate_and_touch`, `post_commit_validation` exactly per §2. NO new
   functionality. Run the full existing suite — must be green with zero
   test modifications. This is the behavioral-equivalence checkpoint: if
   green here, the refactor is proven; anything red later belongs to the
   seam.
2. **GREEN-1b — migration + columns test update**: both migration files,
   the scope_store columns assertion update, the files_naming `of_user`
   addition, the scope_store module doc clause. Full suite green.
3. **GREEN-1c — seam implementation**: `read_disabled_in`, decision.rs,
   mod wiring. Test battery to green on SQLite.
4. **GREEN-1d — PG parity**: embedded-pg feature run (see gates).

## Files changing — exact inventory

| File | Edit kind |
|---|---|
| `crates/ontoforge-storage/migrations/sqlite/0008_user_disabled.sql` | **new** — exact content in §1 |
| `crates/ontoforge-storage/migrations/postgres/0008_user_disabled.sql` | **new** — exact content in §1 |
| `crates/ontoforge-storage/src/browser_sessions/restore.rs` | refactor — extraction per §2; zero logic change; `locked_inner`/`touch_row` visibility `pub(crate)` as needed |
| `crates/ontoforge-storage/src/browser_sessions/decision.rs` | **new** — seam implementation per §3 (target ≤ 250 lines; a binding composition, not a subsystem) |
| `crates/ontoforge-storage/src/browser_sessions/mod.rs` | one line — `mod decision;` in the module list |
| `crates/ontoforge-storage/src/scope_store.rs` | additive — `read_disabled_in` per §4; module doc line 11–12 gains the disabled-flag clause |
| `crates/ontoforge-storage/tests/browser_sessions/decision.rs` | **new** — D1–D7 battery |
| `crates/ontoforge-storage/tests/browser_sessions.rs` | one line — `#[path] mod decision;` wiring |
| `crates/ontoforge-storage/tests/scope_store.rs` | two edits — columns assertion gains `"disabled_at"` (line ~549); `files_naming` assertion list gains `of_user` (line ~501) |

**Explicitly byte-identical after this task**: `revoke.rs`, `purge.rs`,
`request_snapshot.rs`, `sql_exit.rs`, `store.rs`, `reload.rs`, everything in
`ontoforge-server`, `ontoforge-auth`, `ontoforge-engine`, `ontoforge` (CLI
crate). `git diff` on those paths must be empty at task end. No
`Cargo.toml`/`Cargo.lock` change — verified no new dependency exists (the
seam composes existing crate-internal items; `Arc` is std).

**Collision check** (files_modified overlap with concurrent work): P-03 is
blocked on the B3i02 listener window and touches only `ontoforge-server`/
`ontoforge`; P-12b purge scheduling touches the server crate. The migration
files are new paths; `restore.rs`/`scope_store.rs`/`browser_sessions` test
files have no other in-flight editor per the progress digest. If a parallel
quick task materializes touching the same files, stop and surface rather
than merging silently.

## Verification gates (in order, all offline unless noted)

1. RED evidence captured: compile failure of the decision test battery
   (`cargo test -p ontoforge-storage --test browser_sessions decision --offline`
   output in the summary), and — separately — the scope_store columns test
   failure against the pre-0008 schema is NOT expected (the migration lands
   before any test runs; the RED state is purely the missing seam). Document
   which RED shape occurred honestly.
2. GREEN-1a evidence: `cargo test -p ontoforge-storage --offline` green after
   the pure refactor with **zero test edits** (diff proof: no test file in
   the GREEN-1a diff).
3. `cargo test -p ontoforge-storage --offline` — full crate green including
   the D1–D6 SQLite coverage (default features; SQLite tests run in the
   default suite).
4. `cargo test -p ontoforge-storage --features embedded-pg --offline` —
   the `#[ignore]`-gated PG tests need explicit selection: run
   `cargo test -p ontoforge-storage --features embedded-pg --offline -- --ignored`
   **or** the established project idiom for PG evidence — executor must
   check how the B3H chain produced PG evidence (the restore/revoke PG tests
   are `#[ignore]`d; the accepted summaries of that chain record the exact
   invocation) and replicate it verbatim. The binary-presence assertion
   means no download occurs; the embedded server is cached locally.
   Expected green: D7 parity loop, D5 RR coherence evidence, plus the full
   existing PG surface (restore_scenarios_pg, revoke races, reopen).
5. `cargo fmt --check -p ontoforge-storage` — clean.
6. `cargo clippy -p ontoforge-storage --all-targets --offline -- -D warnings`
   — clean, both default features and `--features embedded-pg` (the B3H-02
   review found a default-only dead_code warning class — run BOTH).
7. Regression tripwires: `cargo test -p ontoforge-auth --offline`,
   `cargo test -p ontoforge-engine --offline`, `cargo test -p
   ontoforge-schema --offline` green (untouched crates — failure means
   accidental edits; investigate, do not fix-forward). `cargo test -p
   ontoforge-server --lib --offline` green (server crate untouched —
   byte-identical check per inventory).
8. **Independent review** (matching the B3H review weight this region
   demands — the adjudication §6.1 explicitly budgets "review weight
   comparable to a B3H slice"): reviewer who did not write the edits reads
   the adjudication §5/§7/§8/§9 directly (not this plan's paraphrase) plus
   ADR 0033 decision 9/10 verbatim, and verifies:
   (a) the clock protocol exists exactly once — grep-level evidence: one
   `now1` read site, one `now2` read site, one `now3` read site in
   production code, and the diff of `locked_inner` against git HEAD is
   move-only;
   (b) `restore_and_touch` observable behavior unchanged — the unmodified
   restore suite passing is necessary; reviewer additionally diffs
   `restore_attempt`'s structure against HEAD statement-by-statement;
   (c) the decision transaction takes no advisory lock and no `of_user`
   row lock (grep the diff for `advisory`/`FOR UPDATE` outside the session
   load);
   (d) error mapping: no new `SessionStoreError` variant, metadata failures
   uniformly `Unavailable`, absent definition `Unavailable` not
   `InvalidSession`, disabled NOT conflated with denial (D3 semantics);
   (e) absent-row = not disabled is tested in both directions (row absent,
   row present NULL);
   (f) the migration files match the §1 exact content and the timestamp
   idioms of 0003;
   (g) CR-5 evidence actually exercises the decision seam (not a probe
   transaction of similar shape) and the mixed-generation tuple is the
   exact assertion;
   (h) no file outside the inventory changed (git diff review);
   (i) `compile_scope`/`for_principal` do not appear anywhere in the diff —
   compile is the caller's post-commit concern.

## Explicit non-goals

- **No server wiring** — nothing in `ontoforge-server` or the CLI crate.
  P-05 consumes the seam; this task delivers the store-level seam and its
  evidence only (adjudication §9.1 last row).
- **No race harness** — CR-2/CR-3/CR-6 deterministic interleaving scenarios
  are task 2. D5/D6 here are structural/ordering evidence, not driven
  interleavings. Do not let D5 grow into the task-2 matrix.
- **No enforcement semantics in the seam** — the seam REPORTS
  `principal_disabled`; the 401+revocation mapping (D-01 point 3) and
  `LOGIN_DENIED` (D-01 point 2) are P-05/P-03. A `session_decision` that
  denies on disabled is over-implementation and fails review.
- **No bearer-path changes** — `context.rs`, `request_snapshot.rs`
  byte-identical. The D-03 conditional is recorded input to P-05, not this
  task (adjudication §7.4).
- **No `AUTH_AMBIGUOUS`, no HTTP surface of any kind.**
- **No changes to `revoke`/`purge`** — their evidence base is regression
  floor, not edit surface.
- **No generation counter, no witness mechanism, no advisory lock** —
  rejected shapes (adjudication §4.2/§4.3/§5) stay rejected.
- **No compile in the seam** — `compile_scope`/`for_principal` never appear.
- **No commit** — consistent with every preceding quick task in this chain.
- **No `Clone`/`Serialize` on `SessionDecision` beyond demonstrated need** —
  karpathy minimal surface.
- **No `#[must_use]` proliferation, no convenience constructors** — one
  constructor (the seam call), accessors only.

## Divergence report — where the adjudication outline and code reality disagree

Three items found during planning, none blocking:

1. **The adjudication's step ordering needs one precision the outline does
   not state: the post-commit validation block is NOT inside `touch_row`'s
   extraction boundary.** Adjudication §9.1 row 2 says "extract the row-lock
   → validate → decrypt → touch sequence into a `pub(crate)` tx-scoped
   helper" — singular. Verified against restore.rs: the sequence is actually
   TWO logical units with different tx-scoping: everything through the touch
   is in-transaction; the now3 validation is post-commit. A single helper
   covering both would either take the transaction by value (consuming it in
   commit — making the metadata reads impossible to insert mid-sequence) or
   reintroduce the duplication the refactor exists to prevent. The two-helper
   shape (`validate_and_touch` + `post_commit_validation`, with
   `TouchOutcome` as the value carrier) is the minimal faithful reading of
   the adjudication's intent — "the clock-ordering protocol exists exactly
   once" — against the actual code structure. **Flagged as a refinement,
   not a contradiction: the adjudication's own §4.1 step list (steps 3–8)
   already separates the touch (step 7) from the post-commit recheck
   (step 8).**
2. **`StoreError` vs `sqlx::Error` impedance at the metadata seams is
   invisible in the adjudication.** The outline says "metadata read failures
   map to `Unavailable`" (§9.1 row 1) without noting that the existing
   `pub(crate)` seams return `StoreError`, which loses SQLSTATE granularity
   — meaning the `Conflict`-retry path cannot extend to metadata reads
   without either widening `classify_sqlx`'s inputs or re-deriving error
   semantics. Verified non-problem: RR serialization failure is impossible
   on lock-free snapshot reads, so the uniform-`Unavailable` mapping is
   correct *for reasons independent of the error-type shape*. But the
   adjudication's silence on WHY could read as oversight; this plan supplies
   the argument explicitly (§3 adaptation note) so the reviewer evaluates a
   reasoned mapping rather than a mechanical one.
3. **CR-5's literal instrumentation text is partially unimplementable as
   written.** §8 CR-5 asks for "`SHOW transaction_isolation` = repeatable
   read for the decision tx" — but that query must run *inside* the
   transaction it observes, and the public seam exposes no hook for it (adding
   one would be a production observation hook the B3H chain explicitly
   rejected for restore: "no production getter or pool hook is added",
   sql_exit.rs:1253). The implementable evidence is the behavioral half of
   the same sentence — "an external commit during the open decision
   transaction provably invisible to all of its reads" — which is what D5
   specifies (blocked-at-row-lock + external commit + generation-coherent
   output). The constructor-level `SHOW` proof already exists permanently at
   `sql_exit.rs:1207` and covers the constructor the seam uses. **This is a
   substitution of equivalent-and-stronger evidence within CR-5's intent,
   flagged so the reviewer does not grep for a literal `SHOW` in the new
   tests.** If the owner insists on the literal shape, the cost is a
   test-only feature-gated hook — rejected here as disproportionate.

One additional observation for the owner's awareness, not blocking:

- **The `of_user` ownership test gap**: `files_naming` covers three of four
  scope tables but not `of_user` itself. This task both depends on the
  ownership discipline (for the helper placement) and closes the gap (one
  line in the assertion list). The gap closure is technically a test
  modification beyond the strict letter of "regression floor passes
  unchanged" — it is enumerated in the inventory and justified here so the
  reviewer does not read it as scope creep. The alternative (leaving the
  gap) means the seam's second-most-important read dependency remains
  ownership-unenforced.

## Executor handoff notes

- Strict order: RED-1 → GREEN-1a (refactor only, full-suite green, zero test
  edits) → GREEN-1b (migration + two test edits) → GREEN-1c (seam, SQLite
  green) → GREEN-1d (PG parity) → fmt/clippy both feature sets →
  independent review. Do not batch refactor and seam edits — the whole point
  of 1a is isolating the behavioral-equivalence proof.
- Verify before starting that the worktree matches assumptions:
  `git status crates/ontoforge-storage/src/browser_sessions/` shows no
  conflicting in-flight edits; `rg -n "disabled_at" crates/` hits nothing
  yet (except planning docs); `rg -n "mod decision" crates/` hits nothing.
- The exact-file inventory is the complete edit surface. If implementation
  reveals a file outside it needing modification (beyond the enumerated
  `error.rs` *read* for verification), stop and surface rather than editing
  silently.
- Historical planning docs are immutable snapshots (contract §10): never
  edit prior PLAN/SUMMARY files even where they describe the pre-refactor
  state.
- The B3i02 Windows loopback flake does not affect this task (no listener
  tests); embedded-pg startup on a loaded machine can take minutes — that
  is expected, not a hang (the 180s timeout in the fixtures exists for this
  reason).
- Summary expectations: the SUMMARY must state the exact RED shape observed,
  the GREEN-1a zero-test-edit diff proof, both clippy feature runs, the PG
  invocation used, and the review outcome with the reviewer's (a)–(i)
  dispositions itemized.
