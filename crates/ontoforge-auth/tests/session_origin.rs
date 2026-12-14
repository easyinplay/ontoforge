use ontoforge_auth::session_origin::{OriginPolicy, OriginPolicyError};

#[test]
fn configuration_has_a_2048_byte_limit() {
    let origin = format!("https://{}aa", "a.".repeat(1019));
    assert_eq!(origin.len(), 2048);
    let policy = OriginPolicy::new(&origin).unwrap();
    assert!(policy.verify(&[origin.as_bytes()]).is_ok());
    for oversized in [
        format!("{origin}a"),
        format!("https://{}", "a".repeat(1_048_576)),
    ] {
        assert!(matches!(
            OriginPolicy::new(&oversized),
            Err(OriginPolicyError::InvalidConfiguration)
        ));
    }
}

#[test]
fn policy_debug_hides_configuration() {
    let policy = OriginPolicy::new("https://private-console.example").unwrap();
    assert_eq!(format!("{policy:?}"), "OriginPolicy([redacted])");
    assert_eq!(format!("{policy:#?}"), "OriginPolicy([redacted])");
}

#[test]
fn configuration_rejection_matrix() {
    for origin in [
        "",
        "null",
        "*",
        "https://*.example",
        "https://con*sole.example",
        "http://*",
        "https://",
        "//console.example",
        "console.example",
        "data:text/plain,hello",
        "file://console.example",
        "ftp://console.example",
        "ws://console.example",
        "blob:https://console.example/id",
        "HTTPS://console.example",
        "https://Console.example",
        "https://CONSOLE.example",
        "https://console.example:443",
        "http://console.example:80",
        "https://console.example:08443",
        "https://console.example:",
        "https://console.example:65536",
        "https://console.example:-1",
        "https://console.example/",
        "https://console.example/path",
        "https://console.example?query",
        "https://console.example#fragment",
        "https://console.example?",
        "https://console.example#",
        "https://user:password@console.example",
        "https://@console.example",
        " https://console.example",
        "https://console.example ",
        "https://con\tsole.example",
        "https://console.example\r\n",
        "https://con sole.example",
        "https://console.example\0",
        "https://console.example\u{7f}",
        "https:\\\\console.example",
        "https:console.example",
        "https:///console.example",
        "https://%63onsole.example",
        "https://%2a.example",
        "https://bücher.example",
        "https://ｃonsole.example",
        "https://127.1",
        "https://2130706433",
        "https://0x7f000001",
        "https://0177.0.0.1",
        "https://127.000.000.001",
        "https://[0:0:0:0:0:0:0:1]",
        "https://[2001:DB8::1]",
        "https://[::ffff:192.0.2.1]",
        "https://[fe80::1%25eth0]",
        "https://console.example,https://other.example",
        "https://console.example https://other.example",
    ] {
        assert!(
            matches!(
                OriginPolicy::new(origin),
                Err(OriginPolicyError::InvalidConfiguration)
            ),
            "{origin:?}"
        );
    }
}

#[test]
fn canonical_origins_match_only_their_own_scheme_host_and_port() {
    let origins = [
        "http://console.example",
        "https://console.example",
        "https://other.example",
        "https://console.example:8443",
        "https://console.example:8444",
        "http://console.example:443",
        "https://console.example:80",
        "http://127.0.0.1",
        "https://127.0.0.1:8443",
        "https://[::1]",
        "http://[2001:db8::1]:8080",
        "https://xn--bcher-kva.example",
    ];
    for (index, origin) in origins.iter().enumerate() {
        let policy = OriginPolicy::new(origin).unwrap();
        for (other_index, candidate) in origins.iter().enumerate() {
            assert_eq!(
                policy.verify(&[candidate.as_bytes()]).is_ok(),
                index == other_index
            );
        }
    }
}

#[test]
fn request_values_are_never_normalized_or_combined() {
    let policy = OriginPolicy::new("https://console.example").unwrap();
    for candidate in [
        b"".as_slice(),
        b"null",
        b"*",
        b"HTTPS://console.example",
        b"https://Console.example",
        b"https://console.example:443",
        b"https://console.example/",
        b"https://console.example/path",
        b"https://console.example?x",
        b"https://console.example#x",
        b"https://user@console.example",
        b"https://console.example@evil.example",
        b"https://console.example.evil.example",
        b"https://%63onsole.example",
        b" https://console.example",
        b"https://console.example ",
        b"https://console.example\r\n",
        b"https://console.example\0",
        b"\xff",
        b"https://console.example, https://console.example",
        b"https://console.example https://other.example",
    ] {
        assert!(matches!(
            policy.verify(&[candidate]),
            Err(OriginPolicyError::Mismatch)
        ));
    }
}

#[test]
fn rejects_missing_duplicate_foreign_and_large_fields() {
    let policy = OriginPolicy::new("https://console.example").unwrap();
    let large = vec![b'x'; 1_048_576];
    let expected = b"https://console.example".as_slice();
    let foreign = b"https://foreign.example".as_slice();
    for fields in [
        vec![],
        vec![foreign],
        vec![expected, expected],
        vec![expected, foreign],
        vec![foreign, expected],
        vec![large.as_slice()],
        vec![expected, large.as_slice()],
        vec![expected; 4096],
    ] {
        assert!(matches!(
            policy.verify(&fields),
            Err(OriginPolicyError::Mismatch)
        ));
    }
}

#[test]
fn error_diagnostics_are_static_and_input_free() {
    let policy = OriginPolicy::new("https://private-console.example").unwrap();
    for (error, debug, display) in [
        (
            OriginPolicy::new("https://secret@invalid.example").unwrap_err(),
            "InvalidConfiguration",
            "invalid origin policy configuration",
        ),
        (
            policy.verify(&[b"untrusted-origin-canary"]).unwrap_err(),
            "Mismatch",
            "origin policy mismatch",
        ),
    ] {
        assert_eq!(format!("{error:?}"), debug);
        assert_eq!(format!("{error:#?}"), debug);
        assert_eq!(error.to_string(), display);
        assert!(std::error::Error::source(&error).is_none());
    }
}
