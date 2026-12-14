//! Bounded byte-level snapshot AEAD (slice B3d, `13-B3D-AEAD.md`).
//!
//! Public-seam tests only. Synthetic keys/plaintexts; secret assertions use
//! booleans so failures never print key or plaintext material.

use chacha20poly1305::aead::Aead;
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce};
use ontoforge_auth::PrincipalId;
use ontoforge_auth::session_crypto::{
    SnapshotContext, SnapshotCryptoError, open_snapshot, seal_snapshot,
};
use ontoforge_auth::session_keys::{SnapshotKey, SnapshotKeyId, SnapshotKeyRing};
use secrecy::{ExposeSecret, SecretBox};

const DIGEST: [u8; 32] = [0x44; 32];
const FINGERPRINT: [u8; 32] = [0x50; 32];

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

#[test]
fn independently_framed_literal_aad_opens_through_public_seam() {
    // Hand-framed AAD per the frozen 11-field contract — no production
    // encoding helpers. Exactly 179 bytes expected.
    let aad: Vec<u8> = [
        &b"\x00\x00\x00\x22ontoforge/browser-session-identity"[..],
        &b"\x00\x00\x00\x01\x01"[..],
        &b"\x00\x00\x00\x01\x01"[..],
        &b"\x00\x00\x00\x02k1"[..],
        &b"\x00\x00\x00\x02e1"[..],
        &b"\x00\x00\x00\x20DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD"[..],
        &b"\x00\x00\x00\x07iss|sub"[..],
        &b"\x00\x00\x00\x08\x00\x00\x00\x00\x00\x00\x00\x01"[..],
        &b"\x00\x00\x00\x08\x00\x00\x00\x00\x00\x00\x00\x64"[..],
        &b"\x00\x00\x00\x08\x00\x00\x00\x00\x00\x00\x03\xe8"[..],
        &b"\x00\x00\x00\x20PPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPP"[..],
    ]
    .concat();
    assert_eq!(aad.len(), 179, "fixture AAD must be exactly 179 bytes");

    let key = chacha20poly1305::Key::from([0x4b; 32]);
    let cipher = XChaCha20Poly1305::new(&key);
    let nonce = XNonce::from([0x4e; 24]);
    let body = cipher
        .encrypt(
            &nonce,
            chacha20poly1305::aead::Payload {
                msg: b"fixture-v1",
                aad: &aad,
            },
        )
        .expect("fixture encrypt");

    let mut envelope = b"OSIE\x01\x02k1".to_vec();
    envelope.extend_from_slice(&nonce);
    envelope.extend_from_slice(&body);

    let ring = ring_with("k1", 0x4b);
    let pid = PrincipalId::new("iss", "sub");
    let ctx = SnapshotContext::new("e1", &DIGEST, &pid, 1, 100, 1000, &FINGERPRINT).unwrap();
    let opened = open_snapshot(&ring, &ctx, &envelope).unwrap();
    assert!(
        opened.expose_secret().as_slice() == b"fixture-v1",
        "independently framed packet must open to the fixture plaintext"
    );
}

fn plaintext(bytes: &[u8]) -> SecretBox<Vec<u8>> {
    SecretBox::new(Box::new(bytes.to_vec()))
}

fn context(pid: &PrincipalId) -> SnapshotContext<'_> {
    SnapshotContext::new("e1", &DIGEST, pid, 1, 100, 1000, &FINGERPRINT).unwrap()
}

fn open_err(
    ring: &SnapshotKeyRing,
    ctx: &SnapshotContext<'_>,
    env: &[u8],
) -> Result<(), SnapshotCryptoError> {
    open_snapshot(ring, ctx, env).map(|_| ())
}

#[test]
fn seal_then_open_roundtrips_plaintext() {
    let pid = PrincipalId::new("iss", "sub");
    let ring = ring_with("k1", 0x0A);
    let ctx = context(&pid);
    let sealed = seal_snapshot(&ring, &ctx, &plaintext(b"hello-v1")).unwrap();
    let opened = open_snapshot(&ring, &ctx, sealed.as_bytes()).unwrap();
    assert!(
        opened.expose_secret().as_slice() == b"hello-v1",
        "round-trip must return the exact plaintext"
    );
}

#[test]
fn context_constructor_enforces_checked_bounds() {
    let pid = PrincipalId::new("iss", "sub");
    let ctx = |epoch: &str, pid: &PrincipalId, generation: u64, created: i64, expiry: i64| {
        SnapshotContext::new(
            epoch,
            &DIGEST,
            pid,
            generation,
            created,
            expiry,
            &FINGERPRINT,
        )
        .map(|_| ())
    };
    // Epoch: exact ASCII 1..=64.
    for bad in ["", &"e".repeat(65), "e 1", "e/1", "é"] {
        assert_eq!(
            ctx(bad, &pid, 1, 100, 1000),
            Err(SnapshotCryptoError::InvalidContext)
        );
    }
    assert!(ctx("e", &pid, 1, 100, 1000).is_ok());
    assert!(ctx(&"e".repeat(64), &pid, 1, 100, 1000).is_ok());
    // Principal id: first `|` splits nonempty issuer/subject, each <=4096.
    for bad_pid in [
        PrincipalId::new("", "s"),
        PrincipalId::new("i", ""),
        PrincipalId::new(&"i".repeat(4097), "s"),
        PrincipalId::new("i", &"s".repeat(4097)),
    ] {
        assert_eq!(
            ctx("e1", &bad_pid, 1, 100, 1000),
            Err(SnapshotCryptoError::InvalidContext)
        );
    }
    // Subject with `|` is legal verbatim.
    let piped = PrincipalId::new("iss", "u|a|b");
    assert!(ctx("e1", &piped, 1, 100, 1000).is_ok());
    // Time bounds: nonnegative creation strictly before expiry.
    for (c, e) in [(-1, 1000), (1000, 1000), (1001, 1000)] {
        assert_eq!(
            ctx("e1", &pid, 1, c, e),
            Err(SnapshotCryptoError::InvalidContext)
        );
    }
    // Integer extrema are valid inputs.
    assert!(ctx("e1", &pid, u64::MAX, 0, i64::MAX).is_ok());
    assert!(ctx("e1", &pid, 1, i64::MAX - 1, i64::MAX).is_ok());
}

#[test]
fn plaintext_bounds_binary_and_nonce_uniqueness() {
    let pid = PrincipalId::new("iss", "sub");
    let ring = ring_with("k1", 0x0A);
    let ctx = context(&pid);
    // Empty plaintext is allowed at the byte seam and opens to empty.
    let e0 = seal_snapshot(&ring, &ctx, &plaintext(b"")).unwrap();
    assert!(
        open_snapshot(&ring, &ctx, e0.as_bytes())
            .unwrap()
            .expose_secret()
            .is_empty()
    );
    // Binary bytes round-trip verbatim.
    let bin: Vec<u8> = (0..=255).collect();
    let eb = seal_snapshot(&ring, &ctx, &plaintext(&bin)).unwrap();
    let ob = open_snapshot(&ring, &ctx, eb.as_bytes()).unwrap();
    assert!(
        ob.expose_secret().as_slice() == bin.as_slice(),
        "binary plaintext must round-trip"
    );
    // max-1 and max pass with exact length and bytes; max+1 rejects.
    for n in [262_143usize, 262_144] {
        let e = seal_snapshot(&ring, &ctx, &plaintext(&vec![0xAB; n])).unwrap();
        let opened = open_snapshot(&ring, &ctx, e.as_bytes()).unwrap();
        let pt = opened.expose_secret();
        assert!(pt.len() == n && pt.iter().all(|b| *b == 0xAB));
    }
    assert_eq!(
        seal_snapshot(&ring, &ctx, &plaintext(&vec![0xAB; 262_145])).map(|_| ()),
        Err(SnapshotCryptoError::TooLarge)
    );
    // Repeated seals produce different 24-byte nonces and each opens.
    let a = seal_snapshot(&ring, &ctx, &plaintext(b"same")).unwrap();
    let b = seal_snapshot(&ring, &ctx, &plaintext(b"same")).unwrap();
    assert!(
        a.as_bytes()[8..32] != b.as_bytes()[8..32],
        "two seals must not share a nonce"
    );
    assert!(open_snapshot(&ring, &ctx, a.as_bytes()).is_ok());
    assert!(open_snapshot(&ring, &ctx, b.as_bytes()).is_ok());
}

#[test]
fn malformed_mutated_and_oversized_envelopes_reject() {
    let pid = PrincipalId::new("iss", "sub");
    let ring = ring_with("k1", 0x0A);
    let ctx = context(&pid);
    let env = seal_snapshot(&ring, &ctx, &plaintext(b"mutate-me"))
        .unwrap()
        .as_bytes()
        .to_vec();
    // Magic / version.
    let mut m = env.clone();
    m[0] = b'X';
    assert_eq!(
        open_err(&ring, &ctx, &m),
        Err(SnapshotCryptoError::InvalidEnvelope)
    );
    let mut m = env.clone();
    m[4] = 2;
    assert_eq!(
        open_err(&ring, &ctx, &m),
        Err(SnapshotCryptoError::UnsupportedVersion)
    );
    // Key-id length byte: 0 and 65.
    for bad_len in [0u8, 65] {
        let mut m = env.clone();
        m[5] = bad_len;
        assert_eq!(
            open_err(&ring, &ctx, &m),
            Err(SnapshotCryptoError::InvalidEnvelope)
        );
    }
    // Non-ASCII key id bytes.
    let mut m = env.clone();
    m[6] = b' ';
    assert_eq!(
        open_err(&ring, &ctx, &m),
        Err(SnapshotCryptoError::InvalidEnvelope)
    );
    // Truncations: inside magic, header, nonce, and a body shorter than the
    // 16-byte tag.
    for cut in [3, 7, 9, env.len() - 15] {
        assert_eq!(
            open_err(&ring, &ctx, &env[..cut]),
            Err(SnapshotCryptoError::InvalidEnvelope)
        );
    }
    // Truncation inside ciphertext authenticates as tampering.
    assert_eq!(
        open_err(&ring, &ctx, &env[..env.len() - 1]),
        Err(SnapshotCryptoError::AuthenticationFailed)
    );
    // Append one byte.
    let mut m = env.clone();
    m.push(0);
    assert_eq!(
        open_err(&ring, &ctx, &m),
        Err(SnapshotCryptoError::AuthenticationFailed)
    );
    // Single-byte flips in nonce, ciphertext and tag.
    let nonce_at = 6 + 2; // header 4+1+1+kid_len(2)
    for at in [nonce_at, env.len() - 17, env.len() - 1] {
        let mut m = env.clone();
        m[at] ^= 1;
        assert_eq!(
            open_err(&ring, &ctx, &m),
            Err(SnapshotCryptoError::AuthenticationFailed)
        );
    }
    // Oversized overall envelope.
    let mut m = env.clone();
    m.resize(262_255, 0);
    assert_eq!(
        open_err(&ring, &ctx, &m),
        Err(SnapshotCryptoError::TooLarge)
    );
    // SHORT key id whose body alone exceeds 262_160 even though the TOTAL
    // stays below the overall max: header 7 + nonce 24 + body 262_161
    // = 262_192 < 262_254.
    let mut m = b"OSIE\x01\x01k".to_vec(); // 7-byte short header
    m.extend_from_slice(&[0u8; 24]);
    m.extend_from_slice(&vec![0u8; 262_161]);
    assert_eq!(m.len(), 262_192);
    assert_eq!(
        open_err(&ring, &ctx, &m),
        Err(SnapshotCryptoError::TooLarge)
    );
    // Key ids at both bounds: 1-byte and 64-byte envelopes parse & open.
    for id in ["k", &"K".repeat(64)] {
        let r = ring_with(id, 0x0C);
        let sealed = seal_snapshot(&r, &ctx, &plaintext(b"id-bound")).unwrap();
        assert!(open_snapshot(&r, &ctx, sealed.as_bytes()).is_ok());
    }
}

fn aad_ctx<'a>(
    epoch: &'a str,
    digest: &'a [u8; 32],
    pid: &'a PrincipalId,
    generation: u64,
    created: i64,
    expiry: i64,
    fp: &'a [u8; 32],
) -> SnapshotContext<'a> {
    SnapshotContext::new(epoch, digest, pid, generation, created, expiry, fp).unwrap()
}

#[test]
fn every_context_field_and_key_id_binds_the_packet() {
    let pid = PrincipalId::new("iss", "sub");
    let ring = ring_with("k1", 0x0A);
    let ctx = context(&pid);
    let env = seal_snapshot(&ring, &ctx, &plaintext(b"bound"))
        .unwrap()
        .as_bytes()
        .to_vec();
    let other_pid = PrincipalId::new("iss", "other");
    let other_iss = PrincipalId::new("otheriss", "sub");
    let other_digest = [0x45; 32];
    let other_fp = [0x51; 32];
    // Eight context-field cases: epoch, digest, subject, issuer, generation,
    // created, expiry, fingerprint.
    let variants: Vec<SnapshotContext<'_>> = vec![
        aad_ctx("e2", &DIGEST, &pid, 1, 100, 1000, &FINGERPRINT),
        aad_ctx("e1", &other_digest, &pid, 1, 100, 1000, &FINGERPRINT),
        aad_ctx("e1", &DIGEST, &other_pid, 1, 100, 1000, &FINGERPRINT),
        aad_ctx("e1", &DIGEST, &other_iss, 1, 100, 1000, &FINGERPRINT),
        aad_ctx("e1", &DIGEST, &pid, 2, 100, 1000, &FINGERPRINT),
        aad_ctx("e1", &DIGEST, &pid, 1, 101, 1000, &FINGERPRINT),
        aad_ctx("e1", &DIGEST, &pid, 1, 100, 1001, &FINGERPRINT),
        aad_ctx("e1", &DIGEST, &pid, 1, 100, 1000, &other_fp),
    ];
    for v in &variants {
        assert_eq!(
            open_err(&ring, v, &env),
            Err(SnapshotCryptoError::AuthenticationFailed)
        );
    }
    // Unknown key id resolves to KeyUnavailable with no fallback.
    let alias_ring = ring_with("k2", 0x0A); // same material, different id
    assert_eq!(
        open_err(&alias_ring, &ctx, &env),
        Err(SnapshotCryptoError::KeyUnavailable)
    );
    // Header key-id alias: rewrite the packet's key-id field k1 -> k2 (both
    // 2 bytes); nonce, ciphertext and tag stay verbatim. The AAD binds the
    // key id, so even identical key material fails authentication.
    let mut alias_packet = env.clone();
    alias_packet[6..8].copy_from_slice(b"k2");
    assert!(
        alias_packet[8..] == env[8..],
        "alias rewrite must keep nonce and body verbatim"
    );
    assert_eq!(
        open_err(&alias_ring, &ctx, &alias_packet),
        Err(SnapshotCryptoError::AuthenticationFailed)
    );
    // Cross-field ambiguity: key id `ab` + epoch `c` must not alias to
    // key id `a` + epoch `bc` (length prefixes prevent collision).
    let coll_ring = ring_with("a", 0x0A);
    let coll_pid = PrincipalId::new("iss", "sub");
    let coll_ctx = aad_ctx("bc", &DIGEST, &coll_pid, 1, 100, 1000, &FINGERPRINT);
    let coll = seal_snapshot(&coll_ring, &coll_ctx, &plaintext(b"collision")).unwrap();
    // Rewrite the packet header to claim key id `ab` under epoch `c`.
    // original header: OSIE(4) 01 kidlen(1) 'a' nonce(24) body
    // forged header:   OSIE(4) 01 kidlen(2) 'ab' nonce(24) body — the
    // nonce, ciphertext and tag are copied verbatim from offset 7.
    let original = coll.as_bytes();
    let mut forged = b"OSIE\x01\x02ab".to_vec();
    forged.extend_from_slice(&original[7..]);
    assert!(
        forged[8..] == original[7..],
        "forged packet must keep nonce+ciphertext+tag verbatim"
    );
    let ab_ring = ring_with("ab", 0x0A); // identical material under new id
    let c_ctx = aad_ctx("c", &DIGEST, &coll_pid, 1, 100, 1000, &FINGERPRINT);
    assert_eq!(
        open_err(&ab_ring, &c_ctx, &forged),
        Err(SnapshotCryptoError::AuthenticationFailed)
    );
}

#[test]
fn context_extremes_and_largest_ids_roundtrip() {
    let pid = PrincipalId::new("iss", "sub");
    let ring = ring_with("k1", 0x0A);
    // u64::MAX generation + i64::MAX-1/i64::MAX times seal and open exactly.
    let ctx = aad_ctx(
        "e1",
        &DIGEST,
        &pid,
        u64::MAX,
        i64::MAX - 1,
        i64::MAX,
        &FINGERPRINT,
    );
    let env = seal_snapshot(&ring, &ctx, &plaintext(b"extremes")).unwrap();
    let opened = open_snapshot(&ring, &ctx, env.as_bytes()).unwrap();
    assert!(
        opened.expose_secret().as_slice() == b"extremes",
        "extreme context must round-trip exact plaintext"
    );
    // Same packet with generation u64::MAX-1 fails authentication.
    let off = aad_ctx(
        "e1",
        &DIGEST,
        &pid,
        u64::MAX - 1,
        i64::MAX - 1,
        i64::MAX,
        &FINGERPRINT,
    );
    assert_eq!(
        open_err(&ring, &off, env.as_bytes()),
        Err(SnapshotCryptoError::AuthenticationFailed)
    );
    // Largest legal principal (4096+4096=8193), 64-byte epoch and key id.
    let big_pid = PrincipalId::new(&"i".repeat(4096), &"s".repeat(4096));
    let big_ring = ring_with(&"K".repeat(64), 0x0B);
    let big_epoch = "e".repeat(64);
    let big_ctx = aad_ctx(
        &big_epoch,
        &DIGEST,
        &big_pid,
        u64::MAX,
        i64::MAX - 1,
        i64::MAX,
        &FINGERPRINT,
    );
    let env = seal_snapshot(&big_ring, &big_ctx, &plaintext(b"big")).unwrap();
    let opened = open_snapshot(&big_ring, &big_ctx, env.as_bytes()).unwrap();
    assert!(
        opened.expose_secret().as_slice() == b"big",
        "largest legal context must round-trip exact plaintext"
    );
    // Malformed oversized ids are rejected by the constructor.
    let over_iss = PrincipalId::new(&"i".repeat(4097), "s");
    assert!(
        SnapshotContext::new("e1", &DIGEST, &over_iss, 1, 100, 1000, &FINGERPRINT)
            .is_err_and(|e| e == SnapshotCryptoError::InvalidContext)
    );
}

#[test]
fn keyring_selection_rotation_and_no_fallback() {
    let pid = PrincipalId::new("iss", "sub");
    let ctx = context(&pid);
    let old_id = SnapshotKeyId::parse("old").unwrap();
    let new_id = SnapshotKeyId::parse("new").unwrap();
    let key =
        |id: &SnapshotKeyId, b: u8| SnapshotKey::new(id.clone(), SecretBox::new(Box::new([b; 32])));
    // v1 ring: OLD active; packet opens under OLD.
    let ring_v1 = SnapshotKeyRing::new(Some(old_id.clone()), vec![key(&old_id, 0x01)]).unwrap();
    let old_env = seal_snapshot(&ring_v1, &ctx, &plaintext(b"old-pt")).unwrap();
    // Rotation: NEW active while OLD stays decrypt-only. New seals carry
    // the NEW id and a NEW-only ring opens them with exact plaintext.
    let ring_v2 = SnapshotKeyRing::new(
        Some(new_id.clone()),
        vec![key(&old_id, 0x01), key(&new_id, 0x02)],
    )
    .unwrap();
    let new_env = seal_snapshot(&ring_v2, &ctx, &plaintext(b"new-pt")).unwrap();
    assert_eq!(&new_env.as_bytes()[6..9], b"new", "active key id in header");
    let new_only = SnapshotKeyRing::new(Some(new_id.clone()), vec![key(&new_id, 0x02)]).unwrap();
    let opened = open_snapshot(&new_only, &ctx, new_env.as_bytes()).unwrap();
    assert!(
        opened.expose_secret().as_slice() == b"new-pt",
        "new-key packet must open to exact plaintext on NEW-only ring"
    );
    // Decrypt-only ring retaining OLD still opens the old packet exactly,
    // yet refuses new seals.
    let decrypt_old = SnapshotKeyRing::new(None, vec![key(&old_id, 0x01)]).unwrap();
    let opened_old = open_snapshot(&decrypt_old, &ctx, old_env.as_bytes()).unwrap();
    assert!(
        opened_old.expose_secret().as_slice() == b"old-pt",
        "decrypt-only OLD ring must open the old packet"
    );
    assert_eq!(
        seal_snapshot(&decrypt_old, &ctx, &plaintext(b"x")).map(|_| ()),
        Err(SnapshotCryptoError::KeyUnavailable)
    );
    // No fallback: unknown key id in packet fails even when a key exists.
    assert_eq!(
        open_err(&new_only, &ctx, old_env.as_bytes()),
        Err(SnapshotCryptoError::KeyUnavailable)
    );
    // Wrong material under the right id fails authentication, not lookup.
    let wrong = ring_with("old", 0x7F);
    assert_eq!(
        open_err(&wrong, &ctx, old_env.as_bytes()),
        Err(SnapshotCryptoError::AuthenticationFailed)
    );
    // Empty ring: seal and open both fail closed.
    let empty = SnapshotKeyRing::new(None, vec![]).unwrap();
    assert_eq!(
        seal_snapshot(&empty, &ctx, &plaintext(b"x")).map(|_| ()),
        Err(SnapshotCryptoError::KeyUnavailable)
    );
    assert_eq!(
        open_err(&empty, &ctx, old_env.as_bytes()),
        Err(SnapshotCryptoError::KeyUnavailable)
    );
}

#[test]
fn debug_and_error_output_never_contains_secret_material() {
    // Exact 32-byte canaries; assertions are boolean with constant messages
    // so a failure never prints key, context or plaintext material.
    let key_canary = *b"KEYCANARY_MUST_NOT_LEAK_01234567"; // 32 bytes
    let ctx_canary = *b"CTXCANARY_MUST_NOT_LEAK_01234567"; // 32 bytes
    let fp_canary = *b"FP_CANARY_MUST_NOT_LEAK_12345678"; // 32 bytes
    let pid = PrincipalId::new("ISS_CANARY", "SUB_CANARY");
    let kid = SnapshotKeyId::parse("k1").unwrap();
    let ring = SnapshotKeyRing::new(
        Some(kid.clone()),
        vec![SnapshotKey::new(kid, SecretBox::new(Box::new(key_canary)))],
    )
    .unwrap();
    let ctx = SnapshotContext::new(
        "EPOCH_CANARY",
        &ctx_canary,
        &pid,
        4242,
        1_710_000_000,
        1_710_000_300,
        &fp_canary,
    )
    .unwrap();
    let env = seal_snapshot(&ring, &ctx, &plaintext(b"PLAINTEXT_CANARY_MUST_NOT_LOG")).unwrap();
    let pt = plaintext(b"PLAINTEXT_CANARY_MUST_NOT_LOG");

    // Context Debug: no epoch/issuer/subject/digest/fingerprint ASCII, no
    // decimal byte prefixes, no numeric field values.
    let ctx_dbg = format!("{ctx:?}");
    for bad in [
        "EPOCH_CANARY",
        "ISS_CANARY",
        "SUB_CANARY",
        "CTXCANARY",
        "FP_CANARY",
        "[67, 84, 88, 67", // C T X C digest prefix
        "[70, 80, 95, 67", // F P _ C fingerprint prefix
        "4242",
        "1710000000",
        "1710000300",
    ] {
        assert!(
            !ctx_dbg.contains(bad),
            "context Debug must not contain canary material"
        );
    }
    // EncryptedSnapshot Debug: no magic/key-id/plaintext/envelope bytes.
    let env_dbg = format!("{env:?}");
    for bad in ["OSIE", "k1", "PLAINTEXT", "[79, 83, 73, 69"] {
        assert!(
            !env_dbg.contains(bad),
            "envelope Debug must not contain packet material"
        );
    }
    // SecretBox plaintext Debug: no plaintext ASCII or byte prefix.
    let pt_dbg = format!("{pt:?}");
    for bad in ["PLAINTEXT", "[80, 76, 65, 73"] {
        assert!(
            !pt_dbg.contains(bad),
            "plaintext Debug must not contain plaintext material"
        );
    }
    // Keyring Debug: key material hidden; the key id is permitted metadata.
    let ring_dbg = format!("{ring:?}");
    for bad in ["KEYCANARY", "[75, 69, 89, 67"] {
        assert!(
            !ring_dbg.contains(bad),
            "keyring Debug must not contain key material"
        );
    }
    // Every error variant, Display and Debug: no secret/context canary and
    // no secret/context byte prefix appears anywhere.
    let errors = [
        SnapshotCryptoError::InvalidContext,
        SnapshotCryptoError::TooLarge,
        SnapshotCryptoError::InvalidEnvelope,
        SnapshotCryptoError::UnsupportedVersion,
        SnapshotCryptoError::KeyUnavailable,
        SnapshotCryptoError::EntropyUnavailable,
        SnapshotCryptoError::AuthenticationFailed,
        SnapshotCryptoError::EncryptionFailed,
    ];
    for e in errors {
        let txt = format!("{e} {e:?}");
        for bad in [
            "KEYCANARY",
            "CTXCANARY",
            "FP_CANARY",
            "EPOCH_CANARY",
            "ISS_CANARY",
            "SUB_CANARY",
            "PLAINTEXT",
            "[75, 69, 89, 67",
            "[67, 84, 88, 67",
            "[70, 80, 95, 67",
            "[80, 76, 65, 73",
        ] {
            assert!(
                !txt.contains(bad),
                "error output must not contain canary material"
            );
        }
    }
}
