use std::{
    net::SocketAddr,
    path::Path,
    pin::pin,
    task::{Context, Poll, Waker},
    time::Duration,
};

use jsonwebtoken::Algorithm;
use ontoforge_engine::config::{ServerConfig, parse_server_config};

use super::super::{ClientAuthMethod, DiscoveryPolicy, DiscoveryProvider};
use super::ConsoleJwks;
use crate::console_id_token::{IdTokenError, VerificationKeySource};

const ISSUER: &str = "https://issuer.example/realm";
const URL: &str = "https://keys.example:8443/jwks/console?view=a%2Fb&rev=2";
const LITERAL_URL: &str = "https://192.0.2.19:8443/jwks?view=console";
const TEST_BUDGET: Duration = Duration::from_millis(100);
const TEST_CA: &[u8] = include_bytes!("../../../tests/data/console_discovery_test_ca.pem");

fn config(url: &str, jwks: &str) -> ServerConfig {
    parse_server_config(&format!(
        "
[[auth.oidc]]
issuer = '{ISSUER}'
audience = 'api'
jwks_uri = '{url}'
algorithms = ['ES256', 'RS256']
ca_file = 'missing-bearer.pem'

[console]
issuer = '{ISSUER}'
client_id = 'browser'
client_secret_file = 'missing-credential'
discovery_allowed_ips = ['192.0.2.44']
discovery_ca_file = 'missing-discovery.pem'

[console.token_transport]
origin = 'https://keys.example:8443'
allowed_ips = ['192.0.2.45']
ca_file = 'missing-token.pem'

{jwks}
"
    ))
    .unwrap()
}

fn configured(url: &str) -> ServerConfig {
    config(
        url,
        "[console.jwks_transport]\nallowed_ips = ['192.0.2.19']",
    )
}

fn provider(issuer: &str, jwks: &str, advertised: &[&str], populate: bool) -> DiscoveryProvider {
    let mut policy = DiscoveryPolicy::new(
        issuer,
        jwks,
        &[],
        &[Algorithm::ES256, Algorithm::RS256, Algorithm::PS256],
        ClientAuthMethod::Basic,
        false,
    )
    .unwrap();
    // Even an operable but uncached provider must never be initialized by JWKS.
    // Calling metadata() on it without a runtime would fail at the DNS timer.
    policy
        .discovery_allowed_ips
        .push("192.0.2.44".parse().unwrap());
    let body = serde_json::json!({
        "issuer": issuer,
        "authorization_endpoint": "https://issuer.example/authorize",
        "token_endpoint": "https://issuer.example/token",
        "jwks_uri": jwks,
        "response_types_supported": ["code"],
        "subject_types_supported": ["public"],
        "id_token_signing_alg_values_supported": advertised,
        "code_challenge_methods_supported": ["S256"]
    });
    let metadata = policy.admit(body.to_string().as_bytes()).unwrap();
    let provider = DiscoveryProvider::new(policy, Path::new("unused")).unwrap();
    if populate {
        provider.cache_metadata_for_test(metadata);
    }
    provider
}

fn compatible(jwks: &str) -> DiscoveryProvider {
    provider(ISSUER, jwks, &["RS256"], true)
}

#[test]
fn assembly_is_opt_in_and_rechecks_public_dto_and_selected_registration() {
    let dir = Path::new("missing-config-dir");
    assert!(
        ConsoleJwks::assemble(&config(URL, ""), dir)
            .unwrap()
            .is_none()
    );
    let server = configured(URL);
    assert!(ConsoleJwks::assemble(&server, dir).unwrap().is_some());
    for algorithms in [vec![], vec!["HS256".into()], vec!["canary".into()]] {
        let mut invalid = server.clone();
        invalid.auth.as_mut().unwrap().oidc[0].algorithms = algorithms;
        assert!(ConsoleJwks::assemble(&invalid, dir).is_err());
    }

    let mut ambiguous = server.clone();
    let registrations = &mut ambiguous.auth.as_mut().unwrap().oidc;
    registrations.push(registrations[0].clone());
    assert!(ConsoleJwks::assemble(&ambiguous, dir).is_err());
    let mut missing = server.clone();
    missing.auth.as_mut().unwrap().oidc.clear();
    assert!(ConsoleJwks::assemble(&missing, dir).is_err());

    let mut bad_ips = server;
    let trust = bad_ips
        .console
        .as_mut()
        .unwrap()
        .jwks_transport
        .as_mut()
        .unwrap();
    trust.allowed_ips.clear();
    assert!(ConsoleJwks::assemble(&bad_ips, dir).is_err());
    // The engine permits HTTP loopback for bearer use, but Console JWKS does not.
    assert!(ConsoleJwks::assemble(&configured("http://127.0.0.1/jwks"), dir).is_err());
}

#[test]
fn assembly_snapshots_only_its_own_ca_and_preparation_does_not_reread_it() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("private-jwks.pem");
    let server = config(
        LITERAL_URL,
        "[console.jwks_transport]\nallowed_ips = ['192.0.2.19']\nca_file = 'private-jwks.pem'",
    );
    let error = ConsoleJwks::assemble(&server, dir.path()).unwrap_err();
    assert!(!format!("{error:?} {error}").contains("private-jwks"));
    std::fs::write(&path, b"not PEM").unwrap();
    assert!(ConsoleJwks::assemble(&server, dir.path()).is_err());
    std::fs::write(&path, TEST_CA).unwrap();
    let assembly = ConsoleJwks::assemble(&server, dir.path()).unwrap().unwrap();
    std::fs::remove_file(&path).unwrap();

    // Literal pin, configured roots, and cache construction complete without a runtime.
    let provider = compatible(LITERAL_URL);
    let mut prepare = pin!(assembly.prepare(&provider));
    let Poll::Ready(Ok(source)) = prepare
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    else {
        panic!("approved literal and previously validated CA must prepare offline");
    };
    assert_eq!(source.cache.uri_for_test().as_str(), LITERAL_URL);
    let mut key = pin!(source.key("kid-canary", Algorithm::ES256));
    assert!(matches!(
        key.as_mut().poll(&mut Context::from_waker(Waker::noop())),
        Poll::Ready(Err(IdTokenError::Rejected))
    ));
}

#[test]
fn borrowing_preserves_the_ca_snapshot_after_failed_preparation() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("private-jwks.pem");
    std::fs::write(&path, TEST_CA).unwrap();
    let server = config(
        LITERAL_URL,
        "[console.jwks_transport]\nallowed_ips = ['192.0.2.19']\nca_file = 'private-jwks.pem'",
    );
    let assembly = ConsoleJwks::assemble(&server, dir.path()).unwrap().unwrap();
    std::fs::remove_file(&path).unwrap();
    let uncached = provider(ISSUER, LITERAL_URL, &["RS256"], false);
    let mut cx = Context::from_waker(Waker::noop());
    assert!(matches!(
        pin!(assembly.prepare_ref(&uncached)).poll(&mut cx),
        Poll::Ready(Err(_))
    ));
    assert!(matches!(
        pin!(assembly.prepare_ref(&compatible(LITERAL_URL))).poll(&mut cx),
        Poll::Ready(Ok(_))
    ));
}

#[test]
fn preparation_rejects_uncached_metadata_and_mismatched_issuer_url_or_algorithms_before_dns() {
    for provider in [
        provider(ISSUER, URL, &["RS256"], false),
        provider("https://issuer.example/other", URL, &["RS256"], true),
        compatible("https://keys.example:8443/jwks/other?view=a%2Fb&rev=2"),
        compatible("https://keys.example:8443/jwks/console?view=a%2Fb&rev=3"),
        provider(ISSUER, URL, &["RS256", "PS256"], true),
    ] {
        let assembly = ConsoleJwks::assemble(&configured(URL), Path::new("unused"))
            .unwrap()
            .unwrap();
        let mut prepare = pin!(assembly.prepare(&provider));
        assert!(matches!(
            prepare
                .as_mut()
                .poll(&mut Context::from_waker(Waker::noop())),
            Poll::Ready(Err(_))
        ));
    }
}

#[tokio::test]
async fn pin_resolves_only_the_exact_jwks_host_port_and_uses_only_jwks_approvals() {
    let assembly = ConsoleJwks::assemble(&configured(URL), Path::new("unused"))
        .unwrap()
        .unwrap();
    let provider = compatible(URL);
    let other_scopes = ["192.0.2.44:11", "192.0.2.45:12"].map(|s| s.parse::<SocketAddr>().unwrap());
    assert!(
        assembly
            .prepare_with(&provider, TEST_BUDGET, async |_, _| Ok(other_scopes))
            .await
            .is_err()
    );
    let source = assembly
        .prepare_with(&provider, TEST_BUDGET, async |host, port| {
            assert_eq!((host, port), ("keys.example", 8443));
            Ok([
                other_scopes[0],
                other_scopes[1],
                "192.0.2.19:13".parse().unwrap(),
            ])
        })
        .await
        .unwrap();
    assert_eq!(source.cache.uri_for_test().as_str(), URL);
}
