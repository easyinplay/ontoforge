#![allow(
    clippy::manual_assert_eq,
    reason = "Boolean assertions must not print authorization URLs or login values"
)]

use std::time::{Duration, Instant};

use jsonwebtoken::Algorithm;
use ontoforge_auth::{
    console_discovery::{
        AdmittedMetadata, ClientAuthMethod, DiscoveryPolicy, build_authorization_request,
    },
    pending_login::PendingLoginFlow,
};
use reqwest::Url;
use serde_json::json;

const ISSUER: &str = "https://idp.example/tenant";
const ENDPOINT: &str = "https://login.example/oauth2/authorize";
const CALLBACK: &str = "HTTPS://Console.Example:443/bridge/%2f/callback?channel=a+b&label=%2B";
const CLIENT: &str = "console + team&preview=1";
const RETURN: &str = "/admin/private-return/";

fn admitted(endpoint: &str) -> AdmittedMetadata {
    const JWKS: &str = "https://idp.example/keys";
    let policy = DiscoveryPolicy::new(
        ISSUER,
        JWKS,
        &["https://login.example"],
        &[Algorithm::RS256],
        ClientAuthMethod::Basic,
        false,
    )
    .unwrap();
    let document = json!({
        "issuer": ISSUER,
        "authorization_endpoint": endpoint,
        "token_endpoint": "https://idp.example/token",
        "jwks_uri": JWKS,
        "response_types_supported": ["code"],
        "subject_types_supported": ["public"],
        "id_token_signing_alg_values_supported": ["RS256"],
        "code_challenge_methods_supported": ["S256"]
    });
    policy.admit(document.to_string().as_bytes()).unwrap()
}

fn flow() -> PendingLoginFlow {
    PendingLoginFlow::new(Duration::from_secs(60), 1, &[RETURN]).unwrap()
}

#[test]
fn assembles_exactly_one_code_flow_from_the_admitted_endpoint_and_attempt() {
    let query = "hint=a%2bb&flag&x=%2f+%20&&opt%2Din=%26";
    let metadata = admitted(&format!("{ENDPOINT}?{query}"));
    let flow = flow();
    let now = Instant::now();
    let attempt = flow.begin_at(RETURN, now).unwrap();
    let request = build_authorization_request(&metadata, &attempt, CLIENT, CALLBACK).unwrap();
    let url = request.expose_url();
    assert!(url.starts_with(&format!("{ENDPOINT}?{query}&")));
    let parsed = Url::parse(url).unwrap();
    let pairs: Vec<_> = parsed.query_pairs().collect();
    let expected = [
        ("response_type", "code"),
        ("client_id", CLIENT),
        ("redirect_uri", CALLBACK),
        ("scope", "openid"),
        ("state", attempt.expose_state()),
        ("nonce", attempt.expose_nonce()),
        ("code_challenge", attempt.pkce_challenge()),
        ("code_challenge_method", "S256"),
    ];
    assert_eq!(pairs.len(), expected.len() + 4);
    for (name, value) in expected {
        let mut found = pairs.iter().filter(|(key, _)| key == name);
        assert!(found.next().is_some_and(|(_, actual)| actual == value));
        assert!(found.next().is_none());
    }

    // Assembly must leave consumption alone and never deliver server-side values.
    let consumed = flow
        .consume_at(
            attempt.expose_state(),
            attempt.expose_pre_login_cookie(),
            now,
        )
        .unwrap();
    let debug = format!("{request:?}");
    assert!(debug == "AuthorizationRequest([redacted])");
    for private in [
        attempt.expose_pre_login_cookie(),
        consumed.expose_pkce_verifier(),
        consumed.return_path(),
    ] {
        assert!(!url.contains(private));
        assert!(pairs.iter().all(|(_, value)| !value.contains(private)));
    }
}

#[test]
fn appends_to_absent_empty_and_trailing_separator_queries_without_rewriting() {
    let flow = flow();
    let attempt = flow.begin_at(RETURN, Instant::now()).unwrap();
    for (suffix, start) in [("", "?"), ("?", "?"), ("?a=%2f&", "?a=%2f&&")] {
        let metadata = admitted(&format!("{ENDPOINT}{suffix}"));
        let request = build_authorization_request(&metadata, &attempt, CLIENT, CALLBACK).unwrap();
        assert!(
            request
                .expose_url()
                .starts_with(&format!("{ENDPOINT}{start}response_type=code"))
        );
    }
}

#[test]
fn rejects_decoded_duplicates_and_protocol_owned_keys() {
    let flow = flow();
    let attempt = flow.begin_at(RETURN, Instant::now()).unwrap();
    for query in [
        "hint=a&h%69nt=b",
        "a+b=1&a%20b=2",
        "flag&flag=",
        "response_type=token",
        "%63lient_id",
        "redirect_uri=https://other.example",
        "scope=profile",
        "%73tate=unsafe",
        "nonce=unsafe",
        "code_challenge=unsafe",
        "code%5fchallenge_method=plain",
        "code_verifier=unsafe",
        "verifier=unsafe",
        "request=unsafe",
        "request%5Furi=unsafe",
        "response_mode=form_post",
        "client_secret=unsafe",
        "client_assertion=unsafe",
        "claims=unsafe",
        "prompt=none",
    ] {
        let metadata = admitted(&format!("{ENDPOINT}?{query}"));
        let error = build_authorization_request(&metadata, &attempt, CLIENT, CALLBACK).unwrap_err();
        assert!(!format!("{error:?} {error}").contains("unsafe"));
    }
}

#[test]
fn validates_trusted_registration_using_strict_literal_rules() {
    let flow = flow();
    let attempt = flow.begin_at(RETURN, Instant::now()).unwrap();
    let metadata = admitted(ENDPOINT);
    let overlong_id = "a".repeat(4097);
    let overlong_callback = format!("https://console.example/{}", "a".repeat(4096));
    for id in [
        "",
        " leading",
        "trailing ",
        "a\nb",
        "a\u{7f}b",
        &overlong_id,
    ] {
        assert!(build_authorization_request(&metadata, &attempt, id, CALLBACK).is_err());
    }
    for callback in [
        "/callback",
        "http://console.example/callback",
        "https:/console.example/callback",
        "https:///console.example/callback",
        "https://?x=1",
        "https://@console.example/callback",
        "https://user:pass@console.example/callback",
        "https://console.example/callback#",
        "https://console.example/callback#fragment",
        " https://console.example/callback",
        "https://console.example/call\tback",
        "https://console.example/call\u{a0}back",
        "https://console.example\\callback",
        &overlong_callback,
    ] {
        assert!(build_authorization_request(&metadata, &attempt, CLIENT, callback).is_err());
    }
}
