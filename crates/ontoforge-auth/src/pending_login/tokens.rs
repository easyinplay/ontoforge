use std::fmt;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use secrecy::{ExposeSecret, ExposeSecretMut, SecretBox};
use sha2::{Digest, Sha256};

use super::BeginLoginError;

pub(super) const STATE_DOMAIN: &[u8] = b"ontoforge.browser-login-state.v1\0";
pub(super) const BINDING_DOMAIN: &[u8] = b"ontoforge.browser-login-binding.v1\0";

pub(super) fn random() -> Result<SecretBox<[u8; 32]>, BeginLoginError> {
    let mut raw = SecretBox::new(Box::new([0; 32]));
    getrandom::fill(raw.expose_secret_mut()).map_err(|_| BeginLoginError::Unavailable)?;
    Ok(raw)
}

pub(super) fn digest(domain: &[u8], raw: &SecretBox<[u8; 32]>) -> [u8; 32] {
    Sha256::new()
        .chain_update(domain)
        .chain_update(raw.expose_secret())
        .finalize()
        .into()
}

pub(super) fn hex(raw: &SecretBox<[u8; 32]>) -> SecretBox<[u8; 64]> {
    let mut value = SecretBox::new(Box::new([0; 64]));
    for (byte, pair) in raw
        .expose_secret()
        .iter()
        .zip(value.expose_secret_mut().as_chunks_mut::<2>().0)
    {
        pair[0] = b"0123456789abcdef"[usize::from(byte >> 4)];
        pair[1] = b"0123456789abcdef"[usize::from(byte & 15)];
    }
    value
}

pub(super) fn parse(value: &str) -> Option<SecretBox<[u8; 32]>> {
    if value.len() != 64 {
        return None;
    }
    let mut raw = SecretBox::new(Box::new([0; 32]));
    for (pair, byte) in value
        .as_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .zip(raw.expose_secret_mut())
    {
        *byte = (nibble(pair[0])? << 4) | nibble(pair[1])?;
    }
    Some(raw)
}

fn nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}

pub(super) fn challenge(verifier: &SecretBox<[u8; 64]>) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.expose_secret()))
}

/// Authorization-request delivery values. Never log the explicitly exposed values.
pub struct LoginAttempt {
    pub(super) state: SecretBox<[u8; 64]>,
    pub(super) cookie: SecretBox<[u8; 64]>,
    pub(super) nonce: SecretBox<[u8; 64]>,
    pub(super) challenge: String,
}

impl LoginAttempt {
    /// Opaque state for authorization delivery only.
    pub fn expose_state(&self) -> &str {
        ascii(&self.state)
    }
    /// Browser-binding value for trusted delivery only; cookie policy is external.
    pub fn expose_pre_login_cookie(&self) -> &str {
        ascii(&self.cookie)
    }
    /// Nonce for the authorization request, not an authenticated identity.
    pub fn expose_nonce(&self) -> &str {
        ascii(&self.nonce)
    }
    /// RFC 7636 S256 challenge. There is no plain fallback.
    pub fn pkce_challenge(&self) -> &str {
        &self.challenge
    }
}

impl fmt::Debug for LoginAttempt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("LoginAttempt([redacted])")
    }
}

/// One-time exchange inputs. ID-token and expected-nonce validation remain external.
pub struct ConsumedLogin {
    pub(super) nonce: SecretBox<[u8; 64]>,
    pub(super) verifier: SecretBox<[u8; 64]>,
    pub(super) return_path: String,
}

impl ConsumedLogin {
    /// Expected nonce for later validation, never an authentication result.
    pub fn expose_nonce(&self) -> &str {
        ascii(&self.nonce)
    }
    /// PKCE verifier for token exchange only; never log it.
    pub fn expose_pkce_verifier(&self) -> &str {
        ascii(&self.verifier)
    }
    /// Exact configured local destination, without normalization.
    pub fn return_path(&self) -> &str {
        &self.return_path
    }
}

impl fmt::Debug for ConsumedLogin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ConsumedLogin([redacted])")
    }
}

fn ascii(value: &SecretBox<[u8; 64]>) -> &str {
    std::str::from_utf8(value.expose_secret()).expect("login token is ASCII hex by construction")
}
