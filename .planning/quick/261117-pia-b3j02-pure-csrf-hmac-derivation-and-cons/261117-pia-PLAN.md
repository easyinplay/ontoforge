# B3j02: Pure Session CSRF Proof

Status: scoped functional/native leaf checkpoint accepted. Owner: main session.
User explicitly paused the Windows gate and confirmed the public derive/verify
test seam. B3i02 remains failed/deferred, not waived or fixed.

## Interface

New `ontoforge_auth::session_csrf` module only:

- `CsrfKey::new(SecretBox<[u8; 32]>)`: explicit dedicated provisioned key.
- `CsrfKey::derive(&[u8; 32]) -> CsrfToken`.
- `CsrfKey::verify(&[u8; 32], &[u8]) -> Result<(), CsrfVerificationError>`.
- `CsrfToken::expose_token_value() -> &str`: explicit trusted delivery only.
- Key/token Debug and errors are static/redacted, not secret serialization.

The session identifier is a stable, opaque 32-byte identifier supplied by a
trusted caller, such as the store's domain-separated session lookup digest.
No user claims, authorization decision or identity validation is inferred.
Key purpose is separate from snapshot, query and OIDC signing keys.

## Locked Behavior

HMAC-SHA256 message is exactly ASCII `ontoforge.browser-session.csrf.v1`, NUL,
then the 32 identifier bytes. Output is 64 lowercase ASCII hex bytes.
Verification accepts that canonical format only and uses RustCrypto's full-tag
`Mac::verify_slice`; no ordinary equality for tag verification or truncation.
Length/syntax rejection need not be constant time. There is no timing-benchmark
claim. All rejection diagnostics are identical and payload-free.

Use cached/locked hmac 0.13.0 and sha2 0.11.1 with zeroize features. Add direct
auth dependencies; no dependency upgrades, downloads, installation or root
workspace manifest change. Key/token buffers use existing secrecy 0.10 API.
No whole-process memory-erasure guarantee is made.

## Scope

No origin/header handling, cookie selection changes, runtime/TOML assembly,
key generation, file access, DB, randomness, clock, HTTP, routes or permissions.
The primitive alone is NOT complete CSRF defense; cookie writes still require
origin validation, authenticated current session, exclusion of mixed credentials
and a future HTTP adapter rejecting duplicate proof headers.

Allowed existing source edits: auth Cargo.toml, auth src/lib.rs, Cargo.lock.
New source/test: auth src/session_csrf.rs, auth tests/session_csrf.rs.
Other frozen paths and all B3i02 source/assertions stay unchanged.

## Steps

1. Record deferral, independent interface and source baseline.
2. TDD known-answer derivation, then valid verification, then redacted diagnostics.
   Classify compiler RED, behavioral RED and inherited GREEN separately.
3. Add public-seam regression matrices for key/session binding, canonical syntax,
   all-byte mismatches and same-key reconstruction without network.
4. Review the full delta; run focused tests, related non-HTTP regressions,
   clippy, docs/format/diff and protected-source integrity checks.
5. Scoped native completion only if actual evidence passes; otherwise fail/open.

## Evidence And Governance

GSD quick initialized with identity-proven @opengsd/gsd-core 1.20.1.
Quick directory is this GSD-owned task record; selected Phase13 PWF files remain
the authoritative current pointer. PWF resolver explicitly pinned that phase.
No strategy/whole-phase re-discussion: continuing existing section6.4 contract.
Main-session design review and user seam choice completed before tests.
No subagents: current execution restrictions require inline work.
Do not claim typed agents, independent review or native brainstorming.
No automatic commits or branch changes in this dirty worktree.

Current harnessed 5.0.12 built-in checkpoint mechanism is used in an isolated
CODEX_HOME, not stale skill instructions to launch an SDK/model or touch auth.
No model invocation, token/config access or global configuration changes.
Historical/native-simplifier gaps remain open.

Raw evidence: `.tmp-b3j-csrf/`; original 399-path manifest snapshotted before edits.
Independent Python stdlib reference supplies synthetic known-answer literals.
Tests use synthetic fixture material only, never operator credentials.

## Next Step

Complete:12 new tests,46 related regressions,4 negative API docs; final clippy,
fmt, strict docs, source-hash readback and native functional checkpoint pass.
Verification:phase13 13-B3J-02-VERIFICATION.md; raw .tmp-b3j-csrf/.
No model/subagent, full Verify or Windows/login acceptance claim.
First quality failures, LF-only manifest checker and capture-analysis patch
context mismatch were preserved/corrected, not concealed as initial passes.
Next independent work: settle Origin-policy test seam before implementing it.
