# Phase 13 merge preflight

Status: preflight only; no staging, P-14 execution, CI publication, or merge. Current local Phase 13 HEAD and main have no commit divergence. Working-tree changes need an explicit, reviewed commit scope; ordinary branch merge will not include them.

## File inventory

`13-MERGE-CANDIDATES.txt` enumerates 197 engineering candidates, eight already-tracked planning candidates, and the operator runbook. This is a review queue, not approval to stage. Excluded by default: root `.tmp-*`, Python bytecode, imported Foundry reference material and images, and unreviewed untracked planning artifacts. Select durable evidence explicitly and review it for private material before any publication. The single test PEM is referenced by `console_discovery_config.rs`; local validation parsed exactly one certificate with no private key or extra payload. No certificate contents were printed. The current 206 listed paths all exist, with zero duplicates and zero matches against the temporary/reference exclusions checked. This validates inventory hygiene only, not content or staging readiness.

## Highest-priority P-14 preflight gaps

- S-16 business: existing `/api/actions/{action}` reaches `MutationIntent::Mutation` (`rest.rs`), with scoped proof tests in `cookie_auth.rs` and earlier native evidence in P-13. Logout has separately verified proof gating. This is not management-write evidence.
- S-16 management: no production management mutation route was found in the assembled router. The P-07 summary explicitly excludes this half. Mark not exercised, not passed; do not invent a route or silently waive the scenario when evaluating Phase 13. The wider phase criteria also include management authorization, revision and configuration ownership; the session slice is not the entire phase.
- CI: `.github/workflows/ci.yml` runs workspace tests and selected ignored suites, but does not invoke the synthetic Console TLS driver in default, `--parity`, or `--rotation-pg` mode. Prior native S-25 and P-11 results are local, not final-HEAD CI results. P-14 needs an explicit CI evidence route; do not treat a workspace-green run as evidence that the ignored cases ran.
- P-12 production operator sign-off stays open independently. P-13 remediation findings have local verification; see `P13-REMEDIATION.md`.

## CI input constraints

The existing Windows/Linux `test` job and Linux PostgreSQL/Trino `integration` job are separate. The integration database is job-scoped but shared by that job's conformance/Trino consumers; it is not a substitute for the driver-owned disposable cluster. The Console driver builds with `--locked --offline`, creates TLS materials with Python/OpenSSL, and requires an explicit cached PostgreSQL binary directory for PG modes. Before execution, establish where offline Cargo inputs and pinned PG executables come from and check the fixture on the target OS. Ordinary Cargo test success does not establish any of those prerequisites. This is a scope note, not a CI design choice or workflow change.

The independent local read-only [P-00/CONTRACT evidence crosswalk](13-P00-EVIDENCE-CROSSWALK.md) is recorded. The coordinator checked the exact parity expiry endpoint: the rejected request is on the object route, not session introspection. Before integration, review candidate contents and explicitly settle the management-side S-16 disposition and CI job scope. No waiver or external publication was made here.
