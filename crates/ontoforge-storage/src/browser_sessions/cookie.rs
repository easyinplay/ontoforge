//! Private strict v1 cookie parser shared by the restore and planned revoke
//! facades: exactly 64 lowercase ASCII hex characters decoded into a
//! secret-owned buffer, digested via the parent canonical domain hash, then
//! the raw secret is dropped. No public raw getter, serializer, alternate
//! hashing, plaintext Vec or logging; rejected input drops the partial
//! secret buffer (zeroized) just the same.

use secrecy::{ExposeSecret, ExposeSecretMut, SecretBox};

use super::digest_of_raw;

/// Parses the strict v1 cookie and returns its session digest, or `None`
/// for anything else, before any database I/O.
pub(super) fn digest_from_cookie(cookie: &str) -> Option<[u8; 32]> {
    fn hex(c: u8) -> Option<u8> {
        match c {
            b'0'..=b'9' => Some(c - b'0'),
            b'a'..=b'f' => Some(c - b'a' + 10),
            _ => None,
        }
    }
    let b = cookie.as_bytes();
    if b.len() != 64 {
        return None;
    }
    let mut raw = SecretBox::new(Box::new([0u8; 32]));
    let buf = raw.expose_secret_mut();
    for i in 0..32 {
        buf[i] = (hex(b[2 * i])? << 4) | hex(b[2 * i + 1])?;
    }
    let digest = digest_of_raw(raw.expose_secret());
    drop(raw);
    Some(digest)
}
