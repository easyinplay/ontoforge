use std::sync::Arc;
use std::time::Duration;

use camino::{Utf8Path, Utf8PathBuf};
use ontoforge_auth::authn::Authenticator;
use ontoforge_auth::session_keyring_file::load_snapshot_keyring;
use ontoforge_auth::session_keys::SnapshotKeyId;
use ontoforge_engine::config::{AuthConfig, BrowserSessionKeysConfig, SnapshotKeyFileConfig};
use ontoforge_engine::sqlite::SqliteEngine;
use ontoforge_server::ServerHost;
use ontoforge_storage::browser_sessions::BrowserSessionPolicy;
use ontoforge_storage::store::{BackendSettings, EditStore, StoreSettings};
use secrecy::ExposeSecret;

const CURRENT: &[u8; 32] = b"0123456789abcdef0123456789abcdef";
const REPLACEMENT: &[u8; 32] = b"fedcba9876543210fedcba9876543210";

async fn host(root: &Utf8Path) -> ServerHost<SqliteEngine> {
    let store = EditStore::open(StoreSettings {
        backend: BackendSettings::Sqlite {
            path: root.join("edit.db"),
        },
        lock_timeout: Duration::from_secs(3),
        probe_timeout: Duration::from_secs(3),
        trino_catalog: None,
    })
    .await
    .expect("fixture store");
    let config: AuthConfig = serde_json::from_str("{}").unwrap();
    let auth = Authenticator::from_config(&config, root).expect("fixture auth");
    ServerHost::new(
        Arc::new(store),
        Arc::new(SqliteEngine::in_memory().await.unwrap()),
        auth,
        config,
        vec![0xa5; 32],
    )
    .expect("fixture host")
}

fn directory() -> (tempfile::TempDir, Utf8PathBuf) {
    let dir = tempfile::tempdir().expect("fixture directory");
    let root = Utf8Path::from_path(dir.path()).expect("UTF-8").to_owned();
    (dir, root)
}

#[tokio::test]
async fn constructor_keeps_five_arguments_and_defaults_to_no_browser_keys() {
    let (_dir, root) = directory();
    let host = host(&root).await;
    assert!(host.browser_session_keys.is_none());
    host.store.read_audit().shutdown().await.unwrap();
}

#[tokio::test]
async fn session_policy_defaults_to_none_and_can_be_owned_by_shared_host() {
    let (_dir, root) = directory();
    let mut host = host(&root).await;
    assert!(host.browser_session_policy.is_none());
    host.browser_session_policy =
        Some(BrowserSessionPolicy::new("epoch_1", [0x42; 32], 60, 300).unwrap());
    let shared = Arc::new(host);
    let held = shared
        .browser_session_policy
        .as_ref()
        .expect("owned policy");
    assert_eq!(format!("{held:?}"), "BrowserSessionPolicy([redacted])");
    shared.store.read_audit().shutdown().await.unwrap();
}

#[tokio::test]
async fn shared_host_owns_exact_snapshot_despite_file_and_config_replacement() {
    let (_dir, root) = directory();
    assert!(std::fs::write(root.join("snapshot.key"), CURRENT).is_ok());
    let mut config = BrowserSessionKeysConfig {
        active_key_id: Some("current".into()),
        files: vec![SnapshotKeyFileConfig {
            id: "current".into(),
            file: "snapshot.key".into(),
        }],
    };
    let mut host = host(&root).await;
    host.browser_session_keys = Some(load_snapshot_keyring(&config, &root).unwrap());
    let shared = Arc::new(host);
    assert!(std::fs::write(root.join("snapshot.key"), REPLACEMENT).is_ok());
    config.active_key_id = Some("replacement".into());
    config.files[0].id = "replacement".into();
    let fresh = load_snapshot_keyring(&config, &root).unwrap();
    let held = shared.browser_session_keys.as_ref().expect("owned ring");
    let active = held.for_encryption().unwrap();
    assert!(active.id().as_str() == "current", "original active ID");
    assert!(
        active.material().expose_secret() == CURRENT,
        "original material"
    );
    assert!(
        held.for_decryption(&SnapshotKeyId::parse("current").unwrap())
            .unwrap()
            .material()
            .expose_secret()
            == CURRENT,
        "original decryption material"
    );
    assert!(
        held.for_decryption(&SnapshotKeyId::parse("replacement").unwrap())
            .is_err(),
        "no implicit config reload"
    );
    assert!(
        fresh.for_encryption().unwrap().id().as_str() == "replacement",
        "fresh active ID"
    );
    assert!(
        fresh.for_encryption().unwrap().material().expose_secret() == REPLACEMENT,
        "fresh snapshot uses replacement"
    );
    assert!(
        std::fs::read(root.join("snapshot.key")).unwrap() == REPLACEMENT,
        "replacement file unchanged"
    );
    shared.store.read_audit().shutdown().await.unwrap();
}

#[tokio::test]
async fn decrypt_only_and_empty_rings_remain_present_on_host() {
    let (_dir, root) = directory();
    assert!(std::fs::write(root.join("snapshot.key"), CURRENT).is_ok());
    let mut host = host(&root).await;
    for files in [
        vec![SnapshotKeyFileConfig {
            id: "current".into(),
            file: "snapshot.key".into(),
        }],
        vec![],
    ] {
        let has_key = !files.is_empty();
        host.browser_session_keys = Some(
            load_snapshot_keyring(
                &BrowserSessionKeysConfig {
                    active_key_id: None,
                    files,
                },
                &root,
            )
            .unwrap(),
        );
        let held = host.browser_session_keys.as_ref().expect("present ring");
        assert!(held.for_encryption().is_err(), "no implicit active key");
        let key = held.for_decryption(&SnapshotKeyId::parse("current").unwrap());
        assert!(key.is_ok() == has_key, "explicit decryption lookup");
        if let Ok(key) = key {
            assert!(key.material().expose_secret() == CURRENT, "held material");
        }
    }
    host.store.read_audit().shutdown().await.unwrap();
}

#[tokio::test]
async fn request_proof_constructor_defaults_to_none() {
    let (_dir, root) = directory();
    let host = host(&root).await;
    assert!(host.browser_request_proof.is_none());
    host.store.read_audit().shutdown().await.unwrap();
}

#[tokio::test]
async fn request_proof_shared_host_retains_startup_policy_after_replacement_and_deletion() {
    use ontoforge_auth::session_request_proof_file::load_request_proof_policy;
    use ontoforge_engine::config::BrowserRequestProofConfig;

    const SESSION: [u8; 32] = [0x22; 32];
    // Independent B3j02 HMAC-SHA256 known answer, not derived by this test.
    const PROOF: &[u8] = b"149b5824c2b0bc6d70fe33696533b44c89c3a63b493635eb34e03a2445b34653";
    const ORIGIN: &[u8] = b"https://console.example";
    const REPLACEMENT_ORIGIN: &[u8] = b"https://replacement.example";
    let (_dir, root) = directory();
    let file = root.join("csrf.raw");
    let config_file = root.join("policy.json");
    assert!(std::fs::write(&file, [0x11; 32]).is_ok());
    assert!(
        std::fs::write(
            &config_file,
            r#"{"origin":"https://console.example","csrf_key_file":"csrf.raw"}"#,
        )
        .is_ok()
    );
    let config: BrowserRequestProofConfig =
        serde_json::from_slice(&std::fs::read(&config_file).unwrap()).unwrap();
    let mut host = host(&root).await;
    host.browser_request_proof = Some(load_request_proof_policy(&config, &root).unwrap());
    let shared = Arc::new(host);
    let held = shared.browser_request_proof.as_ref().expect("owned policy");
    assert!(held.verify(&SESSION, &[ORIGIN], &[PROOF]).is_ok());

    assert!(std::fs::write(&file, [0x12; 32]).is_ok());
    let changed_key = load_request_proof_policy(&config, &root).unwrap();
    assert!(changed_key.verify(&SESSION, &[ORIGIN], &[PROOF]).is_err());
    assert!(
        changed_key.derive(&SESSION).expose_token_value().as_bytes() != PROOF,
        "explicit load sees replaced key"
    );
    assert!(std::fs::write(root.join("replacement.raw"), [0x11; 32]).is_ok());
    assert!(
        std::fs::write(
            &config_file,
            r#"{"origin":"https://replacement.example","csrf_key_file":"replacement.raw"}"#,
        )
        .is_ok()
    );
    let replacement: BrowserRequestProofConfig =
        serde_json::from_slice(&std::fs::read(&config_file).unwrap()).unwrap();
    let changed_config = load_request_proof_policy(&replacement, &root).unwrap();
    assert!(
        changed_config
            .verify(&SESSION, &[REPLACEMENT_ORIGIN], &[PROOF])
            .is_ok(),
        "explicit load sees replaced configuration"
    );
    assert!(
        changed_config
            .verify(&SESSION, &[ORIGIN], &[PROOF])
            .is_err()
    );
    assert!(held.verify(&SESSION, &[ORIGIN], &[PROOF]).is_ok());
    assert!(
        held.verify(&SESSION, &[REPLACEMENT_ORIGIN], &[PROOF])
            .is_err(),
        "held origin unchanged"
    );

    assert!(std::fs::remove_file(&file).is_ok());
    assert!(std::fs::remove_file(root.join("replacement.raw")).is_ok());
    assert!(std::fs::remove_file(&config_file).is_ok());
    assert!(load_request_proof_policy(&config, &root).is_err());
    assert!(load_request_proof_policy(&replacement, &root).is_err());
    assert!(
        held.derive(&SESSION).expose_token_value().as_bytes() == PROOF,
        "held independent known answer after deletion"
    );
    assert!(held.verify(&SESSION, &[ORIGIN], &[PROOF]).is_ok());
    shared.store.read_audit().shutdown().await.unwrap();
}
