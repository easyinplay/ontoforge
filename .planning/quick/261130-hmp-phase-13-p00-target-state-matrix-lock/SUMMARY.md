---
status: complete
completed: 2026-11-30
---

# 261130-hmp — P-00 target-state matrix lock

## Outcome

Matrix locked. The post-activation target state is written in full with stable
row identifiers (M-01..M-19, N-01..N-02, E-01..E-14, D-01..D-04, X-01..X-06,
L-01..L-02), citable row-by-row by downstream P-item acceptance criteria.

## Deliverable

`.planning/quick/261130-hmp-phase-13-p00-target-state-matrix-lock/PLAN.md`
(embedded form).

## Owner decisions incorporated (CONTEXT.md, from independent Antigravity review)

1. Binding cookie name: `__Host-of_login` (N-01).
2. Error taxonomy: 3+1 split — `LOGIN_FAILED` 400 / `LOGIN_DENIED` 403 /
   `LOGIN_UNAVAILABLE` 503 / `INVALID_RETURN_URL` 400 (E-01..E-14). The
   callback rejection cluster is byte-indistinguishable to prevent
   state/binding oracles; `VerificationFailed` joins it per the oracle
   argument, matrix accepted without disagreement.
3. User-disabled enforcement: implement now — nullable `disabled_at` on
   `of_user`, three enforcement points (D-01), break-glass SQL interim
   semantics (D-02), bearer-wiring conditional recorded not resolved (D-03),
   piecemeal per-session semantics locked as floor (D-04).
4. Purge scheduling in activation scope (L-01); scoping map revised with
   P-12b assignment to close the F-04 gap.

## Flags carried forward (matrix §9 — implementation-time notes, not blockers)

- F-01: `LOGIN_DENIED` has no producing code path today; P-02/P-03 must build
  the IdP-error surfacing branch, not merely expose it.
- F-02: three new wire codes are a deliberate contract §1.4 edit in P-04.
- F-03: bearer↔`of_user` mapping does not exist today; P-05 must state its
  wiring reading explicitly.
- F-04: closed — scoping map revised (P-12b).

## Verification notes

- E-12 malformed-callback mapping independently verified against
  `pending_login.rs:156-157` (runtime already treats malformed-as-rejected).
- L-02 verified: pending store already bounds unauthenticated memory
  exhaustion (capacity 1-4096, TTL pruning) — the independent review's
  concern is covered by existing code.

## Boundaries held

Pure specification. No code edits, no test runs, no commits. The matrix is
the map; nothing is activated.
