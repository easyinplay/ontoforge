//! Session-cookie request authentication: carrier selection, the cookie
//! decision flow, and disabled enforcement (P-05 slice 1, matrix M-16/M-17,
//! contract §6.4).
//!
//! This module composes already-verified primitives — the credential selector
//! of `ontoforge-auth` and the `session_decision` seam of `ontoforge-storage`
//! — into the per-request cookie authentication path. It owns no crypto, no
//! session lifecycle logic, no CSRF or impersonation surface, and no route
//! registration.
//!
//! Error discipline (M-17): every [`SessionStoreError`] variant collapses to
//! `401 UNAUTHENTICATED` on the cookie path. The wire must not distinguish
//! "no valid session" from store corruption, conflict or unavailability —
//! a second cookie-negative status would both violate the matrix and leak
//! store-health through the authentication oracle.

use axum::http::{HeaderMap, StatusCode, header};
use axum::response::Response;
use ontoforge_auth::request_credentials::{self, RequestCredential};
use ontoforge_auth::scope::{ScopeInputs, attr_types, compile_scope};
use ontoforge_engine::Engine;
use ontoforge_storage::browser_sessions::{BrowserSessionEvidenceStore, SystemSessionClock};

use crate::{ServerHost, context, error};

/// The wire shape of one authentication decision: either the composed error
/// response, or the carrier routed to its authentication leg.
pub(crate) enum Carrier<'a> {
    /// No credential present — the bearer leg's absent shape, 401.
    Absent,
    /// Bearer raw bytes including the scheme (selector-guaranteed ASCII).
    Authorization(&'a [u8]),
    /// Session cookie value bytes (selector-guaranteed cookie-octet subset).
    SessionCookie(&'a [u8]),
    /// Terminal extraction-layer rejection, already composed.
    Reject(Response),
}

/// Extraction adapter over [`select_request_credentials`]: builds the borrowed
/// value vectors from the header map and maps selector outcomes to their wire
/// shapes. Pure extraction — no I/O, no store, no authentication of contents.
///
/// Mapping (contract §1.4, matrix M-16):
/// - `Ambiguous` → **403 `AUTH_AMBIGUOUS`** — two well-formed carriers, never
///   falls through to either leg.
/// - `Malformed` / `TooLarge` → **400 `INVALID_REQUEST`** — extraction-layer
///   rejection; never falls back to the other carrier.
/// - `Absent` / `Authorization` / `SessionCookie` → the corresponding carrier.
pub(crate) fn select_carrier<'a>(
    headers: &'a HeaderMap,
    api_name: &str,
    request_id: &str,
) -> Carrier<'a> {
    let authorization_values: Vec<&[u8]> = headers
        .get_all(header::AUTHORIZATION)
        .iter()
        .map(axum::http::HeaderValue::as_bytes)
        .collect();
    let cookie_values: Vec<&[u8]> = headers
        .get_all(header::COOKIE)
        .iter()
        .map(axum::http::HeaderValue::as_bytes)
        .collect();
    match request_credentials::select_request_credentials(&authorization_values, &cookie_values) {
        Ok(RequestCredential::Absent) => Carrier::Absent,
        Ok(RequestCredential::Authorization(raw)) => Carrier::Authorization(raw),
        Ok(RequestCredential::SessionCookie(raw)) => Carrier::SessionCookie(raw),
        Err(request_credentials::CredentialSelectionError::Ambiguous) => {
            Carrier::Reject(error::wire(
                StatusCode::FORBIDDEN,
                "AUTH_AMBIGUOUS",
                api_name,
                request_id,
            ))
        }
        Err(
            request_credentials::CredentialSelectionError::Malformed
            | request_credentials::CredentialSelectionError::TooLarge,
        ) => Carrier::Reject(error::wire(
            StatusCode::BAD_REQUEST,
            "INVALID_REQUEST",
            api_name,
            request_id,
        )),
    }
}

fn unauthenticated(api_name: &str, request_id: &str) -> Response {
    error::wire(
        StatusCode::UNAUTHORIZED,
        "UNAUTHENTICATED",
        api_name,
        request_id,
    )
}

/// Success metadata of one live cookie decision, carried inside the crate —
/// never through the general [`context::RequestContext`], which stays free of
/// endpoint-specific delivery facts. `General` is the shape every business
/// caller consumes: the request context alone. `Introspection` additionally
/// carries the three delivery facts the session-introspection endpoint is
/// contracted to expose, taken verbatim from the same decision that committed
/// the authentication — no additional database read produced them, and the
/// digest is the lookup digest the decision itself was taken against, never
/// a credential or a proof.
pub(crate) enum CookieOutcome {
    General(context::RequestContext),
    Introspection {
        ctx: context::RequestContext,
        digest: [u8; 32],
        absolute_expires_at: i64,
        committed_idle_expires_at: i64,
    },
}

/// Cookie decision flow (P-05 slice 1 §1.5): consume `session_decision` in
/// place of the restore+snapshot pair, compile scope post-commit, and enforce
/// the principal-disabled rejection exactly per D-01 point 3 / D-04.
///
/// Ordering law of the disabled path: the 401 response is composed FIRST
/// (pure, infallible), the revocation is attempted second (fire-and-log —
/// return value discarded except a payload-free debug log), and the
/// pre-composed 401 is returned regardless of revocation outcome. Neither
/// half gates the other; a persistent revocation failure degrades to
/// per-request 401s — availability cost, never a security hole (D-04
/// piecemeal: each session dies on its next use).
///
/// `delivery` is the caller-declared introspection surface flag (P-09): only
/// the session-introspection endpoint passes `true`, receiving the decision's
/// delivery facts inside [`CookieOutcome::Introspection`]. Every business
/// caller passes `false` and receives the context alone inside
/// [`CookieOutcome::General`]. The flag selects packaging only — the
/// authentication decision itself is identical either way.
pub(crate) async fn authenticate_cookie<E: Engine + Send + Sync + 'static>(
    host: &ServerHost<E>,
    cookie: &str,
    api_name: &str,
    request_id: &str,
    proof_headers: Option<&HeaderMap>,
    delivery: bool,
) -> Result<(CookieOutcome, String), Response> {
    let (Some(keys), Some(policy)) = (
        host.browser_session_keys.as_ref(),
        host.browser_session_policy.as_ref(),
    ) else {
        // Fail closed, non-enumerating: a host without session infrastructure
        // cannot authenticate cookies, and the response must not reveal which
        // leg failed — same envelope as the Absent case.
        return Err(unauthenticated(api_name, request_id));
    };
    let sessions = BrowserSessionEvidenceStore::new(&host.store, keys, policy, &SystemSessionClock);
    // ALL SessionStoreError variants collapse to 401 (M-17 law): the wire
    // must not distinguish session-invalid from store-corrupt, conflict
    // or unavailable. `Conflict` is unreachable in practice (the seam
    // retries internally) but collapses identically — fail closed.
    let Ok(decision) = sessions.session_decision(cookie).await else {
        return Err(unauthenticated(api_name, request_id));
    };
    if decision.principal_disabled() {
        // D-01 point 3 enforcement, exact ordering: compose first, then
        // fire-and-log revoke, then return regardless of outcome.
        let response = unauthenticated(api_name, request_id);
        if sessions.revoke_cookie(cookie).await.is_err() {
            tracing_debug_revoke_failure();
        }
        return Err(response);
    }
    let Ok(compiled) = compile_scope(&ScopeInputs {
        ontology: &decision.active().ontology,
        profile: None,
        attrs: &attr_types(Some(&host.auth_config)),
        scope: decision.scope(),
        sources: None,
    }) else {
        return Err(error::wire(
            StatusCode::SERVICE_UNAVAILABLE,
            "SCOPE_UNAVAILABLE",
            api_name,
            request_id,
        ));
    };
    // P-07 mutation request proof (contract §6.4, matrix S-16): some header
    // map marks this dispatch a mutation intent. The gate runs only here —
    // after the session authenticated successfully, the disabled check passed
    // and the scope compiled (SCOPE_UNAVAILABLE keeps its precedence), before
    // any caller-side body consumption or command admission — because the
    // proof is bound to the trusted digest of a LIVE decision. Bearer legs
    // never carry the proof requirement and read intents pass `None`
    // (unguarded); both precedences are structural, not conditional.
    // Verification reads the exact uncombined field bytes straight out of the
    // borrowed header map — no copies, no normalization, no alternate keys, no
    // additional session reads; cardinality stays with the existing verifier.
    if let Some(headers) = proof_headers {
        let origin_values: Vec<&[u8]> = headers
            .get_all("origin")
            .iter()
            .map(axum::http::HeaderValue::as_bytes)
            .collect();
        let csrf_values: Vec<&[u8]> = headers
            .get_all("x-of-csrf")
            .iter()
            .map(axum::http::HeaderValue::as_bytes)
            .collect();
        let proof_ok = host.browser_request_proof.as_ref().is_some_and(|policy| {
            policy
                .verify(decision.session_digest(), &origin_values, &csrf_values)
                .is_ok()
        });
        if !proof_ok {
            // One static rejection for missing policy and every rejected
            // proof: the wire must not distinguish configuration absence
            // from proof failure, and never reveals which leg failed.
            return Err(error::wire(
                StatusCode::FORBIDDEN,
                "CSRF_MISMATCH",
                api_name,
                request_id,
            ));
        }
    }
    let principal = decision.evidence().principal().clone();
    let ctx = context::RequestContext {
        scope: compiled.for_principal(&principal),
        principal,
        active: std::sync::Arc::clone(decision.active()),
        drift: crate::state::for_host(host).drift_view(decision.active()),
    };
    // The endpoint-specific metadata split is declared by the CALLER, never
    // keyed on the api name: the introspection surface passes `delivery`
    // and receives the decision's own delivery facts alongside the context;
    // every other caller receives the context alone. One decision, one
    // commit — the split only chooses what the same outcomes are packaged
    // into, never re-reads or re-derives anything.
    let outcome = if delivery {
        CookieOutcome::Introspection {
            ctx,
            digest: *decision.session_digest(),
            absolute_expires_at: decision.absolute_expires_at(),
            committed_idle_expires_at: decision.committed_idle_expires_at(),
        }
    } else {
        CookieOutcome::General(ctx)
    };
    Ok((outcome, request_id.to_owned()))
}

/// Payload-free revocation-failure log sink. Never carries the cookie, the
/// principal, counts or store internals — only the fact that one revocation
/// attempt failed. Uses `eprintln`, matching the project's existing
/// operational-warning idiom (`read_audit.rs`).
fn tracing_debug_revoke_failure() {
    eprintln!(
        "disabled-principal session revocation failed; the session remains active until its next use retries revocation"
    );
}
