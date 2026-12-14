//! Pure browser-session CSRF proofs; no authentication or HTTP wiring.
//!
//! The caller supplies a dedicated provisioned key and a trusted, stable opaque
//! 32-byte session identifier (for example, its session lookup digest). Neither
//! the identifier nor a valid proof establishes current session eligibility,
//! authorization or request origin. Those checks remain mandatory for callers.

use std::fmt;

use hmac::{Hmac, KeyInit, Mac};
use secrecy::{ExposeSecret, ExposeSecretMut, SecretBox};
use sha2::Sha256;

const PURPOSE: &[u8] = b"ontoforge.browser-session.csrf.v1\0";

/// A dedicated, explicitly provisioned CSRF key, not a snapshot/signing key.
/// No cloning or serialization of this owner is provided.
///
/// ```compile_fail
/// use ontoforge_auth::session_csrf::CsrfKey;
/// use secrecy::SecretBox;
/// let key = CsrfKey::new(SecretBox::new(Box::new([0x11; 32])));
/// let copied = key.clone();
/// ```
///
/// ```compile_fail
/// use ontoforge_auth::session_csrf::CsrfKey;
/// use secrecy::SecretBox;
/// let key = CsrfKey::new(SecretBox::new(Box::new([0x11; 32])));
/// serde_json::to_string(&key).unwrap();
/// ```
pub struct CsrfKey {
    material: SecretBox<[u8; 32]>,
}

impl CsrfKey {
    /// Takes an already-provisioned 256-bit key. No key generation or I/O.
    pub fn new(material: SecretBox<[u8; 32]>) -> Self {
        Self { material }
    }

    /// Derives 64 lowercase hex bytes from HMAC-SHA256 over the fixed v1
    /// purpose label, NUL and the identifier. No key generation, clock or I/O.
    pub fn derive(&self, session_id: &[u8; 32]) -> CsrfToken {
        let bytes = self.mac(session_id).finalize().into_bytes();
        let mut ascii = SecretBox::new(Box::new([0; 64]));
        let out = ascii.expose_secret_mut();
        let hex = b"0123456789abcdef";
        for (i, byte) in bytes.iter().enumerate() {
            out[i * 2] = hex[usize::from(byte >> 4)];
            out[i * 2 + 1] = hex[usize::from(byte & 15)];
        }
        CsrfToken(ascii)
    }

    /// Checks a canonical proof; does not establish session liveness or origin.
    ///
    /// Full-tag comparison uses `RustCrypto`'s constant-time `verify_slice`.
    /// Public length/hex syntax validation is not constant time. There is no
    /// trimming, normalization, truncated-tag acceptance or alternate key.
    ///
    /// # Errors
    /// [`CsrfVerificationError`] for every malformed or mismatched candidate.
    pub fn verify(
        &self,
        session_id: &[u8; 32],
        candidate: &[u8],
    ) -> Result<(), CsrfVerificationError> {
        if candidate.len() != 64 {
            return Err(CsrfVerificationError);
        }
        let mut decoded = SecretBox::new(Box::new([0; 32]));
        for (pair, out) in candidate
            .as_chunks::<2>()
            .0
            .iter()
            .zip(decoded.expose_secret_mut())
        {
            let high = nibble(pair[0]).ok_or(CsrfVerificationError)?;
            let low = nibble(pair[1]).ok_or(CsrfVerificationError)?;
            *out = (high << 4) | low;
        }
        self.mac(session_id)
            .verify_slice(decoded.expose_secret())
            .map_err(|_| CsrfVerificationError)
    }

    fn mac(&self, session_id: &[u8; 32]) -> Hmac<Sha256> {
        let mut mac = Hmac::<Sha256>::new_from_slice(self.material.expose_secret())
            .expect("HMAC accepts a 32-byte key");
        mac.update(PURPOSE);
        mac.update(session_id);
        mac
    }
}

impl fmt::Debug for CsrfKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("CsrfKey([redacted])")
    }
}

fn nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}

/// All malformed or mismatched proofs share a static, payload-free rejection.
#[derive(Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("CSRF verification failed")]
pub struct CsrfVerificationError;

impl fmt::Debug for CsrfVerificationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("CsrfVerificationError([redacted])")
    }
}

/// An explicitly exposed delivery proof; never an authentication credential.
///
/// ```compile_fail
/// use ontoforge_auth::session_csrf::CsrfKey;
/// use secrecy::SecretBox;
/// let key = CsrfKey::new(SecretBox::new(Box::new([0x11; 32])));
/// let proof = key.derive(&[0x22; 32]);
/// let copied = proof.clone();
/// ```
///
/// ```compile_fail
/// use ontoforge_auth::session_csrf::CsrfKey;
/// use secrecy::SecretBox;
/// let key = CsrfKey::new(SecretBox::new(Box::new([0x11; 32])));
/// let proof = key.derive(&[0x22; 32]);
/// serde_json::to_string(&proof).unwrap();
/// ```
pub struct CsrfToken(SecretBox<[u8; 64]>);

impl fmt::Debug for CsrfToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("CsrfToken([redacted])")
    }
}

impl CsrfToken {
    /// Exposes canonical ASCII for trusted delivery only; never log this value.
    pub fn expose_token_value(&self) -> &str {
        std::str::from_utf8(self.0.expose_secret())
            .expect("CSRF proof is ASCII hex by construction")
    }
}
