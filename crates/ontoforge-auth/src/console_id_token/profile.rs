use std::collections::HashSet;

use serde_json::{Map, Value};
use subtle::ConstantTimeEq;

use super::{ConsoleIdTokenPolicy, ConsumedLogin, IdTokenError, IdentityEvidenceTimes};

pub(super) fn times(
    claims: &Map<String, Value>,
    now: i64,
) -> Result<IdentityEvidenceTimes, IdTokenError> {
    let issued_at = date(claims.get("iat"))?;
    let token_expires_at = date(claims.get("exp"))?;
    if issued_at > now || now >= token_expires_at || issued_at >= token_expires_at {
        return Err(IdTokenError::Rejected);
    }
    if let Some(nbf) = claims.get("nbf")
        && date(Some(nbf))? > now
    {
        return Err(IdTokenError::Rejected);
    }
    Ok(IdentityEvidenceTimes {
        issued_at,
        verified_at: now,
        token_expires_at,
    })
}

fn date(value: Option<&Value>) -> Result<i64, IdTokenError> {
    value
        .and_then(Value::as_i64)
        .filter(|n| *n >= 0)
        .ok_or(IdTokenError::Rejected)
}

pub(super) fn identity(
    claims: &Map<String, Value>,
    policy: &ConsoleIdTokenPolicy,
    consumed: &ConsumedLogin,
) -> Result<(), IdTokenError> {
    if claims.get("iss").and_then(Value::as_str) != Some(policy.issuer.as_str())
        || !claims
            .get("sub")
            .and_then(Value::as_str)
            .is_some_and(|s| !s.is_empty() && s.len() <= 255 && s.is_ascii())
    {
        return Err(IdTokenError::Rejected);
    }
    let nonce = claims
        .get("nonce")
        .and_then(Value::as_str)
        .ok_or(IdTokenError::Rejected)?;
    let expected = consumed.expose_nonce().as_bytes();
    if nonce.len() != expected.len() || !bool::from(nonce.as_bytes().ct_eq(expected)) {
        return Err(IdTokenError::Rejected);
    }
    Ok(())
}

pub(super) fn audience(
    claims: &Map<String, Value>,
    policy: &ConsoleIdTokenPolicy,
) -> Result<(), IdTokenError> {
    let audiences: HashSet<&str> = match claims.get("aud") {
        Some(Value::String(aud)) if !aud.is_empty() => [aud.as_str()].into(),
        Some(Value::Array(entries)) if !entries.is_empty() && entries.len() <= 128 => entries
            .iter()
            .map(|v| {
                v.as_str()
                    .filter(|s| !s.is_empty())
                    .ok_or(IdTokenError::Rejected)
            })
            .collect::<Result<_, _>>()?,
        _ => return Err(IdTokenError::Rejected),
    };
    if !audiences.contains(policy.client_id.as_str())
        || audiences.iter().any(|aud| {
            *aud != policy.client_id && !policy.trusted_extra_audiences.iter().any(|v| v == aud)
        })
    {
        return Err(IdTokenError::Rejected);
    }
    match claims.get("azp") {
        Some(Value::String(azp)) if azp == &policy.client_id => Ok(()),
        None if audiences.len() == 1 => Ok(()),
        _ => Err(IdTokenError::Rejected),
    }
}
