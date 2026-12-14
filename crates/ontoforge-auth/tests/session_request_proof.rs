use ontoforge_auth::session_csrf::CsrfKey;
use ontoforge_auth::session_origin::OriginPolicy;
use ontoforge_auth::session_request_proof::{
    RequestProofVerificationError, verify_session_request_proof,
};
use secrecy::SecretBox;

const ORIGIN: &[u8] = b"https://console.example";
// Independent Python stdlib HMAC-SHA256 fixture shared with session_csrf tests.
const PROOF: &[u8] = b"149b5824c2b0bc6d70fe33696533b44c89c3a63b493635eb34e03a2445b34653";
const SESSION: [u8; 32] = [0x22; 32];

fn policy() -> OriginPolicy {
    OriginPolicy::new("https://console.example").unwrap()
}

fn key() -> CsrfKey {
    CsrfKey::new(SecretBox::new(Box::new([0x11; 32])))
}

#[test]
fn requires_both_matching_origin_and_session_proof() {
    let policy = policy();
    let key = key();
    for (origin, proof, accepted) in [
        (ORIGIN, PROOF, true),
        (b"https://foreign.example".as_slice(), PROOF, false),
        (ORIGIN, b"untrusted-proof-canary".as_slice(), false),
    ] {
        assert_eq!(
            verify_session_request_proof(&policy, &key, &SESSION, &[origin], &[proof]).is_ok(),
            accepted
        );
    }
}

#[test]
fn rejects_missing_duplicate_foreign_and_noncanonical_origins() {
    let policy = policy();
    let key = key();
    for fields in [
        vec![],
        vec![ORIGIN, ORIGIN],
        vec![b"https://foreign.example".as_slice()],
        vec![b"https://Console.example".as_slice()],
        vec![b"https://console.example:443".as_slice()],
        vec![b"https://console.example/".as_slice()],
        vec![b" https://console.example".as_slice()],
        vec![b"https://console.example, https://console.example".as_slice()],
    ] {
        assert!(verify_session_request_proof(&policy, &key, &SESSION, &fields, &[PROOF]).is_err());
    }
}

#[test]
fn requires_one_uncombined_proof_field_even_for_identical_duplicates() {
    let policy = policy();
    let key = key();
    let invalid = b"untrusted-proof-canary".as_slice();
    let combined = [PROOF, b", ", PROOF].concat();
    for fields in [
        vec![],
        vec![PROOF, PROOF],
        vec![PROOF, invalid],
        vec![invalid, PROOF],
        vec![combined.as_slice()],
    ] {
        assert!(verify_session_request_proof(&policy, &key, &SESSION, &[ORIGIN], &fields).is_err());
    }
}

#[test]
fn rejects_malformed_modified_uppercase_padded_and_large_proofs() {
    let policy = policy();
    let key = key();
    let mut modified = PROOF.to_vec();
    modified[0] = b'0';
    for proof in [
        b"untrusted-proof-canary".to_vec(),
        vec![0xff; 64],
        modified,
        PROOF.to_ascii_uppercase(),
        [b" ", PROOF].concat(),
        [PROOF, b" "].concat(),
        vec![b'0'; 1_048_576],
    ] {
        assert!(
            verify_session_request_proof(&policy, &key, &SESSION, &[ORIGIN], &[&proof]).is_err()
        );
    }
}

#[test]
fn rejects_wrong_current_session_or_provisioned_key() {
    let policy = policy();
    let key = key();
    let other_key = CsrfKey::new(SecretBox::new(Box::new([0x12; 32])));
    for (key, session) in [(&key, &[0x23; 32]), (&other_key, &SESSION)] {
        assert!(verify_session_request_proof(&policy, key, session, &[ORIGIN], &[PROOF]).is_err());
    }
}

#[test]
fn same_opaque_current_identifier_reconstructs_validity() {
    let policy = policy();
    let key = key();
    assert!(verify_session_request_proof(&policy, &key, &SESSION, &[ORIGIN], &[PROOF]).is_ok());
    let restored_session: [u8; 32] = vec![0x22; 32].try_into().unwrap();
    assert!(
        verify_session_request_proof(&policy, &key, &restored_session, &[ORIGIN], &[PROOF]).is_ok()
    );
}

#[test]
fn all_rejection_paths_share_static_payload_free_diagnostics() {
    let policy = policy();
    let key = key();
    let other_key = CsrfKey::new(SecretBox::new(Box::new([0x12; 32])));
    let canary = b"untrusted-input-canary".as_slice();
    for (key, session, origins, proofs) in [
        (&key, &SESSION, vec![], vec![PROOF]),
        (&key, &SESSION, vec![canary], vec![PROOF]),
        (&key, &SESSION, vec![ORIGIN], vec![]),
        (&key, &SESSION, vec![ORIGIN], vec![PROOF, PROOF]),
        (&key, &SESSION, vec![ORIGIN], vec![canary]),
        (&key, &SESSION, vec![ORIGIN], vec![&[b'0'; 64]]),
        (&key, &[0x23; 32], vec![ORIGIN], vec![PROOF]),
        (&other_key, &SESSION, vec![ORIGIN], vec![PROOF]),
    ] {
        let error =
            verify_session_request_proof(&policy, key, session, &origins, &proofs).unwrap_err();
        assert_eq!(error, RequestProofVerificationError);
        assert_eq!(
            format!("{error:?}"),
            "RequestProofVerificationError([redacted])"
        );
        assert_eq!(
            format!("{error:#?}"),
            "RequestProofVerificationError([redacted])"
        );
        assert_eq!(
            error.to_string(),
            "session request proof verification failed"
        );
        assert!(std::error::Error::source(&error).is_none());
    }
}
