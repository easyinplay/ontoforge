# 261201-dws: Phase 13 P-06 — Coherent-Read Adjudication (ADR 0033 decision 9)

Status: **design adjudication plus implementation outline** — no implementation
plan execution, no code edits, no test runs, no commits. Per scoping map P-06:
"This item is first a **design adjudication** (what composition satisfies
decision 9 — single-transaction read, guarded-touch invalidation, or another
approved shape), then its implementation." This document is the adjudication
and the implementation outline; the implementation itself is a follow-up
slice. Every claim about the current transaction structure was verified by
reading the code cited — transaction boundaries were located at their
`sqlx`/`pool` call sites, not inferred from doc comments.

## Inputs read before authoring this adjudication

- `.planning/adr/0033-persistent-browser-session-identity.md` — decision 9
  (lines 71–78) and decision 10 (lines 79–84) verbatim, plus the "accepted"
  status line and implementation gates.
- `.planning/quick/261130-gxf-phase-13-scope-production-activation-gat/PLAN.md`
  — P-06 statement (lines 218–240) and the scope-expansion warning (§5, lines
  547–552).
- `.planning/quick/261130-hmp-phase-13-p00-target-state-matrix-lock/PLAN.md` —
  M-16/M-17 (cookie-path authentication rows), D-01..D-04 (disabled-state
  owner locks), §8 citation index ("P-05 acceptance cites: M-16, M-17, D-01,
  D-02, D-03, D-04").
- `.planning/phases/13-admin-console-contract/13-01-CONTRACT.md` — §6.3
  (session store, lines 566–588) and §6.4 (request authentication & CSRF,
  lines 590–608).
- Code, read in full unless noted:
  - `crates/ontoforge-storage/src/request_snapshot.rs` (complete, 47 lines)
  - `crates/ontoforge-storage/src/browser_sessions/restore.rs` (complete)
  - `crates/ontoforge-storage/src/browser_sessions/mod.rs` (complete)
  - `crates/ontoforge-storage/src/browser_sessions/revoke.rs` (complete)
  - `crates/ontoforge-storage/src/browser_sessions/purge.rs` (complete)
  - `crates/ontoforge-storage/src/scope_store.rs` (complete)
  - `crates/ontoforge-storage/src/sql_exit.rs` (complete, incl. the embedded
    RR conformance test at lines 1186–1245)
  - `crates/ontoforge-storage/src/reload.rs` (complete)
  - `crates/ontoforge-storage/src/store.rs` (struct/lock/pool regions)
  - `crates/ontoforge-server/src/context.rs` (complete)
  - `crates/ontoforge-auth/src/scope/compile.rs` (`compile_scope` line 74,
    `for_principal` line 452 — verified synchronous, zero `.await` in file)
  - `crates/ontoforge-storage/migrations/{sqlite,postgres}/0003_scope.sql`,
    `0007_browser_sessions.sql`, `postgres/0001_definitions.sql`
  - `crates/ontoforge-storage/tests/request_snapshot.rs` (complete — the
    metadata-lock race harness)
  - `crates/ontoforge-storage/tests/browser_sessions/revoke/actors*.rs`
    (complete — the T6a GateClock/CountingClock race harness)
  - `crates/ontoforge-storage/tests/browser_sessions.rs` (test entry shape)

---

## 1. Decision 9, parsed precisely

### 1.1 Verbatim text

From `.planning/adr/0033-persistent-browser-session-identity.md` lines 71–78:

> 9. Every authorization decision loads the current session and principal enabled
>    state, local memberships, roles, bindings and applicable delegation constraints
>    from authoritative state. No cached positive authorization from login,
>    decrypted identity, or an earlier request. Local changes are effective at the
>    next authorization decision starting after the change commits.
>    The authoritative, coherent view must be established at or after decision start:
>    no older transaction snapshots, lagging replicas or independent reads combined
>    into a never-existent state. Do not ignore invalidation from a guarded touch.

Decision 10 (lines 79–84), the sibling constraint:

> 10. Revocation and idle updates use guarded storage transactions. Stale readers,
>     concurrent touches and reconnects cannot overwrite revocation or revive old
>     generations. Mutable storage revision is distinct from context-bound session
>     generation; idle touches do not silently change ciphertext context. SQLite
>     and PostgreSQL must satisfy the same public contract.
>     Already-started decisions are not claimed to be retroactively cancelled.

### 1.2 The four atomic requirements

Parsed into independent, separately testable obligations:

- **D9-R1 — Freshness.** "Local changes are effective at the next authorization
  decision starting after the change commits." A change whose commit
  happens-before a decision's start must be reflected in that decision.
  Equivalently: a decision may never consult a snapshot established *before*
  its own start. This is the force of "must be established **at or after**
  decision start" — the view's establishment time lower-bounds what the view
  contains, so anything committed before decision start is inside it.
- **D9-R2 — Single-instant coherence.** "No … independent reads combined into
  a never-existent state." The tuple (session state, principal enabled state,
  memberships, roles, bindings, delegation constraints) that a decision
  evaluates must be one that existed at some single committed instant —
  equivalently, the reads must be mutually consistent with one database
  commit order. A Frankenstein tuple assembled from different generations is
  prohibited even when every individual read was correct at its own instant.
- **D9-R3 — No cached positive authorization.** "No cached positive
  authorization from login, decrypted identity, or an earlier request." The
  decrypted snapshot supplies *identity evidence* (groups, attrs), never
  *authorization*; the scope compile input must come from the live read every
  time. This is a prohibition on a caching layer, not on the read composition
  itself.
- **D9-R4 — Guarded-touch invalidation respected.** "Do not ignore
  invalidation from a guarded touch." When the guarded write side of the
  session lifecycle (generation/revision guard, revision exhaustion, the
  `Conflict` retry protocol) invalidates a read attempt, the decision must
  not proceed on the invalidated data — the invalidation outcome (retry or
  denial) is authoritative.

Decision 10 contributes the tolerance that makes D9-R1 implementable:
"Already-started decisions are not claimed to be retroactively cancelled."
The contract is strictly one-directional — pre-start commits must be seen;
mid-decision commits may legitimately be invisible to the decision in flight.

### 1.3 Operational definitions used in the rest of this document

- **Decision start**: the invocation of the public authorization-decision
  seam for one request (in-process ordering point). Because neither backend
  exposes commit timestamps to readers, every freshness argument below is
  constructed from *operation ordering* (invocation → pool acquisition →
  `BEGIN` → first statement → commit), never from wall-clock comparison.
- **Decision window**: from decision start to the decision's completion
  (grant/deny answer computed).
- **Generation**: one committed `scope_apply` (or reload activation, or
  revocation, or disable) — an atomic unit of authoritative change. Note
  `scope_apply` already writes *all* role and binding changes in **one**
  commit (`scope_store.rs:453–481`), so roles+bindings generations are atomic
  at the writer; nothing the reader does can split a single apply. The
  coherence problem is purely about the reader mixing *across* generations
  or across *tables written by different writers*.

---

## 2. Verified current transaction topology

Every row verified at the transaction-construction call site. "Scope" in the
last column means what the transaction reads or writes.

| # | Transaction | Constructor (verified) | Isolation / locking | Reads / writes | Lifetime |
|---|---|---|---|---|---|
| T-α | `request_snapshot()` metadata read | `begin_definition_tx` → `begin_write` (`sql_exit.rs:63–79`): PG plain `BEGIN`, SQLite `BEGIN IMMEDIATE`; then `SET LOCAL lock_timeout` + `pg_advisory_xact_lock` (PG) / no-op (SQLite) (`reload.rs:186–201`) | **PG READ COMMITTED** — proven by the conformance control at `sql_exit.rs:1229–1243` (`SHOW transaction_isolation` = `read committed`, sees a mid-transaction commit). PG coherence across its several statements comes **only from the advisory lock** serializing it against `scope_apply`/`reload`, not from the isolation level | reads `of_def_state`/`of_def_version` + `of_role`/`of_role_binding` | **commits before compile** — module doc line 13: "with no live transaction"; `snapshot_lock_is_released_before_compile_or_network` proves a reload is not blocked by a completed snapshot |
| T-β | `restore_and_touch` | `begin_session_write` (`sql_exit.rs:857–869`): PG **`BEGIN ISOLATION LEVEL REPEATABLE READ`**, SQLite `BEGIN IMMEDIATE`; `FOR UPDATE` row lock on PG (`sql_exit.rs:962`), writer reservation on SQLite | PG RR: snapshot fixed at first statement; the conformance test (`sql_exit.rs:1186–1227`) proves a concurrent commit stays invisible inside the tx. Row lock held to commit | reads one `of_browser_session` row; guarded `UPDATE` of activity/idle/revision (`restore.rs:180–219`); crypto + validation inside the tx | one tx per attempt; ≤3 attempts on `Conflict` (`restore.rs:37–45`); commit uncertainty → `Unavailable` (line 99–101) |
| T-γ | `revoke_digest` / `revoke_cookie` | `begin_session_write`, same shape as T-β (`revoke.rs:59–75`) | as T-β | bounded metadata read + one guarded `UPDATE` | independent tx per attempt |
| T-δ | `scope_apply` | `begin_write` + advisory lock (`scope_store.rs:461`, `apply_in` line 510: `advisory_xact_lock`) | PG READ COMMITTED + advisory serialization; SQLite writer serialization | full-sync write of roles/bindings + audit append, **one commit** | single tx |
| T-ε | `compile_scope` / `for_principal` | — | — | **pure synchronous functions** (verified: `compile.rs:74`, `:452`; zero `.await` in the file) | in-process, no I/O |
| T-ζ | bearer `context::build` composition | — | — | JWKS authenticate (no store) → T-α → compile → `for_principal` (`context.rs:407–455`) | **two-phase: T-α commits, then compile** |

Supporting facts verified and relied on below:

- **Pool size is 5 on both backends** (`store.rs:208` SQLite, `store.rs:320`
  PG); every transaction pins one pool connection for its lifetime.
- **All tables involved live in the same schema neighborhood**: on PG every
  connection runs with `search_path = schema_sys` (`store.rs:302`), and
  migrations `0001`/`0003`/`0007` all execute under it — `of_def_state`,
  `of_def_version`, `of_user`, `of_role`, `of_role_binding`,
  `of_browser_session` are all system-schema tables, so a transaction spanning
  them crosses **no** schema or search-path barrier.
- **SQLite writer serialization is total**: a `BEGIN IMMEDIATE` transaction
  holds the write reservation for its entire lifetime; a concurrent writer
  cannot even begin (busy_timeout 5 s, `store.rs:44`). Therefore any SQLite
  transaction using `BEGIN IMMEDIATE` trivially reads one coherent generation:
  no writer can commit during it, and none is in flight when it starts.
- **`load_scope()` (public) does NOT take the advisory lock**
  (`scope_store.rs:420–425`): bare `begin_write` → `load_scope_in` → rollback.
  `load_scope_in(tx)` itself is `pub(crate)` (line 406) and reusable inside
  any transaction of this crate. `read_active_definition_in(tx)` is likewise
  `pub(crate)` (`sql_exit.rs:800`).
- **The bearer path never touches `of_user`** (D-03 verified in the matrix:
  `record_login` has zero production callers), and `of_user` today has exactly
  five columns — no `disabled_at` (`0003_scope.sql:8–14`).
- PostgreSQL RR semantics relied on: the transaction snapshot is fixed at the
  first statement, and a `SELECT … FOR UPDATE` (or `UPDATE`) that encounters
  a row modified after that snapshot fails with SQLSTATE `40001`, which
  `classify_sqlx` (`mod.rs:479–492`) already maps to `Conflict` — the existing
  retry loop then re-reads fresh. This is documented PostgreSQL behavior and
  is exactly what the T6a `RevokeFirst` race exercises end-to-end.

---

## 3. Threat model: what two independent reads actually allow

### 3.1 Freshness is *not* the gap — proof

Before constructing attacks, one non-result must be established precisely,
because the composition's design depends on it: **the freshness requirement
D9-R1 is already satisfied by any composition whose reads happen inside a
transaction begun after decision start, on both backends, even with no locks
at all.**

Proof by operation ordering. Decision start T₀ strictly precedes: seam
invocation → pool acquisition → `BEGIN` → first statement. On PostgreSQL RR
the snapshot is established at the first statement; on SQLite the write
reservation taken at `BEGIN IMMEDIATE` plus writer serialization gives a view
as of `BEGIN`. Both establishment points are strictly after T₀. Any change
committed before T₀ is therefore visible. A pre-decision-start revocation
**cannot be missed** by the current two-transaction shape either — and the
scoping map's example acceptance ("revocation committing inside the decision
window is never silently ignored by a completed decision that started after
it") is satisfied trivially, because a revocation inside the window whose
decision started *after the commit* is a contradiction; the meaningful cases
are enumerated in §8.

Corollary: any candidate whose selling point is freshness alone is solving a
non-problem. The live problem is **D9-R2 single-instant coherence**.

### 3.2 The concrete amplification: mixed-generation scope reads

The sharp, currently-constructible never-existent state:

1. Generation **N**: role `R` is **wide** (grants a dangerous action).
   Principal P is **not** bound to `R`. P has no access to the dangerous
   action — correctly.
2. The operator intentionally narrows `R` and then binds P to it, in one
   atomic `scope_apply` commit — generation **N+1**: `R` is narrow, P→`R`
   binding exists. At every committed instant, P either is unbound (N) or
   holds only the narrow role (N+1).
3. A decision reads **role definitions as of N** (wide `R`) and **bindings as
   of N+1** (P→`R`). The compiled result: **P holds the wide `R`** — a grant
   tuple that existed at no committed instant. Privilege amplification by
   construction, not by any writer error.

Is this mix reachable in real compositions?

- **Bearer path today (T-ζ): not reachable.** T-α holds the advisory lock for
  its whole lifetime (PG), so `scope_apply` cannot commit between its role
  read and its binding read; on SQLite writer serialization gives the same.
  The existing `request_snapshot` race tests prove exactly this
  (`snapshot_sqlite_never_mixes_definition_roles_bindings`: "roles and
  bindings must be one committed generation").
- **A naive cookie composition using `load_scope()`: reachable on PG.**
  `load_scope()` takes no advisory lock (verified §2) and PG READ COMMITTED
  re-snapshots every statement: roles read pre-commit at generation N,
  `scope_apply` commits between statements, bindings read post-commit at
  N+1. This is the single most important negative implementation constraint
  this adjudication produces: **whatever P-05 wires, it must not compose the
  authorization read out of lock-free READ COMMITTED statements** — and any
  candidate composition must be evaluated against this exact scenario.
- **The P-05 composition the scoping map anticipates** — `restore_and_touch`
  (T-β) followed by `request_snapshot` (T-α) — avoids *that* specific mix
  (T-α is internally lock-guarded) but still evaluates the tuple
  (session state as of T-β-snapshot, roles/bindings/defs as of T-α-snapshot,
  disabled-state whenever read) with the two snapshot instants unrelated.
  That is the literal text of the prohibition: "independent reads combined
  into a never-existent state".

### 3.3 Honest exploitability assessment of the cross-transaction tuple

Precision matters here in both directions. The cross-transaction tuple
(session@t₁, scope@t₂, t₁≠t₂) is a structural violation of the sentence, but
its *concrete exploitability today* is narrow, and the adjudication must say
why rather than overstate:

- Session validity inputs (revocation, deadlines) are **monotonic**: rows are
  never un-revoked, deadlines never extend retroactively, evidence identity
  content is immutable by construction (context-bound AEAD). A tuple mixing
  an older session state with newer scope state therefore mostly reproduces
  some real intermediate instant or fails safe.
- The frozen-groups × live-bindings interaction is **designed** staleness
  (ADR 0033 consequence: "Local group removal, role changes, principal
  disable and local revocation are live checks" — the liveness requirement
  attaches to the *local* state, while groups are deliberately evidence-frozen),
  not incoherence in the prohibited sense.
- Within-scope mixed-generation reads — the actually dangerous case of §3.2 —
  are already excluded in T-α by the advisory lock. The cross-*transaction*
  residue is what remains.

**But** three decisive facts keep this from being an argument for accepting
the two-transaction shape:

1. **D-01 lands the first real cross-table invariant this very phase.**
   `of_user.disabled_at` × session validity is a genuine cross-table
   authorization invariant with independent writers (break-glass SQL /
   Phase-14 surface versus session revocation). The monotonicity luck that
   currently saves the tuple is exactly the kind of incidental invariant that
   new features silently break — and decision 9's own enumeration
   ("**and applicable delegation constraints**") announces more writers whose
   invariants are unknown today. A composition that is correct only because
   today's cross-table invariant set happens to be nearly empty is a time
   bomb with the fuse already lit.
2. **The ADR sentence is categorical design law, and the ADR is accepted.**
   The composition P-05 would otherwise ship is precisely the prohibited
   shape. Reinterpreting an accepted ADR is not within this adjudication's
   authority; the adjudication question is *which composition complies*, not
   whether compliance is needed.
3. **Compliance cost is modest and mostly additive** (§6) — there is no
   cost-pressure justification for a non-complying shape.

### 3.4 Multi-step incident response

The operator-facing scenario that makes the requirement concrete:

1. Incident: principal P's browser is compromised. Operator runs two
   independent actions — set `disabled_at` on P's `of_user` row (break-glass
   SQL per D-02), and revoke P's session(s).
2. These are separate commits by separate writers. Between them, states exist
   that never represent "secure" or "insecure" cleanly — and that is fine,
   decision 10 tolerates in-flight decisions.
3. The requirement that matters: **every decision starting after both commits
   must evaluate exactly the post-incident state** — disabled and revoked.
   §3.1's proof shows freshness covers this even today *for each individual
   read*; what single-instant coherence adds is that no decision ever
   evaluates, e.g., (session valid @ t₁) with (bindings already scrubbed @ t₂)
   as one input tuple. Under monotonic revocation the security outcome of
   such mixes currently fails safe — but the ADR prohibits the shape itself,
   and (per §3.3) the safety of the shape today is accidental, not designed.

---

## 4. Candidate compositions

### 4.1 Option (a): single-transaction coherent decision read

**Shape.** One composed public seam (working name `session_decision`) that
performs, inside **one** session-write transaction:

1. `begin_session_write` (PG `REPEATABLE READ` / SQLite `BEGIN IMMEDIATE`) +
   lock timeout — same constructor as today.
2. `SELECT … FOR UPDATE` the session row (the existing bounded load
   `load_session_for_update`).
3. Revocation/parse/validation + AEAD restore, preserving **exactly** the
   existing clock-ordering protocol (`restore.rs:122–175`: `now1` read fresh
   after the row lock and after every definitive denial, immediately before
   the typed restore).
4. Read the principal's `of_user` row (`disabled_at`) in the same tx.
5. Read the active definition (`read_active_definition_in` — already
   `pub(crate)`, tx-generic) in the same tx.
6. Read roles + bindings (`load_scope_in` — already `pub(crate)`,
   tx-generic) in the same tx.
7. Compute and apply the guarded touch `UPDATE` (existing `touch_row`
   logic unchanged), then `now2` ordering exactly as today.
8. Commit; uncertainty → `Unavailable`; post-commit fresh-clock recheck
   (`now3`) exactly as today.
9. Return (evidence, `Arc<ActiveDefinition>`, `ScopeSet`, disabled flag).
   `compile_scope` + `for_principal` then run **after commit** — they are
   pure synchronous functions of the coherently-read inputs (verified §2
   T-ε), so post-commit compilation loses nothing and keeps the transaction
   short.

**Why it satisfies decision 9.** On PG the RR snapshot makes every read in
steps 2–6 one single-instant view established after decision start (D9-R1,
D9-R2). On SQLite, `BEGIN IMMEDIATE` writer serialization gives the same
single-instant property (§2). No cached positive authorization is involved —
the inputs flow fresh into compile every request (D9-R3). The guarded
touch/revoke machinery is literally the same code inside the same transaction
shape as today, so invalidation semantics are preserved, not merely
respected (D9-R4).

**No advisory lock — deliberate.** Under PG RR the lock buys no coherence
(the snapshot already provides it) and no correctness; taking it would
introduce lock-order inversion risk against `scope_apply`/`reload` (which
take the advisory lock first) for zero benefit. Deadlock analysis without it:
the decision transaction acquires exactly one lock class beyond its snapshot
— the session row lock. Scope/definition reads are plain snapshot reads
taking no row locks; scope writers never touch session rows; revokers touch
only session rows in digest order one row at a time. No lock-ordering cycle
is constructible. SQLite serializes writers totally. Verified against the
locking inventory in §2.

**Interaction with PG RR serialization failures.** The session row is the
only row both read-locked and written; a concurrent revoke/touch already
produces `40001 → Conflict → retry` today (`classify_sqlx`), and the retry
re-establishes a fresh snapshot — which is exactly correct behavior, never a
stale reuse. Metadata tables are read without row locks, so `scope_apply`
concurrent with a decision causes no serialization failure at all: its commit
is either fully before or fully after the snapshot.

**Cost-in-architecture.** Low-to-moderate, and one verified fact cuts it
substantially: `load_scope_in` and `read_active_definition_in` are already
`pub(crate)` and tx-generic — **no new metadata read seams are needed**. The
genuinely new surface is: the composition module itself, the `of_user`
bounded read helper, migration `0008` (the `disabled_at` column), the output
type, and the test harness. The security-critical core (clock-ordering
protocol in `locked_inner`/`touch_row`) must be refactored so the same logic
serves both `restore_and_touch` and the composed seam **without
duplication** — duplicated clock protocol would be worse than the problem
being solved.

**Parity.** Both backends give single-instant semantics natively (PG RR /
SQLite IMMEDIATE) — this is precisely why `begin_session_write` already
exists in this exact shape; the option inherits the store's solved parity
problem rather than creating a new one.

**Contention.** The session row lock is held for the additional duration of
three small system-table scans — microseconds-to-low-milliseconds for
control-plane-sized tables (the same scans T-α already performs per request
today at no measured cost). Pool pressure unchanged: still one connection per
decision, pool of 5. Compile outside the transaction keeps the lock window
minimal.

**Bearer-path effect.** Zero — the option is additive; `context::build` and
`request_snapshot` are untouched. (See §7 for the bearer-side D-03 note.)

### 4.2 Option (b): guarded-touch invalidation revalidation

**Shape sketched.** Keep independent reads, but have the touch/commit path
re-validate a coherence witness — e.g., re-read revocation or some marker
after the scope read and deny if it moved.

**Analysis.** Three independent defects, each sufficient:

1. **It solves the non-problem and misses the real one.** Revocation
   freshness is already guaranteed without any witness (§3.1 proof). What the
   witness cannot cover is the actual prohibited shape: scope-generation
   mixing and cross-table tuple mixing. No post-hoc re-read of the session
   row says anything about whether the roles read and the bindings read came
   from one generation.
2. **No usable witness exists.** `of_admin_audit.seq` covers only
   `scope_apply`, not definition switches, revocations, disables or future
   delegation writers. A decision reading witness W₁=seq before and W₂=seq
   after still knows nothing about tables the seq doesn't version — and
   doesn't even bound *when* the data reads happened relative to the
   seq-valued commits, because the reads and the witness reads are themselves
   independent transactions.
3. **Even a perfect witness only detects; it cannot establish.** Detecting
   movement forces retry or denial — a liveness cost and a new false-denial
   surface under active administration — and retry loops built on
   multi-transaction detection have no termination argument under continuous
   writer traffic. Single-transaction RR needs no detection because the
   inconsistency is impossible, not caught.

Verdict: **rejected** — does not satisfy the sentence even in its strongest
form, at strictly positive complexity.

### 4.3 Option (c): version/generation-stamped cross-checks

**Shape sketched.** Add a global `of_authz_generation` counter; every
writer (`scope_apply`, reload activation, revoke, disable, future
delegation) bumps it inside its write transaction; readers bracket their
read sets with counter reads and retry on mismatch.

**Analysis.** Theoretically sound optimistic concurrency, and rejected on
cost-domination grounds:

- **Writer-side blast radius.** Every authorization-relevant writer must be
  *modified* — including `scope_apply` and the reload/publish path, the two
  most correctness-critical write paths in the store, both already
  evidence-covered. Option (a) touches **readers only**.
- **Discipline-critical invariant forever.** Every future writer (delegation,
  Phase-14 management surface) must remember the bump, in exactly the right
  transaction. A forgotten bump is a silent coherence hole — precisely the
  failure mode decision 9 exists to preclude, reintroduced as a permanent
  process tax.
- **Retry storms.** Under active administration (exactly when correctness
  matters — incident response) reader retry rates rise; termination is
  probabilistic.
- **Dominated.** Any correctness (c) achieves, (a) achieves by construction
  with strictly smaller blast radius and no new invariant to maintain.

Verdict: **rejected** — strictly dominated by (a).

### 4.4 Option (d): accept-and-bound the incoherence window

**Analysis.** Honest version: document that revocation freshness is already
guaranteed (true — §3.1), that cross-table exploitability is currently narrow
(true — §3.3), and ship the two-transaction composition with a bounded-window
justification. Rejected on three grounds: it requires reinterpreting an
**accepted** ADR, which this adjudication has no authority to do — the
rational move if one believed the ADR wrong would be a new ADR amendment
proposal to the owner, not silent reinterpretation inside a quick task; its
safety argument is exactly the accidental-invariant time bomb of §3.3; and
D-01/delegation are already queued to invalidate the argument within this
milestone. Verdict: **rejected** — the §3.3 narrowness assessment is recorded
as context for prioritization honesty, never as a decision basis.

### 4.5 Comparison matrix

| Criterion | (a) single-transaction | (b) touch revalidation | (c) generation stamps | (d) accept-and-bound |
|---|---|---|---|---|
| D9-R1 freshness | yes (by construction) | yes (already true anyway) | yes | yes (already true anyway) |
| D9-R2 single-instant | **yes, both backends** | **no** | yes, if every writer complies forever | **no** |
| D9-R4 guarded-touch respect | preserved in-tx | n/a (adds nothing) | orthogonal | unchanged |
| Writer-path modifications | **none** | none | **all writers** | none |
| New permanent invariants | none | witness discipline | bump discipline, forever | none |
| SQLite/PG parity | native (inherits `begin_session_write`) | divergent witness semantics | implementable twice | divergent risk |
| Deadlock/serialization risk | no cycle constructible (§4.1) | low | retry storms | none |
| Bearer path effect | zero | zero | zero | zero |
| Implementation cost | moderate, additive, mostly reader-side | low but useless | high | zero but non-compliant |

---

## 5. Adjudication: the recommended shape

**Adjudicated: option (a) — extend the existing session-restore transaction
into a single coherent authorization-decision transaction.** In one
session-write transaction (PG `REPEATABLE READ` / SQLite `BEGIN IMMEDIATE`,
the constructor that already exists), the decision: row-locks and validates
the session exactly as `restore_and_touch` does today with its clock-ordering
protocol unchanged; reads the principal's `of_user.disabled_at`, the active
definition, and the roles+bindings through the **already-existing**
`pub(crate)` tx-generic seams; applies the guarded touch; commits; compiles
scope after commit from the coherently read inputs. No advisory lock is taken
(no coherence benefit under RR/IMMEDIATE, inversion risk avoided); no writer
path is modified; the bearer path is byte-identical before and after. The
result is a decision whose entire authoritative input tuple existed at one
committed instant established after decision start — D9-R1/R2 by
construction, D9-R3 by the fresh compile, D9-R4 by inheritance of the guarded
machinery rather than re-implementation of it.

The shape deliberately does **not**: change `restore_and_touch`'s public
contract or its evidence base (E-04); change any writer; introduce any
generation counter or witness mechanism; alter compile timing semantics
(compile remains post-transaction exactly as in the bearer path); or make
any claim about retroactive cancellation of already-started decisions
(decision 10's tolerance stands).

---

## 6. Honest scope-cost assessment

The scoping map warned this is "the item most likely to expand scope". The
adjudicated shape bounds the expansion as follows — stated as cost, not
minimized:

1. **The composition module is in the highest-review-burden code region of
   the project.** The clock-ordering protocol (`now1` after row lock and
   definitive denials; `now2` before mutation; `now3` post-commit) is
   security-critical and must be **refactored for reuse without
   duplication** — the metadata reads insert into the middle of it. This is
   delicate surgery in the exact module family (B3H chain: six T-reviews plus
   multiple independent second opinions) that has historically consumed the
   most review iterations per line in the project. Budget: **one quick task
   for the storage seam + unit/parity tests, one quick task for the
   deterministic coherence race harness**, each with review weight
   comparable to a B3H slice — not a single quick task total.
2. **The verified cost reducers**: no new metadata read seams (`load_scope_in`,
   `read_active_definition_in` already `pub(crate)`); no writer changes; no
   advisory-lock design work; migration `0008` is one additive nullable
   column in two small dialect files (the project's standard `sqlx::migrate!`
   additive idiom, not the edit-table repair idiom — those migrations run at
   `EditStore::open`); no deadlock-analysis novelty (no cycle constructible).
3. **The test harness is the real cost center** (§9.4): coherence is a
   negative-space property — you cannot test "two reads are coherent"
   directly, only that specific incoherent outcomes never occur under driven
   interleavings. The project already owns both halves of the needed harness
   technology (T6a GateClock actors; `request_snapshot` metadata-lock holds),
   but combining them across the new seam on two backends is new work,
   roughly doubling the scenario matrix.
4. **Not in this cost**: server wiring, `AUTH_AMBIGUOUS` mapping,
   enforcement-point behavior, login-issuance enforcement — all P-05/P-03
   scope. P-06 delivers the store-level seam and its evidence only.

Net assessment: the implementation is **2 quick tasks plus review weight**,
serial before P-05's integration work. This matches the scoping map's
estimate (P-06 within Slice B's 3–4 quick tasks) and does not justify the
larger expansions feared in §5 of the map — because the adjudicated shape
reuses the transaction constructor and the read seams that already exist.
The expansion risk would materialize only if option (c) or an
advisory-lock-extended variant were chosen; both are rejected here on the
record.

---

## 7. Interaction with D-01's disabled check

D-01 requires `disabled_at` enforcement at three points; the per-request
session-enforcement point (D-01 point 3) must join the coherent composition.
Verified interaction:

1. **The adjudicated seam covers it by construction**: the `of_user` read is
   step 4 of the same transaction — the disable flag and the session/scope
   state are one instant. A disable committing before decision start is
   effective at that decision (401 per D-01), not at some later one — this is
   exactly the "principal enabled state … at or after decision start"
   requirement decision 9 states first in its enumeration.
2. **Absent-row semantics must be locked before implementation**: today
   `record_login` has zero production callers (D-03 verification), so
   `of_user` rows may not exist at all. Absence must read as **not disabled**
   — the flag only ever denies; treating absence as disabled would deny every
   session of every principal in a deployment where issuance-side
   `record_login` wiring is absent, a self-inflicted outage. This is a
   one-line semantic the implementation must state and test.
3. **D-04 consequence**: per-request piecemeal cascade (each session dies on
   next use) is *strengthened* by coherent composition — the death is
   evaluated against one instant rather than assembled from two.
4. **Bearer conditional (D-03) noted, not adjudicated here**: if P-05 wires
   bearer→`of_user` mapping, the correct shape is already available — the
   bearer path's `request_snapshot` is *itself a single transaction*, so
   adding the `of_user` read inside it is coherent by the same argument at
   trivial cost. The cookie path was the only structurally incoherent one.
   P-06 records this so P-05 cannot claim the question was unexamined; the
   wiring decision itself remains P-05's design point per the matrix.
5. **Login-issuance enforcement (D-01 point 2, 403 `LOGIN_DENIED`) is P-03/P-05
   scope** — the issuance path, not the decision path. No interaction with
   this adjudication beyond the shared column.

---

## 8. What P-05's acceptance may cite — testable requirements

Stated as independently testable requirements, numbered for citation. "Deny"
means the storage-level denial (`InvalidSession`/`Unavailable` propagation),
which P-05 maps to `401 UNAUTHENTICATED` per M-16/D-01.

- **CR-1 (fresh revocation).** A revocation whose commit happens-before a
  decision's start ⇒ that decision denies the session. Test: revoke; then
  invoke the decision seam; assert denial. Both backends.
- **CR-2 (mid-window revocation).** A revocation committing *inside* the
  decision window — after decision start — either (i) denies that decision
  (via the `FOR UPDATE`/`40001`/`Conflict`/retry path or the row lock
  ordering), or (ii) the decision completes on the pre-revocation snapshot,
  which is licensed by decision 10 — **and** the revocation is never
  overwritten or revived: the row's post-test state shows the revocation
  marker intact and a strictly advanced revision, and the *next* decision
  denies. What is prohibited in all cases: a completed decision that started
  *after* the revocation commit returning success. Test: T6a-style gated
  first actor + timed revoke; assert outcome ∈ {deny, licensed-completion}
  plus terminal row state.
- **CR-3 (single-generation scope).** Under a driven `scope_apply` interleaving
  (externally held advisory lock on PG / writer serialization control on
  SQLite — the `request_snapshot.rs` harness pattern), every completed
  decision compiles roles+bindings+definition from exactly one generation:
  outcomes ∈ {full generation N, full generation N+1, denial,
  Conflict-retry}; the mixed tuple of §3.2 (wide-R × new-binding) **never**
  occurs. This is the central never-existent-state test.
- **CR-4 (fresh disable).** A `disabled_at` write (direct SQL — the D-02
  break-glass path) committing before decision start ⇒ denial at that
  decision. Plus the absent-row case: a principal with no `of_user` row is
  **not** denied by the disabled check.
- **CR-5 (single-transaction structure).** Instrumentation/adapter evidence
  that all authorization-state reads of one decision execute inside one
  transaction: extension of the existing RR conformance pattern
  (`sql_exit.rs:1186`) — on PG, one backend PID, `SHOW transaction_isolation`
  = `repeatable read` for the decision tx, and an external commit during the
  open decision transaction provably invisible to all of its reads (session
  row, `of_user`, roles, bindings, definition alike); on SQLite, writer
  exclusion for the tx duration.
- **CR-6 (retry freshness).** Every `Conflict` retry re-establishes a new
  snapshot — a commit landing between attempts is visible to the retry.
  Test: force `Conflict` (concurrent touch), interleave a scope/disable
  commit before the retry, assert the retry's decision reflects it.
- **CR-7 (guarded-touch regression floor).** The full E-04 surface —
  restore/revoke/purge/reopen contracts, T6a actor orders, clock-ordering
  regressions — passes unchanged against `restore_and_touch`; the composed
  seam shares but does not alter the guarded machinery.
- **CR-8 (parity).** CR-1..CR-6 run on SQLite and embedded PostgreSQL with
  identical public outcomes (ADR 0033 decision 10's parity clause), PG behind
  the existing `embedded-pg` feature gate with no network fetches.

---

## 9. Implementation outline

### 9.1 Modules and seams

| Change | Where | Shape |
|---|---|---|
| New composition module | `crates/ontoforge-storage/src/browser_sessions/decision.rs` (new) | Public seam `session_decision(cookie) -> Result<SessionDecision, SessionStoreError>` on `BrowserSessionEvidenceStore`; error variants reuse the existing closed taxonomy — metadata read failures map to `Unavailable` (never a distinct oracle, matching the facade discipline of `map_restore_error`) |
| Refactor, no duplication | `browser_sessions/restore.rs` internals | Extract the row-lock → validate → decrypt → touch sequence into a `pub(crate)` tx-scoped helper usable by both `restore_and_touch` (contract unchanged) and the decision seam. The clock-ordering protocol exists exactly once |
| Reuse, zero new seams | `scope_store::load_scope_in` (`pub(crate)`, line 406), `sql_exit::read_active_definition_in` (`pub(crate)`, line 800) | Called inside the decision transaction |
| New bounded read helper | `scope_store.rs` or decision module | `of_user` projection for `disabled_at` by `principal_id`, in-tx; absent row → not disabled |
| Output type | decision module | evidence + `Arc<ActiveDefinition>` + `ScopeSet` + disabled flag; no credential material beyond what restore already returns |
| Server wiring | `crates/ontoforge-server/src/context.rs` | **P-05 scope, not P-06** — outlined here only: cookie path replaces the restore+snapshot pair with one `session_decision` call, then compiles post-commit |

### 9.2 Migration

`migrations/sqlite/0008_user_disabled.sql` and
`migrations/postgres/0008_user_disabled.sql`: `ALTER TABLE of_user ADD COLUMN
disabled_at TEXT NULL` / `timestamptz NULL` matching the existing timestamp
idiom of `created_at`/`last_login_at`. Additive, nullable, no backfill (NULL
= active). Runs at `EditStore::open` through the existing `sqlx::migrate!`
invocations. Owned by D-01 but naturally lands with this slice since the
composed read is its first consumer — flagged so the slice owner sequences it
first inside the implementation task.

### 9.3 Isolation and lock-ordering record

- PG: RR snapshot; session row lock the only row lock; metadata reads
  lock-free; no advisory lock — no ordering cycle constructible against
  `scope_apply`/`reload` (advisory-first writers) because the decision never
  takes the advisory lock at all.
- SQLite: `BEGIN IMMEDIATE` writer reservation for the tx duration; total
  writer serialization; coherence native.
- Transaction duration increase: three control-plane table scans inside the
  row-lock window — same scans the bearer path already performs per request.
  Compile post-commit keeps crypto/CPU out of the lock window beyond what
  restore already pays today.
- Pool: one connection per decision; pools of 5; a decision under retry uses
  one connection per attempt sequentially, never nested.

### 9.4 Coherence test harness design

Coherence is negative-space: the harness drives interleavings and asserts
outcomes ∈ licensed set. Reuse-verified components:

- **GateClock/CountingClock injection** through the public `SessionClock`
  seam (T6a pattern in `tests/browser_sessions/revoke/actors_clock.rs`) —
  freezes the decision mid-transaction deterministically.
- **Externally held locks** (the `tests/request_snapshot.rs` pattern):
  advisory-lock hold on PG / `BEGIN IMMEDIATE` hold on SQLite through a side
  pool, with poll-once-Pending observation proving the decision waits, then
  ordered release.
- **pg_stat_activity Lock-waiting observation** on PG (`actors_pg.rs`
  pattern) for lock-ordering claims; single-poll Pending on SQLite.
- Scenario matrix: revoke-during-decision (CR-2), scope_apply-during-decision
  (CR-3), disable-during-decision (CR-4), forced-conflict retry (CR-6) —
  each × {SQLite, embedded-PG}. Entry point added to
  `tests/browser_sessions.rs` alongside the existing restore/revoke/purge
  modules.

### 9.5 Slicing estimate

- **Task 1**: migration 0008 + refactor restore internals + decision seam +
  unit/parity tests (CR-1, CR-4, CR-5, CR-7 floor re-run).
- **Task 2**: deterministic race harness + scenario matrix (CR-2, CR-3, CR-6,
  CR-8 matrix completion).
- Review weight per §6 item 1 applies to both. P-05's wiring consumes the
  seam after both land.

---

## 10. Non-goals and rejected-on-record items

- No server wiring, no `AUTH_AMBIGUOUS`, no enforcement-point behavior —
  P-05/P-03 scope.
- No re-adjudication of decision 9 itself; the ADR is accepted law.
- No generation-counter/witness mechanisms (rejected §4.2/§4.3) and no
  reinterpretation of the ADR as accept-and-bound (rejected §4.4) — recorded
  here so the rejection rationale survives contact with future cost pressure.
- No changes to `restore_and_touch`'s public contract, evidence base, or
  clock-ordering semantics — the refactor is extraction, not modification.
- No bearer-path changes; the D-03 conditional remains P-05's design point
  with §7 item 4 as its recorded input.
- No claim about retroactive cancellation of in-flight decisions
  (decision 10 stands unchanged).

## 11. UNVERIFIED items

- **PostgreSQL `SELECT … FOR UPDATE` under RR raising `40001` on a
  post-snapshot modification** is asserted from documented PostgreSQL
  semantics and is consistent with the T6a `RevokeFirst` outcome (the second
  restore denies after the first revoke commits) — but no existing test
  isolates the `40001`-on-`FOR UPDATE` step itself. CR-5/CR-2 harness work
  should make this step explicit rather than rely on the composite outcome.
- All other claims in this document were verified against the cited code or
  documents. In particular, verified by direct inspection rather than
  inference: `begin_write` is READ COMMITTED on PG (conformance control),
  `begin_session_write` is REPEATABLE READ on PG (conformance test), the
  advisory lock is absent from `load_scope()`, `compile_scope`/`for_principal`
  are synchronous, `load_scope_in`/`read_active_definition_in` are
  `pub(crate)` and tx-generic, pools are sized 5, all six relevant tables
  share the `schema_sys` search path on PG, and `of_user` has no
  `disabled_at` column today.
