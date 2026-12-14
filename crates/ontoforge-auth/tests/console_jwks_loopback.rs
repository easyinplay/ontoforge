//! Manual IPv4 TLS acceptance: `python crates/ontoforge-auth/tests/data/console_jwks_loopback.py`.

use std::{
    env, fs,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use jsonwebtoken::{Algorithm, EncodingKey, Header, encode, jwk::Jwk};
use ontoforge_auth::{
    console_discovery::{ConsoleJwks, DiscoveryProvider, policy_from_server_config},
    console_id_token::{
        ConsoleIdTokenValidator, IdTokenError, policy_from_server_config as id_token_policy,
    },
    pending_login::{ConsumedLogin, PendingLoginFlow},
};
use ontoforge_engine::config::parse_server_config;
use serde_json::{Value, json};

const CLIENT: &str = "synthetic-console";
const RETURN_PATH: &str = "/admin";
const JWKS_PATH: &str = "/tenant/keys?view=a%2Fb&rev=2";
const FIRST: &str = "first";
const SUCCESSOR: &str = "successor";

#[derive(Clone, Copy)]
enum Case {
    Rotation,
    DiscoveryRootForJwks,
    JwksRootForDiscovery,
    UnapprovedIp,
}

fn origin(variable: &str) -> String {
    let port = env::var(variable)
        .expect("run the console_jwks_loopback.py fixture")
        .parse::<u16>()
        .expect("fixture port must be numeric");
    assert!(port != 0, "fixture must pass a bound port");
    format!("https://127.0.0.1:{port}")
}

fn fixture_config(case: Case, issuer: &str, jwks_uri: &str) -> String {
    let discovery_ca = if matches!(case, Case::JwksRootForDiscovery) {
        "jwks/ca.pem"
    } else {
        "discovery/ca.pem"
    };
    let jwks_ca = if matches!(case, Case::DiscoveryRootForJwks) {
        "discovery/ca.pem"
    } else {
        "jwks/ca.pem"
    };
    let approved = if matches!(case, Case::UnapprovedIp) {
        "127.0.0.2" // Allowlist negative control, never a destination.
    } else {
        "127.0.0.1"
    };
    format!(
        r"
[[auth.oidc]]
issuer = '{issuer}'
jwks_uri = '{jwks_uri}'
algorithms = ['RS256']
audience = 'synthetic-api'

[console]
issuer = '{issuer}'
client_id = '{CLIENT}'
client_secret_file = 'intentionally-absent'
discovery_allowed_ips = ['127.0.0.1']
discovery_ca_file = '{discovery_ca}'

[console.jwks_transport]
allowed_ips = ['{approved}']
ca_file = '{jwks_ca}'
"
    )
}

fn signing_key(directory: &Path, kid: &str) -> EncodingKey {
    let pem = fs::read(directory.join(format!("{kid}.key"))).expect("temporary signing PEM");
    let encoding = EncodingKey::from_rsa_pem(&pem).expect("fixture RSA key");
    let mut jwk = Jwk::from_encoding_key(&encoding, Algorithm::RS256).expect("fixture public JWK");
    jwk.common.key_id = Some(kid.into());
    fs::write(
        directory.join(format!("{kid}.json")),
        json!({"keys": [jwk]}).to_string(),
    )
    .expect("write temporary public JWKS");
    encoding
}

fn sign(encoding: &EncodingKey, kid: &str, claims: &Value) -> String {
    let mut header = Header::new(Algorithm::RS256);
    header.kid = Some(kid.into());
    encode(&header, claims, encoding).expect("sign synthetic token")
}

fn login_and_claims(issuer: &str) -> (ConsumedLogin, Value) {
    let flow = PendingLoginFlow::new(Duration::from_secs(60), 1, &[RETURN_PATH]).unwrap();
    let at = Instant::now();
    let attempt = flow.begin_at(RETURN_PATH, at).unwrap();
    let login = flow
        .consume_at(
            attempt.expose_state(),
            attempt.expose_pre_login_cookie(),
            at,
        )
        .unwrap();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let claims = json!({
        "iss": issuer, "sub": "synthetic-subject", "aud": CLIENT,
        "nonce": login.expose_nonce(), "iat": now, "exp": now + 120
    });
    (login, claims)
}

async fn run(case: Case) {
    let discovery = origin("ONTOFORGE_JWKS_FIXTURE_DISCOVERY_PORT");
    let jwks = origin("ONTOFORGE_JWKS_FIXTURE_KEYS_PORT");
    assert!(discovery != jwks, "fixture origins must be distinct");
    let issuer = format!("{discovery}/tenant");
    let jwks_uri = format!("{jwks}{JWKS_PATH}");
    let directory = PathBuf::from(
        env::var_os("ONTOFORGE_JWKS_FIXTURE_DIR").expect("fixture must pass a temporary directory"),
    );
    let server = parse_server_config(&fixture_config(case, &issuer, &jwks_uri))
        .expect("valid synthetic configuration");
    let provider = DiscoveryProvider::new(
        policy_from_server_config(&server).unwrap().unwrap(),
        &directory,
    )
    .expect("assemble Discovery");
    let source = ConsoleJwks::assemble(&server, &directory)
        .expect("assemble independent JWKS trust")
        .expect("configured JWKS");
    let metadata = provider.metadata().await;
    if matches!(case, Case::JwksRootForDiscovery) {
        assert!(metadata.is_err(), "Discovery must reject the JWKS root");
        assert!(
            source.prepare(&provider).await.is_err(),
            "no admitted Discovery"
        );
        return;
    }
    let metadata = metadata.expect("authenticate Discovery");
    assert!(
        metadata.jwks_uri().as_str() == jwks_uri,
        "configured JWKS URL must be preserved"
    );
    let keys = source.prepare(&provider).await;
    if matches!(case, Case::UnapprovedIp) {
        assert!(
            keys.is_err(),
            "unapproved literal JWKS IP must fail preparation"
        );
        return;
    }
    let validator = ConsoleIdTokenValidator::new(
        id_token_policy(&server, metadata).unwrap().unwrap(),
        keys.expect("prepare a single lazy pinned cache"),
    )
    .expect("assemble ID-token validator");
    let first_key = signing_key(&directory, FIRST);
    let (login, claims) = login_and_claims(&issuer);
    let first_token = sign(&first_key, FIRST, &claims);
    let first = validator.validate(&first_token, &login).await;
    if matches!(case, Case::DiscoveryRootForJwks) {
        assert!(
            matches!(first, Err(IdTokenError::Unavailable)),
            "JWKS TLS failure"
        );
        return;
    }
    assert!(first.is_ok(), "first signed ID token must verify");

    let successor_key = signing_key(&directory, SUCCESSOR);
    let bad_signature = sign(&successor_key, FIRST, &claims);
    assert!(
        matches!(
            validator.validate(&bad_signature, &login).await,
            Err(IdTokenError::Rejected)
        ),
        "same kid with a different signature must be rejected"
    );
    let successor = sign(&successor_key, SUCCESSOR, &claims);
    assert!(
        matches!(
            validator.validate(&successor, &login).await,
            Err(IdTokenError::Rejected)
        ),
        "new kid must not bypass the production refresh throttle"
    );
    // Real time, one validator/source/cache, no policy or clock override.
    tokio::time::sleep(Duration::from_secs(31)).await;
    assert!(
        validator.validate(&successor, &login).await.is_ok(),
        "the same successor token must verify after a real refresh"
    );
    println!(
        "verification: first_ok=1 bad_signature_rejected=1 early_successor_rejected=1 successor_ok=1"
    );
}

#[tokio::test]
#[ignore = "manual loopback TLS: run console_jwks_loopback.py"]
async fn same_url_same_cache_rotation() {
    run(Case::Rotation).await;
}

#[tokio::test]
#[ignore = "manual loopback TLS: run console_jwks_loopback.py"]
async fn discovery_root_rejected_by_jwks_before_http() {
    run(Case::DiscoveryRootForJwks).await;
}

#[tokio::test]
#[ignore = "manual loopback TLS: run console_jwks_loopback.py"]
async fn jwks_root_rejected_by_discovery_before_http() {
    run(Case::JwksRootForDiscovery).await;
}

#[tokio::test]
#[ignore = "manual loopback TLS: run console_jwks_loopback.py"]
async fn unapproved_jwks_ip_rejected_before_tcp() {
    run(Case::UnapprovedIp).await;
}
