//! Typed HTTP response composition for the console login boundary.
//!
//! **Unrouted production composition** — the production handlers of
//! `console_login_handler` compose every response through this module, and the
//! frozen integration fixture keeps consuming the same constructors. No router
//! consumes this module yet; registration is a later slice. It composes
//! responses only from the runtime's typed outputs and closed error codes; it
//! never inspects an HTTP request.

use std::fmt::Write as _;

use axum::{
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};

use super::console_login::{ConsoleLoginCompletion, ConsoleLoginStart};

#[cfg(test)]
mod tests;

/// Browser-binding cookie name, fixed inside the composer.
///
/// **Production contract — locked per matrix N-01.** The `__Host-` prefix is
/// load-bearing, not decorative: browsers reject a `__Host-`-named cookie
/// silently if the attribute set ever weakens (drops `Secure`, adds `Domain`,
/// narrows `Path` from `/`). If any future change weakens that set, this name
/// **must** change too — otherwise a configuration error becomes a login that
/// never binds. Tests assert the literal name so any rename remains a
/// deliberate contract change, never silent drift.
pub const BINDING_COOKIE_NAME: &str = "__Host-of_login";

/// Session cookie name fixed by contract §6.2 (`__Host-` rules).
pub const SESSION_COOKIE_NAME: &str = "__Host-of_session";

/// Host-only attribute rules shared by both cookies, per contract §6.2/§6.3:
/// `Secure`, `HttpOnly`, `SameSite=Lax`, `Path=/`, no `Domain`. Expiration of
/// the browser binding is server-authoritative (`Max-Age` equal to the pending
/// TTL); the session cookie shape is unchanged from the existing wire format.
fn push_attributes(out: &mut String) {
    out.push_str("; HttpOnly; Secure; SameSite=Lax; Path=/");
}

fn append_set_cookie(response: &mut Response, header_text: &str) {
    response.headers_mut().append(
        header::SET_COOKIE,
        header_text
            .parse()
            .expect("composed cookie is valid header ASCII"),
    );
}

fn no_store_redirect(location: &str) -> Response {
    let mut response = StatusCode::FOUND.into_response();
    response.headers_mut().insert(
        header::LOCATION,
        location
            .parse()
            .expect("typed location is valid header ASCII"),
    );
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        "no-store".parse().expect("static header value"),
    );
    response
}

/// Decision A: only the login-start response ever writes the binding cookie.
///
/// 302 to the trusted authorization URL with `Cache-Control: no-store` and
/// exactly one `Set-Cookie` for the browser binding under the fixed
/// [`BINDING_COOKIE_NAME`], carrying `Max-Age` equal to the
/// configured pending-login TTL. The TTL is read from the same pending flow
/// that enforces expiry — callers cannot supply an independent value.
pub fn login_start_response(start: &ConsoleLoginStart) -> Response {
    let mut response = no_store_redirect(start.authorization().expose_url());
    let mut cookie = format!("{BINDING_COOKIE_NAME}={}", start.expose_browser_binding());
    push_attributes(&mut cookie);
    write!(cookie, "; Max-Age={}", start.binding_max_age().as_secs())
        .expect("writing to a String cannot fail");
    append_set_cookie(&mut response, &cookie);
    response
}

/// Callback success: 302 to the exact allowlisted local return path with
/// `Cache-Control: no-store` and exactly one `Set-Cookie` — the session under
/// the contract-fixed [`SESSION_COOKIE_NAME`]. Decision A forbids any
/// binding-cookie write here: no refresh, no clear, no overwrite, so a late
/// callback response can never erase a newer binding.
pub fn callback_success_response(completion: ConsoleLoginCompletion) -> Response {
    let (session, return_path) = completion.into_parts();
    let mut response = no_store_redirect(&return_path);
    let mut cookie = format!("{SESSION_COOKIE_NAME}={}", session.expose_cookie_value());
    push_attributes(&mut cookie);
    append_set_cookie(&mut response, &cookie);
    response
}

/// Every callback error path — malformed, unbound, replayed or downstream
/// failure — composes the same static shape: caller-supplied
/// status, static body, `Cache-Control: no-store`, zero `Set-Cookie` headers
/// of any name. No cookie mutation of any kind; no error classification is
/// revealed beyond the caller's status choice.
pub fn rejection_response(status: StatusCode) -> Response {
    let mut response = (status, "rejected").into_response();
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        "no-store".parse().expect("static header value"),
    );
    response
}

/// The closed set of console-login wire error codes. Each code is a static
/// category: within a code the response is byte-identical by construction,
/// because the body below is a pure function of the code alone — there is no
/// implementation path that could leak variant detail, request input or
/// provenance into a body.
///
/// The taxonomy is the matrix's: `InvalidRequest` marks malformed login
/// extraction and deliberately is not `INVALID_RETURN_URL` (a missing or
/// undecodable parameter is not an out-of-allowlist path); `InvalidReturnUrl`
/// is the contracted classification the SPA consumes; `LoginFailed` is the
/// byte-indistinguishable rejection cluster; `LoginDenied` is reachable only
/// after state and binding validation pass, so it cannot be probed;
/// `LoginUnavailable` is the infrastructure/operator bucket, never
/// masquerading as a rejection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginErrorCode {
    InvalidRequest,
    InvalidReturnUrl,
    LoginFailed,
    LoginDenied,
    LoginUnavailable,
}

/// Composes the matrix-locked error envelope for one closed code: the
/// contracted status (400/400/400/403/503), a static per-code JSON body
/// carrying only the code string, static `Content-Type: application/json`,
/// `Cache-Control: no-store`, zero `Set-Cookie` of any name. These bodies are
/// not `ErrorEnvelope`s — no `apiName`, no request id — because the cookie
/// surface shares nothing with the business-API machinery beyond being JSON.
pub fn login_error_response(code: LoginErrorCode) -> Response {
    let (status, body): (StatusCode, &'static str) = match code {
        LoginErrorCode::InvalidRequest => {
            (StatusCode::BAD_REQUEST, r#"{"code":"INVALID_REQUEST"}"#)
        }
        LoginErrorCode::InvalidReturnUrl => {
            (StatusCode::BAD_REQUEST, r#"{"code":"INVALID_RETURN_URL"}"#)
        }
        LoginErrorCode::LoginFailed => (StatusCode::BAD_REQUEST, r#"{"code":"LOGIN_FAILED"}"#),
        LoginErrorCode::LoginDenied => (StatusCode::FORBIDDEN, r#"{"code":"LOGIN_DENIED"}"#),
        LoginErrorCode::LoginUnavailable => (
            StatusCode::SERVICE_UNAVAILABLE,
            r#"{"code":"LOGIN_UNAVAILABLE"}"#,
        ),
    };
    let mut response = (status, body).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        "application/json".parse().expect("static header value"),
    );
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        "no-store".parse().expect("static header value"),
    );
    response
}
