#![allow(
    clippy::manual_assert_eq,
    reason = "Boolean assertions must not print credential-bearing request parts"
)]

use std::time::{Duration, Instant};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use jsonwebtoken::Algorithm;
use ontoforge_auth::{
    console_discovery::{
        AdmittedMetadata, ClientAuthMethod, DiscoveryPolicy, TokenRequestError, build_token_request,
    },
    pending_login::{ConsumedLogin, PendingLoginFlow},
};
use reqwest::{
    Method,
    header::{AUTHORIZATION, CONTENT_TYPE},
};
use secrecy::SecretString;
use serde_json::json;

const ISSUER: &str = "https://idp.example/tenant";
const ENDPOINT: &str = "https://idp.example/token";
const CALLBACK: &str = "HTTPS://Console.Example:443/bridge/%2f/callback?channel=a+b&label=%2B";
const CLIENT: &str = "fixture :+%&=~*é";
const SECRET: &str = "fixture /:+%&=~*雪";
const CODE: &str = " fixture code+%&=:/?~* ";
const RETURN: &str = "/admin/private-return/";

const ENCODED_CLIENT: &str = "fixture+%3A%2B%25%26%3D%7E*%C3%A9";
const ENCODED_SECRET: &str = "fixture+%2F%3A%2B%25%26%3D%7E*%E9%9B%AA";

fn admitted(endpoint: &str, method: ClientAuthMethod) -> AdmittedMetadata {
    const JWKS: &str = "https://idp.example/keys";
    let policy =
        DiscoveryPolicy::new(ISSUER, JWKS, &[], &[Algorithm::RS256], method, false).unwrap();
    // Advertising both methods must not change the style selected at registration.
    let document = json!({
        "issuer": ISSUER,
        "authorization_endpoint": "https://idp.example/authorize",
        "token_endpoint": endpoint,
        "jwks_uri": JWKS,
        "response_types_supported": ["code"],
        "subject_types_supported": ["public"],
        "id_token_signing_alg_values_supported": ["RS256"],
        "code_challenge_methods_supported": ["S256"],
        "token_endpoint_auth_methods_supported": ["client_secret_basic", "client_secret_post"]
    });
    policy.admit(document.to_string().as_bytes()).unwrap()
}

fn consumed() -> ConsumedLogin {
    let flow = PendingLoginFlow::new(Duration::from_secs(60), 1, &[RETURN]).unwrap();
    let now = Instant::now();
    let attempt = flow.begin_at(RETURN, now).unwrap();
    flow.consume_at(
        attempt.expose_state(),
        attempt.expose_pre_login_cookie(),
        now,
    )
    .unwrap()
}

#[test]
fn registered_style_controls_credential_placement_and_exact_form_encoding() {
    let endpoint = format!("{ENDPOINT}?hint=a%2bb&flag&x=%2f+%20&&opt%2Din=%26");
    let login = consumed();
    let nonce = login.expose_nonce().to_owned();
    let secret = SecretString::from(SECRET);
    let exchange_form = format!(
        concat!(
            "grant_type=authorization_code",
            "&code=+fixture+code%2B%25%26%3D%3A%2F%3F%7E*+",
            "&redirect_uri=HTTPS%3A%2F%2FConsole.Example%3A443%2Fbridge%2F%252f",
            "%2Fcallback%3Fchannel%3Da%2Bb%26label%3D%252B",
            "&code_verifier={}"
        ),
        login.expose_pkce_verifier(),
    );

    for method in [ClientAuthMethod::Basic, ClientAuthMethod::Post] {
        let metadata = admitted(&endpoint, method);
        let request = build_token_request(&metadata, &login, CODE, CLIENT, CALLBACK, &secret)
            .expect("valid synthetic token request");
        assert_eq!(request.method(), Method::POST);
        // Exact equality proves none of the exchange inputs was added to the URL.
        assert!(request.expose_url().as_str() == endpoint);
        assert_eq!(
            request.headers()[CONTENT_TYPE],
            "application/x-www-form-urlencoded"
        );
        assert!(format!("{request:?}") == "TokenRequest([redacted])");
        assert!(format!("{request:#?}") == "TokenRequest([redacted])");

        match method {
            ClientAuthMethod::Basic => {
                assert_eq!(request.headers().len(), 2);
                let auth = &request.headers()[AUTHORIZATION];
                assert!(auth.is_sensitive());
                assert!(format!("{auth:?}") == "Sensitive");
                let encoded = auth.to_str().unwrap().strip_prefix("Basic ").unwrap();
                let decoded = STANDARD.decode(encoded).unwrap();
                assert!(decoded == format!("{ENCODED_CLIENT}:{ENCODED_SECRET}").as_bytes());
                assert!(request.expose_body() == exchange_form);
            }
            ClientAuthMethod::Post => {
                assert_eq!(request.headers().len(), 1);
                assert!(!request.headers().contains_key(AUTHORIZATION));
                assert!(
                    request.expose_body()
                        == format!(
                            "{exchange_form}&client_id={ENCODED_CLIENT}&client_secret={ENCODED_SECRET}"
                        )
                );
            }
        }
    }

    // Later validation keeps ownership of the consumed login and its nonce.
    assert!(login.expose_nonce() == nonce);
    assert!(login.return_path() == RETURN);
}

#[test]
fn rejects_decoded_query_duplicates_and_recognized_protocol_controls() {
    let login = consumed();
    let secret = SecretString::from(SECRET);
    for query in [
        "hint=a&h%69nt=b",
        "a+b=1&a%20b=2",
        "flag&flag=",
        "grant%5Ftype=canary",
        "%63ode=canary",
        "code_verifier=canary",
        "verifier=canary",
        "redirect_uri=canary",
        "client%5fid",
        "client_secret=canary",
        "client_assertion=canary",
        "client_assertion_type=canary",
        "refresh_token=canary",
        "subject_token=canary",
        "scope=canary",
        "resource=canary",
        "state=canary",
        "nonce=canary",
        "code_challenge_method=canary",
        "request%5Furi=canary",
        "response_mode=canary",
    ] {
        for method in [ClientAuthMethod::Basic, ClientAuthMethod::Post] {
            let metadata = admitted(&format!("{ENDPOINT}?{query}"), method);
            let error = build_token_request(&metadata, &login, CODE, CLIENT, CALLBACK, &secret)
                .unwrap_err();
            assert!(matches!(error, TokenRequestError::InvalidEndpointQuery));
            assert!(!format!("{error:?} {error}").contains("canary"));
        }
    }
}

#[test]
fn validates_registration_and_bounds_the_untrusted_code() {
    let login = consumed();
    let secret = SecretString::from(SECRET);
    let metadata = admitted(ENDPOINT, ClientAuthMethod::Basic);
    let build =
        |code, id, callback| build_token_request(&metadata, &login, code, id, callback, &secret);
    let at_limit = "a".repeat(4096);
    let over_limit = "a".repeat(4097);
    assert!(build(&at_limit, CLIENT, CALLBACK).is_ok());
    for bad_code in [
        "",
        "canary\r\nx",
        "canary\0",
        "canary\u{7f}",
        "canary雪",
        &over_limit,
    ] {
        let error = build(bad_code, CLIENT, CALLBACK).unwrap_err();
        assert!(matches!(error, TokenRequestError::InvalidCode));
        assert!(!format!("{error:?} {error}").contains("canary"));
    }
    for id in ["", " canary", "canary ", "canary\nx", &over_limit] {
        let error = build(CODE, id, CALLBACK).unwrap_err();
        assert!(matches!(error, TokenRequestError::InvalidClientId));
        assert!(!format!("{error:?} {error}").contains("canary"));
    }
    for callback in [
        "/canary",
        "http://console.example/canary",
        "https:///console.example/canary",
        "https://user:canary@console.example/callback",
        "https://console.example/callback#canary",
        "https://console.example/canary\tcallback",
    ] {
        let error = build(CODE, CLIENT, callback).unwrap_err();
        assert!(matches!(error, TokenRequestError::InvalidCallback));
        assert!(!format!("{error:?} {error}").contains("canary"));
    }
}
