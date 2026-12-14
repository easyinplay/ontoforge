//! Shared real-listener fixture helpers for the console startup/session
//! evidence test targets (`console_login_startup.rs`,
//! `console_session_evidence.rs`).
//!
//! One copy, included per target via `mod console_host_support;` — the same
//! support-module shape as `stdio_security_support`. Everything here is
//! test-only fixture tooling: seeding uses public storage/config assembly
//! APIs, verification is the wire response of the real
//! `serve`/`ServerHost` listener over loopback TCP. No production hooks, no
//! test-only Axum adapter, no in-process route table shortcut, no network
//! beyond loopback.
#![allow(
    dead_code,
    reason = "shared console host fixtures are used by several contract suites"
)]

use std::net::TcpListener;
use std::time::Duration;

use camino::{Utf8Path, Utf8PathBuf};
use ontoforge::cli::ServeArgs;
use ontoforge::serve::run_with_shutdown;
use ontoforge_auth::session::SessionTimeline;
use ontoforge_auth::session_identity::SessionIdentityEvidence;
use ontoforge_auth::session_keyring_file::load_snapshot_keyring;
use ontoforge_auth::session_request_proof_file::load_request_proof_policy;
use ontoforge_auth::{Principal, PrincipalId};
use ontoforge_engine::config::{BrowserRequestProofConfig, ServerConfig};
use ontoforge_expr::rowpred::Attrs;
use ontoforge_schema::load_dir;
use ontoforge_storage::browser_sessions::{
    BrowserSessionEvidenceStore, BrowserSessionPolicy, IssuedBrowserSession, SessionClock,
    SystemSessionClock,
};
use ontoforge_storage::reload::{ReloadOptions, reload};
use ontoforge_storage::store::{BackendSettings, EditStore, StoreSettings};

pub const AVIATION: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/ontologies/aviation"
);
pub const BASE: &str = "[query]\nsigning_key_file = \"query.key\"\n[store]\nkind = \"sqlite\"\npath = \"edit.db\"\n[auth.dev]\nkey_file = \"dev.key\"\n";

pub const OIDC: &str = r"
[[auth.oidc]]
issuer = 'https://unused-idp.invalid/tenant'
jwks_uri = 'https://unused-idp.invalid/keys'
audience = 'synthetic-api'
";

pub const CONSOLE_BASE: &str = r"
[console]
issuer = 'https://unused-idp.invalid/tenant'
client_id = 'synthetic-console'
client_secret_file = 'UNREAD_SECRET_CANARY'
discovery_allowed_ips = ['127.0.0.1']
";

pub const TOKEN_TRANSPORT: &str = r"
[console.token_transport]
origin = 'https://unused-idp.invalid'
allowed_ips = ['127.0.0.1']
";

pub const JWKS_TRANSPORT: &str = r"
[console.jwks_transport]
allowed_ips = ['127.0.0.1']
";

pub const REQUEST_PROOF: &str = r"
[browser_request_proof]
origin = 'https://console.example'
csrf_key_file = 'csrf.raw'
";

pub const SESSION_POLICY: &str = r"
[browser_session_policy]
epoch = 'epoch_1'
idle_seconds = 60
absolute_seconds = 300
";

pub const SESSION_KEYS: &str = r#"
[browser_session_keys]
active_key_id = "current"
files = [{ id = "current", file = "snapshot.key" }]
"#;

pub const PENDING_LOGIN: &str = r"
[console.pending_login]
ttl_seconds = 300
capacity = 16
return_paths = ['/console']
";

/// The synthetic session issuer, matching the OIDC/console registration of
/// the fixed `.invalid` fixture authorities.
pub const ISSUER: &str = "https://unused-idp.invalid/tenant";

/// The session cookie name (contract-fixed).
pub const COOKIE_NAME: &str = "__Host-of_session";

pub fn full_console_config(pending: &str) -> String {
    format!(
        "{OIDC}{CONSOLE_BASE}{TOKEN_TRANSPORT}{JWKS_TRANSPORT}{REQUEST_PROOF}{SESSION_POLICY}{pending}"
    )
}

pub struct Fixture {
    _dir: tempfile::TempDir,
    pub root: Utf8PathBuf,
    pub args: ServeArgs,
}

impl Fixture {
    pub fn new(section: &str) -> Self {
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

    pub async fn open_store(&self) -> EditStore {
        EditStore::open(StoreSettings {
            backend: BackendSettings::Sqlite {
                path: self.root.join("edit.db"),
            },
            lock_timeout: Duration::from_secs(3),
            probe_timeout: Duration::from_secs(3),
            trino_catalog: None,
        })
        .await
        .expect("fixture store")
    }

    pub async fn seed(&self) {
        let store = self.open_store().await;
        let ontology = load_dir(Utf8Path::new(AVIATION)).ontology.unwrap();
        reload(&store, &ontology, &ReloadOptions::default())
            .await
            .expect("fixture ontology");
        store.read_audit().shutdown().await.unwrap();
    }

    pub async fn run(&self) -> u8 {
        tokio::time::timeout(
            Duration::from_secs(15),
            run_with_shutdown(&self.args, std::future::ready(())),
        )
        .await
        .expect("bounded startup/shutdown")
    }
}

pub fn write_prerequisites(f: &Fixture) {
    assert!(std::fs::write(f.root.join("csrf.raw"), [0x11; 32]).is_ok());
    assert!(std::fs::write(f.root.join("snapshot.key"), [0x22; 32]).is_ok());
}

/// SHA-256 of the fixed fixture registration under the v1 length-framed
/// policy fingerprint format: issuer `https://unused-idp.invalid/tenant`,
/// client `synthetic-console`, origin `https://console.example`, groups claim
/// `groups`, and zero principal attributes. Computed once outside the repo with
/// Python stdlib `hashlib`; equality with the config-derived policy is asserted
/// before use, so any framing drift fails closed here. The fingerprint binds
/// only the registration and identity interpretation — NOT the idle/absolute
/// durations — so the same constant is valid for the short-lived expiry
/// fixtures of S-22.
pub const FIXED_POLICY_FINGERPRINT: [u8; 32] = [
    0xee, 0xd0, 0xfb, 0x89, 0x0d, 0x84, 0x8d, 0x8f, 0xc3, 0xc4, 0x78, 0x1f, 0xf7, 0xfa, 0x2d, 0xb5,
    0x2b, 0x37, 0x7b, 0x54, 0x40, 0x20, 0x32, 0x95, 0x8e, 0xa3, 0x66, 0xe0, 0xa9, 0xf8, 0x69, 0x9d,
];

/// Synthetic evidence: empty groups/attrs, original source times, and a
/// currently eligible timeline. Issuer and subject are parameterized so
/// independent principals can be issued for the granted/not-granted controls.
pub fn synthetic_evidence(
    issuer: &str,
    subject: &str,
    fingerprint: [u8; 32],
    now: i64,
) -> SessionIdentityEvidence {
    let verified_at = now.saturating_sub(1);
    let issued_at = now.saturating_sub(2);
    SessionIdentityEvidence::capture(
        Principal {
            id: PrincipalId::new(issuer, subject),
            issuer: issuer.to_owned(),
            subject: subject.to_owned(),
            groups: std::collections::BTreeSet::new(),
            attrs: Attrs::new(),
        },
        &SessionTimeline {
            issued_at,
            verified_at,
            created_at: now,
            last_activity_at: now,
            token_expires_at: now + 900,
            absolute_expires_at: now + 300,
            idle_expires_at: now + 60,
            revoked_at: None,
        },
        fingerprint,
        now,
    )
    .expect("synthetic evidence")
}

/// Issues and immediately restores one synthetic session in the fixture's own
/// SQLite database, exclusively through public storage/config assembly APIs.
/// The restore confirms the evidence before the cookie is used. The session is
/// written through the fixture's own store handle, so it can be issued while a
/// host is already running against the same SQLite file (the host reads the
/// store fresh per request) — the seam the after-readiness issuance of the
/// expiry rows relies on.
pub async fn issue_restored_session(
    fixture: &Fixture,
    config: &ServerConfig,
    issuer: &str,
    subject: &str,
    fingerprint: [u8; 32],
) -> IssuedBrowserSession {
    let policy_settings = config
        .browser_session_policy
        .as_ref()
        .expect("fixture session policy settings");
    let independent_policy = BrowserSessionPolicy::new(
        &policy_settings.epoch,
        fingerprint,
        policy_settings.idle_seconds,
        policy_settings.absolute_seconds,
    )
    .expect("independent fixture policy");
    let policy = BrowserSessionPolicy::from_server_config(config)
        .expect("fixture policy assembles")
        .expect("fixture policy present");
    assert!(
        policy == independent_policy,
        "independent policy fingerprint must match the config-derived policy"
    );
    let keys = load_snapshot_keyring(
        config
            .browser_session_keys
            .as_ref()
            .expect("fixture session key config"),
        &fixture.root,
    )
    .expect("fixture snapshot keyring");
    let session_store = fixture.open_store().await;
    let clock = SystemSessionClock;
    let now = clock.unix_seconds().expect("system session clock");
    let evidence = synthetic_evidence(issuer, subject, fingerprint, now);
    let sessions = BrowserSessionEvidenceStore::new(&session_store, &keys, &policy, &clock);
    let issued_session = sessions
        .create(&evidence)
        .await
        .expect("issue synthetic session");
    let restored = sessions
        .restore_and_touch(issued_session.expose_cookie_value())
        .await
        .expect("restore synthetic session");
    assert!(
        restored.principal().issuer == issuer && restored.principal().subject == subject,
        "restored evidence must be the synthetic identity"
    );
    session_store.read_audit().shutdown().await.unwrap();
    drop(session_store);
    issued_session
}

/// Re-derives the expected delivery proof independently inside a test: loads
/// the SAME provisioned policy the host assembled (the fixture's own
/// `csrf.raw` through the public file loader, exactly the production startup
/// derivation) and derives the proof for the given session digest. This is an
/// independent expectation, never a copy of any response value; the token text
/// never reaches diagnostics.
pub fn expected_proof(fixture: &Fixture, config: &ServerConfig, digest: &[u8; 32]) -> String {
    let proof_config: &BrowserRequestProofConfig = config
        .browser_request_proof
        .as_ref()
        .expect("fixture request-proof config");
    let policy = load_request_proof_policy(proof_config, &fixture.root)
        .expect("fixture request-proof policy loads");
    policy.derive(digest).expose_token_value().to_owned()
}

/// The numeric status code of a raw HTTP response's status line.
fn response_status(response: &str) -> u16 {
    response
        .split("\r\n\r\n")
        .next()
        .unwrap_or("")
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse::<u16>().ok())
        .expect("numeric status")
}

/// Sends one pre-built HTTP/1.1 request over a fresh blocking loopback stream
/// and reads the whole response. Returns the status code and the full
/// response text (head plus body). Connection: close keeps the exchange
/// bounded without a client dependency version-sensitive API.
async fn raw_exchange(addr: std::net::SocketAddr, request: String) -> (u16, String) {
    use std::io::{Read, Write};
    tokio::task::spawn_blocking(move || {
        let mut stream = std::net::TcpStream::connect_timeout(&addr, Duration::from_secs(2))
            .expect("connect to running host");
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .expect("read timeout");
        stream.write_all(request.as_bytes()).expect("write request");
        let mut response = String::new();
        stream.read_to_string(&mut response).expect("read response");
        (response_status(&response), response)
    })
    .await
    .expect("join raw http")
}

/// Minimal raw HTTP/1.1 GET against the running host: no request body.
pub async fn raw_get(addr: std::net::SocketAddr, path: &str, extra_headers: &str) -> (u16, String) {
    raw_exchange(
        addr,
        format!(
            "GET {path} HTTP/1.1\r\nHost: localhost\r\n{extra_headers}Connection: close\r\n\r\n"
        ),
    )
    .await
}

/// Minimal raw HTTP/1.1 request with an arbitrary method against the running
/// host. `extra_headers` is inserted verbatim before the final
/// `Connection: close` line, so every line it carries must end in CRLF; the
/// body's length is declared in `Content-Length`.
pub async fn raw_request(
    addr: std::net::SocketAddr,
    method: &str,
    path: &str,
    extra_headers: &str,
    body: &str,
) -> (u16, String) {
    raw_exchange(
        addr,
        format!(
            "{method} {path} HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\n{extra_headers}Connection: close\r\n\r\n{body}",
            body.len()
        ),
    )
    .await
}

/// The response body text after the blank-line head/body separator.
pub fn body_text(response: &str) -> &str {
    response.split("\r\n\r\n").nth(1).unwrap_or("")
}

/// The `Cookie` header line carrying `session`'s value, CRLF-terminated.
pub fn cookie_header(session: &IssuedBrowserSession) -> String {
    format!(
        "Cookie: {COOKIE_NAME}={}\r\n",
        session.expose_cookie_value()
    )
}

/// Polls a TCP connect until the host listener accepts or the serve task
/// finishes early, bounded to ten seconds. Mirrors the readiness probe shape
/// used by the existing serve unit tests.
pub async fn wait_host_ready(
    addr: std::net::SocketAddr,
    task: &tokio::task::JoinHandle<u8>,
) -> bool {
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if tokio::net::TcpStream::connect(addr).await.is_ok() {
                return true;
            }
            if task.is_finished() {
                return false;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap_or(false)
}

pub fn parse_fixture_config(fixture: &Fixture) -> ServerConfig {
    let text = std::fs::read_to_string(fixture.args.server_config.as_ref().unwrap().as_str())
        .expect("read back fixture config");
    ontoforge_engine::config::parse_server_config(&text).expect("fixture config parses")
}

/// Independently proves that a fixture assembles the complete login runtime,
/// so positive/negative assertions cannot pass vacuously as discovery-only.
pub fn assert_complete_login_runtime(fixture: &Fixture, config: &ServerConfig) {
    let assembly = ontoforge_server::console_login::ConsoleLoginRuntime::assemble_with_discovery(
        config,
        fixture.root.as_std_path(),
        Duration::from_secs(300),
        16,
        &["/console"],
    )
    .expect("fixture config assembles without error");
    assert!(
        assembly.runtime().is_some(),
        "fixture config must assemble a complete login runtime, not discovery-only"
    );
}

pub fn host_args(fixture: &Fixture, bind: std::net::SocketAddr) -> ServeArgs {
    ServeArgs {
        server_config: fixture.args.server_config.clone(),
        bind,
        dev: false,
        export_openapi: None,
    }
}

/// Reserves a loopback port by binding and immediately releasing it. The serve
/// configuration then targets this exact port, so the host's readiness is
/// observed against a deterministic address without any production API change.
/// This mirrors the `unused_address` pattern already used by the serve unit
/// tests; the small rebind race on loopback is accepted in that existing
/// harness and is not a new invention here.
pub fn reserve_loopback_addr() -> std::net::SocketAddr {
    TcpListener::bind("127.0.0.1:0")
        .expect("reserve loopback addr")
        .local_addr()
        .expect("reserved addr")
}

pub type HostHandle = (
    tokio::sync::oneshot::Sender<()>,
    tokio::task::JoinHandle<u8>,
);

/// Starts the real serve/ServerHost path and waits for listener readiness.
pub async fn start_host(args: ServeArgs) -> HostHandle {
    let bind = args.bind;
    let (stop, rx) = tokio::sync::oneshot::channel::<()>();
    let task = tokio::spawn(async move {
        run_with_shutdown(&args, async move {
            let _ = rx.await;
        })
        .await
    });
    assert!(
        wait_host_ready(bind, &task).await,
        "real host must reach a listening state"
    );
    (stop, task)
}

/// Cleanly stops the host. The outer join margin exceeds the lifecycle's 10s
/// internal shutdown budget so a hung lifecycle is distinguishable from a slow one.
pub async fn stop_host(host: HostHandle) {
    let (stop, task) = host;
    stop.send(()).expect("send shutdown");
    let exit = tokio::time::timeout(Duration::from_secs(15), task)
        .await
        .expect("bounded serve join")
        .expect("serve task join");
    assert_eq!(exit, 0, "clean shutdown exit");
}

pub async fn assert_host_ready(addr: std::net::SocketAddr) {
    let (health_status, _) = raw_get(addr, "/health", "").await;
    assert_eq!(health_status, 200, "host readiness: /health must be 200");
}
