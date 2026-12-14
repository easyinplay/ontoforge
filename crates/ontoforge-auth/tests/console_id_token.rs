#![allow(
    clippy::manual_assert_eq,
    reason = "Boolean assertions avoid printing tokens, nonces, identity or regressed diagnostics"
)]

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use jsonwebtoken::jwk::Jwk;
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, encode};
use ontoforge_auth::console_id_token::{
    ConsoleIdTokenPolicy, ConsoleIdTokenValidator, IdTokenError, VerificationClock,
    VerificationKeySource,
};
use ontoforge_auth::pending_login::{ConsumedLogin, PendingLoginFlow};
use serde_json::{Value, json};

const ISSUER: &str = "https://issuer.example";

fn policy() -> ConsoleIdTokenPolicy {
    ConsoleIdTokenPolicy {
        issuer: ISSUER.into(),
        client_id: "console".into(),
        algorithms: vec![Algorithm::RS256, Algorithm::ES256],
        trusted_extra_audiences: vec![],
        groups_claim: "groups".into(),
        namespace_groups: false,
        principal_attrs: BTreeMap::new(),
    }
}

struct Key {
    alg: Algorithm,
    encoding: EncodingKey,
}

impl Key {
    fn rsa() -> Self {
        Self {
            alg: Algorithm::RS256,
            encoding: EncodingKey::from_rsa_pem(include_bytes!("data/oidc_rs256.pem")).unwrap(),
        }
    }

    fn source(&self) -> Keys {
        Keys {
            key: Arc::new(
                DecodingKey::from_jwk(&Jwk::from_encoding_key(&self.encoding, self.alg).unwrap())
                    .unwrap(),
            ),
            alg: self.alg,
            calls: Arc::new(AtomicUsize::new(0)),
            advance: None,
            failure: None,
        }
    }

    fn header(&self) -> Header {
        let mut header = Header::new(self.alg);
        header.kid = Some("test-key".into());
        header
    }

    fn sign(&self, claims: &Value) -> String {
        encode(&self.header(), claims, &self.encoding).unwrap()
    }
}

struct Keys {
    key: Arc<DecodingKey>,
    alg: Algorithm,
    calls: Arc<AtomicUsize>,
    advance: Option<(Arc<AtomicI64>, i64)>,
    failure: Option<IdTokenError>,
}

impl VerificationKeySource for Keys {
    async fn key(&self, kid: &str, alg: Algorithm) -> Result<Arc<DecodingKey>, IdTokenError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        tokio::task::yield_now().await;
        if let Some((clock, at)) = &self.advance {
            clock.store(*at, Ordering::SeqCst);
        }
        if let Some(error) = self.failure {
            return Err(error);
        }
        if kid != "test-key" || alg != self.alg {
            return Err(IdTokenError::Rejected);
        }
        Ok(Arc::clone(&self.key))
    }
}

struct Clock(Arc<AtomicI64>);

impl VerificationClock for Clock {
    fn now(&self) -> Result<i64, IdTokenError> {
        Ok(self.0.load(Ordering::SeqCst))
    }
}

fn clock() -> Clock {
    Clock(Arc::new(AtomicI64::new(1000)))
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

fn claims(login: &ConsumedLogin) -> Value {
    json!({
        "iss": ISSUER, "sub": "person", "aud": "console",
        "nonce": login.expose_nonce(), "iat": 990, "exp": 1100,
        "groups": ["reader"]
    })
}

#[test]
fn rejects_empty_issuer_without_external_calls() {
    let mut config = policy();
    config.issuer.clear();
    let keys = Key::rsa().source();
    let calls = Arc::clone(&keys.calls);
    assert!(ConsoleIdTokenValidator::with_clock(config, keys, clock()).is_err());
    assert!(calls.load(Ordering::SeqCst) == 0);
}

#[test]
fn configuration_enforces_literal_trust_and_resource_bounds() {
    let key = Key::rsa();
    let invalid_issuers = [
        "http://issuer.example".into(),
        "https:///".into(),
        "https://user@issuer.example".into(),
        "https://issuer.example/?q".into(),
        "https://issuer.example/#f".into(),
        "https://issuer.example/a b".into(),
        "https://issuer.example\\path".into(),
        "https://issuer.example/a|b".into(),
        format!("https://issuer.example/{}", "x".repeat(4096)),
    ];
    for issuer in invalid_issuers {
        let mut p = policy();
        p.issuer = issuer;
        assert!(ConsoleIdTokenValidator::with_clock(p, key.source(), clock()).is_err());
    }
    for value in [
        String::new(),
        " console".into(),
        "console ".into(),
        "con\0sole".into(),
        "x".repeat(4097),
    ] {
        let mut p = policy();
        p.client_id.clone_from(&value);
        assert!(ConsoleIdTokenValidator::with_clock(p, key.source(), clock()).is_err());
        let mut p = policy();
        p.trusted_extra_audiences = vec![value];
        assert!(ConsoleIdTokenValidator::with_clock(p, key.source(), clock()).is_err());
    }
    for extras in [
        vec!["extra".into(), "extra".into()],
        vec!["console".into()],
        (0..65).map(|n| format!("extra-{n}")).collect(),
    ] {
        let mut p = policy();
        p.trusted_extra_audiences = extras;
        assert!(ConsoleIdTokenValidator::with_clock(p, key.source(), clock()).is_err());
    }
    for algorithms in [
        vec![],
        vec![Algorithm::RS256, Algorithm::RS256],
        vec![Algorithm::HS256],
        vec![Algorithm::HS384],
        vec![Algorithm::HS512],
    ] {
        let mut p = policy();
        p.algorithms = algorithms;
        assert!(ConsoleIdTokenValidator::with_clock(p, key.source(), clock()).is_err());
    }
}

#[test]
fn mapping_configuration_bounds_and_exact_maxima_are_enforced() {
    let key = Key::rsa();
    for value in [
        String::new(),
        " groups".into(),
        "groups\n".into(),
        "g\0".into(),
        "x".repeat(4097),
    ] {
        let mut p = policy();
        p.groups_claim = value;
        assert!(ConsoleIdTokenValidator::with_clock(p, key.source(), clock()).is_err());
    }
    let attr = |claim: String| ontoforge_engine::config::PrincipalAttrConfig {
        claim,
        ty: ontoforge_schema::ir::AttrType::String,
    };
    for (name, claim) in [
        (String::new(), "s".into()),
        ("x".repeat(257), "s".into()),
        (" n".into(), "s".into()),
        ("n\0".into(), "s".into()),
        ("n".into(), String::new()),
        ("n".into(), "s ".into()),
        ("n".into(), "s\0".into()),
        ("n".into(), "s".repeat(4097)),
    ] {
        let mut p = policy();
        p.principal_attrs.insert(name, attr(claim));
        assert!(ConsoleIdTokenValidator::with_clock(p, key.source(), clock()).is_err());
    }
    let mut p = policy();
    p.principal_attrs = (0..129)
        .map(|n| (format!("n{n}"), attr("s".into())))
        .collect();
    assert!(ConsoleIdTokenValidator::with_clock(p, key.source(), clock()).is_err());
    let mut p = policy();
    p.issuer = format!("https://issuer.example/{}", "x".repeat(4073));
    assert!(p.issuer.len() == 4096);
    p.client_id = "c".repeat(4096);
    p.trusted_extra_audiences = (0..64)
        .map(|n| format!("{n}{}", "x".repeat(4094)))
        .collect();
    p.groups_claim = "g".repeat(4096);
    p.principal_attrs = (0..128)
        .map(|n| (format!("{n:03}{}", "n".repeat(253)), attr("s".repeat(4096))))
        .collect();
    p.algorithms = vec![
        Algorithm::RS256,
        Algorithm::RS384,
        Algorithm::RS512,
        Algorithm::PS256,
        Algorithm::PS384,
        Algorithm::PS512,
        Algorithm::ES256,
        Algorithm::ES384,
        Algorithm::EdDSA,
    ];
    let keys = key.source();
    let calls = Arc::clone(&keys.calls);
    assert!(ConsoleIdTokenValidator::with_clock(p, keys, clock()).is_ok());
    assert!(calls.load(Ordering::SeqCst) == 0);
}

#[tokio::test]
async fn real_asymmetric_profiles_preserve_identity_and_source_times() {
    let ec = Key {
        alg: Algorithm::ES256,
        encoding: EncodingKey::from_ec_pem(include_bytes!("data/oidc_es256.pem")).unwrap(),
    };
    for key in [Key::rsa(), ec] {
        let login = consumed();
        let validator =
            ConsoleIdTokenValidator::with_clock(policy(), key.source(), clock()).unwrap();
        let proof = validator
            .validate(&key.sign(&claims(&login)), &login)
            .await
            .unwrap();
        assert!(proof.principal().id.as_str() == "https://issuer.example|person");
        assert!(proof.principal().groups.contains("reader"));
        assert!(proof.times().issued_at == 990);
        assert!(proof.times().verified_at == 1000);
        assert!(proof.times().token_expires_at == 1100);
        let (principal, times) = proof.into_parts();
        let timeline = ontoforge_auth::session::SessionTimeline {
            issued_at: times.issued_at,
            verified_at: times.verified_at,
            token_expires_at: times.token_expires_at,
            created_at: 1000,
            last_activity_at: 1000,
            absolute_expires_at: 3000,
            idle_expires_at: 1500,
            revoked_at: None,
        };
        let evidence = ontoforge_auth::session_identity::SessionIdentityEvidence::capture(
            principal, &timeline, [7; 32], 1000,
        )
        .unwrap();
        assert!(evidence.times() == times);
    }
}

#[tokio::test]
async fn audience_set_requires_explicit_extra_trust_and_matching_present_azp() {
    let key = Key::rsa();
    let login = consumed();
    let cases = [
        (json!("console"), None, true),
        (json!(["console"]), None, true),
        (json!(["console", "console"]), None, true),
        (json!(["console", "api"]), Some(json!("console")), true),
        (
            json!(["console", "api", "api"]),
            Some(json!("console")),
            true,
        ),
        (
            json!(["console", "untrusted"]),
            Some(json!("console")),
            false,
        ),
        (json!(["console", "api"]), None, false),
        (json!(["console", "api"]), Some(json!("other")), false),
        (json!("console"), Some(json!("other")), false),
        (json!("console"), Some(Value::Null), false),
        (json!("console"), Some(json!(["console"])), false),
        (json!("console"), Some(json!(7)), false),
        (json!("console"), Some(json!("console")), true),
        (json!("Console"), None, false),
        (json!("api"), Some(json!("console")), false),
        (json!([]), None, false),
        (json!(["console", ""]), Some(json!("console")), false),
        (json!(["console", 1]), Some(json!("console")), false),
        (Value::Null, None, false),
        (json!(vec!["console"; 128]), None, true),
        (json!(vec!["console"; 129]), None, false),
    ];
    let mut p = policy();
    p.trusted_extra_audiences = vec!["api".into()];
    let validator = ConsoleIdTokenValidator::with_clock(p, key.source(), clock()).unwrap();
    for (aud, azp, accepted) in cases {
        let mut c = claims(&login);
        c["aud"] = aud;
        if let Some(azp) = azp {
            c["azp"] = azp;
        }
        assert!(validator.validate(&key.sign(&c), &login).await.is_ok() == accepted);
    }
    let mut c = claims(&login);
    c.as_object_mut().unwrap().remove("aud");
    assert!(matches!(
        validator.validate(&key.sign(&c), &login).await,
        Err(IdTokenError::Rejected)
    ));
    let validator = ConsoleIdTokenValidator::with_clock(policy(), key.source(), clock()).unwrap();
    c["aud"] = json!(["console", "api"]);
    c["azp"] = json!("console");
    assert!(matches!(
        validator.validate(&key.sign(&c), &login).await,
        Err(IdTokenError::Rejected)
    ));
}

#[tokio::test]
async fn identity_requires_literal_issuer_ascii_subject_and_consumed_nonce() {
    let key = Key::rsa();
    let login = consumed();
    let validator = ConsoleIdTokenValidator::with_clock(policy(), key.source(), clock()).unwrap();
    for field in ["iss", "sub", "nonce"] {
        let mut c = claims(&login);
        c.as_object_mut().unwrap().remove(field);
        assert!(matches!(
            validator.validate(&key.sign(&c), &login).await,
            Err(IdTokenError::Rejected)
        ));
        for value in [Value::Null, json!(7), json!([]), json!("")] {
            c[field] = value;
            assert!(matches!(
                validator.validate(&key.sign(&c), &login).await,
                Err(IdTokenError::Rejected)
            ));
        }
    }
    for (field, value) in [
        ("iss", json!([ISSUER])),
        ("iss", json!("https://issuer.example/")),
        ("iss", json!("https://ISSUER.example")),
        ("sub", json!("é")),
        ("sub", json!("s".repeat(256))),
        ("nonce", json!("x".repeat(64))),
        ("nonce", json!(format!("{}x", login.expose_nonce()))),
    ] {
        let mut c = claims(&login);
        c[field] = value;
        assert!(matches!(
            validator.validate(&key.sign(&c), &login).await,
            Err(IdTokenError::Rejected)
        ));
    }
    let other = consumed();
    assert!(matches!(
        validator.validate(&key.sign(&claims(&login)), &other).await,
        Err(IdTokenError::Rejected)
    ));
    let mut c = claims(&login);
    c["sub"] = json!("s".repeat(255));
    assert!(validator.validate(&key.sign(&c), &login).await.is_ok());
}

#[tokio::test]
async fn dates_are_integral_nonnegative_i64_with_exact_boundaries() {
    let key = Key::rsa();
    let login = consumed();
    let validator = ConsoleIdTokenValidator::with_clock(policy(), key.source(), clock()).unwrap();
    for field in ["iat", "exp", "nbf"] {
        for value in [
            json!(-1),
            json!(1000.0),
            json!(999.9),
            json!("1000"),
            Value::Null,
            json!(true),
            json!(9_223_372_036_854_775_808_u64),
            json!([]),
        ] {
            let mut c = claims(&login);
            c[field] = value;
            assert!(matches!(
                validator.validate(&key.sign(&c), &login).await,
                Err(IdTokenError::Rejected)
            ));
        }
    }
    for field in ["iat", "exp"] {
        let mut c = claims(&login);
        c.as_object_mut().unwrap().remove(field);
        assert!(matches!(
            validator.validate(&key.sign(&c), &login).await,
            Err(IdTokenError::Rejected)
        ));
    }
    for (iat, exp, nbf, accepted) in [
        (1000, 1001, Some(1000), true),
        (0, 1001, Some(0), true),
        (990, 1000, None, false),
        (990, 999, None, false),
        (1001, 1100, None, false),
        (1100, 1100, None, false),
        (1101, 1100, None, false),
        (990, 1100, Some(1001), false),
        (990, i64::MAX, None, true),
    ] {
        let mut c = claims(&login);
        c["iat"] = json!(iat);
        c["exp"] = json!(exp);
        if let Some(nbf) = nbf {
            c["nbf"] = json!(nbf);
        }
        assert!(validator.validate(&key.sign(&c), &login).await.is_ok() == accepted);
    }
}

struct FailedClock(IdTokenError);
impl VerificationClock for FailedClock {
    fn now(&self) -> Result<i64, IdTokenError> {
        Err(self.0)
    }
}

#[tokio::test]
async fn unavailable_or_malformed_clock_is_unavailable() {
    let key = Key::rsa();
    let login = consumed();
    let token = key.sign(&claims(&login));
    let validator = ConsoleIdTokenValidator::with_clock(
        policy(),
        key.source(),
        Clock(Arc::new(AtomicI64::new(-1))),
    )
    .unwrap();
    assert!(matches!(
        validator.validate(&token, &login).await,
        Err(IdTokenError::Unavailable)
    ));
    for error in [IdTokenError::Rejected, IdTokenError::Unavailable] {
        let validator =
            ConsoleIdTokenValidator::with_clock(policy(), key.source(), FailedClock(error))
                .unwrap();
        assert!(matches!(
            validator.validate(&token, &login).await,
            Err(IdTokenError::Unavailable)
        ));
    }
}

#[tokio::test]
async fn header_bounds_algorithm_and_access_token_purpose_reject_before_key_io() {
    let key = Key::rsa();
    let login = consumed();
    let keys = key.source();
    let calls = Arc::clone(&keys.calls);
    let mut p = policy();
    p.algorithms = vec![Algorithm::ES256];
    let validator = ConsoleIdTokenValidator::with_clock(p, keys, clock()).unwrap();
    assert!(matches!(
        validator.validate(&key.sign(&claims(&login)), &login).await,
        Err(IdTokenError::Rejected)
    ));
    assert!(calls.load(Ordering::SeqCst) == 0);
    let keys = key.source();
    let calls = Arc::clone(&keys.calls);
    let validator = ConsoleIdTokenValidator::with_clock(policy(), keys, clock()).unwrap();
    for kid in [None, Some(String::new()), Some("k".repeat(257))] {
        let mut h = key.header();
        h.kid = kid;
        let token = encode(&h, &claims(&login), &key.encoding).unwrap();
        assert!(matches!(
            validator.validate(&token, &login).await,
            Err(IdTokenError::Rejected)
        ));
        assert!(calls.load(Ordering::SeqCst) == 0);
    }
    for typ in [
        "at+jwt",
        "AT+JWT",
        "application/at+jwt",
        "Application/AT+JWT",
    ] {
        let mut h = key.header();
        h.typ = Some(typ.into());
        let token = encode(&h, &claims(&login), &key.encoding).unwrap();
        assert!(matches!(
            validator.validate(&token, &login).await,
            Err(IdTokenError::Rejected)
        ));
        assert!(calls.load(Ordering::SeqCst) == 0);
    }
    let mut c = claims(&login);
    c["padding"] = json!("x".repeat(16384));
    for token in [
        key.sign(&c),
        String::new(),
        "not.jwt".into(),
        "eyJhbGciOiJub25lIiwia2lkIjoidGVzdC1rZXkifQ.e30.".into(),
    ] {
        assert!(matches!(
            validator.validate(&token, &login).await,
            Err(IdTokenError::Rejected)
        ));
        assert!(calls.load(Ordering::SeqCst) == 0);
    }
    for alg in [Algorithm::HS256, Algorithm::HS384, Algorithm::HS512] {
        let mut h = Header::new(alg);
        h.kid = Some("test-key".into());
        let token = encode(&h, &claims(&login), &EncodingKey::from_secret(b"test-only")).unwrap();
        assert!(matches!(
            validator.validate(&token, &login).await,
            Err(IdTokenError::Rejected)
        ));
        assert!(calls.load(Ordering::SeqCst) == 0);
    }
}

#[tokio::test]
async fn clock_observation_follows_awaited_key_and_valid_signature() {
    let key = Key::rsa();
    let login = consumed();
    let c = claims(&login);
    for (at, accepted) in [(1005, true), (1100, false)] {
        let clock = clock();
        let mut keys = key.source();
        keys.advance = Some((Arc::clone(&clock.0), at));
        let validator = ConsoleIdTokenValidator::with_clock(policy(), keys, clock).unwrap();
        let result = validator.validate(&key.sign(&c), &login).await;
        assert!(result.is_ok() == accepted);
        if let Ok(proof) = result {
            assert!(proof.times().verified_at == 1005);
        }
    }
    let validator = ConsoleIdTokenValidator::with_clock(
        policy(),
        key.source(),
        FailedClock(IdTokenError::Unavailable),
    )
    .unwrap();
    let mut token = key.sign(&c).into_bytes();
    let signature = token.iter().rposition(|b| *b == b'.').unwrap() + 1;
    token[signature] = if token[signature] == b'A' { b'B' } else { b'A' };
    let token = String::from_utf8(token).unwrap();
    assert!(matches!(
        validator.validate(&token, &login).await,
        Err(IdTokenError::Rejected)
    ));
}

#[tokio::test]
async fn crypto_and_key_failures_never_fall_back_to_identity() {
    use base64::Engine;
    let key = Key::rsa();
    let login = consumed();
    let token = key.sign(&claims(&login));
    for error in [IdTokenError::Rejected, IdTokenError::Unavailable] {
        let mut keys = key.source();
        keys.failure = Some(error);
        let validator = ConsoleIdTokenValidator::with_clock(policy(), keys, clock()).unwrap();
        assert!(validator.validate(&token, &login).await.err() == Some(error));
    }
    let validator = ConsoleIdTokenValidator::with_clock(policy(), key.source(), clock()).unwrap();
    let mut h = key.header();
    h.kid = Some("unknown".into());
    let unknown = encode(&h, &claims(&login), &key.encoding).unwrap();
    assert!(matches!(
        validator.validate(&unknown, &login).await,
        Err(IdTokenError::Rejected)
    ));
    let mut parts: Vec<String> = token.split('.').map(str::to_owned).collect();
    let mut c = claims(&login);
    c["sub"] = json!("tampered");
    parts[1] =
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(serde_json::to_vec(&c).unwrap());
    assert!(matches!(
        validator.validate(&parts.join("."), &login).await,
        Err(IdTokenError::Rejected)
    ));
    let mut keys = key.source();
    let mut jwk =
        serde_json::to_value(Jwk::from_encoding_key(&key.encoding, key.alg).unwrap()).unwrap();
    // A different RSA modulus of the same size is still a well-formed public key.
    let n = jwk["n"].as_str().unwrap();
    let mut n = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(n)
        .unwrap();
    n[32] ^= 1;
    jwk["n"] = json!(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(n));
    keys.key = Arc::new(DecodingKey::from_jwk(&serde_json::from_value(jwk).unwrap()).unwrap());
    let validator = ConsoleIdTokenValidator::with_clock(policy(), keys, clock()).unwrap();
    assert!(matches!(
        validator.validate(&token, &login).await,
        Err(IdTokenError::Rejected)
    ));
    let mut keys = key.source();
    keys.key = Arc::new(DecodingKey::from_secret(b"test-only-wrong-family"));
    let validator = ConsoleIdTokenValidator::with_clock(policy(), keys, clock()).unwrap();
    assert!(matches!(
        validator.validate(&token, &login).await,
        Err(IdTokenError::Rejected)
    ));
}

#[tokio::test]
async fn mapping_is_literal_and_reuses_all_existing_attribute_types() {
    use ontoforge_engine::config::PrincipalAttrConfig;
    use ontoforge_expr::rowpred::{AttrValue, Scalar};
    use ontoforge_schema::ir::AttrType;
    let key = Key::rsa();
    let login = consumed();
    for namespaced in [false, true] {
        let mut p = policy();
        p.namespace_groups = namespaced;
        p.groups_claim = "roles.groups".into();
        for (name, ty) in [
            ("s", AttrType::String),
            ("i", AttrType::Integer),
            ("b", AttrType::Boolean),
            ("sl", AttrType::StringList),
            ("il", AttrType::IntegerList),
            ("missing", AttrType::String),
            ("null", AttrType::Integer),
        ] {
            p.principal_attrs.insert(
                name.into(),
                PrincipalAttrConfig {
                    claim: format!("literal.{name}"),
                    ty,
                },
            );
        }
        let validator = ConsoleIdTokenValidator::with_clock(p, key.source(), clock()).unwrap();
        let mut c = claims(&login);
        c["roles.groups"] = json!(["reader", "reader"]);
        c["roles"] = json!({"groups": ["wrong-nested"]});
        c["literal.s"] = json!("value");
        c["literal.i"] = json!(42);
        c["literal.b"] = json!(true);
        c["literal.sl"] = json!(["a"]);
        c["literal.il"] = json!([3, 4]);
        c["literal.null"] = Value::Null;
        let proof = validator.validate(&key.sign(&c), &login).await.unwrap();
        let principal = proof.principal();
        let group = if namespaced {
            "https://issuer.example|reader"
        } else {
            "reader"
        };
        assert!(principal.groups.len() == 1 && principal.groups.contains(group));
        for (name, value) in [
            ("s", AttrValue::Scalar(Scalar::String("value".into()))),
            ("i", AttrValue::Scalar(Scalar::Int(42))),
            ("b", AttrValue::Scalar(Scalar::Bool(true))),
            ("sl", AttrValue::List(vec![Scalar::String("a".into())])),
            ("il", AttrValue::List(vec![Scalar::Int(3), Scalar::Int(4)])),
            ("missing", AttrValue::Null),
            ("null", AttrValue::Null),
        ] {
            assert!(principal.attrs.get(name) == &value);
        }
        for (name, bad) in [
            ("literal.s", json!(1)),
            ("literal.i", json!(1.5)),
            ("literal.b", json!("true")),
            ("literal.sl", json!(["a", 2])),
            ("literal.il", json!([1, null])),
            ("roles.groups", json!("reader")),
            ("roles.groups", json!([1])),
        ] {
            let mut bad_claims = c.clone();
            bad_claims[name] = bad;
            assert!(matches!(
                validator.validate(&key.sign(&bad_claims), &login).await,
                Err(IdTokenError::Rejected)
            ));
        }
        c.as_object_mut().unwrap().remove("roles.groups");
        let proof = validator.validate(&key.sign(&c), &login).await.unwrap();
        assert!(proof.principal().groups.is_empty());
    }
}

#[tokio::test]
async fn old_but_unexpired_token_is_not_a_session_eligibility_receipt() {
    let key = Key::rsa();
    let login = consumed();
    let mut c = claims(&login);
    c["iat"] = json!(100);
    let validator = ConsoleIdTokenValidator::with_clock(policy(), key.source(), clock()).unwrap();
    let (principal, times) = validator
        .validate(&key.sign(&c), &login)
        .await
        .unwrap()
        .into_parts();
    assert!(times.issued_at == 100 && times.verified_at == 1000);
    let timeline = ontoforge_auth::session::SessionTimeline {
        issued_at: times.issued_at,
        verified_at: times.verified_at,
        token_expires_at: times.token_expires_at,
        created_at: 1000,
        last_activity_at: 1000,
        absolute_expires_at: 3000,
        idle_expires_at: 1500,
        revoked_at: None,
    };
    assert!(matches!(
        ontoforge_auth::session_identity::SessionIdentityEvidence::capture(
            principal, &timeline, [7; 32], 1000
        ),
        Err(ontoforge_auth::session_identity::IdentityEvidenceError::InvalidTimeline)
    ));
}

#[tokio::test]
async fn diagnostic_surfaces_are_static_and_redacted() {
    let key = Key::rsa();
    let login = consumed();
    let p = policy();
    assert!(format!("{p:?}") == "ConsoleIdTokenPolicy([redacted])");
    let validator = ConsoleIdTokenValidator::with_clock(p, key.source(), clock()).unwrap();
    assert!(format!("{validator:?}") == "ConsoleIdTokenValidator([redacted])");
    let proof = validator
        .validate(&key.sign(&claims(&login)), &login)
        .await
        .unwrap();
    assert!(format!("{proof:?}") == "ValidatedIdToken([redacted])");
    for (error, display, debug) in [
        (
            IdTokenError::Rejected,
            "console ID-token rejected",
            "Rejected",
        ),
        (
            IdTokenError::Unavailable,
            "console ID-token verification unavailable",
            "Unavailable",
        ),
    ] {
        assert!(error.to_string() == display && format!("{error:?}") == debug);
        assert!(std::error::Error::source(&error).is_none());
    }
    let mut p = policy();
    p.issuer = "bad-secret-input".into();
    let error = ConsoleIdTokenValidator::with_clock(p, key.source(), clock()).unwrap_err();
    assert!(error.to_string() == "invalid console ID-token policy");
    assert!(format!("{error:?}") == "IdTokenConfigError");
    assert!(std::error::Error::source(&error).is_none());
}

#[test]
fn issuer_rejects_even_empty_userinfo_without_requiring_url_reserialization() {
    let key = Key::rsa();
    for issuer in [
        "https://@issuer.example",
        "https://:password@issuer.example",
    ] {
        let mut p = policy();
        p.issuer = issuer.into();
        assert!(ConsoleIdTokenValidator::with_clock(p, key.source(), clock()).is_err());
    }
    for issuer in [
        ISSUER,
        "https://issuer.example:443",
        "https://issuer.example/path@name",
        "https://issuer.example/%61",
        "https://ISSUER.example/path",
    ] {
        let mut p = policy();
        p.issuer = issuer.into();
        assert!(ConsoleIdTokenValidator::with_clock(p, key.source(), clock()).is_ok());
    }
}

#[tokio::test]
async fn production_adapters_are_available_without_network_or_clock_overrides() {
    use ontoforge_auth::authn::jwks::{JwksCache, JwksPolicy};
    use ontoforge_auth::authn::signing_keys::SigningAlgorithms;
    use ontoforge_auth::console_id_token::SystemVerificationClock;
    fn assert_source<T: VerificationKeySource>() {}
    assert_source::<JwksCache>();
    assert!(SystemVerificationClock.now().unwrap() >= 0);
    let key = Key::rsa();
    let login = consumed();
    let mut c = claims(&login);
    c["iat"] = json!(0);
    c["exp"] = json!(i64::MAX);
    let validator = ConsoleIdTokenValidator::new(policy(), key.source()).unwrap();
    assert!(validator.validate(&key.sign(&c), &login).await.is_ok());
    let cache = JwksCache::new(
        reqwest::Url::parse("https://invalid.example/jwks").unwrap(),
        reqwest::Client::new(),
        JwksPolicy::default(),
        SigningAlgorithms::new(&[Algorithm::RS256, Algorithm::ES256]).unwrap(),
    );
    let validator = ConsoleIdTokenValidator::new(policy(), cache).unwrap();
    // Invalid header is rejected without any HTTP request.
    assert!(matches!(
        validator.validate("invalid", &login).await,
        Err(IdTokenError::Rejected)
    ));
}

#[tokio::test]
async fn ordinary_typ_and_header_key_material_do_not_select_trust() {
    fn assert_send<T: Send>(_: T) {}
    let key = Key::rsa();
    let login = consumed();
    let validator = ConsoleIdTokenValidator::with_clock(policy(), key.source(), clock()).unwrap();
    let foreign = Key {
        alg: Algorithm::ES256,
        encoding: EncodingKey::from_ec_pem(include_bytes!("data/oidc_es256.pem")).unwrap(),
    };
    for typ in [None, Some("JWT"), Some("opaque-type")] {
        let mut h = key.header();
        h.typ = typ.map(str::to_owned);
        h.jku = Some("https://untrusted.invalid/jwks".into());
        h.x5u = Some("https://untrusted.invalid/certificate".into());
        h.jwk = Some(Jwk::from_encoding_key(&foreign.encoding, foreign.alg).unwrap());
        h.x5c = Some(vec!["not-a-certificate".into()]);
        let token = encode(&h, &claims(&login), &key.encoding).unwrap();
        assert_send(validator.validate(&token, &login));
        assert!(validator.validate(&token, &login).await.is_ok());
    }
    // Header-carried correct key cannot rescue a configured wrong key.
    let mut keys = key.source();
    keys.key = foreign.source().key;
    let validator = ConsoleIdTokenValidator::with_clock(policy(), keys, clock()).unwrap();
    let mut h = key.header();
    h.jwk = Some(Jwk::from_encoding_key(&key.encoding, key.alg).unwrap());
    let token = encode(&h, &claims(&login), &key.encoding).unwrap();
    assert!(matches!(
        validator.validate(&token, &login).await,
        Err(IdTokenError::Rejected)
    ));
}

#[tokio::test]
async fn malformed_headers_and_exact_input_boundaries_are_admitted_before_io() {
    use base64::Engine;
    let key = Key::rsa();
    let login = consumed();
    let keys = key.source();
    let calls = Arc::clone(&keys.calls);
    let validator = ConsoleIdTokenValidator::with_clock(policy(), keys, clock()).unwrap();
    for h in [
        json!({"alg":"none","kid":"test-key"}),
        json!({"alg":"unknown","kid":"test-key"}),
        json!({"alg":"RS256","kid":7}),
        json!({"kid":"test-key"}),
        json!([]),
    ] {
        let h = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .encode(serde_json::to_vec(&h).unwrap());
        assert!(matches!(
            validator.validate(&format!("{h}.e30.eA"), &login).await,
            Err(IdTokenError::Rejected)
        ));
        assert!(calls.load(Ordering::SeqCst) == 0);
    }
    for len in [1, 256] {
        let mut h = key.header();
        h.kid = Some("k".repeat(len));
        let token = encode(&h, &claims(&login), &key.encoding).unwrap();
        assert!(matches!(
            validator.validate(&token, &login).await,
            Err(IdTokenError::Rejected)
        ));
    }
    assert!(calls.load(Ordering::SeqCst) == 2); // Accepted header, unknown kid.
    let mut c = claims(&login);
    c["padding"] = json!("");
    let mut exact = None;
    'search: for typ in ["JWT", "JWTx", "JWTxx"] {
        let mut h = key.header();
        h.typ = Some(typ.into());
        let empty = encode(&h, &c, &key.encoding).unwrap();
        let overhead = empty.len() - empty.split('.').nth(1).unwrap().len();
        for padding in 11500..12200 {
            c["padding"] = json!("x".repeat(padding));
            let encoded = base64::engine::general_purpose::URL_SAFE_NO_PAD
                .encode(serde_json::to_vec(&c).unwrap());
            if encoded.len() + overhead == 16384 {
                exact = Some(encode(&h, &c, &key.encoding).unwrap());
                break 'search;
            }
        }
        c["padding"] = json!("");
    }
    let token = exact.expect("test fixture must reach exact input limit");
    assert!(token.len() == 16384);
    assert!(validator.validate(&token, &login).await.is_ok());
    let before = calls.load(Ordering::SeqCst);
    assert!(matches!(
        validator.validate(&format!("{token}x"), &login).await,
        Err(IdTokenError::Rejected)
    ));
    assert!(calls.load(Ordering::SeqCst) == before);
}

#[test]
fn constructors_do_not_sample_clock_or_resolve_keys() {
    struct NeverClock;
    impl VerificationClock for NeverClock {
        fn now(&self) -> Result<i64, IdTokenError> {
            panic!("constructor sampled clock")
        }
    }
    let key = Key::rsa();
    let keys = key.source();
    let calls = Arc::clone(&keys.calls);
    assert!(ConsoleIdTokenValidator::with_clock(policy(), keys, NeverClock).is_ok());
    assert!(calls.load(Ordering::SeqCst) == 0);
    let mut p = policy();
    p.issuer.clear();
    let keys = key.source();
    let calls = Arc::clone(&keys.calls);
    assert!(ConsoleIdTokenValidator::with_clock(p, keys, NeverClock).is_err());
    assert!(calls.load(Ordering::SeqCst) == 0);
}
