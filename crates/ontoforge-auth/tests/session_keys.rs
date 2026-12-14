//! Deployment-provisioned snapshot keyring (ADR 0033, slice B3b).
//!
//! Public-seam tests only. Key material in tests is synthetic; assertions on
//! secrets use booleans so failures never dump key bytes.

use ontoforge_auth::session_keys::{SnapshotKey, SnapshotKeyError, SnapshotKeyId, SnapshotKeyRing};
use secrecy::{ExposeSecret, SecretBox};

/// Exactly 32 bytes — a recognizable synthetic canary, never real material.
const CANARY: &[u8; 32] = b"SECRET_CANARY_MUST_NOT_LEAK_1234";

fn key(id: &str, byte: u8) -> SnapshotKey {
    SnapshotKey::new(
        SnapshotKeyId::parse(id).unwrap(),
        SecretBox::new(Box::new([byte; 32])),
    )
}

/// Key whose material is the recognizable canary; only for Debug redaction
/// tests, never for selection fixtures.
fn canary_key(id: &str) -> SnapshotKey {
    SnapshotKey::new(
        SnapshotKeyId::parse(id).unwrap(),
        SecretBox::new(Box::new(*CANARY)),
    )
}

#[test]
fn valid_key_id_parses_and_roundtrips_exact() {
    for id in ["k1", "a", "Z-9_x", &"x".repeat(64)] {
        let parsed = SnapshotKeyId::parse(id).unwrap_or_else(|e| panic!("{id:?}: {e}"));
        assert_eq!(parsed.as_str(), id, "{id:?} must round-trip exactly");
    }
}

#[test]
fn invalid_key_ids_are_rejected_verbatim() {
    for bad in [
        "",
        &"x".repeat(65),
        "key 1",
        "key/1",
        " key",
        "key ",
        "ké",
        "k1\n",
    ] {
        assert_eq!(
            SnapshotKeyId::parse(bad),
            Err(SnapshotKeyError::InvalidKeyId),
            "{bad:?} must reject (no trim/normalize)"
        );
    }
}

#[test]
fn key_owns_material_and_exposes_only_explicit_handles() {
    let k = key("k1", 0xAA);
    assert_eq!(k.id().as_str(), "k1");
    assert!(k.material().expose_secret().iter().all(|b| *b == 0xAA));
}

#[test]
fn debug_output_never_contains_secret_material() {
    // Both renderings to check: ASCII canary text and the decimal byte-list
    // prefix of the material. Constant failure messages only — a failure must
    // not print the formatted output that may hold the secret.
    let k = canary_key("k1");
    let dbg = format!("{k:?}");
    assert!(dbg.contains("k1"), "key Debug must show id metadata");
    assert!(
        !dbg.contains("SECRET_CANARY") && !dbg.contains("[83, 69"),
        "key Debug must not contain secret material"
    );
    let ring = SnapshotKeyRing::new(
        Some(SnapshotKeyId::parse("a").unwrap()),
        vec![canary_key("a"), canary_key("b")],
    )
    .unwrap();
    let dbg = format!("{ring:?}");
    assert!(
        dbg.contains('a') && dbg.contains('b'),
        "ring Debug must show id metadata"
    );
    assert!(
        !dbg.contains("SECRET_CANARY") && !dbg.contains("[83, 69"),
        "ring Debug must not contain secret material"
    );
}

#[test]
fn ring_rejects_duplicates_and_unknown_active() {
    let dup_same = SnapshotKeyRing::new(None, vec![key("k1", 0x01), key("k1", 0x01)]);
    assert_eq!(dup_same.map(|_| ()), Err(SnapshotKeyError::DuplicateKeyId));
    // Same id with DIFFERENT bytes also rejects.
    let dup_diff = SnapshotKeyRing::new(
        None,
        vec![
            SnapshotKey::new(
                SnapshotKeyId::parse("k1").unwrap(),
                SecretBox::new(Box::new([0x01; 32])),
            ),
            SnapshotKey::new(
                SnapshotKeyId::parse("k1").unwrap(),
                SecretBox::new(Box::new([0x02; 32])),
            ),
        ],
    );
    assert_eq!(dup_diff.map(|_| ()), Err(SnapshotKeyError::DuplicateKeyId));
    let absent = SnapshotKeyRing::new(
        Some(SnapshotKeyId::parse("ghost").unwrap()),
        vec![key("k1", 0x01)],
    );
    assert_eq!(absent.map(|_| ()), Err(SnapshotKeyError::UnknownActiveKey));
}

#[test]
fn selection_is_exact_active_or_reference_never_fallback() {
    let a = SnapshotKeyId::parse("a").unwrap();
    let ring = SnapshotKeyRing::new(Some(a.clone()), vec![key("a", 0x0A), key("b", 0x0B)]).unwrap();
    let enc = ring.for_encryption().unwrap();
    assert_eq!(enc.id().as_str(), "a");
    assert!(enc.material().expose_secret().iter().all(|b| *b == 0x0A));
    let b = SnapshotKeyId::parse("b").unwrap();
    let dec = ring.for_decryption(&b).unwrap();
    assert_eq!(dec.id().as_str(), "b");
    assert!(dec.material().expose_secret().iter().all(|x| *x == 0x0B));
    let ghost = SnapshotKeyId::parse("ghost").unwrap();
    assert_eq!(
        ring.for_decryption(&ghost).map(|_| ()),
        Err(SnapshotKeyError::UnknownKey)
    );
}

#[test]
fn key_id_lookup_is_case_sensitive() {
    // `Key` and `key` are distinct ids; writer chosen explicitly; missing
    // `KEY` (third casing) rejects.
    let upper = SnapshotKeyId::parse("Key").unwrap();
    let ring = SnapshotKeyRing::new(
        Some(upper.clone()),
        vec![key("Key", 0x01), key("key", 0x02)],
    )
    .unwrap();
    let enc = ring.for_encryption().unwrap();
    assert_eq!(enc.id().as_str(), "Key");
    assert!(enc.material().expose_secret().iter().all(|b| *b == 0x01));
    let lower = SnapshotKeyId::parse("key").unwrap();
    let dec = ring.for_decryption(&lower).unwrap();
    assert_eq!(dec.id().as_str(), "key");
    assert!(dec.material().expose_secret().iter().all(|b| *b == 0x02));
    let all_caps = SnapshotKeyId::parse("KEY").unwrap();
    assert_eq!(
        ring.for_decryption(&all_caps).map(|_| ()),
        Err(SnapshotKeyError::UnknownKey)
    );
}

#[test]
fn decrypt_only_and_empty_rings_refuse_issuance() {
    let b = SnapshotKeyId::parse("b").unwrap();
    let ring = SnapshotKeyRing::new(None, vec![key("b", 0x0B)]).unwrap();
    assert!(ring.for_decryption(&b).is_ok());
    assert_eq!(
        ring.for_encryption().map(|_| ()),
        Err(SnapshotKeyError::MissingActiveKey)
    );
    let empty = SnapshotKeyRing::new(None, vec![]).unwrap();
    assert_eq!(
        empty.for_decryption(&b).map(|_| ()),
        Err(SnapshotKeyError::UnknownKey)
    );
    assert_eq!(
        empty.for_encryption().map(|_| ()),
        Err(SnapshotKeyError::MissingActiveKey)
    );
}

#[test]
fn rotation_keeps_old_readable_new_writable_retire_rejects() {
    let old = SnapshotKeyId::parse("old").unwrap();
    let new = SnapshotKeyId::parse("new").unwrap();
    let ring =
        SnapshotKeyRing::new(Some(new.clone()), vec![key("old", 0x01), key("new", 0x02)]).unwrap();
    assert_eq!(ring.for_encryption().unwrap().id().as_str(), "new");
    assert!(
        ring.for_encryption()
            .unwrap()
            .material()
            .expose_secret()
            .iter()
            .all(|b| *b == 0x02)
    );
    let dec_old = ring.for_decryption(&old).unwrap();
    assert_eq!(dec_old.id().as_str(), "old");
    assert!(
        dec_old
            .material()
            .expose_secret()
            .iter()
            .all(|b| *b == 0x01)
    );
    let retired = SnapshotKeyRing::new(Some(new), vec![key("new", 0x02)]).unwrap();
    assert_eq!(
        retired.for_decryption(&old).map(|_| ()),
        Err(SnapshotKeyError::UnknownKey)
    );
}

#[test]
fn errors_carry_no_input_values() {
    for e in [
        SnapshotKeyError::InvalidKeyId,
        SnapshotKeyError::DuplicateKeyId,
        SnapshotKeyError::UnknownActiveKey,
        SnapshotKeyError::MissingActiveKey,
        SnapshotKeyError::UnknownKey,
    ] {
        for rendered in [e.to_string(), format!("{e:?}")] {
            for canary in ["k1", "ghost", "ATTACKER_ID_X", "0xAA", "170"] {
                assert!(!rendered.contains(canary), "{rendered} leaked {canary}");
            }
        }
    }
    // An attacker-supplied invalid id must not surface in the error.
    let attacker = "ATTACKER_ID_X";
    let e = SnapshotKeyId::parse("ATTACKER_ID_X/../evil").unwrap_err();
    assert!(!format!("{e:?}").contains(attacker));
    assert!(!e.to_string().contains(attacker));
}
