use std::collections::BTreeSet;
use std::time::Duration;

use ontoforge_auth::session::SessionTimeline;
use ontoforge_auth::session_identity::SessionIdentityEvidence;
use ontoforge_auth::session_keys::{SnapshotKey, SnapshotKeyId, SnapshotKeyRing};
use ontoforge_auth::{Principal, PrincipalId};
use ontoforge_engine::config::{ServerConfig, parse_server_config};
use ontoforge_expr::rowpred::Attrs;
use ontoforge_storage::browser_sessions::{
    BrowserSessionEvidenceStore, BrowserSessionPolicy, SessionClock, SessionClockError,
    SessionStoreError,
};
use ontoforge_storage::store::{BackendSettings, EditStore, StoreSettings};
use secrecy::SecretBox;

const ISSUER: &str = "https://issuer.example/tenant";
const REGISTRATION: &str = r#"
[console]
issuer = "https://issuer.example/tenant"
client_id = "console-client"
client_secret_file = "not-read/console-secret"

[browser_request_proof]
origin = "https://console.example"
csrf_key_file = "not-read/csrf-key"

[[auth.oidc]]
issuer = "https://issuer.example/tenant"
audience = "api"
jwks_uri = "https://issuer.example/jwks"
groups_claim = "teams"

[[auth.oidc]]
issuer = "https://unselected.example"
audience = "unselected-api"
jwks_uri = "https://unselected.example/jwks"
groups_claim = "unselected-groups"
"#;
const DEPT: &str = r#"
[auth.principal_attrs.dept]
claim = "département"
type = "string"
"#;
const LEVEL: &str = r#"
[auth.principal_attrs.level]
claim = "rank"
type = "integer"
"#;
const SETTINGS: &str = r#"
[browser_session_policy]
epoch = "deploy_1"
idle_seconds = 100
absolute_seconds = 400
"#;

// Independently computed for the v1 UTF-8 / big-endian u64 framing, in name
// order (dept, level), although the TOML input below declares level first.
const FINGERPRINT: [u8; 32] = [
    0x24, 0xd1, 0xe7, 0xf6, 0x44, 0x2d, 0x6e, 0x02, 0x4b, 0x0e, 0x71, 0xae, 0x45, 0x06, 0x0b, 0x3b,
    0x51, 0x9c, 0x1e, 0xa4, 0x07, 0x68, 0x48, 0xb1, 0x25, 0xba, 0x21, 0xd4, 0xd8, 0xf9, 0x51, 0x5e,
];

fn config_text() -> String {
    format!("{REGISTRATION}{LEVEL}{DEPT}{SETTINGS}")
}

fn assemble(text: &str) -> Result<Option<BrowserSessionPolicy>, SessionStoreError> {
    BrowserSessionPolicy::from_server_config(&parse_server_config(text).unwrap())
}

fn policy(text: &str) -> BrowserSessionPolicy {
    assemble(text).unwrap().unwrap()
}

#[test]
fn section_is_optional_and_requires_all_explicit_fields_when_present() {
    assert!(assemble("").unwrap().is_none());
    assert!(assemble(REGISTRATION).unwrap().is_none());
    for field in [
        "epoch = \"deploy_1\"\n",
        "idle_seconds = 100\n",
        "absolute_seconds = 400\n",
    ] {
        assert!(
            parse_server_config(&SETTINGS.replace(field, "")).is_err(),
            "accepted settings without {field}"
        );
    }
    let unknown_field = format!("{SETTINGS}fingerprint = \"operator-supplied\"\n");
    assert!(parse_server_config(&unknown_field).is_err());
}

#[test]
fn rejects_invalid_policy_and_incomplete_browser_registration_offline() {
    let text = config_text();
    for (from, to) in [
        ("deploy_1", ""),
        ("deploy_1", "not an epoch"),
        ("deploy_1", "é"),
        ("idle_seconds = 100", "idle_seconds = 0"),
        ("idle_seconds = 100", "idle_seconds = -1"),
        ("absolute_seconds = 400", "absolute_seconds = 0"),
        ("absolute_seconds = 400", "absolute_seconds = 99"),
        ("https://console.example", "http://console.example"),
        ("https://console.example", "https://Console.example"),
        ("https://console.example", "https://console.example:443"),
        ("https://console.example", "https://console.example:0"),
        ("https://console.example", "https://console.example/"),
        ("console-client", " "),
    ] {
        assert_eq!(
            assemble(&text.replace(from, to)).unwrap_err(),
            SessionStoreError::InvalidConfiguration,
            "accepted {to}"
        );
    }
    for incomplete in [
        SETTINGS.to_owned(),
        text.replace(
            "[browser_request_proof]\norigin = \"https://console.example\"\n\
             csrf_key_file = \"not-read/csrf-key\"\n",
            "",
        ),
        text.replacen(ISSUER, "https://missing.example", 1),
        text.replace("deploy_1", &"a".repeat(65)),
    ] {
        assert_eq!(
            assemble(&incomplete).unwrap_err(),
            SessionStoreError::InvalidConfiguration,
        );
    }
    let mut duplicate: ServerConfig = parse_server_config(&text).unwrap();
    let issuers = &mut duplicate.auth.as_mut().unwrap().oidc;
    issuers.push(issuers[0].clone());
    assert_eq!(
        BrowserSessionPolicy::from_server_config(&duplicate).unwrap_err(),
        SessionStoreError::InvalidConfiguration,
    );
}

struct Fixed(i64);

impl SessionClock for Fixed {
    fn unix_seconds(&self) -> Result<i64, SessionClockError> {
        Ok(self.0)
    }
}

async fn open(dir: &tempfile::TempDir) -> EditStore {
    EditStore::open(StoreSettings {
        backend: BackendSettings::Sqlite {
            path: dir.path().join("session.sqlite").try_into().unwrap(),
        },
        lock_timeout: Duration::from_secs(5),
        probe_timeout: Duration::from_secs(5),
        trino_catalog: None,
    })
    .await
    .unwrap()
}

fn keyring(active: &str, readable: &[(&str, u8)]) -> SnapshotKeyRing {
    let keys = readable
        .iter()
        .map(|&(id, byte)| {
            SnapshotKey::new(
                SnapshotKeyId::parse(id).unwrap(),
                SecretBox::new(Box::new([byte; 32])),
            )
        })
        .collect();
    SnapshotKeyRing::new(Some(SnapshotKeyId::parse(active).unwrap()), keys).unwrap()
}

fn evidence() -> SessionIdentityEvidence {
    let subject = "synthetic-user";
    SessionIdentityEvidence::capture(
        Principal {
            id: PrincipalId::new(ISSUER, subject),
            issuer: ISSUER.to_owned(),
            subject: subject.to_owned(),
            groups: BTreeSet::new(),
            attrs: Attrs::new(),
        },
        &SessionTimeline {
            issued_at: 900,
            verified_at: 1_000,
            created_at: 1_000,
            last_activity_at: 1_000,
            token_expires_at: 3_000,
            absolute_expires_at: 1_400,
            idle_expires_at: 1_100,
            revoked_at: None,
        },
        FINGERPRINT,
        1_000,
    )
    .unwrap()
}

#[tokio::test]
async fn sqlite_restart_reordering_and_rotation_keep_old_session_if_old_key_can_read() {
    let dir = tempfile::tempdir().unwrap();
    let old_registration = format!(
        "{}\n[browser_session_keys]\nactive_key_id = \"old\"\n\
         [[browser_session_keys.files]]\nid = \"old\"\nfile = \"not-read/old\"",
        config_text()
    );
    let original_policy = policy(&old_registration);
    let old = keyring("old", &[("old", 1)]);
    let db = open(&dir).await;
    let original = BrowserSessionEvidenceStore::new(&db, &old, &original_policy, &Fixed(1_000))
        .create(&evidence())
        .await
        .unwrap();
    drop(db);

    let db = open(&dir).await;
    let restart_policy = policy(&old_registration);
    let restored = BrowserSessionEvidenceStore::new(&db, &old, &restart_policy, &Fixed(1_010))
        .restore_and_touch(original.expose_cookie_value())
        .await
        .unwrap();
    assert_eq!(restored.policy_fingerprint(), &FINGERPRINT);

    let updated = format!("{REGISTRATION}{DEPT}{LEVEL}{SETTINGS}")
        .replace("not-read/console-secret", "not-read/replaced-secret")
        .replace("unselected-groups", "new-unselected-groups")
        .replace("audience = \"api\"", "audience = \"different-api\"");
    let changed_keys = format!(
        "{updated}\n[browser_session_keys]\nactive_key_id = \"new\"\n\
         [[browser_session_keys.files]]\nid = \"new\"\nfile = \"not-read/new\"\n\
         [[browser_session_keys.files]]\nid = \"old\"\nfile = \"not-read/old\""
    );
    let rotated_policy = policy(&changed_keys);
    let rotated = keyring("new", &[("new", 2), ("old", 1)]);
    assert!(
        BrowserSessionEvidenceStore::new(&db, &rotated, &rotated_policy, &Fixed(1_020))
            .restore_and_touch(original.expose_cookie_value())
            .await
            .is_ok()
    );
    let new_only = keyring("new", &[("new", 2)]);
    assert_eq!(
        BrowserSessionEvidenceStore::new(&db, &new_only, &rotated_policy, &Fixed(1_020))
            .restore_and_touch(original.expose_cookie_value())
            .await
            .unwrap_err(),
        SessionStoreError::InvalidSession,
    );
}

#[tokio::test]
async fn sqlite_rejects_changed_identity_mapping_registration_or_epoch() {
    let dir = tempfile::tempdir().unwrap();
    let text = config_text();
    let original_policy = policy(&text);
    let keys = keyring("old", &[("old", 1)]);
    let db = open(&dir).await;
    let original = BrowserSessionEvidenceStore::new(&db, &keys, &original_policy, &Fixed(1_000))
        .create(&evidence())
        .await
        .unwrap();
    for (from, to) in [
        (ISSUER, "https://issuer.example/other"),
        ("console-client", "other-client"),
        (
            "https://console.example",
            "https://other-console.example:8443",
        ),
        ("\"teams\"", "\"roles\""),
        ("principal_attrs.level", "principal_attrs.band"),
        ("\"rank\"", "\"grade\""),
        ("\"integer\"", "\"string\""),
        ("\"integer\"", "\"boolean\""),
        ("\"integer\"", "\"integer_list\""),
        ("\"integer\"", "\"string_list\""),
        ("deploy_1", "deploy_2"),
    ] {
        let changed_policy = policy(&text.replace(from, to));
        assert_eq!(
            BrowserSessionEvidenceStore::new(&db, &keys, &changed_policy, &Fixed(1_010))
                .restore_and_touch(original.expose_cookie_value())
                .await
                .unwrap_err(),
            SessionStoreError::InvalidSession,
            "accepted change from {from} to {to}",
        );
    }
    assert!(
        BrowserSessionEvidenceStore::new(&db, &keys, &original_policy, &Fixed(1_010))
            .restore_and_touch(original.expose_cookie_value())
            .await
            .is_ok()
    );
}

#[tokio::test]
async fn sqlite_changed_bounds_allow_touches_but_never_extend_absolute_or_identity_expiry() {
    let dir = tempfile::tempdir().unwrap();
    let text = config_text();
    let changed_policy = policy(
        &text
            .replace("idle_seconds = 100", "idle_seconds = 1_500")
            .replace("absolute_seconds = 400", "absolute_seconds = 3_000"),
    );
    let keys = keyring("old", &[("old", 1)]);
    let db = open(&dir).await;
    // One record is absolute-expiry limited; the other hits the evidence age cap.
    for (original_absolute, deadline) in [(400, 1_400), (1_600, 1_800)] {
        let original_policy = policy(&text.replace(
            "absolute_seconds = 400",
            &format!("absolute_seconds = {original_absolute}"),
        ));
        let original =
            BrowserSessionEvidenceStore::new(&db, &keys, &original_policy, &Fixed(1_000))
                .create(&evidence())
                .await
                .unwrap();
        for now in [1_050, deadline - 1] {
            assert!(
                BrowserSessionEvidenceStore::new(&db, &keys, &changed_policy, &Fixed(now))
                    .restore_and_touch(original.expose_cookie_value())
                    .await
                    .is_ok()
            );
        }
        assert_eq!(
            BrowserSessionEvidenceStore::new(&db, &keys, &changed_policy, &Fixed(deadline))
                .restore_and_touch(original.expose_cookie_value())
                .await
                .unwrap_err(),
            SessionStoreError::InvalidSession,
        );
    }
}
