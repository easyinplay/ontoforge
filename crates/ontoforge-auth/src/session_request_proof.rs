//! Pure Origin and session-bound CSRF proof composition; no HTTP activation.
//!
//! Success establishes only these checks, not session liveness, authentication
//! or authorization. HTTP extraction, method/route classification, credential
//! selection and runtime wiring remain the caller's responsibility.

use std::fmt;

use crate::session_csrf::CsrfKey;
use crate::session_origin::OriginPolicy;

/// One static, payload-free rejection for every request-proof failure.
#[derive(Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("session request proof verification failed")]
pub struct RequestProofVerificationError;

impl fmt::Debug for RequestProofVerificationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RequestProofVerificationError([redacted])")
    }
}

/// Requires a matching Origin and exactly one valid session-bound CSRF proof.
///
/// Pass a validated policy from trusted configuration, a dedicated provisioned
/// CSRF key, and the current authenticated session's trusted, stable opaque
/// 32-byte identifier. Supply **all uncombined** Origin and X-Of-Csrf field
/// values, preserving their exact bytes.
///
/// Checks Origin first, then proof cardinality, then the existing full-tag
/// verifier. Nothing is trimmed, normalized, split or tried against alternate
/// keys/sessions. Identical duplicate fields also fail.
///
/// Retains no inputs and adds no input-sized allocation. The underlying CSRF
/// verifier may allocate its bounded secret buffer. The whole check is not
/// constant time. This function neither activates routes nor establishes
/// session liveness, authentication or authorization.
///
/// # Errors
/// [`RequestProofVerificationError`] for every rejected Origin or proof,
/// without exposing which check failed or retaining an underlying error.
pub fn verify_session_request_proof(
    origin_policy: &OriginPolicy,
    csrf_key: &CsrfKey,
    session_id: &[u8; 32],
    origin_values: &[&[u8]],
    csrf_values: &[&[u8]],
) -> Result<(), RequestProofVerificationError> {
    origin_policy
        .verify(origin_values)
        .map_err(|_| RequestProofVerificationError)?;
    let [proof] = csrf_values else {
        return Err(RequestProofVerificationError);
    };
    csrf_key
        .verify(session_id, proof)
        .map_err(|_| RequestProofVerificationError)
}
