//! `GET /api/auth/session` — session introspection and CSRF delivery (P-09,
//! matrix M-15/X-05, contract §6.4).
//!
//! The route authenticates through the session Cookie only, reusing the exact
//! extraction and decision composition every business read route already
//! uses: forged-context header rejection first, then the bounded carrier
//! selector, then the live cookie decision — revocation, expiry and the
//! disabled-principal enforcement included. What the Cookie-only surface
//! changes is the BEARER leg's fate, not the extraction layer's: a
//! bearer-only request never authenticates for delivery at all, so it is
//! answered with the same `401 UNAUTHENTICATED` envelope as an absent
//! credential BEFORE any bearer verifier runs — no token is verified, no
//! snapshot is read, and the wire never distinguishes the two absences. Mixed
//! carriers keep their extraction-layer `403 AUTH_AMBIGUOUS` and
//! malformed/oversized carriers their `400 INVALID_REQUEST`, both composed by
//! the shared selector without a leg ever running.
//!
//! On success the response carries exactly three fields: `csrfToken` — the
//! proof derived by the provisioned request-proof policy for the SAME trusted
//! session digest the decision committed against — plus `expiresAt` (the
//! stored absolute deadline) and `idleExpiresAt` (the committed post-touch
//! deadline), both as canonical decimal Unix-second strings per contract
//! invariant 5. No principal identity, no digest, no Cookie emission, no
//! persistence or logging of the proof. Cache shape is not the handler's
//! concern: the path lives inside the auth namespace, so the existing
//! sensitive-response finalizer pins exactly one `Cache-Control: no-store`
//! on success and on every rejection alike, and the handler itself never
//! writes `Set-Cookie`.
//!
//! The handler consumes nothing but the header map: a read-only GET on this
//! route has no body or query constraint beyond what the shared extraction
//! layer already enforces on credential carriers, so the body is never
//! buffered — every carrier classification and every rejection is final
//! before body bytes could matter, and no successful authentication path
//! exists that would need them.
//!
//! Mounting is conditional (`task_plan` GREEN): the route registers exactly
//! when the host carries a complete console login runtime AND a provisioned
//! request-proof policy — the same complete-login condition the login/callback
//! pair keys on, plus the delivery capability the proof derivation requires.
//! Without either, the capability is absent and the path falls through to the
//! pre-existing auth-namespace fallback 404. The defensive 404 arm inside the
//! handler is depth for test-constructed hosts and cannot fire through this
//! registration.

use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::response::Response;
use ontoforge_engine::Engine;
use serde_json::json;

use crate::{ServerHost, context, cookie_auth, error};

/// The introspection handler. Extraction is the shared composition verbatim —
/// `has_forged_context`, then `select_carrier` — and the cookie leg is the
/// shared `authenticate_cookie` decision, called unguarded because a
/// read-only GET never carries the mutation proof gate. Bearer-only and
/// absent carriers converge on the one 401 envelope with no verifier invoked;
/// the selector's own rejections pass through untouched.
pub async fn session<E: Engine + Send + Sync + 'static>(
    State(host): State<Arc<ServerHost<E>>>,
    request: Request,
) -> Response {
    let headers = request.headers();
    let request_id = ulid::Ulid::generate().to_string();
    // Forged-context rejection precedes carrier selection and every later
    // check — the same ordering the general dispatch enforces.
    if context::has_forged_context(headers) {
        return error::wire(
            StatusCode::BAD_REQUEST,
            "INVALID_REQUEST",
            "session",
            &request_id,
        );
    }
    let carrier = cookie_auth::select_carrier(headers, "session", &request_id);
    let cookie = match carrier {
        cookie_auth::Carrier::Reject(response) => return response,
        // Cookie-only surface (contract §6.4, matrix M-15): delivery never
        // authenticates a bearer. Absent and bearer-only requests share the
        // exact same envelope, composed here — critically BEFORE any bearer
        // verifier runs: no `authenticate` call, no snapshot read, no store
        // access on a leg that can never succeed.
        cookie_auth::Carrier::Absent | cookie_auth::Carrier::Authorization(_) => {
            return error::wire(
                StatusCode::UNAUTHORIZED,
                "UNAUTHENTICATED",
                "session",
                &request_id,
            );
        }
        cookie_auth::Carrier::SessionCookie(raw) => {
            // The selector guarantees cookie-octet bytes (0x21–0x7e subset);
            // UTF-8 conversion is infallible by construction — the identical
            // conversion the general dispatch performs.
            std::str::from_utf8(raw).expect("selector byte-class guarantee")
        }
    };
    let (outcome, request_id) =
        match cookie_auth::authenticate_cookie(&host, cookie, "session", &request_id, None, true)
            .await
        {
            Ok(value) => value,
            Err(response) => return response,
        };
    // `true` is passed above, so the cookie leg packages the introspection
    // variant by construction; `General` is unreachable through this call and
    // the arm is defense in depth for test-constructed hosts, never a
    // production path.
    let cookie_auth::CookieOutcome::Introspection {
        digest,
        absolute_expires_at,
        committed_idle_expires_at,
        ..
    } = outcome
    else {
        return error::wire(StatusCode::NOT_FOUND, "NOT_FOUND", "session", &request_id);
    };
    let Some(policy) = host.browser_request_proof.as_ref() else {
        return error::wire(StatusCode::NOT_FOUND, "NOT_FOUND", "session", &request_id);
    };
    // The proof text is moved into the response body and never copied, logged
    // or compared here.
    let token = policy.derive(&digest);
    error::response(
        StatusCode::OK,
        &request_id,
        json!({
            "csrfToken": token.expose_token_value(),
            "expiresAt": absolute_expires_at.to_string(),
            "idleExpiresAt": committed_idle_expires_at.to_string(),
        }),
    )
}
