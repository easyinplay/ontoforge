//! Bounded byte-level snapshot AEAD (slice B3d, `13-B3D-AEAD.md`, ADR 0033).
//!
//! Byte envelopes only: this module seals opaque plaintext bytes into the
//! frozen `OSIE` v1 format and opens them again under an expected context.
//! It is NOT a DTO codec, session validator, persistence layer or
//! authentication gate. The caller must independently establish context
//! provenance; a successful open may return temporally expired bytes and
//! grants no permissions.

use chacha20poly1305::aead::AeadInOut;
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce};
use secrecy::{ExposeSecret, ExposeSecretMut, SecretBox};

use crate::PrincipalId;
use crate::session_keys::{SnapshotKey, SnapshotKeyId, SnapshotKeyRing};

const MAGIC: &[u8; 4] = b"OSIE";
const VERSION: u8 = 1;
const TAG_BYTES: usize = 16;
const NONCE_BYTES: usize = 24;
const PURPOSE: &[u8] = b"ontoforge/browser-session-identity";
const MAX_AAD_BYTES: usize = 8489;

/// Maximum plaintext bytes accepted by the byte seam.
pub const MAX_SNAPSHOT_PLAINTEXT_BYTES: usize = 262_144;
/// Maximum total envelope bytes.
pub const MAX_SNAPSHOT_ENVELOPE_BYTES: usize = 262_254;

/// Closed errors; static messages, no input values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SnapshotCryptoError {
    /// Context values violate the checked bounds.
    #[error("snapshot context is invalid")]
    InvalidContext,
    /// Plaintext or envelope exceeds a byte bound.
    #[error("snapshot exceeds the byte bound")]
    TooLarge,
    /// Envelope framing is malformed.
    #[error("snapshot envelope is malformed")]
    InvalidEnvelope,
    /// Envelope version is not `1`.
    #[error("snapshot envelope version is unsupported")]
    UnsupportedVersion,
    /// No usable key exists for the operation.
    #[error("snapshot key is unavailable")]
    KeyUnavailable,
    /// OS entropy could not supply a nonce.
    #[error("entropy is unavailable")]
    EntropyUnavailable,
    /// Ciphertext failed authentication.
    #[error("snapshot authentication failed")]
    AuthenticationFailed,
    /// Encryption could not be completed.
    #[error("snapshot encryption failed")]
    EncryptionFailed,
}

/// Expected session context bound into the AAD. The caller supplies these
/// values from trusted configuration and authoritative session state; this
/// type only checks their shape, not their provenance.
#[derive(Clone, Copy)]
pub struct SnapshotContext<'a> {
    deployment_epoch: &'a str,
    session_digest: &'a [u8; 32],
    principal_id: &'a PrincipalId,
    generation: u64,
    created_at: i64,
    absolute_expires_at: i64,
    policy_fingerprint: &'a [u8; 32],
}

impl<'a> SnapshotContext<'a> {
    /// Builds a checked context.
    ///
    /// # Errors
    /// [`SnapshotCryptoError::InvalidContext`] on any violation.
    pub fn new(
        deployment_epoch: &'a str,
        session_digest: &'a [u8; 32],
        principal_id: &'a PrincipalId,
        generation: u64,
        created_at: i64,
        absolute_expires_at: i64,
        policy_fingerprint: &'a [u8; 32],
    ) -> Result<Self, SnapshotCryptoError> {
        let epoch_ok = (1..=64).contains(&deployment_epoch.len())
            && deployment_epoch
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
        let id = principal_id.as_str();
        // Reject before scanning: a canonical id is at most 4096+1+4096.
        let id_ok = id.len() <= 8193
            && match id.split_once('|') {
                Some((iss, sub)) => {
                    !iss.is_empty() && !sub.is_empty() && iss.len() <= 4096 && sub.len() <= 4096
                }
                None => false,
            };
        if !epoch_ok || !id_ok || created_at < 0 || absolute_expires_at <= created_at {
            return Err(SnapshotCryptoError::InvalidContext);
        }
        Ok(Self {
            deployment_epoch,
            session_digest,
            principal_id,
            generation,
            created_at,
            absolute_expires_at,
            policy_fingerprint,
        })
    }

    /// Exact issuer/subject/fingerprint comparison for the typed snapshot
    /// seam. Splits the expected id on its first `|` only; allocates nothing.
    pub(crate) fn identity_matches(
        &self,
        issuer: &str,
        subject: &str,
        fingerprint: &[u8; 32],
    ) -> bool {
        let Some((exp_iss, exp_sub)) = self.principal_id.as_str().split_once('|') else {
            return false;
        };
        exp_iss == issuer && exp_sub == subject && self.policy_fingerprint == fingerprint
    }

    /// Immutable session lifetime bound at seal time: `(created_at,
    /// absolute_expires_at)`.
    pub(crate) fn session_lifetime(&self) -> (i64, i64) {
        (self.created_at, self.absolute_expires_at)
    }
}

impl std::fmt::Debug for SnapshotContext<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SnapshotContext([redacted])")
    }
}

/// Owned sealed bytes. No plaintext, no Clone/Display.
pub struct EncryptedSnapshot {
    bytes: Vec<u8>,
}

impl EncryptedSnapshot {
    /// The complete envelope for storage.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }
}

impl std::fmt::Debug for EncryptedSnapshot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("EncryptedSnapshot([redacted])")
    }
}

fn field(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend_from_slice(
        &u32::try_from(bytes.len())
            .expect("AAD field is bounded")
            .to_be_bytes(),
    );
    out.extend_from_slice(bytes);
}

fn aad(ctx: &SnapshotContext<'_>, key_id: &SnapshotKeyId) -> Vec<u8> {
    let mut out = Vec::with_capacity(MAX_AAD_BYTES);
    field(&mut out, PURPOSE);
    field(&mut out, &[1]);
    field(&mut out, &[VERSION]);
    field(&mut out, key_id.as_str().as_bytes());
    field(&mut out, ctx.deployment_epoch.as_bytes());
    field(&mut out, ctx.session_digest);
    field(&mut out, ctx.principal_id.as_str().as_bytes());
    field(&mut out, &ctx.generation.to_be_bytes());
    field(&mut out, &ctx.created_at.to_be_bytes());
    field(&mut out, &ctx.absolute_expires_at.to_be_bytes());
    field(&mut out, ctx.policy_fingerprint);
    out
}

fn cipher_for(key: &SnapshotKey) -> Result<XChaCha20Poly1305, SnapshotCryptoError> {
    XChaCha20Poly1305::new_from_slice(key.material().expose_secret())
        .map_err(|_| SnapshotCryptoError::KeyUnavailable)
}

/// Seals `plaintext` under the keyring's active key and `expected` context.
///
/// # Errors
/// [`SnapshotCryptoError`] per the closed variants.
pub fn seal_snapshot(
    keys: &SnapshotKeyRing,
    expected: &SnapshotContext<'_>,
    plaintext: &SecretBox<Vec<u8>>,
) -> Result<EncryptedSnapshot, SnapshotCryptoError> {
    let pt = plaintext.expose_secret();
    if pt.len() > MAX_SNAPSHOT_PLAINTEXT_BYTES {
        return Err(SnapshotCryptoError::TooLarge);
    }
    let key = keys
        .for_encryption()
        .map_err(|_| SnapshotCryptoError::KeyUnavailable)?;
    let mut nonce_bytes = [0u8; NONCE_BYTES];
    getrandom::fill(&mut nonce_bytes).map_err(|_| SnapshotCryptoError::EntropyUnavailable)?;
    let nonce = XNonce::from(nonce_bytes);
    let aad = aad(expected, key.id());
    let cipher = cipher_for(key)?;
    // Capacity for the postfix tag is reserved before copying plaintext so
    // growth never frees an unwiped plaintext allocation.
    let mut scratch = SecretBox::new(Box::new(Vec::with_capacity(pt.len() + TAG_BYTES)));
    scratch.expose_secret_mut().extend_from_slice(pt);
    cipher
        .encrypt_in_place(&nonce, &aad, scratch.expose_secret_mut())
        .map_err(|_| SnapshotCryptoError::EncryptionFailed)?;
    let body = scratch.expose_secret();
    let kid = key.id().as_str().as_bytes();
    let mut out = Vec::with_capacity(4 + 1 + 1 + kid.len() + NONCE_BYTES + body.len());
    out.extend_from_slice(MAGIC);
    out.push(VERSION);
    out.push(u8::try_from(kid.len()).expect("key id is bounded"));
    out.extend_from_slice(kid);
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(body);
    Ok(EncryptedSnapshot { bytes: out })
}

/// Opens `envelope` under `expected` context. Returns authenticated plaintext
/// owned by `SecretBox`; only successful authentication returns it.
///
/// # Errors
/// [`SnapshotCryptoError`] per the closed variants.
pub fn open_snapshot(
    keys: &SnapshotKeyRing,
    expected: &SnapshotContext<'_>,
    envelope: &[u8],
) -> Result<SecretBox<Vec<u8>>, SnapshotCryptoError> {
    if envelope.len() > MAX_SNAPSHOT_ENVELOPE_BYTES {
        return Err(SnapshotCryptoError::TooLarge);
    }
    if envelope.len() < 4 + 1 + 1 + NONCE_BYTES + TAG_BYTES {
        return Err(SnapshotCryptoError::InvalidEnvelope);
    }
    if &envelope[..4] != MAGIC {
        return Err(SnapshotCryptoError::InvalidEnvelope);
    }
    if envelope[4] != VERSION {
        return Err(SnapshotCryptoError::UnsupportedVersion);
    }
    let kid_len = usize::from(envelope[5]);
    if kid_len == 0 || kid_len > 64 {
        return Err(SnapshotCryptoError::InvalidEnvelope);
    }
    let head = 4 + 1 + 1 + kid_len;
    if envelope.len() < head + NONCE_BYTES + TAG_BYTES {
        return Err(SnapshotCryptoError::InvalidEnvelope);
    }
    let nonce_start = head;
    let body = &envelope[nonce_start + NONCE_BYTES..];
    if body.len() > MAX_SNAPSHOT_PLAINTEXT_BYTES + TAG_BYTES {
        return Err(SnapshotCryptoError::TooLarge);
    }
    // All packet bounds verified above; at most 64 bytes are copied for the
    // owned key-id parse the keyring requires.
    let kid = SnapshotKeyId::parse(
        std::str::from_utf8(&envelope[6..head])
            .map_err(|_| SnapshotCryptoError::InvalidEnvelope)?,
    )
    .map_err(|_| SnapshotCryptoError::InvalidEnvelope)?;
    let key = keys
        .for_decryption(&kid)
        .map_err(|_| SnapshotCryptoError::KeyUnavailable)?;
    let aad = aad(expected, &kid);
    let cipher = cipher_for(key)?;
    let nonce = XNonce::try_from(&envelope[nonce_start..nonce_start + NONCE_BYTES])
        .map_err(|_| SnapshotCryptoError::InvalidEnvelope)?;
    let mut scratch = SecretBox::new(Box::new(body.to_vec()));
    cipher
        .decrypt_in_place(&nonce, &aad, scratch.expose_secret_mut())
        .map_err(|_| SnapshotCryptoError::AuthenticationFailed)?;
    Ok(scratch)
}
