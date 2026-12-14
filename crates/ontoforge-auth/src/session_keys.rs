//! Deployment-provisioned snapshot keyring (ADR 0033, slice B3b).
//!
//! An immutable, in-memory registry of provisioned snapshot keys, separate from
//! development signing keys, CSRF roots and query/version keys. No key
//! generation, file access, crypto, identity decoding, persistence or
//! configuration/API exposure in this slice.

use std::collections::BTreeMap;

use secrecy::SecretBox;

/// Identifier of a snapshot key: 1..=64 bytes of `[A-Za-z0-9_-]`, verbatim.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SnapshotKeyId(String);

impl SnapshotKeyId {
    /// Parses an identifier. No trimming, normalization or path semantics.
    pub fn parse(raw: &str) -> Result<Self, SnapshotKeyError> {
        let valid = (1..=64).contains(&raw.len())
            && raw
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
        if !valid {
            return Err(SnapshotKeyError::InvalidKeyId);
        }
        Ok(Self(raw.to_owned()))
    }

    /// The exact identifier as supplied.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Errors of the snapshot keyring seam. Messages never contain input values.
#[derive(Debug, Copy, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SnapshotKeyError {
    /// Key id failed the charset/length rules.
    #[error("snapshot key id is invalid")]
    InvalidKeyId,
    /// Two keys carry the same id.
    #[error("snapshot key id is duplicated")]
    DuplicateKeyId,
    /// The configured active id is absent from the ring.
    #[error("active snapshot key id is not in the keyring")]
    UnknownActiveKey,
    /// No active key is configured.
    #[error("no active snapshot key")]
    MissingActiveKey,
    /// The referenced key id is not in the ring.
    #[error("snapshot key id is unknown")]
    UnknownKey,
}

/// A provisioned snapshot key. Material stays owned by `SecretBox`; there is no
/// Clone, no serialization and no formatting of the secret bytes.
pub struct SnapshotKey {
    id: SnapshotKeyId,
    material: SecretBox<[u8; 32]>,
}

impl SnapshotKey {
    /// Wraps an already-provisioned key. Length is enforced by the
    /// `SecretBox<[u8; 32]>` type, never truncated or padded.
    pub fn new(id: SnapshotKeyId, material: SecretBox<[u8; 32]>) -> Self {
        Self { id, material }
    }

    /// The key's identifier.
    pub fn id(&self) -> &SnapshotKeyId {
        &self.id
    }

    /// The secret material handle — a crypto caller must still
    /// `ExposeSecret` explicitly. Never returns raw bytes.
    pub fn material(&self) -> &SecretBox<[u8; 32]> {
        &self.material
    }
}

impl std::fmt::Debug for SnapshotKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SnapshotKey")
            .field("id", &self.id)
            .field("material", &"[redacted]")
            .finish()
    }
}

/// Immutable registry of provisioned snapshot keys. `None` active means
/// decrypt-only operation; no key is selected implicitly.
pub struct SnapshotKeyRing {
    active: Option<SnapshotKeyId>,
    keys: BTreeMap<SnapshotKeyId, SnapshotKey>,
}

impl SnapshotKeyRing {
    /// Builds a ring. Rejects duplicate ids (even with equal key bytes) and an
    /// active id absent from the map.
    pub fn new(
        active: Option<SnapshotKeyId>,
        keys: Vec<SnapshotKey>,
    ) -> Result<Self, SnapshotKeyError> {
        let mut map = BTreeMap::new();
        for key in keys {
            if map.insert(key.id.clone(), key).is_some() {
                return Err(SnapshotKeyError::DuplicateKeyId);
            }
        }
        if let Some(ref id) = active
            && !map.contains_key(id)
        {
            return Err(SnapshotKeyError::UnknownActiveKey);
        }
        Ok(Self { active, keys: map })
    }

    /// The configured active key for encryption; `None` active is an error.
    pub fn for_encryption(&self) -> Result<&SnapshotKey, SnapshotKeyError> {
        let id = self
            .active
            .as_ref()
            .ok_or(SnapshotKeyError::MissingActiveKey)?;
        self.keys.get(id).ok_or(SnapshotKeyError::UnknownActiveKey)
    }

    /// The referenced key for decryption; never falls back.
    pub fn for_decryption(&self, id: &SnapshotKeyId) -> Result<&SnapshotKey, SnapshotKeyError> {
        self.keys.get(id).ok_or(SnapshotKeyError::UnknownKey)
    }
}

impl std::fmt::Debug for SnapshotKeyRing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SnapshotKeyRing")
            .field("active", &self.active)
            .field("keys", &self.keys.keys().collect::<Vec<_>>())
            .finish()
    }
}
