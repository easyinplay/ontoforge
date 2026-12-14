use jsonwebtoken::Algorithm;
use ontoforge_auth::console_discovery::{AdmittedMetadata, ClientAuthMethod, DiscoveryPolicy};
use ontoforge_auth::console_id_token::{IdTokenConfigError, policy_from_server_config};
use ontoforge_engine::config::{ServerConfig, parse_server_config};
use serde_json::json;

fn config() -> ServerConfig {
    parse_server_config(
        r"
[[auth.oidc]]
issuer = 'https://other.example/realm'
jwks_uri = 'https://keys.example/realm'
audience = 'other-api'
groups_claim = 'wrong_groups'
algorithms = ['ES256', 'EdDSA', 'RS256', 'PS256']

[[auth.oidc]]
issuer = 'https://id.example/realm'
jwks_uri = 'https://keys.example/realm'
audience = 'bearer-api'
groups_claim = 'console.groups'
algorithms = ['ES256', 'EdDSA', 'RS256']

[auth.principal_attrs.team]
claim = 'person.team'
type = 'string'

[auth.principal_attrs.enabled]
claim = 'is_enabled'
type = 'boolean'

[console]
issuer = 'https://id.example/realm'
client_id = 'console-client'
client_secret_file = 'not-read-by-policy-assembly.raw'
",
    )
    .unwrap()
}

// Admit synthetic metadata independently, not with the config fixture's discovery policy.
fn admitted(issuer: &str, jwks: &str, extra: bool) -> AdmittedMetadata {
    let doc_algorithms = if extra {
        json!(["RS256", "EdDSA", "PS256"])
    } else {
        json!(["RS256", "EdDSA"])
    };
    let doc = json!({
        "issuer": issuer,
        "jwks_uri": jwks,
        "authorization_endpoint": format!("{issuer}/authorize"),
        "token_endpoint": format!("{issuer}/token"),
        "response_types_supported": ["code"],
        "subject_types_supported": ["public"],
        "id_token_signing_alg_values_supported": doc_algorithms,
        "code_challenge_methods_supported": ["S256"],
    });
    DiscoveryPolicy::new(
        issuer,
        jwks,
        &[],
        &[Algorithm::EdDSA, Algorithm::RS256, Algorithm::PS256],
        ClientAuthMethod::Basic,
        false,
    )
    .unwrap()
    .admit(doc.to_string().as_bytes())
    .unwrap()
}

fn metadata() -> AdmittedMetadata {
    admitted(
        "https://id.example/realm",
        "https://keys.example/realm",
        false,
    )
}

#[test]
fn projects_only_selected_console_identity_trust() {
    let config = config();
    let policy = policy_from_server_config(&config, &metadata())
        .unwrap()
        .unwrap();
    assert_eq!(policy.issuer, "https://id.example/realm");
    assert_eq!(policy.client_id, "console-client");
    assert!(policy.trusted_extra_audiences.is_empty());
    assert_eq!(policy.algorithms, [Algorithm::EdDSA, Algorithm::RS256]);
    assert_eq!(policy.groups_claim, "console.groups");
    assert!(policy.namespace_groups);
    let attrs = &config.auth.as_ref().unwrap().principal_attrs;
    assert_eq!(attrs.len(), 2);
    assert_eq!(&policy.principal_attrs, attrs);
}

#[test]
fn absent_console_has_no_policy() {
    let mut config = config();
    config.console = None;
    assert!(
        policy_from_server_config(&config, &metadata())
            .unwrap()
            .is_none()
    );
    config.auth = None;
    assert!(
        policy_from_server_config(&config, &metadata())
            .unwrap()
            .is_none()
    );
}

#[test]
fn singleton_issuer_still_namespaces_console_groups_and_matches_jwks_as_a_url() {
    let mut config = config();
    let issuers = &mut config.auth.as_mut().unwrap().oidc;
    issuers.remove(0);
    issuers[0].jwks_uri = "https://KEYS.example:443/realm".into();
    let policy = policy_from_server_config(&config, &metadata())
        .unwrap()
        .unwrap();
    assert!(policy.namespace_groups);
}

#[test]
fn requires_exactly_one_literal_registration() {
    let meta = metadata();
    let mut config = config();
    let issuers = &mut config.auth.as_mut().unwrap().oidc;
    issuers.push(issuers[1].clone());
    assert_eq!(
        policy_from_server_config(&config, &meta).unwrap_err(),
        IdTokenConfigError
    );

    let issuers = &mut config.auth.as_mut().unwrap().oidc;
    issuers.truncate(2);
    issuers[1].issuer = "https://ID.example/realm".into();
    assert_eq!(
        policy_from_server_config(&config, &meta).unwrap_err(),
        IdTokenConfigError
    );

    config.auth = None;
    assert_eq!(
        policy_from_server_config(&config, &meta).unwrap_err(),
        IdTokenConfigError
    );
}

#[test]
fn rejects_mismatched_admitted_issuer_or_jwks() {
    let mut config = config();
    for meta in [
        admitted(
            "https://ID.example/realm",
            "https://keys.example/realm",
            false,
        ),
        admitted(
            "https://id.example/realm",
            "https://keys.example/other",
            false,
        ),
        admitted(
            "https://id.example/realm",
            "https://keys.example/realm?other",
            false,
        ),
    ] {
        assert_eq!(
            policy_from_server_config(&config, &meta).unwrap_err(),
            IdTokenConfigError
        );
    }

    config.auth.as_mut().unwrap().oidc[1].jwks_uri = "https://@keys.example/realm".into();
    assert_eq!(
        policy_from_server_config(&config, &metadata()).unwrap_err(),
        IdTokenConfigError
    );
}

#[test]
fn rejects_any_unregistered_admitted_algorithm_even_if_another_issuer_allows_it() {
    let config = config();
    let meta = admitted(
        "https://id.example/realm",
        "https://keys.example/realm",
        true,
    );
    assert_eq!(
        meta.algorithms(),
        &[Algorithm::EdDSA, Algorithm::RS256, Algorithm::PS256]
    );
    assert_eq!(
        policy_from_server_config(&config, &meta).unwrap_err(),
        IdTokenConfigError
    );
}

#[test]
fn rejects_malformed_selected_algorithm_configuration() {
    let mut config = config();
    let meta = metadata();
    for bad in ["unknown", "HS256"] {
        config.auth.as_mut().unwrap().oidc[1]
            .algorithms
            .push(bad.into());
        assert_eq!(
            policy_from_server_config(&config, &meta).unwrap_err(),
            IdTokenConfigError
        );
        config.auth.as_mut().unwrap().oidc[1].algorithms.pop();
    }
}

#[test]
fn applies_validator_bounds_and_returns_only_the_redacted_config_error() {
    let meta = metadata();
    let mut bad_client = config();
    bad_client.console.as_mut().unwrap().client_id = " invalid-console-canary".into();
    let mut bad_groups = config();
    bad_groups.auth.as_mut().unwrap().oidc[1].groups_claim = "g".repeat(4097);
    let mut bad_attr = config();
    bad_attr
        .auth
        .as_mut()
        .unwrap()
        .principal_attrs
        .get_mut("team")
        .unwrap()
        .claim = " x".into();
    for config in [bad_client, bad_groups, bad_attr] {
        let err = policy_from_server_config(&config, &meta).unwrap_err();
        assert_eq!(err, IdTokenConfigError);
        assert_eq!(format!("{err:?}"), "IdTokenConfigError");
        assert_eq!(err.to_string(), "invalid console ID-token policy");
    }
}
