# B3j02: Pure CSRF Proof Functional Verification

Status: scoped functional PASS; native leaf checkpoint PASS after readback.
Scope: Phase13 section6.4 HMAC primitive only, not scenario S-16 or cookie login.
User explicitly deferred the Windows gate and approved this public test seam.
B3i02 stays failed/deferred; no assertion, skip annotation or transport change.

## Delivered Interface

`ontoforge_auth::session_csrf` provides `CsrfKey::new`, `derive`, `verify` and
`CsrfToken::expose_token_value`. A dedicated explicit 32-byte provisioned key and
trusted stable 32-byte session identifier produce a 64-character lowercase hex
HMAC-SHA256 token. Message: `ontoforge.browser-session.csrf.v1`, NUL, identifier.
No key file, config, entropy, clock, DB, HTTP or route wiring is involved.

Canonical length/hex syntax is checked before decoding bounded work. Full-tag
comparison uses pinned RustCrypto `Mac::verify_slice`, not ordinary equality or
truncation. Public syntax rejection is not constant time; runtime timing tests
are not used as constant-time proof. Key/token owners do not implement Clone,
Display or Serialize, have static redacted Debug, and keep owned buffers in
SecretBox. Explicit exposure is for trusted delivery only. No whole-process
memory-erasure guarantee is made.

Session identifiers/proofs do not authenticate or authorize anyone. Origin,
live session/revocation/principal checks, mixed-credential exclusion, duplicate
proof-header rejection and route integration remain separate mandatory gates.
Reconstructing a key owner proves determinism, not browser/process restart
acceptance. No cookie login, scheduling or startup cleanup is enabled.

## Runtime Evidence

All final commands run locally on Windows with `--offline --locked`.
Authoritative raw records are `.tmp-b3j-csrf/<label>.{json,stdout,stderr}`;
JSON records direct subprocess exit codes and the tested source hashes.

| Label | Result |
| --- | --- |
| closeout-tests | 58 passed:12 new CSRF +46 existing non-HTTP |
| closeout-doctests | 4 negative API compile tests passed |
| closeout-clippy | auth all-targets, warnings denied, exit0 |
| closeout-fmt | workspace format check, exit0 |
| strict-docs | auth no-deps rustdoc, RUSTDOCFLAGS=-D warnings, exit0 |

Related tests: request_credentials18, session_crypto9, session_keys10,
session_time9. CSRF matrices cover all256 session-ID single-bit changes,256 key
single-bit changes,960 altered hex nibbles,15360 invalid byte-position pairs,
noncanonical lengths including1MiB, uppercase and uniform rejection diagnostics.

## TDD Provenance

Independent Python stdlib hmac/hashlib produced the synthetic known-answer
literal. No actual operator key/token was read or logged.

| Cycle | RED classification | GREEN |
| --- | --- | --- |
| t01 | separate compile RED and actual derivation assertion RED101 | green-lock0 |
| t02 | separate compile RED and actual valid-verification assertion RED101 | green0 |
| t03 | diagnostic-format assertion RED101, not a credential-leak finding | green0 |
| t04 | Debug trait compile RED101, not behavioral RED | green0 |

Each RED/GREEN pair has identical test-source hashes in source-review.json.
Eight additional runtime matrices and four negative API docs inherited GREEN;
they are not retroactively described as RED/GREEN cycles.

## Review And Integrity

Main-session review read the complete implementation and test delta. A private
shared MAC-binding helper removes duplication after core TDD; final regressions
cover that review change. No independent model review is claimed for this slice.

396 protected pre-existing source/config paths are unchanged, including HTTP
startup/transport code and assertions. The existing-source changes are the auth module export and two
direct cached dependencies. Removing those additions reconstructs the baseline
exactly; Cargo.lock likewise reconstructs exactly after removing the two direct
references and two zeroize edges. No dependency version changed. Evidence:
source-review.json, closeout-review.json and final-integrity.json.

The first manifest reconstruction check assumed LF and returned false because
the manifest preserves CRLF; the corrected byte-preserving check passed.
An initially enabled sha2 default OID feature added a cached package temporarily;
disabling unrelated default features removed it. First clippy and fmt failures
are retained, minimally corrected, and superseded by final zero-exit records.

GSD quick initialized with identity-proven runtime1.20.1; task record lives in
`.planning/quick/261117-pia-b3j02-pure-csrf-hmac-derivation-and-cons/`.
PWF explicitly selected this phase. Work ran inline under current execution
restrictions; no typed worker, independent review, native brainstorming or full
Verify is claimed. Native verification-before-completion skill and simplifier
were unavailable after discovery/attempt; that process limitation stays open.
No commit/push, branch change, UAC, capture, setting or operator-key change.

## Native Disposition

Intent and prompt were registered before implementation in isolated CODEX_HOME
`.tmp-b3j-csrf/native-home`, using harnessed5.0.12 built-in completion gating,
not an SDK/model call. `checkpoint complete task-deliver --result-file
.tmp-b3j-csrf/native-result.txt` returned0 with `evidence: verified`, no force.
Readback confirms canonical task-deliver.json status complete at
2026-11-17T10:45:49.753Z and a cleared leaf intent/workflow store. No active
master workflow or full-phase completion is inferred from this leaf.
Evidence:native-complete.{stdout,stderr,exit}, native-readback.json.
This never clears B3i02, S-16, login, phase or release gates.
