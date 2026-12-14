use ontoforge_auth::session_csrf::{CsrfKey, CsrfVerificationError};
use secrecy::SecretBox;

#[test]
fn derives_domain_separated_sha256_reference_proof() {
    let key = CsrfKey::new(SecretBox::new(Box::new([0x11; 32])));
    let proof = key.derive(&[0x22; 32]);
    // Independent Python stdlib hmac/sha256 fixture; not recomputed by this test.
    assert_eq!(
        proof.expose_token_value(),
        "149b5824c2b0bc6d70fe33696533b44c89c3a63b493635eb34e03a2445b34653"
    );
}

#[test]
fn verifies_independent_reference_for_its_bound_session() {
    let key = CsrfKey::new(SecretBox::new(Box::new([0x11; 32])));
    assert_eq!(
        key.verify(
            &[0x22; 32],
            b"149b5824c2b0bc6d70fe33696533b44c89c3a63b493635eb34e03a2445b34653"
        ),
        Ok(())
    );
}

#[test]
fn rejection_diagnostics_are_static_and_redacted() {
    let key = CsrfKey::new(SecretBox::new(Box::new([0x11; 32])));
    let error = key
        .verify(&[0x22; 32], b"untrusted-input-canary")
        .unwrap_err();
    assert_eq!(format!("{error:?}"), "CsrfVerificationError([redacted])");
    assert_eq!(error.to_string(), "CSRF verification failed");
    assert!(std::error::Error::source(&error).is_none());
}

#[test]
fn key_and_token_debug_never_format_material() {
    let key = CsrfKey::new(SecretBox::new(Box::new([0x11; 32])));
    let proof = key.derive(&[0x22; 32]);
    assert_eq!(
        format!("{key:?} {proof:?}"),
        "CsrfKey([redacted]) CsrfToken([redacted])"
    );
}

#[test]
fn same_provisioned_key_reconstructs_the_same_proof() {
    let first = CsrfKey::new(SecretBox::new(Box::new([0x11; 32])));
    let proof = first.derive(&[0x22; 32]).expose_token_value().to_owned();
    drop(first);
    let reopened = CsrfKey::new(SecretBox::new(Box::new([0x11; 32])));
    assert_eq!(reopened.derive(&[0x22; 32]).expose_token_value(), proof);
    assert_eq!(reopened.verify(&[0x22; 32], proof.as_bytes()), Ok(()));
}

#[test]
fn every_session_identifier_bit_is_bound() {
    let key = CsrfKey::new(SecretBox::new(Box::new([0x11; 32])));
    let proof = key.derive(&[0x22; 32]);
    for at in 0..32 {
        for bit in 0..8 {
            let mut other = [0x22; 32];
            other[at] ^= 1 << bit;
            assert_eq!(
                key.verify(&other, proof.expose_token_value().as_bytes()),
                Err(CsrfVerificationError)
            );
        }
    }
}

#[test]
fn every_provisioned_key_bit_is_bound() {
    let first = CsrfKey::new(SecretBox::new(Box::new([0x11; 32])));
    let proof = first.derive(&[0x22; 32]);
    for at in 0..32 {
        for bit in 0..8 {
            let mut other = [0x11; 32];
            other[at] ^= 1 << bit;
            let key = CsrfKey::new(SecretBox::new(Box::new(other)));
            assert_eq!(
                key.verify(&[0x22; 32], proof.expose_token_value().as_bytes()),
                Err(CsrfVerificationError)
            );
        }
    }
}

#[test]
fn rejects_every_altered_hex_nibble() {
    let key = CsrfKey::new(SecretBox::new(Box::new([0x11; 32])));
    let proof = key.derive(&[0x22; 32]);
    let mut candidate = proof.expose_token_value().as_bytes().to_vec();
    for at in 0..64 {
        let original = candidate[at];
        for replacement in b"0123456789abcdef" {
            if *replacement == original {
                continue;
            }
            candidate[at] = *replacement;
            assert_eq!(
                key.verify(&[0x22; 32], &candidate),
                Err(CsrfVerificationError)
            );
        }
        candidate[at] = original;
    }
}

#[test]
fn rejects_noncanonical_lengths_without_normalization() {
    let key = CsrfKey::new(SecretBox::new(Box::new([0x11; 32])));
    for len in (0..=129).chain([1_048_576]) {
        if len != 64 {
            assert_eq!(
                key.verify(&[0x22; 32], &vec![b'0'; len]),
                Err(CsrfVerificationError)
            );
        }
    }
}

#[test]
fn rejects_every_noncanonical_byte_at_every_position() {
    let key = CsrfKey::new(SecretBox::new(Box::new([0x11; 32])));
    let proof = key.derive(&[0x22; 32]);
    let mut candidate = proof.expose_token_value().as_bytes().to_vec();
    for at in 0..64 {
        let original = candidate[at];
        for byte in u8::MIN..=u8::MAX {
            if b"0123456789abcdef".contains(&byte) {
                continue;
            }
            candidate[at] = byte;
            assert_eq!(
                key.verify(&[0x22; 32], &candidate),
                Err(CsrfVerificationError)
            );
        }
        candidate[at] = original;
    }
}

#[test]
fn rejects_uppercase_even_when_the_decoded_mac_would_match() {
    let key = CsrfKey::new(SecretBox::new(Box::new([0x11; 32])));
    let proof = key
        .derive(&[0x22; 32])
        .expose_token_value()
        .to_ascii_uppercase();
    assert_eq!(
        key.verify(&[0x22; 32], proof.as_bytes()),
        Err(CsrfVerificationError)
    );
}

#[test]
fn malformed_and_mismatched_proofs_have_identical_errors() {
    let key = CsrfKey::new(SecretBox::new(Box::new([0x11; 32])));
    let malformed = key.verify(&[0x22; 32], b"bad").unwrap_err();
    let mismatch = key.verify(&[0x22; 32], &[b'0'; 64]).unwrap_err();
    assert_eq!(malformed, mismatch);
    assert_eq!(format!("{malformed:?}"), format!("{mismatch:?}"));
    assert_eq!(malformed.to_string(), mismatch.to_string());
}
