# 261202-l5t: Phase 13 P-06 task 2 — deterministic coherence race harness (CR-2, CR-3, CR-6)

Status: executor-ready implementation plan — no edits made during planning; the
executor performs RED → GREEN in the order specified below. Existing worktree
required. Branch context `gsd/phase-13-admin-console-contract` carries the
task-1 seam (landed, uncommitted, as with every preceding quick task in this
chain); this task is **test-only**: it adds integration-test files and nothing
else. No commit of its own.

Scope is exactly the task-2 half of the adjudicated P-06 implementation
(`261201-dws` §9.5): **the deterministic coherence race harness covering CR-2
(mid-window revocation), CR-3 (single-generation scope under driven
interleaving), CR-6 (retry freshness), completing the CR-8 parity matrix.**
CR-1/CR-4/CR-5/CR-7 are task 1, already landed. No production code changes of
any kind — see the hard boundary in §8: if driving the seam reveals missing
suspension points, that is a design escalation to surface, never a silent
implementation.

## Inputs read before authoring this plan (verbatim citations)

- `.planning/quick/261201-dws-phase-13-p06-coherent-read-adjudication/PLAN.md`
  — the adjudication. §8 verbatim requirement texts:

  > **CR-2 (mid-window revocation).** A revocation committing *inside* the
  > decision window — after decision start — either (i) denies that decision
  > (via the `FOR UPDATE`/`40001`/`Conflict`/retry path or the row lock
  > ordering), or (ii) the decision completes on the pre-revocation snapshot,
  > which is licensed by decision 10 — **and** the revocation is never
  > overwritten or revived: the row's post-test state shows the revocation
  > marker intact and a strictly advanced revision, and the *next* decision
  > denies. What is prohibited in all cases: a completed decision that started
  > *after* the revocation commit returning success. Test: T6a-style gated
  > first actor + timed revoke; assert outcome ∈ {deny, licensed-completion}
  > plus terminal row state.

  > **CR-3 (single-generation scope).** Under a driven `scope_apply` interleaving
  > (externally held advisory lock on PG / writer serialization control on
  > SQLite — the `request_snapshot.rs` harness pattern), every completed
  > decision compiles roles+bindings+definition from exactly one generation:
  > outcomes ∈ {full generation N, full generation N+1, denial,
  > Conflict-retry}; the mixed tuple of §3.2 (wide-R × new-binding) **never**
  > occurs. This is the central never-existent-state test.

  > **CR-6 (retry freshness).** Every `Conflict` retry re-establishes a new
  > snapshot — a commit landing between attempts is visible to the retry.
  > Test: force `Conflict` (concurrent touch), interleave a scope/disable
  > commit before the retry, assert the retry's decision reflects it.

  §3.2 verbatim (the scenario CR-3 must construct literally):

  > 1. Generation **N**: role `R` is **wide** (grants a dangerous action).
  >    Principal P is **not** bound to `R`. P has no access to the dangerous
  >    action — correctly.
  > 2. The operator intentionally narrows `R` and then binds P to it, in one
  >    atomic `scope_apply` commit — generation **N+1**: `R` is narrow, P→`R`
  >    binding exists. At every committed instant, P either is unbound (N) or
  >    holds only the narrow role (N+1).
  > 3. A decision reads **role definitions as of N** (wide `R`) and **bindings as
  >    of N+1** (P→`R`). The compiled result: **P holds the wide `R`** — a grant
  >    tuple that existed at no committed instant.

- `.planning/quick/261201-phq-phase-13-p06-t1-decision-seam-storage/PLAN.md` —
  task 1: what D5/D6 already cover structurally. D5 is blocked-at-row-lock +
  external commit + generation-coherent output — a **single-point** structural
  proof (the decision's snapshot precedes external commits because it was
  fixed at the row-lock statement that preceded the block). D6 is writer-
  exclusion structural evidence on SQLite. **Neither drives an interleaving
  inside the decision window** — task 1's plan says verbatim: "D5/D6 here are
  structural/ordering evidence, not driven interleavings. Do not let D5 grow
  into the task-2 matrix." This task must not duplicate D5/D6; it adds the
  driven-interleaving negative space they explicitly defer.
- `.planning/quick/261201-phq-phase-13-p06-t1-decision-seam-storage/SUMMARY.md`
  — reviewer observations carried forward: **MEDIUM-1: "D5 proves
  single-transaction coherence structurally; the driven cross-table
  interleaving negative space is task 2's CR-3 by design"** — this plan is
  that negative space. LOW-1: D5's empty-scope sentinel depends on the
  aviation fixture being non-empty — this plan avoids empty-scope sentinels
  entirely by constructing the generations in-test (§3).
- Harness technology, read in full:
  - `crates/ontoforge-storage/tests/browser_sessions/revoke/actors.rs`,
    `actors_clock.rs`, `actors_run.rs`, `actors_cleanup.rs`, `actors_pg.rs` —
    the T6a idiom: GateClock blocks the FIRST actor's first clock read (row
    lock already held at that point); `entered` Notify announces gate arrival;
    `Release` is one-shot with Drop-sends; CountingClock proves the second
    actor performs zero validation reads while blocked; `join_task` encodes
    join outcomes (Value/Failed/TimedOut/CancelTimedOut) so cleanup never
    panics before release; PG observes a Lock-waiting peer in
    `pg_stat_activity` while SQLite asserts single-poll Pending.
  - `crates/ontoforge-storage/tests/request_snapshot.rs` — the metadata-lock
    hold pattern: `LockSource`/`HeldLock` enum pair (SQLite `BEGIN IMMEDIATE`
    side-pool hold / PG `pg_advisory_xact_lock` in a side transaction keyed
    by `definition_lock_key(schema_edit)`), the `race_snapshot` driver
    (poll both futures once, assert both Pending, 100ms select-timeout proof
    neither completes, `ready.notify_one()`, `tokio::join!` both), the
    generation-equality assertions ("roles and bindings must be one committed
    generation"), and the aviation reload+compile+plan+apply recipe at lines
    134–153.
  - `crates/ontoforge-storage/tests/browser_sessions/decision.rs` — task 1's
    D1–D7: `decision_fixture` (sealed gen7/rev9 session + `prepare_metadata`
    aviation reload/apply), `write_user_row` break-glass SQL shape (four
    backend×nullness variants, bound values, `CAST($2 AS timestamptz)` on PG),
    GateClockLite, `await_lock_blocked` (pg_stat_activity EXISTS probe with
    30s deadline), the D5 blocker-transaction shape.
  - `crates/ontoforge-storage/src/browser_sessions/decision.rs` — the seam as
    built: retry loop `MAX_ATTEMPTS = 3` on `Conflict` with `yield_now`
    between attempts; `decision_attempt` order: `begin_session_write` →
    `locked_inner` (2a `set_session_lock_timeout`, 2b `load_session_for_update`
    FOR UPDATE on PG, 2c denials, 2d **now1**, 2e typed restore) →
    `read_disabled_in` → `read_active_definition_in` → `load_scope_in` →
    `validate_and_touch` (now2, renewal arithmetic, conditional `touch_row`)
    → `commit_session` → `post_commit_validation` (now3). Clock reads per
    attempt: exactly 3 (now1/now2/now3); a `Conflict` retry consumes exactly
    3 more.
  - `crates/ontoforge-storage/src/browser_sessions/restore.rs` — the shared
    helpers: `locked_inner`/`validate_and_touch`/`post_commit_validation` are
    `pub(crate)`; the clock-ordering protocol exists exactly once.
  - `crates/ontoforge-storage/src/browser_sessions/revoke.rs` — revoke shape:
    same `begin_session_write` constructor, bounded metadata load FOR UPDATE,
    fresh clock after the row lock, single guarded UPDATE. **No read-your-
    writes**: the revoker does not need the session row to be visible in an
    RR snapshot older than the lock wait — its UPDATE is a current-row write.
  - `crates/ontoforge-storage/src/scope_store.rs` — `scope_apply` → `apply_in`:
    `set_local_lock_timeout` then `advisory_xact_lock` (PG) inside one
    `begin_write` transaction; full-sync writes of roles/bindings + audit in
    ONE commit. SQLite: `BEGIN IMMEDIATE` writer serialization, advisory lock
    is a no-op. `begin_write` on PG is READ COMMITTED and takes **no**
    advisory lock by itself — the lock is taken inside `apply_in`, which is
    what makes the external-hold harness pattern sound: the writer blocks at
    its first lock acquisition, before any write.
  - `crates/ontoforge-storage/src/store.rs` — `definition_lock_key(schema_edit)`
    is `pub` (line 58); pools are size 5 on both backends; SQLite connections
    run in **WAL mode** with `busy_timeout` 5s (`sqlite_connect_options`,
    lines 39–49).
  - `crates/ontoforge-storage/tests/browser_sessions.rs` — test entry shape,
    `Inspect` adapter, `pg` module with `start_pg()`/`pg_store()`/
    `pg_store_full()` (schema-per-test isolation, `of_b3h_{ulid}_sys`/`_edit`,
    cached embedded binaries pinned `=18.6.1`, no downloads).
  - `crates/ontoforge-schema/src/ir/scope.rs` — `Role`/`TypeGrant`/
    `RoleBinding`/`Subject`/`ScopeSet` exact field shapes for the in-test
    generation construction.

## Locked semantics inherited from the adjudication and task 1 (non-negotiable)

1. **Outcome sets are closed and verbatim.** CR-2 outcomes ∈ {deny,
   licensed-completion}; CR-3 outcomes ∈ {full generation N, full generation
   N+1, denial, Conflict-retry}; in both cases the mixed tuple NEVER occurs.
   An outcome outside the licensed set fails the test regardless of how
   plausible it looks.
2. **Decision-10 tolerance stands in both directions.** Mid-window commits may
   legitimately be invisible to the decision in flight (licensed completion) —
   and a decision that STARTS after the revocation commit returning success is
   prohibited in all cases (the CR-2 terminal assertion: the next decision
   denies).
3. **The seam is not modified.** This task is test-only. The seam's existing
   behavior is the contract under test; a test that cannot be written against
   the seam as-built is an instrumentation escalation (§8), not a license to
   edit production code.
4. **Both backends, identical public outcomes** (CR-8 parity / ADR-0033
   decision 10). Backend-specific mechanics (HOW the interleaving is driven)
   may differ; the outcome assertions are verbatim-identical.
5. **No production observation hooks.** The GateClock/CountingClock pattern is
   an external `SessionClock` seam injection, not instrumentation of the seam
   (T6a module doc verbatim: "These are external `SessionClock` seams, not
   production observation hooks"). This task inherits that discipline.

## 1. The decisive design fact: clock gating IS row-lock gating

The suspension-point analysis the task brief asks for, verified against the
seam as built (`decision.rs` operation order) and the clock-injection seam
(`BrowserSessionEvidenceStore::new` takes `clock: &'a dyn SessionClock` —
injection requires no production support beyond what exists):

```
decision_attempt timeline (PG):
  T0  begin_session_write      — RR transaction open, NO snapshot yet
  T1  set_session_lock_timeout — first statement: snapshot FIXED here (RR)
  T2  load_session_for_update  — SELECT ... FOR UPDATE; blocks here while a
                                 concurrent revoker holds the row lock
  T3  validation denials       — in-memory
  T4  now1  ◄── FIRST CLOCK READ — GateClock suspension point
  T5  typed restore            — in-memory (AEAD)
  T6  read_disabled_in         — snapshot read (no lock)
  T7  read_active_definition_in— snapshot read (no lock)
  T8  load_scope_in            — snapshot reads (no lock)
  T9  validate_and_touch: now2 ◄── SECOND CLOCK READ
  T10 conditional touch_row    — guarded UPDATE
  T11 commit_session
  T12 post_commit_validation: now3 ◄── THIRD CLOCK READ
```

Two facts make the T6a GateClock pattern sufficient for the decision seam
with **zero extension**:

- **Fact 1: when GateClock blocks at now1, the row lock is already held.**
  now1 (T4) is strictly after `load_session_for_update` (T2) — verified in
  `restore.rs:92–126`: the `FOR UPDATE` load precedes every denial, and the
  clock read is documented "fresh validation clock under the row lock, after
  every definitive denial above, immediately before the typed restore". A
  decision suspended at the first clock read holds the session row lock for
  the entire suspension, on PG. A revocation attempted during the suspension
  blocks on the row lock — exactly the T6a geometry, now with three metadata
  reads (T6–T8) waiting behind the gate inside the window. This is CR-2's
  required interleaving: the revocation commits INSIDE the decision window
  (after decision start, before decision completion).

- **Fact 2: on PG-RR, T4 blocking is also a snapshot-position oracle.**
  Because the RR snapshot is fixed at the first statement (T1/T2, both before
  T4), anything committed anywhere while the decision hangs at T4 is
  categorically after the snapshot. The test does not need to know which
  statement executes when after release — the outcome partition is
  pre-computable (§2.4) purely from snapshot position, on both backends.

**Clock-read-count budget (the CountingClock discipline applied to the
decision seam):** one decision attempt reads the clock exactly 3 times
(now1/now2/now3). A decision that denies inside `locked_inner` before now1
reads 0; a `Conflict` retry adds exactly 3 per additional attempt. The
harness asserts exact counts per outcome — this is the executable proof that
the retry actually re-entered the transaction rather than reusing state
(CR-6's evidentiary core).

**Backend asymmetry that must be designed for, honestly:** on SQLite there is
no row-level lock — the `BEGIN IMMEDIATE` writer reservation is database-wide,
taken at transaction BEGIN (T0), before any statement. A SQLite decision
suspended at now1 therefore blocks a concurrent revoker at ITS `BEGIN`, not
at its row read. The observable is the same (revoker Pending, zero clock
reads) but the blocking point differs — the test asserts Pending + zero-clock-
reads, never the internal blocking point, keeping the outcome assertions
backend-identical per locked semantic 4.

## 2. CR-2 test design — mid-window revocation

### 2.1 The interleaving, step by step

```
setup:   sealed fixture + aviation metadata (decision_fixture); baseline
         session_decision at Fixed(1000) succeeds — proves fixture health
         (mirrors actors_run.rs lines 88–95: fresh fixture must no-op first)
actor D: session_decision with GateClock(1001) — spawned first
actor R: revoke_cookie with CountingClock(1002, fail=false) — spawned after
         gate entry confirmed
drive:
  1. spawn D; await gate.entered.notified() (10s timeout, encoded not panicked)
     — D now holds the row lock (PG) / writer reservation (SQLite) and is
     suspended inside locked_inner at now1
  2. start R:
     SQLite — poll R exactly once, assert Pending, assert cc.reads()==0
     PG     — spawn R; spawn pg_stat_activity observer; assert a Lock-waiting
              peer appears (join_task-bounded observation), assert
              cc.reads()==0
     both   — R has performed ZERO validation reads: it has not locked, not
              read, not written anything
  3. release.open() — D's gate opens
  4. D proceeds: metadata reads → touch → commit; R unblocks, locks the row
     (after D commits or rolls back), writes revoked_at=1002, revision
     advances, commits
  5. join BOTH through join_task (30s + 10s cancellation) before ANY assertion
     — the actors_run.rs discipline: release always happens, joins are
     encoded, assertions come last
```

### 2.2 Why this is deterministic

The non-determinism the harness must eliminate is "which commits first, D's
touch or R's revoke". The gate eliminates it: R cannot begin its write until
D releases the row (PG) / writer reservation (SQLite), because R's revocation
UPDATE targets the same row D holds locked. The revocation COMMIT therefore
strictly follows D's commit/rollback in real commit order — while being
strictly inside D's decision window (R was spawned, and its intent fixed,
while D was suspended). This is exactly the CR-2 geometry: revocation
committing inside the decision window.

The residual scheduling freedom (does D's task or R's task get the executor
first after release) does not affect the outcome partition: the lock
serializes the writes regardless of task scheduling.

### 2.3 The outcome partition — PG, pre-computable

On PG the decision's RR snapshot was fixed at T1/T2, BEFORE the revocation
commit (which cannot precede D's commit). Two cases exhaust the outcomes:

- **Case deny (InvalidSession)**: D's commit landed first; R then updated the
  row (a post-snapshot modification). For the DENY path to occur, D must
  instead have been the one to lose — which cannot happen here because D
  holds the lock first. **Honest pre-computation: on PG the expected outcome
  is licensed-completion, not deny.** The deny outcome is structurally
  available in the seam (a revoke committing BEFORE D's snapshot or a
  `40001` on a row modified post-snapshot) but is NOT reachable in this
  specific interleaving, because D necessarily wins the lock-ordering race.
  The test asserts membership in the licensed set, then records which member
  occurred as a printed case label (the `println!("case ...")` idiom), and
  asserts the case-specific invariants of the member that occurred. This is
  the honest reading of CR-2's "either (i) … or (ii)": the requirement is
  the disjunction plus the terminal invariants, not the reachability of both
  disjuncts in one interleaving shape. A second interleaving shape covering
  the deny disjunct is specified in §2.6.
- **Case licensed-completion**: D completes on the pre-revocation snapshot:
  `principal_disabled()==false`, `scope()` == normalized aviation, evidence
  matches the fixture, the touch commits (last_activity/idle advance to
  1001/1301). Licensed by decision 10 verbatim: "Already-started decisions
  are not claimed to be retroactively cancelled."

### 2.4 The outcome partition — SQLite, pre-computable

SQLite's `BEGIN IMMEDIATE` writer reservation means no writer can commit
during D's entire transaction. The revocation cannot commit before D commits
— the same geometry as PG but stronger (D cannot lose a serialization race
at all: there is no `40001` equivalent for the write reservation path, only
busy-timeout expiry mapped to `Conflict` — which cannot occur here because R
is released-after-D by construction, not concurrent at the write step).
Expected outcome: licensed-completion, same member-specific invariants.

### 2.5 Terminal row state invariants (the "never overwritten or revived" half)

Asserted identically on both backends regardless of which outcome member
occurred — mirrors `actors_run.rs` lines 156–178 verbatim shape:

1. exactly one session row exists;
2. `revoked_at == Some(1002)` — the revocation marker landed and is intact
   (never overwritten by D's touch: D's guarded UPDATE carries
   `revoked_at IS NULL` in its WHERE clause and commits BEFORE R starts its
   write; the ordering makes overwrite structurally impossible — the test
   proves the composition end-to-end rather than arguing it);
3. `revision` strictly advanced beyond the fixture's rev9: exactly
   `[0,0,0,0,0,0,0,11]` in the licensed-completion case (D's touch rev9→rev10,
   R's revoke rev10→rev11) or exactly `[0,0,0,0,0,0,0,10]` in the deny case
   (R alone advanced it) — the assertion is written as "the outcome-member-
   consistent exact revision", never a range;
4. **the next decision denies**: a fresh `session_decision` at `Fixed(1100)`
   returns `InvalidSession` — verbatim from CR-2's text, mirroring
   `actors_run.rs` lines 182–191;
5. the revocation is never revived: no row field other than
   revoked_at/revision plus (licensed-completion case only)
   last_activity_at/idle_expires_at differs from the fixture — assert through
   the existing `assert_fixture` helper shape.

### 2.6 The deny disjunct — reverse-order interleaving

CR-2's disjunct (i) — the decision denies via the row-lock ordering — is
covered by a second scenario reversing the actor order, mirroring T6a's
`Order::RevokeFirst`:

```
actor R: revoke_cookie with GateClock — enters first, holds the row lock
actor D: session_decision with CountingClock — spawned after gate entry;
         observed Pending / Lock-waiting with ZERO clock reads
release: R commits the revocation; D unblocks
```

Outcome partition for D, pre-computable:

- **PG**: D's `FOR UPDATE` was already executed against a row the revoker
  modified after D's snapshot → SQLSTATE `40001` → `classify_sqlx` →
  `Conflict` → retry. The retry re-begins with a fresh snapshot in which the
  revocation IS visible → `locked_inner`'s revoked-row denial →
  `InvalidSession`. Either way the public outcome is **deny** — the
  `Conflict`-then-deny sequence is internal. Clock-read budget: D reads 0
  while blocked; attempt 1 reads now1 — wait, precise budget: attempt 1 dies
  at T2 (`load_session_for_update` raises before now1) reading 0 clocks; the
  retry attempt reads now1 then denies at the revoked-row check — ALSO 0
  clocks, because the revocation denial at `restore.rs:99` precedes now1 at
  line 122. **Total decision clock reads: 0** — a remarkable, assertable
  fact: the deny path never reaches a validation clock read. Executor must
  verify this budget against the code before encoding it (it follows from
  the denial ordering in `locked_inner`, which task 1 moved verbatim).
- **SQLite**: D cannot even BEGIN while R holds the writer reservation; after
  R commits, D's `BEGIN IMMEDIATE` succeeds and its first read already sees
  the revoked row → `InvalidSession`, again 0 clock reads.
- The surface `Conflict` outcome (retries exhausted) is theoretically present
  in the seam but unreachable in a two-actor deterministic shape; it is
  inside the licensed set as a member of "deny" for assertion purposes ONLY
  if the public error is ultimately a denial — honest handling: assert the
  final error is `InvalidSession` OR `Conflict` (retries exhausted is still
  a denial, never a success), with `InvalidSession` the expected member;
  print the observed member as a case label.

The reverse-order scenario reuses every harness piece of the forward
scenario with actor roles swapped — the same closed `Order`-style enum
discipline as T6a (`DecisionFirst`/`RevokeFirst`).

### 2.7 CR-2 scenario inventory

| Scenario | Order | Backend | Expected member |
|---|---|---|---|
| R1 | DecisionFirst (gate=decision) | SQLite | licensed-completion |
| R2 | DecisionFirst | PG | licensed-completion |
| R3 | RevokeFirst (gate=revoke) | SQLite | deny |
| R4 | RevokeFirst | PG | deny |

All four assert the terminal invariants of §2.5 identically. PG scenarios use
the observer pattern (`pg_stat_activity` Lock-waiting peer); SQLite scenarios
use single-poll Pending + zero-clock-reads. The PG Lock-waiting observer SQL
needs one adaptation: T6a's observer matches `query ILIKE 'SELECT%'` naming
`of_browser_session`; the blocking statement in R2 is the same SELECT FOR
UPDATE (decision first) but in R4 the SECOND actor's blocking statement is
also the session-row SELECT FOR UPDATE — the observer shape is reusable
verbatim for both orders. The revoker's blocking statement in the forward
scenario (R2) is also a SELECT (the bounded metadata load `load_revocation_
for_update` is a SELECT ... FOR UPDATE) — observer reusable verbatim there
too. **The observer never needs to match an UPDATE** in either CR-2 order:
both actors block at their row-load SELECT. Verified against revoke.rs:87
(`load_revocation_for_update`) and decision.rs's T2.

## 3. CR-3 test design — the central never-existent-state test

### 3.1 Why the driving mechanism must differ from CR-2 (the medium finding,
resolved)

CR-2 drives the interleaving through the session row lock because revocation
and decision contend for the same row. **`scope_apply` never touches the
session row, and the decision never locks any metadata row** (task-1 locked
semantic: no advisory lock, no row locks beyond the session row). There is
therefore no lock-ordering interference between the decision and the scope
writer at all — under PG-RR, `scope_apply`'s commit is simply before or after
the decision's snapshot; on SQLite, the writer reservation serializes them
totally.

This means the row-lock gate of CR-2 cannot interleave a scope commit inside
the window in any position-sensitive way — and more importantly cannot
construct the dangerous shape: **the scope commit landing BETWEEN the
decision's roles read and bindings read**, which is the literal §3.2 attack
(the mixed tuple requires the two reads to straddle the commit). A correct
RR/IMMEDIATE implementation makes straddling impossible by construction —
which is exactly what CR-3 must demonstrate — but demonstrating it requires
driving the commit to the positions where straddling WOULD occur if the
implementation were wrong. The positions are defined by the decision's
statement sequence, not by lock waits.

The harness therefore composes the two existing technologies exactly as the
adjudication §9.4 prescribes: **GateClock suspension (T6a) provides the
in-window freeze points; the externally-held metadata lock
(`request_snapshot.rs` pattern) serializes the scope writer so its commit
lands at a controlled position relative to the frozen decision.**

### 3.2 The wide-role-narrowing fixture — literal §3.2 construction

The aviation scope is the metadata base (the verified recipe), but the §3.2
scenario requires a role whose width difference is observable in the decision
output. Constructed in-test, both generations derived from the aviation
fixture by mutation — the same mutation idiom `request_snapshot.rs` uses
(lines 178–187):

- **Generation N** (the initially applied scope): the aviation scope PLUS one
  additional role `raceWide` constructed in-test:
  - `object_types`: `Flight` → properties `[flightId, flightNumber, status,
    delayMinutes, departureAirportCode, aircraftTailNumber, scheduledDeparture]`
    (the union of what dispatcher and crewScheduler grant — WIDE), no
    rowFilter (all rows visible — wider still)
  - `actions`: `[assignPilot, delayFlight, recordMaintenance]` — the
    "dangerous action" is `recordMaintenance` (in the aviation ontology the
    maintenance action; the wide role may do what only maintenanceLead may
    do)
  - **NO binding for `raceWide` exists** — principal P (`iss_test|sub_test`)
    is unbound. Verified correct-at-N: P has no access through `raceWide`.
- **Generation N+1** (the interleaved apply): one atomic `scope_apply` that
  (a) narrows `raceWide` — `object_types` reduced to `Flight` → `[flightId]`
  only, `actions` reduced to `[assignPilot]` (recordMaintenance removed) —
  and (b) adds the binding `raceWide` → subjects `[user: "iss_test|sub_test"]`.
  Verified correct-at-N+1: P holds only the NARROW role.

Both mutations must compile and plan cleanly: the executor runs
`scope_plan`/`scope_apply` through the identical recipe as `prepare_metadata`
(compile_scope → row_filter_properties → scope_plan → scope_apply). The plan
hash discipline is unchanged — the test uses the hash of its own plan, the
writer is honest. **No file-based fixture**: roles are built in Rust through
the `ontoforge_schema::ir` types (`Role`, `TypeGrant`, `RoleBinding`,
`Subject::User`, `ScopeSet`) — verified constructible: every field is `pub`
(scope.rs lines 24–44, 49–55, 96–99, 105–111, 126–129). `RoleName`/
`ObjectTypeName`/`PropertyName`/`ActionTypeName` construction goes through
`try_from(String)` per the names module — executor verifies exact constructor
at implementation time (the `gate_name_commit` helper in support/mod.rs:341
demonstrates the idiom for ObjectTypeName/PropertyName).

The mixed tuple, exact definition for assertions: **`raceWide` present in the
decision's scope with the WIDE action set (or wide properties) AND the
`raceWide`→`iss_test|sub_test` binding present**. Because a full-sync apply
writes roles and bindings in one commit, the observable mixed forms are
exactly two: (wide-R × binding-present) or (narrow-R × binding-absent). Both
are never-existent states; the assertion helper must check both directions,
mirroring D5's `mixed_one`/`mixed_two` shape (decision.rs test lines
482–488).

**Sentinel design (LOW-1 avoidance)**: generation N and N+1 are both
non-empty and differ in exactly the width of `raceWide` plus the binding.
The generation discriminator is never emptiness — it is the action list of
`raceWide` (contains `recordMaintenance` or not) and the binding presence.
A scope that is neither full-N nor full-N+1 (e.g., aviation roles partially
written) is ALSO a never-existent state and must fail the assertion — the
equality check is whole-scope equality against the two normalized
generations, exact, not property-subset matching.

### 3.3 The interleaving matrix — positions and required count

The confidence question the task brief asks, answered precisely. The
decision's metadata-read sequence has 4 suspension-relevant positions,
defined by statement boundaries visible to the test through clock gating:

```
P0: before the decision starts     — control case (commit pre-decision:
                                     must yield full N+1 — freshness floor)
P1: decision frozen at now1        — row lock held, NO metadata read yet;
                                     scope commit lands here ⇒ snapshot
                                     position determines outcome: on PG-RR
                                     the snapshot is FIXED (pre-commit) ⇒
                                     full N must result; on SQLite the
                                     commit cannot land (writer reservation)
                                     ⇒ full N must result
P2: mid-metadata                   — the positions BETWEEN read_disabled_in /
                                     read_active_definition_in / load_scope_in
```

**The P2 problem — the harness's real design center.** Position P2 is where
straddling would occur in a broken implementation (roles read pre-commit,
bindings read post-commit). But P2 has no clock read and no lock wait — the
seam executes T6→T7→T8 as straight-line awaits with no suspension point the
GateClock can seize. Two honest consequences:

1. **On PG-RR, P2 straddling is impossible regardless of when the commit
   lands** — the snapshot was fixed at T1/T2, before now1, so EVERY metadata
   read sees the same generation no matter what commits mid-window. The
   interleaving positions P1/P2/P3 are observationally equivalent on PG: all
   commits inside the window are categorically invisible. One driven position
   (P1) therefore covers the entire PG window — additional positions would
   test the same snapshot semantics repeatedly, adding runtime without
   evidentiary value. What MUST additionally be proven is the boundary
   correctness: a commit landing BEFORE the snapshot (pre-decision, P0) is
   fully visible (freshness), and a commit landing AFTER the decision
   completes is irrelevant. P0 and P1 bracket the snapshot semantics
   completely.
2. **On SQLite, P2 straddling is impossible because the writer reservation is
   held for the transaction's entire life** — `scope_apply` cannot even BEGIN
   its write transaction while the decision lives (its `BEGIN IMMEDIATE`
   blocks). Position-sensitivity is even more vacuous than PG: there is no
   in-window commit at all. The driven shape proves exactly this: the
   `scope_apply` future is Pending while the decision is frozen; after the
   decision completes, the apply commits; the NEXT decision sees full N+1.

The remaining position-sensitive risk a single P1 drive does not cover is
**the straddle at the snapshot boundary itself**: a commit racing the exact
moment the snapshot is fixed. That race is inherently non-deterministic —
and does not need to be deterministic, because BOTH outcomes are licensed
(full N or full N+1) and the assertion is membership in the licensed set
plus the never-mixed invariant. The harness covers it statistically, not
deterministically — see the repetition argument below.

**Required interleaving count, stated honestly:**

| Drive | Mechanism | Positions | Backend |
|---|---|---|---|
| deterministic P0 | commit completes before decision start | 1 | both |
| deterministic P1 | decision frozen at now1 via GateClock; writer released then blocked/completing in-window | 1 | both |
| boundary race | writer and decision launched together with no gating, repeated K times | K = 20 per backend | both |

The deterministic positions need exactly one drive each because their outcome
is fully pre-computable — repetition adds nothing (unlike T6a, where three
protocol ORDERS exist; here there is one order per position). The boundary
race needs repetition because the commit-vs-snapshot ordering is genuinely
random; K=20 is sized by the failure mode it hunts: a broken (non-coherent)
implementation — e.g., READ COMMITTED lock-free reads, the §3.2 naive shape —
would straddle with probability per run high enough that 20 runs make the
mixed tuple near-certain to appear if the shape were broken, while a correct
implementation never shows it in any run. **Honest limitation, stated for
the reviewer**: 20 iterations do not prove absence; they provide regression
evidence at practical cost. The deterministic positions are the proof-shaped
evidence; the race repetition is the fuzz floor. The reviewer must evaluate
whether K=20 is honest or security-theater — the defense is that the
deterministic positions carry the proof weight and K exists only to catch
implementation regression, where any single mixed occurrence fails the build.

SQLite boundary-race caveat: on SQLite the race degenerates (writer strictly
before or after, never straddling) — the licensed outcome set still applies
verbatim, and the repetition is cheap (no PG server involvement). Keep it
for parity of the public outcome contract.

### 3.4 The exact driving sequence for the P1 deterministic position

```
setup:   generation N applied (aviation + raceWide wide, no binding);
         sealed session fixture; baseline decision at Fixed(1000) returns
         full N — control proving fixture health and generation identity
writer:  scope_apply(generation N+1) prepared (plan hash in hand) but not started
PG drive:
  1. externally hold the advisory lock: side transaction on the Inspect::Pg
     pool executes pg_advisory_xact_lock(definition_lock_key(schema_edit))
     — the request_snapshot.rs LockSource::Postgres pattern verbatim; the
     schema_edit value is available because pg_store_full returns the
     settings (browser_sessions.rs pg module, lines 878–898) — the PG
     scenarios in this task must use pg_store_full, not pg_store
  2. spawn the writer future — it blocks inside apply_in at
     advisory_xact_lock, BEFORE any write (verified: apply_in line 510 takes
     the lock before read/write)
  3. poll/spawn proof: writer is Pending (single-poll) — or simply proceed;
     the writer's blocking is proven indirectly at step 6
  4. spawn decision D with GateClock; await gate entry — D frozen at now1,
     row lock held, snapshot fixed (pre-N+1 by construction: the writer has
     not committed, cannot even write)
  5. release the advisory lock (side tx commit) — the writer now runs to
     completion and COMMITS INSIDE THE WINDOW while D is still frozen
     (ordering guaranteed: the writer is awaited to completion before
     step 6, using tokio::join or explicit await on its handle with
     join_task bounds)
  6. release D's gate — D completes on its pre-commit snapshot
  7. assert: outcome == full N (licensed member; on PG-RR it is the ONLY
     possible member), never mixed, never N+1; print member label
  8. terminal: a fresh decision sees full N+1 (the freshness bracket)
SQLite drive:
  1. no advisory key exists — the serialization control is the writer
     reservation itself; the driving uses ordering alone: spawn decision D
     with GateClock FIRST, await gate entry (D holds the database-wide
     writer reservation)
  2. spawn writer; single-poll assert Pending (the writer cannot even BEGIN)
     — this IS the writer-serialization control the adjudication's CR-3 text
     names: "writer serialization control on SQLite"
  3. release D's gate; D completes — necessarily full N (no commit was
     possible during its life); join writer — it commits after
  4. assert: full N, never mixed; terminal fresh decision sees full N+1
```

Wait — one precision on the PG drive ordering: step 5 must complete the
writer BEFORE step 6 releases D, or the commit is not inside the window. The
writer's completion is deterministic because the advisory lock is the only
contention point; once released it runs uncontended (pool capacity 5, the
decision holds one connection but the writer already holds its own). Use
`join_task` bounds (30s/10s) for the writer join as for every handle.

**The PG outcomes licensed-member analysis, honestly**: on PG the frozen-at-
now1 decision MUST produce full N — full N+1 is NOT licensed in this position
because the snapshot provably precedes the commit. Asserting set-membership
alone would be vacuous here (both members licensed in general, but only one
in this position). The test asserts the exact member (full N) — this is the
same discipline as D5's exact pre-change assertion (task-1 test lines
489–495) and is what makes the test non-vacuous per the MEDIUM-1 reviewer
concern. SQLite same: exact full N.

**Definition-in-the-tuple**: CR-3 says "roles+bindings+definition from
exactly one generation". The definition is constant across the scope
interleaving (no reload in this scenario) — the definition leg of the tuple
is covered trivially here and substantively by the existing
`request_snapshot.rs` NeverMixes tests plus D5's def_version assertions. To
keep CR-3 self-contained, the assertion includes `active().def_version == 1`
in both generations (the reload happened once at setup; nothing in the
scenario may change it — an accidental def_version 2 in output is itself a
failure signal). Optionally — executor's call, documented in SUMMARY if
taken — a reload-based definition-switch interleaving mirroring
request_snapshot's `generation two` mutation may be added as a third
deterministic drive; it is NOT required by CR-3's letter because the §3.2
attack is role/binding mixing. Default: omit, note as available extension.

### 3.5 CR-3 scenario inventory

| Scenario | Position | Backend | Exact expected |
|---|---|---|---|
| S1 | P0 commit pre-decision | SQLite | full N+1 (freshness bracket) |
| S2 | P0 | PG | full N+1 |
| S3 | P1 frozen-at-now1, commit in-window | SQLite | exact full N |
| S4 | P1 | PG | exact full N |
| S5 | boundary race ×20 | SQLite | licensed member each run, never mixed |
| S6 | boundary race ×20 | PG | licensed member each run, never mixed |

Every scenario asserts the never-mixed invariant on the whole-scope-equality
discipline of §3.2 in every run, plus `def_version == 1` throughout, plus the
terminal freshness bracket where applicable.

## 4. CR-6 test design — forced Conflict + retry freshness

### 4.1 The requirement, precisely

Every `Conflict` retry re-establishes a new snapshot; a commit landing
BETWEEN attempts must be visible to the retry. The seam retries at most 3
attempts (`MAX_ATTEMPTS`) with `yield_now` between — each attempt is a
complete new `begin_session_write` (verified decision.rs:126–134, 141). The
test must prove this compositionally: force attempt 1 to die with `Conflict`,
land a scope/disable commit in the inter-attempt gap, assert the retry's
output reflects it.

### 4.2 Forcing the Conflict deterministically — the honest mechanics

The `Conflict` sources in the seam, verified: (a) PG `40001` serialization
failure on the session row's FOR UPDATE or guarded UPDATE (post-snapshot
modification); (b) the optimistic guard losing (affected != 1 in `touch_row`);
(c) revision exhaustion (not usable — requires u64::MAX). Source (a) is the
deterministic one on PG, mirroring exactly what CR-2's R4 exercises — but
CR-6 needs the retry to then SUCCEED and reflect interleaved state, so the
interleaving must be shaped:

```
PG drive:
  1. revoker R with GateClock enters first, holds row lock — same as CR-2 R4
  2. decision D with CountingClock spawned; blocked at FOR UPDATE
  3. release R — R commits revocation; D's FOR UPDATE raises 40001 →
     Conflict → yield_now → retry attempt 2 begins
  4. NOW the interleave: between attempt 1's failure and attempt 2's first
     statement, land the disable write (of_user disabled_at) and/or a scope
     generation commit
  5. attempt 2: fresh snapshot sees BOTH the revocation (deny) and — wait.
```

**The ordering precision problem**: on PG, attempt 1's `40001` can only be
produced by a row modification committed after attempt 1's snapshot — the
revocation. But then attempt 2 necessarily denies on the revoked row before
any metadata read — the retry never reaches the scope reads, so CR-6's
"retry reflects the interleaved commit" cannot be observed through scope
output in the SAME scenario that forces the conflict via revocation. Two
clean resolutions, both needed:

**Resolution A — Conflict forced without revocation, PG**: the `40001` needs
a post-snapshot modification of the locked row by another writer. A second
TOUCHING actor (not a revoker) provides it: concurrent touch modifies
last_activity/revision post-snapshot. This is exactly the adjudication's own
parenthetical: "force `Conflict` (concurrent touch)". Drive:

```
  1. toucher T with GateClock enters first, holds row lock (T is a plain
     restore_and_touch actor — the T6a TouchFirst shape verbatim)
  2. decision D with CountingClock spawned; blocked at FOR UPDATE, 0 reads
  3. release T — T commits its touch (last_activity/revision advance)
  4. D's attempt-1 FOR UPDATE: on PG the row was modified post-snapshot ⇒
     40001 ⇒ Conflict ⇒ yield_now ⇒ retry
     *** IN THE GAP *** — but see the gap-control problem below
  5. attempt 2 begins fresh; the interleaved commits (disable write via
     write_user_row + scope generation N+1 apply) must land BEFORE attempt
     2's snapshot is fixed
  6. attempt 2 succeeds; assert principal_disabled()==true AND scope==full N+1
     — both interleaved commits visible, the exact CR-6 requirement
  7. clock-read audit: attempt 1 = 0 reads (died before now1); attempt 2 =
     3 reads (now1/now2/now3 success path); total == 3 — proving the retry
     re-executed the full protocol rather than resuming cached state
```

**The gap-control problem and its deterministic solution**: the yield_now
between attempts is not a test-controllable suspension point — attempt 2 may
start before the test lands the interleaved commit, racing the very thing
being asserted. Honest analysis: the race does not invalidate the test IF
the interleaved commits land while attempt 2 is still guaranteed pre-snapshot.
The guarantee mechanism: attempt 2 must pass through pool acquisition and
BEGIN and its first statement — but none of those are externally visible...
UNLESS the second clock seam is used: CountingClock is insufficient (it only
counts). **Solution: a second GateClock for D's retry path does not work**
(the gate fires on the FIRST clock read which is inside locked_inner, after
the snapshot). The deterministic gap control must come from blocking attempt
2 itself — and the available blocker is the row lock again: keep a THIRD
actor or the original toucher's replacement holding the row until the
interleaved commits land. Cleanest deterministic shape:

```
  1. T (toucher, GateClock) enters, holds row lock
  2. D (CountingClock) spawned, blocked — 0 reads
  3. release T; T commits touch
  4. D attempt-1 hits 40001 → Conflict → yield → retry
  5. attempt 2 re-blocks at FOR UPDATE behind T2 — a SECOND toucher that
     acquired the row lock in between (spawned at step 3, gated on its own
     entry: T2 entered means T2 holds the row and D's attempt-2 is queued
     behind it — attempt-2's snapshot is not yet fixed because its first
     statement hasn't completed... precision: on PG the snapshot is fixed at
     the first STATEMENT (SET LOCAL or the SELECT), and the FOR UPDATE select
     is the snapshot-fixing statement only if SET LOCAL doesn't count —
     PostgreSQL documentation: RR snapshot fixed at first query/statement
     that reads or writes data... the honest position: whether SET LOCAL
     fixes the snapshot is a documentation-level question — UNVERIFIED item,
     see §9. What IS certain: while attempt-2 is blocked at the FOR UPDATE
     behind T2's row lock, the row CONTENT read will be post-T2, and any
     commit landing before the block clears is inside the visible horizon
     for a statement-consistent read. For the test's purposes the stronger
     fact suffices: commits landed before attempt-2's reads execute are
     visible — because even if the snapshot were fixed at SET LOCAL, that
     is still AFTER the interleaved commits if the commits land before
     attempt 2 even BEGINS its transaction. The truly deterministic control:
     land the interleaved commits before D's retry can re-begin — controlled
     NOT by timing but by the row lock: T2's presence means D cannot be
     inside its transaction body... hmm, no: D's BEGIN and SET LOCAL and
     even the SELECT's snapshot-fixing all precede the block point.)
```

**Stop. The honest deterministic shape is simpler** — and this is exactly
the kind of over-engineering the plan must avoid by stepping back: the retry
re-begins only after `yield_now`. The interleaved commits must land before
the retry's transaction begins. The test controls this NOT by racing but by
exploiting the blocking chain: while attempt-2 is blocked at the row lock
(behind T2), the test lands the interleave commits, THEN releases T2. For
the interleave to be inside attempt-2's snapshot horizon, it is sufficient
that the commits complete before attempt-2's first data statement EXECUTES —
and it cannot execute while blocked. The residual risk is the
SET-LOCAL-fixes-snapshot question — if the snapshot is fixed at SET LOCAL
(before the block), the interleave would be invisible and the test would
fail for implementation-correct reasons. **Mitigation without resolving the
documentation question: land the interleaved commits before unblocking the
retry path at the EARLIEST possible control point — and accept that if
PostgreSQL fixes the snapshot at SET LOCAL, the test as shaped cannot
distinguish. Resolution: make the interleave commits land before attempt 2
BEGINS AT ALL, using the executor-scheduling control the harness already
owns: the test awaits the interleave commits' completion in the same task
step that releases T, structured so D's retry cannot have re-entered —
impossible to guarantee by scheduling alone.**

**The clean deterministic resolution — restructure the scenario so the gap
is lock-controlled end-to-end:**

```
  1. T1 (toucher, GateClock) enters first, holds the row lock
  2. D spawned (CountingClock), blocked at attempt-1 FOR UPDATE — 0 reads
  3. release T1 → T1 commits → D attempt-1 gets 40001 → Conflict → yield
  4. T2 (second toucher, plain Fixed clock, spawned at step 3 immediately)
     grabs the row lock for its own touch — and is ITSELF gated: T2 uses a
     second GateClock, so after T2 enters (row lock held, suspended at its
     own now1), D's attempt-2 is queued behind T2's row lock
     *** deterministic control achieved: await T2's gate entry BEFORE
         landing the interleave. D cannot proceed past its FOR UPDATE
         until T2 commits. The interleave commits (disable + scope N+1)
         are landed NOW, awaited to completion, then T2's gate released ***
  5. T2 commits its touch. D's attempt-2 FOR UPDATE now executes: the row
     was modified by T2 after attempt-2's snapshot... — CAREFUL: is this a
     SECOND 40001? If T2's modification postdates attempt-2's snapshot,
     attempt-2 ALSO dies with Conflict — and with MAX_ATTEMPTS=3 a third
     attempt would be needed, cascading the control problem. Honest answer:
     whether attempt-2 sees T2's touch as a conflict depends on whether
     attempt-2's snapshot was fixed before T2's commit — which is the same
     documentation question. BUT the outcome is licensed either way for
     CR-6's purposes: if attempt-2 conflicts again, attempt-3 (the final
     one) runs uncontended (no actor left holding anything) and MUST reflect
     the interleaved commits — they committed before attempt-3 even began,
     trivially inside any snapshot. The test therefore does not need to
     resolve the question at all:
  6. D completes within MAX_ATTEMPTS — assert final outcome success with
     principal_disabled()==true AND scope()==full N+1; assert total clock
     reads ∈ {3, 6} (one or two conflicted attempts × 0 reads, final
     successful attempt × 3 reads) — the count proves re-execution;
     assert attempts ≤ 3 by the seam's own bound
  7. if final outcome is Conflict (retries exhausted) the test FAILS — CR-6
     requires the retry to reflect the commit, which presupposes a
     completing retry; with no third contender the final attempt cannot
     conflict
```

**SQLite variant**: no `40001` exists — but the Conflict source (b) does:
optimistic-guard loss. Honestly: on SQLite the writer reservation serializes
everything, so the toucher's commit and the decision's attempt are totally
ordered; the decision cannot conflict on SQLite in this shape at all — the
`BEGIN IMMEDIATE` means attempt-1 either starts after T1's commit (sees it,
no conflict) or before (impossible: T1 holds the reservation). **CR-6's
forced-conflict shape is PG-only by mechanics.** The SQLite half of CR-6
parity: the retry path is backend-agnostic seam code, but the interleaving
that exercises it cannot be constructed on SQLite without a conflict source.
Honest resolution, stated for the reviewer: SQLite coverage of CR-6 is the
**weaker but still meaningful** shape — the same composition attempted, with
the documented expectation that no conflict occurs on SQLite and the first
attempt succeeds already reflecting any pre-committed interleave; PLUS the
boundary-race repetition (S5-style) on SQLite exercises the retry path
statistically if conflicts arise naturally under WAL busy contention — but
they may not. The parity claim is therefore asymmetric BY MECHANISM, and
CR-8's "identical public outcomes" applies to the outcomes, not the internal
retry count. The reviewer must evaluate this asymmetry explicitly — the
alternative (manufacturing a SQLite conflict via triggers or corruption) is
test-infrastructure fiction that proves nothing about the seam. **Executor
must surface this in the SUMMARY as the CR-6/SQLite honesty note.**

Alternative cleaner SQLite conflict source, for the reviewer's consideration:
the optimistic guard (touch_row affected != 1) fires when the row changed
between the FOR UPDATE read and the UPDATE — impossible under writer
reservation. Revision exhaustion: requires fixture revision u64::MAX — the
fixture controls revision bytes! **A rev9-style fixture at revision u64::MAX
makes touch_row's checked_add fail → Conflict on EVERY attempt** — but that
is terminal (never succeeds), useless for CR-6's completion requirement.
Confirmed: no clean SQLite conflict source exists; the asymmetry stands.

### 4.3 CR-6 scenario inventory

| Scenario | Shape | Backend | Assertion core |
|---|---|---|---|
| C1 | touch-forced conflict + gated T2 gap control + interleaved disable&scope | PG | completing retry reflects both commits; clock reads ∈ {3,6}; never mixed |
| C2 | same composition | SQLite | first attempt succeeds reflecting pre-committed interleave (no conflict mechanically possible); honesty note in SUMMARY |

## 5. Clock injection seams — sufficiency assessment (the brief's item 4)

**Inventory of what exists today, verified:**

- `SessionClock` is a trait object parameter of `BrowserSessionEvidenceStore::
  new` — every public operation (create/restore/revoke/decision) reads time
  exclusively through it. No production support needed; injection is total.
- T6a `GateClock`: blocks the FIRST clock read until released; announces via
  `Notify`; returns 1001 thereafter. `Release` one-shot with Drop-send.
- T6a `CountingClock`: counts all reads, optional failure, fixed value.
- decision.rs D6's `GateClockLite`: counting-only, non-blocking — different
  purpose (proves zero reads while blocked), not a suspension gate.

**Sufficiency verdict: the existing seams suffice for all three CRs with NO
extension**, because of the §1 decisive fact — the decision's first clock
read (now1) is positioned after the row lock and before all metadata reads,
making one gate simultaneously (a) a proof the row lock is held, (b) a freeze
of the entire metadata-read sequence, (c) a snapshot-position oracle on
PG-RR. The differences from T6a's usage are positional, not mechanical: T6a
froze restore/revoke at the same class of point; the decision seam uses the
same clock protocol as restore (verified: locked_inner is the SHARED helper —
the exact same code reads now1 in both), so the gating points are not merely
similar but literally identical code. **The brief's worry ("the decision seam
uses the same clock protocol as restore but the gating points differ") is
verified unfounded**: the gating points do not differ — now1 sits at exactly
the same position in the protocol because it IS the same code. What differs
is what comes after the gate (three metadata reads before now2), which the
gate covers without modification.

One adaptation need, honestly noted: T6a's clock returns fixed 1001/1002.
The decision scenarios need time-consistent values across actors (the
fixture's idle/identity windows must admit every clock value used — fixture
idle_expires_at 1300, identity 1800, absolute large). GateClock's 1001 and
CountingClock's 1002 sit inside all windows for the gen7/rev9 fixture —
verified compatible with the T6a fixture constants this task reuses. New
clock variants are NOT needed; the existing two plus Fixed and GateClockLite
cover every scenario above. The clocks may need parametric values (a
constructor taking the return value) if any scenario needs a different
timestamp — executor may add a `new(now)` parameter to copies of these
clocks in the NEW test module (test code, not production) without
escalation; test-helper duplication across test modules is the established
idiom (GateClockLite already duplicates part of the shape in decision.rs
tests).

## 6. PG and SQLite execution structure

**Shared**: all scenario logic in `tests/browser_sessions/decision_race/` —
sc_* style functions taking `(Arc<EditStore>, &Inspect, ...)` exactly as
T6a's `run::run` does; outcome assertions written once, backend-neutral.

**Backend-specific, isolated to entry points and observation mechanics**:

- SQLite entries: fresh `support::sqlite_store()` per scenario; blocking
  observation = single-poll Pending + zero clock reads (actors_run.rs
  `drive_second_sqlite` shape); writer-serialization control via side-pool
  `BEGIN IMMEDIATE` hold where needed (request_snapshot LockSource::Sqlite)
  — NOTE: CR-3's SQLite drive does not even need the side hold because the
  decision itself holds the reservation; the side-hold pattern is needed
  only if a scenario must block the writer while NOT running a decision —
  none do. Keep the pattern available; use only where the scenario requires.
- PG entries: one embedded server per test binary entry (`start_pg()`),
  fresh schema pair per scenario (`pg_store` for most; **`pg_store_full` for
  CR-3 because the advisory-lock key requires the schema_edit name** —
  verify: pg_store_full returns StoreSettings whose backend carries
  schema_edit; `definition_lock_key(schema_edit)` is pub); blocking
  observation = `pg_stat_activity` Lock-waiting EXISTS probe
  (`await_lock_blocked` in decision.rs tests / `pg_obs::observe` in T6a —
  reuse one shape, copying into the new module per the test-duplication
  idiom); advisory-lock hold via side transaction on the Inspect::Pg pool
  with `pg_advisory_xact_lock($1)` bound key, commit to release —
  request_snapshot.rs lines 67–76 verbatim shape.
- Feature gating and entry wiring: `#[path]` modules in
  `tests/browser_sessions.rs`; PG entries `#[ignore = "needs --features
  embedded-pg; uses only cached local binaries"]` exactly as the existing
  idiom; `--test-threads=1` invocation per the B3H/task-1 ledger idiom:
  `cargo test --offline --locked -p ontoforge-storage --features embedded-pg
  --test browser_sessions -- --ignored --test-threads=1`.

**Race-hygiene discipline (inherited, non-negotiable)**: every spawned handle
consumed through `join_task`; gates always released before assertions
(Release's Drop is the backstop); assertions only after all joins; timeouts
encoded as test failures, never panics mid-cleanup; static labels only in
output (no cookie/identity bytes ever printed); the fixture canaries
(grp_ALPHA_canary_9f1 etc.) appear in assertions only as presence checks,
never logged.

## 7. TDD ordering, file inventory, verification gates

### TDD ordering — honest assessment

This task is test-only against an existing, already-evidenced seam. There is
no RED in the classic sense: the tests are expected to pass when written
correctly, because they assert the behavior the seam was adjudicated and
built to have. **The honest TDD shape for negative-space race evidence is
mutation-validated GREEN**: (a) write the harness; (b) prove it green
against the real seam; (c) prove it is NON-VACUOUS by demonstrating it can
fail — the mutation check: the mixed-tuple assertion must be shown capable
of firing. Since production code must not be mutated, the vacuity check is
structural instead: for each assertion, the test prints the observed outcome
member and the assertion distinguishes exact members (not set membership
alone) wherever the position pre-computes the member (§3.4, §2.3) — a
vacuous test cannot print the exact correct member. Additionally the
boundary-race repetition includes a **control fixture**: run the same race
harness once against a deliberately incoherent READ-composition simulation
— NO, rejected: that requires implementing a broken reader, which is test
infrastructure proving nothing about the seam. Honest final position: the
non-vacuity evidence is (i) exact-member assertions where pre-computable,
(ii) the zero-clock-read and exact-clock-count oracles (a bypassed or
cached retry cannot produce the right count), (iii) the terminal freshness
bracket (a decision that never reflects any commit fails S1/S2). The
reviewer must evaluate non-vacuity on these three legs — the same standard
task 1's D5 was held to (MEDIUM-1's "assessed meaningful, not vacuous").

Implementation order (executor strict sequence):

1. **RED-equivalent**: write the full harness skeleton + scenario entries;
   compile-check green against the existing seam (no compile RED exists —
   the seam is landed; document this honestly in the SUMMARY instead of
   fabricating a red phase).
2. **GREEN-CR2**: R1–R4 scenarios on SQLite first, then PG entries.
3. **GREEN-CR3**: generation fixture construction (in-test roles) verified
   compiling and applying cleanly in isolation FIRST (a plain apply of N
   then N+1 with direct assertions, no racing — the fixture-control test);
   then S1–S4 deterministic drives; then S5/S6 boundary repetition.
4. **GREEN-CR6**: C1 PG; C2 SQLite with the honesty note.
5. Full regression floor: the ENTIRE existing storage suite unchanged
   (CR-7's continuing mandate — this task adds files only; any existing-test
   modification is a stop signal).

### File inventory — exact

| File | Edit kind |
|---|---|
| `crates/ontoforge-storage/tests/browser_sessions/decision_race/mod.rs` | **new** — shared harness: GateClock/CountingClock/Release copies (test-idiom duplication), join_task copy, pg observer copy, generation-N/N+1 fixture constructors, mixed-tuple assertion helpers |
| `crates/ontoforge-storage/tests/browser_sessions/decision_race/revoke_races.rs` | **new** — CR-2: R1–R4 (decision-first/revoke-first × async driver) |
| `crates/ontoforge-storage/tests/browser_sessions/decision_race/scope_races.rs` | **new** — CR-3: fixture-control + S1–S6 |
| `crates/ontoforge-storage/tests/browser_sessions/decision_race/retry_races.rs` | **new** — CR-6: C1/C2 |
| `crates/ontoforge-storage/tests/browser_sessions.rs` | one edit — `#[path = "browser_sessions/decision_race/mod.rs"] mod decision_race;` wiring line |

**Explicitly byte-identical after this task**: every production file —
`src/` of every crate, all migrations, all existing test files except the
one wiring line in `tests/browser_sessions.rs`. `git diff` on
`crates/ontoforge-storage/src/` must be empty at task end. No
`Cargo.toml`/`Cargo.lock` change — the harness composes existing deps
(tokio, sqlx, futures-util for noop-waker single-poll where needed —
verify futures-util is already a dev-dependency: decision.rs D6 uses
`futures_util::task::noop_waker`, so yes).

**File-count justification**: the inventory exceeds the usual 2–3-file quick
slice because the three CR matrices are independent scenario families sharing
one harness module — splitting them across three quick tasks would triple
the harness duplication. This is the adjudication's own sizing ("the
deterministic coherence race harness" as ONE task, §9.5).

### Verification gates (in order, all offline)

1. Harness compiles with zero warnings: `cargo test -p ontoforge-storage
   --offline --no-run` — plus clippy later.
2. Fixture-control green: generation N applies, N+1 applies, direct-read
   assertions of width/binding difference, on SQLite. Evidence artifact.
3. `cargo test -p ontoforge-storage --offline` — full crate green including
   all new SQLite scenarios (R1, R3, S1, S3, S5, C2) AND the complete
   regression floor (restore/revoke/purge/decision D1–D6/sql_exit/
   scope_store/request_snapshot). Any pre-existing test failure = stop.
4. `cargo test --offline --locked -p ontoforge-storage --features embedded-pg
   --test browser_sessions -- --ignored --test-threads=1` — the full PG
   surface green: R2, R4, S2, S4, S6, C1 plus the entire existing PG floor
   (the B3H/task-1 invocation verbatim).
5. `cargo fmt --check -p ontoforge-storage` clean.
6. `cargo clippy -p ontoforge-storage --all-targets --offline -- -D warnings`
   — BOTH default features and `--features embedded-pg` (the B3H-02 lesson,
   carried in task 1's gates verbatim).
7. Regression tripwires: ontoforge-auth/-engine/-schema/-server test suites
   green — untouched crates; failures mean environmental attribution burden
   with three-part evidence per the task-1 precedent, never fix-forward.
8. **Independent review at B3H weight** (the adjudication §6.1 budgets it for
   both tasks): reviewer who did not write the edits reads the adjudication
   §3.2/§8/§9.4 and ADR-0033 decision 9/10 verbatim — not this plan's
   paraphrase — plus task 1's SUMMARY MEDIUM-1, and verifies:
   (a) every driven interleaving is genuinely deterministic where claimed —
       gate-entry proof precedes every commit-positioning step; no
       timing-dependent assertion exists anywhere (grep for `sleep`/`Duration
       ::from_millis` in assertion positions — the 100ms select-timeout
       pattern of request_snapshot is a blocking proof, acceptable; a sleep-
       then-assert is not);
   (b) outcome assertions are exact-member where the position pre-computes
       the member (S3/S4 exact full N; R1/R2 licensed-completion member-
       specific invariants) — set-membership-only assertions where the
       member is pre-computable are vacuity and fail review;
   (c) the mixed tuple assertion covers BOTH directions (wide×bound,
       narrow×unbound) and uses whole-scope equality;
   (d) clock-count audits match the pre-computed budgets per outcome (0/3/6
       discipline) — a mismatch means the retry protocol was bypassed or the
       test is wrong, either way not a pass;
   (e) terminal assertions present in every CR-2 scenario: revocation intact,
       revision exactly advanced per member, next decision denies;
   (f) CR-6/SQLite honesty note present in the SUMMARY and the asymmetry is
       mechanism-explained, not hidden;
   (g) zero production-code diff (git diff `crates/*/src` empty), exactly
       one wiring-line edit in existing test files;
   (h) no production observation hook introduced — all suspension is via the
       external clock seam;
   (i) every spawned task joins through the bounded join seam; no test can
       hang the suite (worst case: encoded timeout failure);
   (j) K=20 boundary-race sizing evaluated against the honesty argument in
       §3.3 — reviewer explicitly approves or demands resize.

## 8. The instrumentation boundary — explicit and hard

**This task is test-only. If any scenario above proves impossible to drive
deterministically against the seam as built, that is a design escalation to
surface to the owner — never a silent implementation.**

Specifically, the escalation triggers are:

- a needed suspension point inside the metadata-read sequence (P2 of §3.3)
  turns out to be required for confidence and unreachable through clock
  gating — the plan argues it is NOT needed (PG snapshot semantics + SQLite
  total serialization make all in-window positions equivalent); if the
  reviewer or executor refutes that argument, the correct response is an
  adjudication amendment, not a production instrumentation hook;
- the SET-LOCAL-snapshot question (§4.2, §9 UNVERIFIED) turns out to make
  CR-6's gap control unachievable within MAX_ATTEMPTS — same answer;
- any temptation to add a test-only feature-gated production hook — the B3H
  chain's discipline applies verbatim ("no production getter or pool hook is
  added", sql_exit.rs:1253, quoted in task 1's plan): the cost is a design
  conversation FIRST.

The executor records any such discovery in the SUMMARY as a blocking
escalation and stops; the harness does not ship partial coverage dressed as
complete.

## 9. UNVERIFIED items

- **Whether PostgreSQL's RR snapshot is fixed at `SET LOCAL` or at the first
  data statement** — documentation-level question the CR-6 design is
  explicitly structured to not depend on (§4.2 step 6: the final attempt is
  uncontended and trivially correct regardless). If a reviewer can cite the
  documentation answer, the clock-count budget in C1 can be tightened from
  ∈{3,6} to exact; until then the range is the honest assertion.
- **PostgreSQL `40001`-on-`FOR UPDATE`** remains asserted from documented
  semantics plus T6a composite evidence (carried from the adjudication §11
  and task 1 — CR-2's R4 now exercises exactly this step in isolation: the
  decision blocked at FOR UPDATE behind a committing revoker. R4's outcome
  IS the isolation evidence item the adjudication asked for; the SUMMARY
  must say so explicitly).
- **`RoleName`/`ActionTypeName` constructor shapes** (`try_from` idioms) —
  verified for ObjectTypeName/PropertyName via support/mod.rs:341; the role
  and action name constructors are assumed homologous, executor verifies at
  implementation time. No design dependency: worst case is constructor noise
  in fixture code.
- Everything else in this plan was verified against the cited code or
  documents during planning.

## Explicit non-goals

- **No production code changes** — any kind, any crate, including
  instrumentation, hooks, feature gates, or "just" a visibility widening.
- **No server wiring, no P-05 consumption** — the harness is store-level
  evidence only.
- **No modification of task-1 tests** — D1–D7 byte-identical; the wiring line
  in `tests/browser_sessions.rs` is the sole existing-file edit.
- **No timing-dependent assertions** — determinism or encoded timeout, nothing
  between.
- **No commit** — consistent with the chain.
- **No broken-reader control implementation** — vacuity is argued by exact-
  member assertions, clock budgets, and freshness brackets (§7), not by
  building a strawman.
- **No resize of MAX_ATTEMPTS or any seam constant** — the seam is the
  contract.

## Executor handoff notes

- Verify before starting: `git status crates/ontoforge-storage/src/` clean of
  NEW in-flight edits beyond the task-1 chain; `rg -n "decision_race"
  crates/` hits nothing yet.
- Strict order: harness module → fixture-control → CR-2 SQLite → CR-2 PG →
  CR-3 deterministic → CR-3 boundary → CR-6 → full gates → review. PG runs
  are slow (task-1 ledger: 256s for the PG surface) — budget accordingly;
  embedded-pg startup on a loaded machine takes minutes and is not a hang.
- The `println!("case ...")` static-label idiom is mandatory for member
  recording — the reviewer reads which member occurred from output evidence.
- SUMMARY must state: which member occurred in each licensed-set scenario on
  each backend; the exact clock counts observed vs budget; the CR-6/SQLite
  honesty note; the K=20 outcome distribution across runs (how many N vs
  N+1 — a distribution wildly skewed to one side is itself evidence worth
  recording); the reviewer's (a)–(j) dispositions itemized.
- Historical planning docs are immutable; never edit prior PLAN/SUMMARY
  files even where they describe pre-refactor state.
