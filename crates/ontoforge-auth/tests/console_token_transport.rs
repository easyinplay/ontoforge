use jsonwebtoken::Algorithm;
use ontoforge_auth::console_discovery::{
    AdmittedMetadata, ClientAuthMethod, DiscoveryPolicy, TokenTransportPolicyError,
    token_transport_policy_from_server_config,
};
use ontoforge_engine::config::{ServerConfig, parse_server_config};
use serde_json::json;

const ISSUER: &str = "https://issuer-canary.example/realm";
const JWKS: &str = "https://issuer-canary.example/jwks";
const CONSOLE: &str = "\
[console]
issuer = 'https://issuer-canary.example/realm'
client_id = 'client-canary'
client_secret_file = 'absent/credential-canary'
discovery_allowed_ips = ['192.0.2.44']
discovery_ca_file = 'absent/discovery-ca-canary.pem'
extra_endpoint_origins = ['https://token-canary.example:8443']
";

fn config(origin: &str, fields: &str) -> ServerConfig {
    parse_server_config(&format!(
        "{CONSOLE}[console.token_transport]\norigin = '{origin}'\n\
         allowed_ips = ['192.0.2.19', '2001:db8::19']\n{fields}"
    ))
    .unwrap()
}

fn discovery(extra: &[&str]) -> DiscoveryPolicy {
    DiscoveryPolicy::new(
        ISSUER,
        JWKS,
        extra,
        &[Algorithm::RS256],
        ClientAuthMethod::Basic,
        false,
    )
    .unwrap()
}

fn document(endpoint: &str) -> Vec<u8> {
    serde_json::to_vec(&json!({
        "issuer": ISSUER,
        "jwks_uri": JWKS,
        "authorization_endpoint": "https://issuer-canary.example/authorize",
        "token_endpoint": endpoint,
        "response_types_supported": ["code"],
        "subject_types_supported": ["public"],
        "id_token_signing_alg_values_supported": ["RS256"],
        "code_challenge_methods_supported": ["S256"],
    }))
    .unwrap()
}

fn admitted(endpoint: &str, extra: &[&str]) -> AdmittedMetadata {
    discovery(extra).admit(&document(endpoint)).unwrap()
}

fn assert_static(error: TokenTransportPolicyError) {
    assert_eq!(error.to_string(), "console token transport policy rejected");
    assert_eq!(format!("{error:?}"), "TokenTransportPolicyError");
    assert!(std::error::Error::source(&error).is_none());
}

#[test]
fn missing_policy_never_inherits_discovery_or_bearer_trust() {
    let without_console = parse_server_config("").unwrap();
    let without_token = parse_server_config(&format!(
        "[[auth.oidc]]\nissuer = '{ISSUER}'\njwks_uri = '{JWKS}'\n\
         algorithms = ['RS256']\naudience = 'bearer-canary'\n{CONSOLE}"
    ))
    .unwrap();
    for server in [without_console, without_token] {
        assert!(
            token_transport_policy_from_server_config(&server)
                .unwrap()
                .is_none()
        );
    }

    let server = config("HTTPS://ISSUER-CANARY.EXAMPLE:443/", "");
    let policy = token_transport_policy_from_server_config(&server)
        .unwrap()
        .unwrap();
    let metadata = admitted("https://issuer-canary.example/token?query-canary=yes", &[]);
    let target = policy.bind(&metadata).unwrap();
    assert_eq!(target.endpoint(), metadata.token_endpoint());
    assert_eq!(target.endpoint().query(), Some("query-canary=yes"));
    assert_eq!(target.ca_file(), None);
    assert!(target.allows_ip("192.0.2.19".parse().unwrap()));
    assert!(target.allows_ip("2001:db8::19".parse().unwrap()));
    assert!(!target.allows_ip("192.0.2.44".parse().unwrap()));
    assert!(!target.allows_ip("192.0.2.20".parse().unwrap()));
    assert!(!target.allows_ip("::ffff:192.0.2.19".parse().unwrap()));
    assert!(!target.allows_ip("2001:db8::20".parse().unwrap()));
}

#[test]
fn only_admitted_token_endpoint_binds_and_origin_includes_effective_port() {
    let origin = "https://token-canary.example:8443";
    let endpoint = "https://token-canary.example:8443/token?token-query-canary=yes";
    let server = config(origin, "ca_file = 'absent/token-ca-canary.pem'");
    let policy = token_transport_policy_from_server_config(&server)
        .unwrap()
        .unwrap();
    // The token policy cannot extend discovery endpoint admission.
    assert!(discovery(&[]).admit(&document(endpoint)).is_err());
    let metadata = admitted(endpoint, &[origin]);
    let target = policy.bind(&metadata).unwrap();
    assert_eq!(target.endpoint().as_str(), endpoint);
    assert_eq!(target.ca_file(), Some("absent/token-ca-canary.pem"));

    for origin in [
        "https://issuer-canary.example",
        "https://token-canary.example",
        "https://token-canary.example:8444",
        "https://other-canary.example:8443",
    ] {
        let server = config(origin, "");
        let other = token_transport_policy_from_server_config(&server)
            .unwrap()
            .unwrap();
        assert_static(other.bind(&metadata).unwrap_err());
    }
    let same_issuer = admitted("https://issuer-canary.example/token", &[]);
    assert_static(policy.bind(&same_issuer).unwrap_err());

    let diagnostic = format!("{policy:#?} {target:#?}");
    for canary in ["canary", "192.0.2.19", "2001:db8::19", "8443"] {
        assert!(!diagnostic.contains(canary));
    }
}

#[test]
fn equivalent_ipv6_spellings_bind_to_the_same_https_origin() {
    let origin = "https://[2001:0db8:0:0:0:0:0:19]:443/";
    let server = config(origin, "");
    let policy = token_transport_policy_from_server_config(&server)
        .unwrap()
        .unwrap();
    let metadata = admitted("https://[2001:db8::19]/token", &[origin]);
    let target = policy.bind(&metadata).unwrap();
    assert!(target.allows_ip("2001:db8::19".parse().unwrap()));
}

#[test]
fn invalid_origins_fail_closed_from_toml_and_direct_dto() {
    const VALID: &str = "https://issuer-canary.example";
    let over_limit = format!("https://{}.example", "a".repeat(4096));
    for origin in [
        "",
        "issuer-canary.example",
        "http://issuer-canary.example",
        "https:///issuer-canary.example",
        "https://",
        "https://@issuer-canary.example",
        "https://user:pass@issuer-canary.example",
        "https://issuer-canary.example/path",
        "https://issuer-canary.example/./",
        "https://issuer-canary.example/private/..",
        "https://issuer-canary.example/%2e",
        "https://issuer-canary.example/?",
        "https://issuer-canary.example?query-canary",
        "https://issuer-canary.example/#",
        r"https://issuer-canary.example\",
        "https://issuer-canary.example:0",
        "https://issuer-canary.example:65536",
        "https://issuer-canary.example:",
        " https://issuer-canary.example",
        "https://issuer-canary.example ",
        "https://issuer-\u{0085}canary.example",
        &over_limit,
    ] {
        let from_toml = config(origin, "");
        assert_static(token_transport_policy_from_server_config(&from_toml).unwrap_err());
        let mut direct = config(VALID, "");
        direct
            .console
            .as_mut()
            .unwrap()
            .token_transport
            .as_mut()
            .unwrap()
            .origin = origin.into();
        assert_static(token_transport_policy_from_server_config(&direct).unwrap_err());
    }
}

#[test]
fn malformed_direct_dto_approvals_and_ca_references_fail_closed() {
    let origin = "https://issuer-canary.example";
    for (count, ca_file) in [
        (0, None),
        (65, None),
        (1, Some("")),
        (1, Some(" \u{2003} ")),
        (1, Some("canary\u{0085}.pem")),
        (1, Some(&*"a".repeat(4097))),
    ] {
        let mut server = config(origin, "");
        let dto = server
            .console
            .as_mut()
            .unwrap()
            .token_transport
            .as_mut()
            .unwrap();
        dto.allowed_ips.resize(count, "192.0.2.19".parse().unwrap());
        dto.ca_file = ca_file.map(str::to_owned);
        assert_static(token_transport_policy_from_server_config(&server).unwrap_err());
    }
}
