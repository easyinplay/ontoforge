---
status: complete
completed: 2026-12-02
---

# 261201-phq — P-06 task1: migration 0008 + restore refactor + decision seam

## Outcome

Accepted after B3H-weight independent review (APPROVE, all protocol items
verified, no blocking findings). The coherent authorization-decision storage
seam exists with full SQLite+PG evidence. P-05's storage prerequisite is ready.

## Delivered

- Migration 0008 both backends: nullable `of_user.disabled_at` (SQLite TEXT /
  PG timestamptz, matching created_at idiom). Additive, no backfill, NULL =
  active.
- `session_decision` seam on `BrowserSessionEvidenceStore`: one transaction
  (PG REPEATABLE READ / SQLite BEGIN IMMEDIATE) reading session row (locked),
  `of_user.disabled_at`, active definition, roles+bindings as ONE committed
  instant; guarded touch applied exactly as restore; compile stays with the
  caller post-commit. Reports `principal_disabled`, never denies (D3 semantics
  verified). Absent `of_user` row = not disabled, tested both directions.
- Restore refactor: clock protocol (now1/now2/now3) exists exactly once in the
  crate — verified by grep-level review evidence; `restore_and_touch` public
  behavior unchanged (unmodified sensitive Seq-clock suite green).
- `read_disabled_in` in scope_store: plain snapshot read, no row lock,
  exhaustive cell-shape match, absent-row/NULL-row both false.

## Evidence

- `.tmp-261201-phq/LEDGER.md` — honestly reconstructed ledger.
- SQLite suite 285/285 (21 binaries), PG parity 41/41 including D5 RR
  coherence evidence and D7 parity loop, fmt/clippy clean both feature sets,
  tripwires green (engine trino_resilience failure environmentally attributed
  with three-part evidence: zero edits, isolated passes, load sensitivity —
  reviewer confirmed valid attribution not fix-forward).
- D5 mixed-generation assertion assessed meaningful, not vacuous: it
  distinguishes correct RR behavior from READ COMMITTED and from the old
  two-transaction shape.

## Reviewer observations (non-blocking, carried forward)

- MEDIUM-1: D5 proves single-transaction coherence structurally; the driven
  cross-table interleaving negative space is task 2's CR-3 by design.
- MEDIUM-2: test fixture NULL-insert style asymmetry (no CAST) — cosmetic only.
- LOW-1: D5's empty-scope sentinel depends on aviation fixture being non-empty
  — test fixture brittleness, no production impact.

## Executor deviations (recorded)

- green1a/green1c artifact filenames misleading (intermediate failure content);
  honest final evidence regenerated — reviewer noted as positive.
- SCOPE-07 ownership discipline fired mid-task on decision.rs docs mentioning
  table names; reworded to "principal record" — the discipline working as
  intended.

## Boundaries held

8 inventory files only. No server wiring, no compile in seam, no advisory
lock, no generation counter, no enforcement semantics in the seam, no commits.

## Next

Task 2: deterministic coherence race harness (CR-2/CR-3/CR-6) — the negative
space evidence this task explicitly deferred.
