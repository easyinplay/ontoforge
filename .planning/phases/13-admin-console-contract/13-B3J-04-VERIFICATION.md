# B3j04: Origin And Session CSRF Proof Composition

Status: scoped functional PASS; native leaf checkpoint PASS after readback.
User confirmed the public function/diagnostic seam and one implementation agent.
This is section6.4 pure composition only; B3i02 remains failed/deferred.

## Delivered Interface

`session_request_proof::verify_session_request_proof` borrows an existing trusted
OriginPolicy, dedicated CsrfKey, current session's stable opaque32-byte identifier
and both complete field-value collections. It requires the strict Origin check,
exactly one X-Of-Csrf value, then existing session-bound full-tag verification.
Identical duplicates fail. No trimming, splitting, normalization, first-value
fallback, alternate key/session or new MAC comparison is introduced.

Every rejection is the same public payload-free RequestProofVerificationError,
with static Debug/Display and no source chain. Inputs are not retained.
The composition adds no input-sized allocation; the existing verifier's bounded
secret buffer remains. Whole-request timing is not claimed constant.

The caller must supply all uncombined fields and trusted current-session context.
Success is not authentication, liveness or authorization. No header extraction,
method/route classification, credential-selection integration, config adapter,
storage or HTTP/login activation is implemented by this slice.

## Validation And TDD

Raw evidence:.tmp-b3j-request-proof/. Runner captures direct child exits,
stdout/stderr and source/test/lib/manifests/lock hashes without overwriting files.
All final Cargo gates use offline/locked dependencies on Windows:

| Receipt | Result |
| --- | --- |
| 10-final-tests | 44 passed:7 new +7 Origin +12 CSRF +18 credential; none failed/ignored |
| 11-final-clippy | auth all-targets, warnings denied, exit0 |
| 12-final-fmt | workspace check, exit0; no unrelated formatting |
| 13-final-doc | auth no-deps docs, RUSTDOCFLAGS=-D warnings, exit0 |
| 14-final-integrity | worker scope/hash assertions, exit0 |

The first public AND-behavior test has separate compile RED01 and assertion RED02
from a fail-closed stub, then GREEN03. Test hashes are identical. Subsequent
incremental field, binding and diagnostic matrices are honestly INHERITED GREEN
(05/07/09); safety checks were not deliberately removed to manufacture RED.
Expected proof is the independent existing B3j02 literal, not recomputed by the
implementation under test.

Tests cover individually invalid origin/proof, missing and repeated fields,
combined/modified/malformed/uppercase/padded/1MiB proof values, wrong key/session,
equal reconstructed opaque identifier and uniform diagnostics. Reconstruction
checks value semantics, not a durable-session restart or login scenario.

## Review And Integrity

Main reviewed all58 implementation lines,147 test lines,2 export/doc lines and
original assertion RED/final gate records. No blocking finding. No separate
independent reviewer/model or complete Verify claim.
402 original paths are byte-identical. The sole changed original auth lib
reconstructs exactly after removing its added export/doc. Exactly two new Rust
files; underlying primitives/tests, manifests, lock and HTTP assertions unchanged.
Final405-path baseline:source-after.json; independent main evidence:parent-review.json.

GSD quick261118-kdd/PWF and scoped native intent/prompt preceded implementation.
One authorized implementation agent completed; no nested agents or model CLI.
Prior native brainstorming/verification-before-completion/simplifier gaps remain;
no Warp-host-specific or full workflow compliance claim. No commit/push.
Quick-registry no-commit limitation remains as recorded in B3j03 verification;
this task's SUMMARY and STATE current pointer are authoritative.

## Native Disposition

harnessed5.0.12 `checkpoint complete task-deliver --result-file` returned0 with
`evidence: verified`, without force. Readback confirms status complete at
2026-11-18T07:01:36.167Z and empty isolated workflow/intent stores. All405 source
hashes matched before admission. Receipts:native-complete.*, native-readback.json.
This leaf cannot clear B3i02, full HTTP CSRF, S-16, browser login, Phase13 or release.
