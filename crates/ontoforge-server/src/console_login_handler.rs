//! Production HTTP boundary of the console login flow: typed extraction,
//! error mapping and handlers. Route registration happens in `serve_initialized`
//! exactly when the host carries a complete login assembly; both defensive
//! 503 arms below exist for test-constructed hosts, never for production.
//!
//! Extraction here is deliberately hand-rolled rather than built on the axum
//! extractor framework: `Query<T>` applies `serde_urlencoded` semantics
//! (first-or-last-wins duplicates, form-plus decoding, no per-field bounds)
//! that contradict the strictness this surface requires. The rules below
//! implement the matrix extraction contract exactly: strict duplicates on
//! known keys, unknown keys ignored, raw `+` rejected rather than silently
//! interpreted, keys never percent-decoded, bounded input at every layer.

#[cfg(test)]
mod tests;

use std::sync::Arc;

use axum::{
    extract::{Request, State},
    http::header,
    response::Response,
};
use ontoforge_auth::console_discovery::ConsoleClientSecret;
use ontoforge_engine::Engine;
use ontoforge_storage::browser_sessions::{BrowserSessionEvidenceStore, SystemSessionClock};

use crate::{
    ServerHost,
    console_login::ConsoleLoginError,
    console_login_response::{
        LoginErrorCode, callback_success_response, login_error_response, login_start_response,
    },
};

/// Aggregate raw query byte cap. Bounds all downstream per-parameter memory;
/// no per-parameter caps exist because this single cap already buys what they
/// would, without adding rejection cases real identity providers could hit.
const MAX_QUERY_BYTES: usize = 4096;

/// `&`-separated segment count cap.
const MAX_QUERY_SEGMENTS: usize = 64;

/// Cookie header value count cap. Multiple header lines are tolerated because
/// intermediaries may merge or split them.
const MAX_COOKIE_VALUES: usize = 4;

/// Aggregate byte cap across all Cookie header values — the same aggregate
/// the credential-carrier selector uses.
const MAX_COOKIE_AGGREGATE_BYTES: usize = 16384;

/// Extracted callback inputs: validated structure, unvalidated semantics.
/// The binding is the raw cookie value bytes as ASCII; its 64-char lowercase
/// hex validation is the runtime's, keeping malformed-structure (extraction)
/// and malformed-semantics (runtime) in their own layers.
struct CallbackInput {
    state: String,
    binding: String,
    outcome: CallbackOutcome,
}

enum CallbackOutcome {
    Code(String),
    Denied,
}

/// Closed payload-free extraction failure. Every extraction failure in a
/// position maps to exactly one envelope, so the type carries no classification
/// — mirroring the credential selector's static idiom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ExtractionMalformed;

/// Parses the raw query into (raw key, decoded value) pairs under uniform
/// syntactic rules. Keys are raw bytes, never percent-decoded: an encoded key
/// is an unknown parameter, not a match — decoding keys would create a
/// double-evaluation surface against the exact-match semantics the pending
/// flow uses downstream. Values decode exactly once; a malformed percent
/// sequence, invalid UTF-8, or a raw `+` byte anywhere rejects the whole
/// query — see the divergence note on `decode_value`.
fn parse_query_pairs(query: &str) -> Result<Vec<(String, String)>, ExtractionMalformed> {
    if query.len() > MAX_QUERY_BYTES {
        return Err(ExtractionMalformed);
    }
    let mut pairs = Vec::new();
    for segment in query.split('&') {
        if segment.is_empty() {
            return Err(ExtractionMalformed);
        }
        let Some((key, value)) = segment.split_once('=') else {
            return Err(ExtractionMalformed);
        };
        pairs.push((key.to_owned(), decode_value(value)?));
    }
    if pairs.len() > MAX_QUERY_SEGMENTS {
        return Err(ExtractionMalformed);
    }
    Ok(pairs)
}

/// Decodes `%XX` exactly once. A raw `+` byte rejects — deliberate divergence
/// from the test fixture's silent literal preservation: form-decoding and
/// literal-reading are both defensible interpretations, so either silent
/// choice corrupts the other interpretation's data. Rejecting is the only
/// reading-neutral behavior; compliant providers encode data `+` as `%2B`.
fn decode_value(value: &str) -> Result<String, ExtractionMalformed> {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'%' => {
                let hi = bytes
                    .get(index + 1)
                    .and_then(|byte| hex_digit(*byte))
                    .ok_or(ExtractionMalformed)?;
                let lo = bytes
                    .get(index + 2)
                    .and_then(|byte| hex_digit(*byte))
                    .ok_or(ExtractionMalformed)?;
                out.push((hi << 4) | lo);
                index += 3;
            }
            b'+' => return Err(ExtractionMalformed),
            byte => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8(out).map_err(|_| ExtractionMalformed)
}

fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// Login-position extraction (E-11): exactly one `return` parameter, passed
/// to the runtime verbatim. The extraction layer does not validate the return
/// against the allowlist — allowlist exact-match is the runtime's, arriving
/// through its `InvalidReturn` classification. A missing or undecodable
/// parameter is not an out-of-allowlist path, so the two never share an
/// envelope. Unknown keys are ignored, including their duplicates, because
/// every consumed parameter is strict.
fn extract_login(query: Option<&str>) -> Result<String, ExtractionMalformed> {
    let pairs = parse_query_pairs(query.ok_or(ExtractionMalformed)?)?;
    let mut found: Option<String> = None;
    for (key, value) in pairs {
        if key != "return" {
            continue;
        }
        if found.is_some() {
            return Err(ExtractionMalformed);
        }
        found = Some(value);
    }
    found.ok_or(ExtractionMalformed)
}

/// Callback-position extraction (E-12). `state` is required in all cases.
/// `error` presence (any value, including empty) selects the denied outcome
/// and `code` becomes optional — precedence expands nothing because anyone
/// who can rewrite the callback URL can already break the login trivially.
/// Without `error`, exactly one `code` is required. The binding cookie is
/// required in all cases: extraction failure never reaches the runtime, so a
/// request without the binding can never produce the post-validation denial.
fn extract_callback(
    query: Option<&str>,
    cookie_values: &[&[u8]],
) -> Result<CallbackInput, ExtractionMalformed> {
    let pairs = parse_query_pairs(query.ok_or(ExtractionMalformed)?)?;
    let mut state: Option<String> = None;
    let mut code: Option<String> = None;
    let mut error: Option<String> = None;
    for (key, value) in pairs {
        let slot = match key.as_str() {
            "state" => &mut state,
            "code" => &mut code,
            "error" => &mut error,
            _ => continue,
        };
        // Duplicate known keys reject, even byte-identical duplicates — never
        // first-match-wins, mirroring the credential-carrier selector's
        // never-fall-back rule and the duplicate-proof semantics this surface
        // depends on. Scan-level strictness precedes outcome classification,
        // so a duplicated `code` rejects even when `error` would ignore it.
        if slot.is_some() {
            return Err(ExtractionMalformed);
        }
        *slot = Some(value);
    }
    let state = state.ok_or(ExtractionMalformed)?;
    let outcome = if error.is_some() {
        CallbackOutcome::Denied
    } else {
        CallbackOutcome::Code(code.ok_or(ExtractionMalformed)?)
    };
    let binding = extract_binding_cookie(cookie_values)?;
    Ok(CallbackInput {
        state,
        binding,
        outcome,
    })
}

/// Extracts the browser-binding cookie value across all Cookie header values,
/// mirroring the credential-carrier selector's idiom specialized to one name:
/// resource limits before syntax, exact-byte case-sensitive matching, never
/// first-match-wins on duplicates. The extracted value passes verbatim; its
/// semantic validation is the runtime's. Other cookies — including the
/// session cookie — are ignored: the login surface does not authenticate by
/// session cookie at all.
fn extract_binding_cookie(cookie_values: &[&[u8]]) -> Result<String, ExtractionMalformed> {
    if cookie_values.len() > MAX_COOKIE_VALUES {
        return Err(ExtractionMalformed);
    }
    cookie_values
        .iter()
        .try_fold(0usize, |total, field| {
            total
                .checked_add(field.len())
                .filter(|size| *size <= MAX_COOKIE_AGGREGATE_BYTES)
        })
        .ok_or(ExtractionMalformed)?;
    if cookie_values
        .iter()
        .any(|field| !field.iter().all(|byte| matches!(byte, b'\t' | 0x20..=0x7e)))
    {
        return Err(ExtractionMalformed);
    }
    let mut binding: Option<&[u8]> = None;
    for field in cookie_values {
        for segment in field.split(|byte| *byte == b';') {
            let segment = trim_ows(segment);
            let Some(index) = segment.iter().position(|byte| *byte == b'=') else {
                if segment == crate::console_login_response::BINDING_COOKIE_NAME.as_bytes() {
                    return Err(ExtractionMalformed);
                }
                continue;
            };
            // The compared name is the bytes before the first `=` after the
            // single segment trim, with no further normalization. A name
            // carrying interior or padding whitespace simply does not match
            // and its segment is ignored as an unknown cookie.
            if &segment[..index] != crate::console_login_response::BINDING_COOKIE_NAME.as_bytes() {
                continue;
            }
            if binding.is_some() {
                return Err(ExtractionMalformed);
            }
            binding = Some(&segment[index + 1..]);
        }
    }
    let binding = binding.ok_or(ExtractionMalformed)?;
    // The byte-class check above admits only ASCII, so this cannot fail.
    std::str::from_utf8(binding)
        .map(str::to_owned)
        .map_err(|_| ExtractionMalformed)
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

// ---------------------------------------------------------------------------
// Error mapping. Both tables are exhaustive over the current enum with no
// wildcard arm, deliberately: any future variant added to `ConsoleLoginError`
// breaks compilation here and forces a deliberate per-matrix mapping decision.
// The arms stay separate even where they share an envelope — each carries its
// own E-row citation so drift is greppable; merging them would collapse the
// per-variant anchoring the literal-lock idiom exists to preserve.
// ---------------------------------------------------------------------------

/// Login-start position mapping. `AuthorizationRejected` here is unambiguously
/// the token-transport bind or authorization-request build failure — the
/// out-of-allowlist return split into its own variant — so the position split
/// is exact, not heuristic.
#[allow(clippy::match_same_arms)]
fn map_login_error(error: ConsoleLoginError) -> Response {
    match error {
        // E-06: out-of-allowlist return — the contracted classification the SPA
        // consumes, deliberately distinct from malformed extraction (E-11).
        ConsoleLoginError::InvalidReturn => login_error_response(LoginErrorCode::InvalidReturnUrl),
        // E-14: token-transport bind failure or authorization-request build
        // failure at login start — the infrastructure/trust bucket.
        ConsoleLoginError::AuthorizationRejected => {
            login_error_response(LoginErrorCode::LoginUnavailable)
        }
        // E-02: discovery fetch or admission failure.
        ConsoleLoginError::DiscoveryUnavailable => {
            login_error_response(LoginErrorCode::LoginUnavailable)
        }
        // E-04 login half: pending capacity exhaustion or synchronization failure.
        ConsoleLoginError::PendingUnavailable => {
            login_error_response(LoginErrorCode::LoginUnavailable)
        }
        // E-01 defensive: miswired assembly inputs.
        ConsoleLoginError::InvalidConfiguration => {
            login_error_response(LoginErrorCode::LoginUnavailable)
        }
        // Unreachable at login start — `begin` produces no consumption rejection.
        ConsoleLoginError::CallbackRejected => {
            login_error_response(LoginErrorCode::LoginUnavailable)
        }
        // Unreachable at login start — credentials resolve only in `complete`.
        ConsoleLoginError::CredentialUnavailable => {
            login_error_response(LoginErrorCode::LoginUnavailable)
        }
        // Unreachable at login start — no token exchange has begun.
        ConsoleLoginError::TokenExchangeFailed => {
            login_error_response(LoginErrorCode::LoginUnavailable)
        }
        // Unreachable at login start — no identity verification has begun.
        ConsoleLoginError::VerificationFailed => {
            login_error_response(LoginErrorCode::LoginUnavailable)
        }
        // Unreachable at login start — no session issuance has begun.
        ConsoleLoginError::SessionIssuanceFailed => {
            login_error_response(LoginErrorCode::LoginUnavailable)
        }
        // Unreachable at login start — issuance denial is a callback-position
        // classification; the arm exists because the match is deliberately
        // exhaustive.
        ConsoleLoginError::IssuanceDenied => login_error_response(LoginErrorCode::LoginUnavailable),
    }
}

/// Callback-position mapping. `AuthorizationRejected` here is unambiguously
/// the post-validation IdP-error denial (E-03): consumption is the only preceding
/// step, consumption failures are `CallbackRejected`, and the denial branch is
/// the sole remaining producer in this position.
#[allow(clippy::match_same_arms)]
fn map_callback_error(error: ConsoleLoginError) -> Response {
    match error {
        // E-07: core rejection cluster member — wrong browser, replay,
        // mismatched or malformed binding, consumed or expired attempt.
        ConsoleLoginError::CallbackRejected => login_error_response(LoginErrorCode::LoginFailed),
        // E-04 callback half: unavailable pending record is wire-identical in
        // threat terms to a wrong or replayed one.
        ConsoleLoginError::PendingUnavailable => login_error_response(LoginErrorCode::LoginFailed),
        // E-10: verification failure joins the cluster — a distinct status here
        // would be a state/binding oracle from the status bit alone.
        ConsoleLoginError::VerificationFailed => login_error_response(LoginErrorCode::LoginFailed),
        // E-03: the post-validation IdP denial — reachable only after state and
        // binding validation pass, so it cannot be probed.
        ConsoleLoginError::AuthorizationRejected => {
            login_error_response(LoginErrorCode::LoginDenied)
        }
        // E-02: discovery fetch or admission failure.
        ConsoleLoginError::DiscoveryUnavailable => {
            login_error_response(LoginErrorCode::LoginUnavailable)
        }
        // E-08: client credential resolution failure.
        ConsoleLoginError::CredentialUnavailable => {
            login_error_response(LoginErrorCode::LoginUnavailable)
        }
        // E-09: token transport or exchange failure.
        ConsoleLoginError::TokenExchangeFailed => {
            login_error_response(LoginErrorCode::LoginUnavailable)
        }
        // E-13: session issuance failure — never implies a row was or was not written.
        ConsoleLoginError::SessionIssuanceFailed => {
            login_error_response(LoginErrorCode::LoginUnavailable)
        }
        // D-01 point 2: a committed disabled principal is refused at issuance —
        // a post-validation access refusal sharing the 403 denial wire shape,
        // never the infrastructure bucket. Reachable only after state, binding,
        // credential resolution and identity verification all pass, so it is as
        // unprobable as the E-03 denial it shares the envelope with.
        ConsoleLoginError::IssuanceDenied => login_error_response(LoginErrorCode::LoginDenied),
        // E-01 defensive: host policy/keys miswired against the runtime.
        ConsoleLoginError::InvalidConfiguration => {
            login_error_response(LoginErrorCode::LoginUnavailable)
        }
        // Unreachable in callback position — `InvalidReturn` is a begin-only
        // variant; the arm exists because the match is deliberately exhaustive.
        ConsoleLoginError::InvalidReturn => login_error_response(LoginErrorCode::LoginUnavailable),
    }
}

// ---------------------------------------------------------------------------
// Handlers. Response construction goes through `console_login_response` only —
// no independent cookie, header or status assembly exists in this module.
// Neither handler inspects the request method; registration pins GET.
// ---------------------------------------------------------------------------

/// The login-start boundary. Extraction failure is E-11 — never
/// `INVALID_RETURN_URL`, because a missing or undecodable parameter is not an
/// out-of-allowlist path. Assembly absence is a defensive 503: production
/// registration would gate on a complete opt-in, but the handler never assumes
/// it. Everything else is the runtime's classification mapped per the matrix.
pub async fn login<E: Engine + Send + Sync + 'static>(
    State(host): State<Arc<ServerHost<E>>>,
    request: Request,
) -> Response {
    let return_path = match extract_login(request.uri().query()) {
        Ok(return_path) => return_path,
        Err(ExtractionMalformed) => return login_error_response(LoginErrorCode::InvalidRequest),
    };
    let Some(runtime) = host.console_login_assembly.runtime() else {
        return login_error_response(LoginErrorCode::LoginUnavailable);
    };
    match runtime.begin(&return_path).await {
        Ok(start) => login_start_response(&start),
        Err(error) => map_login_error(error),
    }
}

/// The callback boundary. The secret resolver is an explicit parameter — the
/// only seam this slice defines for the production secret-resolution work:
/// registration wraps this handler in a closure constructing the production
/// resolver per request. The error value itself never enters the runtime:
/// the denied arm passes presence only, never the bytes.
pub async fn callback<E: Engine + Send + Sync + 'static>(
    State(host): State<Arc<ServerHost<E>>>,
    request: Request,
    resolve_secret: impl FnOnce() -> Option<ConsoleClientSecret> + Send,
) -> Response {
    let cookie_values: Vec<&[u8]> = request
        .headers()
        .get_all(header::COOKIE)
        .iter()
        .map(axum::http::HeaderValue::as_bytes)
        .collect();
    let input = match extract_callback(request.uri().query(), &cookie_values) {
        Ok(input) => input,
        Err(ExtractionMalformed) => return login_error_response(LoginErrorCode::LoginFailed),
    };
    let Some(runtime) = host.console_login_assembly.runtime() else {
        return login_error_response(LoginErrorCode::LoginUnavailable);
    };
    let (Some(keys), Some(policy)) = (
        host.browser_session_keys.as_ref(),
        host.browser_session_policy.as_ref(),
    ) else {
        return login_error_response(LoginErrorCode::LoginUnavailable);
    };
    // Construction binds references only — no I/O. The clock is the production
    // wall clock; the runtime's own policy guard re-checks the pairing.
    let sessions = BrowserSessionEvidenceStore::new(&host.store, keys, policy, &SystemSessionClock);
    let result = match &input.outcome {
        CallbackOutcome::Denied => {
            runtime
                .complete(
                    &input.state,
                    &input.binding,
                    "",
                    Some(""),
                    &sessions,
                    resolve_secret,
                )
                .await
        }
        CallbackOutcome::Code(code) => {
            runtime
                .complete(
                    &input.state,
                    &input.binding,
                    code,
                    None,
                    &sessions,
                    resolve_secret,
                )
                .await
        }
    };
    match result {
        Ok(completion) => callback_success_response(completion),
        Err(error) => map_callback_error(error),
    }
}

/// Production registration adapter. `callback` takes `resolve_secret` as an
/// explicit third parameter, which no axum `Handler` impl can supply — this
/// adapter is the seam P-02 designed registration to wrap: it constructs the
/// production resolver per request, then delegates.
///
/// Order and purity are deliberate. Capture is pure and zero-I/O, so building
/// the closure performs no secret resolution regardless of what the request
/// later proves to be; when inputs are present, malformed input still never
/// reaches the runtime and the closure drops uninvoked — extraction failure
/// performs exactly zero secret resolution by construction. (The missing-inputs
/// defensive check precedes extraction, so a malformed request on a host
/// without inputs would surface the defensive 503 rather than the extraction
/// 400 — unreachable in production, where registration and input population
/// share one `Complete` condition: one truth, two consumers.) Both `None` arms
/// collapse to the same defensive 503 the other defensive paths use — the arms
/// exist because the handler never assumes.
pub async fn callback_adapter<E: Engine + Send + Sync + 'static>(
    State(host): State<Arc<ServerHost<E>>>,
    request: Request,
) -> Response {
    let Some(inputs) = host.console_login_client_secret.as_ref() else {
        return login_error_response(LoginErrorCode::LoginUnavailable);
    };
    let Some(reference) = inputs.capture() else {
        return login_error_response(LoginErrorCode::LoginUnavailable);
    };
    let resolver = reference.resolver(inputs.config_dir().clone(), |name| std::env::var(name).ok());
    callback(State(host), request, resolver).await
}
