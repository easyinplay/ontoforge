//! `POST /api/auth/logout` — guarded browser session logout (P-10, matrix
//! M-14/X-04, contract §6.4).
//!
//! The route authenticates through the session Cookie only, reusing the exact
//! extraction and decision composition the session-introspection route and
//! every business route already share: forged-context header rejection first,
//! then the bounded carrier selector, then the live cookie decision —
//! revocation, expiry and the disabled-principal enforcement included, with
//! the mutation proof gate composed inside the decision. What the Cookie-only
//! surface changes is the BEARER leg's fate, not the extraction layer's: a
//! bearer-only request never authenticates for logout at all — no bearer
//! verifier runs, no token is verified — so it is answered with the same `401
//! UNAUTHENTICATED` envelope as an absent credential BEFORE any verifier is
//! consulted. Mixed carriers keep their extraction-layer `403
//! AUTH_AMBIGUOUS` and malformed/oversized carriers their `400
//! INVALID_REQUEST`, both composed by the shared selector without a leg ever
//! running. An already-revoked or unknown cookie is simply an unauthenticated
//! request — the same 401 (X-04): no benign-success carve-out exists that
//! would leak valid-vs-invalid session state to anyone submitting a found
//! cookie value.
//!
//! Ordering (M-14 restating the P-07 law): forged/carrier selection, the live
//! session decision and the scope compilation all precede the proof check;
//! the proof check precedes ALL revocation work. Because the proof gate lives
//! inside the shared decision composition, the ordering exists exactly once —
//! this handler adds no second gate and no second session read. A proof
//! rejection therefore provably leaves the session fully usable, and a
//! successful decision is the only path that can reach the revoke call.
//!
//! The revoke itself is the existing guarded storage primitive — digest
//! lookup, row lock, terminal hold — invoked through its cookie facade so no
//! token parsing is duplicated here. The primitive is idempotent: an
//! already-revoked row is an acknowledged no-op success, so two concurrent
//! requests both admitted before either revocation lands may both receive
//! 204, while sequential reuse of the revoked cookie never reaches revocation
//! at all (the decision is 401 first). Only the authenticated session is ever
//! revoked — the digest is derived from exactly the cookie the decision
//! committed against.
//!
//! Success is exactly `204 No Content` with an empty body (X-04). The session
//! cookie is deliberately NOT cleared: any cookie write is a mutation surface,
//! and the revocation is server-side terminal regardless of what the browser
//! retains — a retained-but-revoked cookie's next use is the 401 M-14 already
//! pins. Cache shape is again not the handler's concern: the path lives
//! inside the auth namespace, so the existing sensitive-response finalizer
//! pins exactly one `Cache-Control: no-store` on success and on every
//! rejection alike, and the handler itself never writes `Set-Cookie`.
//!
//! Revocation failure maps to one static `503 LOGIN_UNAVAILABLE` response —
//! the infrastructure/operator bucket of the cookie-surface taxonomy, whose
//! contract is exactly "never implies a write did or did not happen". A
//! commit whose outcome is uncertain therefore fails closed WITHOUT claiming
//! success and without claiming no change; no automatic retry beyond the
//! primitive's own bounded conflict retry is added, and no rollback is
//! promised. All store-error variants collapse into the one bucket by the
//! same argument the cookie path uses elsewhere: the wire must not
//! distinguish store corruption, conflict exhaustion or unavailability.
//!
//! The handler consumes nothing but the header map: logout takes no
//! parameters, and the proof gate precedes any body consumption inside the
//! shared composition, so no body shape can be load-bearing and the body is
//! never buffered — no body-driven bypass exists by construction.
//!
//! Mounting is conditional (`task_plan` GREEN): the route registers exactly
//! when the host carries a complete console login runtime AND a provisioned
//! request-proof policy — a host that cannot verify proofs must never mount
//! the proof-gated mutation, and a host without the complete login flow never
//! mounts the auth mutation surface at all. Without either, the path falls
//! through to the pre-existing auth-namespace fallback 404. The defensive
//! arms inside the handler are depth for test-constructed hosts and cannot
//! fire through this registration.

use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use ontoforge_engine::Engine;
use ontoforge_storage::browser_sessions::{BrowserSessionEvidenceStore, SystemSessionClock};

use crate::{ServerHost, context, cookie_auth, error};

/// The logout handler. Extraction is the shared composition verbatim —
/// `has_forged_context`, then `select_carrier` — and the cookie leg is the
/// shared `authenticate_cookie` decision, called with the borrowed header map
/// as the mutation proof surface (the P-07 gate: the verifier reads the exact
/// uncombined Origin/`X-Of-Csrf` field bytes out of the map inside the
/// decision, bound to the trusted digest of the live session). Bearer-only
/// and absent carriers converge on the one 401 envelope with no verifier
/// invoked; the selector's own rejections pass through untouched. On a
/// successful decision the authenticated session — and only it — is revoked
/// through the existing guarded primitive, and the response is the empty 204
/// or the static unavailable bucket.
pub async fn logout<E: Engine + Send + Sync + 'static>(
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
            "logout",
            &request_id,
        );
    }
    let carrier = cookie_auth::select_carrier(headers, "logout", &request_id);
    let cookie = match carrier {
        cookie_auth::Carrier::Reject(response) => return response,
        // Cookie-only surface (contract §6.4, matrix M-14): logout never
        // authenticates a bearer. Absent and bearer-only requests share the
        // exact same envelope, composed here — critically BEFORE any bearer
        // verifier runs: no `authenticate` call, no snapshot read, no store
        // access on a leg that can never succeed.
        cookie_auth::Carrier::Absent | cookie_auth::Carrier::Authorization(_) => {
            return error::wire(
                StatusCode::UNAUTHORIZED,
                "UNAUTHENTICATED",
                "logout",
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
    // `false` is passed for the delivery flag: logout is not the
    // introspection surface and consumes no delivery facts — the `General`
    // variant is therefore produced by construction. The proof gate inside
    // the decision is the whole mutation guard: carrier selection, the live
    // session decision, the disabled check and the scope compilation all
    // precede it, and it precedes every line below — so no rejection path can
    // reach the revoke call.
    let (outcome, request_id) = match cookie_auth::authenticate_cookie(
        &host,
        cookie,
        "logout",
        &request_id,
        Some(headers),
        false,
    )
    .await
    {
        Ok(value) => value,
        Err(response) => return response,
    };
    // `false` was passed above, so the cookie leg packages the general
    // variant by construction; `Introspection` is unreachable through this
    // call and the arm is defense in depth for test-constructed hosts, never
    // a production path. The context itself is consumed no further: logout
    // revokes the authenticated session unconditionally — it is not a
    // scope-gated operation (M-14 pins no grant requirement) — but the scope
    // compilation has already run inside the shared decision, preserving the
    // exact ordering and failure semantics every other cookie mutation
    // carries, including `SCOPE_UNAVAILABLE` precedence over the proof check.
    let cookie_auth::CookieOutcome::General(_ctx) = outcome else {
        return error::wire(StatusCode::NOT_FOUND, "NOT_FOUND", "logout", &request_id);
    };
    let (Some(keys), Some(policy)) = (
        host.browser_session_keys.as_ref(),
        host.browser_session_policy.as_ref(),
    ) else {
        // Unreachable through the registration: a successful decision cannot
        // exist on a host without session infrastructure (the decision itself
        // fails closed 401 there). Defense in depth, fail closed into the same
        // static bucket as any other revocation-path infrastructure failure.
        return error::wire(
            StatusCode::SERVICE_UNAVAILABLE,
            "LOGIN_UNAVAILABLE",
            "logout",
            &request_id,
        );
    };
    let sessions = BrowserSessionEvidenceStore::new(&host.store, keys, policy, &SystemSessionClock);
    // The one business mutation the route owns: revoke exactly the
    // authenticated session through the existing guarded primitive's cookie
    // facade. The facade's own private parser digests the same cookie string
    // the decision committed against — no token parsing is duplicated here
    // and no second session read or write exists anywhere in the handler.
    // Idempotency is the primitive's own: an already-revoked row is an
    // acknowledged no-op success, so concurrent admissions may both receive
    // 204 while sequential reuse never reaches this line at all.
    if sessions.revoke_cookie(cookie).await.is_err() {
        // Every store-error variant — corruption, conflict exhaustion,
        // uncertain commit, unavailability — collapses into the one static
        // bucket. The response claims neither that a write happened nor that
        // none did: on uncertain revocation the wire fails closed without
        // asserting change or no-change, exactly the bucket's contract.
        return error::wire(
            StatusCode::SERVICE_UNAVAILABLE,
            "LOGIN_UNAVAILABLE",
            "logout",
            &request_id,
        );
    }
    // Success is the empty 204 of X-04: no body content of any kind, no
    // `Set-Cookie` — the cookie is deliberately not cleared because the
    // revocation is server-side terminal — and the singleton `no-store`
    // comes from the auth-namespace finalizer outside. The request id rides
    // along exactly as on every other response this host composes.
    let mut response = StatusCode::NO_CONTENT.into_response();
    response.headers_mut().insert(
        "x-request-id",
        HeaderValue::from_str(&request_id).expect("server-generated ULID"),
    );
    response
}
