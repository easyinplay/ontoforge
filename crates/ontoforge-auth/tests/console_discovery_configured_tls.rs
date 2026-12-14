use std::{env, net::Ipv4Addr, path::PathBuf};

use ontoforge_auth::console_discovery::{
    DiscoveryPolicy, DiscoveryProvider, DiscoveryTransportError, PkceSupport,
    policy_from_server_config,
};
use ontoforge_engine::config::parse_server_config;

fn origin(host: &str) -> String {
    let port: u16 = env::var("ONTOFORGE_DISCOVERY_TLS_PORT")
        .expect("run the console_discovery_tls.py fixture")
        .parse()
        .unwrap();
    format!("https://{host}:{port}")
}

fn config_dir() -> PathBuf {
    PathBuf::from(env::var_os("ONTOFORGE_DISCOVERY_TLS_CONFIG_DIR").unwrap())
}

// The integration binary cannot use cfg(test) root injection in the auth library.
fn configured_policy(issuer: &str, jwks: &str, ca_file: &str) -> DiscoveryPolicy {
    let server = parse_server_config(&format!(
        r"
[[auth.oidc]]
issuer = '{issuer}'
jwks_uri = '{jwks}'
algorithms = ['RS256']
audience = 'synthetic-api'

[console]
issuer = '{issuer}'
client_id = 'synthetic-console'
client_secret_file = 'must-not-be-read.txt'
discovery_allowed_ips = ['127.0.0.1']
discovery_ca_file = '{ca_file}'
"
    ))
    .unwrap();
    policy_from_server_config(&server).unwrap().unwrap()
}

async fn run(host: &str, tenant: &str, ca_file: &str, accepted: bool) {
    let origin = origin(host);
    let issuer = format!("{origin}{tenant}");
    let jwks = format!("{origin}/keys");
    let policy = configured_policy(&issuer, &jwks, ca_file);
    let pin = policy.pin_configured(Ipv4Addr::LOCALHOST.into()).unwrap();
    let transport = pin
        .assemble(&config_dir())
        .expect("valid configured CA bundle");
    let result = transport.fetch().await;

    if accepted {
        let admitted = result.unwrap();
        assert_eq!(admitted.issuer(), issuer);
        assert_eq!(admitted.jwks_uri().as_str(), jwks);
    } else {
        let error = result.expect_err("unexpectedly admitted metadata");
        assert_eq!(error.to_string(), DiscoveryTransportError.to_string());
        assert!(std::error::Error::source(&error).is_none());
    }
}

#[tokio::test]
#[ignore = "manual loopback TLS: run console_discovery_tls.py"]
async fn configured_ca_admits_matching_name_and_root() {
    run("discovery.example", "/tenant", "ca.pem", true).await;
}

#[tokio::test]
#[ignore = "manual loopback TLS: run console_discovery_tls.py"]
async fn configured_ca_rejects_independent_root() {
    run("discovery.example", "/tenant", "wrong-ca.pem", false).await;
}

#[tokio::test]
#[ignore = "manual loopback TLS: run console_discovery_tls.py"]
async fn configured_ca_rejects_wrong_name() {
    run("wrong-name.example", "/tenant", "ca.pem", false).await;
}

#[tokio::test]
#[ignore = "manual loopback TLS: run console_discovery_tls.py"]
async fn configured_ca_rejects_same_origin_redirect() {
    run("discovery.example", "/tenant", "ca.pem", false).await;
}

#[tokio::test]
#[ignore = "manual loopback TLS: run console_discovery_tls.py"]
async fn configured_ca_admits_redirect_destination_directly() {
    run("discovery.example", "/redirect-target", "ca.pem", true).await;
}

fn provider(origin: &str, ca_file: &str) -> DiscoveryProvider {
    let policy = configured_policy(
        &format!("{origin}/tenant"),
        &format!("{origin}/keys"),
        ca_file,
    );
    DiscoveryProvider::new(policy, &config_dir()).unwrap()
}

#[tokio::test]
#[ignore = "manual loopback TLS: run console_discovery_tls.py"]
async fn provider_admits_configured_ca_for_literal_ip() {
    let origin = origin("127.0.0.1");
    let provider = provider(&origin, "ca.pem");
    let admitted = provider.metadata().await.unwrap();

    assert_eq!(admitted.issuer(), format!("{origin}/tenant"));
    assert_eq!(
        admitted.authorization_endpoint().as_str(),
        format!("{origin}/authorize")
    );
    assert_eq!(
        admitted.token_endpoint().as_str(),
        format!("{origin}/token")
    );
    assert_eq!(admitted.jwks_uri().as_str(), format!("{origin}/keys"));
    assert_eq!(admitted.pkce_support(), PkceSupport::Advertised);
}

#[tokio::test]
#[ignore = "manual loopback TLS: run console_discovery_tls.py"]
async fn provider_reuses_metadata_without_reconnecting() {
    let origin = origin("127.0.0.1");
    let provider = provider(&origin, "ca.pem");
    let first = provider.metadata().await.unwrap();
    let second = provider.metadata().await.unwrap();

    assert!(std::ptr::eq(first, second));
}

#[tokio::test]
#[ignore = "manual loopback TLS: run console_discovery_tls.py"]
async fn provider_rejects_unrelated_ca_before_http() {
    let origin = origin("127.0.0.1");
    let provider = provider(&origin, "wrong-ca.pem");
    let error = provider.metadata().await.unwrap_err();

    assert_eq!(error.to_string(), "console discovery transport rejected");
    assert!(std::error::Error::source(&error).is_none());
}

#[tokio::test]
#[ignore = "manual loopback TLS: run console_discovery_tls.py"]
async fn provider_retains_startup_ca_across_first_use_and_retry() {
    let origin = origin("127.0.0.1");
    let dir = config_dir();
    let file = "snapshot-ca.pem";
    let path = dir.join(file);
    std::fs::copy(dir.join("ca.pem"), &path).unwrap();
    let provider = provider(&origin, file);

    // The fixture replies 503 to the first request. The original root must
    // still authenticate TLS even though the configured file now differs.
    std::fs::copy(dir.join("wrong-ca.pem"), &path).unwrap();
    let error = provider.metadata().await.unwrap_err();
    assert_eq!(error.to_string(), "console discovery transport rejected");
    assert!(std::error::Error::source(&error).is_none());

    // After the file is gone, a second call must still reach the fixture.
    std::fs::remove_file(&path).unwrap();
    let first = provider.metadata().await.unwrap();
    assert_eq!(first.issuer(), format!("{origin}/tenant"));
    assert!(std::ptr::eq(first, provider.metadata().await.unwrap()));
}
