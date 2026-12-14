//! Typed identity snapshot seal/restore (ADR 0033, slice B3f).
//!
//! [`seal_identity_snapshot`](crate::session_snapshot::seal_identity_snapshot)
//! binds a captured
//! [`SessionIdentityEvidence`](crate::session_identity::SessionIdentityEvidence)
//! to an independent
//! [`SnapshotContext`](crate::session_crypto::SnapshotContext) and encrypts it
//! through the existing byte-level AEAD seam.
//! [`restore_identity_snapshot`](crate::session_snapshot::restore_identity_snapshot)
//! opens the
//! envelope, strictly validates the bounded `SIED` v1 plaintext, checks the
//! identity/policy binding against the independent context, applies the
//! shared temporal policy and rebuilds evidence through the checked capture
//! constructor.
//!
//! A successful restore attests only: authentic bytes under the given keys,
//! a well-formed bounded DTO, identity/policy agreement with the expected
//! context, and temporal eligibility at the supplied `now`. It does NOT
//! attest that the principal is currently enabled, authorized, a local
//! member, covered by live grants or allowed any access. Callers must read
//! the envelope and all `SessionRestoreState` fields from one authoritative
//! consistent row view and derive the epoch and policy fingerprint from
//! trusted configuration; mixing row revisions is a caller error that AEAD
//! cannot repair.
//!
//! Memory discipline: the plaintext stays inside a `SecretBox` for the whole
//! validation scan; owned identity collections are created only after
//! format, context and temporal checks pass. Returned `Principal`/`Attrs`
//! values and rejection paths are not recursively zeroized, and stack,
//! register, swap or core-dump remnants are outside this module's guarantee.
//! Keyring/tree allocations may abort on OOM; not every allocation failure
//! is recoverable.

mod cursor;
mod parse;
mod value;

use secrecy::ExposeSecret;

use crate::session::SessionTimeline;
use crate::session::check_session_time;
use crate::session_codec::{IdentityEncodeError, encode_identity_evidence};
use crate::session_crypto::{EncryptedSnapshot, SnapshotContext, open_snapshot, seal_snapshot};
use crate::session_identity::SessionIdentityEvidence;
use crate::session_keys::SnapshotKeyRing;

/// Mutable per-session row state supplied by the caller at restore time.
/// Values come from the same authoritative row as the stored envelope; the
/// type is not a provenance proof.
#[derive(Clone, Copy)]
pub struct SessionRestoreState {
    /// Last recorded activity timestamp (Unix seconds).
    pub last_activity_at: i64,
    /// Idle expiry timestamp (Unix seconds).
    pub idle_expires_at: i64,
    /// Revocation timestamp; `Some` rejects before any envelope parsing.
    pub revoked_at: Option<i64>,
}

impl std::fmt::Debug for SessionRestoreState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SessionRestoreState([redacted])")
    }
}

/// Errors of the typed snapshot seam. Closed, static, no input values or
/// wrapped lower-level errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum IdentitySnapshotError {
    /// The envelope failed AEAD framing or authentication.
    #[error("snapshot envelope rejected")]
    EnvelopeRejected,
    /// The plaintext DTO is malformed or exceeds a bound.
    #[error("snapshot evidence is invalid")]
    InvalidEvidence,
    /// DTO identity or policy does not match the expected context.
    #[error("snapshot context mismatch")]
    ContextMismatch,
    /// The session is revoked or fails temporal eligibility.
    #[error("snapshot session rejected")]
    SessionRejected,
    /// A recoverable allocation or crypto resource failed.
    #[error("snapshot resource unavailable")]
    ResourceUnavailable,
}

// The private parser's `Bad` has exactly one public meaning inside the
// format-validating walk.
impl From<cursor::Bad> for IdentitySnapshotError {
    fn from(_: cursor::Bad) -> Self {
        IdentitySnapshotError::InvalidEvidence
    }
}

/// Seals `evidence` under `expected` after checking that the DTO identity
/// and policy fingerprint match the context exactly.
///
/// No clock is read and no timestamp is renewed: resealing old evidence
/// keeps its original times and restore applies the same temporal rules.
///
/// # Errors
///
/// [`IdentitySnapshotError::ContextMismatch`] when issuer, subject or
/// fingerprint differ; [`IdentitySnapshotError::InvalidEvidence`] when the
/// encoder rejects value types, version or size; [`IdentitySnapshotError::
/// ResourceUnavailable`] for allocation or sealing failures.
pub fn seal_identity_snapshot(
    keys: &SnapshotKeyRing,
    expected: &SnapshotContext<'_>,
    evidence: &SessionIdentityEvidence,
) -> Result<EncryptedSnapshot, IdentitySnapshotError> {
    let p = evidence.principal();
    if !expected.identity_matches(&p.issuer, &p.subject, evidence.policy_fingerprint()) {
        return Err(IdentitySnapshotError::ContextMismatch);
    }
    let pt = encode_identity_evidence(evidence).map_err(|e| match e {
        IdentityEncodeError::TooLarge
        | IdentityEncodeError::UnsupportedValue
        | IdentityEncodeError::UnsupportedVersion => IdentitySnapshotError::InvalidEvidence,
        IdentityEncodeError::AllocationFailed | IdentityEncodeError::InternalInvariant => {
            IdentitySnapshotError::ResourceUnavailable
        }
    })?;
    seal_snapshot(keys, expected, &pt).map_err(|_| IdentitySnapshotError::ResourceUnavailable)
}

/// Opens `envelope` under `expected`, validates the `SIED` v1 DTO, checks
/// identity/policy binding and temporal eligibility at `now`, and rebuilds
/// evidence through the checked capture constructor.
///
/// `current.revoked_at = Some` rejects immediately (including future or
/// anomalous values) before any envelope work. All `open_snapshot` errors
/// fold to [`IdentitySnapshotError::EnvelopeRejected`]; format or bound
/// violations to [`IdentitySnapshotError::InvalidEvidence`]; DTO identity
/// or policy disagreement to [`IdentitySnapshotError::ContextMismatch`];
/// temporal denial to [`IdentitySnapshotError::SessionRejected`]. A rejection
/// by the checked capture constructor after a clean validation scan is
/// internal drift and maps to [`IdentitySnapshotError::ResourceUnavailable`].
///
/// # Errors
///
/// See variant documentation; no error carries envelope, identity or
/// plaintext values.
pub fn restore_identity_snapshot(
    keys: &SnapshotKeyRing,
    expected: &SnapshotContext<'_>,
    current: SessionRestoreState,
    now: i64,
    envelope: &[u8],
) -> Result<SessionIdentityEvidence, IdentitySnapshotError> {
    if current.revoked_at.is_some() {
        return Err(IdentitySnapshotError::SessionRejected);
    }
    let pt = open_snapshot(keys, expected, envelope)
        .map_err(|_| IdentitySnapshotError::EnvelopeRejected)?;
    let data: &[u8] = pt.expose_secret();
    let meta = parse::validate(data)?;
    if !expected.identity_matches(meta.issuer, meta.subject, &meta.fingerprint) {
        return Err(IdentitySnapshotError::ContextMismatch);
    }
    let (created_at, absolute_expires_at) = expected.session_lifetime();
    let timeline = SessionTimeline {
        issued_at: meta.issued_at,
        verified_at: meta.verified_at,
        created_at,
        last_activity_at: current.last_activity_at,
        token_expires_at: meta.token_expires_at,
        absolute_expires_at,
        idle_expires_at: current.idle_expires_at,
        revoked_at: None,
    };
    check_session_time(&timeline, now).map_err(|_| IdentitySnapshotError::SessionRejected)?;
    let principal = parse::materialize(data)?;
    SessionIdentityEvidence::capture(principal, &timeline, meta.fingerprint, now)
        .map_err(|_| IdentitySnapshotError::ResourceUnavailable)
}
