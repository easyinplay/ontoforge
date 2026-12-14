//! Inert startup wiring for the console login assembly.
//!
//! Covers the serve-side integration matrix for the optional
//! `[console.pending_login]` block: legacy discovery-only compatibility,
//! paired same-config assembly, fail-closed behavior for complete opt-in
//! without provisioned snapshot keys or under `--dev`, and malformed
//! supplied policy failing before startup side effects. Those startup-matrix
//! tests exercise no routes, credential resolution, DNS, or provider HTTP.
//!
//! The closing tests are real-listener acceptance for the production
//! `serve`/`ServerHost` path (not the test-only Axum adapter). Since P-03's
//! route registration, the login/callback absence assertions run against the
//! negative config classes only — a discovery-only host (C2, with the
//! loopback-only provider TCP canary) and a no-console host (C1) — while the
//! complete class (C4) is covered by the activation evidence. The M-16 flip
//! row proves in positive form that a freshly issued, restore-confirmed valid
//! session cookie authenticates an existing protected route; the
//! garbage-cookie regression floor stays embedded in the canary test.
//!
//! The shared startup/session fixture helpers live in `console_host_support`
//! (one copy, deduplicated across the console test targets); this file keeps
//! only the startup-matrix-specific pieces (child-process driver, synthetic
//! provider, discovery-only strictness guard).

mod console_host_support;

use std::net::TcpListener;
use std::process::{Command, Output, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use console_host_support::{
    CONSOLE_BASE, COOKIE_NAME, FIXED_POLICY_FINGERPRINT, Fixture, JWKS_TRANSPORT, OIDC,
    PENDING_LOGIN, REQUEST_PROOF, SESSION_KEYS, SESSION_POLICY, TOKEN_TRANSPORT,
    assert_complete_login_runtime, assert_host_ready, full_console_config, host_args,
    issue_restored_session, parse_fixture_config, raw_get, reserve_loopback_addr, start_host,
    stop_host, write_prerequisites,
};
use ontoforge_engine::config::ServerConfig;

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

fn expect_startup_failure(f: &Fixture, expected: &str) {
    let occupied = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let out = child(&[
        "serve",
        "--server-config",
        f.args.server_config.as_ref().unwrap().as_str(),
        "--bind",
        &occupied.local_addr().unwrap().to_string(),
    ]);
    assert_eq!(
        out.status.code(),
        Some(1),
        "expected startup failure, stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.stdout.is_empty(), "no stdout diagnostics");
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_owned();
    assert_eq!(
        stderr, expected,
        "static diagnostic mismatch; got: {stderr}"
    );
}

fn expect_dev_startup_failure(f: &Fixture, expected: &str) {
    let occupied = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let out = child(&[
        "serve",
        "--dev",
        "--server-config",
        f.args.server_config.as_ref().unwrap().as_str(),
        "--bind",
        &occupied.local_addr().unwrap().to_string(),
    ]);
    assert_eq!(
        out.status.code(),
        Some(1),
        "expected dev startup failure, stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.stdout.is_empty(), "no stdout diagnostics");
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_owned();
    assert_eq!(
        stderr, expected,
        "static diagnostic mismatch; got: {stderr}"
    );
}

#[test]
fn malformed_pending_login_fails_before_startup_side_effects() {
    for bad_pending in [
        // ttl below the 60s floor
        "[console.pending_login]\nttl_seconds = 30\ncapacity = 16\nreturn_paths = ['/console']\n",
        // ttl above the 1800s ceiling
        "[console.pending_login]\nttl_seconds = 1801\ncapacity = 16\nreturn_paths = ['/console']\n",
        // capacity zero
        "[console.pending_login]\nttl_seconds = 300\ncapacity = 0\nreturn_paths = ['/console']\n",
        // empty return path list
        "[console.pending_login]\nttl_seconds = 300\ncapacity = 16\nreturn_paths = []\n",
        // duplicate paths
        "[console.pending_login]\nttl_seconds = 300\ncapacity = 16\nreturn_paths = ['/console', '/console']\n",
        // non-canonical path with a dot segment
        "[console.pending_login]\nttl_seconds = 300\ncapacity = 16\nreturn_paths = ['/console/../etc']\n",
        // path with repeated slashes
        "[console.pending_login]\nttl_seconds = 300\ncapacity = 16\nreturn_paths = ['//console']\n",
    ] {
        let f = Fixture::new(&full_console_config(bad_pending));
        write_prerequisites(&f);
        expect_startup_failure(&f, "invalid console login configuration");
        assert!(
            !f.root.join("edit.db").exists(),
            "no edit store created before malformed pending policy rejection"
        );
        assert!(
            !f.root.join("UNREAD_SECRET_CANARY").exists(),
            "no client secret resolution"
        );
    }
}

#[test]
fn complete_optin_without_snapshot_keys_fails_closed() {
    let f = Fixture::new(&full_console_config(PENDING_LOGIN));
    // csrf key present, snapshot.key intentionally absent (and no [browser_session_keys] either)
    assert!(std::fs::write(f.root.join("csrf.raw"), [0x11; 32]).is_ok());
    expect_startup_failure(&f, "console login requires provisioned snapshot keys");
    assert!(!f.root.join("edit.db").exists(), "no edit store opened");
    assert!(!f.root.join("snapshot.key").exists(), "no key generated");
}

#[test]
fn complete_optin_with_empty_snapshot_keys_fails_closed() {
    // [browser_session_keys] present but files list empty
    let config = format!(
        "{}\n[browser_session_keys]\n",
        full_console_config(PENDING_LOGIN)
    );
    let f = Fixture::new(&config);
    write_prerequisites(&f);
    expect_startup_failure(&f, "console login requires provisioned snapshot keys");
    assert!(!f.root.join("edit.db").exists(), "no edit store opened");
}

#[test]
fn complete_optin_with_decrypt_only_keys_fails_closed() {
    // keyring with files but no active_key_id cannot encrypt
    let config = format!(
        "{}\n[browser_session_keys]\nfiles = [{{ id = \"current\", file = \"snapshot.key\" }}]\n",
        full_console_config(PENDING_LOGIN)
    );
    let f = Fixture::new(&config);
    write_prerequisites(&f);
    expect_startup_failure(&f, "console login requires provisioned snapshot keys");
    assert!(!f.root.join("edit.db").exists(), "no edit store opened");
}

#[test]
fn complete_optin_under_dev_fails_closed() {
    let config = format!("{}{SESSION_KEYS}", full_console_config(PENDING_LOGIN));
    let f = Fixture::new(&config);
    write_prerequisites(&f);
    expect_dev_startup_failure(&f, "console login is not available in dev mode");
    assert!(!f.root.join("edit.db").exists(), "no edit store opened");
    assert!(!f.root.join("dev.key").exists(), "no dev key generated");
}

#[test]
fn complete_optin_rejects_equal_same_issuer_audiences_before_startup() {
    let config = format!("{}{SESSION_KEYS}", full_console_config(PENDING_LOGIN)).replace(
        "audience = 'synthetic-api'",
        "audience = 'synthetic-console'",
    );
    let f = Fixture::new(&config);
    write_prerequisites(&f);
    expect_startup_failure(&f, "invalid console login configuration");
    assert!(!f.root.join("edit.db").exists(), "no edit store opened");
}

#[tokio::test]
async fn complete_optin_with_keys_and_non_dev_starts() {
    let config = format!("{}{SESSION_KEYS}", full_console_config(PENDING_LOGIN));
    let f = Fixture::new(&config);
    write_prerequisites(&f);
    f.seed().await;
    assert_eq!(f.run().await, 0, "complete non-dev opt-in must start");
    assert!(
        !f.root.join("UNREAD_SECRET_CANARY").exists(),
        "no client secret resolution at startup"
    );
}

#[tokio::test]
async fn partial_optin_with_pending_login_remains_discovery_only() {
    // Valid pending_login but missing [console.token_transport]: the paired
    // assembly cannot produce a runtime, so the outcome is DiscoveryOnly.
    let partial = format!(
        "{OIDC}{CONSOLE_BASE}{JWKS_TRANSPORT}{REQUEST_PROOF}{SESSION_POLICY}{PENDING_LOGIN}{SESSION_KEYS}"
    );
    for config in [
        partial.clone(),
        partial.replace(
            "audience = 'synthetic-api'",
            "audience = 'synthetic-console'",
        ),
    ] {
        let f = Fixture::new(&config);
        write_prerequisites(&f);
        f.seed().await;
        assert_eq!(f.run().await, 0, "partial opt-in must start discovery-only");
        assert!(
            !f.root.join("UNREAD_SECRET_CANARY").exists(),
            "no client secret resolution at startup"
        );
    }
}

#[tokio::test]
async fn legacy_complete_console_without_pending_login_starts_inert() {
    // All legacy console prerequisites present but no [console.pending_login].
    // Paired runtime assembly must NOT engage; only the legacy discovery is constructed.
    let config = format!(
        "{OIDC}{CONSOLE_BASE}{TOKEN_TRANSPORT}{JWKS_TRANSPORT}{REQUEST_PROOF}{SESSION_POLICY}{SESSION_KEYS}"
    );
    let f = Fixture::new(&config);
    write_prerequisites(&f);
    f.seed().await;
    assert_eq!(
        f.run().await,
        0,
        "legacy no-pending config must start without a login runtime"
    );
    assert!(
        !f.root.join("UNREAD_SECRET_CANARY").exists(),
        "no client secret resolution at startup"
    );
}

// --- Real-serve defensive negative acceptance -------------------------------
//
// The tests above exercise startup validation and immediate-shutdown wiring
// but never observe the running host over HTTP. The test below is the scoped
// defensive acceptance for the *real* `serve`/`ServerHost` startup path: it
// drives the production listener to observed readiness and asserts the three
// negative properties that the test-only Axum adapter cannot supply.

/// A loopback-only synthetic provider that never completes a TLS handshake or
/// answers HTTP. It only counts accepted TCP connections, which is sufficient:
/// any startup connection attempt to the configured discovery/token/JWKS
/// authority is proof enough that the host connected during startup. Because
/// the configured issuer is an IP literal, pin resolution skips DNS entirely,
/// so a zero count proves only "no TCP connection to this provider during
/// startup"; it says nothing about connections to the separate serve listener
/// or about DNS (there is no hostname to resolve in the first place).
struct SyntheticProvider {
    addr: std::net::SocketAddr,
    connections: Arc<AtomicUsize>,
    stop: Arc<std::sync::atomic::AtomicBool>,
    worker: Option<std::thread::JoinHandle<()>>,
}

impl SyntheticProvider {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("provider bind");
        listener
            .set_nonblocking(true)
            .expect("provider nonblocking");
        let addr = listener.local_addr().expect("provider addr");
        let connections = Arc::new(AtomicUsize::new(0));
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let worker = {
            let connections = Arc::clone(&connections);
            let stop = Arc::clone(&stop);
            std::thread::spawn(move || {
                while !stop.load(Ordering::SeqCst) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            connections.fetch_add(1, Ordering::SeqCst);
                            // Close immediately: we never speak TLS or HTTP.
                            drop(stream);
                        }
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                            std::thread::sleep(Duration::from_millis(2));
                        }
                        Err(_) => break,
                    }
                }
            })
        };
        Self {
            addr,
            connections,
            stop,
            worker: Some(worker),
        }
    }

    fn port(&self) -> u16 {
        self.addr.port()
    }

    fn connection_count(&self) -> usize {
        self.connections.load(Ordering::SeqCst)
    }

    fn shutdown(mut self) -> usize {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        self.connection_count()
    }
}

/// A complete console assembly whose issuer, token and JWKS authorities all
/// point at the loopback synthetic provider port. No `ca_file` is configured
/// anywhere, so each transport uses platform trust and assembly needs no
/// certificate material on disk. Assembly is complete because every passive
/// prerequisite is present; the authorities are never actually contacted.
fn loopback_console_config(provider_port: u16) -> String {
    let issuer = format!("https://127.0.0.1:{provider_port}/tenant");
    let origin = format!("https://127.0.0.1:{provider_port}");
    format!(
        r"
[[auth.oidc]]
issuer = '{issuer}'
jwks_uri = 'https://127.0.0.1:{provider_port}/tenant/keys'
audience = 'synthetic-api'

[console]
issuer = '{issuer}'
client_id = 'synthetic-console'
client_secret_env = 'ONTOFORGE_STARTUP_TEST_SECRET'
discovery_allowed_ips = ['127.0.0.1']
extra_endpoint_origins = ['{origin}']

[console.token_transport]
origin = '{origin}'
allowed_ips = ['127.0.0.1']

[console.jwks_transport]
allowed_ips = ['127.0.0.1']

[browser_request_proof]
origin = 'https://console.example'
csrf_key_file = 'csrf.raw'

[browser_session_policy]
epoch = 'epoch_1'
idle_seconds = 60
absolute_seconds = 300

[console.pending_login]
ttl_seconds = 300
capacity = 16
return_paths = ['/console']
"
    )
}

/// Inverted strictness guard for the discovery-only class: the fixture must
/// assemble no runtime while still producing the discovery provider, so the
/// 404 evidence is genuinely C2 and cannot pass vacuously as C1 (absent).
fn assert_discovery_only_login_assembly(fixture: &Fixture, config: &ServerConfig) {
    let assembly = ontoforge_server::console_login::ConsoleLoginRuntime::assemble_with_discovery(
        config,
        fixture.root.as_std_path(),
        Duration::from_secs(300),
        16,
        &["/console"],
    )
    .expect("fixture config assembles without error");
    assert!(
        assembly.runtime().is_none(),
        "fixture config must assemble no login runtime — the class is discovery-only"
    );
    assert!(
        assembly.discovery().is_some(),
        "fixture config must still produce the discovery provider — genuinely C2, not C1"
    );
}

async fn assert_login_routes_absent(addr: std::net::SocketAddr) {
    for path in ["/api/auth/login", "/api/auth/callback"] {
        let (status, _) = raw_get(addr, path, "").await;
        assert_eq!(
            status, 404,
            "login/callback route must be unregistered (404), got {status} for {path}"
        );
    }
}

/// Asserts cookie-only rejection without printing the credential or response.
async fn assert_cookie_unauthenticated(addr: std::net::SocketAddr, cookie_header: &str) {
    let (status, body) = raw_get(addr, "/api/objects/Airport/BER", cookie_header).await;
    assert_eq!(
        status, 401,
        "protected route with only a session cookie must stay unauthenticated"
    );
    assert!(
        body.contains("UNAUTHENTICATED"),
        "rejection must be the standard unauthenticated envelope"
    );
}

/// Positive control for the synthetic provider harness itself: a direct TCP
/// connect must increment the observed count. Without this control, a dead or
/// mis-wired listener could make the main test's zero count vacuous. This is a
/// harness self-check, not a production assertion.
#[test]
fn synthetic_provider_counts_direct_connections() {
    let provider = SyntheticProvider::start();
    assert_eq!(
        provider.connection_count(),
        0,
        "no connections before control"
    );
    let stream = std::net::TcpStream::connect(provider.addr).expect("control connect");
    // Give the nonblocking accept loop a bounded window to observe the backlog.
    let deadline = Instant::now() + Duration::from_secs(2);
    while provider.connection_count() == 0 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    drop(stream);
    assert_eq!(
        provider.shutdown(),
        1,
        "control connection must be counted exactly once"
    );
}

#[tokio::test]
async fn real_serve_discovery_only_registers_no_login_routes_and_makes_no_provider_connection() {
    // M-06 re-expression of the pre-P-03 canary: the original test asserted
    // 404 on a complete-runtime host, a premise that expired when registration
    // activated. The absence assertion now runs against a genuinely
    // discovery-only host — `[console.token_transport]` dropped — while the
    // loopback provider authorities stay embedded so the zero-connection
    // startup canary survives intact.
    //
    // The synthetic provider listens before configuration so its real port can
    // be embedded in the issuer/token/JWKS authorities.
    let provider = SyntheticProvider::start();
    let complete = loopback_console_config(provider.port());
    // Drop the token-transport section exactly as the startup-matrix partial
    // test does: the paired assembly cannot produce a runtime.
    let token_start = complete
        .find("[console.token_transport]")
        .expect("complete config carries the token transport section");
    let token_end = complete
        .find("[console.jwks_transport]")
        .expect("complete config carries the jwks transport section");
    let partial = format!("{}{}", &complete[..token_start], &complete[token_end..]);
    let config = format!("{partial}{SESSION_KEYS}");
    let f = Fixture::new(&config);
    write_prerequisites(&f);
    f.seed().await;

    // Inverted strictness guard: the fixture is genuinely C2 — no runtime,
    // but the discovery provider exists — so the 404 cannot pass vacuously
    // as the no-console class.
    let parsed = parse_fixture_config(&f);
    assert_discovery_only_login_assembly(&f, &parsed);

    // Bind the host to a deterministic reserved loopback port, independent of
    // the provider port, so readiness and route probing need no production hook.
    let bind = reserve_loopback_addr();
    assert_ne!(
        bind.port(),
        provider.port(),
        "host and provider ports must differ"
    );
    let host = start_host(host_args(&f, bind)).await;

    // Readiness is observed, not assumed: /health answers 200 on the production
    // listener. This is the deterministic readiness signal for the startup window.
    assert_host_ready(bind).await;
    assert_login_routes_absent(bind).await;

    // Garbage-cookie regression floor (matrix M-16): an arbitrary opaque Cookie
    // alone is not authentication on an existing protected route. This row
    // survives the E-03 flip unchanged and stays embedded in the canary test
    // — it is the wire-level proof that opaque garbage never authenticates,
    // complementing the positive valid-cookie evidence in the flip test.
    assert_cookie_unauthenticated(
        bind,
        "Cookie: __Host-of_session=deadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeef\r\n",
    )
    .await;

    // Zero TCP connections accepted by the synthetic provider across the whole
    // startup-to-readiness window. This is a provider-only TCP observation:
    // readiness probes to the serve listener are not counted, and no DNS claim
    // is made because the configured authority is an IP literal. Assert after
    // clean shutdown so any lazy connection during shutdown drain is captured.
    stop_host(host).await;
    assert_eq!(
        provider.shutdown(),
        0,
        "startup through observed readiness must not connect to the loopback-only provider"
    );
}

#[tokio::test]
async fn real_serve_no_console_registers_no_login_routes() {
    // M-01/M-02 (C1): no `[console]` section at all — the cheapest class. No
    // provider, no canary: without a console registration there is nothing to
    // connect to, so the network half of the matrix does not apply here. The
    // session policy is absent as well: `BrowserSessionPolicy::from_server_config`
    // keys on the console registration, so a no-console host legitimately
    // carries no session policy — cookie authentication stays inert, which is
    // exactly the matrix's negative-space posture for this class.
    let config = OIDC.to_owned();
    let f = Fixture::new(&config);
    write_prerequisites(&f);
    f.seed().await;

    let bind = reserve_loopback_addr();
    let host = start_host(host_args(&f, bind)).await;
    assert_host_ready(bind).await;
    assert_login_routes_absent(bind).await;
    stop_host(host).await;
}

#[tokio::test]
async fn real_serve_valid_session_cookie_authenticates_protected_route() {
    // M-16 flip — written as a positive, not deleted. The predecessor of this
    // evidence asserted the opposite (a valid cookie is not authentication)
    // and expired when P-05 slice 1 correctly wired cookie authentication
    // through `context_from_headers`. Matrix M-16 prescribes the disposition:
    // "the valid-cookie negative flips into the first positive
    // cookie-authentication evidence... The flip must be written as a positive,
    // not deleted". The old test identifier is deliberately not reused: what
    // the matrix requires to exist in positive form is the EVIDENCE — a valid
    // session cookie presented to a protected route — not the identifier.
    // The garbage-cookie regression floor survives unchanged inside the
    // canary test above; it is not duplicated here.
    //
    // Fixed `.invalid` synthetic registration: startup is not intended to
    // perform external DNS or network access, and this test makes no network
    // assertion.
    let config = format!("{}{SESSION_KEYS}", full_console_config(PENDING_LOGIN));
    let f = Fixture::new(&config);
    write_prerequisites(&f);
    f.seed().await;
    let parsed = parse_fixture_config(&f);
    // Strictness guard retained: the positive cannot pass vacuously on a
    // discovery-only or absent host — the fixture is a genuine complete opt-in.
    assert_complete_login_runtime(&f, &parsed);

    // Issue one real synthetic session through the public evidence-store API,
    // using the same SQLite file, key files and config-derived policy that the
    // real serve startup below will use. This is not a host bypass: the server
    // is started only after the row exists and receives no test-only input.
    let issued_session = issue_restored_session(
        &f,
        &parsed,
        "https://unused-idp.invalid/tenant",
        "synthetic-user",
        FIXED_POLICY_FINGERPRINT,
    )
    .await;

    let bind = reserve_loopback_addr();
    let host = start_host(host_args(&f, bind)).await;
    assert_host_ready(bind).await;

    // The positive: the freshly issued, restore-confirmed opaque session
    // cookie IS authentication. The exact status is whatever the business
    // route returns for an authenticated principal — pinned against observed
    // reality — but what M-16 locks is the negative space: never 401, never
    // 403, no `UNAUTHENTICATED` envelope. The cookie value itself is never
    // printed or embedded in an assertion message.
    let cookie_header = format!(
        "Cookie: {COOKIE_NAME}={}\r\n",
        issued_session.expose_cookie_value()
    );
    let (status, body) = raw_get(bind, "/api/objects/Airport/BER", &cookie_header).await;
    assert_ne!(
        status, 401,
        "the valid session cookie authenticates — never the unauthenticated rejection"
    );
    assert_ne!(
        status, 403,
        "the valid session cookie is never the authorization rejection on this route"
    );
    assert!(
        !body.contains("UNAUTHENTICATED"),
        "no unauthenticated envelope is emitted for the valid cookie"
    );

    stop_host(host).await;
    assert!(
        !f.root.join("UNREAD_SECRET_CANARY").exists(),
        "no client secret resolution at startup or on this path"
    );
}
