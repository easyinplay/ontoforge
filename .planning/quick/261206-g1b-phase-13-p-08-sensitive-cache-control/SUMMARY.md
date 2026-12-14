---
quick_id: 261206-g1b
phase: 13
status: complete
---

# P-08: Cache-Control for existing sensitive application responses

The outer response layer replaces Cache-Control with exactly one `no-store` for the `/api/auth` namespace, responses emitting a session or login-binding cookie, and application 4xx/5xx on requests presenting the session cookie. The Cookie presence scan is case-sensitive, recognizes malformed names with surrounding SP/TAB, and examines at most 32 Cookie fields and 16384 Cookie bytes before classifying conservatively. It does not authenticate the request or rely on HeaderMap iteration order.

- Independent runtime RED: 7 missing-header failures and 4 passing controls on the pre-change application.
- Final independent locked/offline GREEN: 208 passed, 0 failed, 0 ignored (12 cache-control listener, 12 startup, 8 session evidence, 130 server lib including 30 cache policy cases, 46 Cookie auth). Scoped fmt and strict Clippy passed. The 5xx and conflicting-header cases use a synthetic router composition, not fault injection in the assembled production host.
- Final focused review: `APPROVE`, no blockers. Nonblocking follow-up: source comments that say HeaderMap traversal is in wire order are inaccurate; behavior is independent of traversal order. The first scoped verification stopped at test formatting; the final chain passed after correction.
- HEAD and Git index fingerprints matched the initial baseline. No new dependencies, routes, configuration, staging, commits, push or deployment.

Ordinary successful business responses without session or proof material are not reclassified; this is not a guarantee that personalized data is safe to cache. Pre-router parser and infrastructure responses were not covered. The workspace OpenAPI snapshot failure was not rerun in this slice. S-25 remains independently pending (same HTTP create/auth/revoke/expiry contract on SQLite and isolated PostgreSQL). Next slice: P-09 session introspection and CSRF delivery, which must preserve this cache invariant.
