use camino::{Utf8Path, Utf8PathBuf};
use ontoforge_auth::session_request_proof_file::{
    RequestProofPolicy, RequestProofPolicyFileError as E, load_request_proof_policy,
};
use ontoforge_engine::config::BrowserRequestProofConfig;

const ORIGIN: &str = "https://console.example";
const SESSION: [u8; 32] = [0x22; 32];
// Independent Python stdlib HMAC-SHA256 fixture, shared with B3j02.
const PROOF: &[u8] = b"149b5824c2b0bc6d70fe33696533b44c89c3a63b493635eb34e03a2445b34653";

fn directory() -> (tempfile::TempDir, Utf8PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = Utf8PathBuf::from_path_buf(dir.path().to_path_buf()).unwrap();
    (dir, path)
}

fn config(origin: &str, file: &str) -> BrowserRequestProofConfig {
    BrowserRequestProofConfig {
        origin: origin.into(),
        csrf_key_file: file.into(),
    }
}

fn accepts(policy: &RequestProofPolicy) -> bool {
    policy
        .verify(&SESSION, &[ORIGIN.as_bytes()], &[PROOF])
        .is_ok()
}

fn rejects_file(path: &Utf8Path, file: &str) {
    assert!(matches!(
        load_request_proof_policy(&config(ORIGIN, file), path),
        Err(E::Unavailable)
    ));
}

#[test]
fn explicit_relative_load_derives_independent_known_answer() {
    let (_dir, path) = directory();
    assert!(std::fs::create_dir(path.join("keys")).is_ok());
    assert!(std::fs::write(path.join("keys/csrf.raw"), [0x11; 32]).is_ok());
    let policy = load_request_proof_policy(&config(ORIGIN, "keys/csrf.raw"), &path)
        .unwrap_or_else(|_| panic!("provisioned policy"));
    assert!(
        policy.derive(&SESSION).expose_token_value().as_bytes() == PROOF,
        "independent known answer"
    );
}

#[test]
fn invalid_metadata_precedes_missing_files() {
    let (_dir, path) = directory();
    for origin in [
        "",
        "null",
        "https://Console.example",
        "https://console.example/",
        "ORIGIN_CANARY",
    ] {
        assert!(matches!(
            load_request_proof_policy(&config(origin, "missing.raw"), &path),
            Err(E::InvalidConfiguration)
        ));
    }
    assert!(matches!(
        load_request_proof_policy(&config(ORIGIN, ""), &path),
        Err(E::InvalidConfiguration)
    ));
}

#[test]
fn loaded_policy_requires_origin_and_session_proof() {
    let (_dir, path) = directory();
    assert!(std::fs::write(path.join("csrf.raw"), [0x11; 32]).is_ok());
    let policy = load_request_proof_policy(&config(ORIGIN, "csrf.raw"), &path)
        .unwrap_or_else(|_| panic!("provisioned policy"));
    assert!(accepts(&policy));
    let o = ORIGIN.as_bytes();
    let foreign = b"https://foreign.example".as_slice();
    let bad = b"PROOF_CANARY".as_slice();
    for (session, origins, proofs) in [
        (&SESSION, vec![], vec![PROOF]),
        (&SESSION, vec![o; 2], vec![PROOF]),
        (&SESSION, vec![foreign], vec![PROOF]),
        (&SESSION, vec![o], vec![]),
        (&SESSION, vec![o], vec![PROOF; 2]),
        (&SESSION, vec![o], vec![bad]),
        (&[0x23; 32], vec![o], vec![PROOF]),
    ] {
        assert!(policy.verify(session, &origins, &proofs).is_err());
    }
}

#[test]
fn diagnostics_are_static_and_have_no_sources() {
    let (_dir, path) = directory();
    let material = b"MATERIAL_CANARY_0123456789abcde\n";
    assert!(std::fs::write(path.join("PATH_CANARY"), material).is_ok());
    let policy = load_request_proof_policy(&config(ORIGIN, "PATH_CANARY"), &path)
        .unwrap_or_else(|_| panic!("provisioned policy"));
    for debug in [format!("{policy:?}"), format!("{policy:#?}")] {
        assert!(debug == "RequestProofPolicy([redacted])", "static debug");
    }
    for (cfg, expected, display, debug) in [
        (
            config("ORIGIN_CANARY", "PATH_CANARY"),
            E::InvalidConfiguration,
            "request proof policy configuration is invalid",
            "InvalidConfiguration",
        ),
        (
            config(ORIGIN, "MISSING_PATH_CANARY"),
            E::Unavailable,
            "request proof policy unavailable",
            "Unavailable",
        ),
    ] {
        let error = load_request_proof_policy(&cfg, &path).unwrap_err();
        assert!(error == expected, "static variant");
        assert!(error.to_string() == display, "static display");
        assert!(format!("{error:?}") == debug, "static debug");
        assert!(format!("{error:#?}") == debug, "static alternate debug");
        assert!(std::error::Error::source(&error).is_none());
    }
    let error = policy
        .verify(&SESSION, &[b"ORIGIN_CANARY"], &[b"PROOF_CANARY"])
        .unwrap_err();
    let display = "session request proof verification failed";
    let debug = "RequestProofVerificationError([redacted])";
    assert!(error.to_string() == display, "static rejection");
    assert!(format!("{error:?}") == debug, "static rejection debug");
    assert!(std::error::Error::source(&error).is_none());
}

#[test]
fn file_failures_are_unavailable_without_creating_or_rewriting_files() {
    let (_dir, path) = directory();
    assert!(std::fs::create_dir(path.join("directory")).is_ok());
    rejects_file(&path, "missing");
    rejects_file(&path, "directory");
    for size in [0, 1, 31, 33, 64, 1_048_576] {
        let bytes = vec![0x11; size];
        assert!(std::fs::write(path.join("wrong.raw"), &bytes).is_ok());
        rejects_file(&path, "wrong.raw");
        assert!(
            std::fs::read(path.join("wrong.raw")).unwrap() == bytes,
            "no rewrite"
        );
    }
    assert!(!path.join("missing").exists());
    assert!(
        std::fs::read_dir(&path).unwrap().count() == 2,
        "no generation"
    );
}

#[test]
fn absolute_and_whitespace_references_are_literal() {
    let (_dir, path) = directory();
    let file = path.join(" csrf.raw");
    assert!(std::fs::write(&file, [0x11; 32]).is_ok());
    for (reference, base) in [
        (" csrf.raw", path.clone()),
        (file.as_str(), path.join("absent-directory")),
    ] {
        let policy = load_request_proof_policy(&config(ORIGIN, reference), &base).unwrap();
        assert!(
            policy.derive(&SESSION).expose_token_value().as_bytes() == PROOF,
            "literal reference"
        );
    }
    rejects_file(&path, "   ");
}

#[test]
fn only_explicit_reload_observes_changed_material() {
    let (_dir, path) = directory();
    let file = path.join("csrf.raw");
    let cfg = config(ORIGIN, "csrf.raw");
    assert!(std::fs::write(&file, [0x11; 32]).is_ok());
    let original = load_request_proof_policy(&cfg, &path).unwrap();
    let reconstructed = load_request_proof_policy(&cfg, &path).unwrap();
    assert!(accepts(&reconstructed));
    assert!(std::fs::write(&file, [0x12; 32]).is_ok());
    let reloaded = load_request_proof_policy(&cfg, &path).unwrap();
    assert!(!accepts(&reloaded));
    assert!(
        reloaded.derive(&SESSION).expose_token_value().as_bytes() != PROOF,
        "changed material"
    );
    assert!(
        original.derive(&SESSION).expose_token_value().as_bytes() == PROOF,
        "retained material"
    );
    assert!(std::fs::remove_file(&file).is_ok());
    assert!(accepts(&original));
    rejects_file(&path, "csrf.raw");
}
