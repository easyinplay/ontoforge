//! Bounded in-memory identity evidence (ADR 0033, slice B3c).
//!
//! Public-seam tests only. No serialization, crypto or storage is exercised;
//! secret-bearing assertions use booleans so failures never dump evidence.

use std::collections::BTreeSet;

use ontoforge_auth::session::SessionTimeline;
use ontoforge_auth::session_identity::{IdentityEvidenceError, SessionIdentityEvidence};
use ontoforge_auth::{Principal, PrincipalId};
use ontoforge_expr::rowpred::{AttrValue, Attrs, Scalar};

const FINGERPRINT: [u8; 32] = [7; 32];
const NOW: i64 = 1030;

fn timeline() -> SessionTimeline {
    SessionTimeline {
        issued_at: 1000,
        verified_at: 1010,
        created_at: 1020,
        last_activity_at: 1020,
        token_expires_at: 1900,
        absolute_expires_at: 3000,
        idle_expires_at: 1800,
        revoked_at: None,
    }
}

fn principal() -> Principal {
    let mut groups = BTreeSet::new();
    groups.insert("iss|g1".to_owned());
    groups.insert("iss|g2".to_owned());
    let mut attrs = Attrs::new();
    attrs
        .insert("s", AttrValue::Scalar(Scalar::String("v".into())))
        .unwrap();
    attrs
        .insert("i", AttrValue::Scalar(Scalar::Int(42)))
        .unwrap();
    attrs
        .insert("b", AttrValue::Scalar(Scalar::Bool(true)))
        .unwrap();
    attrs
        .insert("sl", AttrValue::List(vec![Scalar::String("x".into())]))
        .unwrap();
    attrs
        .insert("il", AttrValue::List(vec![Scalar::Int(1)]))
        .unwrap();
    attrs.insert("el", AttrValue::List(vec![])).unwrap();
    attrs.insert("n", AttrValue::Null).unwrap();
    Principal {
        id: PrincipalId::new("iss", "sub"),
        issuer: "iss".to_owned(),
        subject: "sub".to_owned(),
        groups,
        attrs,
    }
}

#[test]
fn baseline_capture_preserves_identity_times_and_fingerprint() {
    let ev = SessionIdentityEvidence::capture(principal(), &timeline(), FINGERPRINT, NOW).unwrap();
    let p = ev.principal();
    assert_eq!(p.id.as_str(), "iss|sub");
    assert_eq!(p.issuer, "iss");
    assert_eq!(p.subject, "sub");
    assert!(p.groups.iter().any(|g| g == "iss|g1"));
    assert!(p.groups.iter().any(|g| g == "iss|g2"));
    assert_eq!(ev.times().issued_at, 1000);
    assert_eq!(ev.times().verified_at, 1010);
    assert_eq!(ev.times().token_expires_at, 1900);
    assert!(ev.policy_fingerprint().iter().all(|b| *b == 7));
    assert_eq!(ev.format_version(), 1);
    // Each supported attribute is preserved verbatim.
    let a = ev.principal().attrs.clone();
    assert_eq!(a.get("s"), &AttrValue::Scalar(Scalar::String("v".into())));
    assert_eq!(a.get("i"), &AttrValue::Scalar(Scalar::Int(42)));
    assert_eq!(a.get("b"), &AttrValue::Scalar(Scalar::Bool(true)));
    assert_eq!(
        a.get("sl"),
        &AttrValue::List(vec![Scalar::String("x".into())])
    );
    assert_eq!(a.get("il"), &AttrValue::List(vec![Scalar::Int(1)]));
    assert_eq!(a.get("el"), &AttrValue::List(vec![]));
    assert_eq!(a.get("n"), &AttrValue::Null);
}

#[test]
fn revoked_invalid_or_expired_timeline_is_denied() {
    let mut t = timeline();
    t.revoked_at = Some(1030);
    assert_eq!(
        SessionIdentityEvidence::capture(principal(), &t, FINGERPRINT, NOW).map(|_| ()),
        Err(IdentityEvidenceError::InvalidTimeline)
    );
    // Past the identity deadline while idle/absolute remain valid: idle is
    // pushed to 2500 so it cannot mask the identity-expiry boundary at 1900
    // (issued cap 1000+900 and token expiry 1900 both bind there).
    let mut t = timeline();
    t.idle_expires_at = 2500;
    assert!(SessionIdentityEvidence::capture(principal(), &t, FINGERPRINT, 1899).is_ok());
    assert_eq!(
        SessionIdentityEvidence::capture(principal(), &t, FINGERPRINT, 1900).map(|_| ()),
        Err(IdentityEvidenceError::InvalidTimeline)
    );
    // Structurally invalid ordering.
    let mut t = timeline();
    t.last_activity_at = t.created_at - 1;
    assert_eq!(
        SessionIdentityEvidence::capture(principal(), &t, FINGERPRINT, NOW).map(|_| ()),
        Err(IdentityEvidenceError::InvalidTimeline)
    );
    // Metadata preserved as given, not reset by a later `now`.
    let ev = SessionIdentityEvidence::capture(principal(), &timeline(), FINGERPRINT, 1500).unwrap();
    assert_eq!(ev.times().issued_at, 1000);
    assert_eq!(ev.times().verified_at, 1010);
}

#[test]
fn malformed_identity_is_denied_verbatim_subject_pipe_allowed() {
    let cap = |p: Principal| {
        SessionIdentityEvidence::capture(p, &timeline(), FINGERPRINT, NOW).map(|_| ())
    };
    // id does not match issuer/subject parts.
    let mut p = principal();
    p.id = PrincipalId::new("iss", "other");
    assert_eq!(cap(p), Err(IdentityEvidenceError::InvalidIdentity));
    for (issuer, subject) in [("", "sub"), ("iss", "")] {
        let mut p = principal();
        p.issuer = issuer.to_owned();
        p.subject = subject.to_owned();
        p.id = PrincipalId::new(issuer, subject);
        assert_eq!(cap(p), Err(IdentityEvidenceError::InvalidIdentity));
    }
    // `|` in issuer is forbidden (would break canonical id parsing).
    let mut p = principal();
    p.issuer = "is|s".to_owned();
    p.id = PrincipalId::new(&p.issuer, &p.subject);
    assert_eq!(cap(p), Err(IdentityEvidenceError::InvalidIdentity));
    // `|` in subject is legal and round-trips verbatim.
    let mut p = principal();
    p.subject = "u|a|b".to_owned();
    p.id = PrincipalId::new(&p.issuer, &p.subject);
    let ev = SessionIdentityEvidence::capture(p, &timeline(), FINGERPRINT, NOW).unwrap();
    assert_eq!(ev.principal().subject, "u|a|b");
    assert_eq!(ev.principal().id.as_str(), "iss|u|a|b");
}

fn cap_with_attr(name: &str, value: AttrValue) -> Result<(), IdentityEvidenceError> {
    let mut p = principal();
    p.attrs = Attrs::new();
    // `Attrs::insert` already rejects Null scalar/Null-in-list at the public
    // seam, so only constructible values are tested.
    p.attrs.insert(name, value).unwrap();
    SessionIdentityEvidence::capture(p, &timeline(), FINGERPRINT, NOW).map(|_| ())
}

#[test]
fn unsupported_attribute_types_are_denied_supported_accepted() {
    for value in [
        AttrValue::Scalar(Scalar::Double(1.5)),
        AttrValue::Scalar(Scalar::Double(f64::NAN)),
        AttrValue::List(vec![Scalar::Bool(true)]),
        AttrValue::List(vec![Scalar::String("s".into()), Scalar::Int(1)]),
        AttrValue::List(vec![Scalar::Int(1), Scalar::String("s".into())]),
        AttrValue::List(vec![Scalar::Double(2.0)]),
    ] {
        assert_eq!(
            cap_with_attr("bad", value),
            Err(IdentityEvidenceError::InvalidAttributes)
        );
    }
    for value in [
        AttrValue::Null,
        AttrValue::Scalar(Scalar::Int(i64::MIN)),
        AttrValue::Scalar(Scalar::Int(i64::MAX)),
        AttrValue::Scalar(Scalar::Bool(false)),
        AttrValue::Scalar(Scalar::String(String::new())),
        AttrValue::List(vec![]),
        AttrValue::List(vec![Scalar::String("é".into()), Scalar::String("x".into())]),
        AttrValue::List(vec![Scalar::Int(-1), Scalar::Int(i64::MAX)]),
    ] {
        assert!(cap_with_attr("ok", value).is_ok());
    }
}

fn cap_with_groups(n: usize) -> Result<(), IdentityEvidenceError> {
    let mut p = principal();
    p.groups = (0..n).map(|i| format!("g{i}")).collect();
    SessionIdentityEvidence::capture(p, &timeline(), FINGERPRINT, NOW).map(|_| ())
}

#[test]
fn count_caps_reject_at_max_plus_one() {
    assert!(cap_with_groups(1024).is_ok());
    assert_eq!(cap_with_groups(1025), Err(IdentityEvidenceError::TooLarge));

    let cap_attrs = |n: usize| {
        let mut p = principal();
        p.attrs = Attrs::new();
        for i in 0..n {
            p.attrs
                .insert(format!("a{i}"), AttrValue::Scalar(Scalar::Int(1)))
                .unwrap();
        }
        SessionIdentityEvidence::capture(p, &timeline(), FINGERPRINT, NOW).map(|_| ())
    };
    assert!(cap_attrs(128).is_ok());
    assert_eq!(cap_attrs(129), Err(IdentityEvidenceError::TooLarge));

    let cap_list = |n: usize| {
        let items = vec![Scalar::Int(1); n];
        cap_with_attr("big", AttrValue::List(items))
    };
    assert!(cap_list(1024).is_ok());
    assert_eq!(cap_list(1025), Err(IdentityEvidenceError::TooLarge));
}

#[test]
fn utf8_byte_caps_use_bytes_not_chars() {
    // 4096-byte value at cap passes (2-byte chars: 2048 chars), +1 byte fails.
    let ok_str = "é".repeat(2048); // 4096 bytes
    assert!(cap_with_attr("s", AttrValue::Scalar(Scalar::String(ok_str))).is_ok());
    let over_str = "x".repeat(4097);
    assert_eq!(
        cap_with_attr("s", AttrValue::Scalar(Scalar::String(over_str))),
        Err(IdentityEvidenceError::TooLarge)
    );
    // Names: 1..=256 bytes.
    assert!(cap_with_attr(&"n".repeat(256), AttrValue::Null).is_ok());
    assert_eq!(
        cap_with_attr(&"n".repeat(257), AttrValue::Null),
        Err(IdentityEvidenceError::TooLarge)
    );
    // issuer / subject / group oversized individually.
    let mut p = principal();
    p.issuer = "i".repeat(4097);
    p.id = PrincipalId::new(&p.issuer, &p.subject);
    assert_eq!(
        SessionIdentityEvidence::capture(p, &timeline(), FINGERPRINT, NOW).map(|_| ()),
        Err(IdentityEvidenceError::TooLarge)
    );
    let mut p = principal();
    p.subject = "s".repeat(4097);
    p.id = PrincipalId::new(&p.issuer, &p.subject);
    assert_eq!(
        SessionIdentityEvidence::capture(p, &timeline(), FINGERPRINT, NOW).map(|_| ()),
        Err(IdentityEvidenceError::TooLarge)
    );
    let mut p = principal();
    p.groups.insert("g".repeat(4097));
    assert_eq!(
        SessionIdentityEvidence::capture(p, &timeline(), FINGERPRINT, NOW).map(|_| ()),
        Err(IdentityEvidenceError::TooLarge)
    );
    // Multibyte overflow: 2049 x 2-byte chars = 4098 bytes must reject —
    // a chars().count() implementation would wrongly pass.
    let over_multi = "é".repeat(2049);
    assert_eq!(
        cap_with_attr("s", AttrValue::Scalar(Scalar::String(over_multi))),
        Err(IdentityEvidenceError::TooLarge)
    );
    // Multibyte names at/over the 256-byte cap.
    assert!(cap_with_attr(&"é".repeat(128), AttrValue::Null).is_ok());
    assert_eq!(
        cap_with_attr(&"é".repeat(129), AttrValue::Null),
        Err(IdentityEvidenceError::TooLarge)
    );
    // Empty attribute name rejects.
    assert_eq!(
        cap_with_attr("", AttrValue::Null),
        Err(IdentityEvidenceError::TooLarge)
    );
    // issuer / subject / group exactly at 4096 bytes pass (each fixture
    // stays well under the aggregate bound).
    let mut p = principal();
    p.issuer = "i".repeat(4096);
    p.id = PrincipalId::new(&p.issuer, &p.subject);
    assert!(SessionIdentityEvidence::capture(p, &timeline(), FINGERPRINT, NOW).is_ok());
    let mut p = principal();
    p.subject = "s".repeat(4096);
    p.id = PrincipalId::new(&p.issuer, &p.subject);
    assert!(SessionIdentityEvidence::capture(p, &timeline(), FINGERPRINT, NOW).is_ok());
    let mut p = principal();
    p.groups = ["g".repeat(4096)].into_iter().collect();
    assert!(SessionIdentityEvidence::capture(p, &timeline(), FINGERPRINT, NOW).is_ok());
}

#[test]
fn aggregate_payload_bound_is_exact() {
    // issuer="i"(1) + subject="s"(1) + 16 groups: 15x4096 + last 4094 = 65536
    // exactly at the bound passes; last 4095 makes 65537 and denies.
    let make = |last_len: usize| {
        let mut p = principal();
        p.issuer = "i".to_owned();
        p.subject = "s".to_owned();
        p.id = PrincipalId::new("i", "s");
        p.attrs = Attrs::new();
        p.groups = BTreeSet::new();
        for i in 0..15 {
            // two-digit unique prefix + ASCII padding to 4096 bytes
            let prefix = format!("{i:02}");
            let pad = "x".repeat(4096 - prefix.len());
            p.groups.insert(prefix + &pad);
        }
        p.groups.insert("ZZ".to_owned() + &"y".repeat(last_len - 2));
        SessionIdentityEvidence::capture(p, &timeline(), FINGERPRINT, NOW).map(|_| ())
    };
    assert!(make(4094).is_ok());
    assert_eq!(make(4095), Err(IdentityEvidenceError::TooLarge));
}

#[test]
fn debug_and_errors_never_contain_evidence_values() {
    // Canaries seeded through every field; constant failure messages only so
    // a regression cannot print the evidence it leaked.
    let mut p = principal();
    p.issuer = "CANARY_ISS".to_owned();
    p.subject = "CANARY_SUB".to_owned();
    p.id = PrincipalId::new(&p.issuer, &p.subject);
    p.groups = ["CANARY_GRP".to_owned()].into_iter().collect();
    p.attrs = Attrs::new();
    p.attrs
        .insert(
            "CANARY_ATTR",
            AttrValue::Scalar(Scalar::String("CANARY_VAL".into())),
        )
        .unwrap();
    let fingerprint = *b"FP_CANARY_MUST_NOT_LEAK_12345678";
    let ev = SessionIdentityEvidence::capture(p, &timeline(), fingerprint, NOW).unwrap();
    let dbg = format!("{ev:?}");
    for canary in [
        "CANARY_ISS",
        "CANARY_SUB",
        "CANARY_GRP",
        "CANARY_ATTR",
        "CANARY_VAL",
        "FP_CANARY_MUST_NOT_LEAK_12345678",
        "[70, 80",
        "1030",
        "1000",
        "1010",
        "1900",
    ] {
        assert!(
            !dbg.contains(canary),
            "Debug must not contain evidence values"
        );
    }
    for e in [
        IdentityEvidenceError::InvalidIdentity,
        IdentityEvidenceError::InvalidAttributes,
        IdentityEvidenceError::TooLarge,
        IdentityEvidenceError::InvalidTimeline,
    ] {
        for rendered in [e.to_string(), format!("{e:?}")] {
            for canary in ["CANARY", "iss|", "1030"] {
                assert!(
                    !rendered.contains(canary),
                    "error must not carry input values"
                );
            }
        }
    }
}

#[test]
fn aggregate_charges_names_values_ints_and_bools() {
    // Worked literal budgets, independent of production constants:
    // base issuer "i"(1) + subject "s"(1) + 15x4096 + last 4084 = 65526.
    // Adding attr "a"(1) + Int(8) => 65535 passes; adding "b"(1) + Bool(1)
    // => 65537 rejects.
    let base = |last_len: usize, attrs: &[(&str, AttrValue)]| {
        let mut p = principal();
        p.issuer = "i".to_owned();
        p.subject = "s".to_owned();
        p.id = PrincipalId::new("i", "s");
        p.groups = BTreeSet::new();
        for i in 0..15 {
            let prefix = format!("{i:02}");
            let pad = "x".repeat(4096 - prefix.len());
            p.groups.insert(prefix + &pad);
        }
        p.groups.insert("ZZ".to_owned() + &"y".repeat(last_len - 2));
        p.attrs = Attrs::new();
        for (name, value) in attrs {
            p.attrs.insert(name.to_owned(), value.clone()).unwrap();
        }
        SessionIdentityEvidence::capture(p, &timeline(), FINGERPRINT, NOW).map(|_| ())
    };
    assert!(base(4084, &[("a", AttrValue::Scalar(Scalar::Int(1)))]).is_ok());
    assert_eq!(
        base(
            4084,
            &[
                ("a", AttrValue::Scalar(Scalar::Int(1))),
                ("b", AttrValue::Scalar(Scalar::Bool(true))),
            ]
        ),
        Err(IdentityEvidenceError::TooLarge)
    );
    // Text-charge fixture: 15x4096 + last 4090 + 2 = 65532; name "a"(1) +
    // 3 text bytes => 65536 passes, 4 => 65537 rejects; same for a
    // one-string list.
    assert!(
        base(
            4090,
            &[("a", AttrValue::Scalar(Scalar::String("xyz".into())))]
        )
        .is_ok()
    );
    assert_eq!(
        base(
            4090,
            &[("a", AttrValue::Scalar(Scalar::String("wxyz".into())))]
        ),
        Err(IdentityEvidenceError::TooLarge)
    );
    assert!(
        base(
            4090,
            &[("a", AttrValue::List(vec![Scalar::String("xyz".into())]))]
        )
        .is_ok()
    );
    assert_eq!(
        base(
            4090,
            &[("a", AttrValue::List(vec![Scalar::String("wxyz".into())]))]
        ),
        Err(IdentityEvidenceError::TooLarge)
    );
}
