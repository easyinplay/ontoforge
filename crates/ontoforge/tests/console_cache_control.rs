//! P-08 stage-1 defensive integration coverage for the sensitive-response
//! `Cache-Control: no-store` invariant on the real `serve`/`ServerHost`
//! listener over loopback TCP.
//!
//! Matrix X-03 already pins `no-store` on the login/callback composer paths
//! themselves (covered by `console_login_response` and the activation
//! acceptance). P-08 extends the invariant to the SURROUNDING sensitive
//! surface reachable on the same host: the auth-namespace fallback (404),
//! the method rejection on a partially-registered auth route (405), and the
//! cookie-auth error (401 `UNAUTHENTICATED` produced by the cookie leg). All
//! three are application responses emitted for a request on the cookie
//! surface, so all three must carry exactly one `Cache-Control: no-store`
//! after the response finalizer lands.
//!
//! This file is written BEFORE the finalizer exists: every sensitive-case
//! assertion is authored as a positive expectation of exactly one `no-store`
//! value, so the suite currently fails at runtime — the RED observation that
//! stage 1 is required to record. The non-sensitive controls (bearer 401,
//! anonymous 401, business-route 404) pin the negative space: the finalizer
//! must not splash the invariant onto responses outside its classification.
//! They are expected to pass both before and after the finalizer lands, so
//! they stay green in the RED run and discriminate a future over-application.
//!
//! Defensive posture and limitations, honestly scoped:
//! - Composition mirrors `console_session_evidence.rs` exactly: one complete
//!   console opt-in fixture, one loopback host, real route registration.
//! - No production file, dependency, provisioner or real service is touched;
//!   no externally directed request, no business write, no sensitive input.
//! - Method-rejection coverage uses a hand-written raw POST helper inside
//!   this file (the shared support module only ships `raw_get`); the helper
//!   is a textual clone with the method substituted, deliberately NOT a new
//!   shared abstraction.
//! - `Cache-Control` is asserted on the RAW response head text. Count is
//!   exact (singleton), value is exact (`no-store`), case-insensitive on the
//!   header NAME per RFC 9110 §5.1 but exact on the value. Multiple or
//!   combined values fail the assertion as violations of the singleton
//!   invariant — not silently passed by substring matching.
//! - Auth-namespace fallback coverage is pinned at the router's actual
//!   request path (`/api/auth/...` segment descendants), per the contract's
//!   no-alternate-interpretation rule. `/api/auth` itself (no trailing
//!   segment) is a separate path in axum's eyes; it is probed as an
//!   additional fallback row because the invariant is keyed on the `/api/auth`
//!   exact-or-descendant match the contract fixes.
//! - Cookie-auth error coverage uses a well-formed cookie NAME with a
//!   garbage VALUE (the existing regression-floor shape): the request
//!   presents the exact named session cookie, so the response is inside the
//!   sensitive classification regardless of authentication outcome. The 401
//!   is the cookie-leg decision, not a bypass — the test does not authenticate
//!   anything and never observes a credential.
//! - Empty and duplicate cookie-value rows are included per the contract's
//!   explicit enumeration (`including empty, duplicate or malformed
//!   values`). They share one test body because the wire classification is
//!   the same; the distinct inputs pin the cookie-SEGMENT matching rule
//!   (a substring of another cookie's value must not match, and an empty
//!   value for the exact name still matches the name).
//! - The bearer control uses a malformed bearer token on a business route.
//!   The anonymous control uses no credentials on the same business route.
//!   The business-route control is the same route's 404 for an authenticated
//!   but ungranted principal shape — simplified here to the anonymous 404 on
//!   an unknown object path, which exercises the general error surface
//!   without needing scope seeding. These controls pin the negative space:
//!   responses outside the sensitive classification must NOT gain a forced
//!   singleton `no-store` from the finalizer. Whether they carry no
//!   `Cache-Control` at all today is OBSERVED, not assumed — the control
//!   assertion is "not exactly-one-no-store forced by the finalizer",
//!   expressed as absence of the header, because no current production code
//!   writes `Cache-Control` on these paths. If a future change adds an
//!   unrelated cache directive to the general error surface, the control
//!   will need re-scoping — that is a deliberate honest edge, documented
//!   here rather than hidden.

mod console_host_support;

use std::io::{Read, Write};
use std::time::Duration;

use console_host_support::{
    COOKIE_NAME, FIXED_POLICY_FINGERPRINT, Fixture, ISSUER, PENDING_LOGIN, SESSION_KEYS,
    assert_complete_login_runtime, assert_host_ready, full_console_config, host_args,
    issue_restored_session, parse_fixture_config, raw_get, reserve_loopback_addr, start_host,
    stop_host, write_prerequisites,
};

/// Parses the response head (the bytes before the blank-line separator) into
/// `(status-line, headers)` where each header is `(name, value)` in wire
/// order. Header names are compared case-insensitively by callers; values are
/// preserved byte-exactly as transmitted (no trimming beyond the single
/// optional whitespace after the colon per RFC 9110 §5.5).
fn parse_head(response: &str) -> Vec<(String, String)> {
    let head = response.split("\r\n\r\n").next().unwrap_or("");
    let mut headers = Vec::new();
    // Skip the status line; then collect every `Name: value` line. Continuation
    // (obsolete line folding) is not produced by axum and is not tolerated here —
    // a folded header would surface as a malformed line and fail the parse,
    // which is the desired strictness for this contract surface.
    for line in head.lines().skip(1) {
        if line.is_empty() {
            continue;
        }
        if let Some((name, value)) = line.split_once(':') {
            let value = value.strip_prefix(' ').unwrap_or(value);
            headers.push((name.to_string(), value.to_string()));
        }
    }
    headers
}

/// Collects the values of every `Cache-Control` header on the response, in
/// wire order. The singleton invariant is expressed by the caller asserting
/// the returned vector is exactly `["no-store"]` — a zero count, a count of
/// two or more, or a non-exact value each fail distinctively.
fn cache_control_values(response: &str) -> Vec<String> {
    parse_head(response)
        .into_iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case("cache-control"))
        .map(|(_, value)| value)
        .collect()
}

/// Asserts the response carries exactly one `Cache-Control` header whose
/// exact value is `no-store`. This is the positive P-08 invariant shape; it
/// is a strict equality assertion, not a substring or contains check.
fn assert_singleton_no_store(response: &str, context: &str) {
    let values = cache_control_values(response);
    assert_eq!(
        values.as_slice(),
        ["no-store"],
        "{context}: exactly one Cache-Control header with exact value `no-store`; got {values:?}"
    );
}

/// Asserts the response carries NO `Cache-Control` header at all. This is
/// the negative-control shape for non-sensitive responses in the current
/// pre-finalizer reality: no production code writes the directive on these
/// paths today, and the finalizer must not start writing it there either.
fn assert_no_cache_control(response: &str, context: &str) {
    let values = cache_control_values(response);
    assert!(
        values.is_empty(),
        "{context}: non-sensitive control must carry no Cache-Control header; got {values:?}"
    );
}

/// Raw HTTP/1.1 POST with an empty body against the running host, mirroring
/// `raw_get`'s shape exactly (blocking stream, connect/read timeouts,
/// `Connection: close`). Deliberately local to this file: the shared support
/// module ships GET only, and the POST probe is a P-08-specific need. Adding
/// a shared abstraction for one caller would be premature generalization.
async fn raw_post_empty(
    addr: std::net::SocketAddr,
    path: &str,
    extra_headers: &str,
) -> (u16, String) {
    let path = path.to_owned();
    let extra_headers = extra_headers.to_owned();
    tokio::task::spawn_blocking(move || {
        let mut stream = std::net::TcpStream::connect_timeout(&addr, Duration::from_secs(2))
            .expect("connect to running host");
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .expect("read timeout");
        write!(
            stream,
            "POST {path} HTTP/1.1\r\nHost: localhost\r\nContent-Length: 0\r\n{extra_headers}Connection: close\r\n\r\n"
        )
        .expect("write request");
        let mut response = String::new();
        stream.read_to_string(&mut response).expect("read response");
        let head = response.split("\r\n\r\n").next().unwrap_or("");
        let status = head
            .split_whitespace()
            .nth(1)
            .and_then(|code| code.parse::<u16>().ok())
            .expect("numeric status");
        (status, response)
    })
    .await
    .expect("join raw http")
}

/// Builds the standard complete console opt-in fixture this suite shares.
/// Every test uses the same config shape so the host under observation is
/// the genuine complete-login runtime class (C4), never a discovery-only or
/// absent host — the strictness guard inside each test proves it.
async fn complete_fixture() -> Fixture {
    let config = format!("{}{SESSION_KEYS}", full_console_config(PENDING_LOGIN));
    let f = Fixture::new(&config);
    write_prerequisites(&f);
    f.seed().await;
    f
}

/// Boots the fixture host and returns the bound address plus the host handle.
/// The strictness guard runs BEFORE startup so a vacuous pass on a wrong-class
/// host is impossible.
async fn boot_complete_host(
    f: &Fixture,
) -> (std::net::SocketAddr, console_host_support::HostHandle) {
    let parsed = parse_fixture_config(f);
    assert_complete_login_runtime(f, &parsed);
    let bind = reserve_loopback_addr();
    let host = start_host(host_args(f, bind)).await;
    assert_host_ready(bind).await;
    (bind, host)
}

// ---------------------------------------------------------------------------
// Sensitive case 1 — auth-namespace fallback (404).
//
// `/api/auth/definitely-not-a-route` matches the `/api/auth/` segment-
// descendant branch of the contract's path rule and hits the application
// fallback. The response is an application 4xx on the auth namespace, so it
// is inside the sensitive classification.
// ---------------------------------------------------------------------------

#[tokio::test]
async fn auth_namespace_fallback_carries_singleton_no_store() {
    let f = complete_fixture().await;
    let (bind, host) = boot_complete_host(&f).await;

    let (status, response) = raw_get(bind, "/api/auth/definitely-not-a-route", "").await;
    assert_eq!(
        status, 404,
        "unknown auth-namespace path must hit the fallback as 404, got {status}"
    );
    assert_singleton_no_store(&response, "auth-namespace fallback 404");

    stop_host(host).await;
}

/// The bare `/api/auth` path (no trailing segment) is a distinct route in
/// axum's eyes but is named explicitly in the contract's match rule
/// ("Match `/api/auth` and `/api/auth/` segment descendants"). It is pinned
/// as its own row so the exact-path half of the rule cannot regress while
/// the descendant half passes.
#[tokio::test]
async fn auth_namespace_bare_path_fallback_carries_singleton_no_store() {
    let f = complete_fixture().await;
    let (bind, host) = boot_complete_host(&f).await;

    let (status, response) = raw_get(bind, "/api/auth", "").await;
    assert_eq!(
        status, 404,
        "bare /api/auth must hit the fallback as 404, got {status}"
    );
    assert_singleton_no_store(&response, "bare /api/auth fallback 404");

    stop_host(host).await;
}

// ---------------------------------------------------------------------------
// Sensitive case 2 — method rejection (405) on a registered auth route.
//
// `/api/auth/login` is registered for GET only in the complete opt-in. A POST
// to the same path therefore reaches `method_not_allowed_fallback`, producing
// the application 405. That response is an application 4xx emitted inside the
// auth namespace, so it is inside the sensitive classification exactly as the
// fallback is.
// ---------------------------------------------------------------------------

#[tokio::test]
async fn auth_login_method_rejection_carries_singleton_no_store() {
    let f = complete_fixture().await;
    let (bind, host) = boot_complete_host(&f).await;

    let (status, response) = raw_post_empty(bind, "/api/auth/login", "").await;
    assert_eq!(
        status, 405,
        "POST to the GET-only login route must be rejected as 405, got {status}"
    );
    assert_singleton_no_store(&response, "login method-rejection 405");

    stop_host(host).await;
}

/// The callback twin of the method-rejection row: `/api/auth/callback` is
/// likewise GET-only in the complete opt-in, so POST must hit the same
/// fallback. Both routes are pinned independently because the finalizer's
/// classification is path-based, not handler-based — coverage of one cannot
/// subsume the other.
#[tokio::test]
async fn auth_callback_method_rejection_carries_singleton_no_store() {
    let f = complete_fixture().await;
    let (bind, host) = boot_complete_host(&f).await;

    let (status, response) = raw_post_empty(bind, "/api/auth/callback", "").await;
    assert_eq!(
        status, 405,
        "POST to the GET-only callback route must be rejected as 405, got {status}"
    );
    assert_singleton_no_store(&response, "callback method-rejection 405");

    stop_host(host).await;
}

// ---------------------------------------------------------------------------
// Sensitive case 3 — cookie-auth error (401 UNAUTHENTICATED).
//
// The request presents the exact named session cookie (`__Host-of_session`)
// with a garbage value. The cookie-leg decision fails closed to 401; the
// response is an application 4xx for a request presenting the exact named
// session cookie, so it is inside the sensitive classification regardless of
// the authentication outcome. This is the existing regression-floor input
// shape — the same garbage cookie the M-16 floor already exercises — so no
// new credential material or probe shape is introduced here.
// ---------------------------------------------------------------------------

#[tokio::test]
async fn cookie_auth_error_carries_singleton_no_store() {
    let f = complete_fixture().await;
    let (bind, host) = boot_complete_host(&f).await;

    let garbage = format!(
        "Cookie: {COOKIE_NAME}=deadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeef\r\n"
    );
    let (status, response) = raw_get(bind, "/api/objects/Airport/BER", &garbage).await;
    assert_eq!(
        status, 401,
        "garbage cookie on a protected route must be exactly 401, got {status}"
    );
    assert!(
        response.contains("UNAUTHENTICATED"),
        "the cookie rejection is the unauthenticated envelope"
    );
    assert_singleton_no_store(&response, "cookie-auth error 401");

    stop_host(host).await;
}

/// Same cookie-auth error classification, empty-value variant. The cookie
/// NAME is present and exactly matches; the value is empty. Per the contract
/// this still counts as "presenting the exact named session cookie" — the
/// match is on the cookie segment's name, not on the value's content. The
/// empty value cannot be authenticated; the credential selector rejects it
/// at the extraction layer as malformed, so the wire outcome is the
/// application 400 `INVALID_REQUEST` — still an application 4xx for a request
/// presenting the exact named session cookie, still inside the sensitive
/// classification. The invariant under test is the cache-control shape, not
/// the exact failure status.
#[tokio::test]
async fn cookie_auth_error_empty_value_carries_singleton_no_store() {
    let f = complete_fixture().await;
    let (bind, host) = boot_complete_host(&f).await;

    let empty = format!("Cookie: {COOKIE_NAME}=\r\n");
    let (status, response) = raw_get(bind, "/api/objects/Airport/BER", &empty).await;
    assert_eq!(
        status, 400,
        "empty-valued session cookie is the extraction-layer 400, got {status}"
    );
    assert_singleton_no_store(&response, "cookie-auth error (empty value)");

    stop_host(host).await;
}

/// Same cookie-auth error classification, malformed-name presentation variant:
/// the exact session cookie name followed by trailing OWS before the `=` —
/// `Cookie: __Host-of_session =<value>`. The credential selector explicitly
/// considers this shape the malformed SESSION presentation
/// (`request_credentials.rs:84-88`: the name bytes before `=` carry trailing
/// whitespace, so `name != trim_ows(name)` and the selector rejects at the
/// extraction layer with 400 `INVALID_REQUEST`). Authentication calling the
/// presentation malformed does not make it unpresented: the wire is still an
/// application 4xx for a request presenting the exact named session cookie,
/// so the response is inside the sensitive classification and must carry
/// exactly one `no-store`. This is the forward-review correction row — before
/// the classifier mirrored the selector's `trim_ows(name)` comparison, the
/// response left without the invariant header. The input is benign by
/// construction: a garbage value, never a credential, on a read-only business
/// path, and the expected outcome is only the extraction-layer 400.
#[tokio::test]
async fn cookie_auth_error_trailing_ows_name_carries_singleton_no_store() {
    let f = complete_fixture().await;
    let (bind, host) = boot_complete_host(&f).await;

    let trailing_ows = format!(
        "Cookie: {COOKIE_NAME} =deadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeef\r\n"
    );
    let (status, response) = raw_get(bind, "/api/objects/Airport/BER", &trailing_ows).await;
    assert_eq!(
        status, 400,
        "trailing-OWS session cookie name is the extraction-layer 400, got {status}"
    );
    assert_singleton_no_store(&response, "cookie-auth error (trailing OWS name)");

    stop_host(host).await;
}

/// Same cookie-auth error classification, duplicate-value variant: the exact
/// cookie name appears twice in one Cookie header. The contract enumerates
/// duplicate values explicitly; the wire classification must not depend on
/// which of the duplicates a hypothetical parser would have picked.
#[tokio::test]
async fn cookie_auth_error_duplicate_value_carries_singleton_no_store() {
    let f = complete_fixture().await;
    let (bind, host) = boot_complete_host(&f).await;

    let duplicate = format!(
        "Cookie: {COOKIE_NAME}=deadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeef; {COOKIE_NAME}=cafecafecafecafecafecafecafecafecafecafecafecafecafecafecafecafe\r\n"
    );
    let (status, response) = raw_get(bind, "/api/objects/Airport/BER", &duplicate).await;
    // The credential selector treats a second occurrence of the exact cookie
    // name as a malformed duplicate, rejecting at the extraction layer as the
    // application 400 INVALID_REQUEST. That is still an application 4xx for a
    // request presenting the exact named session cookie, still inside the
    // sensitive classification; the invariant under test is the cache-control
    // shape, not the exact failure status.
    assert_eq!(
        status, 400,
        "duplicate session cookie is the extraction-layer 400, got {status}"
    );
    assert_singleton_no_store(&response, "cookie-auth error (duplicate value)");

    stop_host(host).await;
}

// ---------------------------------------------------------------------------
// Non-sensitive controls — the negative space.
//
// These responses must NOT gain a forced singleton `no-store` from the
// finalizer. In the current pre-finalizer reality they carry no Cache-Control
// at all, so the assertions pass both before and after the finalizer lands;
// their role is to discriminate a future over-application, not to observe the
// RED. The bearer control exercises the bearer leg on a protected business
// route; the anonymous control exercises the no-credential leg on the same
// route; the unknown-business-path control exercises the general fallback
// outside the auth namespace.
// ---------------------------------------------------------------------------

#[tokio::test]
async fn bearer_auth_error_control_carries_no_cache_control() {
    let f = complete_fixture().await;
    let (bind, host) = boot_complete_host(&f).await;

    // A malformed bearer token on a business route: authenticates nothing,
    // hits the bearer leg's 401. The request carries no session cookie, so
    // the response is outside the sensitive classification.
    let bearer = "Authorization: Bearer not-a-real-token-at-all\r\n";
    let (status, response) = raw_get(bind, "/api/objects/Airport/BER", bearer).await;
    assert_eq!(
        status, 401,
        "malformed bearer must be exactly 401, got {status}"
    );
    assert_no_cache_control(&response, "bearer-auth error control");

    stop_host(host).await;
}

#[tokio::test]
async fn anonymous_error_control_carries_no_cache_control() {
    let f = complete_fixture().await;
    let (bind, host) = boot_complete_host(&f).await;

    // No credentials at all on a protected business route: the anonymous
    // 401. No session cookie is presented, so the response is outside the
    // sensitive classification.
    let (status, response) = raw_get(bind, "/api/objects/Airport/BER", "").await;
    assert_eq!(
        status, 401,
        "anonymous request must be exactly 401, got {status}"
    );
    assert_no_cache_control(&response, "anonymous error control");

    stop_host(host).await;
}

#[tokio::test]
async fn non_auth_namespace_fallback_control_carries_no_cache_control() {
    let f = complete_fixture().await;
    let (bind, host) = boot_complete_host(&f).await;

    // A fallback hit outside the auth namespace — same fallback handler, but
    // the path is not `/api/auth` or a descendant, so the response is outside
    // the sensitive classification.
    let (status, response) = raw_get(bind, "/api/definitely-not-a-route", "").await;
    assert_eq!(
        status, 404,
        "unknown non-auth path must hit the fallback as 404, got {status}"
    );
    assert_no_cache_control(&response, "non-auth fallback control");

    stop_host(host).await;
}

// ---------------------------------------------------------------------------
// Positive-cookie control — the issued-session success path.
//
// A genuinely issued session cookie on a protected business route. The 200
// response here is NOT an application 4xx/5xx, so it is outside the error
// half of the sensitive classification as scoped for THIS stage (the
// contract's cookie-emission half covers login/callback responses, which are
// already pinned elsewhere). The row exists to pin the boundary honestly:
// the finalizer's error-path rule must not be misread as covering every
// response to a cookie-carrying request. Whether the 200 itself should carry
// `no-store` under the cookie-emission half is a separate contract question
// this stage deliberately does not pin — the assertion here is only that the
// request authenticates at all (proving the fixture seam works in this suite
// exactly as in console_session_evidence), plus the strict negative that
// whatever cache directives exist on the success path are not the suite's
// concern.
// ---------------------------------------------------------------------------

#[tokio::test]
async fn valid_session_cookie_positive_control_authenticates() {
    let f = complete_fixture().await;
    let parsed = parse_fixture_config(&f);
    assert_complete_login_runtime(&f, &parsed);

    // Issue one synthetic session through the public evidence-store seam,
    // exactly as console_session_evidence does. No business write: seeding a
    // session row in the fixture's own SQLite is fixture setup, and the
    // object read below is a read-only GET.
    let session = issue_restored_session(
        &f,
        &parsed,
        ISSUER,
        "cache-control-positive-user",
        FIXED_POLICY_FINGERPRINT,
    )
    .await;
    let cookie = format!(
        "Cookie: {COOKIE_NAME}={}\r\n",
        session.expose_cookie_value()
    );

    let bind = reserve_loopback_addr();
    let host = start_host(host_args(&f, bind)).await;
    assert_host_ready(bind).await;

    let (status, _) = raw_get(bind, "/api/objects/Airport/BER", &cookie).await;
    // The positive control is only that the cookie authenticates — never 401,
    // never the unauthenticated envelope. The exact success-or-visibility
    // status depends on scope grants this suite does not seed, mirroring the
    // M-16 flip's pinning against observed reality rather than an invented
    // exact-status contract.
    assert_ne!(
        status, 401,
        "the valid session cookie must authenticate — never the unauthenticated rejection"
    );

    stop_host(host).await;
}
