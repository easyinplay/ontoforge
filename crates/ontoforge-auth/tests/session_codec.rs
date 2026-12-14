//! Bounded encode-only identity DTO codec (slice B3e, `13-B3E-ENCODER.md`).
//!
//! Public-seam tests only. Expected bytes are hand-written literals; no
//! production encoding helper produces expected output.

use std::collections::BTreeSet;

use ontoforge_auth::session::SessionTimeline;
use ontoforge_auth::session_codec::{IdentityEncodeError, encode_identity_evidence};
use ontoforge_auth::session_crypto::{SnapshotContext, open_snapshot, seal_snapshot};
use ontoforge_auth::session_identity::SessionIdentityEvidence;
use ontoforge_auth::session_keys::{SnapshotKey, SnapshotKeyId, SnapshotKeyRing};
use ontoforge_auth::{Principal, PrincipalId};
use ontoforge_expr::rowpred::{AttrValue, Attrs, Scalar};
use secrecy::{ExposeSecret, SecretBox};

const FP_P: [u8; 32] = [b'P'; 32];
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

fn principal(groups: &[&str], attrs: Attrs) -> Principal {
    Principal {
        id: PrincipalId::new("iss", "sub"),
        issuer: "iss".to_owned(),
        subject: "sub".to_owned(),
        groups: groups
            .iter()
            .map(|g| (*g).to_owned())
            .collect::<BTreeSet<_>>(),
        attrs,
    }
}

fn capture(p: Principal) -> SessionIdentityEvidence {
    SessionIdentityEvidence::capture(p, &timeline(), FP_P, NOW).unwrap()
}

/// Hand-framed fixture prefix per the frozen v1 layout: magic, version,
/// issuer `iss`, subject `sub`, one group `g`, one attr named `a`. The
/// expected payload/times/fingerprint bytes are appended per test.
fn fixture_prefix() -> Vec<u8> {
    b"SIED\x00\x01\x00\x00\x00\x03iss\x00\x00\x00\x03sub\
\x00\x00\x00\x01\x00\x00\x00\x01g\
\x00\x00\x00\x01\x00\x00\x00\x01a"
        .to_vec()
}

fn fixture_tail() -> Vec<u8> {
    let mut v = Vec::new();
    v.extend_from_slice(b"\x00\x00\x00\x00\x00\x00\x03\xe8"); // issued_at 1000
    v.extend_from_slice(b"\x00\x00\x00\x00\x00\x00\x03\xf2"); // verified_at 1010
    v.extend_from_slice(b"\x00\x00\x00\x00\x00\x00\x07\x6c"); // token_exp 1900
    v.extend_from_slice(&FP_P);
    v
}

#[test]
fn literal_fixture_bool_true_encodes_to_96_bytes() {
    let mut attrs = Attrs::new();
    attrs
        .insert("a", AttrValue::Scalar(Scalar::Bool(true)))
        .unwrap();
    let ev = capture(principal(&["g"], attrs));
    let out = encode_identity_evidence(&ev).unwrap();
    let mut expected = fixture_prefix();
    expected.extend_from_slice(b"\x03\x01"); // tag Bool + true
    expected.extend_from_slice(&fixture_tail());
    assert_eq!(expected.len(), 96);
    assert!(
        out.expose_secret().as_slice() == expected.as_slice(),
        "encoded bytes must equal the independent fixture"
    );
}

fn encode_single_attr(value: AttrValue) -> SecretBox<Vec<u8>> {
    let mut attrs = Attrs::new();
    attrs.insert("a", value).unwrap();
    let ev = capture(principal(&["g"], attrs));
    encode_identity_evidence(&ev).unwrap()
}

fn expect(value: AttrValue, payload: &[u8]) {
    let mut expected = fixture_prefix();
    expected.extend_from_slice(payload);
    expected.extend_from_slice(&fixture_tail());
    assert!(
        encode_single_attr(value).expose_secret().as_slice() == expected.as_slice(),
        "encoded bytes must equal the independent fixture"
    );
}

#[test]
fn scalar_types_encode_with_handwritten_payloads() {
    expect(AttrValue::Null, b"\x00");
    expect(AttrValue::Scalar(Scalar::Bool(false)), b"\x03\x00");
    expect(
        AttrValue::Scalar(Scalar::String(String::new())),
        b"\x01\x00\x00\x00\x00",
    );
    expect(
        AttrValue::Scalar(Scalar::String("hi\n".into())),
        b"\x01\x00\x00\x00\x03hi\n",
    );
    expect(
        AttrValue::Scalar(Scalar::Int(-1)),
        b"\x02\xff\xff\xff\xff\xff\xff\xff\xff",
    );
    expect(
        AttrValue::Scalar(Scalar::Int(i64::MIN)),
        b"\x02\x80\x00\x00\x00\x00\x00\x00\x00",
    );
    expect(
        AttrValue::Scalar(Scalar::Int(i64::MAX)),
        b"\x02\x7f\xff\xff\xff\xff\xff\xff\xff",
    );
}

#[test]
fn list_types_encode_with_handwritten_payloads() {
    // Untyped empty list is the sole tag 06.
    expect(AttrValue::List(vec![]), b"\x06");
    // Non-empty string list: count, per-item length+bytes; order, repeats
    // and empty elements preserved. Non-palindrome so a reversed encoder
    // cannot pass.
    expect(
        AttrValue::List(vec![
            Scalar::String("b".into()),
            Scalar::String(String::new()),
            Scalar::String("a".into()),
            Scalar::String("b".into()),
        ]),
        b"\x04\x00\x00\x00\x04\x00\x00\x00\x01b\x00\x00\x00\x00\
\x00\x00\x00\x01a\x00\x00\x00\x01b",
    );
    // Non-empty int list: i64 BE literals, signed values and duplicates in
    // order; non-palindrome.
    expect(
        AttrValue::List(vec![
            Scalar::Int(-2),
            Scalar::Int(0),
            Scalar::Int(7),
            Scalar::Int(-2),
        ]),
        b"\x05\x00\x00\x00\x04\xff\xff\xff\xff\xff\xff\xff\xfe\
\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x07\
\xff\xff\xff\xff\xff\xff\xff\xfe",
    );
}

fn cap_evidence(pad: usize) -> SessionIdentityEvidence {
    // Lead-frozen boundary fixture: no groups; 64 attrs a000..a063, all
    // String lists; first 63 hold 1024 empty strings, the last 794. The
    // first element of attr a000 is replaced by `pad` ASCII bytes, giving
    // total encoded sizes 262_140+pad = 262_143 / 262_144 / 262_145 while
    // the logical capture budget stays ~265 bytes.
    let mut attrs = Attrs::new();
    for i in 0..64usize {
        let name = format!("a{i:03}");
        let n = if i == 63 { 794 } else { 1024 };
        let mut items = vec![Scalar::String(String::new()); n];
        if i == 0 {
            items[0] = Scalar::String("x".repeat(pad));
        }
        attrs.insert(name, AttrValue::List(items)).unwrap();
    }
    capture(principal(&[], attrs))
}

#[test]
fn encoded_byte_cap_boundaries() {
    let ev3 = cap_evidence(3);
    let out3 = encode_identity_evidence(&ev3).unwrap();
    assert_eq!(out3.expose_secret().len(), 262_143);
    let ev4 = cap_evidence(4);
    let out4 = encode_identity_evidence(&ev4).unwrap();
    assert_eq!(out4.expose_secret().len(), 262_144);
    let ev5 = cap_evidence(5);
    assert_eq!(
        encode_identity_evidence(&ev5).map(|_| ()),
        Err(IdentityEncodeError::TooLarge)
    );
}

#[test]
fn groups_and_attrs_encode_in_canonical_order() {
    // Insertion order reversed; expected bytes hand-written in canonical
    // (bytewise ascending) order to prove ordering without a second encoder.
    let mut attrs = Attrs::new();
    attrs
        .insert("z2", AttrValue::Scalar(Scalar::Int(1)))
        .unwrap();
    attrs
        .insert("a1", AttrValue::Scalar(Scalar::Bool(true)))
        .unwrap();
    attrs.insert("m9", AttrValue::Null).unwrap();
    let ev = capture(principal(&["z", "a", "m"], attrs));
    let mut expected = b"SIED\x00\x01\x00\x00\x00\x03iss\x00\x00\x00\x03sub".to_vec();
    expected.extend_from_slice(b"\x00\x00\x00\x03"); // 3 groups
    expected.extend_from_slice(b"\x00\x00\x00\x01a\x00\x00\x00\x01m\x00\x00\x00\x01z");
    expected.extend_from_slice(b"\x00\x00\x00\x03"); // 3 attrs
    expected.extend_from_slice(b"\x00\x00\x00\x02a1\x03\x01"); // a1 = Bool(true)
    expected.extend_from_slice(b"\x00\x00\x00\x02m9\x00"); // m9 = Null
    expected.extend_from_slice(b"\x00\x00\x00\x02z2\x02\x00\x00\x00\x00\x00\x00\x00\x01");
    expected.extend_from_slice(&fixture_tail());
    let out = encode_identity_evidence(&ev).unwrap();
    assert!(
        out.expose_secret().as_slice() == expected.as_slice(),
        "encoded bytes must equal the canonical-order fixture"
    );
    // Forward insertion order produces identical bytes.
    let mut fwd_attrs = Attrs::new();
    fwd_attrs
        .insert("a1", AttrValue::Scalar(Scalar::Bool(true)))
        .unwrap();
    fwd_attrs.insert("m9", AttrValue::Null).unwrap();
    fwd_attrs
        .insert("z2", AttrValue::Scalar(Scalar::Int(1)))
        .unwrap();
    let fwd = capture(principal(&["a", "m", "z"], fwd_attrs));
    let fwd_out = encode_identity_evidence(&fwd).unwrap();
    assert!(
        fwd_out.expose_secret().as_slice() == expected.as_slice(),
        "forward insertion must encode to the same canonical bytes"
    );
    // Re-encoding the same evidence is deterministic.
    let again = encode_identity_evidence(&ev).unwrap();
    assert!(
        again.expose_secret().as_slice() == expected.as_slice(),
        "re-encoding the same evidence must be deterministic"
    );
}

#[test]
fn raw_text_bytes_pass_through_verbatim() {
    // NUL, newline, quote, backslash and UTF-8 bytes are not escaped,
    // trimmed or normalized.
    let raw = "a\0b\nc\"d\\e\u{00e9}"; // includes precomposed e-acute
    expect(
        AttrValue::Scalar(Scalar::String(raw.into())),
        b"\x01\x00\x00\x00\x0ba\0b\nc\"d\\e\xc3\xa9",
    );
    // Combining sequence (e + U+0301) is not normalized to the precomposed
    // form: the two encodings differ in length and bytes.
    let combining = "e\u{0301}"; // 0x65 0xcc 0x81
    expect(
        AttrValue::Scalar(Scalar::String(combining.into())),
        b"\x01\x00\x00\x00\x03e\xcc\x81",
    );
    // Subject containing `|` stays verbatim; groups and attr names carry
    // UTF-8 bytes verbatim.
    let mut attrs = Attrs::new();
    attrs
        .insert("n\u{00e9}", AttrValue::Scalar(Scalar::Int(7)))
        .unwrap();
    let p = Principal {
        id: PrincipalId::new("iss", "u|v"),
        issuer: "iss".to_owned(),
        subject: "u|v".to_owned(),
        groups: ["g\u{00e9}"].iter().map(|g| (*g).to_owned()).collect(),
        attrs,
    };
    let ev = capture(p);
    let mut expected = b"SIED\x00\x01\x00\x00\x00\x03iss\x00\x00\x00\x03u|v".to_vec();
    expected.extend_from_slice(b"\x00\x00\x00\x01\x00\x00\x00\x03g\xc3\xa9");
    expected.extend_from_slice(
        b"\x00\x00\x00\x01\x00\x00\x00\x03n\xc3\xa9\x02\x00\x00\x00\x00\x00\x00\x00\x07",
    );
    expected.extend_from_slice(&fixture_tail());
    let out = encode_identity_evidence(&ev).unwrap();
    assert!(
        out.expose_secret().as_slice() == expected.as_slice(),
        "UTF-8 and `|`-subject bytes must pass through verbatim"
    );
}

#[test]
fn encoded_plaintext_bridges_to_aead_byte_integrity() {
    // Byte-integrity bridge only: seal/open returns the same plaintext.
    // This is not a DTO decode and attests nothing about identity.
    let kid = SnapshotKeyId::parse("k1").unwrap();
    let ring = SnapshotKeyRing::new(
        Some(kid.clone()),
        vec![SnapshotKey::new(kid, SecretBox::new(Box::new([0x2A; 32])))],
    )
    .unwrap();
    let pid = PrincipalId::new("iss", "sub");
    let digest = [0x44; 32];
    let ctx = SnapshotContext::new("e1", &digest, &pid, 1, 100, 1000, &FP_P).unwrap();
    let mut attrs = Attrs::new();
    attrs
        .insert("a", AttrValue::Scalar(Scalar::Bool(true)))
        .unwrap();
    let ev = capture(principal(&["g"], attrs));
    let enc = encode_identity_evidence(&ev).unwrap();
    let sealed = seal_snapshot(&ring, &ctx, &enc).unwrap();
    let opened = open_snapshot(&ring, &ctx, sealed.as_bytes()).unwrap();
    assert!(
        opened.expose_secret().as_slice() == enc.expose_secret().as_slice(),
        "AEAD round-trip must preserve the encoded bytes"
    );
}

#[test]
fn output_secretbox_and_errors_never_expose_material() {
    let iss = "ISSC";
    let sub = "SUBC";
    let fp = *b"FP_CODEC_CANARY_MUST_NOT_LEAK_00"; // exactly 32 bytes
    let mut attrs = Attrs::new();
    attrs
        .insert("NAMC", AttrValue::Scalar(Scalar::String("VALC".into())))
        .unwrap();
    let p = Principal {
        id: PrincipalId::new(iss, sub),
        issuer: iss.to_owned(),
        subject: sub.to_owned(),
        groups: ["GRPC"].iter().map(|g| (*g).to_owned()).collect(),
        attrs,
    };
    let ev = SessionIdentityEvidence::capture(p, &timeline(), fp, NOW).unwrap();
    let out = encode_identity_evidence(&ev).unwrap();
    // The plaintext itself contains the canaries by design; only redacted
    // renderings are checked. Boolean asserts with constant messages.
    let dbg = format!("{out:?}");
    for bad in [
        "ISSC",
        "SUBC",
        "GRPC",
        "NAMC",
        "VALC",
        "FP_CODEC_CANARY",
        "SIED",
        "[73, 83, 83, 67", // I S S C
        "[70, 80, 95, 67", // F P _ C
        "[83, 73, 69, 68", // S I E D
    ] {
        assert!(
            !dbg.contains(bad),
            "SecretBox Debug must not contain canary material"
        );
    }
    for e in [
        IdentityEncodeError::UnsupportedVersion,
        IdentityEncodeError::UnsupportedValue,
        IdentityEncodeError::TooLarge,
        IdentityEncodeError::AllocationFailed,
        IdentityEncodeError::InternalInvariant,
    ] {
        let txt = format!("{e} {e:?}");
        for bad in ["ISSC", "SUBC", "VALC", "FP_CODEC_CANARY", "[73, 83, 83, 67"] {
            assert!(
                !txt.contains(bad),
                "error output must not contain canary material"
            );
        }
    }
}
