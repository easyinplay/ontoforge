//! Bounded in-memory identity evidence for browser sessions (ADR 0033).
//!
//! A validated snapshot of the minimal identity an encrypted session DTO
//! carries; `session_codec` provides its encode-only serialization and
//! `session_snapshot` the context-bound sealed round-trip (persistence is
//! storage-owned). This module itself owns no serialization,
//! crypto, persistence or auth enablement. `format_version` is the DTO
//! version consumed by
//! `session_codec::encode_identity_evidence` (SIED v1); capture-time validity
//! says nothing about validity at later use.
//!
//! CALLERS must independently verify the ID-token identity and its source
//! timestamps and derive `policy_fingerprint` from trusted configuration.
//! `capture` validates shape, types and temporal eligibility only: it cannot
//! attest IdP authenticity, current authoritative revocation, current policy
//! contents or future eligibility. A returned value grants no permissions.

use ontoforge_expr::rowpred::{AttrValue, Scalar};

use crate::session::SessionTimeline;
use crate::{Principal, PrincipalId};

/// Maximum UTF-8 bytes for issuer, subject, one group or one string value.
pub const MAX_STRING_BYTES: usize = 4096;
/// UTF-8 byte range for an attribute name.
pub const MAX_ATTR_NAME_BYTES: usize = 256;
/// Maximum external group count.
pub const MAX_EXTERNAL_GROUPS: usize = 1024;
/// Maximum attribute count.
pub const MAX_ATTRS: usize = 128;
/// Maximum elements per attribute list.
pub const MAX_LIST_ELEMENTS: usize = 1024;
/// Maximum aggregate logical payload (see module docs): text bytes plus 8
/// per integer and 1 per boolean. NOT the future ciphertext bound.
pub const MAX_AGGREGATE_BYTES: usize = 65536;

/// Evidence timestamps captured at session creation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdentityEvidenceTimes {
    /// `iat` of the verified identity evidence.
    pub issued_at: i64,
    /// When the evidence was verified by us.
    pub verified_at: i64,
    /// `exp` of the identity evidence.
    pub token_expires_at: i64,
}

/// Capture rejection: closed, static, never carrying input values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum IdentityEvidenceError {
    /// Issuer/subject empty, issuer contains `|` or id does not match parts.
    #[error("identity evidence is invalid")]
    InvalidIdentity,
    /// Attribute type is not one of the supported mapped forms.
    #[error("identity evidence attributes are unsupported")]
    InvalidAttributes,
    /// A count, length or the aggregate payload exceeds the capture bound.
    #[error("identity evidence exceeds the capture bound")]
    TooLarge,
    /// The supplied timeline is revoked, malformed or expired at `now`.
    #[error("identity evidence timeline is not eligible")]
    InvalidTimeline,
}

/// Captured identity evidence: owned, bounded, redacted.
pub struct SessionIdentityEvidence {
    principal: Principal,
    times: IdentityEvidenceTimes,
    policy_fingerprint: [u8; 32],
}

impl SessionIdentityEvidence {
    /// Captures validated evidence. Fails closed on any ineligible timeline,
    /// malformed identity, unsupported attribute or size violation.
    ///
    /// The caller must have independently verified the identity evidence and
    /// its timestamps; the returned value attests only to shape and capture-
    /// time temporal eligibility, never to authenticity or later validity.
    ///
    /// # Errors
    /// [`IdentityEvidenceError`] per the closed variants above.
    pub fn capture(
        principal: Principal,
        timeline: &SessionTimeline,
        policy_fingerprint: [u8; 32],
        now: i64,
    ) -> Result<Self, IdentityEvidenceError> {
        crate::session::check_session_time(timeline, now)
            .map_err(|_| IdentityEvidenceError::InvalidTimeline)?;
        // Count and byte bounds run on the owned input before the canonical
        // id reconstruction or any temporary allocation.
        let mut remaining = MAX_AGGREGATE_BYTES;
        let mut charge = |n: usize| {
            remaining = remaining
                .checked_sub(n)
                .ok_or(IdentityEvidenceError::TooLarge)?;
            Ok(())
        };
        if principal.issuer.len() > MAX_STRING_BYTES || principal.subject.len() > MAX_STRING_BYTES {
            return Err(IdentityEvidenceError::TooLarge);
        }
        charge(principal.issuer.len())?;
        charge(principal.subject.len())?;
        if principal.groups.len() > MAX_EXTERNAL_GROUPS {
            return Err(IdentityEvidenceError::TooLarge);
        }
        for group in &principal.groups {
            if group.len() > MAX_STRING_BYTES {
                return Err(IdentityEvidenceError::TooLarge);
            }
            charge(group.len())?;
        }
        let mut attr_count = 0usize;
        for (name, value) in principal.attrs.iter() {
            attr_count += 1;
            if attr_count > MAX_ATTRS || name.is_empty() || name.len() > MAX_ATTR_NAME_BYTES {
                return Err(IdentityEvidenceError::TooLarge);
            }
            charge(name.len())?;
            match value {
                AttrValue::Null => {}
                AttrValue::Scalar(Scalar::String(s)) => {
                    if s.len() > MAX_STRING_BYTES {
                        return Err(IdentityEvidenceError::TooLarge);
                    }
                    charge(s.len())?;
                }
                AttrValue::Scalar(Scalar::Int(_)) => charge(8)?,
                AttrValue::Scalar(Scalar::Bool(_)) => charge(1)?,
                AttrValue::Scalar(Scalar::Double(_) | Scalar::Null) => {
                    return Err(IdentityEvidenceError::InvalidAttributes);
                }
                AttrValue::List(items) => {
                    if items.len() > MAX_LIST_ELEMENTS {
                        return Err(IdentityEvidenceError::TooLarge);
                    }
                    if items.iter().all(|e| matches!(e, Scalar::String(_))) {
                        for e in items {
                            let Scalar::String(s) = e else { unreachable!() };
                            if s.len() > MAX_STRING_BYTES {
                                return Err(IdentityEvidenceError::TooLarge);
                            }
                            charge(s.len())?;
                        }
                    } else if items.iter().all(|e| matches!(e, Scalar::Int(_))) {
                        charge(8usize.saturating_mul(items.len()))?;
                    } else if !items.is_empty() {
                        return Err(IdentityEvidenceError::InvalidAttributes);
                    }
                }
            }
        }
        if principal.issuer.is_empty()
            || principal.subject.is_empty()
            || principal.issuer.contains('|')
            || principal.id != PrincipalId::new(&principal.issuer, &principal.subject)
        {
            return Err(IdentityEvidenceError::InvalidIdentity);
        }
        Ok(Self {
            principal,
            times: IdentityEvidenceTimes {
                issued_at: timeline.issued_at,
                verified_at: timeline.verified_at,
                token_expires_at: timeline.token_expires_at,
            },
            policy_fingerprint,
        })
    }

    /// The captured principal (verbatim groups and attrs).
    #[must_use]
    pub fn principal(&self) -> &Principal {
        &self.principal
    }

    /// Evidence timestamps.
    #[must_use]
    pub fn times(&self) -> IdentityEvidenceTimes {
        self.times
    }

    /// Versioned policy fingerprint bound at capture.
    #[must_use]
    pub fn policy_fingerprint(&self) -> &[u8; 32] {
        &self.policy_fingerprint
    }

    /// Format version consumed by the SIED v1 encoder. Always `1`.
    #[must_use]
    pub fn format_version(&self) -> u8 {
        1
    }
}

impl std::fmt::Debug for SessionIdentityEvidence {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SessionIdentityEvidence([redacted])")
    }
}
