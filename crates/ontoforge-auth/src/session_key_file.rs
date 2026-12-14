//! Read-only raw-32-byte deployment key file entry (ADR 0033, slice B3g).
//!
//! `load_snapshot_key_file` reads exactly 32 raw bytes from an operator-
//! provisioned path into `SecretBox<[u8; 32]>` and hands the material to
//! `SnapshotKey::new`. No hex/base64, PEM, text decoding, trimming, padding,
//! generation, fallback or keyring wiring. The path is a trusted bootstrap
//! input already resolved by the caller; operator symlinks to a regular
//! file are followed, matching existing secret-mount deployments.
//!
//! This loader reads at most 33 bytes, keeps key material off ordinary
//! `Vec`/`String`/stack buffers, and does not defend a hostile filesystem,
//! permissions/ACLs or swap.
//!
//! Exactly-32-byte content loads verbatim: the loader cannot tell whether
//! ASCII-looking bytes were meant as hex/base64 text rather than raw key
//! material, and it does not try to detect or reject encodings or entropy.
//! Deployers must provision raw binary key bytes.

use std::path::Path;

use self::SnapshotKeyFileError as E;
use crate::raw_key_file::{RawKeyFileError, load_raw_key_file};
use crate::session_keys::{SnapshotKey, SnapshotKeyId};

/// Errors of the deployment key file entry. Static: no path, key id, OS
/// error or byte content is ever carried.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SnapshotKeyFileError {
    /// The file could not be opened or read, or an I/O operation failed.
    #[error("snapshot key file unavailable")]
    Unavailable,
    /// The path does not name a regular file.
    #[error("snapshot key file is not a regular file")]
    NotRegular,
    /// The file does not contain exactly 32 bytes.
    #[error("snapshot key file must contain exactly 32 bytes")]
    InvalidLength,
}

/// Loads one deployment key: exactly 32 raw bytes at `path` under `id`.
///
/// # Errors
///
/// [`SnapshotKeyFileError::Unavailable`] for open/read failures,
/// [`SnapshotKeyFileError::NotRegular`] for directories or other non-regular
/// files, [`SnapshotKeyFileError::InvalidLength`] for any size other than 32.
pub fn load_snapshot_key_file(
    id: SnapshotKeyId,
    path: &Path,
) -> Result<SnapshotKey, SnapshotKeyFileError> {
    let material = load_raw_key_file(path).map_err(|error| match error {
        RawKeyFileError::Unavailable => E::Unavailable,
        RawKeyFileError::NotRegular => E::NotRegular,
        RawKeyFileError::InvalidLength => E::InvalidLength,
    })?;
    Ok(SnapshotKey::new(id, material))
}
