---
quick_id: 261204-pvf
phase: 13
slice: P-05-slice-2
status: complete
---

# P-05 slice 2 HTTP session evidence

Defensive verification only: existing production-shaped HTTP listener, local synthetic data, file-backed SQLite. No production code, dependencies, staging, commits or deployment. The first-pass HTTP run passed but did not clear review. See `task_plan.md` for the revision acceptance gate. The revised sources passed the independent Windows rerun below; the independent, read-only Rust re-review returned `APPROVE` with no blocking findings. This closes only the quick task, not P-05 or Phase 13. The scope excludes phase and roadmap updates. No quick registry commit entry was added: the registry writer would otherwise attribute this uncommitted quick task to the existing HEAD.

## Independent Windows rerun

- `cargo test --locked --offline -j 1 -p ontoforge --test console_session_evidence --test console_login_startup`: session evidence 8/8, startup regressions 12/12; no failures or ignored tests.
- `cargo fmt -p ontoforge -- --check` and `cargo clippy --locked --offline -j 1 -p ontoforge --tests -- -D warnings`: both passed in the same command chain.
- Branch `gsd/phase-13-admin-console-contract`, HEAD `9cbaaf80cf3381dfeac86fc629d2a8caf97e8d65`. The before/after SHA-256 inventory of 302 tracked and non-ignored crate production files, migrations and Cargo manifests/lockfile matched. The Git index listing fingerprint and HEAD were unchanged. Existing dirty work is not attributed to this quick task.

## SQLite listener evidence

| Scenario | Observed behavior |
| --- | --- |
| S-15 | Cookie plus a syntactically valid, unvalidated bearer carrier returns `403 AUTH_AMBIGUOUS`; Cookie alone returns `200` with BER. This does not prove that the bearer would authenticate. |
| S-21 | The same Cookie and keyring still yield `200` with BER after reopening the same SQLite file in a fresh Host with a fresh EditStore in the same process. Anonymous is `401`; a valid session without the grant is `404`. |
| S-22 | Revocation persists across reopen. A live session returns `401` after downtime spanning its absolute boundary; the HTTP response does not distinguish overlapping expiry guards. The idle case returns `401` after idle but before the absolute deadline. |
| S-23 | Removing the binding changes the original Cookie's BER response from `200` to `404`; a second still-granted Cookie continues to read BER with `200`. |
| S-24 | An unknown snapshot key ID returns `401`. A fresh session under the replacement ring reads BER with `200`; restoring the old ring restores the original Cookie's access. A missing referenced key fails startup. These checks do not certify process-wide non-disclosure or arbitrary filesystem side effects. |

The two HTTP targets share their core fixture in `crates/ontoforge/tests/console_host_support/mod.rs`. Executor logs, the superseded first report, and scenario details are in `.tmp-261204-pvf/`.

## Supporting checks (not HTTP acceptance)

| Command | Independent result |
| --- | --- |
| `cargo test --locked --offline -j 1 -p ontoforge-auth --test session_time` | 9 passed; 0 failed |
| `cargo test --locked --offline -j 1 -p ontoforge-server --test cookie_auth` | 33 passed; 0 failed |

The auth-level timing checks distinguish `AbsoluteExpired` and `IdleExpired`, including precedence at overlapping deadlines. A listener `401` does not expose which internal guard rejected a session.

## S-25: pending

The public contract requires matching create/auth/revoke/expiry semantics on file-backed SQLite and PostgreSQL (`13-01-CONTRACT.md`, S-25). The binary's serve path opens `EditStore` using configured backend settings. The storage crate's cached embedded PostgreSQL harness uses its optional runtime dependency `postgresql_embedded` behind `embedded-pg`; this HTTP integration target does not have an authorized, isolated PostgreSQL fixture provisioner. No external/shared database or dependency change was used. Re-evaluate when a separately authorized isolated PostgreSQL HTTP fixture is available and run the same full contract on both backends. Store-level PostgreSQL results, SQLite HTTP results, and a successful single-request smoke do not establish S-25.
