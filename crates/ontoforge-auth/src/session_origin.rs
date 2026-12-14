//! Pure configured Origin matching; no authentication or HTTP wiring.
//!
//! The expected origin must come from trusted configuration, never request
//! Host, Forwarded or X-Forwarded-* fields. This module does not load configuration
//! or infer defaults. Success neither authenticates nor authorizes a caller and
//! does not constitute complete CSRF protection.

use std::fmt;

/// One owned, canonical ASCII HTTP(S) origin from trusted configuration.
pub struct OriginPolicy {
    expected: String,
}

impl fmt::Debug for OriginPolicy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("OriginPolicy([redacted])")
    }
}

/// Static, payload-free configuration or request rejection.
#[derive(Debug, thiserror::Error)]
pub enum OriginPolicyError {
    /// The trusted configuration is not a supported canonical origin.
    #[error("invalid origin policy configuration")]
    InvalidConfiguration,
    /// The request does not contain exactly one matching Origin field.
    #[error("origin policy mismatch")]
    Mismatch,
}

impl OriginPolicy {
    /// Validates one canonical HTTP(S) origin, at most 2048 bytes, without I/O.
    ///
    /// Rejects wildcards, opaque origins, credentials, paths (including `/`),
    /// query/fragment components and noncanonical spellings rather than
    /// normalizing them. Canonical IPv4, IPv6, punycode and non-default ports
    /// are supported. No DNS resolution is performed.
    ///
    /// # Errors
    /// [`OriginPolicyError::InvalidConfiguration`] for unsupported input.
    pub fn new(expected: &str) -> Result<Self, OriginPolicyError> {
        if expected.len() > 2048 {
            return Err(OriginPolicyError::InvalidConfiguration);
        }
        let url =
            reqwest::Url::parse(expected).map_err(|_| OriginPolicyError::InvalidConfiguration)?;
        if !matches!(url.scheme(), "http" | "https")
            || url.host_str().is_some_and(|host| host.contains('*'))
            || url.origin().ascii_serialization() != expected
        {
            return Err(OriginPolicyError::InvalidConfiguration);
        }
        Ok(Self {
            expected: expected.to_owned(),
        })
    }

    /// Requires exactly one field byte-equal to the configured canonical origin.
    ///
    /// Supply all Origin field values without combining them. No parsing,
    /// normalization, allocation or traversal of additional fields occurs here.
    /// Comparison work is bounded by the configured length (at most 2048 bytes).
    /// Ordinary byte equality is intentional: Origin is not a secret MAC.
    ///
    /// # Errors
    /// [`OriginPolicyError::Mismatch`] for missing, repeated or unequal fields.
    pub fn verify(&self, origin_values: &[&[u8]]) -> Result<(), OriginPolicyError> {
        match origin_values {
            [value] if *value == self.expected.as_bytes() => Ok(()),
            _ => Err(OriginPolicyError::Mismatch),
        }
    }
}
