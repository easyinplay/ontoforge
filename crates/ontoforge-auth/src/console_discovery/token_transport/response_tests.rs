use reqwest::header::{CONTENT_TYPE, HeaderValue};

use super::{HeaderMap, MAX_TOKEN_RESPONSE_BYTES, StatusCode, TokenResponse};

fn synthetic_response(body: &[u8]) -> TokenResponse {
    let mut headers = HeaderMap::new();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    let mut response =
        TokenResponse::new(StatusCode::OK, &headers, Some(body.len() as u64)).unwrap();
    response.push(body).unwrap();
    response
}

const MINIMAL: &str =
    r#"{"access_token":"synthetic-access","token_type":"Bearer","id_token":"not a JWT"}"#;

fn reject(body: &[u8]) {
    let error = synthetic_response(body).admit().unwrap_err();
    assert_eq!(error.to_string(), "console token response rejected");
    assert_eq!(format!("{error:?}"), "TokenResponseError");
    assert!(std::error::Error::source(&error).is_none());
}

#[test]
fn retains_only_unverified_id_token_with_redacted_debug() {
    let response = synthetic_response(MINIMAL.as_bytes());
    assert_eq!(format!("{response:?}"), "TokenResponse([redacted])");
    let token = response.admit().unwrap();
    assert_eq!(format!("{token:?}"), "UnverifiedIdToken([redacted])");
    assert_eq!(token.expose_for_verification(), "not a JWT");
}

#[test]
fn accepts_case_insensitive_bearer_and_decoded_strings() {
    let body =
        br#" {"token_type":"bEa\u0072Er","access_token":"\u0061","id\u005ftoken":"\u0069d"} "#;
    let token = synthetic_response(body).admit().unwrap();
    assert_eq!(token.expose_for_verification(), "id");
}

#[test]
fn does_not_consume_optional_fields_or_extensions() {
    let body = br#"{
        "refresh_token":{"nested":true,"nested":false},
        "expires_in":1e400, "scope":null, "ext":[false,{"error":"nested"}],
        "Error":"not the OAuth error member",
        "access_token":" ", "token_type":"Bearer", "id_token":" "
    }"#;
    let token = synthetic_response(body).admit().unwrap();
    assert_eq!(token.expose_for_verification(), " ");
}

#[test]
fn admits_full_transport_size_without_an_id_token_syntax_or_length_policy() {
    let prefix = r#"{"access_token":"a","token_type":"Bearer","id_token":""#;
    let suffix = "\"}";
    let id_len = MAX_TOKEN_RESPONSE_BYTES - prefix.len() - suffix.len();
    let body = format!("{prefix}{}{suffix}", "x".repeat(id_len));
    let token = synthetic_response(body.as_bytes()).admit().unwrap();
    assert_eq!(token.expose_for_verification().len(), id_len);
}

#[test]
fn rejects_each_missing_required_field() {
    for body in [
        r#"{"token_type":"Bearer","id_token":"id"}"#,
        r#"{"access_token":"access","id_token":"id"}"#,
        r#"{"access_token":"access","token_type":"Bearer"}"#,
    ] {
        reject(body.as_bytes());
    }
}

#[test]
fn rejects_invalid_required_values() {
    for field in ["access_token", "id_token", "token_type"] {
        for value in ["null", "false", "12", "[]", "{}", r#""""#] {
            let body = format!(
                "{{\"access_token\":{},\"id_token\":{},\"token_type\":{}}}",
                if field == "access_token" {
                    value
                } else {
                    r#""a""#
                },
                if field == "id_token" { value } else { r#""i""# },
                if field == "token_type" {
                    value
                } else {
                    r#""Bearer""#
                },
            );
            reject(body.as_bytes());
        }
    }
    for kind in ["Basic", "DPoP", " Bearer", "Bearer ", "ßearer"] {
        reject(MINIMAL.replace("Bearer", kind).as_bytes());
    }
}

#[test]
fn rejects_oauth_error_by_presence_regardless_of_shape_or_position() {
    reject(br#"{"error":"invalid_grant","error_description":"provider-private"}"#);
    for error in [
        r#""error":"provider-private""#,
        r#""error":null"#,
        r#""err\u006fr":false"#,
    ] {
        let success_fields = &MINIMAL[1..MINIMAL.len() - 1];
        reject(format!("{{{error},{success_fields}}}").as_bytes());
        reject(format!("{{{success_fields},{error}}}").as_bytes());
    }
}

#[test]
fn rejects_duplicate_decoded_top_level_keys_including_unused_fields() {
    for duplicate in [
        r#""access_token":"synthetic-access""#,
        r#""id\u005ftoken":"different""#,
        r#""token_type":"Bearer""#,
        r#""refresh_token":null,"refresh_token":"discarded""#,
        r#""x":0,"\u0078":1"#,
        r#""😀":1,"\uD83D\uDE00":2"#,
    ] {
        reject(format!("{},{duplicate}}}", &MINIMAL[..MINIMAL.len() - 1]).as_bytes());
    }
}

#[test]
fn rejects_non_objects_invalid_json_and_trailing_input_without_leaks() {
    for body in [
        "",
        "[]",
        "null",
        r#""provider-private""#,
        r#"{"provider-private":"#,
    ] {
        reject(body.as_bytes());
    }
    for suffix in ["{}", " null", " provider-private"] {
        reject(format!("{MINIMAL}{suffix}").as_bytes());
    }
    for extension in [r#""\x""#, "[0,]", r#"{"nested":}"#] {
        reject(format!("{},\"ext\":{extension}}}", &MINIMAL[..MINIMAL.len() - 1]).as_bytes());
    }
    let mut invalid_utf8 = MINIMAL.as_bytes()[..MINIMAL.len() - 1].to_vec();
    invalid_utf8.extend_from_slice(b",\"ext\":\"\xff\"}");
    reject(&invalid_utf8);
}

mod verification {
    use std::{
        collections::BTreeMap,
        future,
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        },
        time::{Duration, Instant},
    };

    use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, encode, jwk::Jwk};
    use serde_json::json;

    use super::synthetic_response;
    use crate::{
        console_id_token::{
            ConsoleIdTokenPolicy, ConsoleIdTokenValidator, IdTokenError, VerificationClock,
            VerificationKeySource,
        },
        pending_login::{ConsumedLogin, PendingLoginFlow},
        session_identity::IdentityEvidenceTimes,
    };

    const ISSUER: &str = "https://issuer.example";
    const KID: &str = "test-key";

    struct Keys<'a> {
        calls: &'a AtomicUsize,
        key: Option<Arc<DecodingKey>>,
    }

    impl VerificationKeySource for Keys<'_> {
        fn key(
            &self,
            kid: &str,
            alg: Algorithm,
        ) -> impl Future<Output = Result<Arc<DecodingKey>, IdTokenError>> + Send {
            self.calls.fetch_add(1, Ordering::SeqCst);
            future::ready(if kid == KID && alg == Algorithm::RS256 {
                self.key.clone().ok_or(IdTokenError::Unavailable)
            } else {
                Err(IdTokenError::Rejected)
            })
        }
    }

    struct Clock;

    impl VerificationClock for Clock {
        fn now(&self) -> Result<i64, IdTokenError> {
            Ok(1000)
        }
    }

    fn validator(keys: Keys<'_>) -> ConsoleIdTokenValidator<Keys<'_>, Clock> {
        let policy = ConsoleIdTokenPolicy {
            issuer: ISSUER.into(),
            client_id: "console".into(),
            algorithms: vec![Algorithm::RS256],
            trusted_extra_audiences: vec![],
            groups_claim: "groups".into(),
            namespace_groups: false,
            principal_attrs: BTreeMap::new(),
        };
        ConsoleIdTokenValidator::with_clock(policy, keys, Clock).unwrap()
    }

    fn consumed() -> ConsumedLogin {
        let flow = PendingLoginFlow::new(Duration::from_secs(60), 1, &["/admin/"]).unwrap();
        let now = Instant::now();
        let attempt = flow.begin_at("/admin/", now).unwrap();
        flow.consume_at(
            attempt.expose_state(),
            attempt.expose_pre_login_cookie(),
            now,
        )
        .unwrap()
    }

    fn signed_fixture(login: &ConsumedLogin) -> (String, Arc<DecodingKey>) {
        let encoding =
            EncodingKey::from_rsa_pem(include_bytes!("../../../tests/data/oidc_rs256.pem"))
                .unwrap();
        let jwk = Jwk::from_encoding_key(&encoding, Algorithm::RS256).unwrap();
        let decoding = Arc::new(DecodingKey::from_jwk(&jwk).unwrap());
        let mut header = Header::new(Algorithm::RS256);
        header.kid = Some(KID.into());
        // This ID token is still valid, but its age exceeds session capture's limit.
        let claims = json!({
            "iss": ISSUER, "sub": "person", "aud": "console", "nonce": login.expose_nonce(),
            "groups": ["reader"], "iat": 50, "exp": 1100,
        });
        (encode(&header, &claims, &encoding).unwrap(), decoding)
    }

    fn envelope(id_token: &str) -> String {
        json!({
            "access_token": "synthetic, not a JWT", "token_type": "Bearer",
            "id_token": id_token, "refresh_token": "discarded",
        })
        .to_string()
    }

    #[tokio::test]
    async fn returns_verified_identity_and_times_without_session_eligibility() {
        let login = consumed();
        let (token, key) = signed_fixture(&login);
        let calls = AtomicUsize::new(0);
        let validator = validator(Keys {
            calls: &calls,
            key: Some(key),
        });
        let response = synthetic_response(envelope(&token).as_bytes());

        let proof = validator.validate_response(response, &login).await.unwrap();
        assert!(matches!(
            proof.principal().id.as_str(),
            "https://issuer.example|person"
        ));
        assert!(proof.principal().groups.contains("reader"));
        assert_eq!(
            proof.times(),
            IdentityEvidenceTimes {
                issued_at: 50,
                verified_at: 1000,
                token_expires_at: 1100
            }
        );
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn rejects_signed_id_token_for_another_consumed_login() {
        let login = consumed();
        let other = consumed();
        let (token, key) = signed_fixture(&other);
        let calls = AtomicUsize::new(0);
        let validator = validator(Keys {
            calls: &calls,
            key: Some(key),
        });
        let response = synthetic_response(envelope(&token).as_bytes());

        assert_eq!(
            validator
                .validate_response(response, &login)
                .await
                .unwrap_err(),
            IdTokenError::Rejected
        );
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn rejects_malformed_envelope_before_key_lookup() {
        let login = consumed();
        let (token, key) = signed_fixture(&login);
        let calls = AtomicUsize::new(0);
        let validator = validator(Keys {
            calls: &calls,
            key: Some(key),
        });
        let body = format!("{}{{}}", envelope(&token));
        let response = synthetic_response(body.as_bytes());

        assert_eq!(
            validator
                .validate_response(response, &login)
                .await
                .unwrap_err(),
            IdTokenError::Rejected
        );
        assert_eq!(calls.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn rejects_invalid_signature_even_with_matching_nonce() {
        let login = consumed();
        let (mut token, key) = signed_fixture(&login);
        let start = token.rfind('.').unwrap() + 1;
        let replacement = if token.as_bytes()[start] == b'A' {
            "B"
        } else {
            "A"
        };
        token.replace_range(start..=start, replacement);
        let calls = AtomicUsize::new(0);
        let validator = validator(Keys {
            calls: &calls,
            key: Some(key),
        });
        let response = synthetic_response(envelope(&token).as_bytes());

        assert_eq!(
            validator
                .validate_response(response, &login)
                .await
                .unwrap_err(),
            IdTokenError::Rejected
        );
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn preserves_unavailable_key_source_error() {
        let login = consumed();
        let (token, _) = signed_fixture(&login);
        let calls = AtomicUsize::new(0);
        let validator = validator(Keys {
            calls: &calls,
            key: None,
        });
        let response = synthetic_response(envelope(&token).as_bytes());

        assert_eq!(
            validator
                .validate_response(response, &login)
                .await
                .unwrap_err(),
            IdTokenError::Unavailable
        );
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }
}
