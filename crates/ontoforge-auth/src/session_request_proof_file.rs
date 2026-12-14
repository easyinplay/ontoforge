//! Explicit, read-only assembly of trusted request-proof references.
//!
//! Operators must independently provision dedicated CSRF material. Different
//! path strings do not establish different files or bytes. No snapshot/query/
//! development key fallback, generation, startup caller or hot reload is added.

use camino::Utf8Path;
use ontoforge_engine::config::BrowserRequestProofConfig;

use self::RequestProofPolicyFileError as E;
use crate::raw_key_file::load_raw_key_file;
use crate::session_csrf::{CsrfKey, CsrfToken};
use crate::session_origin::OriginPolicy;
use crate::session_request_proof::{RequestProofVerificationError, verify_session_request_proof};

/// Closed errors with no input or underlying OS/parser diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RequestProofPolicyFileError {
    /// Trusted reference metadata is invalid.
    #[error("request proof policy configuration is invalid")]
    InvalidConfiguration,
    /// The provisioned file could not supply a raw key.
    #[error("request proof policy unavailable")]
    Unavailable,
}

/// An explicitly loaded policy; no runtime activation or automatic reload.
/// Owns its original key even if the provisioned file changes.
/// No key getter, cloning or serialization is provided.
pub struct RequestProofPolicy {
    origin: OriginPolicy,
    csrf_key: CsrfKey,
}

impl std::fmt::Debug for RequestProofPolicy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RequestProofPolicy([redacted])")
    }
}

impl RequestProofPolicy {
    /// Derives a delivery proof for the trusted opaque current session identifier.
    pub fn derive(&self, session_id: &[u8; 32]) -> CsrfToken {
        self.csrf_key.derive(session_id)
    }

    /// Checks all uncombined Origin and proof fields for the current session.
    /// Does not establish session liveness, authentication or authorization.
    ///
    /// # Errors
    /// [`RequestProofVerificationError`] for any rejected request proof.
    pub fn verify(
        &self,
        session_id: &[u8; 32],
        origin_values: &[&[u8]],
        csrf_values: &[&[u8]],
    ) -> Result<(), RequestProofVerificationError> {
        verify_session_request_proof(
            &self.origin,
            &self.csrf_key,
            session_id,
            origin_values,
            csrf_values,
        )
    }
}

/// Loads trusted references without generating keys or activating routes.
/// Relative paths resolve against `config_dir`; absolute paths and trusted
/// symlinks are allowed. References are not trimmed, canonicalized or sandboxed.
/// Reads exactly 32 raw bytes with a one-byte EOF probe, without text decoding.
///
/// # Errors
/// [`RequestProofPolicyFileError::InvalidConfiguration`] for an invalid Origin
/// or exactly empty file reference, checked before any filesystem operation.
/// [`RequestProofPolicyFileError::Unavailable`] for every file failure.
pub fn load_request_proof_policy(
    config: &BrowserRequestProofConfig,
    config_dir: &Utf8Path,
) -> Result<RequestProofPolicy, RequestProofPolicyFileError> {
    let origin = OriginPolicy::new(&config.origin).map_err(|_| E::InvalidConfiguration)?;
    if config.csrf_key_file.is_empty() {
        return Err(E::InvalidConfiguration);
    }
    // All metadata is validated before the first filesystem operation.
    let path = config_dir.join(&config.csrf_key_file);
    let material = load_raw_key_file(path.as_std_path()).map_err(|_| E::Unavailable)?;
    Ok(RequestProofPolicy {
        origin,
        csrf_key: CsrfKey::new(material),
    })
}
