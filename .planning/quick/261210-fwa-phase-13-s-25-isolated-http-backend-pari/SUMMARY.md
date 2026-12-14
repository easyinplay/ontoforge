---
quick_id: 261210-fwa
phase: 13
status: complete
---

# S-25 isolated public HTTP backend parity

The final serial locked/offline run exited 0. The same `production_backend_parity` case passed on file-backed SQLite (1/1, 15.36 s) and disposable loopback PostgreSQL (1/1, 16.11 s). Both ran the normal Host with a synthetic TLS provider and observed `callback_302=2 authorized_200=3 logout_204=1 revoked_401=1 reopened_401=1 idle_expired_401=1`. The same pre-reopen Cookies provide the revoked 401 and unrevoked BER 200 controls; the expiry request crosses the configured idle deadline before the absolute deadline. Host reopening is in-process, not a database-process restart. On each backend, TCP, TLS and HTTP counts matched the discovery/token/JWKS/authorize oracle `1/2/1/0`. The runner confirmed temporary fixture cleanup.

Regression checks: existing activation and SQLite callback rotation each passed 1/1 with unchanged oracles `1/4/1/0` and `2/2/2/0`; `console_session_evidence` passed 9/9. The final fixture suite passed 25/25 without starting PostgreSQL; single-file rustfmt, strict scoped Clippy and `git diff --check` exited 0. Git emitted CRLF normalization warnings only; HEAD (`9cbaaf80cf3381dfeac86fc629d2a8caf97e8d65`) and index fingerprint (`35fc0c1df8bf0fcc7c81ec85e29406eef2c7f948`) matched the pre-run values. No new dependencies, staging, commits, deployment, downloads or shared DB.

Independent review corroborated the scenario and counter derivation; it is separate from native execution evidence. Known limits: slow hosts can fail the 12-second reopen window, and the shared Cache-Control assertion checks only its first value. This result closes only S-25. PostgreSQL callback key rotation (P-11), cross-process restart, and a full workspace run are not evidenced by this result.
