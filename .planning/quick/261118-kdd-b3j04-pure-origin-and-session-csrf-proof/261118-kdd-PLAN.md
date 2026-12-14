# B3j04: Origin And Session CSRF Proof Composition

Status: scoped functional PASS; native leaf checkpoint PASS after readback.
User selected "确认组合接口", explicitly
confirming the function/diagnostic seam and one implementation subagent.
Continuing Phase13 section6.4. GSD quick initialized and Phase13 PWF selected.
Current accepted source baseline:403 paths, .tmp-b3j-request-proof/source-before.json.

## Confirmed Interface

New `ontoforge_auth::session_request_proof` module:

```rust
pub fn verify_session_request_proof(
    origin_policy: &OriginPolicy,
    csrf_key: &CsrfKey,
    session_id: &[u8; 32],
    origin_values: &[&[u8]],
    csrf_values: &[&[u8]],
) -> Result<(), RequestProofVerificationError>;
```

Borrow existing validated policy and dedicated key; no new owner/builder/getter.
The session identifier is the trusted current session's stable opaque32-byte ID,
as already required by CsrfKey. It is not read from request headers by this module.

Success requires ALL:

1. Existing strict OriginPolicy accepts all supplied Origin field values.
2. Exactly one X-Of-Csrf field value exists; identical duplicates also fail.
3. Existing CsrfKey::verify accepts that exact proof for the supplied session.

Origin first, then proof cardinality, then existing full-tag verification.
No trimming, normalization, combined-value splitting, first-value fallback,
alternate key/session, or hand-written MAC comparison.
Every rejection collapses to one payload-free RequestProofVerificationError;
Debug/Display are static and Error::source is None.

Only the new public function and public error formatting are tested. Real
OriginPolicy/CsrfKey are dependencies; no mocks/private hooks or call-order tests.
This seam catches AND-composition, duplicate proof fields, binding and uniform
failure. It does not cover actual HTTP extraction, route/method coverage,
credential selection, live session eligibility or authorization.

## Acceptance And Scope

Given trusted policy/key/session and the independent published B3j02 fixture,
one matching Origin and proof succeeds. Changing either field alone fails.
Missing/repeated/combined/malformed/oversized proofs, bad origins, wrong session
and wrong key fail; all public diagnostics remain static/input-free.
Use vertical TDD; inherited GREEN cases remain honestly labeled.

The composition retains no inputs and adds no input-sized allocation. Existing
MAC verification may allocate its bounded secret buffer; no allocation-free or
whole-request constant-time claim.

Allowed existing edit: auth src/lib.rs export only.
New files: auth src/session_request_proof.rs and tests/session_request_proof.rs.
No changes to underlying primitives, dependencies, config, storage, HTTP routes,
cookie login, credential selection or Windows gate. No commit/push.

Verify new tests + existing Origin/CSRF/credential tests, auth clippy with denied
warnings, fmt, strict docs, full scoped review and protected-source integrity.
Scoped native task-deliver completion only after real evidence/readback.
No full Verify, CSRF integration, S-16 or Phase13 acceptance claim.

Strategy/whole-phase discussion skipped: existing narrow contract. Main-session
subtask discussion completed for this security interface. The new public seam
was confirmed before tests. One implementation subagent owns the three product/
test files and raw evidence; main owns planning, review and native completion.
No nested agents. Return NEEDS_CLARIFICATION for unprovided semantic decisions.
Native task-deliver intent/prompt will be registered before code in isolated
CODEX_HOME under .tmp-b3j-request-proof/native-home. No SDK/model calls.
Native
brainstorming/simplifier availability gaps from prior slices remain explicit.

Completed: public-seam TDD, incremental regression cases, final gates, main review,
protected-source integrity and native leaf admission/readback. See SUMMARY and
phase13-B3J-04-VERIFICATION.md for exact scope and remaining limitations.
