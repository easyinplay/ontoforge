use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use camino::{Utf8Path, Utf8PathBuf};
use ontoforge::cli::ServeArgs;
use ontoforge::serve::run_with_shutdown;
use ontoforge_schema::load_dir;
use ontoforge_storage::reload::{ReloadOptions, reload};
use ontoforge_storage::store::{BackendSettings, EditStore, StoreSettings};

const AVIATION: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/ontologies/aviation"
);
const BASE: &str = "[query]\nsigning_key_file = \"query.key\"\n[store]\nkind = \"sqlite\"\npath = \"edit.db\"\n[auth.dev]\nkey_file = \"dev.key\"\n";

const CONSOLE: &str = r"
[[auth.oidc]]
issuer = 'https://unused-idp.invalid/tenant'
jwks_uri = 'https://unused-idp.invalid/keys'
audience = 'synthetic-api'

[console]
issuer = 'https://unused-idp.invalid/tenant'
client_id = 'synthetic-console'
client_secret_file = 'UNREAD_SECRET_CANARY'
discovery_allowed_ips = ['127.0.0.1']
";
const DISCOVERY_ROOT: &[u8] =
    include_bytes!("../../ontoforge-auth/tests/data/console_discovery_test_ca.pem");
const REQUEST_PROOF: &str = r"
[browser_request_proof]
origin = 'https://console.example'
csrf_key_file = 'csrf.raw'
";
const SESSION_POLICY: &str = r"
[browser_session_policy]
epoch = 'epoch_1'
idle_seconds = 60
absolute_seconds = 300
";

fn trust_startup_exit(f: &Fixture, expected: &str) {
    let occupied = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let out = child(&[
        "serve",
        "--dev",
        "--server-config",
        f.args.server_config.as_ref().unwrap().as_str(),
        "--bind",
        &occupied.local_addr().unwrap().to_string(),
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert_eq!(String::from_utf8_lossy(&out.stderr).trim(), expected);
    for absent in ["dev.key", "edit.db", "UNREAD_SECRET_CANARY"] {
        assert!(!f.root.join(absent).exists());
    }
}

#[test]
fn discovery_rejects_invalid_selected_policy_before_startup_side_effects() {
    let f = Fixture::new(&format!(
        "{CONSOLE}\nextra_endpoint_origins = ['https://origin-canary.invalid/path']"
    ));
    trust_startup_exit(&f, "invalid console discovery policy");
}

#[test]
fn discovery_rejects_missing_and_invalid_roots_before_startup_side_effects() {
    const BAD_DER: &[u8] = b"-----BEGIN CERTIFICATE-----\nAA==\n-----END CERTIFICATE-----\n";
    let f = Fixture::new(&format!("{CONSOLE}\ndiscovery_ca_file = 'ROOT_CANARY.pem'"));
    let path = f.root.join("ROOT_CANARY.pem");
    trust_startup_exit(&f, "cannot load console discovery trust");
    assert!(!path.exists());
    std::fs::create_dir(&path).unwrap();
    trust_startup_exit(&f, "cannot load console discovery trust");
    std::fs::remove_dir(&path).unwrap();

    let mixed = [DISCOVERY_ROOT, BAD_DER].concat();
    let oversized = vec![b'\n'; 1024 * 1024 + 1];
    for bytes in [&b""[..], b"PEM_BODY_CANARY", BAD_DER, &mixed, &oversized] {
        std::fs::write(&path, bytes).unwrap();
        trust_startup_exit(&f, "cannot load console discovery trust");
        let unchanged = std::fs::read(&path).unwrap() == bytes;
        assert!(unchanged, "configured trust was rewritten");
    }
}

#[test]
fn discovery_allows_absent_or_valid_relative_roots_without_discovery_or_secret_resolution() {
    for ca in ["", "discovery_ca_file = 'ROOT_CANARY.pem'"] {
        let f = Fixture::new(&format!("{CONSOLE}\n{ca}"));
        if !ca.is_empty() {
            std::fs::write(f.root.join("ROOT_CANARY.pem"), DISCOVERY_ROOT).unwrap();
        }
        std::fs::remove_file(f.root.join("query.key")).unwrap();
        trust_startup_exit(&f, "cannot load HTTP server query signing key");
    }
}

#[test]
fn session_policy_rejects_invalid_bounds_before_store_or_listener() {
    let invalid = SESSION_POLICY.replace("idle_seconds = 60", "idle_seconds = 301");
    let f = Fixture::new(&format!("{CONSOLE}{REQUEST_PROOF}{invalid}"));
    std::fs::write(f.root.join("csrf.raw"), [0x11; 32]).unwrap();
    trust_startup_exit(&f, "invalid browser session policy");
}

#[test]
fn session_policy_rejects_missing_registration_before_store_or_listener() {
    trust_startup_exit(
        &Fixture::new(SESSION_POLICY),
        "invalid browser session policy",
    );
}

#[test]
fn session_policy_rejects_non_https_origin_before_loading_proof_key() {
    let proof = REQUEST_PROOF.replace("https://console.example", "http://console.example");
    let f = Fixture::new(&format!("{CONSOLE}{proof}{SESSION_POLICY}"));
    trust_startup_exit(&f, "invalid browser session policy");
    assert!(!f.root.join("csrf.raw").exists());
}

#[tokio::test]
async fn session_policy_starts_without_login_prerequisites() {
    let f = Fixture::new(&format!("{CONSOLE}{REQUEST_PROOF}{SESSION_POLICY}"));
    std::fs::write(f.root.join("csrf.raw"), [0x11; 32]).unwrap();
    f.seed().await;
    assert_eq!(f.run().await, 0);
    assert!(!f.root.join("UNREAD_SECRET_CANARY").exists());
}

fn child(args: &[&str]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_ontoforge"))
        .args(args)
        .env_remove("ONTOFORGE_PROFILE")
        .env_remove("ONTOFORGE_PG_URL")
        .env("NO_COLOR", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("own CLI child");
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return child.wait_with_output().expect("join own CLI child"),
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(10));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                panic!("own CLI child deadline or wait failure");
            }
        }
    }
}

struct Fixture {
    _dir: tempfile::TempDir,
    root: Utf8PathBuf,
    args: ServeArgs,
}

impl Fixture {
    fn new(section: &str) -> Self {
        let dir = tempfile::tempdir().expect("fixture directory");
        let root = Utf8Path::from_path(dir.path()).expect("UTF-8").to_owned();
        let config = root.join("server.toml");
        assert!(std::fs::write(&config, format!("{BASE}{section}")).is_ok());
        assert!(std::fs::write(root.join("query.key"), [0xa5; 32]).is_ok());
        Self {
            _dir: dir,
            root,
            args: ServeArgs {
                server_config: Some(config),
                bind: "127.0.0.1:0".parse().unwrap(),
                dev: false,
                export_openapi: None,
            },
        }
    }

    async fn seed(&self) {
        let store = EditStore::open(StoreSettings {
            backend: BackendSettings::Sqlite {
                path: self.root.join("edit.db"),
            },
            lock_timeout: Duration::from_secs(3),
            probe_timeout: Duration::from_secs(3),
            trino_catalog: None,
        })
        .await
        .expect("fixture store");
        let ontology = load_dir(Utf8Path::new(AVIATION)).ontology.unwrap();
        reload(&store, &ontology, &ReloadOptions::default())
            .await
            .expect("fixture ontology");
        store.read_audit().shutdown().await.unwrap();
    }

    async fn run(&self) -> u8 {
        tokio::time::timeout(
            Duration::from_secs(15),
            run_with_shutdown(&self.args, std::future::ready(())),
        )
        .await
        .expect("bounded startup/shutdown")
    }
}

#[tokio::test]
async fn optional_configuration_starts_and_shuts_down() {
    let f = Fixture::new("");
    f.seed().await;
    assert!(f.run().await == 0, "optional startup control");
    assert!(!f.root.join("dev.key").exists(), "no dev key without --dev");
}

#[tokio::test]
async fn missing_configured_key_rejects_before_store_or_listener() {
    let mut f = Fixture::new(
        "[browser_session_keys]\nactive_key_id = \"current\"\nfiles = [{ id = \"current\", file = \"missing.key\" }]\n",
    );
    let occupied = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    f.args.bind = occupied.local_addr().unwrap();
    assert!(f.run().await == 1, "reject missing snapshot key");
    assert!(!f.root.join("edit.db").exists(), "no edit store opened");
    assert!(!f.root.join("missing.key").exists(), "no key generated");
}

#[tokio::test]
async fn invalid_metadata_rejects_before_query_key_read() {
    for section in [
        "[browser_session_keys]\nactive_key_id = \"unknown\"\n",
        "[browser_session_keys]\nfiles = [{id=\"same\",file=\"absent\"},{id=\"same\",file=\"later\"}]\n",
        "[browser_session_keys]\nfiles = [{id=\"INVALID/ID\",file=\"absent\"}]\n",
        "[browser_session_keys]\nfiles = [{id=\"valid\",file=\"\"}]\n",
    ] {
        let f = Fixture::new(section);
        assert!(std::fs::remove_file(f.root.join("query.key")).is_ok());
        assert!(f.run().await == 1, "invalid metadata rejected");
        assert!(!f.root.join("edit.db").exists(), "no store creation");
    }
}

#[tokio::test]
async fn invalid_files_reject_without_overwriting_or_generating_keys() {
    for bytes in [vec![b's'; 31], vec![b'l'; 33]] {
        let f = Fixture::new(
            "[browser_session_keys]\nfiles = [{id=\"current\",file=\"snapshot.key\"}]\n",
        );
        assert!(std::fs::write(f.root.join("snapshot.key"), &bytes).is_ok());
        assert!(f.run().await == 1, "wrong length rejected");
        assert!(
            std::fs::read(f.root.join("snapshot.key")).unwrap() == bytes,
            "invalid file unchanged"
        );
        assert!(!f.root.join("edit.db").exists());
    }
    let f =
        Fixture::new("[browser_session_keys]\nfiles = [{id=\"current\",file=\"snapshot.key\"}]\n");
    assert!(std::fs::create_dir(f.root.join("snapshot.key")).is_ok());
    assert!(f.run().await == 1, "directory rejected");
    assert!(f.root.join("snapshot.key").is_dir());
    assert!(!f.root.join("edit.db").exists());
}

#[tokio::test]
async fn explicit_dev_rejects_before_dev_key_generation() {
    let mut f =
        Fixture::new("[browser_session_keys]\nfiles = [{id=\"current\",file=\"missing.key\"}]\n");
    f.args.dev = true;
    assert!(f.run().await == 1, "bad snapshot configuration rejected");
    assert!(!f.root.join("dev.key").exists(), "no dev key generated");
    assert!(
        !f.root.join("missing.key").exists(),
        "no snapshot generated"
    );
    assert!(!f.root.join("edit.db").exists(), "no store creation");
}

#[tokio::test]
async fn relative_active_decrypt_only_and_empty_configurations_start() {
    for active in ["active_key_id = \"current\"\n", ""] {
        let f = Fixture::new(&format!(
            "[browser_session_keys]\n{active}files = [{{id=\"current\",file=\"snapshot.key\"}}]\n"
        ));
        let material = b"0123456789abcdef0123456789abcdef";
        assert!(std::fs::write(f.root.join("snapshot.key"), material).is_ok());
        f.seed().await;
        assert!(f.run().await == 0, "configured ring startup");
        assert!(
            std::fs::read(f.root.join("snapshot.key")).unwrap() == material,
            "valid file unchanged"
        );
        assert!(!f.root.join("dev.key").exists());
    }
    let f = Fixture::new("[browser_session_keys]\n");
    f.seed().await;
    assert!(f.run().await == 0, "empty ring startup");
    assert!(!f.root.join("dev.key").exists());
    assert!(!f.root.join("snapshot.key").exists());
}

#[test]
fn cli_diagnostics_are_static_and_precede_other_bootstrap_failures() {
    for metadata in [
        "active_key_id=\"UNKNOWN_ID_CANARY\"\n",
        "files=[{id=\"INVALID/ID_CANARY\",file=\"PATH_CANARY\"}]\n",
        "files=[{id=\"same\",file=\"PATH_CANARY\"},{id=\"same\",file=\"later\"}]\n",
        "files=[{id=\"current\",file=\"\"}]\n",
        "files=[{id=\"current\",file=\"MISSING_PATH_CANARY\"}]\n",
        "files=[{id=\"current\",file=\"MATERIAL_PATH_CANARY\"}]\n",
    ] {
        let f = Fixture::new(&format!("[browser_session_keys]\n{metadata}"));
        assert!(std::fs::remove_file(f.root.join("query.key")).is_ok());
        assert!(
            std::fs::write(f.root.join("MATERIAL_PATH_CANARY"), b"KEY_MATERIAL_CANARY").is_ok()
        );
        let occupied = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let out = child(&[
            "serve",
            "--dev",
            "--server-config",
            f.args.server_config.as_ref().unwrap().as_str(),
            "--bind",
            &occupied.local_addr().unwrap().to_string(),
        ]);
        assert!(out.status.code() == Some(1), "configuration exit");
        assert!(out.stdout.is_empty(), "no stdout diagnostics");
        assert!(
            String::from_utf8_lossy(&out.stderr).trim()
                == "cannot load browser session snapshot keys",
            "only static snapshot diagnostic"
        );
        assert!(!f.root.join("dev.key").exists());
        assert!(!f.root.join("edit.db").exists());
        assert!(!f.root.join("MISSING_PATH_CANARY").exists());
        assert!(
            std::fs::read(f.root.join("MATERIAL_PATH_CANARY")).unwrap() == b"KEY_MATERIAL_CANARY",
            "canary file unchanged"
        );
    }
}

#[tokio::test]
async fn export_ignores_unavailable_snapshot_keys_and_config() {
    let mut f =
        Fixture::new("[browser_session_keys]\nfiles=[{id=\"current\",file=\"missing.key\"}]\n");
    assert!(std::fs::remove_file(f.root.join("query.key")).is_ok());
    f.args.export_openapi = Some(f.root.join("openapi.json"));
    assert!(f.run().await == 0, "export ignores key files");
    f.args.server_config = Some(f.root.join("missing.toml"));
    assert!(f.run().await == 0, "export ignores config");
    let value: serde_json::Value =
        serde_json::from_slice(&std::fs::read(f.root.join("openapi.json")).unwrap()).unwrap();
    assert!(value["openapi"].is_string(), "OpenAPI document");
    assert!(!f.root.join("edit.db").exists());
    assert!(!f.root.join("missing.key").exists());
    assert!(!f.root.join("dev.key").exists());
}

#[test]
fn definition_reload_does_not_load_or_generate_unused_snapshot_keys() {
    let f = Fixture::new(
        "[browser_session_keys]\nactive_key_id=\"current\"\nfiles=[{id=\"current\",file=\"missing.key\"}]\n",
    );
    assert!(std::fs::remove_file(f.root.join("query.key")).is_ok());
    let out = child(&[
        "reload",
        AVIATION,
        "--server-config",
        f.args.server_config.as_ref().unwrap().as_str(),
    ]);
    assert!(out.status.code() == Some(0), "definition reload succeeds");
    assert!(f.root.join("edit.db").is_file(), "owned store populated");
    assert!(
        !f.root.join("missing.key").exists(),
        "no snapshot generation"
    );
    assert!(!f.root.join("dev.key").exists(), "no dev key generation");
}

#[test]
fn request_proof_errors_precede_missing_query_key_and_dev_creation() {
    for (origin, expected) in [
        (
            "ORIGIN_CANARY",
            "request proof policy configuration is invalid",
        ),
        (
            "https://console.example",
            "request proof policy unavailable",
        ),
    ] {
        let f = Fixture::new(&format!(
            "[browser_request_proof]\norigin=\"{origin}\"\ncsrf_key_file=\"MISSING_PROOF_CANARY\"\n"
        ));
        assert!(std::fs::remove_file(f.root.join("query.key")).is_ok());
        let out = child(&[
            "serve",
            "--dev",
            "--server-config",
            f.args.server_config.as_ref().unwrap().as_str(),
        ]);
        assert!(out.status.code() == Some(1), "configuration exit");
        assert!(out.stdout.is_empty(), "no stdout diagnostics");
        assert!(
            String::from_utf8_lossy(&out.stderr).trim() == expected,
            "only the closed request proof diagnostic"
        );
        assert!(
            !f.root.join("query.key").exists(),
            "no query key generation"
        );
        assert!(!f.root.join("dev.key").exists(), "no dev key generation");
        assert!(!f.root.join("edit.db").exists(), "no store creation");
        assert!(
            !f.root.join("MISSING_PROOF_CANARY").exists(),
            "no proof key generation"
        );
    }
}

fn request_proof_expect_exit(f: &Fixture, expected: &str) {
    let config = f.args.server_config.as_ref().unwrap();
    let original = std::fs::read(config).unwrap();
    let out = child(&["serve", "--dev", "--server-config", config.as_str()]);
    assert!(out.status.code() == Some(1), "configuration exit");
    assert!(out.stdout.is_empty(), "no stdout diagnostics");
    assert!(
        String::from_utf8_lossy(&out.stderr).trim() == expected,
        "only the expected static diagnostic"
    );
    assert!(
        std::fs::read(config).unwrap() == original,
        "config unchanged"
    );
    assert!(
        !f.root.join("query.key").exists(),
        "no query key generation"
    );
    assert!(!f.root.join("dev.key").exists(), "no dev key generation");
    assert!(!f.root.join("edit.db").exists(), "no store creation");
}

#[test]
fn request_proof_metadata_rejects_before_file_access() {
    for (origin, file) in [
        ("ORIGIN_CANARY", "csrf.raw"),
        ("https://console.example", ""),
    ] {
        let f = Fixture::new(&format!(
            "[browser_request_proof]\norigin=\"{origin}\"\ncsrf_key_file=\"{file}\"\n"
        ));
        assert!(std::fs::remove_file(f.root.join("query.key")).is_ok());
        assert!(std::fs::write(f.root.join("csrf.raw"), b"MATERIAL_CANARY").is_ok());
        request_proof_expect_exit(&f, "request proof policy configuration is invalid");
        assert!(
            std::fs::read(f.root.join("csrf.raw")).unwrap() == b"MATERIAL_CANARY",
            "invalid material unchanged"
        );
        assert_eq!(std::fs::read_dir(&f.root).unwrap().count(), 2);
    }
}

#[test]
fn request_proof_file_failures_do_not_rewrite_or_generate_keys() {
    for size in [0, 1, 31, 33, 64] {
        let f = Fixture::new(
            "[browser_request_proof]\norigin=\"https://console.example\"\ncsrf_key_file=\"csrf.raw\"\n",
        );
        let bytes = vec![0x11; size];
        assert!(std::fs::remove_file(f.root.join("query.key")).is_ok());
        assert!(std::fs::write(f.root.join("csrf.raw"), &bytes).is_ok());
        request_proof_expect_exit(&f, "request proof policy unavailable");
        assert!(
            std::fs::read(f.root.join("csrf.raw")).unwrap() == bytes,
            "invalid key unchanged"
        );
        assert_eq!(std::fs::read_dir(&f.root).unwrap().count(), 2);
    }
    let f = Fixture::new(
        "[browser_request_proof]\norigin=\"https://console.example\"\ncsrf_key_file=\"csrf.raw\"\n",
    );
    assert!(std::fs::remove_file(f.root.join("query.key")).is_ok());
    assert!(std::fs::create_dir(f.root.join("csrf.raw")).is_ok());
    request_proof_expect_exit(&f, "request proof policy unavailable");
    assert!(f.root.join("csrf.raw").is_dir(), "directory unchanged");
    assert_eq!(
        std::fs::read_dir(f.root.join("csrf.raw")).unwrap().count(),
        0
    );
    assert_eq!(std::fs::read_dir(&f.root).unwrap().count(), 2);
}

#[test]
fn request_proof_absent_or_valid_references_progress_to_missing_query_key() {
    for section in [
        "",
        "[browser_request_proof]\norigin=\"https://console.example\"\ncsrf_key_file=\"csrf.raw\"\n",
    ] {
        let f = Fixture::new(section);
        assert!(std::fs::remove_file(f.root.join("query.key")).is_ok());
        assert!(std::fs::write(f.root.join("csrf.raw"), [0x11; 32]).is_ok());
        request_proof_expect_exit(&f, "cannot load HTTP server query signing key");
        assert!(
            std::fs::read(f.root.join("csrf.raw")).unwrap() == [0x11; 32],
            "valid key unchanged"
        );
        assert_eq!(std::fs::read_dir(&f.root).unwrap().count(), 2);
    }
}

#[test]
fn request_proof_preserves_snapshot_failure_precedence() {
    let f = Fixture::new(
        "[browser_session_keys]\nactive_key_id=\"unknown\"\n[browser_request_proof]\norigin=\"ORIGIN_CANARY\"\ncsrf_key_file=\"missing.raw\"\n",
    );
    assert!(std::fs::remove_file(f.root.join("query.key")).is_ok());
    request_proof_expect_exit(&f, "cannot load browser session snapshot keys");
    assert!(!f.root.join("missing.raw").exists());
    assert_eq!(std::fs::read_dir(&f.root).unwrap().count(), 1);
}

#[tokio::test]
async fn request_proof_export_is_independent_of_policy_and_configuration() {
    for origin in ["ORIGIN_CANARY", "https://console.example"] {
        let mut f = Fixture::new(&format!(
            "[browser_request_proof]\norigin=\"{origin}\"\ncsrf_key_file=\"missing.raw\"\n"
        ));
        assert!(std::fs::remove_file(f.root.join("query.key")).is_ok());
        f.args.export_openapi = Some(f.root.join("openapi.json"));
        assert!(f.run().await == 0, "export ignores policy");
        f.args.server_config = Some(f.root.join("missing.toml"));
        assert!(f.run().await == 0, "export ignores configuration");
        let value: serde_json::Value =
            serde_json::from_slice(&std::fs::read(f.root.join("openapi.json")).unwrap()).unwrap();
        assert!(value["openapi"].is_string(), "OpenAPI document");
        assert!(!f.root.join("missing.raw").exists());
        assert!(!f.root.join("query.key").exists());
        assert!(!f.root.join("dev.key").exists());
        assert!(!f.root.join("edit.db").exists());
        assert!(!f.root.join("missing.toml").exists());
        assert_eq!(std::fs::read_dir(&f.root).unwrap().count(), 2);
    }
}

#[test]
fn request_proof_definition_reload_does_not_load_or_replace_unused_policy() {
    for (origin, file) in [
        ("ORIGIN_CANARY", "csrf.raw"),
        ("https://console.example", "missing.raw"),
        ("https://console.example", "csrf.raw"),
    ] {
        let f = Fixture::new(&format!(
            "[browser_request_proof]\norigin=\"{origin}\"\ncsrf_key_file=\"{file}\"\n"
        ));
        assert!(std::fs::remove_file(f.root.join("query.key")).is_ok());
        assert!(std::fs::write(f.root.join("csrf.raw"), b"MATERIAL_CANARY").is_ok());
        let config = f.args.server_config.as_ref().unwrap();
        let original = std::fs::read(config).unwrap();
        let out = child(&["reload", AVIATION, "--server-config", config.as_str()]);
        assert!(out.status.code() == Some(0), "definition reload succeeds");
        assert!(
            f.root.join("edit.db").is_file(),
            "synthetic store populated"
        );
        assert!(
            std::fs::read(f.root.join("csrf.raw")).unwrap() == b"MATERIAL_CANARY",
            "unused policy material unchanged"
        );
        assert!(
            std::fs::read(config).unwrap() == original,
            "config unchanged"
        );
        assert!(!f.root.join("missing.raw").exists());
        assert!(!f.root.join("query.key").exists());
        assert!(!f.root.join("dev.key").exists());
    }
}
