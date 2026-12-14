---
status: complete
completed: 2026-11-30
---

# 261130-gxf — Phase 13 production activation gate scoping map

## Outcome

Scoping deliverable accepted. The activation gate decomposes into 15 ordered
prerequisites (P-00 through P-14) across six tiers, grouped into five slices
(A login surface, B auth core, C lifecycle surface, D readiness track,
E closure). Critical path:
`P-00 → {P-01, P-02, P-04} → P-03 → P-05 → P-07 → P-10 → P-13 → P-14`.

## Deliverable

`.planning/quick/261130-gxf-phase-13-scope-production-activation-gat/PLAN.md`
(embedded form — the scoping document is the plan body).

## Key verified findings

- 12 existing evidence items (E-01..E-12) catalogued with explicit ceilings;
  none needs rework, several become the P-14 regression floor.
- Gaps verified by direct code inspection: `select_request_credentials` has
  zero consumers in `ontoforge-server`; no `AUTH_AMBIGUOUS`/`CSRF_MISMATCH`/
  `x-of-impersonate` wire strings exist; no production client-secret resolution
  path; no purge scheduling; `of_user` has no disabled flag; request snapshot
  and restore run as two independent transactions (no coherent-read guarantee).

## Owner decision points enumerated (not decided)

1. P-12 ops runbook inclusion in the gate (interpretation flag).
2. `of_user` disabled-state interim semantics (must be answered in P-00).
3. Purge scheduling placement (Phase 13 vs admin phases).
4. B3i02 Windows loopback transport disposition for real-listener tests.

## Next

P-00 target-state matrix lock — no dependencies, pure specification, gates
every subsequent acceptance criterion.
