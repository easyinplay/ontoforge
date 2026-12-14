use jsonwebtoken::Algorithm;
use ontoforge_auth::console_discovery::{
    ClientAuthMethod, DiscoveryPolicy, MAX_DISCOVERY_DOC_BYTES, PkceSupport,
};
use serde_json::{Value, json};

const ISSUER: &str = "https://idp.example/tenant";
const JWKS: &str = "https://idp.example/keys?set=console";

fn metadata(issuer: &str) -> Value {
    json!({
        "issuer": issuer,
        "authorization_endpoint": "https://idp.example/authorize?hint=a%2Bb&hint=c",
        "token_endpoint": "https://idp.example/token?hint=%2f",
        "jwks_uri": JWKS,
        "response_types_supported": ["code"],
        "subject_types_supported": ["public"],
        "id_token_signing_alg_values_supported": ["RS256"],
        "code_challenge_methods_supported": ["S256"]
    })
}

fn bytes(document: &Value) -> Vec<u8> {
    serde_json::to_vec(document).unwrap()
}

fn policy(issuer: &str) -> DiscoveryPolicy {
    DiscoveryPolicy::new(
        issuer,
        JWKS,
        &[],
        &[Algorithm::RS256],
        ClientAuthMethod::Basic,
        false,
    )
    .unwrap()
}

#[test]
fn discovery_appends_to_the_tenant_and_removes_one_literal_slash() {
    for (issuer, expected) in [
        ("https://idp.example", "https://idp.example"),
        (ISSUER, ISSUER),
        ("https://idp.example/tenant/", ISSUER),
        (
            "https://idp.example/tenant//",
            "https://idp.example/tenant/",
        ),
    ] {
        assert_eq!(
            policy(issuer).discovery_url().as_str(),
            format!("{expected}/.well-known/openid-configuration")
        );
    }
}

#[test]
fn rejects_repaired_or_unsafe_configured_urls_and_bounds_inputs() {
    let make = |issuer, jwks| {
        DiscoveryPolicy::new(
            issuer,
            jwks,
            &[],
            &[Algorithm::RS256],
            ClientAuthMethod::Basic,
            false,
        )
    };
    for bad in [
        "http://idp.example",
        "//idp.example",
        "https:/idp.example",
        "https:////idp.example",
        "https:///idp.example",
        "https://",
        "https://?x",
        "https://@idp.example",
        "https://user:secret@idp.example",
        "https://idp.example/#",
        " https://idp.example",
        "https://idp.exa\tmple",
        "https://idp.example/\u{7f}",
        "https://idp.example/\u{a0}",
        "https://idp.example\\x",
    ] {
        assert!(make(bad, JWKS).is_err(), "issuer: {bad:?}");
        assert!(make(ISSUER, bad).is_err(), "JWKS: {bad:?}");
    }
    for bad in ["https://idp.example/?", "https://idp.example/a|b"] {
        assert!(make(bad, JWKS).is_err(), "issuer: {bad}");
    }
    let base = "https://idp.example/";
    let boundary = format!("{base}{}", "a".repeat(4096 - base.len()));
    assert!(make(&boundary, &boundary).is_ok());
    let over = format!("{boundary}a");
    assert!(make(&over, JWKS).is_err());
    assert!(make(ISSUER, &over).is_err());
}

#[test]
fn matches_only_the_decoded_literal_issuer_and_retains_endpoint_queries() {
    let literal = "https://IDP.example:443/tenant/";
    let policy = policy(literal);
    let json = metadata(literal).to_string().replace("IDP", r"\u0049DP");
    let admitted = policy.admit(json.as_bytes()).unwrap();
    assert_eq!(admitted.issuer(), literal);
    assert_eq!(
        admitted.authorization_endpoint().query(),
        Some("hint=a%2Bb&hint=c")
    );
    assert_eq!(admitted.token_endpoint().query(), Some("hint=%2f"));
    for variant in [
        ISSUER,
        "https://IDP.example:443/tenant",
        "https://idp.example:443/tenant/",
        "https://IDP.example/tenant/",
        "https://IDP.example:443/%74enant/",
    ] {
        assert!(
            policy.admit(&bytes(&metadata(variant))).is_err(),
            "{variant}"
        );
    }
}

#[test]
fn each_endpoint_requires_an_explicit_parsed_origin() {
    let make = |origins: &[&str]| {
        DiscoveryPolicy::new(
            ISSUER,
            JWKS,
            origins,
            &[Algorithm::RS256],
            ClientAuthMethod::Basic,
            false,
        )
    };
    for field in ["authorization_endpoint", "token_endpoint"] {
        let mut doc = metadata(ISSUER);
        doc[field] = json!("https://IDP.example:443/flow");
        assert!(policy(ISSUER).admit(&bytes(&doc)).is_ok());
        doc[field] = json!("https://login.example:8443/flow");
        assert!(policy(ISSUER).admit(&bytes(&doc)).is_err(), "{field}");
        let explicit = make(&["https://LOGIN.example:8443/"]).unwrap();
        assert!(explicit.admit(&bytes(&doc)).is_ok());
        for bad in [
            "https://login.example/flow",
            "https://idp.example:8443/flow",
            "https://@login.example:8443/flow",
            "https:///login.example:8443/flow",
            "https://login.example:8443/flow#",
            "https://login.example:8443/f\\low",
        ] {
            doc[field] = json!(bad);
            assert!(explicit.admit(&bytes(&doc)).is_err(), "{field}: {bad}");
        }
    }
    for bad in [
        "https://login.example/.",
        "https://login.example//",
        "https://login.example?",
        "https://login.example/#",
        "https://@login.example",
        "http://login.example",
    ] {
        assert!(make(&[bad]).is_err(), "{bad}");
    }
    assert!(make(&["https://login.example"; 64]).is_ok());
    assert!(make(&["https://login.example"; 65]).is_err());
}

#[test]
fn jwks_compares_full_parsed_urls_and_keeps_the_configured_address() {
    let configured = "https://KEYS.example:443/keys?x=%2f&y=1";
    let policy = DiscoveryPolicy::new(
        ISSUER,
        configured,
        &[],
        &[Algorithm::RS256],
        ClientAuthMethod::Basic,
        false,
    )
    .unwrap();
    let mut doc = metadata(ISSUER);
    doc["jwks_uri"] = json!("https://keys.example/dir/../keys?x=%2f&y=1");
    assert!(policy.admit(&bytes(&doc)).is_ok());
    for bad in [
        "https://keys.example/keys?y=1&x=%2f",
        "https://keys.example/keys?x=%2F&y=1",
        "https://keys.example/keys?x=/&y=1",
        "https://keys.example/%6Beys?x=%2f&y=1",
        "https://keys.example/keys",
        "https://keys.example:8443/keys?x=%2f&y=1",
        "https://idp.example/keys?x=%2f&y=1",
        "https://@keys.example/keys?x=%2f&y=1",
    ] {
        doc["jwks_uri"] = json!(bad);
        assert!(policy.admit(&bytes(&doc)).is_err(), "{bad}");
    }
}

#[test]
fn exposes_the_configured_jwks_url() {
    let admitted = policy(ISSUER).admit(&bytes(&metadata(ISSUER))).unwrap();
    assert_eq!(admitted.jwks_uri().as_str(), JWKS);
}

#[test]
fn effective_algorithms_preserve_local_order_and_require_rs256_advertisement() {
    use Algorithm::{ES256, HS256, PS256, RS256};
    let make = |algs: &[Algorithm]| {
        DiscoveryPolicy::new(ISSUER, JWKS, &[], algs, ClientAuthMethod::Basic, false)
    };
    assert!(make(&[]).is_err());
    assert!(make(&[RS256, HS256]).is_err());
    let policy = make(&[ES256, RS256, ES256, PS256]).unwrap();
    let mut doc = metadata(ISSUER);
    let field = "id_token_signing_alg_values_supported";
    doc[field] = json!(["unknown", "RS256", "HS256", "ES256", "RS256"]);
    assert_eq!(
        policy.admit(&bytes(&doc)).unwrap().algorithms(),
        &[ES256, RS256]
    );
    assert!(make(&[PS256]).unwrap().admit(&bytes(&doc)).is_err());
    doc[field] = json!(["ES256", "rs256"]);
    assert!(policy.admit(&bytes(&doc)).is_err());
    doc[field] = json!(["RS256", "ES256"]);
    assert_eq!(
        make(&[ES256])
            .unwrap()
            .admit(&bytes(&doc))
            .unwrap()
            .algorithms(),
        &[ES256]
    );
}

#[test]
fn requires_code_and_a_supported_subject_and_respects_optional_defaults() {
    let policy = policy(ISSUER);
    let mut doc = metadata(ISSUER);
    doc["subject_types_supported"] = json!(["future", "pairwise"]);
    assert!(policy.admit(&bytes(&doc)).is_ok());
    for (field, bad, good) in [
        ("response_types_supported", "code id_token", "code"),
        ("subject_types_supported", "Public", "public"),
        ("grant_types_supported", "implicit", "authorization_code"),
        ("response_modes_supported", "fragment", "query"),
    ] {
        doc[field] = json!([bad]);
        assert!(policy.admit(&bytes(&doc)).is_err(), "{field}");
        doc[field] = json!([bad, good]);
        assert!(policy.admit(&bytes(&doc)).is_ok(), "{field}");
    }
}

#[test]
fn checks_the_registered_auth_method_without_negotiating() {
    use ClientAuthMethod::{Basic, Post};
    let make = |method| {
        DiscoveryPolicy::new(ISSUER, JWKS, &[], &[Algorithm::RS256], method, false).unwrap()
    };
    let field = "token_endpoint_auth_methods_supported";
    for (advertised, basic, post) in [
        (None, true, false),
        (Some(json!(["client_secret_post"])), false, true),
        (Some(json!(["client_secret_basic"])), true, false),
        (
            Some(json!([
                "client_secret_post",
                "future",
                "client_secret_basic"
            ])),
            true,
            true,
        ),
        (Some(json!(["none", "private_key_jwt"])), false, false),
    ] {
        let mut doc = metadata(ISSUER);
        if let Some(advertised) = advertised {
            doc[field] = advertised;
        }
        for (method, allowed) in [(Basic, basic), (Post, post)] {
            let actual = make(method).admit(&bytes(&doc));
            assert_eq!(actual.is_ok(), allowed, "{method:?} {doc}");
            if allowed {
                assert_eq!(actual.unwrap().client_auth_method(), method);
            }
        }
    }
}

#[test]
fn attestation_can_cover_only_absent_s256_metadata() {
    let make = |attest| {
        DiscoveryPolicy::new(
            ISSUER,
            JWKS,
            &[],
            &[Algorithm::RS256],
            ClientAuthMethod::Basic,
            attest,
        )
        .unwrap()
    };
    let mut doc = metadata(ISSUER);
    let field = "code_challenge_methods_supported";
    doc[field] = json!(["plain", "S256"]);
    for attest in [false, true] {
        assert_eq!(
            make(attest).admit(&bytes(&doc)).unwrap().pkce_support(),
            PkceSupport::Advertised
        );
    }
    doc.as_object_mut().unwrap().remove(field);
    assert!(make(false).admit(&bytes(&doc)).is_err());
    assert_eq!(
        make(true).admit(&bytes(&doc)).unwrap().pkce_support(),
        PkceSupport::OperatorAttested
    );
    for bad in [
        json!(["plain"]),
        json!(["s256"]),
        json!([]),
        json!(null),
        json!("S256"),
    ] {
        doc[field] = bad;
        assert!(make(true).admit(&bytes(&doc)).is_err(), "{doc}");
    }
}

#[test]
fn known_fields_require_strict_types_and_reject_duplicates_even_when_escaped() {
    let policy = policy(ISSUER);
    let mut base = metadata(ISSUER);
    for (field, value) in [
        ("grant_types_supported", "authorization_code"),
        ("response_modes_supported", "query"),
        (
            "token_endpoint_auth_methods_supported",
            "client_secret_basic",
        ),
    ] {
        base[field] = json!([value]);
    }
    for (field, value) in base.as_object().unwrap() {
        let escaped = format!(r"\u{:04x}{}", field.as_bytes()[0], &field[1..]);
        let escaped_only = base
            .to_string()
            .replace(&format!(r#""{field}":"#), &format!(r#""{escaped}":"#));
        assert!(
            policy.admit(escaped_only.as_bytes()).is_ok(),
            "single escaped {field}"
        );
        for key in [field.as_str(), &escaped] {
            let duplicate = format!(r#"{{"{key}":{value},{}"#, &base.to_string()[1..]);
            assert!(
                policy.admit(duplicate.as_bytes()).is_err(),
                "duplicate {key}"
            );
        }
        let mut doc = base.clone();
        for bad in [json!(null), json!(17), json!({}), json!(false)] {
            doc[field] = bad;
            assert!(policy.admit(&bytes(&doc)).is_err(), "{field}: {doc}");
        }
        if let Some(values) = value.as_array() {
            for bad in [json!([]), json!([values[0], ""]), json!([values[0], null])] {
                doc[field] = bad;
                assert!(policy.admit(&bytes(&doc)).is_err(), "{field}: {doc}");
            }
        }
        doc.as_object_mut().unwrap().remove(field);
        let optional_default = matches!(
            field.as_str(),
            "grant_types_supported"
                | "response_modes_supported"
                | "token_endpoint_auth_methods_supported"
        );
        assert_eq!(
            policy.admit(&bytes(&doc)).is_ok(),
            optional_default,
            "missing {field}"
        );
    }
}

#[test]
fn requires_one_object_and_validates_ignored_extensions_within_parser_limits() {
    let policy = policy(ISSUER);
    let base = metadata(ISSUER).to_string();
    let with = |entry: &str| format!("{{{entry},{}", &base[1..]);
    let extended = with(r#""future":null,"future":{"issuer":"ignored","more":[1,true,[]]}"#);
    assert!(policy.admit(format!(" \n{extended}\t").as_bytes()).is_ok());
    for bad in [
        "",
        "null",
        "[]",
        "{}",
        &base[..base.len() - 1],
        &format!("{base} {{}}"),
        &with(r#""future":{]"#),
        &with(r#""future":"\uD800""#),
    ] {
        assert!(policy.admit(bad.as_bytes()).is_err(), "{bad}");
    }
    let positional = json!([
        ISSUER,
        "https://idp.example/authorize",
        "https://idp.example/token",
        JWKS,
        ["code"],
        ["public"],
        ["RS256"],
        ["authorization_code"],
        ["query"],
        ["client_secret_basic"],
        ["S256"]
    ]);
    assert!(policy.admit(&bytes(&positional)).is_err(), "not an object");
    let deep = with(&format!(
        r#""future":{}null{}"#,
        "[".repeat(256),
        "]".repeat(256)
    ));
    assert!(
        policy.admit(deep.as_bytes()).is_err(),
        "extension exceeds recursion budget"
    );
    let mut invalid_utf8 = br#"{"future":""#.to_vec();
    invalid_utf8.extend([0xff, b'"', b',']);
    invalid_utf8.extend_from_slice(&base.as_bytes()[1..]);
    assert!(policy.admit(&invalid_utf8).is_err());
}

#[test]
fn caps_the_input_in_bytes_including_trailing_whitespace() {
    assert_eq!(MAX_DISCOVERY_DOC_BYTES, 65_536);
    let policy = policy(ISSUER);
    let mut doc = metadata(ISSUER);
    doc["future"] = json!("界");
    let mut body = bytes(&doc);
    body.resize(MAX_DISCOVERY_DOC_BYTES, b' ');
    assert!(policy.admit(&body).is_ok());
    body.push(b' ');
    assert!(policy.admit(&body).is_err());
}

#[test]
fn diagnostics_are_static_and_exclude_operator_and_provider_data() {
    let policy = policy(ISSUER);
    let admitted = policy.admit(&bytes(&metadata(ISSUER))).unwrap();
    assert_eq!(format!("{policy:?}"), "DiscoveryPolicy { .. }");
    assert_eq!(format!("{admitted:?}"), "AdmittedMetadata { .. }");
    let malformed = policy.admit(br#"{"provider-private":}"#).unwrap_err();
    let mismatched = policy
        .admit(&bytes(&metadata("https://other.example")))
        .unwrap_err();
    assert_eq!(
        format!("{malformed:?} {malformed}"),
        format!("{mismatched:?} {mismatched}")
    );
    let invalid = DiscoveryPolicy::new(
        "https://user:private@idp.example",
        JWKS,
        &[],
        &[Algorithm::RS256],
        ClientAuthMethod::Basic,
        false,
    )
    .unwrap_err();
    for output in [
        format!("{malformed:?} {malformed}"),
        format!("{invalid:?} {invalid}"),
    ] {
        for sensitive in ["private", "idp.example", "RS256", "Basic"] {
            assert!(!output.contains(sensitive));
        }
    }
}
