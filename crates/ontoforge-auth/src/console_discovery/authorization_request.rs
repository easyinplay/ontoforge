use std::{collections::HashSet, fmt};

use reqwest::Url;

use super::{AdmittedMetadata, urls};
use crate::pending_login::LoginAttempt;

/// Browser authorization redirect. Debug output omits the entire URL.
pub struct AuthorizationRequest(Url);

impl AuthorizationRequest {
    /// Exposes the URL for trusted browser redirect delivery only. Do not log it.
    pub fn expose_url(&self) -> &str {
        self.0.as_str()
    }
}

impl fmt::Debug for AuthorizationRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AuthorizationRequest([redacted])")
    }
}

/// Static authorization request rejection; contains no input data.
#[derive(Debug, thiserror::Error)]
pub enum AuthorizationRequestError {
    /// The registered client ID is not a valid literal.
    #[error("invalid console authorization client ID")]
    InvalidClientId,
    /// The registered callback is not a supported literal HTTPS URL.
    #[error("invalid console authorization callback")]
    InvalidCallback,
    /// The admitted endpoint has duplicate or protocol-owned query names.
    #[error("invalid console authorization endpoint query")]
    InvalidEndpointQuery,
}

/// Assembles an OIDC code flow redirect from admitted metadata and a login attempt.
///
/// The client ID and callback must come from trusted registration, not request
/// headers or a return path. The callback's literal spelling is sent unchanged
/// after form decoding. No I/O or pending-login state changes occur.
///
/// # Errors
/// Rejects invalid registration values or duplicate/protocol-owned endpoint
/// query names, compared case-sensitively after form decoding.
pub fn build_authorization_request(
    metadata: &AdmittedMetadata,
    attempt: &LoginAttempt,
    client_id: &str,
    callback: &str,
) -> Result<AuthorizationRequest, AuthorizationRequestError> {
    if client_id.is_empty()
        || client_id.len() > 4096
        || client_id.trim() != client_id
        || client_id.chars().any(char::is_control)
    {
        return Err(AuthorizationRequestError::InvalidClientId);
    }
    if urls::https(callback).is_none() {
        return Err(AuthorizationRequestError::InvalidCallback);
    }

    let params = [
        ("response_type", "code"),
        ("client_id", client_id),
        ("redirect_uri", callback),
        ("scope", "openid"),
        ("state", attempt.expose_state()),
        ("nonce", attempt.expose_nonce()),
        ("code_challenge", attempt.pkce_challenge()),
        ("code_challenge_method", "S256"),
    ];
    let endpoint = metadata.authorization_endpoint();
    let mut names = HashSet::new();
    for (name, _) in endpoint.query_pairs() {
        if params.iter().any(|(owned, _)| *owned == name)
            || other_protocol_parameter(&name)
            || !names.insert(name)
        {
            return Err(AuthorizationRequestError::InvalidEndpointQuery);
        }
    }

    let mut url = endpoint.clone();
    // Append without re-encoding the admitted query.
    url.query_pairs_mut().extend_pairs(params);
    Ok(AuthorizationRequest(url))
}

fn other_protocol_parameter(name: &str) -> bool {
    matches!(
        name,
        // Optional OIDC and OAuth authorization inputs not supported by this flow.
        "response_mode"
            | "request"
            | "request_uri"
            | "display"
            | "prompt"
            | "max_age"
            | "ui_locales"
            | "claims_locales"
            | "id_token_hint"
            | "login_hint"
            | "acr_values"
            | "claims"
            | "resource"
            | "authorization_details"
            | "dpop_jkt"
            // Exchange-only parameters must not be delivered through the browser.
            | "grant_type"
            | "code"
            | "code_verifier"
            | "verifier"
            | "client_secret"
            | "client_assertion"
            | "client_assertion_type"
            | "refresh_token"
    )
}
