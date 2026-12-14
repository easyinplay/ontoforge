use camino::{Utf8Path, Utf8PathBuf};
use ontoforge_auth::session_keyring_file::{SnapshotKeyRingFileError as E, load_snapshot_keyring};
use ontoforge_auth::session_keys::SnapshotKeyId;
use ontoforge_engine::config::{BrowserSessionKeysConfig, SnapshotKeyFileConfig};
use secrecy::ExposeSecret;

const CURRENT: &[u8; 32] = b"0123456789abcdef0123456789abcdef";
const PREVIOUS: &[u8; 32] = b"fedcba9876543210fedcba9876543210";

fn entry(id: &str, file: &str) -> SnapshotKeyFileConfig {
    SnapshotKeyFileConfig {
        id: id.into(),
        file: file.into(),
    }
}

fn config(active: Option<&str>, files: Vec<SnapshotKeyFileConfig>) -> BrowserSessionKeysConfig {
    BrowserSessionKeysConfig {
        active_key_id: active.map(str::to_owned),
        files,
    }
}

fn directory() -> (tempfile::TempDir, Utf8PathBuf) {
    let dir = tempfile::tempdir().unwrap_or_else(|_| panic!("fixture directory"));
    let path = Utf8Path::from_path(dir.path())
        .expect("UTF-8 fixture path")
        .to_owned();
    (dir, path)
}

#[test]
fn loads_relative_file_and_selects_active_key() {
    let (_dir, path) = directory();
    assert!(std::fs::write(path.join("current.key"), CURRENT).is_ok());
    let cfg = config(Some("current"), vec![entry("current", "current.key")]);
    let ring = load_snapshot_keyring(&cfg, &path).expect("valid keyring");
    let key = ring.for_encryption().expect("active key");
    assert!(key.id().as_str() == "current", "explicit active ID");
    assert!(key.material().expose_secret() == CURRENT, "active material");
}

#[test]
fn rotation_selects_explicit_active_and_retains_previous_for_decryption() {
    let (_dir, path) = directory();
    assert!(std::fs::write(path.join("current.key"), CURRENT).is_ok());
    assert!(std::fs::write(path.join("previous.key"), PREVIOUS).is_ok());
    let cfg = config(
        Some("current"),
        vec![
            entry("previous", "previous.key"),
            entry("current", "current.key"),
        ],
    );
    let ring = load_snapshot_keyring(&cfg, &path).expect("rotation keyring");
    assert!(
        ring.for_encryption().unwrap().material().expose_secret() == CURRENT,
        "rotation active"
    );
    let previous = SnapshotKeyId::parse("previous").unwrap();
    assert!(
        ring.for_decryption(&previous)
            .unwrap()
            .material()
            .expose_secret()
            == PREVIOUS,
        "previous material"
    );
    assert!(
        ring.for_decryption(&SnapshotKeyId::parse("unknown").unwrap())
            .is_err()
    );
}

#[test]
fn absent_active_is_decrypt_only_even_with_keys_or_empty_ring() {
    let (_dir, path) = directory();
    assert!(std::fs::write(path.join("current.key"), CURRENT).is_ok());
    let id = SnapshotKeyId::parse("current").unwrap();
    let ring =
        load_snapshot_keyring(&config(None, vec![entry("current", "current.key")]), &path).unwrap();
    assert!(ring.for_encryption().is_err());
    assert!(
        ring.for_decryption(&id).unwrap().material().expose_secret() == CURRENT,
        "decrypt-only material"
    );
    let empty = load_snapshot_keyring(&config(None, vec![]), &path).unwrap();
    assert!(empty.for_encryption().is_err());
    assert!(empty.for_decryption(&id).is_err());
}

#[test]
fn accepts_trusted_absolute_file_without_using_working_directory() {
    let (_dir, path) = directory();
    let absolute = path.join("absolute.key");
    assert!(absolute.is_absolute());
    assert!(std::fs::write(&absolute, PREVIOUS).is_ok());
    let cfg = config(Some("absolute"), vec![entry("absolute", absolute.as_str())]);
    let ring = load_snapshot_keyring(&cfg, &path.join("absent-config-dir")).unwrap();
    assert!(
        ring.for_encryption().unwrap().material().expose_secret() == PREVIOUS,
        "absolute material"
    );
}

#[test]
fn file_failures_are_unavailable_and_never_create_or_overwrite_keys() {
    let (_dir, path) = directory();
    assert!(std::fs::write(path.join("short.key"), &CURRENT[..31]).is_ok());
    assert!(std::fs::write(path.join("long.key"), [b'x'; 33]).is_ok());
    assert!(std::fs::create_dir(path.join("directory")).is_ok());
    for file in ["missing.key", "short.key", "long.key", "directory"] {
        let cfg = config(Some("current"), vec![entry("current", file)]);
        assert!(matches!(
            load_snapshot_keyring(&cfg, &path),
            Err(E::Unavailable)
        ));
    }
    assert!(!path.join("missing.key").exists());
    assert!(
        std::fs::read(path.join("short.key")).unwrap() == CURRENT[..31],
        "short file unchanged"
    );
    assert!(
        std::fs::read(path.join("long.key")).unwrap() == [b'x'; 33],
        "long file unchanged"
    );
    assert!(std::fs::write(path.join("valid.key"), CURRENT).is_ok());
    let cfg = config(Some("current"), vec![entry("current", "valid.key")]);
    assert!(load_snapshot_keyring(&cfg, &path).is_ok());
    assert!(
        std::fs::read(path.join("valid.key")).unwrap() == CURRENT,
        "valid file unchanged"
    );
    assert!(
        std::fs::read_dir(&path).unwrap().count() == 4,
        "no key creation"
    );
}

#[test]
fn every_id_is_validated_before_the_first_file_read() {
    let (_dir, path) = directory();
    for bad in ["", " invalid ", "../invalid", "invalid/", &"x".repeat(65)] {
        let cfg = config(
            None,
            vec![entry("first", "nonexistent"), entry(bad, "later")],
        );
        assert!(matches!(
            load_snapshot_keyring(&cfg, &path),
            Err(E::InvalidConfiguration)
        ));
    }
}

#[test]
fn duplicates_are_rejected_before_the_first_file_read() {
    let (_dir, path) = directory();
    let cfg = config(
        None,
        vec![entry("same", "nonexistent"), entry("same", "later")],
    );
    assert!(matches!(
        load_snapshot_keyring(&cfg, &path),
        Err(E::InvalidConfiguration)
    ));
}

#[test]
fn active_must_be_valid_and_present_before_the_first_file_read() {
    let (_dir, path) = directory();
    for active in ["unknown", "", " invalid ", "../invalid"] {
        let cfg = config(Some(active), vec![entry("first", "nonexistent")]);
        assert!(matches!(
            load_snapshot_keyring(&cfg, &path),
            Err(E::InvalidConfiguration)
        ));
    }
    assert!(matches!(
        load_snapshot_keyring(&config(Some("absent"), vec![]), &path),
        Err(E::InvalidConfiguration)
    ));
}

#[test]
fn empty_file_reference_is_rejected_before_the_first_file_read() {
    let (_dir, path) = directory();
    let cfg = config(
        None,
        vec![entry("first", "nonexistent"), entry("later", "")],
    );
    assert!(matches!(
        load_snapshot_keyring(&cfg, &path),
        Err(E::InvalidConfiguration)
    ));
}

#[test]
fn errors_have_only_static_display_and_debug_messages() {
    let (_dir, path) = directory();
    for (id, expected, display, debug) in [
        (
            "ID_CANARY/invalid",
            E::InvalidConfiguration,
            "snapshot keyring configuration is invalid",
            "InvalidConfiguration",
        ),
        (
            "ID_CANARY",
            E::Unavailable,
            "snapshot keyring unavailable",
            "Unavailable",
        ),
    ] {
        let cfg = config(Some(id), vec![entry(id, "PATH_CANARY")]);
        let Err(error) = load_snapshot_keyring(&cfg, &path) else {
            panic!("expected static error");
        };
        assert!(error == expected, "static variant");
        assert!(error.to_string() == display, "static display");
        assert!(format!("{error:?}") == debug, "static debug");
    }
}

#[test]
fn id_byte_limit_is_not_a_key_count_limit() {
    let (_dir, path) = directory();
    assert!(std::fs::write(path.join("shared.key"), CURRENT).is_ok());
    let mut files: Vec<_> = (0..65)
        .map(|n| entry(&format!("key_{n}"), "shared.key"))
        .collect();
    let longest = "x".repeat(64);
    files.push(entry(&longest, "shared.key"));
    let ring = load_snapshot_keyring(&config(Some(&longest), files), &path).unwrap();
    assert!(
        ring.for_encryption().unwrap().id().as_str() == longest,
        "64-byte active ID"
    );
    assert!(
        ring.for_decryption(&SnapshotKeyId::parse("key_64").unwrap())
            .is_ok()
    );
}
