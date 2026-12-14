//! Typed identity snapshot seal/restore (slice B3f, `13-B3F-SNAPSHOT.md`).
//!
//! Public-seam tests only. The primary legal input is the independent
//! 96-byte literal plaintext sealed via raw `seal_snapshot` — never via the
//! typed seal or the encoder. Result assertions are booleans with constant
//! failure messages so failures never print secrets.

use ontoforge_auth::session_crypto::{SnapshotContext, open_snapshot, seal_snapshot};
use ontoforge_auth::session_identity::SessionIdentityEvidence;
use ontoforge_auth::session_keys::{SnapshotKey, SnapshotKeyId, SnapshotKeyRing};
use ontoforge_auth::session_snapshot::{
    IdentitySnapshotError, SessionRestoreState, restore_identity_snapshot, seal_identity_snapshot,
};
use ontoforge_auth::{Principal, PrincipalId};
use ontoforge_expr::rowpred::{AttrValue, Attrs, Scalar};
use secrecy::{ExposeSecret, SecretBox};

const DIGEST: [u8; 32] = [0x44; 32];
const FP_P: [u8; 32] = [b'P'; 32];
const NOW: i64 = 1030;

fn ring_with(id: &str, byte: u8) -> SnapshotKeyRing {
    SnapshotKeyRing::new(
        Some(SnapshotKeyId::parse(id).unwrap()),
        vec![SnapshotKey::new(
            SnapshotKeyId::parse(id).unwrap(),
            SecretBox::new(Box::new([byte; 32])),
        )],
    )
    .unwrap()
}

fn context(pid: &PrincipalId) -> SnapshotContext<'_> {
    SnapshotContext::new("e1", &DIGEST, pid, 1, 1020, 3000, &FP_P).unwrap()
}

fn state() -> SessionRestoreState {
    SessionRestoreState {
        last_activity_at: 1020,
        idle_expires_at: 1800,
        revoked_at: None,
    }
}

/// The B3e literal 96-byte `SIED` v1 plaintext: iss/sub, group g, attr
/// a=Bool(true), times 1000/1010/1900, fingerprint "PPP...".
fn literal_dto() -> Vec<u8> {
    let mut v = b"SIED\x00\x01\x00\x00\x00\x03iss\x00\x00\x00\x03sub\
\x00\x00\x00\x01\x00\x00\x00\x01g\
\x00\x00\x00\x01\x00\x00\x00\x01a\
\x03\x01"
        .to_vec();
    v.extend_from_slice(b"\x00\x00\x00\x00\x00\x00\x03\xe8");
    v.extend_from_slice(b"\x00\x00\x00\x00\x00\x00\x03\xf2");
    v.extend_from_slice(b"\x00\x00\x00\x00\x00\x00\x07\x6c");
    v.extend_from_slice(&FP_P);
    v
}

fn sealed_literal(ring: &SnapshotKeyRing) -> Vec<u8> {
    let pid = PrincipalId::new("iss", "sub");
    let ctx = context(&pid);
    let pt = SecretBox::new(Box::new(literal_dto()));
    seal_snapshot(ring, &ctx, &pt).unwrap().as_bytes().to_vec()
}

#[test]
fn literal_fixture_restores_through_public_seam() {
    let pid = PrincipalId::new("iss", "sub");
    let ring = ring_with("k1", 0x0A);
    let ctx = context(&pid);
    let env = sealed_literal(&ring);
    let ev = restore_identity_snapshot(&ring, &ctx, state(), NOW, &env).unwrap();
    let p = ev.principal();
    assert!(
        p.issuer == "iss" && p.subject == "sub" && p.groups.len() == 1,
        "restored evidence must carry the fixture identity"
    );
    assert!(
        p.id == PrincipalId::new("iss", "sub"),
        "canonical id must be issuer|subject"
    );
    assert!(p.groups.contains("g"), "fixture group must restore");
    assert!(
        matches!(p.attrs.get("a"), AttrValue::Scalar(Scalar::Bool(true))),
        "attr a must be Bool(true)"
    );
    assert!(
        ev.policy_fingerprint() == &FP_P,
        "fingerprint must restore verbatim"
    );
    assert!(
        ev.times().issued_at == 1000
            && ev.times().verified_at == 1010
            && ev.times().token_expires_at == 1900,
        "restored evidence must carry the fixture timestamps"
    );
}

fn timeline() -> ontoforge_auth::session::SessionTimeline {
    ontoforge_auth::session::SessionTimeline {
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

fn evidence(groups: &[&str], attrs: ontoforge_expr::rowpred::Attrs) -> SessionIdentityEvidence {
    let p = Principal {
        id: PrincipalId::new("iss", "sub"),
        issuer: "iss".to_owned(),
        subject: "sub".to_owned(),
        groups: groups.iter().map(|g| (*g).to_owned()).collect(),
        attrs,
    };
    SessionIdentityEvidence::capture(p, &timeline(), FP_P, NOW).unwrap()
}

#[test]
fn typed_seal_then_restore_roundtrips_evidence() {
    let pid = PrincipalId::new("iss", "sub");
    let ring = ring_with("k1", 0x0A);
    let ctx = context(&pid);
    let mut attrs = Attrs::new();
    attrs
        .insert("a", AttrValue::Scalar(Scalar::Bool(true)))
        .unwrap();
    let ev = evidence(&["g"], attrs);
    let sealed = seal_identity_snapshot(&ring, &ctx, &ev).unwrap();
    // The typed seal produces a byte envelope decodable by the raw seam.
    let opened = open_snapshot(&ring, &ctx, sealed.as_bytes()).unwrap();
    assert!(
        opened.expose_secret().as_slice() == literal_dto().as_slice(),
        "typed seal must emit the canonical SIED bytes"
    );
    let back = restore_identity_snapshot(&ring, &ctx, state(), NOW, sealed.as_bytes()).unwrap();
    assert!(
        back.principal().issuer == "iss" && back.principal().subject == "sub",
        "typed round-trip must restore the identity"
    );
    // Identity mismatch is rejected before encoding.
    let other = PrincipalId::new("iss", "other");
    let wrong_ctx = context(&other);
    assert_eq!(
        seal_identity_snapshot(&ring, &wrong_ctx, &ev).map(|_| ()),
        Err(IdentitySnapshotError::ContextMismatch)
    );
    // Keyring failures surface as ResourceUnavailable, not envelope errors.
    let decrypt_only = SnapshotKeyRing::new(
        None,
        vec![SnapshotKey::new(
            SnapshotKeyId::parse("k1").unwrap(),
            SecretBox::new(Box::new([0x0A; 32])),
        )],
    )
    .unwrap();
    assert_eq!(
        seal_identity_snapshot(&decrypt_only, &ctx, &ev).map(|_| ()),
        Err(IdentitySnapshotError::ResourceUnavailable)
    );
}

fn dto_with(payload: &[u8]) -> Vec<u8> {
    let mut v = b"SIED\x00\x01\x00\x00\x00\x03iss\x00\x00\x00\x03sub\
\x00\x00\x00\x01\x00\x00\x00\x01g\
\x00\x00\x00\x01\x00\x00\x00\x01a"
        .to_vec();
    v.extend_from_slice(payload);
    v.extend_from_slice(b"\x00\x00\x00\x00\x00\x00\x03\xe8");
    v.extend_from_slice(b"\x00\x00\x00\x00\x00\x00\x03\xf2");
    v.extend_from_slice(b"\x00\x00\x00\x00\x00\x00\x07\x6c");
    v.extend_from_slice(&FP_P);
    v
}

fn restore_dto(payload: &[u8]) -> Result<SessionIdentityEvidence, IdentitySnapshotError> {
    let pid = PrincipalId::new("iss", "sub");
    let ring = ring_with("k1", 0x0A);
    let ctx = context(&pid);
    let pt = SecretBox::new(Box::new(dto_with(payload)));
    let env = seal_snapshot(&ring, &ctx, &pt).unwrap();
    restore_identity_snapshot(&ring, &ctx, state(), NOW, env.as_bytes())
}

#[test]
fn all_value_types_restore_from_handwritten_payloads() {
    let ok = |payload: &[u8]| restore_dto(payload).unwrap();
    // Null: the attr entry must explicitly exist (attrs.get would also
    // report Null for a missing entry).
    let ev = ok(b"\x00");
    let mut found_null = false;
    for (name, value) in ev.principal().attrs.iter() {
        if name == "a" && *value == AttrValue::Null {
            found_null = true;
        }
    }
    assert!(found_null, "Null attr must exist as an explicit entry");
    // String with raw bytes: NUL, quote, backslash, UTF-8 verbatim.
    let ev = ok(b"\x01\x00\x00\x00\x07s\0\"t\\\xc3\xa9");
    let is_str =
        |v: &AttrValue, s: &str| matches!(v, AttrValue::Scalar(Scalar::String(x)) if x == s);
    assert!(
        is_str(ev.principal().attrs.get("a"), "s\0\"t\\\u{00e9}"),
        "string must restore verbatim"
    );
    // Int extremes.
    for (payload, want) in [
        (b"\x02\xff\xff\xff\xff\xff\xff\xff\xff".as_slice(), -1i64),
        (b"\x02\x80\x00\x00\x00\x00\x00\x00\x00".as_slice(), i64::MIN),
        (b"\x02\x7f\xff\xff\xff\xff\xff\xff\xff".as_slice(), i64::MAX),
    ] {
        let ev = ok(payload);
        assert!(
            matches!(ev.principal().attrs.get("a"), AttrValue::Scalar(Scalar::Int(i)) if *i == want),
            "int must restore exactly"
        );
    }
    // Bool false.
    let ev = ok(b"\x03\x00");
    assert!(
        matches!(
            ev.principal().attrs.get("a"),
            AttrValue::Scalar(Scalar::Bool(false))
        ),
        "bool false must restore"
    );
    // Non-palindrome string list with empty and repeated elements.
    let ev = ok(b"\x04\x00\x00\x00\x04\x00\x00\x00\x01b\x00\x00\x00\x00\
\x00\x00\x00\x01a\x00\x00\x00\x01b");
    let want = ["b", "", "a", "b"];
    if let AttrValue::List(items) = ev.principal().attrs.get("a") {
        assert!(
            items.len() == 4
                && items
                    .iter()
                    .zip(&want)
                    .all(|(e, w)| matches!(e, Scalar::String(s) if s == w)),
            "string list must preserve order, repeats and empty items"
        );
    } else {
        panic!("string list must restore");
    }
    // Non-palindrome int list with signed duplicates.
    let ev = ok(b"\x05\x00\x00\x00\x04\xff\xff\xff\xff\xff\xff\xff\xfe\
\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x07\
\xff\xff\xff\xff\xff\xff\xff\xfe");
    if let AttrValue::List(items) = ev.principal().attrs.get("a") {
        let want = [-2i64, 0, 7, -2];
        assert!(
            items.len() == 4
                && items
                    .iter()
                    .zip(&want)
                    .all(|(e, w)| matches!(e, Scalar::Int(i) if *i == *w)),
            "int list must preserve order, signs and repeats"
        );
    } else {
        panic!("int list must restore");
    }
    // Untyped empty list.
    let ev = ok(b"\x06");
    assert!(
        matches!(ev.principal().attrs.get("a"), AttrValue::List(v) if v.is_empty()),
        "empty list must restore"
    );
}

fn restore_bytes(dto: Vec<u8>) -> Result<SessionIdentityEvidence, IdentitySnapshotError> {
    let pid = PrincipalId::new("iss", "sub");
    let ring = ring_with("k1", 0x0A);
    let ctx = context(&pid);
    let pt = SecretBox::new(Box::new(dto));
    let env = seal_snapshot(&ring, &ctx, &pt).unwrap();
    restore_identity_snapshot(&ring, &ctx, state(), NOW, env.as_bytes())
}

#[test]
fn malformed_dtos_reject_as_invalid_evidence() {
    let good = literal_dto();
    let invalid = |mut dto: Vec<u8>, edit: &dyn Fn(&mut Vec<u8>)| {
        edit(&mut dto);
        restore_bytes(dto).map(|_| ())
    };
    // Magic and version.
    assert_eq!(
        invalid(good.clone(), &|d| d[0] = b'X'),
        Err(IdentitySnapshotError::InvalidEvidence)
    );
    assert_eq!(
        invalid(good.clone(), &|d| d[5] = 2),
        Err(IdentitySnapshotError::InvalidEvidence)
    );
    // Truncation at every boundary region and appending bytes.
    for cut in [3, 7, 30, 44, 60, 90, 95] {
        assert_eq!(
            invalid(good.clone(), &move |d: &mut Vec<u8>| {
                d.truncate(cut);
            }),
            Err(IdentitySnapshotError::InvalidEvidence)
        );
    }
    assert_eq!(
        invalid(good.clone(), &|d| d.push(0)),
        Err(IdentitySnapshotError::InvalidEvidence)
    );
    // Unknown tag, non-canonical bool, zero-count typed lists. The attr
    // payload of the 96-byte fixture starts at offset 38.
    assert_eq!(
        invalid(good.clone(), &|d| d[38] = 0x07),
        Err(IdentitySnapshotError::InvalidEvidence)
    );
    assert_eq!(
        invalid(good.clone(), &|d| d[39] = 0x02),
        Err(IdentitySnapshotError::InvalidEvidence)
    );
    // Tag 04/05 with a zero element count.
    for tag in [0x04u8, 0x05] {
        let mut d = dto_with(b"");
        d.splice(38..38, [tag, 0x00, 0x00, 0x00, 0x00]);
        assert_eq!(
            restore_bytes(d).map(|_| ()),
            Err(IdentitySnapshotError::InvalidEvidence)
        );
    }
    // Invalid UTF-8 in a string value and in the issuer field.
    assert_eq!(
        invalid(good.clone(), &|d| {
            d.splice(38..40, [0x01, 0x00, 0x00, 0x00, 0x01, 0xff]);
        }),
        Err(IdentitySnapshotError::InvalidEvidence)
    );
    assert_eq!(
        invalid(good.clone(), &|d| d[10] = 0xff),
        Err(IdentitySnapshotError::InvalidEvidence)
    );
    // A huge declared length must fail fast without allocation.
    let mut d = literal_dto();
    d[6] = 0x7f;
    d[7] = 0xff;
    d[8] = 0xff;
    d[9] = 0xff;
    assert_eq!(
        restore_bytes(d).map(|_| ()),
        Err(IdentitySnapshotError::InvalidEvidence)
    );
    // Envelope above the overall max is EnvelopeRejected, not InvalidEvidence.
    let pid = PrincipalId::new("iss", "sub");
    let ring = ring_with("k1", 0x0A);
    let ctx = context(&pid);
    let big = vec![0u8; 262_255];
    assert_eq!(
        restore_identity_snapshot(&ring, &ctx, state(), NOW, &big).map(|_| ()),
        Err(IdentitySnapshotError::EnvelopeRejected)
    );
}

fn dto_parts(groups: &[&[u8]], attrs: &[(&[u8], &[u8])]) -> Vec<u8> {
    let mut v = b"SIED\x00\x01\x00\x00\x00\x03iss\x00\x00\x00\x03sub".to_vec();
    v.extend_from_slice(&u32::try_from(groups.len()).unwrap().to_be_bytes());
    for g in groups {
        v.extend_from_slice(&u32::try_from(g.len()).unwrap().to_be_bytes());
        v.extend_from_slice(g);
    }
    v.extend_from_slice(&u32::try_from(attrs.len()).unwrap().to_be_bytes());
    for (name, payload) in attrs {
        v.extend_from_slice(&u32::try_from(name.len()).unwrap().to_be_bytes());
        v.extend_from_slice(name);
        v.extend_from_slice(payload);
    }
    v.extend_from_slice(b"\x00\x00\x00\x00\x00\x00\x03\xe8");
    v.extend_from_slice(b"\x00\x00\x00\x00\x00\x00\x03\xf2");
    v.extend_from_slice(b"\x00\x00\x00\x00\x00\x00\x07\x6c");
    v.extend_from_slice(&FP_P);
    v
}

#[test]
fn unordered_or_duplicate_groups_and_attrs_reject() {
    let int = b"\x02\x00\x00\x00\x00\x00\x00\x00\x07".as_slice(); // Int(7)
    // Reversed and duplicated groups.
    for groups in [
        vec![b"b".as_slice(), b"a".as_slice()],
        vec![b"a".as_slice(), b"a".as_slice()],
    ] {
        let dto = dto_parts(&groups, &[(b"a", b"\x03\x01")]);
        assert_eq!(
            restore_bytes(dto).map(|_| ()),
            Err(IdentitySnapshotError::InvalidEvidence)
        );
    }
    // Reversed and duplicated attr names.
    for attrs in [
        vec![
            (b"b".as_slice(), int),
            (b"a".as_slice(), b"\x03\x01".as_slice()),
        ],
        vec![
            (b"a".as_slice(), int),
            (b"a".as_slice(), b"\x03\x01".as_slice()),
        ],
    ] {
        let dto = dto_parts(&[b"g"], &attrs);
        assert_eq!(
            restore_bytes(dto).map(|_| ()),
            Err(IdentitySnapshotError::InvalidEvidence)
        );
    }
    // Canonical order with distinct keys still passes.
    let dto = dto_parts(&[b"a", b"g"], &[(b"a", b"\x03\x01"), (b"z", int)]);
    assert!(restore_bytes(dto).is_ok(), "canonical order must restore");
}

fn dto_full(issuer: &[u8], subject: &[u8], groups: &[&[u8]], attrs: &[(&[u8], &[u8])]) -> Vec<u8> {
    let mut v = b"SIED\x00\x01".to_vec();
    for t in [issuer, subject] {
        v.extend_from_slice(&u32::try_from(t.len()).unwrap().to_be_bytes());
        v.extend_from_slice(t);
    }
    v.extend_from_slice(&u32::try_from(groups.len()).unwrap().to_be_bytes());
    for g in groups {
        v.extend_from_slice(&u32::try_from(g.len()).unwrap().to_be_bytes());
        v.extend_from_slice(g);
    }
    v.extend_from_slice(&u32::try_from(attrs.len()).unwrap().to_be_bytes());
    for (name, payload) in attrs {
        v.extend_from_slice(&u32::try_from(name.len()).unwrap().to_be_bytes());
        v.extend_from_slice(name);
        v.extend_from_slice(payload);
    }
    v.extend_from_slice(b"\x00\x00\x00\x00\x00\x00\x03\xe8");
    v.extend_from_slice(b"\x00\x00\x00\x00\x00\x00\x03\xf2");
    v.extend_from_slice(b"\x00\x00\x00\x00\x00\x00\x07\x6c");
    v.extend_from_slice(&FP_P);
    v
}

fn texts(n: usize, width: usize, prefix: u8) -> Vec<Vec<u8>> {
    // `n` strictly ascending strings, e.g. prefix + zero-padded index.
    (0..n)
        .map(|i| {
            let mut s = vec![prefix];
            s.extend_from_slice(format!("{i:04}").as_bytes());
            s.resize(width.max(s.len()), b'x');
            s
        })
        .collect()
}

#[test]
fn field_count_and_logical_caps_reject() {
    let int = b"\x02\x00\x00\x00\x00\x00\x00\x00\x07".as_slice();
    let bad = |dto: Vec<u8>| restore_bytes(dto).map(|_| ());
    // Issuer/subject: nonempty, issuer without '|', each <=4096.
    assert_eq!(
        bad(dto_full(b"", b"sub", &[], &[])),
        Err(IdentitySnapshotError::InvalidEvidence)
    );
    assert_eq!(
        bad(dto_full(b"iss", b"", &[], &[])),
        Err(IdentitySnapshotError::InvalidEvidence)
    );
    assert_eq!(
        bad(dto_full(b"i|x", b"sub", &[], &[])),
        Err(IdentitySnapshotError::InvalidEvidence)
    );
    assert_eq!(
        bad(dto_full(&vec![b'i'; 4097], b"sub", &[], &[])),
        Err(IdentitySnapshotError::InvalidEvidence)
    );
    assert_eq!(
        bad(dto_full(b"iss", &vec![b's'; 4097], &[], &[])),
        Err(IdentitySnapshotError::InvalidEvidence)
    );
    // Group string >4096; group count >1024 (full ascending body).
    let big_group = vec![b'g'; 4097];
    assert_eq!(
        bad(dto_parts(&[&big_group], &[])),
        Err(IdentitySnapshotError::InvalidEvidence)
    );
    let gs: Vec<Vec<u8>> = texts(1025, 5, b'g');
    let grefs: Vec<&[u8]> = gs.iter().map(Vec::as_slice).collect();
    assert_eq!(
        bad(dto_parts(&grefs, &[])),
        Err(IdentitySnapshotError::InvalidEvidence)
    );
    // Attr count >128 (full ascending body); attr name empty and >256.
    let as_: Vec<Vec<u8>> = texts(129, 5, b'a');
    let a_attrs: Vec<(&[u8], &[u8])> = as_.iter().map(|n| (n.as_slice(), int)).collect();
    assert_eq!(
        bad(dto_parts(&[], &a_attrs)),
        Err(IdentitySnapshotError::InvalidEvidence)
    );
    let long_name = vec![b'n'; 257];
    assert_eq!(
        bad(dto_parts(&[], &[(&long_name, int)])),
        Err(IdentitySnapshotError::InvalidEvidence)
    );
    // String value >4096; string-list element >4096; list count >1024.
    let big_str = {
        let mut p = b"\x01".to_vec();
        p.extend_from_slice(&4097u32.to_be_bytes());
        p.extend_from_slice(&vec![b's'; 4097]);
        p
    };
    assert_eq!(
        bad(dto_parts(&[], &[(b"a", &big_str)])),
        Err(IdentitySnapshotError::InvalidEvidence)
    );
    let mut big_elem = b"\x04\x00\x00\x00\x01".to_vec();
    big_elem.extend_from_slice(&4097u32.to_be_bytes());
    big_elem.extend_from_slice(&vec![b'e'; 4097]);
    assert_eq!(
        bad(dto_parts(&[], &[(b"a", &big_elem)])),
        Err(IdentitySnapshotError::InvalidEvidence)
    );
    let mut many = b"\x04\x00\x00\x04\x01".to_vec(); // count 1025
    for _ in 0..1025 {
        many.extend_from_slice(&0u32.to_be_bytes()); // empty strings
    }
    assert_eq!(
        bad(dto_parts(&[], &[(b"a", &many)])),
        Err(IdentitySnapshotError::InvalidEvidence)
    );
    // Exact logical cap 65536: iss+sub=6, names a,b,i=3, numeric 9,
    // string list a: 15*4096 + last N.
    let logical = |last: usize| {
        let mut p = b"\x04\x00\x00\x00\x10".to_vec(); // 16 strings
        for _ in 0..15 {
            p.extend_from_slice(&4096u32.to_be_bytes());
            p.extend_from_slice(&vec![b'x'; 4096]);
        }
        p.extend_from_slice(&u32::try_from(last).unwrap().to_be_bytes());
        p.extend_from_slice(&vec![b'x'; last]);
        dto_full(
            b"iss",
            b"sub",
            &[],
            &[
                (b"a", p.as_slice()),
                (b"b", b"\x03\x01".as_slice()),
                (b"i", int),
            ],
        )
    };
    assert!(
        restore_bytes(logical(4078)).is_ok(),
        "logical total 65536 must restore"
    );
    assert_eq!(
        restore_bytes(logical(4079)).map(|_| ()),
        Err(IdentitySnapshotError::InvalidEvidence)
    );
}

fn restore_with(
    ring: &SnapshotKeyRing,
    ctx: &SnapshotContext<'_>,
    st: SessionRestoreState,
    now: i64,
    dto: Vec<u8>,
) -> Result<SessionIdentityEvidence, IdentitySnapshotError> {
    let pt = SecretBox::new(Box::new(dto));
    let env = seal_snapshot(ring, ctx, &pt).unwrap();
    restore_identity_snapshot(ring, ctx, st, now, env.as_bytes())
}

#[test]
fn dto_identity_and_policy_must_match_expected_context() {
    let pid = PrincipalId::new("iss", "sub");
    let ring = ring_with("k1", 0x0A);
    let ctx = context(&pid);
    // Same plaintext resealed under a context whose fields differ must fail
    // authentication before any identity check (covered in B3d); here the
    // DTO's own identity/policy fields are varied under the SAME expected.
    for dto in [
        dto_full(b"oth", b"sub", &[b"g"], &[(b"a", b"\x03\x01")]), // issuer
        dto_full(b"iss", b"oth", &[b"g"], &[(b"a", b"\x03\x01")]), // subject
    ] {
        assert_eq!(
            restore_with(&ring, &ctx, state(), NOW, dto).map(|_| ()),
            Err(IdentitySnapshotError::ContextMismatch)
        );
    }
    // Fingerprint mismatch.
    let mut dto = literal_dto();
    let n = dto.len();
    dto[n - 1] ^= 1;
    assert_eq!(
        restore_with(&ring, &ctx, state(), NOW, dto).map(|_| ()),
        Err(IdentitySnapshotError::ContextMismatch)
    );
    // Subject containing '|' restores verbatim under its own context.
    let piped = PrincipalId::new("iss", "u|v");
    let pctx = context(&piped);
    let dto = dto_full(b"iss", b"u|v", &[b"g"], &[(b"a", b"\x03\x01")]);
    assert!(restore_with(&ring, &pctx, state(), NOW, dto).is_ok());
    // Keyring failures: unknown id, tampered body, empty ring.
    let env = sealed_literal(&ring);
    let other_ring = ring_with("k2", 0x0B);
    assert_eq!(
        restore_identity_snapshot(&other_ring, &ctx, state(), NOW, &env).map(|_| ()),
        Err(IdentitySnapshotError::EnvelopeRejected)
    );
    let mut bad = env.clone();
    let l = bad.len();
    bad[l - 1] ^= 1;
    assert_eq!(
        restore_identity_snapshot(&ring, &ctx, state(), NOW, &bad).map(|_| ()),
        Err(IdentitySnapshotError::EnvelopeRejected)
    );
    let empty = SnapshotKeyRing::new(None, vec![]).unwrap();
    assert_eq!(
        restore_identity_snapshot(&empty, &ctx, state(), NOW, &env).map(|_| ()),
        Err(IdentitySnapshotError::EnvelopeRejected)
    );
    // Decrypt-only ring retaining the key still restores.
    let dec_only = SnapshotKeyRing::new(
        None,
        vec![SnapshotKey::new(
            SnapshotKeyId::parse("k1").unwrap(),
            SecretBox::new(Box::new([0x0A; 32])),
        )],
    )
    .unwrap();
    assert!(restore_identity_snapshot(&dec_only, &ctx, state(), NOW, &env).is_ok());
}

fn time_dto(issued: i64, verified: i64, token_exp: i64) -> Vec<u8> {
    let mut v = b"SIED\x00\x01\x00\x00\x00\x03iss\x00\x00\x00\x03sub\
\x00\x00\x00\x01\x00\x00\x00\x01g\
\x00\x00\x00\x01\x00\x00\x00\x01a\
\x03\x01"
        .to_vec();
    v.extend_from_slice(&issued.to_be_bytes());
    v.extend_from_slice(&verified.to_be_bytes());
    v.extend_from_slice(&token_exp.to_be_bytes());
    v.extend_from_slice(&FP_P);
    v
}

#[test]
fn temporal_policy_and_revocation_boundaries() {
    let pid = PrincipalId::new("iss", "sub");
    let ring = ring_with("k1", 0x0A);
    let ctx = context(&pid); // created 1020, absolute 3000
    let restore = |st: SessionRestoreState, now: i64| {
        restore_with(&ring, &ctx, st, now, literal_dto()).map(|_| ())
    };
    // Baseline passes; equality at idle/absolute rejects; reversed DTO times reject.
    assert!(restore(state(), NOW).is_ok());
    assert_eq!(
        restore(state(), 1800),
        Err(IdentitySnapshotError::SessionRejected)
    );
    assert_eq!(
        restore(state(), 3000),
        Err(IdentitySnapshotError::SessionRejected)
    );
    // revoked_at Some rejects first, including anomalous/future values.
    for r in [Some(1500), Some(i64::MAX), Some(-5)] {
        let mut st = state();
        st.revoked_at = r;
        assert_eq!(
            restore(st, NOW),
            Err(IdentitySnapshotError::SessionRejected)
        );
    }
    // DTO with misordered times reaches the shared policy and is rejected.
    let bad_order = time_dto(1010, 1000, 1900); // issued > verified
    assert_eq!(
        restore_with(&ring, &ctx, state(), NOW, bad_order).map(|_| ()),
        Err(IdentitySnapshotError::SessionRejected)
    );
    // Supplementary case where several deadlines have already passed
    // (idle 1800 fires first at now 1900); the independent typed identity-age
    // renewal check lives in typed_seal_never_renews_stale_identity_times.
    assert_eq!(
        restore(state(), 1900),
        Err(IdentitySnapshotError::SessionRejected)
    );
    // Identity-age cap overflow: created/last/now=MAX-2, deadlines=MAX.
    let big_ctx =
        SnapshotContext::new("e1", &DIGEST, &pid, 1, i64::MAX - 2, i64::MAX, &FP_P).unwrap();
    let big_state = SessionRestoreState {
        last_activity_at: i64::MAX - 2,
        idle_expires_at: i64::MAX,
        revoked_at: None,
    };
    for (issued, verified) in [
        (i64::MAX - 899, i64::MAX - 898),
        (i64::MAX - 900, i64::MAX - 899),
    ] {
        let dto = time_dto(issued, verified, i64::MAX);
        assert_eq!(
            restore_with(&ring, &big_ctx, big_state, i64::MAX - 2, dto).map(|_| ()),
            Err(IdentitySnapshotError::SessionRejected)
        );
    }
    // Control: caps that just fit restore at the same row/now.
    let ok_dto = time_dto(i64::MAX - 901, i64::MAX - 900, i64::MAX);
    assert!(restore_with(&ring, &big_ctx, big_state, i64::MAX - 2, ok_dto).is_ok());
}

#[test]
fn state_and_error_output_never_contains_material() {
    let st = SessionRestoreState {
        last_activity_at: 1_710_000_000,
        idle_expires_at: 1_710_000_300,
        revoked_at: Some(1_710_001_234),
    };
    let dbg = format!("{st:?}");
    for bad in ["1710000000", "1710000300", "1710001234", "1020", "1800"] {
        assert!(
            !dbg.contains(bad),
            "state Debug must not contain field values"
        );
    }
    for e in [
        IdentitySnapshotError::EnvelopeRejected,
        IdentitySnapshotError::InvalidEvidence,
        IdentitySnapshotError::ContextMismatch,
        IdentitySnapshotError::SessionRejected,
        IdentitySnapshotError::ResourceUnavailable,
    ] {
        let txt = format!("{e} {e:?}");
        for bad in ["ISSC", "CANARY", "iss", "sub", "[73, 83"] {
            assert!(
                !txt.contains(bad),
                "error output must not contain input material"
            );
        }
    }
}

#[test]
fn every_truncated_prefix_rejects() {
    let good = literal_dto();
    for cut in 0..good.len() {
        let dto = good[..cut].to_vec();
        assert_eq!(
            restore_bytes(dto).map(|_| ()),
            Err(IdentitySnapshotError::InvalidEvidence),
            "every truncated prefix must reject"
        );
    }
}

#[test]
fn max_declared_lengths_reject_fast() {
    let head = || b"SIED\x00\x01\x00\x00\x00\x03iss\x00\x00\x00\x03sub".to_vec();
    let mut cases: Vec<Vec<u8>> = Vec::new();
    // Issuer text length ffffffff.
    let mut v = b"SIED\x00\x01".to_vec();
    v.extend_from_slice(&u32::MAX.to_be_bytes());
    cases.push(v);
    // Group count ffffffff.
    let mut v = head();
    v.extend_from_slice(&u32::MAX.to_be_bytes());
    cases.push(v);
    // Attr count ffffffff (after groups = 0).
    let mut v = head();
    v.extend_from_slice(&0u32.to_be_bytes());
    v.extend_from_slice(&u32::MAX.to_be_bytes());
    cases.push(v);
    // Attr name length ffffffff.
    let mut v = head();
    v.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 1]);
    v.extend_from_slice(&u32::MAX.to_be_bytes());
    cases.push(v);
    // One attr "a" whose payloads declare ffffffff: String, StrList, IntList.
    for payload in [b"\x01".as_slice(), b"\x04".as_slice(), b"\x05".as_slice()] {
        let mut v = head();
        v.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 1]);
        v.extend_from_slice(&1u32.to_be_bytes());
        v.push(b'a');
        v.extend_from_slice(payload);
        v.extend_from_slice(&u32::MAX.to_be_bytes());
        cases.push(v);
    }
    for dto in cases {
        assert_eq!(
            restore_bytes(dto).map(|_| ()),
            Err(IdentitySnapshotError::InvalidEvidence),
            "declared u32::MAX must reject before proportional work"
        );
    }
}

#[test]
fn field_and_count_maxima_restore() {
    let ring = ring_with("k1", 0x0A);
    let int = b"\x02\x00\x00\x00\x00\x00\x00\x00\x07".as_slice();
    let under = |issuer: &str, subject: &str, dto: Vec<u8>| {
        let pid = PrincipalId::new(issuer, subject);
        let ctx = context(&pid);
        let pt = SecretBox::new(Box::new(dto));
        let env = seal_snapshot(&ring, &ctx, &pt).unwrap();
        restore_identity_snapshot(&ring, &ctx, state(), NOW, env.as_bytes())
    };
    // Issuer and subject at exactly 4096 bytes.
    let iss4k = "i".repeat(4096);
    assert!(
        under(&iss4k, "sub", dto_full(iss4k.as_bytes(), b"sub", &[], &[])).is_ok(),
        "issuer 4096 must restore"
    );
    let sub4k = "s".repeat(4096);
    assert!(
        under("iss", &sub4k, dto_full(b"iss", sub4k.as_bytes(), &[], &[])).is_ok(),
        "subject 4096 must restore"
    );
    // Group string 4096; group count 1024 (distinct, ascending).
    let g4k = vec![b'g'; 4096];
    assert!(
        under("iss", "sub", dto_full(b"iss", b"sub", &[&g4k], &[])).is_ok(),
        "group 4096 must restore"
    );
    let gs = texts(1024, 5, b'g');
    let grefs: Vec<&[u8]> = gs.iter().map(Vec::as_slice).collect();
    let ev = under("iss", "sub", dto_full(b"iss", b"sub", &grefs, &[])).unwrap();
    assert!(
        ev.principal().groups.len() == 1024,
        "group count 1024 must restore"
    );
    // Attr count 128: a0000..a0127 ascending, each Bool(true).
    let names = texts(128, 5, b'a');
    let a128: Vec<(&[u8], &[u8])> = names
        .iter()
        .map(|n| (n.as_slice(), b"\x03\x01".as_slice()))
        .collect();
    let ev = under("iss", "sub", dto_full(b"iss", b"sub", &[], &a128)).unwrap();
    assert!(
        ev.principal().attrs.iter().count() == 128,
        "attr count 128 must restore"
    );
    // Attr name 256.
    let n256 = vec![b'n'; 256];
    assert!(
        under("iss", "sub", dto_full(b"iss", b"sub", &[], &[(&n256, int)])).is_ok(),
        "attr name 256 must restore"
    );
    // Scalar string 4096.
    let mut s4k = b"\x01".to_vec();
    s4k.extend_from_slice(&4096u32.to_be_bytes());
    s4k.extend_from_slice(&vec![b's'; 4096]);
    assert!(
        under("iss", "sub", dto_full(b"iss", b"sub", &[], &[(b"a", &s4k)])).is_ok(),
        "scalar string 4096 must restore"
    );
    // StrList 1024 elements (empty strings), IntList 1024 elements.
    let mut sl = b"\x04\x00\x00\x04\x00".to_vec(); // count 1024
    for _ in 0..1024 {
        sl.extend_from_slice(&0u32.to_be_bytes());
    }
    let ev = under("iss", "sub", dto_full(b"iss", b"sub", &[], &[(b"a", &sl)])).unwrap();
    assert!(
        matches!(ev.principal().attrs.get("a"), AttrValue::List(v) if v.len() == 1024),
        "StrList 1024 must restore"
    );
    let mut il = b"\x05\x00\x00\x04\x00".to_vec();
    for i in 0..1024i64 {
        il.extend_from_slice(&i.to_be_bytes());
    }
    let ev = under("iss", "sub", dto_full(b"iss", b"sub", &[], &[(b"a", &il)])).unwrap();
    assert!(
        matches!(ev.principal().attrs.get("a"), AttrValue::List(v) if v.len() == 1024),
        "IntList 1024 must restore"
    );
    // Rejects at the same boundaries: empty attr name, IntList 1025 (full body).
    assert_eq!(
        under("iss", "sub", dto_full(b"iss", b"sub", &[], &[(b"", int)])).map(|_| ()),
        Err(IdentitySnapshotError::InvalidEvidence),
        "empty attr name must reject"
    );
    let mut il1025 = b"\x05\x00\x00\x04\x01".to_vec();
    for i in 0..1025i64 {
        il1025.extend_from_slice(&i.to_be_bytes());
    }
    assert_eq!(
        under(
            "iss",
            "sub",
            dto_full(b"iss", b"sub", &[], &[(b"a", &il1025)])
        )
        .map(|_| ()),
        Err(IdentitySnapshotError::InvalidEvidence),
        "IntList 1025 must reject"
    );
}

/// The lead's frozen DTO-size vectors: 64 attrs a000..a063, each a
/// `StringList`; first 63 lists hold 1024 empty strings, the last 794, and the
/// first element of a000 is replaced by 3/4-byte ASCII.
fn dto_at_size(first_len: usize) -> Vec<u8> {
    let mut attrs: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    for i in 0..64u32 {
        let name = format!("a{i:03}").into_bytes();
        let n = if i < 63 { 1024u32 } else { 794 };
        let mut p = vec![0x04];
        p.extend_from_slice(&n.to_be_bytes());
        for j in 0..n {
            let l = if i == 0 && j == 0 { first_len } else { 0 };
            p.extend_from_slice(&u32::try_from(l).unwrap().to_be_bytes());
            p.extend_from_slice(&vec![b'x'; l]);
        }
        attrs.push((name, p));
    }
    let refs: Vec<(&[u8], &[u8])> = attrs
        .iter()
        .map(|(n, p)| (n.as_slice(), p.as_slice()))
        .collect();
    dto_full(b"iss", b"sub", &[], &refs)
}

#[test]
fn exact_dto_size_boundaries_restore() {
    for (first_len, expect, first_str) in [(3usize, 262_143usize, "xxx"), (4, 262_144, "xxxx")] {
        let dto = dto_at_size(first_len);
        assert!(dto.len() == expect, "frozen DTO size must match");
        let ev = restore_bytes(dto).unwrap();
        assert!(
            matches!(ev.principal().attrs.get("a000"), AttrValue::List(v)
                if v.len() == 1024 && matches!(&v[0], Scalar::String(s) if s == first_str)),
            "actual list elements must be preserved at the size boundary"
        );
    }
    // With a 64-byte key id the 262_144 DTO seals to exactly 262_254 and
    // still restores through the outer envelope cap.
    let kid64 = "k".repeat(64);
    let ring = ring_with(&kid64, 0x0A);
    let pid = PrincipalId::new("iss", "sub");
    let ctx = context(&pid);
    let pt = SecretBox::new(Box::new(dto_at_size(4)));
    let env = seal_snapshot(&ring, &ctx, &pt).unwrap();
    assert!(
        env.as_bytes().len() == 262_254,
        "envelope must reach the outer cap"
    );
    assert!(restore_identity_snapshot(&ring, &ctx, state(), NOW, env.as_bytes()).is_ok());
}
#[test]
fn typed_seal_mismatched_identity_or_policy_rejects() {
    let ring = ring_with("k1", 0x0A);
    let pid_tmp = PrincipalId::new("iss", "sub");
    let ctx = context(&pid_tmp);
    let ev = |iss: &str, sub: &str, fp: [u8; 32]| {
        let p = Principal {
            id: PrincipalId::new(iss, sub),
            issuer: iss.to_owned(),
            subject: sub.to_owned(),
            groups: std::collections::BTreeSet::new(),
            attrs: Attrs::new(),
        };
        SessionIdentityEvidence::capture(p, &timeline(), fp, NOW).unwrap()
    };
    for e in [
        ev("oth", "sub", FP_P),
        ev("iss", "oth", FP_P),
        ev("iss", "sub", [b'Q'; 32]),
    ] {
        assert_eq!(
            seal_identity_snapshot(&ring, &ctx, &e).map(|_| ()),
            Err(IdentitySnapshotError::ContextMismatch),
            "typed seal must reject identity/policy mismatch"
        );
    }
}

#[test]
fn every_expected_context_field_is_bound() {
    let pid = PrincipalId::new("iss", "sub");
    let ring = ring_with("k1", 0x0A);
    let env = sealed_literal(&ring);
    let digest2 = [0x55u8; 32];
    let fp_q = [b'Q'; 32];
    let pid2 = PrincipalId::new("iss", "oth");
    let variants = [
        SnapshotContext::new("e2", &DIGEST, &pid, 1, 1020, 3000, &FP_P).unwrap(),
        SnapshotContext::new("e1", &digest2, &pid, 1, 1020, 3000, &FP_P).unwrap(),
        SnapshotContext::new("e1", &DIGEST, &pid2, 1, 1020, 3000, &FP_P).unwrap(),
        SnapshotContext::new("e1", &DIGEST, &pid, 2, 1020, 3000, &FP_P).unwrap(),
        SnapshotContext::new("e1", &DIGEST, &pid, 1, 1021, 3000, &FP_P).unwrap(),
        SnapshotContext::new("e1", &DIGEST, &pid, 1, 1020, 3001, &FP_P).unwrap(),
        SnapshotContext::new("e1", &DIGEST, &pid, 1, 1020, 3000, &fp_q).unwrap(),
    ];
    for c in &variants {
        assert_eq!(
            restore_identity_snapshot(&ring, c, state(), NOW, &env).map(|_| ()),
            Err(IdentitySnapshotError::EnvelopeRejected),
            "each expected AAD field must be bound"
        );
    }
}

#[test]
fn typed_seal_never_renews_stale_identity_times() {
    let pid = PrincipalId::new("iss", "sub");
    let ring = ring_with("k1", 0x0A);
    let ctx = context(&pid);
    let tl = ontoforge_auth::session::SessionTimeline {
        issued_at: 1000,
        verified_at: 1010,
        created_at: 1020,
        last_activity_at: 1020,
        token_expires_at: 5000,
        absolute_expires_at: 3000,
        idle_expires_at: 2500,
        revoked_at: None,
    };
    let p = Principal {
        id: pid.clone(),
        issuer: "iss".to_owned(),
        subject: "sub".to_owned(),
        groups: std::collections::BTreeSet::new(),
        attrs: Attrs::new(),
    };
    let ev = SessionIdentityEvidence::capture(p, &tl, FP_P, NOW).unwrap();
    let row = SessionRestoreState {
        last_activity_at: 1020,
        idle_expires_at: 2500,
        revoked_at: None,
    };
    for _ in 0..2 {
        let sealed = seal_identity_snapshot(&ring, &ctx, &ev).unwrap();
        let opened = open_snapshot(&ring, &ctx, sealed.as_bytes()).unwrap();
        let pt = opened.expose_secret();
        let n = pt.len();
        let issued = i64::from_be_bytes(pt[n - 56..n - 48].try_into().unwrap());
        let verified = i64::from_be_bytes(pt[n - 48..n - 40].try_into().unwrap());
        let token = i64::from_be_bytes(pt[n - 40..n - 32].try_into().unwrap());
        assert!(
            issued == 1000 && verified == 1010 && token == 5000,
            "reseal must keep the original times"
        );
        assert!(
            restore_identity_snapshot(&ring, &ctx, row, 1899, sealed.as_bytes()).is_ok(),
            "now 1899 precedes issued_at + 900"
        );
        assert_eq!(
            restore_identity_snapshot(&ring, &ctx, row, 1900, sealed.as_bytes()).map(|_| ()),
            Err(IdentitySnapshotError::SessionRejected),
            "now 1900 reaches issued_at + 900 identity age cap"
        );
    }
}

#[test]
fn mutable_row_fields_and_revocation_priority() {
    let pid = PrincipalId::new("iss", "sub");
    let ring = ring_with("k1", 0x0A);
    let ctx = context(&pid);
    let env = sealed_literal(&ring);
    // last_activity before context created_at.
    let st = SessionRestoreState {
        last_activity_at: 1019,
        idle_expires_at: 1800,
        revoked_at: None,
    };
    assert_eq!(
        restore_identity_snapshot(&ring, &ctx, st, NOW, &env).map(|_| ()),
        Err(IdentitySnapshotError::SessionRejected),
        "last_activity before created must reject"
    );
    // idle deadline beyond context absolute expiry.
    let st = SessionRestoreState {
        last_activity_at: 1020,
        idle_expires_at: 3001,
        revoked_at: None,
    };
    assert_eq!(
        restore_identity_snapshot(&ring, &ctx, st, NOW, &env).map(|_| ()),
        Err(IdentitySnapshotError::SessionRejected),
        "idle beyond absolute must reject"
    );
    // now before last_activity.
    assert_eq!(
        restore_identity_snapshot(&ring, &ctx, state(), 1019, &env).map(|_| ()),
        Err(IdentitySnapshotError::SessionRejected),
        "now before last_activity must reject"
    );
    // revoked_at rejects before the envelope is even touched: empty ring
    // plus garbage bytes still yields SessionRejected.
    let empty = SnapshotKeyRing::new(None, vec![]).unwrap();
    for r in [Some(-5), Some(i64::MAX)] {
        let st = SessionRestoreState {
            last_activity_at: 1020,
            idle_expires_at: 1800,
            revoked_at: r,
        };
        assert_eq!(
            restore_identity_snapshot(&empty, &ctx, st, NOW, b"garbage").map(|_| ()),
            Err(IdentitySnapshotError::SessionRejected),
            "revocation must precede envelope work"
        );
    }
}
