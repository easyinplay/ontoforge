//! Explicit, read-only assembly of deployment snapshot key references.

use std::collections::BTreeSet;

use camino::Utf8Path;
use ontoforge_engine::config::BrowserSessionKeysConfig;

use self::SnapshotKeyRingFileError as E;
use crate::session_key_file::load_snapshot_key_file;
use crate::session_keys::{SnapshotKeyId, SnapshotKeyRing};

/// Closed errors: no input values, file contents or underlying diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SnapshotKeyRingFileError {
    /// Key reference metadata is invalid.
    #[error("snapshot keyring configuration is invalid")]
    InvalidConfiguration,
    /// A provisioned file could not supply a raw key.
    #[error("snapshot keyring unavailable")]
    Unavailable,
}

/// Loads trusted relative or absolute references without creating key files.
///
/// # Errors
///
/// Returns [`SnapshotKeyRingFileError::InvalidConfiguration`] for invalid
/// metadata, or [`SnapshotKeyRingFileError::Unavailable`] for file failures.
pub fn load_snapshot_keyring(
    config: &BrowserSessionKeysConfig,
    config_dir: &Utf8Path,
) -> Result<SnapshotKeyRing, SnapshotKeyRingFileError> {
    if config.files.iter().any(|entry| entry.file.is_empty()) {
        return Err(E::InvalidConfiguration);
    }
    let ids = config
        .files
        .iter()
        .map(|entry| SnapshotKeyId::parse(&entry.id).map_err(|_| E::InvalidConfiguration))
        .collect::<Result<Vec<_>, _>>()?;
    if ids.iter().collect::<BTreeSet<_>>().len() != ids.len() {
        return Err(E::InvalidConfiguration);
    }
    let active = config
        .active_key_id
        .as_deref()
        .map(SnapshotKeyId::parse)
        .transpose()
        .map_err(|_| E::InvalidConfiguration)?;
    if active.as_ref().is_some_and(|id| !ids.contains(id)) {
        return Err(E::InvalidConfiguration);
    }
    // All metadata is checked before the first file operation.
    let mut keys = Vec::new();
    for (entry, id) in config.files.iter().zip(ids) {
        let path = config_dir.join(&entry.file);
        keys.push(load_snapshot_key_file(id, path.as_std_path()).map_err(|_| E::Unavailable)?);
    }
    SnapshotKeyRing::new(active, keys).map_err(|_| E::InvalidConfiguration)
}
