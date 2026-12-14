---
status: ready-to-execute
phase: 13
slice: B3n27
---

# Synthetic Console login acceptance

1. Add a test-only synthetic provider fixture using existing loopback TLS patterns and a temporary SQLite store. Exercise the existing Console login runtime from authorization material through token exchange, validation, and session issuance. Assert that the issued session can be restored with the expected synthetic identity. Own only test files under `crates/ontoforge-server`; no runtime behavior changes or production setup.
2. Run the new acceptance test and existing Console runtime tests with `--locked --offline`. Record the command, result and coverage limits. Review the test diff before handover.

Predecessor: B3n26. Windows baseline: four scoped runtime tests passed. No real IdP, credentials, routes, Cookie auth, phase promotion or commits. If the existing API cannot complete the flow, report the failing boundary rather than loosening the contract.
