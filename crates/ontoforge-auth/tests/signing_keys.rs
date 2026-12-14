use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use jsonwebtoken::jwk::Jwk;
use jsonwebtoken::{Algorithm, EncodingKey, Header, Validation, decode, encode};
use ontoforge_auth::authn::signing_keys::{SigningAlgorithms, SigningKeySet};
use serde_json::{Value, json};

fn encoding(alg: Algorithm) -> EncodingKey {
    if alg == Algorithm::ES256 {
        EncodingKey::from_ec_pem(include_bytes!("data/oidc_es256.pem")).unwrap()
    } else {
        EncodingKey::from_rsa_pem(include_bytes!("data/oidc_rs256.pem")).unwrap()
    }
}

fn public_key(kid: &str, alg: Algorithm) -> Value {
    let mut jwk = Jwk::from_encoding_key(&encoding(alg), alg).unwrap();
    jwk.common.key_id = Some(kid.into());
    serde_json::to_value(jwk).unwrap()
}

fn key_set(keys: &[Value], algorithms: &[Algorithm]) -> SigningKeySet {
    let body = serde_json::to_vec(&json!({"keys": keys})).unwrap();
    SigningKeySet::parse(
        &body,
        &SigningAlgorithms::new(algorithms).unwrap(),
        body.len(),
    )
    .unwrap()
}

#[test]
fn trusted_algorithms_require_nonempty_asymmetric_configuration() {
    assert!(SigningAlgorithms::new(&[]).is_err());
    for alg in [Algorithm::HS256, Algorithm::HS384, Algorithm::HS512] {
        assert!(SigningAlgorithms::new(&[Algorithm::RS256, alg]).is_err());
    }
    for alg in [
        Algorithm::RS256,
        Algorithm::RS384,
        Algorithm::RS512,
        Algorithm::PS256,
        Algorithm::PS384,
        Algorithm::PS512,
        Algorithm::ES256,
        Algorithm::ES384,
        Algorithm::EdDSA,
    ] {
        assert!(SigningAlgorithms::new(&[alg, alg]).is_ok());
    }
}

#[test]
fn admitted_public_keys_verify_real_rsa_and_ec_signatures() {
    for alg in [
        Algorithm::RS256,
        Algorithm::RS384,
        Algorithm::RS512,
        Algorithm::PS256,
        Algorithm::PS384,
        Algorithm::PS512,
        Algorithm::ES256,
    ] {
        let keys = key_set(&[public_key("signing", alg)], &[alg]);
        let key = keys.key("signing", alg).expect("admitted signing key");
        let claims = json!({"exp": 4_000_000_000_u64, "sub": "test"});
        let token = encode(&Header::new(alg), &claims, &encoding(alg)).unwrap();
        let verified = decode::<Value>(&token, &key, &Validation::new(alg)).unwrap();
        assert_eq!(verified.claims, claims);
        assert!(keys.key("unknown", alg).is_none());
    }
}

#[test]
fn present_key_ops_must_be_exactly_verify() {
    let original = public_key("ops", Algorithm::RS256);
    for ops in [
        json!(null),
        json!(true),
        json!(7),
        json!("verify"),
        json!({}),
        json!([]),
        json!(["sign"]),
        json!(["verify", "verify"]),
        json!(["sign", "verify"]),
        json!(["verify", "sign"]),
        json!(["verify", "encrypt"]),
        json!(["verify", "unknown"]),
        json!(["encrypt"]),
        json!(["decrypt"]),
        json!(["wrapKey"]),
        json!(["unwrapKey"]),
        json!(["deriveKey"]),
        json!(["deriveBits"]),
        json!(["unknown"]),
        json!(["Verify"]),
        json!([null]),
        json!([1]),
        json!([true]),
        json!([{}]),
    ] {
        let mut entry = original.clone();
        entry["key_ops"] = ops;
        assert!(
            key_set(&[entry], &[Algorithm::RS256])
                .key("ops", Algorithm::RS256)
                .is_none()
        );
    }
    for ops in [None, Some(json!(["verify"]))] {
        let mut entry = original.clone();
        entry.as_object_mut().unwrap().remove("key_ops");
        if let Some(ops) = ops {
            entry["key_ops"] = ops;
        }
        assert!(
            key_set(&[entry], &[Algorithm::RS256])
                .key("ops", Algorithm::RS256)
                .is_some()
        );
    }
}

#[test]
fn explicit_use_and_alg_are_not_lossily_treated_as_absent() {
    let original = public_key("metadata", Algorithm::RS256);
    for (field, values) in [
        (
            "use",
            vec![
                json!(null),
                json!("enc"),
                json!("unknown"),
                json!("SIG"),
                json!(""),
                json!(1),
                json!(false),
                json!([]),
                json!({"sig": null}),
            ],
        ),
        (
            "alg",
            vec![
                json!(null),
                json!("RSA-OAEP"),
                json!("RSA1_5"),
                json!("A256GCM"),
                json!("HS256"),
                json!("none"),
                json!("ES512"),
                json!("unknown"),
                json!(""),
                json!("rs256"),
                json!(1),
                json!(true),
                json!([]),
                json!({"RS256": null}),
            ],
        ),
    ] {
        for value in values {
            let mut entry = original.clone();
            entry[field] = value;
            assert!(
                key_set(&[entry], &[Algorithm::RS256])
                    .key("metadata", Algorithm::RS256)
                    .is_none()
            );
        }
    }
    for usage in [None, Some(json!("sig"))] {
        let mut entry = original.clone();
        entry.as_object_mut().unwrap().remove("use");
        if let Some(usage) = usage {
            entry["use"] = usage;
        }
        assert!(
            key_set(&[entry], &[Algorithm::RS256])
                .key("metadata", Algorithm::RS256)
                .is_some()
        );
    }
}

#[test]
fn omitted_algorithm_binds_only_to_unique_compatible_trusted_choice() {
    let mut rsa = public_key("rsa", Algorithm::RS256);
    rsa.as_object_mut().unwrap().remove("alg");
    for algorithms in [
        vec![Algorithm::RS256],
        vec![Algorithm::RS256, Algorithm::RS256],
        vec![Algorithm::ES256, Algorithm::RS256],
    ] {
        let keys = key_set(&[rsa.clone()], &algorithms);
        assert!(keys.key("rsa", Algorithm::RS256).is_some());
        assert!(keys.key("rsa", Algorithm::PS256).is_none());
        assert!(keys.key("rsa", Algorithm::ES256).is_none());
    }
    for algorithms in [
        vec![Algorithm::ES256],
        vec![Algorithm::RS256, Algorithm::PS256],
        vec![Algorithm::PS256, Algorithm::RS256],
    ] {
        let keys = key_set(&[rsa.clone()], &algorithms);
        assert!(keys.key("rsa", Algorithm::RS256).is_none());
        assert!(keys.key("rsa", Algorithm::PS256).is_none());
    }
    let mut ec = public_key("ec", Algorithm::ES256);
    ec.as_object_mut().unwrap().remove("alg");
    let keys = key_set(
        &[ec],
        &[Algorithm::ES384, Algorithm::ES256, Algorithm::RS256],
    );
    assert!(keys.key("ec", Algorithm::ES256).is_some());
    assert!(keys.key("ec", Algorithm::ES384).is_none());
    let declared = public_key("rsa", Algorithm::RS256);
    assert!(
        key_set(&[declared], &[Algorithm::PS256])
            .key("rsa", Algorithm::PS256)
            .is_none()
    );
}

#[test]
fn rsa_parameters_are_canonical_minimal_unsigned_and_actual_2048_to_8192_bits() {
    let original = public_key("rsa", Algorithm::RS256);
    let mut low_high_bit = vec![0xff; 256];
    low_high_bit[0] = 0x7f;
    let mut leading_zero = vec![0xff; 257];
    leading_zero[0] = 0;
    for n in [
        vec![],
        vec![0; 256],
        vec![0xff; 255],
        low_high_bit,
        leading_zero,
        vec![0x80; 1025],
    ] {
        let mut entry = original.clone();
        entry["n"] = json!(URL_SAFE_NO_PAD.encode(n));
        assert!(
            key_set(&[entry], &[Algorithm::RS256])
                .key("rsa", Algorithm::RS256)
                .is_none()
        );
    }
    for len in [256, 1024] {
        let mut entry = original.clone();
        entry["n"] = json!(URL_SAFE_NO_PAD.encode(vec![0x80; len]));
        assert!(
            key_set(&[entry], &[Algorithm::RS256])
                .key("rsa", Algorithm::RS256)
                .is_some()
        );
    }
    for field in ["n", "e"] {
        for value in [
            json!(""),
            json!("AA"),
            json!("AAEAAQ"),
            json!("AQ=="),
            json!("AR"),
            json!("+w"),
            json!("/w"),
            json!(" AQAB"),
            json!(null),
            json!(7),
            json!([]),
            json!({}),
        ] {
            let mut entry = original.clone();
            entry[field] = value;
            assert!(
                key_set(&[entry], &[Algorithm::RS256])
                    .key("rsa", Algorithm::RS256)
                    .is_none()
            );
        }
        let mut entry = original.clone();
        entry.as_object_mut().unwrap().remove(field);
        assert!(
            key_set(&[entry], &[Algorithm::RS256])
                .key("rsa", Algorithm::RS256)
                .is_none()
        );
    }
}

#[test]
fn curve_parameters_have_exact_canonical_lengths() {
    // P-384 and Ed25519 here exercise shape/selection only, not curve mathematics.
    for (kty, crv, alg, length) in [
        ("EC", "P-256", Algorithm::ES256, 32),
        ("EC", "P-384", Algorithm::ES384, 48),
        ("OKP", "Ed25519", Algorithm::EdDSA, 32),
    ] {
        let mut original = json!({
            "kid": "curve", "kty": kty, "crv": crv,
            "x": URL_SAFE_NO_PAD.encode(vec![1; length]),
        });
        if kty == "EC" {
            original["y"] = json!(URL_SAFE_NO_PAD.encode(vec![2; length]));
        }
        for declared in [false, true] {
            let mut entry = original.clone();
            if declared {
                entry["alg"] = json!(alg);
            }
            assert!(
                key_set(
                    &[entry],
                    &[Algorithm::ES256, Algorithm::ES384, Algorithm::EdDSA]
                )
                .key("curve", alg)
                .is_some()
            );
        }
        let fields: &[&str] = if kty == "EC" { &["x", "y"] } else { &["x"] };
        for &field in fields {
            for value in [
                json!(""),
                json!(URL_SAFE_NO_PAD.encode(vec![1; length - 1])),
                json!(URL_SAFE_NO_PAD.encode(vec![1; length + 1])),
                json!(format!("{}=", original[field].as_str().unwrap())),
                json!(null),
                json!(true),
                json!(1),
                json!([]),
                json!({}),
            ] {
                let mut entry = original.clone();
                entry[field] = value;
                assert!(key_set(&[entry], &[alg]).key("curve", alg).is_none());
            }
            let mut entry = original.clone();
            entry.as_object_mut().unwrap().remove(field);
            assert!(key_set(&[entry], &[alg]).key("curve", alg).is_none());
        }
    }
}

#[test]
fn registered_private_parameters_are_rejected_even_when_null() {
    for alg in [Algorithm::RS256, Algorithm::ES256] {
        let original = public_key("private", alg);
        for field in ["d", "p", "q", "dp", "dq", "qi", "oth", "k"] {
            for value in [json!(null), json!("private-test-marker"), json!([])] {
                let mut entry = original.clone();
                entry[field] = value;
                assert!(key_set(&[entry], &[alg]).key("private", alg).is_none());
            }
        }
    }
}

#[test]
fn all_eligible_duplicate_kids_drop_independently_of_order() {
    let rsa = public_key("duplicate", Algorithm::RS256);
    let ec = public_key("duplicate", Algorithm::ES256);
    for entries in [
        vec![rsa.clone(), rsa.clone()],
        vec![rsa.clone(), ec.clone()],
        vec![ec.clone(), rsa.clone()],
        vec![rsa.clone(), ec, rsa.clone()],
    ] {
        let keys = key_set(&entries, &[Algorithm::RS256, Algorithm::ES256]);
        assert!(keys.key("duplicate", Algorithm::RS256).is_none());
        assert!(keys.key("duplicate", Algorithm::ES256).is_none());
    }
    let mut invalid = rsa.clone();
    invalid["key_ops"] = json!(["encrypt"]);
    for entries in [vec![invalid.clone(), rsa.clone()], vec![rsa, invalid]] {
        assert!(
            key_set(&entries, &[Algorithm::RS256])
                .key("duplicate", Algorithm::RS256)
                .is_some()
        );
    }
}

#[test]
fn conflicting_material_aliases_drop_after_duplicate_kids() {
    let rsa = public_key("pkcs", Algorithm::RS256);
    let pss = public_key("pss", Algorithm::PS256);
    let same = public_key("same", Algorithm::RS256);
    let other = public_key("ec", Algorithm::ES256);
    let algorithms = [Algorithm::RS256, Algorithm::PS256, Algorithm::ES256];
    for entries in [
        vec![rsa.clone(), pss.clone(), same.clone(), other.clone()],
        vec![same.clone(), pss.clone(), rsa.clone(), other],
    ] {
        let keys = key_set(&entries, &algorithms);
        assert!(keys.key("pkcs", Algorithm::RS256).is_none());
        assert!(keys.key("pss", Algorithm::PS256).is_none());
        assert!(keys.key("same", Algorithm::RS256).is_none());
        assert!(keys.key("ec", Algorithm::ES256).is_some());
    }
    let keys = key_set(&[rsa.clone(), same], &algorithms);
    assert!(keys.key("pkcs", Algorithm::RS256).is_some());
    assert!(keys.key("same", Algorithm::RS256).is_some());
    // The duplicated PSS kid is removed before material-alias conflicts are assessed.
    let keys = key_set(&[rsa, pss.clone(), pss], &algorithms);
    assert!(keys.key("pkcs", Algorithm::RS256).is_some());
    assert!(keys.key("pss", Algorithm::PS256).is_none());
}

#[test]
fn rsa_binding_blocks_pss_even_when_the_same_material_can_verify_it() {
    let keys = key_set(
        &[public_key("bound", Algorithm::RS256)],
        &[Algorithm::RS256, Algorithm::PS256],
    );
    let key = keys.key("bound", Algorithm::RS256).unwrap();
    let claims = json!({"exp": 4_000_000_000_u64});
    for alg in [Algorithm::RS256, Algorithm::PS256] {
        let token = encode(&Header::new(alg), &claims, &encoding(alg)).unwrap();
        // Crypto accepts both formats using the same public material; selection must not.
        assert!(decode::<Value>(&token, &key, &Validation::new(alg)).is_ok());
    }
    assert!(keys.key("bound", Algorithm::PS256).is_none());
    assert!(keys.key("bound", Algorithm::RS384).is_none());
    assert!(keys.key("bound", Algorithm::HS256).is_none());
    let pss_keys = key_set(
        &[public_key("bound", Algorithm::PS256)],
        &[Algorithm::RS256, Algorithm::PS256],
    );
    assert!(pss_keys.key("bound", Algorithm::PS256).is_some());
    assert!(pss_keys.key("bound", Algorithm::RS256).is_none());
}

#[test]
fn raw_key_type_kid_curve_and_declared_algorithm_must_match() {
    let rsa = public_key("typed", Algorithm::RS256);
    for field in ["kid", "kty"] {
        for value in [
            json!(null),
            json!(7),
            json!(false),
            json!([]),
            json!({"RSA": null}),
        ] {
            let mut entry = rsa.clone();
            entry[field] = value;
            assert!(
                key_set(&[entry], &[Algorithm::RS256])
                    .key("typed", Algorithm::RS256)
                    .is_none()
            );
        }
        let mut entry = rsa.clone();
        entry.as_object_mut().unwrap().remove(field);
        assert!(
            key_set(&[entry], &[Algorithm::RS256])
                .key("typed", Algorithm::RS256)
                .is_none()
        );
    }
    for kty in ["oct", "rsa", "", "unknown", "EC", "OKP"] {
        let mut entry = rsa.clone();
        entry["kty"] = json!(kty);
        assert!(
            key_set(&[entry], &[Algorithm::RS256])
                .key("typed", Algorithm::RS256)
                .is_none()
        );
    }
    let ec = public_key("typed", Algorithm::ES256);
    let okp = json!({
        "kid": "typed", "kty": "OKP", "crv": "Ed25519",
        "x": URL_SAFE_NO_PAD.encode([0; 32]),
    });
    for (original, alg, bad_curves) in [
        (
            ec.clone(),
            Algorithm::ES256,
            vec!["P-384", "P-521", "Ed25519", "p-256", "unknown", ""],
        ),
        (
            okp.clone(),
            Algorithm::EdDSA,
            vec!["P-256", "P-384", "P-521", "X25519", "Ed448", ""],
        ),
    ] {
        for value in bad_curves.into_iter().map(|s| json!(s)).chain([
            json!(null),
            json!(7),
            json!(true),
            json!([]),
            json!({"P-256": null}),
            json!({"Ed25519": null}),
        ]) {
            let mut entry = original.clone();
            entry["crv"] = value;
            assert!(key_set(&[entry], &[alg]).key("typed", alg).is_none());
        }
        let mut entry = original;
        entry.as_object_mut().unwrap().remove("crv");
        assert!(key_set(&[entry], &[alg]).key("typed", alg).is_none());
    }
    for (mut entry, declared) in [
        (rsa, Algorithm::ES256),
        (ec, Algorithm::ES384),
        (okp.clone(), Algorithm::ES256),
    ] {
        entry["alg"] = json!(declared);
        assert!(
            key_set(&[entry], &[declared])
                .key("typed", declared)
                .is_none()
        );
    }
    for field in ["d", "p", "q", "dp", "dq", "qi", "oth", "k"] {
        let mut entry = okp.clone();
        entry[field] = json!(null);
        assert!(
            key_set(&[entry], &[Algorithm::EdDSA])
                .key("typed", Algorithm::EdDSA)
                .is_none()
        );
    }
}

#[test]
fn bounded_documents_distinguish_failure_from_successful_empty_and_mixed_sets() {
    let policy = SigningAlgorithms::new(&[Algorithm::RS256]).unwrap();
    for body in [
        b"".as_slice(),
        b"{",
        b"null",
        b"[]",
        b"true",
        b"7",
        b"{}",
        br#"{"keys":null}"#,
        br#"{"keys":{}}"#,
        br#"{"keys":"invalid"}"#,
        br#"{"keys":[]} trailing"#,
    ] {
        assert!(SigningKeySet::parse(body, &policy, body.len()).is_err());
    }
    for body in [
        br#"{"keys":[]}"#.as_slice(),
        br#"{"keys":[null,1,"key",[],{},true]}"#,
        br#"{"keys":null,"keys":[]}"#,
    ] {
        let keys = SigningKeySet::parse(body, &policy, body.len()).unwrap();
        assert!(keys.key("missing", Algorithm::RS256).is_none());
        assert!(SigningKeySet::parse(body, &policy, body.len() - 1).is_err());
        assert!(SigningKeySet::parse(body, &policy, 0).is_err());
    }
    let original = public_key("survivor", Algorithm::RS256);
    let mut invalid = original.clone();
    invalid["use"] = json!("enc");
    let keys = key_set(&[json!(null), invalid, original], &[Algorithm::RS256]);
    assert!(keys.key("survivor", Algorithm::RS256).is_some());
    assert!(SigningKeySet::default().key("", Algorithm::RS256).is_none());
}

#[test]
fn opaque_empty_kid_optional_metadata_and_unknown_members_remain_compatible() {
    let mut entry = public_key("", Algorithm::RS256);
    for name in ["alg", "use", "key_ops"] {
        entry.as_object_mut().unwrap().remove(name);
    }
    entry["unknown_extension"] = json!({"opaque": ["test"]});
    let keys = key_set(&[entry], &[Algorithm::RS256]);
    assert!(keys.key("", Algorithm::RS256).is_some());
    assert!(keys.key(" ", Algorithm::RS256).is_none());
    // JSON duplicate members preserve the existing Value last-wins behavior.
    let mut entry = public_key("last", Algorithm::RS256);
    entry.as_object_mut().unwrap().remove("use");
    // Use raw JSON rather than a Value to retain duplicate member names.
    let raw = format!(
        r#"{{"keys":[{{"use":"enc","use":"sig",{}]}}"#,
        &entry.to_string()[1..]
    );
    assert!(
        SigningKeySet::parse(
            raw.as_bytes(),
            &SigningAlgorithms::new(&[Algorithm::RS256]).unwrap(),
            raw.len()
        )
        .unwrap()
        .key("last", Algorithm::RS256)
        .is_some()
    );
}

#[test]
fn diagnostics_are_static_and_redact_provider_material_and_configuration() {
    let policy = SigningAlgorithms::new(&[Algorithm::RS256]).unwrap();
    assert_eq!(format!("{policy:?}"), format!("{:?}", policy.clone()));
    assert!(!format!("{policy:?}").contains("RS256"));
    let config_error = SigningAlgorithms::new(&[]).unwrap_err();
    let hmac_error = SigningAlgorithms::new(&[Algorithm::HS256]).unwrap_err();
    assert_eq!(config_error.to_string(), hmac_error.to_string());
    assert!(!format!("{config_error:?}").contains("HS256"));
    let keys = key_set(
        &[public_key("provider-private-marker", Algorithm::RS256)],
        &[Algorithm::RS256],
    );
    let debug = format!("{keys:?}");
    assert_eq!(debug, format!("{:?}", SigningKeySet::default()));
    assert!(!debug.contains("provider-private-marker"));
    let malformed = SigningKeySet::parse(b"provider-private-marker", &policy, 100).unwrap_err();
    let oversized = SigningKeySet::parse(b"{}", &policy, 1).unwrap_err();
    assert_eq!(malformed.to_string(), oversized.to_string());
    assert!(!format!("{malformed:?} {malformed}").contains("provider-private-marker"));
}

#[test]
fn authenticator_rejects_empty_algorithms_before_client_or_ca_file_work() {
    use camino::Utf8Path;
    use ontoforge_auth::{Authenticator, AuthnError};
    use ontoforge_engine::config::AuthConfig;

    for ca_file in [None, Some("nonexistent-provider-ca.pem")] {
        let mut oidc = json!({
            "issuer": "https://invalid.example",
            "audience": "test",
            "jwks_uri": "https://invalid.example/jwks",
            "algorithms": [],
        });
        if let Some(file) = ca_file {
            oidc["ca_file"] = json!(file);
        }
        let config: AuthConfig = serde_json::from_value(json!({"oidc": [oidc]})).unwrap();
        let result = Authenticator::from_config(&config, Utf8Path::new("."));
        assert!(matches!(result, Err(AuthnError::Config(ref reason))
            if reason.contains("signing algorithms")));
    }
}

#[tokio::test]
async fn cache_rejects_unconfigured_algorithms_before_clock_or_network() {
    use ontoforge_auth::AuthnError;
    use ontoforge_auth::authn::jwks::{Clock, JwksCache, JwksPolicy};
    use std::sync::Arc;
    use std::time::Instant;

    struct NeverClock;
    impl Clock for NeverClock {
        fn now(&self) -> Instant {
            panic!("an unconfigured algorithm must not consult time or fetch");
        }
    }
    let cache = JwksCache::with_clock(
        reqwest::Url::parse("https://invalid.example/jwks").unwrap(),
        reqwest::Client::new(),
        JwksPolicy::default(),
        SigningAlgorithms::new(&[Algorithm::RS256]).unwrap(),
        Arc::new(NeverClock),
    );
    for alg in [
        Algorithm::PS256,
        Algorithm::RS384,
        Algorithm::ES256,
        Algorithm::EdDSA,
        Algorithm::HS256,
    ] {
        assert!(matches!(
            cache.key("untrusted", alg).await,
            Err(AuthnError::UnknownKey)
        ));
    }
}

#[test]
fn noncanonical_curve_spellings_cannot_be_admitted_as_material_aliases() {
    // 32 zero bytes end in 'A'; 'B' sets unused trailing bits without changing
    // decoded bytes in a permissive decoder. This module must reject that spelling.
    let canonical = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
    let noncanonical = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAB";
    for (kty, crv, alg) in [
        ("EC", "P-256", Algorithm::ES256),
        ("OKP", "Ed25519", Algorithm::EdDSA),
    ] {
        let original = json!({
            "kty": kty, "crv": crv, "kid": "canonical",
            "x": canonical, "y": canonical,
        });
        assert!(
            key_set(std::slice::from_ref(&original), &[alg])
                .key("canonical", alg)
                .is_some()
        );
        let fields: &[&str] = if kty == "EC" { &["x", "y"] } else { &["x"] };
        for &field in fields {
            let mut invalid = original.clone();
            invalid[field] = json!(noncanonical);
            let keys = key_set(&[invalid, original.clone()], &[alg]);
            assert!(keys.key("canonical", alg).is_some());
        }
    }
}

#[test]
fn compatible_material_aliases_ignore_metadata_order_and_ineligible_siblings() {
    let declared = public_key("declared", Algorithm::RS256);
    let mut omitted = declared.clone();
    omitted["kid"] = json!("omitted");
    for field in ["use", "alg", "key_ops"] {
        omitted.as_object_mut().unwrap().remove(field);
    }
    let mut reordered = serde_json::Map::new();
    for (name, value) in omitted.as_object().unwrap().iter().rev() {
        reordered.insert(name.clone(), value.clone());
    }
    let mut incompatible = public_key("declared", Algorithm::ES256);
    incompatible["alg"] = json!("RS256");
    let keys = key_set(
        &[declared, Value::Object(reordered), incompatible],
        &[Algorithm::RS256],
    );
    assert!(keys.key("declared", Algorithm::RS256).is_some());
    assert!(keys.key("omitted", Algorithm::RS256).is_some());
}
