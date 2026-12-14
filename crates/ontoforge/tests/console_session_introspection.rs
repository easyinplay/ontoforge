//! P-09 session introspection evidence for `GET /api/auth/session` on the
//! real `serve`/`ServerHost` listener over loopback TCP.
//!
//! Provenance: this file was authored RED-first — the positive slice below
//! (the first two tests) was written before ANY production mounting existed,
//! and the stage-1 observation recorded the expected runtime failures (valid
//! Cookie 404 vs 200, anonymous 404 vs 401). The production mounting has
//! since landed, so those rows now pin the GREEN contract permanently; the
//! RED comments that document the original observations are kept as
//! historical provenance, marked "(historical RED)".
//!
//! The remainder is the narrowed test-only negative matrix, written after the
//! corrected production composition landed:
//!
//! - Unmounted hosts (matrix M-04/M-09, contract §6.4 mounting rule): the
//!   no-console host (C1), the incomplete-login discovery-only host (C2) and
//!   the proof-policy-absent host all answer the introspection path with the
//!   auth-namespace fallback 404.
//! - Live-route cookie negatives (matrix M-15): absent, garbage and revoked
//!   cookies are exactly 401 `UNAUTHENTICATED`; bearer-only stays the
//!   existing 401; a mixed bearer+cookie request is exactly 403
//!   `AUTH_AMBIGUOUS`; malformed and forged-context presentations are exactly
//!   400 `INVALID_REQUEST` with the documented precedence (forged-context
//!   before carrier selection; extraction rejection before any carrier leg,
//!   never falling back to another credential).
//! - Every error row pins the exact static code, exactly one
//!   `Cache-Control: no-store` (the auth-namespace finalizer singleton) and
//!   zero `Set-Cookie` headers (matrix X-03).
//! - The repeat-delivery control pins the durable absolute deadline and the
//!   deterministic proof: two consecutive successful probes carry the same
//!   `csrfToken` (a pure derivation over the unchanged digest) and the same
//!   `expiresAt` (the stored absolute deadline is never renewed by touches),
//!   with `idleExpiresAt` monotone non-decreasing across the touches.
//!
//! Defensive posture and limitations, honestly scoped:
//! - Composition mirrors `console_cache_control.rs` exactly: synthetic
//!   `.invalid` fixtures, one loopback host per test, real route
//!   registration, raw HTTP/1.1 probes. No production file, dependency,
//!   provisioner or real service is touched; no externally directed request,
//!   no business write, no sensitive input. Session issuance/revocation writes
//!   rows into the fixture's own SQLite through the public storage API —
//!   fixture seeding, not a business write; every wire probe is a read-only
//!   GET.
//! - No raw credential or proof material ever appears in diagnostics: cookie
//!   values and the proof token are compared by equality inside `assert!` on
//!   booleans or consumed without interpolation, so neither expected nor
//!   actual secret-shaped values can leak through test output. The syntactic
//!   bearer is a non-authoritative static string documented at its use site —
//!   it is not a credential and can never validate on this host.
//! - The proof-absent row cannot attribute its 404 to the proof clause of
//!   the mount conjunction alone: the proof configuration is a structural
//!   prerequisite of the complete login assembly itself (the callback derives
//!   from the proof origin), so a production-shaped host without the proof
//!   section is necessarily discovery-only. The row honestly evidences the
//!   end-to-end absence outcome the matrix fixes, not clause isolation.
//! - Timing-dependent tiny expiration is deliberately absent here: terminal
//!   expiry is already evidenced in `console_session_evidence.rs` (S-22), and
//!   the introspection route adds no time behavior of its own beyond exposing
//!   the decision's committed deadlines.

mod console_host_support;

use console_host_support::{
    CONSOLE_BASE, COOKIE_NAME, FIXED_POLICY_FINGERPRINT, ISSUER, JWKS_TRANSPORT, OIDC,
    PENDING_LOGIN, REQUEST_PROOF, SESSION_KEYS, SESSION_POLICY, TOKEN_TRANSPORT,
    assert_complete_login_runtime, assert_host_ready, body_text, expected_proof,
    full_console_config, host_args, issue_restored_session, parse_fixture_config, raw_get,
    reserve_loopback_addr, start_host, stop_host, write_prerequisites,
};
use ontoforge_auth::session_keyring_file::load_snapshot_keyring;
use ontoforge_storage::browser_sessions::{
    BrowserSessionEvidenceStore, BrowserSessionPolicy, SessionClock as _, SystemSessionClock,
};

/// The introspection route under test. Chained onto `/api/auth` so the path
/// is inside the auth namespace by construction — the auth-namespace branch
/// of the existing sensitive-response finalizer therefore applies to the
/// fallback 404, the success 200 and every rejection alike.
const SESSION_PATH: &str = concat!("/api/auth", "/session");

/// The unvalidated syntactic bearer carrier shared by the bearer-only and
/// mixed-carrier rows. Byte-identical to the one `console_session_evidence`
/// documents for S-15: a base64url-shaped `Bearer <token>` field whose
/// signature never validates on this host — dev tokens require `--dev`
/// (mutually exclusive with console login), and the OIDC issuer is an unused
/// `.invalid` authority with no reachable JWKS, so no genuinely validating
/// bearer exists here. It is static test text, not a credential. The
/// ambiguity/leg ordering properties under test fire before signature
/// verification, which is exactly what makes the rows meaningful.
const SYNTACTIC_BEARER: &str = "Bearer eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJpc3MiOiJodHRwczovL3VudXNlZC1pZHAuaW52YWxpZC90ZW5hbnQiLCJzdWIiOiJzeW50aGV0aWMtdXNlciIsImF1ZCI6InN5bnRoZXRpYy1hcGkifQ.c2lnbmF0dXJl";

/// Parses the response head into `(name, value)` pairs in wire order, the
/// same strict shape `console_cache_control` pins: no folded lines tolerated,
/// single optional whitespace after the colon stripped, values otherwise
/// byte-exact.
fn parse_head(response: &str) -> Vec<(String, String)> {
    let head = response.split("\r\n\r\n").next().unwrap_or("");
    let mut headers = Vec::new();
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

fn header_values(response: &str, wanted: &str) -> Vec<String> {
    parse_head(response)
        .into_iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case(wanted))
        .map(|(_, value)| value)
        .collect()
}

/// Parses the response body as one JSON object and returns the exact static
/// `code` field, or `None` when the body is not a JSON object carrying a
/// string code. Never interpolates the body into diagnostics.
fn exact_error_code(response: &str) -> Option<String> {
    let json: serde_json::Value = serde_json::from_str(body_text(response)).ok()?;
    json.as_object()?.get("code")?.as_str().map(str::to_owned)
}

/// The exact negative-shape assertion every error row in this file shares:
/// the exact static error `code` in the envelope, exactly one
/// `Cache-Control: no-store` (the singleton invariant — the path is inside
/// the auth namespace, so the finalizer pins it on success and errors
/// alike), and zero `Set-Cookie` headers of any name (matrix X-03: no error
/// path mutates browser cookies, ever). The exact status itself is asserted
/// per-row at the probe site with row-specific context. Header values are
/// the only data in these messages; no credential material can appear here
/// because the probe inputs are never echoed into the response under test.
fn assert_error_shape(response: &str, code: &str, context: &str) {
    let cache_values = header_values(response, "cache-control");
    assert_eq!(
        cache_values.as_slice(),
        ["no-store"],
        "{context}: exactly one Cache-Control: no-store; got {cache_values:?}"
    );
    let set_cookie = header_values(response, "set-cookie");
    assert!(
        set_cookie.is_empty(),
        "{context}: never any Set-Cookie on this surface; got {set_cookie:?}"
    );
    assert_eq!(
        exact_error_code(response).as_deref(),
        Some(code),
        "{context}: exact static error code {code}"
    );
}

/// Boots the standard complete console opt-in fixture this suite shares and
/// issues one synthetic session for `subject` through the public
/// evidence-store seam. Mirrors the fixture composition of the positive test
/// exactly so the negative rows run against the genuine complete-login
/// runtime class, never a discovery-only or absent host.
async fn complete_host_with_session(
    subject: &str,
) -> (
    console_host_support::Fixture,
    ontoforge_engine::config::ServerConfig,
    ontoforge_storage::browser_sessions::IssuedBrowserSession,
    std::net::SocketAddr,
    console_host_support::HostHandle,
) {
    let config = format!("{}{SESSION_KEYS}", full_console_config(PENDING_LOGIN));
    let f = console_host_support::Fixture::new(&config);
    write_prerequisites(&f);
    f.seed().await;
    let parsed = parse_fixture_config(&f);
    assert_complete_login_runtime(&f, &parsed);
    let session =
        issue_restored_session(&f, &parsed, ISSUER, subject, FIXED_POLICY_FINGERPRINT).await;
    let bind = reserve_loopback_addr();
    let host = start_host(host_args(&f, bind)).await;
    assert_host_ready(bind).await;
    (f, parsed, session, bind, host)
}

/// Clock-second brackets sampled around the positive test's fixture timeline:
/// session issuance, the object-route positive control and the introspection
/// probe itself. Bundled into one value so the deadline arithmetic below is
/// provable exact bracket arithmetic rather than assumed ordering.
struct IntrospectionClockBrackets {
    pre_issue: i64,
    post_issue: i64,
    pre_control: i64,
    post_control: i64,
    pre_probe: i64,
    post_probe: i64,
}

/// The proof/deadline half of the introspection success contract, factored
/// out of the positive test so its body stays a readable arrange/act
/// narrative. Every assertion is identical in strength to the inline form it
/// replaces; nothing about the contract is relaxed by the extraction.
///
/// - `csrfToken` equals the independently re-derived proof. The comparison is
///   by value equality inside assert on a boolean — the token text itself is
///   NEVER interpolated into any message, so neither the expected nor the
///   actual proof can leak through test output.
/// - `expiresAt` is the canonical decimal Unix-second string of the stored
///   absolute deadline (creation + 300), exact inside the issuance bracket.
/// - `idleExpiresAt` is the canonical decimal Unix-second string of the
///   committed post-touch idle deadline, exact inside the probe bracket and
///   never regressing below the positive control's committed floor.
fn assert_proof_and_deadline_arithmetic(
    object: &serde_json::Map<String, serde_json::Value>,
    expected_proof: &str,
    clock: &IntrospectionClockBrackets,
) {
    // csrfToken: exact equality with the independently re-derived proof.
    let csrf = object["csrfToken"].as_str().unwrap_or_default();
    assert!(
        csrf == expected_proof,
        "csrfToken must equal the independently derived proof for the issued digest (values redacted)"
    );

    // expiresAt: canonical decimal Unix-second string of the stored absolute
    // deadline, created_at + 300. Issuance is bracketed: created_at ∈
    // [pre_issue, post_issue], so expiresAt ∈ [pre_issue + 300,
    // post_issue + 300] — exact by construction, never assumed. The string
    // must re-encode identically (canonical form: no leading zeros, plus
    // sign or whitespace).
    let expires_at = object["expiresAt"].as_str().unwrap_or_default();
    let expires_at_num: i64 = expires_at
        .parse()
        .expect("expiresAt must be a decimal Unix-second string");
    assert_eq!(
        expires_at,
        expires_at_num.to_string(),
        "expiresAt must be canonical decimal — no padding, sign or whitespace"
    );
    assert!(
        expires_at_num >= clock.pre_issue + 300 && expires_at_num <= clock.post_issue + 300,
        "expiresAt must be the stored absolute deadline (creation+300) inside the issuance bracket [{},{}], got {expires_at_num}",
        clock.pre_issue + 300,
        clock.post_issue + 300
    );

    // idleExpiresAt: canonical decimal Unix-second string of the committed
    // post-touch deadline. The fixture's own protocol makes the exact value
    // decidable: each touched request renews idle to min(now2 + 60, absolute,
    // identity) and identity/absolute never clamp inside these windows, so
    // the committed deadline after the introspection probe's own touch is the
    // probe-time now2 + 60, which must lie inside [pre_probe + 60,
    // post_probe + 60]. It must also never regress below the positive
    // control's committed deadline window lower bound.
    let idle_at = object["idleExpiresAt"].as_str().unwrap_or_default();
    let idle_at_num: i64 = idle_at
        .parse()
        .expect("idleExpiresAt must be a decimal Unix-second string");
    assert_eq!(
        idle_at,
        idle_at_num.to_string(),
        "idleExpiresAt must be canonical decimal — no padding, sign or whitespace"
    );
    assert!(
        idle_at_num >= clock.pre_probe + 60 && idle_at_num <= clock.post_probe + 60,
        "idleExpiresAt must be the committed post-touch deadline inside the probe's clock bracket [{},{}, got {idle_at_num}",
        clock.pre_probe + 60,
        clock.post_probe + 60
    );
    // Cross-check against the control bracket: deadlines are monotone, the
    // probe's committed idle can never precede the control's earliest
    // possible committed deadline.
    assert!(
        idle_at_num >= clock.pre_control + 60,
        "idle deadlines never regress across touches: probe deadline {idle_at_num} precedes control floor {}",
        clock.pre_control + 60
    );
    // Sanity on the fixture arithmetic itself: control precedes probe by
    // construction.
    assert!(
        clock.post_control <= clock.pre_probe,
        "positive control precedes the introspection probe — bracket ordering is consistent"
    );
}

/// Positive RED row (historical RED — see the file header): a valid synthetic
/// session cookie on `GET /api/auth/session`.
///
/// Ordering is deliberate: the object-route positive control runs FIRST and
/// must authenticate, proving the session alive on this host at that moment;
/// only then is the introspection probe meaningful. The control's own touch
/// is also what makes the introspection response's committed idle deadline
/// strictly advanced, so the exact deadline arithmetic below is decidable
/// rather than racy.
#[tokio::test]
async fn valid_session_introspection_exact_shape() {
    let config = format!("{}{SESSION_KEYS}", full_console_config(PENDING_LOGIN));
    let f = console_host_support::Fixture::new(&config);
    write_prerequisites(&f);
    f.seed().await;
    let parsed = parse_fixture_config(&f);
    assert_complete_login_runtime(&f, &parsed);

    // Issue one synthetic session through the public evidence-store seam,
    // exactly as console_session_evidence / console_cache_control do. The
    // issuance helper's internal restore_and_touch (its evidence-floor probe)
    // is part of the fixture timeline accounted below. Bracket the issuance
    // so the absolute-deadline arithmetic below is provable rather than
    // assumed: created_at is sampled inside issuance, so it lies inside
    // [pre_issue, post_issue].
    let clock = SystemSessionClock;
    let pre_issue = clock.unix_seconds().expect("clock before issue");
    let session = issue_restored_session(
        &f,
        &parsed,
        ISSUER,
        "introspection-positive-user",
        FIXED_POLICY_FINGERPRINT,
    )
    .await;
    let post_issue = clock.unix_seconds().expect("clock after issue");
    let expected = expected_proof(&f, &parsed, session.digest());
    let cookie = format!(
        "Cookie: {COOKIE_NAME}={}\r\n",
        session.expose_cookie_value()
    );

    let bind = reserve_loopback_addr();
    let host = start_host(host_args(&f, bind)).await;
    assert_host_ready(bind).await;

    // Positive control FIRST, bracketed: the valid session cookie must
    // authenticate on the object route on this host right now, so the
    // introspection probe's outcome is attributable to the route alone.
    // (No Airport grant is seeded: on this host the ungranted-but-authenticated
    // read yields 404 per-type visibility, NOT 200 — so the control uses the
    // weaker exact shape console_cache_control pins: never 401, never the
    // unauthenticated envelope. Strictness of the session proof comes from
    // that, and the introspection row carries its own exact-status assertion.)
    let pre_control = clock.unix_seconds().expect("clock before positive control");
    let (control_status, control_response) =
        raw_get(bind, "/api/objects/Airport/BER", &cookie).await;
    let post_control = clock.unix_seconds().expect("clock after positive control");
    assert_ne!(
        control_status,
        401,
        "positive control: the valid session cookie must authenticate — never the unauthenticated rejection, got {control_status}: {}",
        body_text(&control_response)
    );
    assert!(
        !body_text(&control_response).contains("UNAUTHENTICATED"),
        "positive control: no unauthenticated envelope for a live session"
    );

    // The introspection probe. (Historical RED: before the production
    // mounting existed this answered the fallback 404 and every assertion
    // below failed — that observation was the stage-1 RED. The assertions
    // now pin the landed GREEN contract unchanged.)
    let pre_probe = clock
        .unix_seconds()
        .expect("clock before introspection probe");
    let (status, response) = raw_get(bind, SESSION_PATH, &cookie).await;
    let post_probe = clock
        .unix_seconds()
        .expect("clock after introspection probe");
    let body = body_text(&response);

    // Exact status: 200.
    assert_eq!(
        status, 200,
        "GET /api/auth/session with a valid session must be exactly 200, got {status}"
    );

    // Exactly one Cache-Control with exact value `no-store` — the singleton
    // invariant of the existing auth-namespace finalizer, pinned with strict
    // equality, never substring matching.
    let cache_values = header_values(&response, "cache-control");
    assert_eq!(
        cache_values.as_slice(),
        ["no-store"],
        "introspection 200 must carry exactly one Cache-Control: no-store; got {cache_values:?}"
    );

    // No Set-Cookie at all: the introspection route never emits cookies.
    let set_cookie = header_values(&response, "set-cookie");
    assert!(
        set_cookie.is_empty(),
        "introspection must never emit Set-Cookie; got {set_cookie:?}"
    );

    // Exact key set — order-independent: exactly the three contracted keys,
    // no more, no less. Parsed structurally as a JSON object; duplicate keys
    // are impossible in a single parse, so exactness of the key SET also pins
    // key cardinality.
    let json: serde_json::Value =
        serde_json::from_str(body).expect("introspection body must parse as one JSON value");
    let object = json
        .as_object()
        .expect("introspection body must be a JSON object");
    let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        ["csrfToken", "expiresAt", "idleExpiresAt"],
        "introspection body keys must be exactly the contracted three"
    );

    // Proof and deadline arithmetic: exact proof equality, canonical decimal
    // deadlines inside their exact clock brackets, monotone idle across the
    // control. Same assertions as the original inline form, factored into the
    // shared helper above.
    assert_proof_and_deadline_arithmetic(
        object,
        &expected,
        &IntrospectionClockBrackets {
            pre_issue,
            post_issue,
            pre_control,
            post_control,
            pre_probe,
            post_probe,
        },
    );

    stop_host(host).await;
}

/// Companion negative-shape control (historical RED provenance as above):
/// the same probe WITHOUT any credential. The route authenticates through the
/// Cookie only, so an anonymous request is exactly 401 with the
/// unauthenticated envelope — and, being inside the auth namespace, carries
/// the same singleton no-store. This row is the minimal guard proving the
/// route does not leak the proof shape to anonymous callers.
#[tokio::test]
async fn anonymous_introspection_exact_unauthenticated() {
    let config = format!("{}{SESSION_KEYS}", full_console_config(PENDING_LOGIN));
    let f = console_host_support::Fixture::new(&config);
    write_prerequisites(&f);
    f.seed().await;
    let parsed = parse_fixture_config(&f);
    assert_complete_login_runtime(&f, &parsed);

    let bind = reserve_loopback_addr();
    let host = start_host(host_args(&f, bind)).await;
    assert_host_ready(bind).await;

    let (status, response) = raw_get(bind, SESSION_PATH, "").await;
    assert_eq!(
        status, 401,
        "anonymous GET /api/auth/session must be exactly 401, got {status}"
    );
    assert_error_shape(&response, "UNAUTHENTICATED", "anonymous introspection 401");

    stop_host(host).await;
}

// ---------------------------------------------------------------------------
// Unmounted-host matrix (M-04/M-09): the delivery capability is absent unless
// a complete login runtime AND the provisioned proof policy are both present.
// Each row pins the exact fallback shape: 404 + exact static NOT_FOUND code,
// singleton no-store, zero Set-Cookie. The no-store here is the finalizer's
// auth-namespace branch (status-independent), which is exactly why the
// fallback inside `/api/auth` carries the invariant even though nothing
// authenticated.
// ---------------------------------------------------------------------------

/// Matrix M-04 (C1 no `[console]`): no console registration at all — the
/// cheapest negative class. Nothing about the cookie surface exists on this
/// host, so the introspection path falls through to the pre-existing
/// auth-namespace fallback exactly as the login/callback pair does.
#[tokio::test]
async fn no_console_host_introspection_not_mounted() {
    let config = OIDC.to_owned();
    let f = console_host_support::Fixture::new(&config);
    write_prerequisites(&f);
    f.seed().await;

    let bind = reserve_loopback_addr();
    let host = start_host(host_args(&f, bind)).await;
    assert_host_ready(bind).await;

    let (status, response) = raw_get(bind, SESSION_PATH, "").await;
    assert_eq!(
        status, 404,
        "C1 no-console host: GET /api/auth/session must hit the fallback as 404, got {status}"
    );
    assert_error_shape(&response, "NOT_FOUND", "C1 introspection fallback 404");

    stop_host(host).await;
}

/// Matrix M-09 (C2 incomplete login): `[console]` present with the pending
/// policy, the proof policy and the session policy all provisioned, but the
/// token transport dropped — the paired assembly cannot produce a runtime,
/// so the outcome is `DiscoveryOnly` and the introspection route never mounts.
/// The inverted strictness guard proves the fixture is genuinely C2 (no
/// runtime, but the discovery provider exists), so the 404 cannot pass
/// vacuously as the no-console class.
#[tokio::test]
async fn incomplete_login_host_introspection_not_mounted() {
    let config = format!(
        "{OIDC}{CONSOLE_BASE}{JWKS_TRANSPORT}{REQUEST_PROOF}{SESSION_POLICY}{PENDING_LOGIN}{SESSION_KEYS}"
    );
    let f = console_host_support::Fixture::new(&config);
    write_prerequisites(&f);
    f.seed().await;

    // Inverted strictness guard: genuinely discovery-only — no runtime, but
    // the discovery provider assembled.
    let parsed = parse_fixture_config(&f);
    let assembly = ontoforge_server::console_login::ConsoleLoginRuntime::assemble_with_discovery(
        &parsed,
        f.root.as_std_path(),
        std::time::Duration::from_secs(300),
        16,
        &["/console"],
    )
    .expect("fixture config assembles without error");
    assert!(
        assembly.runtime().is_none(),
        "incomplete-login fixture must assemble no login runtime"
    );
    assert!(
        assembly.discovery().is_some(),
        "incomplete-login fixture must still produce the discovery provider — genuinely C2, not C1"
    );

    let bind = reserve_loopback_addr();
    let host = start_host(host_args(&f, bind)).await;
    assert_host_ready(bind).await;

    let (status, response) = raw_get(bind, SESSION_PATH, "").await;
    assert_eq!(
        status, 404,
        "C2 discovery-only host: GET /api/auth/session must hit the fallback as 404, got {status}"
    );
    assert_error_shape(&response, "NOT_FOUND", "C2 introspection fallback 404");

    stop_host(host).await;
}

/// Proof-policy-absent host: every other console prerequisite provisioned
/// (pending policy, token/JWKS transports, discovery approval) but the
/// `[browser_request_proof]` section dropped. Honest scoping, two facts:
///
/// 1. `[browser_session_policy]` must be dropped as well — the session-policy
///    assembly reads the proof origin as a structural input and fails closed
///    at startup when the proof section is absent, so a host carrying the
///    session policy without the proof policy never reaches a listener at
///    all (that startup refusal is a separate already-covered posture, not
///    listener evidence).
/// 2. The 404 here cannot be attributed to the proof clause of the mount
///    conjunction alone: the callback — and therefore the complete login
///    runtime — structurally requires the proof origin, so the assembly is
///    necessarily discovery-only. What this row evidences is exactly the
///    matrix outcome: on a host without the provisioned delivery capability,
///    the introspection path is the fallback 404, end to end.
#[tokio::test]
async fn proof_absent_host_introspection_not_mounted() {
    // Every console prerequisite EXCEPT the proof policy (and the session
    // policy, which structurally cannot assemble without it — see above):
    // token transport and JWKS transport ARE present, so the absence under
    // test is genuinely proof-specific rather than another missing piece.
    let config = format!(
        "{OIDC}{CONSOLE_BASE}{TOKEN_TRANSPORT}{JWKS_TRANSPORT}{PENDING_LOGIN}{SESSION_KEYS}"
    );
    let f = console_host_support::Fixture::new(&config);
    write_prerequisites(&f);
    f.seed().await;

    // Strictness guard: the parsed fixture genuinely carries no request-proof
    // configuration — the absence under test, never a mis-assembled fixture.
    let parsed = parse_fixture_config(&f);
    assert!(
        parsed.browser_request_proof.is_none(),
        "the proof-absent fixture must carry no browser request-proof section"
    );
    assert!(
        parsed.console.is_some(),
        "the proof-absent fixture still carries the console registration — the absence is proof-specific"
    );

    let bind = reserve_loopback_addr();
    let host = start_host(host_args(&f, bind)).await;
    assert_host_ready(bind).await;

    let (status, response) = raw_get(bind, SESSION_PATH, "").await;
    assert_eq!(
        status, 404,
        "proof-absent host: GET /api/auth/session must hit the fallback as 404, got {status}"
    );
    assert_error_shape(
        &response,
        "NOT_FOUND",
        "proof-absent introspection fallback 404",
    );

    stop_host(host).await;
}

// ---------------------------------------------------------------------------
// Live-route cookie negatives (M-15) on the complete host.
// ---------------------------------------------------------------------------

/// Revokes the issued session's underlying digest through the public storage
/// API on the fixture store — fixture seeding of the revoked state, exactly
/// the seam `console_session_evidence` uses for S-22. Verification remains
/// the wire response.
async fn revoke_issued_session(
    fixture: &console_host_support::Fixture,
    config: &ontoforge_engine::config::ServerConfig,
    session: &ontoforge_storage::browser_sessions::IssuedBrowserSession,
) {
    let keys = load_snapshot_keyring(
        config
            .browser_session_keys
            .as_ref()
            .expect("fixture session key config"),
        &fixture.root,
    )
    .expect("fixture snapshot keyring");
    let policy = BrowserSessionPolicy::from_server_config(config)
        .expect("fixture policy assembles")
        .expect("fixture policy present");
    let store = fixture.open_store().await;
    let clock = SystemSessionClock;
    let sessions = BrowserSessionEvidenceStore::new(&store, &keys, &policy, &clock);
    sessions
        .revoke_digest(session.digest())
        .await
        .expect("revoke session digest");
    store.read_audit().shutdown().await.unwrap();
}

/// Matrix M-15 negative halves on the live route: a garbage cookie value and
/// a revoked genuine session are each exactly 401 `UNAUTHENTICATED`. Ordering
/// is deliberate: the valid-cookie positive control runs first (200, proving
/// the session genuinely authenticates on the introspection route at that
/// moment), so the post-revocation 401 is attributable to the revocation
/// alone — never to a dead host, broken fixture or malformed cookie.
#[tokio::test]
async fn garbage_and_revoked_cookie_exact_unauthenticated() {
    let (f, parsed, session, bind, host) =
        complete_host_with_session("introspection-negative-user").await;
    let cookie = format!(
        "Cookie: {COOKIE_NAME}={}\r\n",
        session.expose_cookie_value()
    );

    // Positive control first: the genuine session answers 200 on the live
    // route, so every negative below is attributable to the input, not the
    // host. No response value is echoed.
    let (control_status, _) = raw_get(bind, SESSION_PATH, &cookie).await;
    assert_eq!(
        control_status, 200,
        "positive control: the valid session must introspect as exactly 200 before the negatives"
    );

    // Garbage cookie: the exact named session cookie with an opaque
    // non-issued value — the existing regression-floor input shape, never a
    // credential. Exactly 401 UNAUTHENTICATED.
    let garbage = format!(
        "Cookie: {COOKIE_NAME}=deadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeef\r\n"
    );
    let (garbage_status, garbage_response) = raw_get(bind, SESSION_PATH, &garbage).await;
    assert_eq!(
        garbage_status, 401,
        "garbage cookie on the introspection route must be exactly 401, got {garbage_status}"
    );
    assert_error_shape(
        &garbage_response,
        "UNAUTHENTICATED",
        "garbage-cookie introspection 401",
    );

    // Revoke the genuine session through the public storage seam, then probe
    // the SAME cookie value again: exactly 401 — a revoked session never
    // introspects. (Expiry is not re-evidenced here: terminal expiry is
    // already pinned in console_session_evidence S-22, and this route adds
    // no time behavior of its own.)
    revoke_issued_session(&f, &parsed, &session).await;
    let (revoked_status, revoked_response) = raw_get(bind, SESSION_PATH, &cookie).await;
    assert_eq!(
        revoked_status, 401,
        "a revoked session cookie on the introspection route must be exactly 401, got {revoked_status}"
    );
    assert_error_shape(
        &revoked_response,
        "UNAUTHENTICATED",
        "revoked-cookie introspection 401",
    );

    stop_host(host).await;
}

// ---------------------------------------------------------------------------
// Carrier-shape precedence rows on the live route: bearer-only, mixed
// carriers, malformed presentations, forged-context precedence. All rows
// share one host and one issued session; every probe is an independent
// read-only GET.
// ---------------------------------------------------------------------------

/// Matrix M-15/M-16 carrier rows on the introspection route:
///
/// - Bearer-only: the syntactic bearer cannot validate against this host, so
///   the outcome is the existing bearer-leg 401 `UNAUTHENTICATED` — bearer
///   behavior unchanged by the cookie surface. (No validating bearer can
///   exist on this `.invalid`-issuer host, so the Cookie-only dispatch of the
///   route is not isolatable beyond this row; the defensive bearer-success
///   arm is unreachable here and honestly not claimed.)
/// - Mixed bearer+cookie: exactly 403 `AUTH_AMBIGUOUS` — the selector-level
///   rejection fires before either carrier is authenticated, so the valid
///   session cookie cannot rescue the request and the non-validating bearer
///   cannot weaken it.
/// - Malformed presentations (empty value, duplicate, trailing-OWS name):
///   exactly 400 `INVALID_REQUEST` — extraction-layer rejection, which never
///   falls back to another carrier and never reaches authentication at all.
///   The empty/duplicate shapes pin precedence over the 401 an absent or
///   garbage cookie would yield.
/// - Malformed cookie + bearer: exactly 400 — the malformed session
///   presentation never falls back to the bearer leg (precedence over the
///   bearer-only 401).
/// - Forged-context (`x-of-impersonate`, `x-principal`): exactly 400 even
///   with a valid session cookie, and even with no credentials at all —
///   forged-context rejection precedes carrier selection and every later
///   check, so it beats both the success shape and the unauthenticated 401.
#[tokio::test]
async fn carrier_shape_precedence_rows() {
    let (_f, _parsed, session, bind, host) =
        complete_host_with_session("introspection-carrier-user").await;
    let cookie = format!(
        "Cookie: {COOKIE_NAME}={}\r\n",
        session.expose_cookie_value()
    );

    // Positive control first: the genuine session answers 200, so the rows
    // below are attributable to the carrier shape, not a dead host.
    let (control_status, _) = raw_get(bind, SESSION_PATH, &cookie).await;
    assert_eq!(
        control_status, 200,
        "positive control: the valid session must introspect as exactly 200 before the carrier rows"
    );

    // Bearer-only: the existing 401.
    let bearer_only = format!("Authorization: {SYNTACTIC_BEARER}\r\n");
    let (bo_status, bo_response) = raw_get(bind, SESSION_PATH, &bearer_only).await;
    assert_eq!(
        bo_status, 401,
        "bearer-only on the introspection route must stay the existing 401, got {bo_status}"
    );
    assert_error_shape(
        &bo_response,
        "UNAUTHENTICATED",
        "bearer-only introspection 401",
    );

    // Mixed bearer + valid cookie: exact 403 AUTH_AMBIGUOUS.
    let mixed = format!(
        "Cookie: {COOKIE_NAME}={}\r\nAuthorization: {SYNTACTIC_BEARER}\r\n",
        session.expose_cookie_value()
    );
    let (mixed_status, mixed_response) = raw_get(bind, SESSION_PATH, &mixed).await;
    assert_eq!(
        mixed_status, 403,
        "bearer+cookie co-presence must be exactly 403, got {mixed_status}"
    );
    assert_error_shape(&mixed_response, "AUTH_AMBIGUOUS", "mixed-carrier 403");

    // Malformed presentations: each exactly 400 INVALID_REQUEST. Inputs are
    // benign by construction — empty, duplicated or whitespace-bent shapes of
    // the exact cookie name with garbage or no value, never credentials.
    for (label, headers) in [
        ("empty value", format!("Cookie: {COOKIE_NAME}=\r\n")),
        (
            "duplicate value",
            format!(
                "Cookie: {COOKIE_NAME}=deadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeef; {COOKIE_NAME}=cafecafecafecafecafecafecafecafecafecafecafecafecafecafecafecafe\r\n"
            ),
        ),
        (
            "trailing-OWS name",
            format!(
                "Cookie: {COOKIE_NAME} =deadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeef\r\n"
            ),
        ),
    ] {
        let (status, response) = raw_get(bind, SESSION_PATH, &headers).await;
        assert_eq!(
            status, 400,
            "malformed session presentation ({label}) must be exactly 400, got {status}"
        );
        assert_error_shape(&response, "INVALID_REQUEST", "malformed presentation 400");
    }

    // Malformed cookie + bearer: 400 — never falls back to the bearer leg.
    let malformed_plus_bearer =
        format!("Cookie: {COOKIE_NAME}=\r\nAuthorization: {SYNTACTIC_BEARER}\r\n");
    let (mb_status, mb_response) = raw_get(bind, SESSION_PATH, &malformed_plus_bearer).await;
    assert_eq!(
        mb_status, 400,
        "malformed cookie + bearer must be exactly 400 (no fallback to the bearer leg), got {mb_status}"
    );
    assert_error_shape(&mb_response, "INVALID_REQUEST", "malformed-plus-bearer 400");

    // Forged-context precedence, two rows: with the valid session cookie the
    // request still fails 400 (forged beats success); with no credentials at
    // all it fails 400 rather than 401 (forged beats carrier selection
    // entirely). Header values are static test text, not identity material.
    for (label, headers) in [
        (
            "forged x-of-impersonate with valid session",
            format!(
                "Cookie: {COOKIE_NAME}={}\r\nx-of-impersonate: static-test-text\r\n",
                session.expose_cookie_value()
            ),
        ),
        (
            "forged x-principal with no credentials",
            "x-principal: static-test-text\r\n".to_owned(),
        ),
    ] {
        let (status, response) = raw_get(bind, SESSION_PATH, &headers).await;
        assert_eq!(
            status, 400,
            "forged-context presentation ({label}) must be exactly 400, got {status}"
        );
        assert_error_shape(&response, "INVALID_REQUEST", "forged-context 400");
    }

    stop_host(host).await;
}

// ---------------------------------------------------------------------------
// Repeat-delivery control: deterministic proof, durable absolute deadline.
// ---------------------------------------------------------------------------

/// Two consecutive successful introspection probes on one live session:
///
/// - `csrfToken` is byte-identical across the probes — the proof is a pure
///   derivation over the session digest, which never changes for the life of
///   the session. This is the repeat-proof control: delivery is deterministic
///   and repeatable by construction, never a nonce, so the SPA can re-fetch
///   the same proof across renders. Compared by equality inside assert on a
///   boolean — token text never interpolated.
/// - `expiresAt` is byte-identical across the probes — the stored absolute
///   deadline is durable: touches never renew it, so consecutive reads of it
///   cannot drift. This is the durable-deadline control.
/// - `idleExpiresAt` is monotone non-decreasing — each probe's own touch
///   commits a post-touch deadline at or after the previous one (equal within
///   the same clock second).
#[tokio::test]
async fn repeat_delivery_repeat_proof_and_durable_deadline() {
    let (_f, _parsed, session, bind, host) =
        complete_host_with_session("introspection-repeat-user").await;
    let cookie = format!(
        "Cookie: {COOKIE_NAME}={}\r\n",
        session.expose_cookie_value()
    );

    let mut tokens = Vec::new();
    let mut absolute = Vec::new();
    let mut idle = Vec::new();
    for round in 1..=2 {
        let (status, response) = raw_get(bind, SESSION_PATH, &cookie).await;
        assert_eq!(
            status, 200,
            "repeat probe {round} must be exactly 200, got {status}"
        );
        let json: serde_json::Value = serde_json::from_str(body_text(&response))
            .expect("repeat probe body must parse as one JSON value");
        let object = json.as_object().expect("repeat probe body is an object");
        tokens.push(object["csrfToken"].as_str().unwrap_or_default().to_owned());
        absolute.push(
            object["expiresAt"]
                .as_str()
                .unwrap_or_default()
                .parse::<i64>()
                .expect("expiresAt decimal"),
        );
        idle.push(
            object["idleExpiresAt"]
                .as_str()
                .unwrap_or_default()
                .parse::<i64>()
                .expect("idleExpiresAt decimal"),
        );
    }

    // Repeat proof: identical across probes — deterministic derivation over
    // the unchanged digest. Compared as a boolean; never printed.
    assert!(
        tokens[0] == tokens[1],
        "the delivered proof must be identical across repeat probes — deterministic derivation, not a nonce (values redacted)"
    );
    // Durable absolute deadline: identical across touches — never renewed.
    assert_eq!(
        absolute[0], absolute[1],
        "the absolute deadline is durable across touches — never renewed"
    );
    // Monotone idle: the second probe's committed post-touch deadline never
    // precedes the first's.
    assert!(
        idle[1] >= idle[0],
        "idle deadlines never regress across repeat probes: {} then {}",
        idle[0],
        idle[1]
    );

    stop_host(host).await;
}
