//! Outbound `Cache-Control: no-store` finalizer for the existing sensitive
//! application surface (P-08, matrix X-03 extension).
//!
//! One stateless outer middleware is the single classification authority. It
//! never authenticates, never normalizes, and never touches status, body or
//! any other header: a response either leaves with exactly one
//! `Cache-Control: no-store` (any existing values of that header replaced) or
//! passes through byte-identically. The classification has four independent
//! branches:
//!
//! 1. **Auth namespace.** The request path is exactly `/api/auth` or carries
//!    the `/api/auth/` segment prefix, compared on the raw path bytes axum
//!    routed on. No alternate interpretation: no percent-decoding, no
//!    case-folding, no trailing-slash or dot-segment canonicalization — a
//!    path that needs normalization to match simply is not in the namespace,
//!    matching the router's own refusal semantics. This branch is
//!    status-independent: fallback (404), method rejection (405) and the
//!    login/callback composer's own responses are all covered, so a response
//!    that loses its composer-set directive for any reason still exits with
//!    the invariant rather than in silence.
//! 2. **Cookie emission.** Any `Set-Cookie` response header targets either
//!    fixed cookie name — the browser binding or the session — by exact
//!    case-sensitive byte comparison of the first `=` segment of the first
//!    `;` segment, mirroring the extraction layer's idiom. Non-target
//!    `Set-Cookie` values never classify.
//! 3. **Cookie-presented application error.** The status is an application
//!    4xx/5xx (no 3xx — redirects never reach an error classification here)
//!    and the request's `Cookie` fields present the exact session cookie name
//!    — including empty, duplicate or malformed values, because the match is
//!    on the cookie segment's name, never on its value or on any
//!    authentication outcome. The scan is byte-exact segment matching, never
//!    substring: a different cookie whose value merely contains the name does
//!    not classify.
//! 4. **Authenticated cookie read success.** The protected read dispatch
//!    completed browser-session authentication and the final status is 2xx.
//!    Cookie presentation alone is not sufficient for this branch.
//!
//! ## Presentation, not acceptance
//!
//! The comparison in branch 3 mirrors the credential-carrier selector's
//! reading of one cookie-pair exactly (`request_credentials.rs:84-88`): after
//! the segment's own leading/trailing optional whitespace is removed, the
//! name is the bytes before the first `=` trimmed of its own trailing
//! optional whitespace, compared byte-exactly and case-sensitively. That
//! mirrors what the selector treats as the malformed SESSION presentation —
//! `Cookie: __Host-of_session =x` presents the exact named session cookie
//! with trailing OWS before the `=`, which authentication rejects as
//! malformed at the extraction layer. Malformed is still presented: the
//! protection invariant cannot depend on whether authentication would have
//! accepted the bytes, only on whether the exact named cookie was presented
//! at all.
//!
//! ## Scan budget
//!
//! The scan examines at most 32 `Cookie` field values and at most 16384
//! aggregate bytes across those fields — the same two numbers the
//! credential-carrier selector enforces before syntax, scoped to the one
//! carrier this scan ever opens. `Authorization` fields never enter the
//! accounting at all: their content is never scanned, so neither their count
//! nor their bytes can consume the budget, and a request carrying nothing
//! but a flood of `Authorization` fields is a definitive absence when no
//! `Cookie` field is present — never an uncertainty. Fields are iterated in
//! wire order directly out of the header map — nothing is collected, copied
//! or allocated — and the caps are enforced DURING that iteration, so the
//! scan's own memory use is a constant number of integer counters regardless
//! of input size. (Walking the map itself is bounded externally: the HTTP
//! parser has already materialized every field the map holds before the
//! application runs, and iterating that finite map opens no content.)
//!
//! Uncertainty exists exactly when `Cookie` field content remains
//! uninspected:
//!
//! - If more than 32 `Cookie` fields are present, every field beyond the cap
//!   is uninspected, so absence of the name cannot be ruled out.
//! - If `Cookie` bytes within the inspected prefix exceed 16384, or counting
//!   itself overflows, the remainder is uninspected and absence cannot be
//!   ruled out.
//! - Only when every `Cookie` field within budget was examined byte-by-byte
//!   and the name was nowhere is absence established. A request whose only
//!   overflow is non-`Cookie` fields does not reach this rule at all — those
//!   fields are skipped by name without budget, so the scan always reaches
//!   every `Cookie` field the budget admits.
//!
//! When absence cannot be ruled out the error response is marked sensitive.
//! The cost is a `no-store` on a response that strictly speaking may not have
//! needed it; the alternative — scanning unbounded input or guessing absence —
//! is either a resource hole or a silent gap in the invariant. Unlike the
//! selector, this scan never rejects a request — it only decides whether one
//! response is sensitive — so the budget cannot fail closed onto the wire.
//!
//! Deliberately out of scope: infrastructure/pre-parser coverage (a response
//! axum itself produces before routing never passes through this middleware),
//! normalization of any kind, and the proof-only delivery/session and logout
//! routes, which are mounted since P-09 and P-10 and carry the same invariant
//! through the auth-namespace branch that covers their path space.

use std::cell::Cell;

use axum::extract::Request;
use axum::http::header;
use axum::middleware::Next;
use axum::response::Response;

use crate::console_login_response::{BINDING_COOKIE_NAME, SESSION_COOKIE_NAME};

/// `Cookie` field count cap — the same 32 the credential-carrier selector
/// examines across both carriers before syntax, scoped here to the one
/// carrier this scan opens. `Authorization` fields never count toward it
/// (see module docs).
const MAX_SCANNED_FIELDS: usize = 32;

/// Aggregate byte cap across the scanned `Cookie` field bytes — the same
/// 16384 the credential-carrier selector uses across both carrier kinds.
/// `Authorization` field bytes never enter this scan's accounting.
const MAX_SCANNED_BYTES: usize = 16384;

/// The request path is exactly `/api/auth` or a `/api/auth/` segment
/// descendant, in the router's own byte terms.
fn auth_namespace(path: &str) -> bool {
    path == "/api/auth" || path.starts_with("/api/auth/")
}

/// The exact cookie name segment of one `Set-Cookie` value: the bytes before
/// the first `=` of the first `;`-separated segment. Attributes never enter
/// the comparison.
fn set_cookie_name(value: &[u8]) -> &[u8] {
    let first = value.split(|byte| *byte == b';').next().unwrap_or(value);
    match first.iter().position(|byte| *byte == b'=') {
        Some(index) => &first[..index],
        None => first,
    }
}

/// One `Set-Cookie` value targets the browser binding or the session cookie
/// by exact case-sensitive byte name.
fn targets_fixed_cookie(value: &[u8]) -> bool {
    let name = set_cookie_name(value);
    name == BINDING_COOKIE_NAME.as_bytes() || name == SESSION_COOKIE_NAME.as_bytes()
}

/// Trims optional leading/trailing whitespace (space and tab only), the same
/// segment treatment the extraction layer applies before comparing.
fn trim_ows(mut value: &[u8]) -> &[u8] {
    while value.first().is_some_and(|b| matches!(b, b' ' | b'\t')) {
        value = &value[1..];
    }
    while value.last().is_some_and(|b| matches!(b, b' ' | b'\t')) {
        value = &value[..value.len() - 1];
    }
    value
}

/// Whether one `Cookie` field value presents the exact session cookie name as
/// a `;`-separated segment. Empty values, duplicates and malformed segments
/// all count: presence is a property of the name bytes alone. A bare segment
/// consisting of exactly the name (no `=`) counts as well — the extraction
/// layer calls it malformed, but malformed is still presented. The name
/// comparison trims trailing OWS of the name bytes before `=` exactly as the
/// credential-carrier selector does (`request_credentials.rs:84-88`), so the
/// selector's malformed SESSION presentation is still a presentation here —
/// matching is `trim_ows(name)` byte-exact, case-sensitive, never substring.
fn field_presents_session_cookie(field: &[u8]) -> bool {
    let name = SESSION_COOKIE_NAME.as_bytes();
    for segment in field.split(|byte| *byte == b';') {
        let segment = trim_ows(segment);
        match segment.iter().position(|byte| *byte == b'=') {
            Some(index) if trim_ows(&segment[..index]) == name => return true,
            None if segment == name => return true,
            _ => {}
        }
    }
    false
}

/// Bounded conservative scan of the request's `Cookie` fields. Iterates the
/// header map in wire order — no collection, no allocation — skipping every
/// non-`Cookie` field by name without budget, and enforcing the field-count
/// and byte caps during the iteration itself. Returns `true` when the exact
/// session cookie name is observed within budget, or when the budget is
/// exhausted before every `Cookie` field could be examined — in that case
/// absence cannot be ruled out and the conservative answer is presence.
/// Returns `false` only when every `Cookie` field within budget was scanned
/// and the name was nowhere. `Authorization` fields — however many — neither
/// consume budget nor cause uncertainty: they are never scanned, so they can
/// never hide a `Cookie` field from this scan.
fn session_cookie_present_or_uncertain(headers: &axum::http::HeaderMap) -> bool {
    let mut fields = 0usize;
    let mut bytes = 0usize;
    // Iterating a `HeaderMap` reference yields every `(name, value)` pair in
    // wire order — duplicate names yield one step per field value — so a
    // request carrying several `Cookie` fields is iterated exactly as
    // transmitted. This is the allocation-free equivalent of flattening
    // `get_all` on the name: the scan never materializes the population into
    // any collection.
    for (key, value) in headers {
        if key != header::COOKIE {
            continue;
        }
        let Some(next_fields) = fields.checked_add(1) else {
            return true;
        };
        fields = next_fields;
        if fields > MAX_SCANNED_FIELDS {
            // The cap is exceeded before this field could be examined: this
            // `Cookie` field and every later one is uninspected, so the
            // name's absence cannot be ruled out.
            return true;
        }
        let field = value.as_bytes();
        let Some(next_bytes) = bytes.checked_add(field.len()) else {
            return true;
        };
        if next_bytes > MAX_SCANNED_BYTES {
            // The byte budget is exhausted before this field's content is
            // examined — this field and everything after it is uninspected,
            // so absence cannot be ruled out.
            return true;
        }
        bytes = next_bytes;
        if field_presents_session_cookie(field) {
            return true;
        }
    }
    false
}

tokio::task_local! {
    static AUTHENTICATED_COOKIE_READ: Cell<bool>;
}

/// Records authentication success for the current protected read without
/// retaining any credential or making direct context callers require middleware.
pub(crate) fn mark_authenticated_cookie_read() {
    let _ = AUTHENTICATED_COOKIE_READ.try_with(|mark| mark.set(true));
}

/// The outer response finalizer. Runs outside admission and the application
/// fallback: it observes the request's routed path and carrier fields before
/// the inner stack runs, then decides the completed response's cache shape by
/// the classification documented at module level. Nothing else about the
/// response is touched — status, body and every other header pass through
/// unexamined and unmodified.
pub async fn finalize_sensitive_response(request: Request, next: Next) -> Response {
    let namespace = auth_namespace(request.uri().path());
    let cookie_error = session_cookie_present_or_uncertain(request.headers());
    let (mut response, authenticated_cookie_read) = AUTHENTICATED_COOKIE_READ
        .scope(Cell::new(false), async {
            let response = next.run(request).await;
            (response, AUTHENTICATED_COOKIE_READ.with(Cell::get))
        })
        .await;
    let emits_fixed_cookie = response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .any(|value| targets_fixed_cookie(value.as_bytes()));
    let error_status = response.status().is_client_error() || response.status().is_server_error();
    let sensitive = namespace
        || emits_fixed_cookie
        || (cookie_error && error_status)
        || (authenticated_cookie_read && response.status().is_success());
    if sensitive {
        // `insert` replaces every existing value of the header in one write,
        // which is exactly the singleton invariant: composer-set `no-store`
        // collapses onto itself, and any stray directive is overwritten rather
        // than duplicated.
        response.headers_mut().insert(
            header::CACHE_CONTROL,
            "no-store".parse().expect("static header value"),
        );
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{HeaderMap, HeaderValue, StatusCode};

    fn cookie_header(values: &[&[u8]]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        for value in values {
            headers.append(
                header::COOKIE,
                HeaderValue::from_bytes(value).expect("fixture header bytes"),
            );
        }
        headers
    }

    // -----------------------------------------------------------------------
    // Name-matching rules (trim_ows / exact / case-sensitive / never substring)
    // -----------------------------------------------------------------------

    #[test]
    fn exact_session_name_present_matches() {
        assert!(field_presents_session_cookie(b"__Host-of_session=abc"));
    }

    #[test]
    fn empty_value_still_presents_the_name() {
        assert!(field_presents_session_cookie(b"__Host-of_session="));
    }

    #[test]
    fn bare_name_without_equals_still_presents() {
        assert!(field_presents_session_cookie(b"__Host-of_session"));
    }

    #[test]
    fn trailing_ows_before_equals_is_a_malformed_presentation_and_counts() {
        // The credential selector treats `Cookie: __Host-of_session =x` as the
        // malformed SESSION presentation (request_credentials.rs:84-88): the
        // name bytes before `=` carry trailing OWS, so `name != trim_ows(name)`
        // and the selector rejects. Authentication calling this malformed does
        // not make it unpresented — the protection invariant must not read the
        // presentation away. This is the forward-review correction case.
        assert!(field_presents_session_cookie(b"__Host-of_session =x"));
        assert!(field_presents_session_cookie(b"__Host-of_session\t=x"));
        assert!(field_presents_session_cookie(b"__Host-of_session  \t =x"));
    }

    #[test]
    fn segment_ows_is_trimmed_before_comparison() {
        assert!(field_presents_session_cookie(
            b"other=1;  __Host-of_session=abc"
        ));
        assert!(field_presents_session_cookie(
            b"\t__Host-of_session=abc; z=2"
        ));
    }

    #[test]
    fn case_mismatch_never_matches() {
        assert!(!field_presents_session_cookie(b"__host-of_session=abc"));
        assert!(!field_presents_session_cookie(b"__HOST-OF_SESSION=abc"));
    }

    #[test]
    fn substring_of_value_or_other_name_never_matches() {
        // The session name appearing inside ANOTHER cookie's value is not a
        // presentation of the session cookie.
        assert!(!field_presents_session_cookie(b"other=__Host-of_session"));
        assert!(!field_presents_session_cookie(
            b"other=prefix__Host-of_session=something"
        ));
        // A different cookie whose NAME contains the session name is not a
        // presentation either (prefix/lookalike control).
        assert!(!field_presents_session_cookie(b"__Host-of_sessionx=abc"));
        assert!(!field_presents_session_cookie(b"x__Host-of_session=abc"));
        assert!(!field_presents_session_cookie(
            b"__Host-of_session_backup=abc"
        ));
    }

    #[test]
    fn duplicate_presentation_still_counts() {
        assert!(field_presents_session_cookie(
            b"__Host-of_session=a; __Host-of_session=b"
        ));
    }

    #[test]
    fn unrelated_cookie_fields_do_not_match() {
        assert!(!field_presents_session_cookie(b"session=abc"));
        assert!(!field_presents_session_cookie(b""));
    }

    // -----------------------------------------------------------------------
    // Set-Cookie targeting (exact byte name, attributes excluded)
    // -----------------------------------------------------------------------

    #[test]
    fn set_cookie_targets_binding_and_session_by_exact_name() {
        assert!(targets_fixed_cookie(
            b"__Host-of_login=xyz; HttpOnly; Secure"
        ));
        assert!(targets_fixed_cookie(
            b"__Host-of_session=xyz; HttpOnly; Secure"
        ));
        assert!(targets_fixed_cookie(b"__Host-of_session=; HttpOnly"));
    }

    #[test]
    fn set_cookie_never_matches_lookalikes_or_attributes() {
        assert!(!targets_fixed_cookie(b"__Host-of_sessionx=1"));
        assert!(!targets_fixed_cookie(b"other=__Host-of_session"));
        // An attribute named like the cookie must not classify.
        assert!(!targets_fixed_cookie(b"other=1; __Host-of_session=x"));
    }

    // -----------------------------------------------------------------------
    // Scan budget: allocation-free bounded iteration, conservative uncertainty
    // -----------------------------------------------------------------------

    #[test]
    fn within_budget_absence_is_negative() {
        let headers = cookie_header(&[b"other=1", b"another=2"]);
        assert!(!session_cookie_present_or_uncertain(&headers));
    }

    #[test]
    fn within_budget_presence_is_positive() {
        let headers = cookie_header(&[b"other=1", b"__Host-of_session=x"]);
        assert!(session_cookie_present_or_uncertain(&headers));
    }

    #[test]
    fn bearer_only_overflow_never_causes_uncertainty() {
        // Bearer-only overflow: 33 Authorization fields, zero Cookie fields.
        // Authorization content is never scanned, so it can neither consume
        // the scan budget nor hide a Cookie field — with no Cookie field
        // present at all, absence is definitive, not uncertain.
        let mut headers = HeaderMap::new();
        for _ in 0..33 {
            headers.append(header::AUTHORIZATION, HeaderValue::from_static("Bearer x"));
        }
        assert!(!session_cookie_present_or_uncertain(&headers));
    }

    #[test]
    fn bearer_flood_does_not_hide_cookies_from_the_scan() {
        // The companion positive: even behind a bearer flood, every Cookie
        // field within the cookie budget is still found and scanned — a
        // bearer flood can never push a Cookie field out of scope.
        let mut headers = HeaderMap::new();
        for _ in 0..33 {
            headers.append(header::AUTHORIZATION, HeaderValue::from_static("Bearer x"));
        }
        headers.append(
            header::COOKIE,
            HeaderValue::from_static("__Host-of_session=x"),
        );
        assert!(session_cookie_present_or_uncertain(&headers));
    }

    #[test]
    fn cookie_field_count_over_cap_is_uncertain() {
        // 33 Cookie fields: field 33 is the first uninspected one, so absence
        // cannot be ruled out even though every earlier field was clean.
        let mut headers = HeaderMap::new();
        for _ in 0..33 {
            headers.append(header::COOKIE, HeaderValue::from_static("other=1"));
        }
        assert!(session_cookie_present_or_uncertain(&headers));
    }

    #[test]
    fn cookie_field_count_at_exact_cap_still_scans() {
        // Exactly 32 Cookie fields is within budget — every field is examined,
        // so an absent name is a firm negative, not uncertainty.
        let mut headers = HeaderMap::new();
        for _ in 0..32 {
            headers.append(header::COOKIE, HeaderValue::from_static("other=1"));
        }
        assert!(!session_cookie_present_or_uncertain(&headers));
    }

    #[test]
    fn byte_count_over_cap_is_uncertain() {
        let big = vec![b'a'; 16385];
        let headers = cookie_header(&[&big]);
        assert!(session_cookie_present_or_uncertain(&headers));
    }

    #[test]
    fn byte_count_at_exact_cap_still_scans() {
        // 16384 bytes exactly is within budget; content is examined, so an
        // absent name is a firm negative, not uncertainty.
        let mut field = b"other=".to_vec();
        field.extend(std::iter::repeat_n(b'a', 16384 - 6));
        let headers = cookie_header(&[&field]);
        assert!(!session_cookie_present_or_uncertain(&headers));
    }

    #[test]
    fn session_name_within_byte_budget_wins_before_exhaustion() {
        // The name appears in the first field; the scan finds it before the
        // budget question even matters.
        let mut field = b"__Host-of_session=x; pad=".to_vec();
        field.extend(std::iter::repeat_n(b'a', 16384));
        let headers = cookie_header(&[&field]);
        assert!(session_cookie_present_or_uncertain(&headers));
    }

    // -----------------------------------------------------------------------
    // Classification branches through the finalizer (5xx, singleton, preserve)
    //
    // `Next`'s constructor is crate-private inside axum, and the workspace
    // deliberately keeps `tower-service` out of every manifest as a direct
    // dependency, so the composed service cannot be invoked in-process. The
    // finalizer is therefore driven exactly the way production drives it — a
    // Router layered with `axum::middleware::from_fn(finalize_sensitive_response)`
    // (the same composition `lib.rs` registers) — served by `axum::serve` on a
    // loopback-only TCP listener inside the test, with raw HTTP/1.1 written by
    // hand. The Router is a test-local composition mirror, not a production
    // route table: the only handler is a canned-response constructor
    // parameterized per test. Nothing here touches a listener beyond
    // loopback, no externally directed request occurs, and no production
    // wiring (store, engine, auth) exists in this harness.
    // -----------------------------------------------------------------------

    use std::io::{Read as _, Write as _};
    use std::net::SocketAddr;
    use std::time::Duration;

    use axum::Router;
    use axum::routing::get;

    /// One shot of the finalizer over loopback: boots a Router whose single
    /// route composes the canned response described by the arguments, layers
    /// the finalizer outside it exactly as production does, sends one raw
    /// GET carrying `request_head_extras` verbatim, and returns the raw
    /// response text. The exchange is bounded by connect/read timeouts and
    /// `Connection: close`.
    async fn finalizer_probe(
        path: &str,
        request_head_extras: &str,
        status: StatusCode,
        response_headers: &'static [(&'static str, &'static str)],
    ) -> String {
        let canned = move || async move {
            let mut response = Response::new(Body::empty());
            *response.status_mut() = status;
            for (name, value) in response_headers {
                response
                    .headers_mut()
                    .append(*name, HeaderValue::from_static(value));
            }
            response
        };
        let app = Router::new()
            .route("/{*path}", get(canned))
            .layer(axum::middleware::from_fn(finalize_sensitive_response));
        let listener = tokio::net::TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0)))
            .await
            .expect("bind loopback test listener");
        let addr = listener.local_addr().expect("test listener addr");
        let server = tokio::spawn(async move {
            axum::serve(listener, app)
                .await
                .expect("test server serves");
        });

        let path = path.to_owned();
        let extras = request_head_extras.to_owned();
        let response = tokio::task::spawn_blocking(move || {
            let mut stream = std::net::TcpStream::connect_timeout(&addr, Duration::from_secs(2))
                .expect("connect to test host");
            stream
                .set_read_timeout(Some(Duration::from_secs(3)))
                .expect("read timeout");
            write!(
                stream,
                "GET {path} HTTP/1.1\r\nHost: localhost\r\n{extras}Connection: close\r\n\r\n"
            )
            .expect("write request");
            let mut response = String::new();
            stream.read_to_string(&mut response).expect("read response");
            response
        })
        .await
        .expect("join raw exchange");

        server.abort();
        response
    }

    /// Collects the wire-order values of one header name out of the raw
    /// response head, comparing names case-insensitively per RFC 9110 §5.1.
    fn response_header_values(response: &str, header_name: &str) -> Vec<String> {
        let head = response.split("\r\n\r\n").next().unwrap_or("");
        let mut values = Vec::new();
        for line in head.lines().skip(1) {
            if line.is_empty() {
                continue;
            }
            if let Some((name, value)) = line.split_once(':')
                && name.eq_ignore_ascii_case(header_name)
            {
                values.push(value.strip_prefix(' ').unwrap_or(value).to_owned());
            }
        }
        values
    }

    fn cache_control_of(response: &str) -> Vec<String> {
        response_header_values(response, "cache-control")
    }

    fn response_status(response: &str) -> u16 {
        response
            .split("\r\n\r\n")
            .next()
            .unwrap_or("")
            .split_whitespace()
            .nth(1)
            .and_then(|code| code.parse::<u16>().ok())
            .expect("numeric status in raw response")
    }

    const SESSION_PRESENTATION: &str = "Cookie: __Host-of_session=abc123\r\n";

    #[tokio::test]
    async fn server_error_5xx_with_session_cookie_classifies_sensitive() {
        // The 5xx half of the error classification: an application 5xx for a
        // request presenting the exact session cookie name is inside the
        // sensitive classification exactly as a 4xx is. No 5xx is producible
        // on demand through the existing production surface without fault
        // injection into a live store or scope compilation, so the
        // classification is pinned at the composition boundary here.
        for status in [
            StatusCode::INTERNAL_SERVER_ERROR,
            StatusCode::SERVICE_UNAVAILABLE,
            StatusCode::BAD_GATEWAY,
        ] {
            let response = finalizer_probe("/x", SESSION_PRESENTATION, status, &[]).await;
            assert_eq!(
                response_status(&response),
                status.as_u16(),
                "the canned status passes through"
            );
            assert_eq!(
                cache_control_of(&response),
                ["no-store"],
                "5xx {status} presenting the session cookie must carry exactly one no-store"
            );
        }
    }

    #[tokio::test]
    async fn server_error_5xx_without_session_cookie_does_not_classify() {
        for status in [
            StatusCode::INTERNAL_SERVER_ERROR,
            StatusCode::SERVICE_UNAVAILABLE,
        ] {
            let response = finalizer_probe("/x", "", status, &[]).await;
            assert!(
                cache_control_of(&response).is_empty(),
                "5xx {status} without the session cookie must stay untouched"
            );
        }
    }

    #[tokio::test]
    async fn success_status_with_session_cookie_does_not_classify() {
        // The error half of branch 3 is keyed on status: a 2xx response to a
        // cookie-carrying request is outside the classification pinned for
        // this stage (cookie-emission and auth-namespace branches aside).
        for status in [StatusCode::OK, StatusCode::CREATED, StatusCode::NO_CONTENT] {
            let response = finalizer_probe("/x", SESSION_PRESENTATION, status, &[]).await;
            assert!(
                cache_control_of(&response).is_empty(),
                "success {status} must not gain no-store from the error branch"
            );
        }
    }

    #[tokio::test]
    async fn redirect_status_with_session_cookie_does_not_classify() {
        // 3xx never reaches the error classification — redirects are excluded
        // explicitly in the contract.
        let response = finalizer_probe("/x", SESSION_PRESENTATION, StatusCode::FOUND, &[]).await;
        assert!(
            cache_control_of(&response).is_empty(),
            "redirect must not classify through the error branch"
        );
    }

    #[tokio::test]
    async fn singleton_replaces_conflicting_existing_cache_values() {
        // A sensitive response whose inner handler wrote a conflicting
        // directive — even several values of the header — exits with exactly
        // one `no-store`. `insert` replaces; it never duplicates. No existing
        // production handler writes conflicting directives on the sensitive
        // surface, so this invariant is reachable only at the composition
        // boundary; pinning it here is what keeps the singleton a property of
        // the finalizer rather than of the current composer population.
        let response = finalizer_probe(
            "/x",
            SESSION_PRESENTATION,
            StatusCode::UNAUTHORIZED,
            &[
                ("cache-control", "public, max-age=3600"),
                ("cache-control", "immutable"),
            ],
        )
        .await;
        assert_eq!(
            cache_control_of(&response),
            ["no-store"],
            "conflicting directives must collapse to exactly one no-store"
        );
    }

    #[tokio::test]
    async fn singleton_collapses_composer_no_store_onto_itself() {
        // The login composer already writes `no-store`; the finalizer must not
        // produce a duplicate second value on auth-namespace responses.
        let response = finalizer_probe(
            "/api/auth/login",
            "",
            StatusCode::FOUND,
            &[("cache-control", "no-store")],
        )
        .await;
        assert_eq!(
            cache_control_of(&response),
            ["no-store"],
            "composer no-store must collapse onto itself, never duplicate"
        );
    }

    #[tokio::test]
    async fn auth_namespace_classifies_regardless_of_status() {
        for status in [
            StatusCode::OK,
            StatusCode::FOUND,
            StatusCode::NOT_FOUND,
            StatusCode::METHOD_NOT_ALLOWED,
        ] {
            let response = finalizer_probe("/api/auth/login", "", status, &[]).await;
            assert_eq!(
                cache_control_of(&response),
                ["no-store"],
                "auth namespace status {status} must carry no-store"
            );
        }
    }

    #[tokio::test]
    async fn non_auth_paths_do_not_classify_via_namespace() {
        // Lookalike/prefix control: `/api/auth` exact or `/api/auth/` segment
        // descendants only. Sibling prefixes and parent paths are outside.
        for path in [
            "/api/authentication",
            "/api/authx",
            "/api/author",
            "/api",
            "/api/objects/Airport/BER",
        ] {
            let response = finalizer_probe(path, "", StatusCode::NOT_FOUND, &[]).await;
            assert!(
                cache_control_of(&response).is_empty(),
                "path {path} must not classify through the auth namespace branch"
            );
        }
    }

    #[tokio::test]
    async fn target_set_cookie_classifies_by_exact_name() {
        // Branch 2: any response emitting the session or binding cookie by
        // exact name is sensitive regardless of path or status. The session
        // cookie value is static test text, not a credential.
        const SESSION_EMISSION: &[(&str, &str)] =
            &[("set-cookie", "__Host-of_session=abc; HttpOnly; Secure")];
        const BINDING_EMISSION: &[(&str, &str)] = &[(
            "set-cookie",
            "__Host-of_login=abc; HttpOnly; Secure; Max-Age=300",
        )];
        for (status, headers) in [
            (StatusCode::OK, SESSION_EMISSION),
            (StatusCode::FOUND, BINDING_EMISSION),
        ] {
            let response = finalizer_probe("/x", "", status, headers).await;
            assert_eq!(
                cache_control_of(&response),
                ["no-store"],
                "response emitting {headers:?} must carry exactly one no-store"
            );
        }
    }

    #[tokio::test]
    async fn non_sensitive_set_cookie_is_preserved_byte_exactly() {
        // The negative control of branch 2: a response emitting a cookie whose
        // name is neither fixed name passes through untouched — the finalizer
        // does not reclassify it, does not drop it and does not add anything.
        let response = finalizer_probe(
            "/x",
            "",
            StatusCode::OK,
            &[("set-cookie", "other=abc; HttpOnly")],
        )
        .await;
        assert!(
            cache_control_of(&response).is_empty(),
            "non-target Set-Cookie must not classify"
        );
        assert_eq!(
            response_header_values(&response, "set-cookie"),
            ["other=abc; HttpOnly"],
            "the non-target cookie passes through byte-exactly"
        );
    }
}
