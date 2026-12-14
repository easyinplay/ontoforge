---
quick_id: 261205-v45
phase: 13
status: ready-to-execute
---

# P-07 Cookie mutation request proof

`CONTEXT.md` records the confirmed scope. Contract §6.4 and S-16 govern the defensive checks. This quick covers the existing action route, not future management routes or logout.

1. Test-only RED: extend `crates/ontoforge-server/tests/cookie_auth.rs` using the existing local synthetic fixture and action handler. Establish the bearer success control, then pin proof rejection before body processing using a non-mutating `validate_only` action or a body rejected by the existing size limit. Do not drive a proof-less business write on the old implementation. Observe runtime failure on the old implementation; do not count compilation errors. Keep the other matrix cases in the same test target. Coordinator independently verifies RED before production changes.
2. GREEN: carry the trusted digest only on a successful `SessionDecision` in `crates/ontoforge-storage/src/browser_sessions/decision.rs`; keep redacted Debug. In `context.rs` retain the public read-style entry point and add explicit mutation intent to the internal dispatch. Reject `x-of-impersonate` with the existing forged-context envelope, before carrier selection. In `cookie_auth.rs` apply the configured proof policy to matching Origin and proof fields after authentication and scope checks, before returning the mutation context. Reuse the existing verifier, no normalization, alternate keys, additional session reads, or credential data in `RequestContext`. A missing policy or invalid proof yields `403 CSRF_MISMATCH`. In `rest.rs` require mutation intent for the action handler before body consumption, including `validate_only`; query and aggregate remain reads. Existing startup and MCP gating stay unchanged.
3. Verify the scoped matrix: exact Origin and same-session proof allow a legitimate action; missing policy, missing/wrong/repeated fields, malformed proof and proof for another session fail closed with no command. Preserve forged-context, mixed-carrier and unauthenticated precedence; bearer writes and Cookie reads (including read-only POST) remain working without proof. Existing transport admission and idle-touch are outside the business side-effect claim. Independently rerun locked/offline tests, format and scoped Clippy; independent Rust and defensive security review. Record workspace failures rather than claiming a full green. S-25 stays pending.

No dependencies, new routes, configuration changes, staging, commits, push or deployment. Do not use a commit workflow. Preserve all pre-existing dirty files outside scope.

## Next Step

Complete step 1 and stop at the runtime RED checkpoint.
