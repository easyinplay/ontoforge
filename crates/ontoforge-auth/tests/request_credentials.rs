//! Pure carrier selection only: candidates are not authenticated identities.

use ontoforge_auth::request_credentials::{
    CredentialSelectionError, RequestCredential, select_request_credentials,
};

#[test]
fn no_fields_is_absent() {
    assert!(matches!(
        select_request_credentials(&[], &[]),
        Ok(RequestCredential::Absent)
    ));
}

#[test]
fn sole_authorization_is_opaque_and_borrowed() {
    for field in [
        b" \tCustom SYNTHETIC_AUTH_CANARY  \t".as_slice(),
        b"not-a-bearer".as_slice(),
    ] {
        let selected = select_request_credentials(&[field], &[]);
        assert!(
            matches!(selected, Ok(RequestCredential::Authorization(value))
                if value == field && std::ptr::eq(value.as_ptr(), field.as_ptr())),
            "sole authorization must preserve the exact borrowed field"
        );
    }
}

#[test]
fn sole_session_cookie_is_borrowed_among_unrelated_pairs() {
    let field = b"other=x; \t__Host-of_session=SYNTHETIC_COOKIE_CANARY\t ; last=y";
    let expected = b"SYNTHETIC_COOKIE_CANARY";
    let start = b"other=x; \t__Host-of_session=".len();
    let selected = select_request_credentials(&[], &[field]);
    assert!(
        matches!(selected, Ok(RequestCredential::SessionCookie(value))
            if value == expected && std::ptr::eq(value.as_ptr(), field[start..].as_ptr())),
        "sole session cookie must borrow only the target value"
    );
}

#[test]
fn mixed_credentials_are_ambiguous() {
    let authorization = b"Opaque SYNTHETIC_MIXED_AUTH";
    let cookie = b"__Host-of_session=SYNTHETIC_MIXED_COOKIE";
    assert!(
        matches!(
            select_request_credentials(&[authorization], &[cookie]),
            Err(CredentialSelectionError::Ambiguous)
        ),
        "two valid carriers must never choose one"
    );
}

#[test]
fn duplicate_authorization_is_malformed_even_when_identical() {
    let first = b"Opaque SYNTHETIC_DUPLICATE_AUTH".as_slice();
    for second in [first, b"different".as_slice()] {
        assert!(
            matches!(
                select_request_credentials(&[first, second], &[]),
                Err(CredentialSelectionError::Malformed)
            ),
            "duplicate authorization must not select first or last"
        );
    }
}

#[test]
fn duplicate_cookies_in_one_field_are_malformed() {
    for field in [
        b"__Host-of_session=one; __Host-of_session=one".as_slice(),
        b"__Host-of_session=one; __Host-of_session=two".as_slice(),
        b"__Host-of_session=two; __Host-of_session=one".as_slice(),
    ] {
        assert!(
            matches!(
                select_request_credentials(&[], &[field]),
                Err(CredentialSelectionError::Malformed)
            ),
            "duplicate target cookies must not select first or last"
        );
    }
}

#[test]
fn duplicate_cookies_across_fields_are_malformed() {
    let first = b"__Host-of_session=one".as_slice();
    for second in [first, b"__Host-of_session=two".as_slice()] {
        for authorization in [vec![], vec![b"Opaque".as_slice()]] {
            assert!(
                matches!(
                    select_request_credentials(&authorization, &[first, second]),
                    Err(CredentialSelectionError::Malformed)
                ),
                "split duplicate cookies must not select or become ambiguous"
            );
        }
    }
}

#[test]
fn empty_authorization_never_falls_back_to_cookie() {
    for field in [b"".as_slice(), b" \t ".as_slice()] {
        for cookies in [vec![], vec![b"__Host-of_session=valid".as_slice()]] {
            assert!(
                matches!(
                    select_request_credentials(&[field], &cookies),
                    Err(CredentialSelectionError::Malformed)
                ),
                "empty authorization must reject without cookie fallback"
            );
        }
    }
}

#[test]
fn malformed_target_names_never_fall_back_to_authorization() {
    for field in [
        b"__Host-of_session".as_slice(),
        b"__Host-of_session =value".as_slice(),
        b"__Host-of_session\t=value".as_slice(),
    ] {
        for authorization in [vec![], vec![b"Opaque".as_slice()]] {
            assert!(
                matches!(
                    select_request_credentials(&authorization, &[field]),
                    Err(CredentialSelectionError::Malformed)
                ),
                "malformed target name must reject without fallback"
            );
        }
    }
}

#[test]
fn empty_target_value_is_malformed() {
    for field in [b"__Host-of_session=".as_slice(), b"__Host-of_session= \t"] {
        for authorization in [vec![], vec![b"Opaque".as_slice()]] {
            assert!(
                matches!(
                    select_request_credentials(&authorization, &[field]),
                    Err(CredentialSelectionError::Malformed)
                ),
                "empty target value must reject without fallback"
            );
        }
    }
}

#[test]
fn quoted_and_invalid_cookie_octets_are_malformed() {
    for value in [
        b"\"quoted\"".as_slice(),
        b"a,b",
        b"a\\b",
        b"a b",
        b"a\tb",
        b" leading",
    ] {
        let mut field = b"__Host-of_session=".to_vec();
        field.extend_from_slice(value);
        for authorization in [vec![], vec![b"Opaque".as_slice()]] {
            assert!(
                matches!(
                    select_request_credentials(&authorization, &[&field]),
                    Err(CredentialSelectionError::Malformed)
                ),
                "invalid cookie octets must reject without unquoting or fallback"
            );
        }
    }
}

#[test]
fn controls_and_non_ascii_anywhere_never_fall_back() {
    let valid_cookie = b"__Host-of_session=valid".as_slice();
    for byte in 0..=u8::MAX {
        if byte == b'\t' || (0x20..=0x7e).contains(&byte) {
            continue;
        }
        let mut invalid_auth = b"Opaque ".to_vec();
        invalid_auth.push(byte);
        invalid_auth.extend_from_slice(b"suffix");
        let mut ignored_segment = b"unrelated".to_vec();
        ignored_segment.push(byte);
        ignored_segment.extend_from_slice(b"segment");
        for cookies in [vec![], vec![valid_cookie]] {
            assert!(
                matches!(
                    select_request_credentials(&[&invalid_auth], &cookies),
                    Err(CredentialSelectionError::Malformed)
                ),
                "invalid authorization bytes must reject without fallback"
            );
        }
        for cookies in [
            vec![ignored_segment.as_slice()],
            vec![valid_cookie, ignored_segment.as_slice()],
            vec![ignored_segment.as_slice(), valid_cookie],
        ] {
            for authorization in [vec![], vec![b"Opaque".as_slice()]] {
                assert!(
                    matches!(
                        select_request_credentials(&authorization, &cookies),
                        Err(CredentialSelectionError::Malformed)
                    ),
                    "invalid bytes in ignored cookie segments must reject every carrier"
                );
            }
        }
    }
}

#[test]
fn field_count_limit_includes_empty_values_and_precedes_syntax() {
    let empty = b"".as_slice();
    assert!(
        matches!(
            select_request_credentials(&[], &[empty; 32]),
            Ok(RequestCredential::Absent)
        ),
        "exactly 32 empty fields are within the count limit"
    );
    assert!(
        matches!(
            select_request_credentials(&[b"Opaque"], &[empty; 31]),
            Ok(RequestCredential::Authorization(_))
        ),
        "the exact field limit aggregates both lists"
    );
    for (authorization, cookies) in [
        (vec![], vec![empty; 33]),
        (vec![b"Opaque".as_slice()], vec![empty; 32]),
        (vec![b"\0".as_slice(); 33], vec![]),
    ] {
        assert!(
            matches!(
                select_request_credentials(&authorization, &cookies),
                Err(CredentialSelectionError::TooLarge)
            ),
            "field excess must reject before syntax and duplicate checks"
        );
    }
}

#[test]
fn aggregate_byte_limit_is_exact_and_precedes_syntax() {
    let exact = vec![b'A'; 16384];
    assert!(
        matches!(
            select_request_credentials(&[&exact], &[]),
            Ok(RequestCredential::Authorization(value)) if value.len() == 16384
        ),
        "exactly 16384 authorization bytes must be preserved"
    );
    let unrelated = vec![b'x'; 16383];
    assert!(
        matches!(
            select_request_credentials(&[b"A"], &[&unrelated]),
            Ok(RequestCredential::Authorization(_))
        ),
        "exactly 16384 aggregate bytes must be accepted"
    );
    let mut target = b"__Host-of_session=".to_vec();
    target.resize(16384, b'x');
    assert!(
        matches!(
            select_request_credentials(&[], &[&target]),
            Ok(RequestCredential::SessionCookie(_))
        ),
        "exactly 16384 cookie field bytes must be accepted"
    );
    let oversized = vec![b'A'; 16385];
    let invalid_oversized = vec![0; 16385];
    target.push(b'x');
    for (authorization, cookies) in [
        (vec![oversized.as_slice()], vec![]),
        (vec![b"A".as_slice()], vec![exact.as_slice()]),
        (vec![], vec![target.as_slice()]),
        (vec![invalid_oversized.as_slice()], vec![]),
    ] {
        assert!(
            matches!(
                select_request_credentials(&authorization, &cookies),
                Err(CredentialSelectionError::TooLarge)
            ),
            "aggregate byte excess must reject before parsing"
        );
    }
}

#[test]
fn target_name_is_exact_and_other_segments_are_ignored() {
    let ignored = b"; \t; broken; __host-of_session=x; __Host-OF_session=y; \
        prefix__Host-of_session=z; __Host-of_session_suffix=z; other=\"not parsed\"";
    assert!(
        matches!(
            select_request_credentials(&[], &[ignored]),
            Ok(RequestCredential::Absent)
        ),
        "empty and unrelated segments must not become a session candidate"
    );
    assert!(
        matches!(
            select_request_credentials(&[b"Opaque"], &[ignored]),
            Ok(RequestCredential::Authorization(_))
        ),
        "unrelated cookie syntax must not invalidate an opaque authorization"
    );
    assert!(
        matches!(
            select_request_credentials(&[], &[ignored, b"\t __Host-of_session=Exact \t"]),
            Ok(RequestCredential::SessionCookie(value)) if value == b"Exact"
        ),
        "only the exact case-sensitive target may be selected after segment OWS"
    );
}

#[test]
fn cookie_octets_remain_opaque_and_split_at_first_equals() {
    for expected in [
        b"=Arbitrary%00%2F+NOT64lowerhex==".as_slice(),
        b"!#$%&'()*+-./0123456789:<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[]^_`abcdefghijklmnopqrstuvwxyz{|}~",
    ] {
        let mut field = b"__Host-of_session=".to_vec();
        let start = field.len();
        field.extend_from_slice(expected);
        let selected = select_request_credentials(&[], &[&field]);
        assert!(
            matches!(selected, Ok(RequestCredential::SessionCookie(value))
                if value == expected && std::ptr::eq(value.as_ptr(), field[start..].as_ptr())),
            "cookie-octets must remain borrowed without decoding or storage-format validation"
        );
    }
}

#[test]
fn all_visible_ascii_and_htab_are_opaque_authorization_bytes() {
    let mut field: Vec<u8> = (0x20..=0x7e).collect();
    field.push(b'\t');
    let selected = select_request_credentials(&[&field], &[]);
    assert!(
        matches!(selected, Ok(RequestCredential::Authorization(value))
            if value == field && std::ptr::eq(value.as_ptr(), field.as_ptr())),
        "allowed header octets must not be interpreted as a Bearer token"
    );
}

#[test]
fn candidate_debug_and_error_diagnostics_are_static_and_redacted() {
    let canary = b"SYNTHETIC_DIAGNOSTIC_CANARY";
    for (candidate, expected) in [
        (RequestCredential::Absent, "Absent"),
        (
            RequestCredential::Authorization(canary),
            "Authorization([REDACTED])",
        ),
        (
            RequestCredential::SessionCookie(canary),
            "SessionCookie([REDACTED])",
        ),
    ] {
        assert!(
            format!("{candidate:?}") == expected && format!("{candidate:#?}") == expected,
            "candidate Debug must be static and redacted in both modes"
        );
    }
    for (error, debug, display) in [
        (
            CredentialSelectionError::Ambiguous,
            "Ambiguous",
            "ambiguous request credentials",
        ),
        (
            CredentialSelectionError::Malformed,
            "Malformed",
            "malformed request credentials",
        ),
        (
            CredentialSelectionError::TooLarge,
            "TooLarge",
            "request credentials exceed resource limits",
        ),
    ] {
        assert!(
            format!("{error:?}") == debug
                && format!("{error:#?}") == debug
                && error.to_string() == display
                && std::error::Error::source(&error).is_none(),
            "error diagnostics must contain only static payload-free text"
        );
    }
}
