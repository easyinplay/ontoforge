# B3d: Bounded Byte-Level Snapshot AEAD

Status: implemented and lead-accepted 2026-11-13; acceptance:
`B3d-AEAD-VERIFICATION.md`. ADR 0033 applies. This is
not a DTO codec, persistent session implementation or authentication gate.

## Review Disposition

Independent requirements-only review: `13-B3D-SECOND-OPINION-stdout.txt`.
Actual exported model: GPT-6.1 Sol Low Thinking; exit 0; no tool calls.
The lead read the complete review and adopted the isolated byte seam,
length-delimited AAD, separate AAD version, bounded encoded payload,
secret-buffer temporaries and redacted ciphertext wrapper. No substantive
architectural disagreement requires user arbitration.

The suggested 256KiB cap is adopted as an encoded-byte hard limit, not a
promise that every logically capturable identity fits. A later codec must
bound serialization and decoding independently. Epoch is an exact bounded
ASCII deployment identifier, rather than a new binary configuration format.
Header parsing borrows first; the existing keyring requires a validated owned
key ID, so at most 64 bytes are copied after complete packet bounds checks.

Native `plan-eng-review` skill lookup failed; no native workflow completion
is claimed. This is lead adjudication plus the specified-model security
consultation. Previously unavailable ralph-loop remains unavailable.

## Public Seam

New `ontoforge_auth::session_crypto` module:

- `SnapshotContext<'a>::new(deployment_epoch: &'a str,
  session_digest: &'a [u8;32], principal_id: &'a PrincipalId,
  generation: u64, created_at: i64, absolute_expires_at: i64,
  policy_fingerprint: &'a [u8;32]) -> Result<Self, SnapshotCryptoError>`.
  Fields private, borrowed values immutable; Clone/Copy permitted, Debug
  constant/redacted. No serialization or public arbitrary-AAD/nonce input.
- `seal_snapshot(keys: &SnapshotKeyRing, expected: &SnapshotContext<'_>,
  plaintext: &SecretBox<Vec<u8>>) -> Result<EncryptedSnapshot, SnapshotCryptoError>`.
- `open_snapshot(keys: &SnapshotKeyRing, expected: &SnapshotContext<'_>,
  envelope: &[u8]) -> Result<SecretBox<Vec<u8>>, SnapshotCryptoError>`.
- `EncryptedSnapshot` privately owns bytes; `as_bytes(&self) -> &[u8]`.
  No Clone/Serialize/Display; constant/redacted Debug.
- Closed static errors: InvalidContext, TooLarge, InvalidEnvelope,
  UnsupportedVersion, KeyUnavailable, EntropyUnavailable,
  AuthenticationFailed, EncryptionFailed. No input values/nested errors.

The caller must independently establish the context's provenance. No clocks,
permission grants, identity refresh, database reads/writes or routes here.
Successful open may return temporally expired bytes; later decoding and the
shared temporal/live-authorization gates must reject their use.

## Context Validation

Epoch: 1..64 ASCII bytes `[A-Za-z0-9_-]`, exact, without normalization.
Principal ID: first `|` separates nonempty issuer/subject; each at most
4096 UTF-8 bytes. Subjects may contain further `|`. No issuer verification
or normalization is performed by this crypto module.
Digest/fingerprint are exactly 32 bytes by type. Generation is a full u64;
storage must later enforce its own representable range. Creation is
nonnegative integral Unix seconds; absolute expiry must be greater.
No current-time eligibility check is implied.

All variable lengths and canonical representations are checked before
allocation. The immutable checked context bounds the subsequent AAD.

## Frozen V1 Byte Contract

Envelope in order:

1. Four magic bytes `OSIE`.
2. One envelope-version byte `1`.
3. One key-ID-length byte, 1..64.
4. That many exact ASCII key-ID bytes.
5. A fresh 24-byte OS-random XChaCha nonce.
6. Ciphertext with a postfix 16-byte Poly1305 tag.

There are no optional fields, algorithm choices, compression or trailing
metadata. Every remaining byte belongs to ciphertext/tag.
Public limits: `MAX_SNAPSHOT_PLAINTEXT_BYTES = 262144`;
`MAX_SNAPSHOT_ENVELOPE_BYTES = 262254`.
Empty plaintext is allowed at the byte seam, not necessarily by the DTO.

AAD has eleven fields in this order. Each field is a u32 big-endian byte
length followed by its bytes:

1. Fixed purpose `ontoforge/browser-session-identity` (34 bytes).
2. AAD schema version, one byte `1`.
3. Envelope version, one byte `1`.
4. Exact key ID from the validated selector.
5. Expected deployment epoch ASCII bytes.
6. Expected session digest (32 bytes).
7. Expected canonical principal ID UTF-8 bytes.
8. Expected generation as eight u64 big-endian bytes.
9. Expected creation as eight i64 big-endian bytes.
10. Expected absolute expiry as eight i64 big-endian bytes.
11. Expected policy fingerprint (32 bytes).

Maximum AAD length is 8489 bytes. No header-provided session/principal/policy
data replaces expected context. A fixed parser validates magic/version;
length framing authenticates the key-ID length as well as its contents.

## Implementation Rules

- Parse total length, header availability, ID length/charset, complete nonce,
  minimum tag and ciphertext maximum before proportional allocation or crypto.
  Also check body <=262160 even when a short key ID leaves overall packet
  below the maximum. Use checked slices/arithmetic; no panic on bad input.
- Resolve exactly one key through the existing keyring. Only active key
  issues new bytes; absent/unknown key is KeyUnavailable, without fallback.
- Use acquired XChaCha20Poly1305 and existing fallible `getrandom::fill`.
  No caller-supplied production nonce, deterministic nonce or key generation.
- Use the nondeprecated AeadInOut in-place methods with temporaries owned by
  SecretBox<Vec<u8>> and explicit ExposeSecret/ExposeSecretMut. Allocate scratch
  capacity for tag before copying plaintext, so buffer growth does not free
  an unwiped plaintext allocation. Decryption scratch is wrapped before the
  operation; only authenticated success returns it. Do not clone plaintext
  into ordinary printable buffers or log anything.
- Cipher stored key drops zeroized under the enabled feature. This is not
  a claim that every CPU register or third-party derived MAC state is wiped.
- Split implementation into a facade and private context/parser helpers only
  when useful for locality; avoid unrelated abstractions or future integration.

## Public Test Acceptance

Vertical TDD, one behavior then minimal implementation, actual exit logs.
Only the first missing-module compile RED is allowed; subsequent REDs must
exercise behavior. Coverage already green is recorded honestly.

- Binary/empty/exact-max round trips; plaintext max-1/max/max+1.
- Repeated seal produces different 24-byte nonces and independently opens.
  This is not a statistical proof or a simulated RNG-outage test.
- Substitute every expected context field independently; include pipe-bearing
  subjects. Changed key ID mapped to identical material must also fail.
- Cross-field framing collision: key ID `a`, epoch `bc` vs key ID `ab`,
  epoch `c`, same key bytes and other context; modified packet must fail.
- Each nonce/ciphertext/tag mutation, append, truncation; unknown version,
  invalid magic/ID/length, too-short tag, oversized body and overall envelope.
- Key IDs at 1/64 bytes and malformed 0/65; context epoch and identity bounds,
  creation/expiry ordering; integer encoding at u64::MAX/i64::MAX.
- Retained old key opens old bytes, new active key writes new bytes, removal/
  wrong material/unknown ID/decrypt-only/empty ring fail without fallback.
- Secret-safe Debug and static errors. Canary failures must not print values.
- An independently framed literal AAD fixture encrypts through the underlying
  crate, then opens through this public seam. Do not call production AAD
  helpers to manufacture expected bytes.

For that fixture: key `k1`, material `[0x4b;32]`, nonce `[0x4e;24]`,
epoch `e1`, digest `[0x44;32]`, principal `iss|sub`, generation 1,
creation 100, expiry 1000, fingerprint `[0x50;32]`, plaintext `fixture-v1`.
Hand-framed AAD must be exactly 179 bytes; envelope prefix is
`OSIE\x01\x02k1` followed by nonce and crate-produced ciphertext/tag.
The numeric frames use eight-byte values 1, 100 and 1000 in that order.

## Evidence And Remaining Gates

Raw `B3d-AEAD-TDD.log`, `B3d-AEAD-FINAL.log`; verification
`B3d-AEAD-VERIFICATION.md`. Narrow final gates: this seam's integration tests,
fmt, clippy for changed targets, diff-check. One combined auth-session
regression gate only after review. No OAuth/server/full-workspace reruns.

No caller learns current permissions from this module. Bounded DTO decoding,
inside-DTO identity/context checks, policy derivation, storage/restart/
revocation/concurrency, ID-token callback and CSRF remain enablement gates.
Parser fuzzing, forced OS-entropy-failure testing, memory-erasure assurance
and independent cryptographic certification are not claimed by this slice.
