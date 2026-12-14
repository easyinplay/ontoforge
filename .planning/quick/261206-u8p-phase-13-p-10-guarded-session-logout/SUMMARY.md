---
quick_id: 261206-u8p
phase: 13
status: complete
---

# P-10 guarded browser logout

`POST /api/auth/logout` mounts only on a complete non-dev console host with request proof configured. It reuses cookie-only carrier selection, live session/scope checks, the existing Origin/CSRF gate, and terminal revocation. Confirmed revocation returns an empty `204` with singleton `no-store` and no `Set-Cookie`. Subsequent use of that session returns `401` on the same host and after reopening the same SQLite database in a new Host within one process.

- Native RED: 3 passed, 3 failed. The unmounted route returned `404` instead of `403`, `401`, or `405`; the proof-less test stopped at its status assertion, so retention of the session after proof rejection was proven in GREEN, not RED.
- Independent locked/offline rerun: logout 14/14, introspection 8/8, Cookie auth 46/46; format check and strict scoped Clippy exited 0. Independent source review found no blockers. Current logout source and integration test hashes match the independent run. The broader server sweep failed the separate P-12b natural RED (`session_retention`); no full server or workspace pass is claimed.
- Parallel admission with the same Cookie and the uncertain-revocation `503` arm were not exercised at runtime. PostgreSQL logout and S-25 remain unverified. The formatting scope incident is recorded in `progress.md`; byte-identical preservation of the pre-existing worktree is not claimed. No new dependencies, staging, commits or deployment. P-10 is no longer editing the shared `lib.rs`.
