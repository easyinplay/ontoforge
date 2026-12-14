//! Offline unit coverage of the unrouted login response composer. No listener,
//! no DNS, no provider traffic, no store: metadata is admitted from static
//! synthetic documents, and attempt consumption is driven directly at the
//! pending-flow boundary — the same boundary `runtime.complete` consumes
//! first — so no `IdP` call and no session access ever run.

use std::time::{Duration, Instant};

use axum::http::{StatusCode, header};
use ontoforge_auth::console_discovery::{AdmittedMetadata, policy_from_server_config};
use ontoforge_engine::config::parse_server_config;

use super::*;
use crate::console_login::{ConsoleLoginRuntime, ConsoleLoginStart};

const SETTINGS: &str = r#"
[[auth.oidc]]
issuer = "https://issuer.invalid/tenant"
audience = "api"
jwks_uri = "https://keys.invalid/jwks"
groups_claim = "teams"

[console]
issuer = "https://issuer.invalid/tenant"
client_id = "unit-console-client"
client_secret_file = "missing-private-secret"
discovery_allowed_ips = ["192.0.2.10"]

[console.token_transport]
origin = "https://issuer.invalid"
allowed_ips = ["192.0.2.11"]

[console.jwks_transport]
allowed_ips = ["192.0.2.12"]

[browser_request_proof]
origin = "https://private-browser.invalid"
csrf_key_file = "missing-private-csrf"

[browser_session_policy]
epoch = "unit_response_epoch"
idle_seconds = 120
absolute_seconds = 900
"#;

/// Smallest valid pending TTL (policy floor), mirroring the fixture choice.
const TTL_SECONDS: u64 = 60;
const RETURN_PATH: &str = "/console";

fn runtime() -> ConsoleLoginRuntime {
    let config = parse_server_config(SETTINGS).unwrap();
    ConsoleLoginRuntime::assemble(
        &config,
        std::path::Path::new("unused"),
        Duration::from_secs(TTL_SECONDS),
        4,
        &[RETURN_PATH],
    )
    .unwrap()
    .unwrap()
}

fn admitted_metadata() -> AdmittedMetadata {
    let config = parse_server_config(SETTINGS).unwrap();
    let policy = policy_from_server_config(&config).unwrap().unwrap();
    let document = serde_json::json!({
        "issuer": "https://issuer.invalid/tenant",
        "authorization_endpoint": "https://issuer.invalid/authorize",
        "token_endpoint": "https://issuer.invalid/token",
        "jwks_uri": "https://keys.invalid/jwks",
        "response_types_supported": ["code"],
        "subject_types_supported": ["public"],
        "id_token_signing_alg_values_supported": ["RS256"],
        "code_challenge_methods_supported": ["S256"]
    })
    .to_string();
    policy.admit(document.as_bytes()).unwrap()
}

fn begin(runtime: &ConsoleLoginRuntime) -> ConsoleLoginStart {
    runtime
        .begin_with_metadata_for_test(RETURN_PATH, &admitted_metadata())
        .unwrap()
}

fn set_cookie_texts(response: &Response) -> Vec<String> {
    response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .map(|value| value.to_str().expect("set-cookie is ascii").to_owned())
        .collect()
}

fn cookie_for<'a>(cookies: &'a [String], name: &str) -> Option<&'a str> {
    cookies
        .iter()
        .map(String::as_str)
        .find(|text| text.starts_with(&format!("{name}=")))
}

fn attrs(cookie: &str) -> Vec<&str> {
    cookie.split(';').map(str::trim).collect()
}

fn assert_no_store(response: &Response) {
    assert_eq!(
        response
            .headers()
            .get(header::CACHE_CONTROL)
            .expect("cache-control present")
            .to_str()
            .expect("cache-control ascii"),
        "no-store"
    );
}

/// Extracts the state parameter of the composed authorization redirect.
fn state_of(start: &ConsoleLoginStart) -> String {
    let url = reqwest::Url::parse(start.authorization().expose_url()).unwrap();
    url.query_pairs()
        .find(|(name, _)| name == "state")
        .map(|(_, value)| value.into_owned())
        .expect("authorization redirect carries state")
}

#[test]
fn login_start_composes_binding_cookie_with_policy_max_age() {
    let runtime = runtime();
    let start = begin(&runtime);
    let binding = start.expose_browser_binding().to_owned();
    let response = login_start_response(&start);

    assert_eq!(response.status(), StatusCode::FOUND);
    assert_no_store(&response);
    let location = response
        .headers()
        .get(header::LOCATION)
        .expect("login location")
        .to_str()
        .expect("location ascii");
    let url = reqwest::Url::parse(location).expect("valid authorization URL");
    assert_eq!(url.scheme(), "https");
    assert_eq!(url.host_str(), Some("issuer.invalid"));
    assert_eq!(
        url.path(),
        "/authorize",
        "redirect targets the admitted authorization endpoint exactly"
    );

    let cookies = set_cookie_texts(&response);
    assert_eq!(cookies.len(), 1, "login start writes exactly one cookie");
    // Literal-name lock: the binding name is a fixed composer constant locked
    // per matrix N-01. A name change is a deliberate contract decision and must
    // break this assertion loudly, never drift silently.
    assert_eq!(
        BINDING_COOKIE_NAME, "__Host-of_login",
        "production binding cookie name is fixed as __Host-of_login per matrix N-01"
    );
    assert!(
        cookies[0].starts_with("__Host-of_login="),
        "composed cookie must carry the literal production name: {}",
        cookies[0]
    );
    let binding_cookie = cookie_for(&cookies, BINDING_COOKIE_NAME).expect("binding cookie present");
    let attributes = attrs(binding_cookie);
    assert_eq!(
        attributes[0],
        format!("{BINDING_COOKIE_NAME}={binding}"),
        "cookie value is the exact runtime-issued binding"
    );
    for required in ["Secure", "HttpOnly", "SameSite=Lax", "Path=/"] {
        assert!(
            attributes.contains(&required),
            "binding cookie must carry {required}: {binding_cookie}"
        );
    }
    assert!(
        attributes.contains(&format!("Max-Age={TTL_SECONDS}").as_str()),
        "binding cookie Max-Age must equal the configured pending TTL: {binding_cookie}"
    );
    assert!(
        !attributes
            .iter()
            .skip(1)
            .filter_map(|attr| attr.split_once('='))
            .any(|(key, _)| key.trim().eq_ignore_ascii_case("domain")),
        "binding cookie must not carry Domain"
    );
}

#[test]
fn session_cookie_name_is_the_contract_fixed_literal() {
    assert_eq!(
        SESSION_COOKIE_NAME, "__Host-of_session",
        "session cookie name is the contract §6.2 literal"
    );
}

#[test]
fn binding_max_age_reads_the_same_ttl_the_flow_enforces() {
    let runtime = runtime();
    let start = begin(&runtime);
    assert_eq!(
        start.binding_max_age(),
        Duration::from_secs(TTL_SECONDS),
        "composer input must be the pending policy TTL, not an independent value"
    );
}

#[test]
fn rejection_composes_static_no_cookie_error() {
    for status in [
        StatusCode::BAD_REQUEST,
        StatusCode::FORBIDDEN,
        StatusCode::INTERNAL_SERVER_ERROR,
    ] {
        let response = rejection_response(status);
        assert_eq!(response.status(), status);
        assert_no_store(&response);
        assert!(
            response.headers().get(header::SET_COOKIE).is_none(),
            "rejection must never emit a cookie"
        );
        assert!(
            response.headers().get(header::LOCATION).is_none(),
            "rejection must not redirect"
        );
    }
}

/// Decision A overlap, fully deterministic and offline. Sequence: start A1,
/// consume the attempt at the pending-flow boundary with its ORIGINAL binding
/// (proof of consumption, not a mismatched binding), withhold the callback
/// response, start A2 installing B2, prove the late callback response never
/// carries the binding name, replay the consumed attempt with both bindings,
/// then prove the newer correctly-bound attempt stays valid through wrong- and
/// malformed-binding rejections.
///
/// Pending-flow operations are synchronous, so this test drives the boundary
/// directly: `runtime.complete` cannot run here without a real session store,
/// and the pending boundary is exactly what decision A governs — consumption
/// there is the same consumption `complete` performs first. The loopback
/// fixture covers the same ordering end-to-end over HTTP.
#[test]
fn late_callback_response_never_rewrites_the_newer_binding() {
    let runtime = runtime();

    // Step 1: start A1 — binding cookie B1 with policy Max-Age.
    let start1 = begin(&runtime);
    let binding1 = start1.expose_browser_binding().to_owned();
    let state1 = state_of(&start1);
    let response_a1 = login_start_response(&start1);
    let cookies = set_cookie_texts(&response_a1);
    let composed_b1 = cookie_for(&cookies, BINDING_COOKIE_NAME).expect("A1 binding cookie");
    assert!(
        attrs(composed_b1).contains(&format!("Max-Age={TTL_SECONDS}").as_str()),
        "A1 binding carries policy Max-Age"
    );

    // Step 2: the correctly-bound callback consumes attempt (S1, B1) — proven
    // by driving the pending boundary directly with the ORIGINAL binding, the
    // same boundary `runtime.complete` consumes first. In the real flow
    // downstream work continues after this point; here the response is
    // withheld and ordering models the late arrival without fake latency.
    runtime
        .pending_for_test()
        .consume_at(&state1, &binding1, Instant::now())
        .expect("correctly-bound callback consumes its attempt");

    // Step 3: start A2 — new binding B2 ≠ B1, same policy Max-Age. A browser
    // cookie jar would replace B1 with B2; the test models exactly that.
    let start2 = begin(&runtime);
    let binding2 = start2.expose_browser_binding().to_owned();
    let state2 = state_of(&start2);
    assert_ne!(binding1, binding2, "each start issues a fresh binding");

    // Step 4: the late callback response arrives now. Decision A: no callback
    // response — success, rejection, or downstream failure — ever carries a
    // Set-Cookie for the binding name, so the browser's B2 survives. Prove the
    // invariant over every composable callback outcome available offline.
    for late in [
        rejection_response(StatusCode::FORBIDDEN),
        rejection_response(StatusCode::INTERNAL_SERVER_ERROR),
    ] {
        assert!(
            late.headers().get(header::SET_COOKIE).is_none(),
            "late callback response must not emit any cookie"
        );
    }

    // Step 5: replay rejection — callback (S1, B2) and (S1, B1) both reject
    // because the attempt is consumed, regardless of the presented binding.
    for binding in [&binding1, &binding2] {
        let replay = runtime
            .pending_for_test()
            .consume_at(&state1, binding, Instant::now());
        assert!(
            replay.is_err(),
            "consumed attempt must stay consumed for any presented binding"
        );
        let replay_response = rejection_response(StatusCode::FORBIDDEN);
        assert!(
            replay_response.headers().get(header::SET_COOKIE).is_none(),
            "replay rejection must not emit any cookie"
        );
        assert_no_store(&replay_response);
    }

    // Step 6: wrong-browser and malformed callbacks against the newer attempt
    // reject without canceling it; the legitimate (S2, B2) consumption still
    // succeeds — the retained binding never blocks the newer flow.
    let wrong_binding = if binding2.starts_with('0') {
        "1".repeat(64)
    } else {
        "0".repeat(64)
    };
    assert!(
        runtime
            .pending_for_test()
            .consume_at(&state2, &wrong_binding, Instant::now())
            .is_err(),
        "wrong binding must reject"
    );
    assert!(
        runtime
            .pending_for_test()
            .consume_at(&state2, "not-a-binding", Instant::now())
            .is_err(),
        "malformed binding must reject"
    );
    let legitimate = runtime
        .pending_for_test()
        .consume_at(&state2, &binding2, Instant::now())
        .expect("the newer correctly-bound attempt survives earlier rejections");
    assert_eq!(legitimate.return_path(), RETURN_PATH);
}

/// Matrix §3.0 constraint 5 / §5 envelope lock: each closed code composes its
/// contracted status, a static per-code JSON body carrying only the code
/// string, `application/json`, `Cache-Control: no-store` and zero `Set-Cookie`
/// of any name. Within a code the wire is byte-identical by construction —
/// the body is a pure function of the code, so no implementation path can
/// leak variant detail. Literal assertions make any drift deliberate.
#[tokio::test]
async fn login_error_envelopes_are_static_per_code_literals() {
    for (code, status, body) in [
        (
            LoginErrorCode::InvalidRequest,
            StatusCode::BAD_REQUEST,
            r#"{"code":"INVALID_REQUEST"}"#,
        ),
        (
            LoginErrorCode::InvalidReturnUrl,
            StatusCode::BAD_REQUEST,
            r#"{"code":"INVALID_RETURN_URL"}"#,
        ),
        (
            LoginErrorCode::LoginFailed,
            StatusCode::BAD_REQUEST,
            r#"{"code":"LOGIN_FAILED"}"#,
        ),
        (
            LoginErrorCode::LoginDenied,
            StatusCode::FORBIDDEN,
            r#"{"code":"LOGIN_DENIED"}"#,
        ),
        (
            LoginErrorCode::LoginUnavailable,
            StatusCode::SERVICE_UNAVAILABLE,
            r#"{"code":"LOGIN_UNAVAILABLE"}"#,
        ),
    ] {
        let response = login_error_response(code);
        assert_eq!(response.status(), status, "matrix-locked status per code");
        assert_no_store(&response);
        assert!(
            response.headers().get(header::SET_COOKIE).is_none(),
            "error envelope must never emit a cookie (X-03)"
        );
        assert!(
            response.headers().get(header::LOCATION).is_none(),
            "error envelope must not redirect"
        );
        assert_eq!(
            response
                .headers()
                .get(header::CONTENT_TYPE)
                .expect("content-type present")
                .to_str()
                .expect("content-type ascii"),
            "application/json",
            "static JSON content type"
        );
        let bytes = axum::body::to_bytes(response.into_body(), 1024)
            .await
            .expect("static body reads");
        assert_eq!(
            bytes.as_ref(),
            body.as_bytes(),
            "static per-code body bytes are the contract literal"
        );
    }
}

/// Regression pin for the frozen fixture constructor: `rejection_response`
/// keeps composing its existing static body and must not gain the per-code
/// shapes — the fixture adapter is frozen test support.
#[tokio::test]
async fn rejection_response_body_is_the_frozen_fixture_literal() {
    let response = rejection_response(StatusCode::BAD_REQUEST);
    let bytes = axum::body::to_bytes(response.into_body(), 1024)
        .await
        .expect("static body reads");
    assert_eq!(bytes.as_ref(), b"rejected");
}
