---
status: complete
completed: 2026-12-01
---

# 261201-dws — P-06 coherent-read adjudication (ADR 0033 decision 9)

## Outcome

Owner approved the adjudicated shape 2026-12-01. Implementation proceeds as
follow-up slices per the outline.

## Adjudicated shape

Option (a): extend the existing session-restore transaction into a single
coherent authorization-decision transaction. Inside one session-write
transaction (PG REPEATABLE READ / SQLite BEGIN IMMEDIATE — the existing
`begin_session_write` constructor), the decision: row-locks and validates the
session with restore's exact clock-ordering protocol; reads
`of_user.disabled_at`, the active definition, and roles+bindings through the
already-`pub(crate)` tx-generic seams; applies the guarded touch; commits;
compiles post-commit. No advisory lock (no coherence benefit under
RR/IMMEDIATE, inversion risk avoided), no writer-path modification, bearer
path byte-identical.

## Key adjudication findings

- Freshness (D9-R1) is a non-problem: any transaction begun after decision
  start satisfies it by operation ordering. The real gap is D9-R2
  single-instant coherence.
- Sharpest current attack surface: mixed-generation scope reads (wide role at
  gen N × new binding at gen N+1 = a grant tuple that never existed). Bearer
  path is immune via advisory lock; lock-free `load_scope()` composition on PG
  READ COMMITTED is not — P-05 must not compose that way.
- Cross-transaction tuple exploitability today is narrow (monotonicity luck)
  but accidental, not designed; D-01 lands the first real cross-table
  invariant this very phase.
- Option (b) solves the wrong problem; (c) strictly dominated (all-writer
  blast radius, permanent bump discipline); (d) would reinterpret an accepted
  ADR beyond this adjudication's authority.

## Cost assessment (honest)

2 quick tasks plus B3H-comparable review weight: task 1 = migration 0008 +
restore internal refactor (no clock-protocol duplication) + decision seam +
unit/parity tests; task 2 = deterministic coherence race harness (CR-2/CR-3/CR-6
scenario matrix × both backends). Bounded because existing constructor and
read seams are reused.

## P-05-citable requirements

CR-1..CR-8 in the adjudication document §8: fresh revocation, mid-window
revocation, single-generation scope, fresh disable (+ absent-row = not
disabled), single-transaction structure, retry freshness, E-04 regression
floor, SQLite/PG parity.

## Locked semantics for implementation

- Absent `of_user` row = NOT disabled (otherwise every session self-denies
  given record_login has no production callers yet).
- Bearer-side disabled wiring (D-03): if added, coherent trivially inside
  request_snapshot's existing single transaction — recorded, not adjudicated.
- Compile stays post-commit; no retroactive cancellation claims (decision 10).
