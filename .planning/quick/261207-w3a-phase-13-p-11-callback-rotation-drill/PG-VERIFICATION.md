# P-11 isolated PostgreSQL callback rotation verification

Status: passed for the PostgreSQL rotation sub-slice on 2026-12-10. This is not Phase 13 closure, a production deployment exercise, cross-process restart, or a substitute for S-25 lifecycle parity.

## Native RED and GREEN

Before wiring, `--rotation-pg` exited 1 with `usage: console_login_production.py [--parity <cached-postgresql-bin>]`, before Cargo or database startup. The final serial chain (`bohblwr2u`) exited 0. The new explicit mode ran the existing callback rotation scenario against one fixture-owned PostgreSQL cluster started from cached binaries on loopback. The runner confirmed cleanup. The same scenario also passed on file-backed SQLite through the default driver.

| Check | Result | Discovery/token/JWKS/authorize per TCP, TLS and HTTP layer |
|---|---|---|
| PostgreSQL callback rotation | 1/1, 3.10 s | `2/2/2/0` |
| SQLite callback rotation | 1/1, 2.37 s | `2/2/2/0` |
| Legacy login activation | 1/1, 0.74 s | `1/4/1/0` |
| S-25 lifecycle regression | SQLite 1/1, PostgreSQL 1/1 | `1/2/1/0` on each |

Both rotation runs used the normal Host and synthetic TLS IdP, with two successful callbacks (`302`). The stored envelope framing identified exactly `{current}` after the first callback and `{current, rotated}` after the second and after retired-key replay. The original first Cookie authorized the BER row during overlap (`200`), was rejected after config-only retirement (`401 UNAUTHENTICATED`), and recovered after restoring the original key ring (`200`). The second Cookie continued to authorize the row after retirement (`200`). Reopening recreated the Host in the same OS process. The rollback restored equivalent key-ring configuration, not byte-identical TOML. The file comparison measured net changes at two points only.

`console_session_evidence` passed 9/9, the no-process fixture suite passed 25/25, and scoped format check, strict Clippy and `git diff --check` exited 0. The full workspace suite was not run. Git emitted CRLF normalization warnings; HEAD (`9cbaaf80cf3381dfeac86fc629d2a8caf97e8d65`) and the index fingerprint (`35fc0c1df8bf0fcc7c81ec85e29406eef2c7f948`) matched the baseline. No shared database, downloads, dependency additions, staging, commits, deployment or external publication.

## Independent static review

The read-only review found no blocking issues. Two test-fixture caveats remain: the TOML rewrite matches the first textual occurrence of `[browser_session_keys]` (`console_login_activation.rs:1310`), so an unusual parent path containing that literal is not covered; the file-list assertion can print file names on mismatch (`console_login_activation.rs:1823`), though it does not read their contents. Neither caveat occurred in the verified Windows fixture environment. The review did not run Cargo or PostgreSQL and is separate from the native results.
