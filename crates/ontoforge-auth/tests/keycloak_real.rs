//! Opt-in verification against the isolated Phase 13 Keycloak fixture.
//! This exercises authentication only, not OAuth consent or resource authorization.

use camino::Utf8Path;
use ontoforge_auth::{Authenticator, AuthnError};
use ontoforge_engine::config::AuthConfig;
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
struct Fixture {
    issuer: String,
    jwks_uri: String,
    resource_a: String,
    access_token_a: String,
    access_token_b: String,
}

fn verifier(fixture: &Fixture, issuer: &str) -> Authenticator {
    let config: AuthConfig = serde_json::from_value(json!({
        "oidc": [{
            "issuer": issuer,
            "audience": fixture.resource_a,
            "jwks_uri": fixture.jwks_uri,
            "algorithms": ["RS256"],
            "leeway_secs": 0
        }]
    }))
    .expect("isolated auth configuration");
    Authenticator::from_config(&config, Utf8Path::new(".")).expect("isolated verifier")
}

#[tokio::test]
#[ignore = "requires the isolated Keycloak container and a fresh private token fixture"]
async fn verifies_real_keycloak_tokens_and_rejects_wrong_audience_signature_and_issuer() {
    let path = std::env::var("ONTOFORGE_KEYCLOAK_FIXTURE_FILE")
        .expect("ONTOFORGE_KEYCLOAK_FIXTURE_FILE must name a private fixture");
    let fixture: Fixture =
        serde_json::from_slice(&std::fs::read(path).expect("private fixture readable"))
            .expect("private fixture format");
    let auth = verifier(&fixture, &fixture.issuer);

    let principal = auth
        .authenticate(&fixture.access_token_a)
        .await
        .expect("real resource-A token must verify with the AS JWKS");
    assert!(
        principal
            .id
            .as_str()
            .starts_with(&format!("{}|", fixture.issuer)),
        "principal must retain the verified issuer"
    );

    assert!(
        matches!(
            auth.authenticate(&fixture.access_token_b).await,
            Err(AuthnError::InvalidClaims(_))
        ),
        "a validly signed resource-B token must not authenticate for resource A"
    );

    let (signed, signature) = fixture
        .access_token_a
        .rsplit_once('.')
        .expect("compact JWT signature");
    assert!(!signature.is_empty(), "JWT signature must be present");
    let changed_first = if signature.starts_with('A') { 'B' } else { 'A' };
    let tampered = format!("{signed}.{changed_first}{}", &signature[1..]);
    assert!(
        matches!(
            auth.authenticate(&tampered).await,
            Err(AuthnError::InvalidSignature)
        ),
        "modified signature must be rejected"
    );

    let wrong_issuer = verifier(&fixture, "http://127.0.0.1:18080/realms/not-the-issuer");
    assert!(
        matches!(
            wrong_issuer.authenticate(&fixture.access_token_a).await,
            Err(AuthnError::UnknownIssuer)
        ),
        "a trusted signing key does not replace issuer validation"
    );
}
