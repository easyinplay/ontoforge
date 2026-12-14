//! Deployment key raw-32 file loader (slice B3g, `13-B3G-KEY-FILE.md`).
//!
//! Public-seam tests only. Every assertion is a boolean or static-error
//! comparison with a constant message so failures never print key material,
//! paths or OS errors.

use ontoforge_auth::PrincipalId;
use ontoforge_auth::session_crypto::{SnapshotContext, open_snapshot, seal_snapshot};
use ontoforge_auth::session_key_file::{SnapshotKeyFileError, load_snapshot_key_file};
use ontoforge_auth::session_keys::{SnapshotKey, SnapshotKeyId, SnapshotKeyRing};
use secrecy::{ExposeSecret, SecretBox};
use std::io::Write;

fn key_id() -> SnapshotKeyId {
    SnapshotKeyId::parse("k1").unwrap()
}

fn write_temp(bytes: &[u8]) -> tempfile::NamedTempFile {
    let mut f = tempfile::NamedTempFile::new().unwrap();
    f.write_all(bytes).unwrap();
    f.flush().unwrap();
    f
}

#[test]
fn exact_32_byte_file_loads_same_key() {
    let bytes: [u8; 32] = std::array::from_fn(|i| u8::try_from(i).unwrap() + 1);
    let f = write_temp(&bytes);
    let key = load_snapshot_key_file(key_id(), f.path()).unwrap();
    assert!(
        key.material().expose_secret() == &bytes,
        "all 32 key bytes must load verbatim"
    );
}

#[test]
fn overlong_file_rejects() {
    // 33 bytes: the first 32 would silently satisfy a bare read_exact.
    let f = write_temp(&[0x0Au8; 33]);
    assert_eq!(
        load_snapshot_key_file(key_id(), f.path()).map(|_| ()),
        Err(SnapshotKeyFileError::InvalidLength),
        "33-byte file must reject, not load its 32-byte prefix"
    );
}

#[test]
fn wrong_lengths_and_encoded_forms_reject() {
    // Shared strict-length implementation; these are coverage cases.
    let mut newline = vec![0x0Au8; 32];
    newline.push(b'\n');
    for (name, bytes) in [
        ("empty", Vec::new()),
        ("31 bytes", vec![0x0Au8; 31]),
        ("64 bytes", vec![0x0Au8; 64]),
        ("32 bytes + newline", newline),
        ("hex64 text", b"0".repeat(64)),
    ] {
        let f = write_temp(&bytes);
        assert_eq!(
            load_snapshot_key_file(key_id(), f.path()).map(|_| ()),
            Err(SnapshotKeyFileError::InvalidLength),
            "{name} must reject"
        );
    }
}

#[test]
fn directory_and_missing_paths_reject() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(
        load_snapshot_key_file(key_id(), dir.path()).map(|_| ()),
        Err(SnapshotKeyFileError::NotRegular),
        "directory must reject before open"
    );
    let missing = dir.path().join("no-such-key");
    assert!(
        !missing.exists(),
        "missing test path must not exist before the call"
    );
    assert_eq!(
        load_snapshot_key_file(key_id(), &missing).map(|_| ()),
        Err(SnapshotKeyFileError::Unavailable),
        "missing file must be Unavailable"
    );
    assert!(!missing.exists(), "loader must not create the file");
}

#[test]
fn binary_bytes_load_verbatim() {
    // NUL, non-UTF-8 and newline bytes inside the 32 are not text-processed.
    let mut bytes = [0u8; 32];
    bytes[0] = 0x00;
    bytes[1] = 0xFF;
    bytes[2] = b'\n';
    bytes[3] = 0x80;
    bytes[31] = 0x00;
    let f = write_temp(&bytes);
    let key = load_snapshot_key_file(key_id(), f.path()).unwrap();
    assert!(
        key.material().expose_secret() == &bytes,
        "binary key bytes must load verbatim"
    );
}

#[test]
fn reloaded_key_opens_original_packet() {
    let bytes: [u8; 32] = std::array::from_fn(|i| 0xA0u8.wrapping_add(u8::try_from(i).unwrap()));
    let f = write_temp(&bytes);
    let ring1 = SnapshotKeyRing::new(
        Some(key_id()),
        vec![load_snapshot_key_file(key_id(), f.path()).unwrap()],
    )
    .unwrap();
    let pid = PrincipalId::new("iss", "sub");
    let digest = [0x44u8; 32];
    let fp = [0x50u8; 32];
    let ctx = SnapshotContext::new("e1", &digest, &pid, 1, 1020, 3000, &fp).unwrap();
    let pt = SecretBox::new(Box::new(b"payload".to_vec()));
    let env = seal_snapshot(&ring1, &ctx, &pt)
        .unwrap()
        .as_bytes()
        .to_vec();
    drop(ring1);
    // A second load of the same file decrypts the original packet. This is
    // only a key reload check, not a restart/session-persistence claim.
    let ring2 = SnapshotKeyRing::new(
        Some(key_id()),
        vec![load_snapshot_key_file(key_id(), f.path()).unwrap()],
    )
    .unwrap();
    let back = open_snapshot(&ring2, &ctx, &env).unwrap();
    assert!(
        back.expose_secret().as_slice() == b"payload",
        "reloaded key must open the original AEAD packet"
    );
    // The id travels with the loaded key.
    let key: SnapshotKey = load_snapshot_key_file(key_id(), f.path()).unwrap();
    assert!(key.id() == &key_id(), "loaded key keeps the caller's id");
}

#[test]
fn errors_and_debug_never_echo_material_or_path() {
    let canary = *b"KEYFILE_CANARY_MUST_NOT_LEAK_123";
    let f = write_temp(&canary);
    // Errors are static even when the path could carry pasted material.
    let weird = f.path().parent().unwrap().join("NAME_WITH_SECRET_canary");
    let overlong = write_temp(&[0x0Au8; 33]);
    for e in [
        load_snapshot_key_file(key_id(), &weird).unwrap_err(),
        load_snapshot_key_file(key_id(), f.path().parent().unwrap()).unwrap_err(),
        load_snapshot_key_file(key_id(), overlong.path()).unwrap_err(),
    ] {
        let txt = format!("{e} {e:?}");
        for bad in ["canary", "CANARY", "NAME_WITH_SECRET", "no-such", "temp"] {
            assert!(!txt.contains(bad), "error output must not echo inputs");
        }
    }
    // A loaded key's Debug shows no material (key ring type Debug contract).
    let good = write_temp(&canary);
    let key = load_snapshot_key_file(key_id(), good.path()).unwrap();
    let dbg = format!("{key:?}");
    for bad in ["KEYFILE", "CANARY", "[75, 69"] {
        assert!(!dbg.contains(bad), "key Debug must not expose material");
    }
}

// Operator symlinks to a regular file are followed (Kubernetes secret-mount
// pattern); a symlink to a directory is still not regular. cfg(unix) only —
// native symlink creation needs privileges on Windows, so this branch is
// unverified there and recorded honestly.
#[cfg(unix)]
#[test]
fn unix_symlink_to_regular_loads_and_symlink_to_dir_rejects() {
    let dir = tempfile::tempdir().unwrap();
    let real = dir.path().join("real-key");
    std::fs::write(&real, [0x0Au8; 32]).unwrap();
    let link = dir.path().join("key-link");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let key = load_snapshot_key_file(key_id(), &link).unwrap();
    assert!(
        key.material().expose_secret() == &[0x0Au8; 32],
        "symlink to a regular key file must load"
    );
    let dirlink = dir.path().join("dir-link");
    std::os::unix::fs::symlink(dir.path(), &dirlink).unwrap();
    assert_eq!(
        load_snapshot_key_file(key_id(), &dirlink).map(|_| ()),
        Err(SnapshotKeyFileError::NotRegular),
        "symlink to a directory must reject as NotRegular"
    );
}
