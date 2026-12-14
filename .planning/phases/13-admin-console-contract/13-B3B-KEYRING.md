# B3b: Deployment-provisioned snapshot keyring

Status: implemented + lead-accepted 2026-11-13 (r3). Public seam selected
under user instruction to progress autonomously. Evidence: B3b-FINAL.log,
B3b-REVIEW-r2.log, B3b-REVIEW-r3.log, B3b-VERIFICATION.md.

## Scope

An immutable, in-memory registry of provisioned snapshot keys, separate from
development signing keys, CSRF roots and query/version keys. No key generation,
file access, crypto, identity decoding, persistence, configuration/API exposure
or authentication enablement in this slice.

Parent ADR 0033 governs the deployment lifecycle. The XChaCha20-Poly1305 AEAD
dependency is not cached locally; do not substitute bare ChaCha20. Current
Context7 docs establish AEAD/AAD, the 24-byte nonce and zeroize interfaces.
The initial 0.10.1 candidate was not a dependency pin; the current candidate
is 0.11.0. Verify its exact source and resolved dependency graph before the
encryption slice; dependency download needs permission.

## Public interface

New module `ontoforge_auth::session_keys`:

- `SnapshotKeyId::parse(&str) -> Result<SnapshotKeyId, SnapshotKeyError>`:
  1..=64 bytes, ASCII letters/digits/underscore/hyphen only; no trimming,
  normalization or path/URL semantics. `as_str()` returns the exact identifier.
  Derive Clone, Eq/Ord/Hash as needed for map keys.
- `SnapshotKey::new(SnapshotKeyId, SecretBox<[u8; 32]>) -> SnapshotKey`.
  Key length is enforced by the type, not truncated/padded. No Clone/Serialize.
  `id()` returns `&SnapshotKeyId`; `material()` returns
  `&SecretBox<[u8; 32]>`, requiring explicit `ExposeSecret` by a crypto caller.
  No automatic/raw-secret formatting.
- `SnapshotKeyRing::new(Option<SnapshotKeyId>, Vec<SnapshotKey>) ->
  Result<SnapshotKeyRing, SnapshotKeyError>`:
  reject duplicate IDs even when key bytes match, and reject an active ID absent
  from the map. `None` supports decrypt-only operation.
- `for_encryption(&self) -> Result<&SnapshotKey, SnapshotKeyError>`:
  only the configured active key; absent active key is an error.
- `for_decryption(&self, &SnapshotKeyId) ->
  Result<&SnapshotKey, SnapshotKeyError>`:
  only the referenced key; unknown ID errors, never falls back to active/first.
- Closed errors: `InvalidKeyId`, `DuplicateKeyId`, `UnknownActiveKey`,
  `MissingActiveKey`, `UnknownKey`. Messages contain no input values.

`SnapshotKey` and `SnapshotKeyRing` have constant/redacted Debug output. No
key material enters logs/errors/DTOs or serialization derives. Keys stay owned
by `SecretBox` for zeroization; no plain-text clone or publicly mutable map.

## Acceptance

Vertical TDD at `tests/session_keys.rs` through this public seam: exact ID
validation including 64/65-byte boundaries; duplicate rejection; unknown active
ID; no implicit active selection; exact active/reference selection; unknown
reference cannot use active; old-key read with new-key writer; removal rejects
old-key reads; decrypt-only and empty rings reject issuance. Debug/error canary
tests contain synthetic data only and must not print material on failed asserts.

Retaining old keys in a replacement ring models rotation. This registry does
not prove historical key-ID non-reuse across processes, AEAD decryption or
storage atomicity. Global key-ID non-reuse remains an operator obligation.

Record command stdout and actual exit codes for each red/green cycle. Do not
implement future behaviors before their test is added. First compiler RED is
allowed for absent module only; all subsequent REDs must be behavioral.
Final narrow gates: keyring tests, existing session time tests, fmt and clippy
for the changed test target. No full workspace or authorization-server reruns.
