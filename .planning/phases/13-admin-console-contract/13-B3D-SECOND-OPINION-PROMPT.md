# Independent Review: Browser Identity Encryption Slice

You are an independent security and Rust architecture reviewer. Use only the
verified facts, accepted requirements and constraints below. Do not use tools,
read files, execute code, change files or request credentials. Return a design
assessment, not a claim of runtime verification or security certification.

## Accepted Requirements

This self-hosted Rust ontology service needs durable browser sessions in
SQLite and PostgreSQL, preserving valid login across normal restarts.
Browser cookies contain only an opaque random session secret. Storage must
contain only its cryptographic digest and encrypted, short-lived identity
evidence, never cookie secrets or tokens.

Identity evidence is limited to verified issuer/subject, external groups,
typed mapped attributes, ID-token issued-at/expiry, server verification time,
and an identity-policy fingerprint. Effective roles, local memberships,
delegated grants and arbitrary claims are excluded.

An accepted ADR requires XChaCha20-Poly1305 with a fresh OS-random 24-byte
nonce per encryption, explicit bounded envelope version and key ID, exact
key selection, no algorithm/key fallback and no automatic key generation.
Provisioned keys are independent of the database and repository.

AAD must use a fixed purpose label and versioned, unambiguous,
length-delimited encoding of envelope version, key ID, deployment session
epoch, session digest, principal ID, session generation, creation timestamp,
absolute-expiry timestamp and identity-policy fingerprint. Expected session
context must come independently from trusted configuration and authoritative
state, not from fields provided by the envelope. Relevant identity/context
must also be checked in the later dedicated decrypted DTO.

The identity deadline is the minimum of token expiry, issued-at plus 900s,
verification time plus 900s and absolute session expiry. Exact deadlines
reject. Rotation cannot renew timestamps or undo revocation. Clock and
database rollback limitations are documented; no rollback resistance is
claimed. Live RBAC, principal enablement, delegation and revocation must be
checked in an authoritative coherent view for each authorization decision.

## Verified Current State

- Rust edition 2024, MSRV 1.98, unsafe code forbidden.
- `Principal` owns issuer, subject, canonical `PrincipalId` of
  `{issuer}|{subject}`, external groups and typed mapped attributes.
  Configured issuers cannot contain `|`; subjects may contain it.
- A shared pure temporal eligibility function exists, with boundary tests.
- An immutable keyring owns `SecretBox<[u8;32]>` material. Explicit key IDs
  are 1..64 bytes of ASCII letters/digits/underscore/hyphen. Duplicate IDs
  reject. Encryption selects only the configured active key. Decryption
  selects exactly the referenced key. Decrypt-only rings support rotation.
  Debug redacts material; errors are static; no key generation or file I/O.
- A bounded in-memory `SessionIdentityEvidence` exists. Capture checks
  canonical identity, supported attribute forms and temporal eligibility.
  It exposes no serialization and grants no permissions. Identity strings
  are at most 4096 UTF-8 bytes each, groups at most 1024, attributes at most
  128, names at most 256 bytes, list elements at most 1024. A separate 64KiB
  logical payload budget exists. This is not an encoded-size bound.
- `chacha20poly1305 =0.11.0` is acquired with default features disabled and
  `alloc` plus `zeroize` enabled. Resolved `aead` is 0.6.1. Acquired source
  provides `KeyInit::new_from_slice`, `XNonce = Array<u8,U24>`, `Aead` with
  `Payload` AAD, and `ZeroizeOnDrop`. The implementation authenticates before
  decrypting. Existing `getrandom 0.4.3` provides fallible OS `fill`.
- No encrypted DTO codec, persistent session rows, browser callback,
  cookie authentication or live local-authorization integration exists.
  Those remain enablement gates; the next slice must not enable them.

## Questions

1. What is the smallest useful next public Rust seam for bounded byte-level
   AEAD encryption/decryption, separately from DTO parsing and storage?
   Specify ownership of plaintext, encrypted bytes, keys and expected context.
2. Recommend a concrete bounded envelope and canonical AAD format. Identify
   ambiguity, versioning, transplantation and key-rotation failure modes.
3. Which validation and resource bounds must run before allocation or crypto?
   What must a caller still check after successful byte decryption?
4. Recommend public-seam behavioral tests for round trips, random nonces,
   individual context substitutions, tampering, versions/key IDs, exact size
   boundaries, rotation and secret-safe errors/debug output. Distinguish
   residual testing gaps from reasons not to implement this isolated slice.
5. Identify any fundamental blocker to this limited next slice. Do not expand
   it into an authorization server, refresh-token system or enabled login.

Return high-confidence findings and minimal recommendations. Do not assume
unimplemented future gates already pass.
