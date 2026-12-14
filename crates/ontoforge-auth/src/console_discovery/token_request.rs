use std::{collections::HashSet, fmt};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use reqwest::{
    Method, Url,
    header::{AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderValue},
};
use secrecy::{ExposeSecret as _, ExposeSecretMut as _, SecretBox, SecretString};

use super::{AdmittedMetadata, ClientAuthMethod, urls};
use crate::pending_login::ConsumedLogin;

const MAX_CODE_BYTES: usize = 4096;

/// One assembled token request. Debug output omits every request field.
pub struct TokenRequest {
    url: Url,
    headers: HeaderMap,
    body: SecretString,
}

impl TokenRequest {
    /// HTTP method for the token request.
    pub fn method(&self) -> Method {
        Method::POST
    }

    /// Exposes the admitted URL, with its original query, for trusted delivery.
    pub fn expose_url(&self) -> &Url {
        &self.url
    }

    /// Headers for trusted delivery. Do not log their values.
    pub fn headers(&self) -> &HeaderMap {
        &self.headers
    }

    /// Exposes the encoded, credential-bearing form for trusted delivery only.
    pub fn expose_body(&self) -> &str {
        self.body.expose_secret()
    }
}

impl fmt::Debug for TokenRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("TokenRequest([redacted])")
    }
}

/// Static token request rejection; contains no input data.
#[derive(Debug, thiserror::Error)]
pub enum TokenRequestError {
    /// The code is empty, too long or not in the OAuth authorization code alphabet.
    #[error("invalid console authorization code")]
    InvalidCode,
    /// The registered client ID is not a valid literal.
    #[error("invalid console token client ID")]
    InvalidClientId,
    /// The registered callback is not a supported literal HTTPS URL.
    #[error("invalid console token callback")]
    InvalidCallback,
    /// The admitted endpoint has duplicate or protocol-owned query names.
    #[error("invalid console token endpoint query")]
    InvalidEndpointQuery,
}

/// Assembles an OAuth authorization-code POST without performing any I/O.
///
/// Use the trusted registered client ID and the exact registered callback sent
/// in the authorization request. The admitted metadata fixes the authentication
/// style. The caller retains the consumed login (including its expected nonce)
/// for later validation. Assembly does not enforce single-use across calls.
///
/// # Errors
/// Rejects codes outside OAuth's printable ASCII alphabet or the local 1–4096
/// byte bound (to cap untrusted form input), invalid registration values, and
/// duplicate or protocol-owned query names after case-sensitive form decoding.
pub fn build_token_request(
    metadata: &AdmittedMetadata,
    login: &ConsumedLogin,
    code: &str,
    client_id: &str,
    callback: &str,
    secret: &SecretString,
) -> Result<TokenRequest, TokenRequestError> {
    if code.is_empty()
        || code.len() > MAX_CODE_BYTES
        || !code.bytes().all(|b| (b' '..=b'~').contains(&b))
    {
        return Err(TokenRequestError::InvalidCode);
    }
    if client_id.is_empty()
        || client_id.len() > 4096
        || client_id.trim() != client_id
        || client_id.chars().any(char::is_control)
    {
        return Err(TokenRequestError::InvalidClientId);
    }
    if urls::https(callback).is_none() {
        return Err(TokenRequestError::InvalidCallback);
    }

    let endpoint = metadata.token_endpoint();
    let mut names = HashSet::new();
    for (name, _) in endpoint.query_pairs() {
        if protocol_parameter(&name) || !names.insert(name) {
            return Err(TokenRequestError::InvalidEndpointQuery);
        }
    }

    let mut headers = HeaderMap::new();
    headers.insert(
        CONTENT_TYPE,
        HeaderValue::from_static("application/x-www-form-urlencoded"),
    );
    let mut body = String::from("grant_type=authorization_code&code=");
    encode_form_value(&mut body, code);
    body.push_str("&redirect_uri=");
    encode_form_value(&mut body, callback);
    body.push_str("&code_verifier=");
    encode_form_value(&mut body, login.expose_pkce_verifier());
    match metadata.client_auth_method() {
        ClientAuthMethod::Basic => {
            headers.insert(AUTHORIZATION, basic_auth(client_id, secret.expose_secret()));
        }
        ClientAuthMethod::Post => {
            body.push_str("&client_id=");
            encode_form_value(&mut body, client_id);
            body.push_str("&client_secret=");
            encode_form_value(&mut body, secret.expose_secret());
        }
    }

    Ok(TokenRequest {
        url: endpoint.clone(),
        headers,
        body: body.into(),
    })
}

fn basic_auth(client_id: &str, secret: &str) -> HeaderValue {
    // RFC 6749 §2.3.1: encode each part before joining with the Basic delimiter.
    let mut joined = SecretBox::new(Box::new(String::new()));
    let parts = joined.expose_secret_mut();
    encode_form_value(parts, client_id);
    parts.push(':');
    encode_form_value(parts, secret);

    let mut text = SecretBox::new(Box::new(String::from("Basic ")));
    STANDARD.encode_string(joined.expose_secret().as_bytes(), text.expose_secret_mut());
    let mut header = HeaderValue::from_str(text.expose_secret())
        .expect("Basic prefix and standard Base64 are valid header bytes");
    header.set_sensitive(true);
    header
}

// Encode UTF-8 form values directly into the output, never through a URL.
fn encode_form_value(out: &mut String, value: &str) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'*' | b'-' | b'.' | b'_' => {
                out.push(char::from(byte));
            }
            b' ' => out.push('+'),
            _ => {
                out.push('%');
                out.push(char::from(HEX[usize::from(byte >> 4)]));
                out.push(char::from(HEX[usize::from(byte & 0x0f)]));
            }
        }
    }
}

fn protocol_parameter(name: &str) -> bool {
    matches!(
        name,
        // Code exchange and client authentication.
        "grant_type"
            | "code"
            | "redirect_uri"
            | "code_verifier"
            | "verifier"
            | "client_id"
            | "client_secret"
            | "client_assertion"
            | "client_assertion_type"
            // Other grant types, token parameters, and shared extensions.
            | "refresh_token"
            | "assertion"
            | "username"
            | "password"
            | "device_code"
            | "auth_req_id"
            | "audience"
            | "resource"
            | "scope"
            | "authorization_details"
            | "subject_token"
            | "subject_token_type"
            | "actor_token"
            | "actor_token_type"
            | "requested_token_type"
            | "token"
            | "token_type_hint"
            | "access_token"
            | "token_type"
            | "id_token"
            // Browser flow controls belong on the authorization request only.
            | "state"
            | "nonce"
            | "response_type"
            | "response_mode"
            | "code_challenge"
            | "code_challenge_method"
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
            | "dpop_jkt"
    )
}
