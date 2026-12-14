---
quick_id: 261206-n21
phase: 13
status: complete
---

# P-09: Session introspection and CSRF delivery

On a complete non-dev login host with a provisioned request-proof policy, `GET /api/auth/session` accepts only a live browser session Cookie. Bearer-only and absent carriers return the same 401 without invoking bearer authentication; existing forged, malformed, and mixed-carrier rejection order is preserved. The response contains exactly `csrfToken`, `expiresAt` (stored absolute), and `idleExpiresAt` (committed post-touch), with decimal-string Unix seconds. Proof and deadlines come from the same successful session decision as authentication, with no additional database read and no delivery fields in general `RequestContext`. The auth namespace cache finalizer supplies singleton `no-store`; the endpoint emits no `Set-Cookie`.

## Evidence and limits

- Independent runtime RED: valid Cookie and anonymous listener requests observed 404 instead of 200 and 401, before implementation.
- Final independent locked/offline run: fmt and strict Clippy passed; introspection 8/8, login startup 12/12, cache control 12/12, prior session evidence 8/8, storage lib 56/56 and browser sessions 85/85, server lib 130/130, Cookie auth 46/46. The missing-proof 404 is a configuration-level observation, not an isolated assembly-predicate test. The bearer-only listener fixture uses a syntactically valid, unvalidated bearer; verifier non-invocation is established by source review, not valid-bearer runtime coverage.
- Defensive and independent Rust code reviews found no implementation blockers; final focused review approved the caller-declared delivery split. HEAD and Git index fingerprint matched baseline. No new dependencies, staging, commits, push or deployment.
- Broader server run exited 101 in `mcp_execution_admission::rejected_messages_and_large_body_release_reserved_slots` (`crates/ontoforge-server/tests/mcp_execution_admission.rs:268`, actual 400 vs expected 401, target 3 passed/1 failed). The same named failure was reported before P-09; the final review found no path from the delivery change to that verdict. Post-acceptance source readback identified the fixture error: `rpc()` already adds a valid Authorization field, and the test chains a second `bearer_auth("invalid")`. The resolved reqwest 0.13.5 implementation appends, so the test builds duplicate Authorization values, which the P-05 selector rejects as malformed. A single invalid bearer should still return 401. The separate test-only correction `261206-qqh` verified the intended 401 and permit-release oracle; a fresh full server lib/test run exited 0 after the fixture correction. See the sibling quick SUMMARY for that independent evidence. Later targets were not reached; the earlier unlabeled failure cannot be conclusively identified. No full server or workspace pass is claimed. The known workspace OpenAPI snapshot mismatch was not rerun here.
- S-25 remains independently pending: full HTTP create/auth/revoke/expiry parity on file-backed SQLite and isolated PostgreSQL. Logout is out of scope for P-09.
