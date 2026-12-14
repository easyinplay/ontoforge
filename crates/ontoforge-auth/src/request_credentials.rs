//! Bounded credential-carrier selection, not authentication or authorization.
//!
//! Authorization fields stay opaque. Session cookie candidates are HTTP carrier
//! bytes, not validated stored-session secrets. No HTTP routes are enabled here.

use std::fmt;

/// A borrowed candidate only; success grants no identity or permissions.
pub enum RequestCredential<'a> {
    Absent,
    Authorization(&'a [u8]),
    SessionCookie(&'a [u8]),
}

impl fmt::Debug for RequestCredential<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Absent => "Absent",
            Self::Authorization(_) => "Authorization([REDACTED])",
            Self::SessionCookie(_) => "SessionCookie([REDACTED])",
        })
    }
}

/// Static, payload-free carrier rejection.
#[derive(Debug, thiserror::Error)]
pub enum CredentialSelectionError {
    #[error("ambiguous request credentials")]
    Ambiguous,
    #[error("malformed request credentials")]
    Malformed,
    #[error("request credentials exceed resource limits")]
    TooLarge,
}

/// Select at most one carrier, without authenticating its contents.
///
/// At most 32 field values and 16384 aggregate bytes are examined, with resource
/// limits checked before syntax. Malformed or duplicate carriers never fall back
/// to another credential; two well-formed carriers are ambiguous.
pub fn select_request_credentials<'a>(
    authorization_values: &[&'a [u8]],
    cookie_values: &[&'a [u8]],
) -> Result<RequestCredential<'a>, CredentialSelectionError> {
    if authorization_values
        .len()
        .checked_add(cookie_values.len())
        .is_none_or(|count| count > 32)
    {
        return Err(CredentialSelectionError::TooLarge);
    }
    authorization_values
        .iter()
        .chain(cookie_values)
        .try_fold(0usize, |total, field| {
            total.checked_add(field.len()).filter(|size| *size <= 16384)
        })
        .ok_or(CredentialSelectionError::TooLarge)?;
    if authorization_values
        .iter()
        .chain(cookie_values)
        .any(|field| !field.iter().all(|byte| matches!(byte, b'\t' | 0x20..=0x7e)))
    {
        return Err(CredentialSelectionError::Malformed);
    }
    if authorization_values.len() > 1
        || authorization_values
            .first()
            .is_some_and(|value| trim_ows(value).is_empty())
    {
        return Err(CredentialSelectionError::Malformed);
    }
    let mut cookie = None;
    for field in cookie_values {
        for segment in field.split(|byte| *byte == b';') {
            let segment = trim_ows(segment);
            let Some(index) = segment.iter().position(|byte| *byte == b'=') else {
                if segment == b"__Host-of_session" {
                    return Err(CredentialSelectionError::Malformed);
                }
                continue;
            };
            let name = &segment[..index];
            if trim_ows(name) != b"__Host-of_session" {
                continue;
            }
            if name != b"__Host-of_session" || cookie.is_some() {
                return Err(CredentialSelectionError::Malformed);
            }
            let value = &segment[index + 1..];
            if value.is_empty()
                || !value.iter().all(|byte| {
                    matches!(byte, 0x21 | 0x23..=0x2b | 0x2d..=0x3a | 0x3c..=0x5b | 0x5d..=0x7e)
                })
            {
                return Err(CredentialSelectionError::Malformed);
            }
            cookie = Some(value);
        }
    }
    match (authorization_values.first(), cookie) {
        (Some(_), Some(_)) => Err(CredentialSelectionError::Ambiguous),
        (Some(value), None) => Ok(RequestCredential::Authorization(value)),
        (None, Some(value)) => Ok(RequestCredential::SessionCookie(value)),
        (None, None) => Ok(RequestCredential::Absent),
    }
}

fn trim_ows(mut value: &[u8]) -> &[u8] {
    while value.first().is_some_and(|b| matches!(b, b' ' | b'\t')) {
        value = &value[1..];
    }
    while value.last().is_some_and(|b| matches!(b, b' ' | b'\t')) {
        value = &value[..value.len() - 1];
    }
    value
}
