#![allow(
    clippy::manual_assert_eq,
    reason = "Boolean assertions must not print credential-bearing request parts"
)]

use std::{
    future::pending,
    net::{IpAddr, SocketAddr},
    path::Path,
    pin::pin,
    task::{Context, Poll, Waker},
    time::{Duration, Instant},
};

use jsonwebtoken::Algorithm;
use ontoforge_engine::config::parse_server_config;
use reqwest::{
    Method, StatusCode,
    header::{AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderValue},
};
use secrecy::SecretString;

use super::*;
use crate::{
    console_discovery::{ClientAuthMethod, DiscoveryPolicy, build_token_request},
    pending_login::PendingLoginFlow,
};

const ORIGIN: &str = "https://token-private.example:8443";
const ENDPOINT: &str = "https://token-private.example:8443/token?tenant=private-query";
const ISSUER: &str = "https://discovery-private.example/realm";
const JWKS: &str = "https://discovery-private.example/jwks";
const BUDGET: Duration = Duration::from_millis(20);

fn policy(origin: &str, approvals: &str, ca_file: Option<&str>) -> TokenTransportPolicy {
    let ca = ca_file.map_or_else(String::new, |file| format!("ca_file = '{file}'"));
    let config = parse_server_config(&format!(
        "[console]\nissuer = '{ISSUER}'\nclient_id = 'fixture'\n\
         client_secret_file = 'absent-client'\ndiscovery_allowed_ips = ['192.0.2.199']\n\
         discovery_ca_file = 'absent-discovery-root'\n\
         [console.token_transport]\norigin = '{origin}'\nallowed_ips = {approvals}\n{ca}"
    ))
    .unwrap();
    token_transport_policy_from_server_config(&config)
        .unwrap()
        .unwrap()
}

fn discovery(origin: &str) -> DiscoveryPolicy {
    DiscoveryPolicy::new(
        ISSUER,
        JWKS,
        &[origin],
        &[Algorithm::RS256],
        ClientAuthMethod::Basic,
        false,
    )
    .unwrap()
}

fn fixture(origin: &str, endpoint: &str) -> AdmittedMetadata {
    let doc = serde_json::json!({
        "issuer": ISSUER,
        "jwks_uri": JWKS,
        "authorization_endpoint": "https://discovery-private.example/authorize",
        "token_endpoint": endpoint,
        "response_types_supported": ["code"],
        "subject_types_supported": ["public"],
        "id_token_signing_alg_values_supported": ["RS256"],
        "code_challenge_methods_supported": ["S256"]
    });
    discovery(origin).admit(doc.to_string().as_bytes()).unwrap()
}

fn token_request(metadata: &AdmittedMetadata) -> TokenRequest {
    let flow = PendingLoginFlow::new(Duration::from_secs(60), 1, &["/admin"]).unwrap();
    let now = Instant::now();
    let start = flow.begin_at("/admin", now).unwrap();
    let login = flow
        .consume_at(start.expose_state(), start.expose_pre_login_cookie(), now)
        .unwrap();
    build_token_request(
        metadata,
        &login,
        "private-code",
        "private-client",
        "https://console-private.example/callback",
        &SecretString::from("private-client-secret"),
    )
    .unwrap()
}

fn assert_static(error: TokenTransportError) {
    assert_eq!(error.to_string(), "console token transport rejected");
    assert_eq!(format!("{error:?}"), "TokenTransportError");
    assert!(std::error::Error::source(&error).is_none());
}

#[test]
fn prepare_requires_cached_provider_metadata_and_does_not_start_discovery() {
    let policy = policy(ORIGIN, "['192.0.2.19']", None);
    let provider = DiscoveryProvider::new(discovery(ORIGIN), Path::new(".")).unwrap();
    // No Tokio runtime: neither discovery nor token DNS may start.
    let mut prepare = pin!(policy.prepare(&provider, Path::new(".")));
    let Poll::Ready(Err(error)) = prepare
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    else {
        panic!("unavailable authenticated metadata must reject immediately");
    };
    assert_static(error);
}

#[tokio::test]
async fn resolves_only_bound_domain_and_effective_port_in_operator_order() {
    let policy = policy(
        ORIGIN,
        "['::ffff:0.0.0.0', '2001:db8::19', '192.0.2.19']",
        None,
    );
    let metadata = fixture(ORIGIN, ENDPOINT);
    let target = policy.bind(&metadata).unwrap();
    let ip = |s: &str| s.parse::<IpAddr>().unwrap();
    let (first, second) = (ip("2001:db8::19"), ip("192.0.2.19"));
    let selected = target
        .resolve_with(BUDGET, async |host, port| {
            assert_eq!((host, port), ("token-private.example", 8443));
            let answers = [second, ip("192.0.2.199"), ip("::ffff:0.0.0.0"), first];
            Ok(answers.map(|ip| SocketAddr::new(ip, 1)))
        })
        .await
        .unwrap();
    assert_eq!(selected, SocketAddr::new(first, 8443));
    for answer in ["192.0.2.199", "::ffff:192.0.2.19", "::ffff:0.0.0.0"] {
        assert_static(
            target
                .resolve_with(BUDGET, async |_, port| {
                    Ok([SocketAddr::new(ip(answer), port)])
                })
                .await
                .unwrap_err(),
        );
    }
}

#[tokio::test]
async fn lookup_timeout_and_failure_are_bounded_and_redacted() {
    let policy = policy(ORIGIN, "['192.0.2.19']", None);
    let metadata = fixture(ORIGIN, ENDPOINT);
    let target = policy.bind(&metadata).unwrap();
    let timed = target.resolve_with(BUDGET, async |_, _| {
        pending::<std::io::Result<[SocketAddr; 0]>>().await
    });
    let failed = target.resolve_with(BUDGET, async |_, _| {
        Err::<[SocketAddr; 0], _>(std::io::Error::other("private-dns"))
    });
    assert_static(
        tokio::time::timeout(Duration::from_secs(1), timed)
            .await
            .unwrap()
            .unwrap_err(),
    );
    assert_static(failed.await.unwrap_err());
}

#[tokio::test]
async fn literal_bypasses_dns_and_requires_exact_safe_approval() {
    for (origin, approvals, expected) in [
        (
            "https://[2001:db8::19]",
            "['2001:db8::19']",
            Some("[2001:db8::19]:443"),
        ),
        ("https://192.0.2.19", "['::ffff:192.0.2.19']", None),
        (
            "https://[::ffff:255.255.255.255]",
            "['::ffff:255.255.255.255']",
            None,
        ),
        ("https://224.0.0.1", "['224.0.0.1']", None),
    ] {
        let policy = policy(origin, approvals, None);
        let metadata = fixture(origin, &format!("{origin}/token"));
        let target = policy.bind(&metadata).unwrap();
        let pin = target
            .resolve_with::<[SocketAddr; 0], _, _>(BUDGET, async |_, _| panic!("DNS not allowed"))
            .await;
        match expected {
            Some(expected) => assert_eq!(pin.unwrap(), expected.parse().unwrap()),
            None => assert_static(pin.unwrap_err()),
        }
    }
}

#[test]
fn token_root_snapshot_is_exclusive_and_validated_offline() {
    let dir = tempfile::tempdir().unwrap();
    let policy = policy(ORIGIN, "['192.0.2.19']", Some("token-root.pem"));
    let metadata = fixture(ORIGIN, ENDPOINT);
    let target = policy.bind(&metadata).unwrap();
    let path = dir.path().join("token-root.pem");
    assert_static(target.load_roots(dir.path()).unwrap_err());
    for invalid in [
        &b"private malformed root"[..],
        &b"-----BEGIN CERTIFICATE-----\nMAA=\n-----END CERTIFICATE-----\n"[..],
        &vec![b' '; 1024 * 1024 + 1],
    ] {
        std::fs::write(&path, invalid).unwrap();
        assert_static(target.load_roots(dir.path()).unwrap_err());
    }
    std::fs::write(
        &path,
        include_bytes!("../../../tests/data/console_discovery_test_ca.pem"),
    )
    .unwrap();
    let roots = target.load_roots(dir.path()).unwrap().unwrap();
    assert_eq!(roots.len(), 1);
    std::fs::remove_file(path).unwrap();
    let transport = target
        .assemble("192.0.2.19:8443".parse().unwrap(), Some(&roots))
        .unwrap();
    assert_eq!(format!("{transport:?}"), "TokenTransport { .. }");
}

#[test]
fn preparation_reuses_a_configured_root_snapshot_even_after_file_removal() {
    let dir = tempfile::tempdir().unwrap();
    let origin = "https://192.0.2.19:8443";
    let make_policy = || policy(origin, "['192.0.2.19']", Some("token-root.pem"));
    let path = dir.path().join("token-root.pem");
    std::fs::write(
        &path,
        include_bytes!("../../../tests/data/console_discovery_test_ca.pem"),
    )
    .unwrap();
    let snapshotted = make_policy().snapshot_roots(dir.path()).unwrap();
    std::fs::remove_file(path).unwrap();

    let provider = DiscoveryProvider::new(discovery(origin), dir.path()).unwrap();
    provider.cache_metadata_for_test(fixture(origin, &format!("{origin}/token")));
    let mut cx = Context::from_waker(Waker::noop());
    assert!(matches!(
        pin!(make_policy().prepare(&provider, dir.path())).poll(&mut cx),
        Poll::Ready(Err(_))
    ));
    assert!(matches!(
        pin!(snapshotted.prepare(&provider, dir.path())).poll(&mut cx),
        Poll::Ready(Ok(_))
    ));
}

#[test]
fn checks_exact_url_and_builds_one_post_without_sending() {
    let policy = policy(ORIGIN, "['192.0.2.19']", None);
    let metadata = fixture(ORIGIN, ENDPOINT);
    let target = policy.bind(&metadata).unwrap();
    let transport = target
        .assemble("192.0.2.19:8443".parse().unwrap(), None)
        .unwrap();
    for endpoint in [
        format!("{ORIGIN}/other?tenant=private-query"),
        format!("{ORIGIN}/token?tenant=other"),
        format!("{ORIGIN}/token?tenant=private%2Dquery"),
        format!("{ORIGIN}/token"),
    ] {
        let mismatched = fixture(ORIGIN, &endpoint);
        assert_static(
            transport
                .build_request(&token_request(&mismatched))
                .unwrap_err(),
        );
    }
    let matching = token_request(&metadata);
    let form = matching.expose_body().to_owned();
    let request = transport.build_request(&matching).unwrap();
    assert_eq!(request.method(), Method::POST);
    assert_eq!(request.url().as_str(), ENDPOINT);
    assert_eq!(
        request.headers()[CONTENT_TYPE],
        "application/x-www-form-urlencoded"
    );
    assert!(request.headers()[AUTHORIZATION].is_sensitive());
    assert!(request.body().unwrap().as_bytes().unwrap() == form.as_bytes());
}

#[test]
fn accepts_exact_64_kib_of_opaque_bytes_and_rejects_bad_headers_or_overflow() {
    let mut headers = HeaderMap::new();
    let head = TokenResponse::new;
    assert_static(head(StatusCode::OK, &headers, None).unwrap_err());
    headers.insert(
        CONTENT_TYPE,
        HeaderValue::from_static("application/json; charset=UTF-8"),
    );
    for status in [
        StatusCode::CREATED,
        StatusCode::FOUND,
        StatusCode::UNAUTHORIZED,
    ] {
        assert_static(head(status, &headers, None).unwrap_err());
    }
    assert_static(head(StatusCode::OK, &headers, Some(65_537)).unwrap_err());
    for length in [None, Some(1), Some(65_536)] {
        let mut response = head(StatusCode::OK, &headers, length).unwrap();
        response.push(b"not parsed \xff").unwrap();
        response.push(&vec![b'x'; 65_536 - 12]).unwrap();
        assert_eq!(response.0.expose_secret().len(), 65_536);
        assert_eq!(format!("{response:#?}"), "TokenResponse([redacted])");
        assert_static(response.push(b"!").unwrap_err());
    }
    headers.append(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    assert_static(head(StatusCode::OK, &headers, None).unwrap_err());
    headers.insert(
        CONTENT_TYPE,
        HeaderValue::from_static("application/json, text/html"),
    );
    assert_static(head(StatusCode::OK, &headers, None).unwrap_err());
}
