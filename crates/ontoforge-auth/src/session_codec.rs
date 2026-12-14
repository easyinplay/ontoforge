//! Encode-only bounded identity DTO codec (ADR 0033, slice B3e).
//!
//! [`encode_identity_evidence`](crate::session_codec::encode_identity_evidence)
//! serializes the whitelisted fields of a captured
//! [`SessionIdentityEvidence`](crate::session_identity::SessionIdentityEvidence)
//! into the frozen `SIED` v1 binary
//! layout specified in `13-B3E-ENCODER.md`. The output is secret plaintext:
//! it must be handed to the AEAD seam before any persistence. Encoding does
//! not attest identity authenticity, temporal eligibility, policy currency,
//! revocation state or any permission. There is no decoder, no serde, no
//! storage and no unchecked constructor on this seam.
//!
//! Length discipline: a counting pass computes the exact byte length with
//! checked arithmetic; only then is a `SecretBox<Vec<u8>>` preallocated to
//! that exact size and written through a fixed-slice sink. No growable
//! secret buffer and no intermediate owned DTO is ever created.

use ontoforge_expr::rowpred::{AttrValue, Scalar};
use secrecy::{ExposeSecretMut, SecretBox};

use crate::session_crypto::MAX_SNAPSHOT_PLAINTEXT_BYTES;
use crate::session_identity::SessionIdentityEvidence;

const MAGIC: &[u8; 4] = b"SIED";

/// Errors of [`encode_identity_evidence`]. No variant carries input values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum IdentityEncodeError {
    /// `format_version` is not the only supported value `1`.
    #[error("identity evidence version is unsupported")]
    UnsupportedVersion,
    /// A value has no representation in the v1 format.
    #[error("identity evidence value is unsupported")]
    UnsupportedValue,
    /// The encoded DTO exceeds the byte bound.
    #[error("identity evidence exceeds the byte bound")]
    TooLarge,
    /// The plaintext buffer could not be allocated.
    #[error("identity plaintext allocation failed")]
    AllocationFailed,
    /// A private invariant of the encoder was violated.
    #[error("identity encoder invariant violated")]
    InternalInvariant,
}

/// Byte sink abstraction shared by the counting and writing passes.
trait Sink {
    fn bytes(&mut self, bytes: &[u8]) -> Result<(), IdentityEncodeError>;
    fn u8_(&mut self, v: u8) -> Result<(), IdentityEncodeError> {
        self.bytes(&[v])
    }
    fn u16(&mut self, v: u16) -> Result<(), IdentityEncodeError> {
        self.bytes(&v.to_be_bytes())
    }
    fn u32(&mut self, v: u32) -> Result<(), IdentityEncodeError> {
        self.bytes(&v.to_be_bytes())
    }
    fn i64_(&mut self, v: i64) -> Result<(), IdentityEncodeError> {
        self.bytes(&v.to_be_bytes())
    }
    fn text(&mut self, s: &str) -> Result<(), IdentityEncodeError> {
        let n = u32::try_from(s.len()).map_err(|_| IdentityEncodeError::TooLarge)?;
        self.u32(n)?;
        self.bytes(s.as_bytes())
    }
}

/// Counting sink: checked length arithmetic, no allocation and no copying
/// of secret content.
struct Count(usize);

impl Count {
    fn take(self) -> usize {
        self.0
    }
}

impl Sink for Count {
    fn bytes(&mut self, bytes: &[u8]) -> Result<(), IdentityEncodeError> {
        self.0 = self
            .0
            .checked_add(bytes.len())
            .ok_or(IdentityEncodeError::TooLarge)?;
        if self.0 > MAX_SNAPSHOT_PLAINTEXT_BYTES {
            return Err(IdentityEncodeError::TooLarge);
        }
        Ok(())
    }
}

/// Fixed-slice writer: copies into a preallocated buffer via a checked
/// cursor. Never grows; completion requires cursor == slice length.
struct Fixed<'a> {
    buf: &'a mut [u8],
    at: usize,
}

impl Sink for Fixed<'_> {
    fn bytes(&mut self, bytes: &[u8]) -> Result<(), IdentityEncodeError> {
        let end = self
            .at
            .checked_add(bytes.len())
            .ok_or(IdentityEncodeError::InternalInvariant)?;
        let dst = self
            .buf
            .get_mut(self.at..end)
            .ok_or(IdentityEncodeError::InternalInvariant)?;
        dst.copy_from_slice(bytes);
        self.at = end;
        Ok(())
    }
}

fn encode_attr_value<S: Sink>(sink: &mut S, value: &AttrValue) -> Result<(), IdentityEncodeError> {
    match value {
        AttrValue::Null => sink.u8_(0x00),
        AttrValue::Scalar(Scalar::String(s)) => {
            sink.u8_(0x01)?;
            sink.text(s)
        }
        AttrValue::Scalar(Scalar::Int(i)) => {
            sink.u8_(0x02)?;
            sink.i64_(*i)
        }
        AttrValue::Scalar(Scalar::Bool(b)) => {
            sink.u8_(0x03)?;
            sink.u8_(u8::from(*b))
        }
        AttrValue::List(items) if items.is_empty() => sink.u8_(0x06),
        AttrValue::List(items) if items.iter().all(|e| matches!(e, Scalar::String(_))) => {
            sink.u8_(0x04)?;
            sink.u32(u32::try_from(items.len()).map_err(|_| IdentityEncodeError::TooLarge)?)?;
            for e in items {
                let Scalar::String(s) = e else {
                    return Err(IdentityEncodeError::InternalInvariant);
                };
                sink.text(s)?;
            }
            Ok(())
        }
        AttrValue::List(items) if items.iter().all(|e| matches!(e, Scalar::Int(_))) => {
            sink.u8_(0x05)?;
            sink.u32(u32::try_from(items.len()).map_err(|_| IdentityEncodeError::TooLarge)?)?;
            for e in items {
                let Scalar::Int(i) = e else {
                    return Err(IdentityEncodeError::InternalInvariant);
                };
                sink.i64_(*i)?;
            }
            Ok(())
        }
        _ => Err(IdentityEncodeError::UnsupportedValue),
    }
}

fn encode_into<S: Sink>(
    sink: &mut S,
    ev: &SessionIdentityEvidence,
) -> Result<(), IdentityEncodeError> {
    if ev.format_version() != 1 {
        return Err(IdentityEncodeError::UnsupportedVersion);
    }
    let p = ev.principal();
    sink.bytes(MAGIC)?;
    sink.u16(1)?;
    sink.text(&p.issuer)?;
    sink.text(&p.subject)?;
    sink.u32(u32::try_from(p.groups.len()).map_err(|_| IdentityEncodeError::TooLarge)?)?;
    for g in &p.groups {
        sink.text(g)?;
    }
    let mut attr_count = 0u32;
    for _ in p.attrs.iter() {
        attr_count = attr_count
            .checked_add(1)
            .ok_or(IdentityEncodeError::TooLarge)?;
    }
    sink.u32(attr_count)?;
    for (name, value) in p.attrs.iter() {
        sink.text(name)?;
        encode_attr_value(sink, value)?;
    }
    let t = ev.times();
    sink.i64_(t.issued_at)?;
    sink.i64_(t.verified_at)?;
    sink.i64_(t.token_expires_at)?;
    sink.bytes(ev.policy_fingerprint())
}

/// Encodes `evidence` into the frozen `SIED` v1 layout.
///
/// The returned plaintext is secret; pass it to `seal_snapshot` before any
/// persistence. On error nothing is returned and no partially written
/// plaintext escapes the function.
///
/// # Errors
///
/// [`IdentityEncodeError::UnsupportedVersion`] for a `format_version` other
/// than `1`; [`IdentityEncodeError::UnsupportedValue`] for a value without a
/// v1 tag; [`IdentityEncodeError::TooLarge`] beyond
/// [`MAX_SNAPSHOT_PLAINTEXT_BYTES`]; [`IdentityEncodeError::AllocationFailed`]
/// when the exact-size buffer cannot be reserved;
/// [`IdentityEncodeError::InternalInvariant`] if the two passes disagree.
pub fn encode_identity_evidence(
    evidence: &SessionIdentityEvidence,
) -> Result<SecretBox<Vec<u8>>, IdentityEncodeError> {
    let mut count = Count(0);
    encode_into(&mut count, evidence)?;
    let size = count.take();
    let mut buf: Vec<u8> = Vec::new();
    buf.try_reserve_exact(size)
        .map_err(|_| IdentityEncodeError::AllocationFailed)?;
    buf.resize(size, 0);
    let mut secret = SecretBox::new(Box::new(buf));
    {
        let mut w = Fixed {
            buf: secret.expose_secret_mut().as_mut_slice(),
            at: 0,
        };
        encode_into(&mut w, evidence)?;
        if w.at != size {
            return Err(IdentityEncodeError::InternalInvariant);
        }
    }
    Ok(secret)
}
