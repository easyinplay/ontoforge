---
quick_id: 261205-v45
phase: 13
status: complete
---

# P-07: Cookie request proof for the existing action route

The existing action entry point explicitly requires mutation proof for Cookie-authenticated requests, including `validate_only`. Successful session authentication and scope compilation precede proof checking. The check borrows the uncombined Origin and `X-Of-Csrf` fields from the Cookie mutation branch and binds them to the digest of the successful storage decision. Missing policy or rejected proof produces `403 CSRF_MISMATCH` before body consumption or business command admission. `x-of-impersonate` joins the existing forged-context rejection list. Bearer-only, read-only POST, and MCP carrier behavior remain unchanged.

## Evidence

- Independent non-mutating runtime RED: `h8b_proof` returned 413 instead of 403 and `g3_impersonate` returned 401 instead of 400; both passed on the final code.
- Final independent locked/offline scoped verification: 252 passed, 0 failed, 0 ignored. Server lib 100, Cookie auth 46, action source budget 5, HTTP action safety 3, session key bootstrap 6, storage browser sessions 85, request proof 7. Scoped format and strict Clippy checks passed. HEAD and Git index fingerprint matched the baseline.
- Rust review approved; defensive security review found no blocker. Focused final re-review of scope-first ordering and borrowed headers returned `APPROVE`, no blockers.
- Default workspace regression (`cargo test --locked --offline -j 1 --workspace --quiet`) exited 101 at the previously recorded OpenAPI snapshot mismatch: `checked_in_document_matches_static_render`, `crates/ontoforge-api/tests/openapi_snapshot.rs:15` (7 passed, 1 failed in that target). Later targets were not reached. No snapshot change was made. The quick is accepted on scoped evidence, not on a green workspace run.

## Scope and outstanding verification

- No new route, dependency, configuration, staging, commit, or deployment. Existing transport reservations and session idle touches are not business writes and are not excluded by proof rejection.
- In-process tests establish the existing action contract, including a durable valid-proof control. They do not establish duplicate-header transport over a real socket or full S-16 coverage for future logout or management routes. CSRF delivery is not part of this quick.
- **S-25 remains pending**: verify equivalent public HTTP create/auth/revoke/expiry behavior over file-backed SQLite and isolated PostgreSQL. No evidence here closes that requirement.
