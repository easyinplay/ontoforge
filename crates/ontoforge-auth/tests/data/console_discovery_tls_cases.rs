use std::{env, fs, net::Ipv4Addr};

use jsonwebtoken::Algorithm;
use reqwest::Certificate;

use super::{DiscoveryPolicy, DiscoveryTransportError};
use crate::console_discovery::ClientAuthMethod;

async fn run(host: &str, tenant: &str, trust_fixture: bool, accepted: bool) {
    let port: u16 = env::var("ONTOFORGE_DISCOVERY_TLS_PORT")
        .expect("run the console_discovery_tls.py fixture")
        .parse()
        .unwrap();
    let origin = format!("https://{host}:{port}");
    let issuer = format!("{origin}{tenant}");
    let policy = DiscoveryPolicy::new(
        &issuer,
        &format!("{origin}/keys"),
        &[],
        &[Algorithm::RS256],
        ClientAuthMethod::Basic,
        false,
    )
    .unwrap();
    let loopback = Ipv4Addr::LOCALHOST.into();
    let mut pinned = policy.pin(loopback, &[loopback]).unwrap();
    if trust_fixture {
        let pem = fs::read(env::var_os("ONTOFORGE_DISCOVERY_TLS_CA").unwrap()).unwrap();
        pinned.fixture_root = Some(Certificate::from_pem(&pem).unwrap());
    }
    let result = pinned.fetch().await;
    if accepted {
        assert_eq!(result.unwrap().issuer(), issuer);
    } else {
        let Err(error) = result else {
            panic!("unexpectedly admitted metadata");
        };
        assert_eq!(error.to_string(), DiscoveryTransportError.to_string());
    }
}

#[tokio::test]
#[ignore = "manual loopback TLS: run console_discovery_tls.py"]
async fn admits_matching_name_and_root() {
    run("discovery.example", "/tenant", true, true).await;
}

#[tokio::test]
#[ignore = "manual loopback TLS: run console_discovery_tls.py"]
async fn rejects_wrong_name() {
    run("wrong-name.example", "/tenant", true, false).await;
}

#[tokio::test]
#[ignore = "manual loopback TLS: run console_discovery_tls.py"]
async fn rejects_unknown_root() {
    run("discovery.example", "/tenant", false, false).await;
}

#[tokio::test]
#[ignore = "manual loopback TLS: run console_discovery_tls.py"]
async fn rejects_same_origin_redirect() {
    run("discovery.example", "/tenant", true, false).await;
}

#[tokio::test]
#[ignore = "manual loopback TLS: run console_discovery_tls.py"]
async fn admits_redirect_destination_directly() {
    run("discovery.example", "/redirect-target", true, true).await;
}
