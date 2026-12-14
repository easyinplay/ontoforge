use std::{fs, net::IpAddr, path::Path};

use jsonwebtoken::Algorithm;
use ontoforge_auth::console_discovery::{
    ClientAuthMethod, DiscoveryConfigError, DiscoveryPolicy, DiscoveryTransportError,
    PinnedDiscovery, PkceSupport, policy_from_server_config,
};
use ontoforge_engine::config::parse_server_config;
use serde_json::{Value, json};

const ISSUER: &str = "https://id.example/realm";
const JWKS: &str = "https://keys.example/realm";
const OTHER_JWKS: &str = "https://other.example/keys";
const BASE: &str = r"
[[auth.oidc]]
issuer = 'https://other.example/realm'
jwks_uri = 'https://other.example/keys'
algorithms = ['RS256']
audience = 'other-api'

[[auth.oidc]]
issuer = 'https://id.example/realm'
jwks_uri = 'https://keys.example/realm'
algorithms = ['ES256']
audience = 'selected-api'
";

fn config(issuer: &str, client_id: &str, extra: &str) -> String {
    format!(
        "{BASE}\n[console]\nissuer = '{issuer}'\nclient_id = {client_id}\n\
         client_secret_file = ' absent-canary.raw '\n{extra}"
    )
}

fn policy(text: &str) -> Result<Option<DiscoveryPolicy>, DiscoveryConfigError> {
    policy_from_server_config(&parse_server_config(text).expect("valid server TOML"))
}

fn ip(value: &str) -> IpAddr {
    value.parse().unwrap()
}

fn document() -> Value {
    json!({
        "issuer": ISSUER,
        "jwks_uri": JWKS,
        "authorization_endpoint": "https://id.example/authorize",
        "token_endpoint": "https://id.example/token",
        "response_types_supported": ["code"],
        "subject_types_supported": ["public"],
        "id_token_signing_alg_values_supported": ["RS256", "ES256"],
        "code_challenge_methods_supported": ["S256"],
    })
}

#[test]
fn absent_console_leaves_even_configured_issuers_unused() {
    assert!(policy("").unwrap().is_none());
    assert!(policy(BASE).unwrap().is_none());
}

#[test]
fn literal_selection_pins_jwks_algorithms_and_default_admission() {
    let policy = policy(&config(ISSUER, "'console client'", ""))
        .unwrap()
        .unwrap();
    assert_eq!(
        policy.discovery_url().as_str(),
        "https://id.example/realm/.well-known/openid-configuration"
    );
    let mut doc = document();
    let admitted = policy.admit(doc.to_string().as_bytes()).unwrap();
    assert_eq!(admitted.issuer(), ISSUER);
    assert_eq!(admitted.jwks_uri().as_str(), JWKS);
    assert_eq!(admitted.algorithms(), &[Algorithm::ES256]);
    assert_eq!(admitted.client_auth_method(), ClientAuthMethod::Basic);
    assert_eq!(admitted.pkce_support(), PkceSupport::Advertised);

    doc["jwks_uri"] = json!(OTHER_JWKS);
    assert!(policy.admit(doc.to_string().as_bytes()).is_err());
    doc["jwks_uri"] = json!(JWKS);
    doc["id_token_signing_alg_values_supported"] = json!(["RS256"]);
    assert!(policy.admit(doc.to_string().as_bytes()).is_err());
    doc = document();
    doc["token_endpoint"] = json!("https://keys.example/token");
    assert!(policy.admit(doc.to_string().as_bytes()).is_err());
    doc = document();
    doc.as_object_mut()
        .unwrap()
        .remove("code_challenge_methods_supported");
    assert!(policy.admit(doc.to_string().as_bytes()).is_err());
}

#[test]
fn explicit_origin_post_and_s256_attestation_are_passed_through() {
    let policy = policy(&config(
        ISSUER,
        "'client'",
        "extra_endpoint_origins = ['https://login.example/']\n\
         client_auth_method = 'client_secret_post'\nattest_unadvertised_s256 = true",
    ))
    .unwrap()
    .unwrap();
    let mut doc = document();
    doc["token_endpoint"] = json!("https://login.example/token");
    doc.as_object_mut()
        .unwrap()
        .remove("code_challenge_methods_supported");
    assert!(policy.admit(doc.to_string().as_bytes()).is_err());
    doc["token_endpoint_auth_methods_supported"] = json!(["client_secret_post"]);
    let admitted = policy.admit(doc.to_string().as_bytes()).unwrap();
    assert_eq!(admitted.client_auth_method(), ClientAuthMethod::Post);
    assert_eq!(admitted.pkce_support(), PkceSupport::OperatorAttested);
    doc["code_challenge_methods_supported"] = json!(["plain"]);
    assert!(policy.admit(doc.to_string().as_bytes()).is_err());
}

fn assert_static_error(result: Result<Option<DiscoveryPolicy>, DiscoveryConfigError>) {
    let error = result.unwrap_err();
    assert_eq!(error.to_string(), "invalid console discovery policy");
    assert_eq!(format!("{error:?}"), "DiscoveryConfigError");
}

#[test]
fn unselected_ambiguous_or_invalid_configuration_has_static_error() {
    assert_static_error(policy(
        "[console]\nissuer = 'https://id.example/realm'\nclient_id = 'client'\n\
         client_secret_env = 'EXAMPLE'",
    ));
    for issuer in ["https://ID.example/realm", "https://id.example/realm/"] {
        assert_static_error(policy(&config(issuer, "'client'", "")));
    }
    let mut server = parse_server_config(&config(ISSUER, "'client'", "")).unwrap();
    let issuers = &mut server.auth.as_mut().unwrap().oidc;
    // The parser rejects duplicates, but assembly also accepts public DTOs.
    issuers.push(issuers[1].clone());
    assert_static_error(policy_from_server_config(&server));
    assert_static_error(policy(&config(
        ISSUER,
        "'client'",
        "extra_endpoint_origins = ['https://canary.example/path']",
    )));
    assert_static_error(policy(
        &config(ISSUER, "'client'", "").replace(JWKS, "http://localhost/keys"),
    ));
}

#[test]
fn client_id_matches_literal_validator_boundaries() {
    let max = format!("'{}'", "é".repeat(2048));
    assert!(policy(&config(ISSUER, &max, "")).unwrap().is_some());
    let oversized = format!("'{}a'", "é".repeat(2048));
    for id in [
        "''",
        "' leading'",
        "'trailing '",
        r#""c\u0085id""#,
        &oversized,
    ] {
        assert_static_error(policy(&config(ISSUER, id, "")));
    }
}

#[test]
fn configured_approvals_are_exact_and_belong_to_the_console_registration() {
    let ipv4 = ip("10.19.21.43");
    let ipv6 = ip("fd55::ac1d");

    let omitted = policy(&config(ISSUER, "'client'", "")).unwrap().unwrap();
    assert!(omitted.pin_configured(ipv4).is_err());
    assert!(omitted.pin(ipv4, &[ipv4]).is_ok());

    let direct = DiscoveryPolicy::new(
        "https://other.example/realm",
        OTHER_JWKS,
        &[],
        &[Algorithm::RS256],
        ClientAuthMethod::Basic,
        false,
    )
    .unwrap();
    assert!(direct.pin_configured(ipv4).is_err());
    assert!(direct.pin(ipv4, &[ipv4]).is_ok());

    let configured = policy(&config(
        ISSUER,
        "'client'",
        "discovery_allowed_ips = ['10.19.21.43', 'fd55::ac1d']",
    ))
    .unwrap()
    .unwrap();
    assert_eq!(configured.discovery_url().host_str(), Some("id.example"));
    let pinned = configured.pin_configured(ipv4).unwrap();
    assert!(configured.pin_configured(ipv6).is_ok());
    assert!(configured.pin(ipv4, &[]).is_err());
    for candidate in ["10.19.21.44", "fd55::ac1e", "::ffff:10.19.21.43"] {
        let error = configured.pin_configured(ip(candidate)).unwrap_err();
        assert_eq!(error.to_string(), "console discovery transport rejected");
        let diagnostic = format!("{configured:?} {pinned:?} {error:?}");
        for value in ["10.19.21.43", "fd55::ac1d", "id.example", candidate] {
            assert!(!diagnostic.contains(value));
        }
    }
}

#[test]
fn public_console_dto_cannot_bypass_the_configured_approval_cap() {
    let mut server = parse_server_config(&config(ISSUER, "'client'", "")).unwrap();
    let ip = ip("10.19.21.43");
    server
        .console
        .as_mut()
        .unwrap()
        .discovery_allowed_ips
        .resize(64, ip);
    let configured = policy_from_server_config(&server).unwrap().unwrap();
    assert!(configured.pin_configured(ip).is_ok());
    server
        .console
        .as_mut()
        .unwrap()
        .discovery_allowed_ips
        .push(ip);
    assert_static_error(policy_from_server_config(&server));
}

#[test]
fn configured_approvals_cannot_override_pin_safety() {
    let prohibited = [
        "0.0.0.0",
        "::",
        "224.0.0.1",
        "ff02::1",
        "255.255.255.255",
        "::ffff:0.0.0.0",
        "::ffff:224.0.0.1",
        "::ffff:255.255.255.255",
    ];
    let list = serde_json::to_string(&prohibited).unwrap();
    let configured = policy(&config(
        ISSUER,
        "'client'",
        &format!("discovery_allowed_ips = {list}"),
    ))
    .unwrap()
    .unwrap();
    for candidate in prohibited {
        assert!(configured.pin_configured(ip(candidate)).is_err());
    }

    for (issuer, destination_allowed) in [
        ("https://10.19.21.43/realm", true),
        ("https://10.19.21.43:0/realm", false),
    ] {
        let configured = policy(
            &config(
                ISSUER,
                "'client'",
                "discovery_allowed_ips = ['10.19.21.43', '10.19.21.44', '::ffff:10.19.21.43']",
            )
            .replace(ISSUER, issuer),
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            configured.pin_configured(ip("10.19.21.43")).is_ok(),
            destination_allowed
        );
        assert!(configured.pin_configured(ip("10.19.21.44")).is_err());
        assert!(configured.pin_configured(ip("::ffff:10.19.21.43")).is_err());
    }
}

#[test]
fn candidate_selection_requires_an_exact_configured_dns_match() {
    let approved = ip("192.0.2.11");
    let mapped = ip("::ffff:192.0.2.11");
    let unrelated = ip("192.0.2.99");
    let multicast = ip("224.0.0.1");
    let configured = policy(&config(
        ISSUER,
        "'client'",
        "discovery_allowed_ips = ['224.0.0.1', '192.0.2.11']",
    ))
    .unwrap()
    .unwrap();

    for candidates in [
        None,
        Some(&[][..]),
        Some(&[unrelated, mapped, multicast][..]),
    ] {
        let error = configured.select_configured_pin(candidates).unwrap_err();
        assert_eq!(error.to_string(), "console discovery transport rejected");
        assert_eq!(format!("{error:?}"), "DiscoveryTransportError");
        assert!(std::error::Error::source(&error).is_none());
    }
    let pin = configured
        .select_configured_pin(Some(&[unrelated, multicast, approved, approved]))
        .unwrap();
    assert_eq!(format!("{pin:?}"), "PinnedDiscovery { .. }");

    let omitted = policy(&config(ISSUER, "'client'", "")).unwrap().unwrap();
    assert!(omitted.select_configured_pin(Some(&[approved])).is_err());
    let zero_port = policy(
        &config(ISSUER, "'client'", "discovery_allowed_ips = ['192.0.2.11']")
            .replace(ISSUER, "https://id.example:0/realm"),
    )
    .unwrap()
    .unwrap();
    assert!(zero_port.select_configured_pin(Some(&[approved])).is_err());
}

#[test]
fn candidate_selection_checks_literals_without_using_dns_answers() {
    let configured = |issuer, approved| {
        policy(
            &config(
                ISSUER,
                "'client'",
                &format!("discovery_allowed_ips = {approved}"),
            )
            .replace(ISSUER, issuer),
        )
        .unwrap()
        .unwrap()
    };
    let unrelated = [ip("192.0.2.99")];
    for (issuer, approved) in [
        ("https://192.0.2.11/realm", "['192.0.2.99', '192.0.2.11']"),
        (
            "https://[2001:db8::11]/realm",
            "['192.0.2.99', '2001:db8::11']",
        ),
    ] {
        let policy = configured(issuer, approved);
        for candidates in [None, Some(&[][..]), Some(unrelated.as_slice())] {
            assert!(policy.select_configured_pin(candidates).is_ok());
        }
    }

    for (issuer, approved, literal) in [
        (
            "https://192.0.2.11/realm",
            "['192.0.2.99', '::ffff:192.0.2.11']",
            ip("192.0.2.11"),
        ),
        (
            "https://192.0.2.11:0/realm",
            "['192.0.2.11']",
            ip("192.0.2.11"),
        ),
        (
            "https://[::ffff:224.0.0.1]/realm",
            "['::ffff:224.0.0.1']",
            ip("::ffff:224.0.0.1"),
        ),
    ] {
        let policy = configured(issuer, approved);
        assert!(
            policy
                .select_configured_pin(Some(&[unrelated[0], literal]))
                .is_err()
        );
    }
}

const DISCOVERY_CA: &[u8] = include_bytes!("data/console_discovery_test_ca.pem");
const CA_FILE: &str = "discovery-ca-canary.pem";

fn ca_policy() -> DiscoveryPolicy {
    // The selected issuer's separate bearer/JWKS bundle does not exist.
    let text = config(
        ISSUER,
        "'client'",
        &format!("discovery_allowed_ips = ['10.19.21.43']\ndiscovery_ca_file = '{CA_FILE}'"),
    )
    .replace(
        "audience = 'selected-api'",
        "audience = 'selected-api'\nca_file = 'bearer-ca-must-not-be-read.pem'",
    );
    policy(&text).unwrap().unwrap()
}

fn assert_ca_rejected(pin: &PinnedDiscovery<'_>, config_dir: &Path) {
    let error: DiscoveryTransportError = pin.assemble(config_dir).unwrap_err();
    assert_eq!(error.to_string(), "console discovery transport rejected");
    assert_eq!(format!("{error:?}"), "DiscoveryTransportError");
    assert!(std::error::Error::source(&error).is_none());
}

#[test]
fn checked_assembly_uses_discovery_ca_relative_to_config_dir() {
    let root = tempfile::tempdir().unwrap();
    let config_dir = root.path().join("config-dir-canary");
    fs::create_dir(&config_dir).unwrap();
    let policy = ca_policy();
    let candidate = ip("10.19.21.43");
    let pin = policy.pin_configured(candidate).unwrap();
    let explicit = policy.pin(candidate, &[candidate]).unwrap();
    assert_ca_rejected(&pin, &config_dir);
    assert_ca_rejected(&explicit, &config_dir);

    fs::write(config_dir.join(CA_FILE), DISCOVERY_CA).unwrap();
    assert_ca_rejected(&pin, root.path());
    let transport = pin.assemble(&config_dir).unwrap();
    for value in [CA_FILE, "config-dir-canary", "id.example", "10.19.21.43"] {
        assert!(!format!("{policy:?} {pin:?} {transport:?}").contains(value));
    }
    assert!(explicit.assemble(&config_dir).is_ok());
}

#[test]
fn checked_assembly_rejects_nonregular_empty_oversized_and_invalid_ca() {
    const INVALID_DER: &[u8] = b"-----BEGIN CERTIFICATE-----\nAA==\n-----END CERTIFICATE-----\n";
    let dir = tempfile::tempdir().unwrap();
    let policy = ca_policy();
    let pin = policy.pin_configured(ip("10.19.21.43")).unwrap();
    let path = dir.path().join(CA_FILE);
    fs::create_dir(&path).unwrap();
    assert_ca_rejected(&pin, dir.path());
    fs::remove_dir(&path).unwrap();

    let mixed = [DISCOVERY_CA, INVALID_DER].concat();
    let mut oversized = DISCOVERY_CA.to_vec();
    oversized.resize(1024 * 1024, b'\n');
    fs::write(&path, &oversized).unwrap();
    assert!(pin.assemble(dir.path()).is_ok());
    oversized.push(b'\n');
    for invalid in [
        &b""[..],
        b"not a PEM certificate: body-canary",
        b"-----BEGIN CERTIFICATE-----\nnot-base64: body-canary\n-----END CERTIFICATE-----\n",
        INVALID_DER,
        mixed.as_slice(),
        oversized.as_slice(),
    ] {
        fs::write(&path, invalid).unwrap();
        assert_ca_rejected(&pin, dir.path());
    }
}

#[cfg(windows)]
#[test]
fn checked_assembly_rejects_an_unreadable_regular_ca_file() {
    use std::os::windows::fs::OpenOptionsExt;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(CA_FILE);
    fs::write(&path, DISCOVERY_CA).unwrap();
    let policy = ca_policy();
    let pin = policy.pin_configured(ip("10.19.21.43")).unwrap();
    let locked = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(path)
        .unwrap();
    assert_ca_rejected(&pin, dir.path());
    drop(locked);
    assert!(pin.assemble(dir.path()).is_ok());
}

#[test]
fn public_console_dto_cannot_bypass_discovery_ca_reference_validation() {
    let mut server = parse_server_config(&config(ISSUER, "'client'", "")).unwrap();
    for invalid in ["\u{2003}", "ca-canary\0.pem", &"é".repeat(2049)] {
        server.console.as_mut().unwrap().discovery_ca_file = Some(invalid.to_owned());
        assert_static_error(policy_from_server_config(&server));
    }
}
