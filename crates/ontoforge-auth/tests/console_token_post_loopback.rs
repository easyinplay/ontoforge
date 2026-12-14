//! Manual IPv4 TLS acceptance; run `python crates/ontoforge-auth/tests/data/console_token_post_loopback.py`.

use std::{
    env,
    path::PathBuf,
    time::{Duration, Instant},
};

use ontoforge_auth::{
    console_discovery::{
        DiscoveryProvider, build_token_request, policy_from_server_config,
        token_transport_policy_from_server_config,
    },
    pending_login::PendingLoginFlow,
};
use ontoforge_engine::config::parse_server_config;
use secrecy::SecretString;

const CLIENT: &str = "fixture client+id";
const SECRET: &str = "fixture secret&=";
const CODE: &str = "fixture code+&";
const RETURN_PATH: &str = "/admin";
const TOKEN_PATH: &str = "/token?hint=a%2bb";

#[derive(Clone, Copy)]
enum Case {
    Basic,
    Post,
    NoTokenApproval,
    WrongTokenIp,
    DiscoveryRoot,
    Redirect,
}

fn origin(port_var: &str) -> String {
    let port = env::var(port_var)
        .expect("run the console_token_post_loopback.py fixture")
        .parse::<u16>()
        .expect("fixture port must be numeric");
    assert!(port != 0, "fixture must pass a bound port");
    format!("https://127.0.0.1:{port}")
}

fn fixture_config(case: Case, discovery: &str, token: &str) -> String {
    let method = if matches!(case, Case::Post) {
        "client_secret_post"
    } else {
        "client_secret_basic"
    };
    let token_registration = if matches!(case, Case::NoTokenApproval) {
        String::new()
    } else {
        let ip = if matches!(case, Case::WrongTokenIp) {
            "127.0.0.2" // A nonmatching allowlist entry, never a destination.
        } else {
            "127.0.0.1"
        };
        let ca = if matches!(case, Case::DiscoveryRoot) {
            "discovery/ca.pem"
        } else {
            "token/ca.pem"
        };
        format!(
            "[console.token_transport]\norigin = '{token}'\n\
             allowed_ips = ['{ip}']\nca_file = '{ca}'\n"
        )
    };
    format!(
        r"
[[auth.oidc]]
issuer = '{discovery}/tenant'
jwks_uri = '{discovery}/keys'
algorithms = ['RS256']
audience = 'synthetic-api'

[console]
issuer = '{discovery}/tenant'
client_id = '{CLIENT}'
client_secret_file = 'intentionally-absent'
client_auth_method = '{method}'
discovery_allowed_ips = ['127.0.0.1']
discovery_ca_file = 'discovery/ca.pem'
extra_endpoint_origins = ['{token}']
{token_registration}
"
    )
}

async fn run(case: Case) {
    let discovery = origin("ONTOFORGE_TOKEN_FIXTURE_DISCOVERY_PORT");
    let token = origin("ONTOFORGE_TOKEN_FIXTURE_TOKEN_PORT");
    assert_ne!(discovery, token, "fixture origins must be distinct");
    let directory = PathBuf::from(
        env::var_os("ONTOFORGE_TOKEN_FIXTURE_CA_DIR").expect("fixture must pass a CA directory"),
    );
    let server = parse_server_config(&fixture_config(case, &discovery, &token))
        .expect("valid synthetic configuration");
    let policy = policy_from_server_config(&server).unwrap().unwrap();
    let provider = DiscoveryProvider::new(policy, &directory).unwrap();
    let metadata = provider.metadata().await.expect("authenticated Discovery");
    assert_eq!(
        metadata.token_endpoint().as_str(),
        format!("{token}{TOKEN_PATH}")
    );

    let policy = token_transport_policy_from_server_config(&server).unwrap();
    if matches!(case, Case::NoTokenApproval) {
        assert!(
            policy.is_none(),
            "Discovery approval must not become token approval"
        );
        return;
    }
    let transport = policy.unwrap().prepare(&provider, &directory).await;
    if matches!(case, Case::WrongTokenIp) {
        assert!(
            transport.is_err(),
            "unapproved literal token IP must fail preparation"
        );
        return;
    }
    let transport = transport.expect("pin and assemble configured token transport");

    let flow = PendingLoginFlow::new(Duration::from_secs(60), 1, &[RETURN_PATH]).unwrap();
    let now = Instant::now();
    let attempt = flow.begin_at(RETURN_PATH, now).unwrap();
    let login = flow
        .consume_at(
            attempt.expose_state(),
            attempt.expose_pre_login_cookie(),
            now,
        )
        .unwrap();
    let request = build_token_request(
        metadata,
        &login,
        CODE,
        &server.console.as_ref().unwrap().client_id,
        &format!("{discovery}/callback"),
        &SecretString::from(SECRET),
    )
    .expect("assemble synthetic exchange");

    let response = transport.send(request).await;
    if matches!(case, Case::DiscoveryRoot | Case::Redirect) {
        assert!(
            response.is_err(),
            "token HTTPS transport must reject this case"
        );
        return;
    }
    let unverified = response
        .expect("deliver one POST and receive bounded JSON")
        .admit()
        .expect("admit the response envelope only");
    assert!(
        unverified.expose_for_verification() == "synthetic-not-a-jwt",
        "unexpected unverified fixture value"
    );
}

#[tokio::test]
#[ignore = "manual loopback TLS: run console_token_post_loopback.py"]
async fn basic_one_post() {
    run(Case::Basic).await;
}

#[tokio::test]
#[ignore = "manual loopback TLS: run console_token_post_loopback.py"]
async fn form_one_post() {
    run(Case::Post).await;
}

#[tokio::test]
#[ignore = "manual loopback TLS: run console_token_post_loopback.py"]
async fn no_token_approval_no_connection() {
    run(Case::NoTokenApproval).await;
}

#[tokio::test]
#[ignore = "manual loopback TLS: run console_token_post_loopback.py"]
async fn wrong_token_ip_no_connection() {
    run(Case::WrongTokenIp).await;
}

#[tokio::test]
#[ignore = "manual loopback TLS: run console_token_post_loopback.py"]
async fn discovery_root_rejected_before_token_http() {
    run(Case::DiscoveryRoot).await;
}

#[tokio::test]
#[ignore = "manual loopback TLS: run console_token_post_loopback.py"]
async fn redirect_no_destination_connection() {
    run(Case::Redirect).await;
}
