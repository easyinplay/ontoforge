---
status: complete
completed: 2026-12-02
---

# 261202-l5t — P-06 task2: deterministic coherence race harness (CR-2/CR-3/CR-6)

## Outcome

Accepted after B3H-weight independent review (APPROVE, checklist a–j all pass,
no blocking findings). The coherent-read evidence chain for ADR 0033 decision 9
is now complete. P-06 is done; P-05's storage prerequisites are fully closed.

## Evidence delivered

**CR-2 (mid-window revocation)** — R1–R4 both backends. Exact members: forward
interleavings `licensed_completion` (rev11), reverse `deny_invalid_session`
(rev10). Deny path decision clock reads exactly 0 as pre-computed. Terminal
invariants in every scenario: revocation intact `Some(1002)`, exact revision
per member, next decision denies. R4 exercises `40001`-on-`FOR UPDATE` in
isolation — the adjudication §11 outstanding isolation evidence item, confirmed.

**CR-3 (single-generation scope)** — wide-role-narrowing fixture constructed
literally per adjudication §3.2. Deterministic positions: P0 exact `generation_n1`,
P1 in-window exact `generation_n` + terminal `generation_n1`. The mixed tuple
(wide-R×binding or narrow-R×unbound) NEVER occurred in any run on either
backend. Boundary race K=20: SQLite distribution varied across runs (18/2, 20/0,
19/1, 20/0, 20/0 — variance confirms genuine race); PG consistently 20/0 — the
skew is mechanical (decision snapshot fixes near-instantly, writer needs
multi-step commit), recorded per plan, and does not weaken the contrapositive
regression argument: a broken lock-free implementation would straddle regardless
of which licensed member resolves. N+1 freshness independently proven
deterministically by the P0 bracket, so no path unexercised.

**CR-6 (retry freshness)** — C1/PG: touch-forced conflict, interleave landed
while attempt-1 blocked behind the toucher's row lock (refined shape,
coordinator-approved — strictly more deterministic than the plan's T2 cascade,
eliminating FIFO assumptions). Retry reflects both interleaved commits
(disabled=true, scope=full N+1); clock reads exactly 3 — failed attempts die
at FOR UPDATE before now1 (0 reads), completing attempt reads the full
protocol; count proves re-execution, not cached state. C2/SQLite below.

## CR-6/SQLite honesty note (required by plan)

**The forced-conflict shape is PG-only by mechanism; parity is asymmetric BY
MECHANISM.** No `40001` or row-level lock exists on SQLite — the
`BEGIN IMMEDIATE` writer reservation serializes writers totally, so a
`Conflict` cannot be manufactured through touch-forcing (optimistic guard
cannot fire under the reservation; revision exhaustion is terminal). No clean
conflict source exists, and manufacturing one via triggers/corruption was
rejected as test-infrastructure fiction that proves nothing about the seam.
C2 implements the weaker-but-meaningful shape: the same composition attempted
(gated toucher + decision observed Pending with 0 reads — blocking observable
identical to PG), interleave pre-committed, first attempt succeeds reflecting
it, exactly 3 clock reads proving no retry entered. CR-8's "identical public
outcomes" applies to outcomes, not internal retry count. The retry path's
backend-agnostic seam code is exercised on PG; SQLite's total serialization
makes it unreachable by construction — this is a property of the backend, not
a coverage gap in the harness.

## Test counts

SQLite full storage suite 291/291 (21 binaries, browser_sessions 85/85
including 6 new). PG full surface 44/44 in-suite at 258.78s using the B3H
idiom. fmt/clippy clean both feature compilations. Tripwires auth 389/389,
schema 334/334, server-lib 96/96. Engine single failure in high-load window
environmentally attributed with three-part evidence (zero edits, isolated
passes, load sensitivity) — consistent with the known machine-load
interference pattern, not a regression.

## Key deviations (reviewer-verified correct)

1. CR-6 refined deterministic shape (see above) — coordinator-approved
   simplification; clock budget tightened to exactly 3 with correct mechanical
   reasoning (conflicts only occur at FOR UPDATE before now1 because once the
   row lock is held no other writer can modify the row).
2. `cr3_pg_scenarios` initial deadlock root-caused to single-threaded tokio
   runtime: GateClock's blocking `recv_timeout` parks the only executor thread
   so the main task can never reach `release.open()`. `multi_thread` is the
   correct fix (matches T6a precedent), not a mask — pool usage provably 2/5,
   no starvation exists. This resolved the pass-alone/fail-in-suite
   contradiction deterministically.
3. Boundary-race writer carries a pre-computed plan hash so its only racing
   work is the bare `scope_apply` (otherwise the compile+plan preamble makes
   the decision trivially win even on SQLite).
4. GateClock `recv_timeout` 10s→60s as backstop hardening (PG drives interpose
   a full `scope_apply` between gate-entry and release) — never an assertion.

## Reviewer observations carried forward

- MEDIUM resolved: this SUMMARY lands the honesty note as required.
- LOW: `drive_second_pg` observer has a latent timing-influenced blind window
  inherited from the T6a pattern (observer may poll before the second actor
  is scheduled) — latent flakiness, not a live defect, shared with existing
  harness.

## Boundaries held

Test-only: zero production diff verified byte-identical; D1–D7 byte-identical;
no instrumentation/hooks/feature gates; no escalation was needed — the single
blocking issue was a harness construction bug fixed in test code. No commits.

## P-06 closure statement

Task1 delivered the seam and structural evidence (CR-1/CR-4/CR-5/CR-7/CR-8);
task2 delivered the driven-interleaving evidence (CR-2/CR-3/CR-6). ADR 0033
decision 9's coherent-read requirement now has complete store-level evidence
on both backends. P-05 may cite CR-1..CR-8 as satisfied at the store layer;
its remaining work is composition wiring, not storage evidence.
