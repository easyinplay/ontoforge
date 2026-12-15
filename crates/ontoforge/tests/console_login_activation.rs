//! Manual IPv4 TLS activation acceptance of the console login flow on the
//! production host:
//! `python crates/ontoforge/tests/data/console_login_production.py`.
//!
//! Where `console_login_http_composition` proves the runtime composition
//! through a test-only Axum adapter, this fixture drives the REAL
//! `serve`/`ServerHost` path end to end: production route registration,
//! production strict-extraction handlers, production error taxonomy, real
//! serve startup wiring, and the deferred per-request secret resolution —
//! here proven through the file branch with the secret file absent at
//! startup, written inside the consumption window, and deleted again.
//!
//! One synthetic provider fixture serves discovery, token and JWKS over
//! loopback TLS with temporary certificates; the authorization endpoint is
//! counted but never answers. The Python driver asserts exact connection
//! counts per role. Plain HTTP drives the real listener; no production
//! credential or real identity provider is involved.
//!
//! The second test is the P-11 real-callback rotation drill: the REAL callback
//! issuance path — login start plus valid callback — exercised across in-process
//! host restarts on the same durable store. The default uses file-backed SQLite;
//! `--rotation-pg` runs only the drill on a disposable loopback PostgreSQL cluster.
//! Every restart uses a new host instance and store handle in one OS process.
//!
//! `--parity` runs the third test independently on SQLite and a disposable
//! loopback PostgreSQL cluster, using the same public HTTP lifecycle.

use std::{
    env, fs,
    path::{Path, PathBuf},
    time::Duration,
};

use camino::Utf8PathBuf;
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode, jwk::Jwk};
use ontoforge::cli::ServeArgs;
use ontoforge::serve::run_with_shutdown;
use ontoforge_auth::scope::{ScopeInputs, attr_types, compile_scope};
use ontoforge_schema::ir::{
    ObjectTypeName, Role, RoleBinding, RoleName, ScopeSet, Subject, TypeGrant,
};
use ontoforge_storage::import::{ImportTarget, import};
use ontoforge_storage::store::{BackendSettings, EditStore, StoreSettings};
use reqwest::{StatusCode, header};
use serde_json::json;
use sqlx::Row;

const CLIENT: &str = "synthetic-console-client";
const CODE: &str = "synthetic-code+&";
const SUBJECT: &str = "synthetic-subject-42";
/// A distinct principal that is seeded already-disabled. Using a separate
/// subject keeps the disabled `of_user` row inert across every active-principal
/// assertion: the row is written once at seed time and never intersects the
/// active flow, so its insertion order is irrelevant to the active oracle.
const DISABLED_SUBJECT: &str = "synthetic-subject-disabled";
const RETURN_PATH: &str = "/console";
const KEY_ID: &str = "login-kid";
const SECRET_FILE: &str = "activation-secret";
const PRE_LOGIN_COOKIE: &str = "__Host-of_login";
const SESSION_COOKIE: &str = "__Host-of_session";

/// Binding TTL configured for this fixture: 300s, deliberately distinct from
/// the 60s policy floor the composition fixture happened to coincide with, so
/// the `Max-Age` equality assertion proves provenance — the value on the wire
/// is the configured TTL, not a floor coincidence.
const PENDING_TTL_SECONDS: u64 = 300;

fn port(variable: &str) -> u16 {
    env::var(variable)
        .expect("run the console_login_production.py fixture")
        .parse::<u16>()
        .expect("fixture port must be numeric")
}

const SQLITE_STORE: &str = "kind = 'sqlite'\npath = 'edit.sqlite'";

fn fixture_config(
    discovery_port: u16,
    token_port: u16,
    jwks_port: u16,
    authorize_port: u16,
) -> String {
    fixture_config_with_store(
        discovery_port,
        token_port,
        jwks_port,
        authorize_port,
        SQLITE_STORE,
        (120, 900),
    )
}

fn fixture_config_with_store(
    discovery_port: u16,
    token_port: u16,
    jwks_port: u16,
    authorize_port: u16,
    store: &str,
    (idle, absolute): (i64, i64),
) -> String {
    let issuer = format!("https://127.0.0.1:{discovery_port}/tenant");
    let jwks_uri = format!("https://127.0.0.1:{jwks_port}/tenant/keys?rev=1");
    let token_origin = format!("https://127.0.0.1:{token_port}");
    let authorize_origin = format!("https://127.0.0.1:{authorize_port}");
    format!(
        r"
[query]
signing_key_file = 'query.key'
[store]
{store}
[auth.dev]
key_file = 'dev.key'

[[auth.oidc]]
issuer = '{issuer}'
jwks_uri = '{jwks_uri}'
algorithms = ['RS256']
audience = 'synthetic-api'
groups_claim = 'teams'

[auth.principal_attrs.dept]
claim = 'dept'
type = 'string'

[auth.principal_attrs.level]
claim = 'level'
type = 'integer'

[console]
issuer = '{issuer}'
client_id = '{CLIENT}'
client_secret_file = '{SECRET_FILE}'
client_auth_method = 'client_secret_post'
discovery_allowed_ips = ['127.0.0.1']
discovery_ca_file = 'discovery/ca.pem'
extra_endpoint_origins = ['{token_origin}', '{authorize_origin}']

[console.token_transport]
origin = '{token_origin}'
allowed_ips = ['127.0.0.1']
ca_file = 'token/ca.pem'

[console.jwks_transport]
allowed_ips = ['127.0.0.1']
ca_file = 'jwks/ca.pem'

[browser_request_proof]
origin = 'https://loopback-fixture.invalid'
csrf_key_file = 'csrf.raw'

[browser_session_policy]
epoch = 'b3h_activation_fixture'
idle_seconds = {idle}
absolute_seconds = {absolute}

[browser_session_keys]
active_key_id = 'current'
files = [{{ id = 'current', file = 'snapshot.key' }}]

[console.pending_login]
ttl_seconds = {PENDING_TTL_SECONDS}
capacity = 16
return_paths = ['/console']
"
    )
}

fn write_static_prerequisites(dir: &Path) {
    fs::write(dir.join("query.key"), [0xa5u8; 32]).expect("query key");
    fs::write(dir.join("dev.key"), [0x5au8; 32]).expect("dev key");
    fs::write(dir.join("snapshot.key"), [0x22u8; 32]).expect("snapshot key");
    fs::write(dir.join("csrf.raw"), [0x11u8; 32]).expect("csrf key");
}

fn publish_signing_material(directory: &Path) -> EncodingKey {
    let pem = fs::read(directory.join("login.key")).expect("temporary signing PEM");
    let encoding = EncodingKey::from_rsa_pem(&pem).expect("fixture RSA key");
    let mut jwk = Jwk::from_encoding_key(&encoding, Algorithm::RS256).expect("fixture public JWK");
    jwk.common.key_id = Some(KEY_ID.into());
    fs::write(
        directory.join("jwks.json"),
        json!({"keys": [jwk]}).to_string(),
    )
    .expect("write temporary public JWKS");
    encoding
}

/// Signs the synthetic identity bound to this attempt's nonce and stages the
/// exact token response the fixture listener will return. The subject is a
/// parameter so the disabled-principal step can present a distinct identity
/// while every active step keeps the shared `SUBJECT`.
fn write_token_response(
    directory: &Path,
    encoding: &EncodingKey,
    issuer: &str,
    nonce: &str,
    subject: &str,
) {
    let now = jsonwebtoken::get_current_timestamp();
    let claims = json!({
        "iss": issuer,
        "sub": subject,
        "aud": CLIENT,
        "nonce": nonce,
        "iat": now,
        "exp": now + 600,
        "teams": ["synthetic-operators", "synthetic-auditors"],
        "dept": "synthetic-dept",
        "level": 7
    });
    let mut header = Header::new(Algorithm::RS256);
    header.kid = Some(KEY_ID.into());
    let id_token = encode(&header, &claims, encoding).expect("sign synthetic ID token");
    let response = json!({
        "token_type": "Bearer",
        "access_token": "synthetic-access-not-a-credential",
        "id_token": id_token,
        "expires_in": 600
    })
    .to_string();
    fs::write(directory.join("token_response.json"), &response)
        .expect("write temporary token response");
}

// ---------------------------------------------------------------------------
// Wire-shape helpers, ported from the composition fixture — accepted
// duplication: the server crate's test helpers are not importable here.
// ---------------------------------------------------------------------------

/// Parses the Location header of a login redirect, extracting state and nonce.
/// Asserts the redirect targets the discovered synthetic authorization
/// endpoint exactly: host, port and path before any parameter check.
fn parse_authorization_location(location: &str, authorize_port: u16) -> (String, String) {
    let url = reqwest::Url::parse(location).expect("valid authorization URL");
    assert!(
        url.scheme() == "https"
            && url.host_str() == Some("127.0.0.1")
            && url.port() == Some(authorize_port)
            && url.path() == "/tenant/authorize",
        "authorization redirect must target the synthetic endpoint"
    );
    let params: std::collections::HashMap<_, _> = url.query_pairs().collect();
    assert!(
        params["response_type"] == "code",
        "authorization response type"
    );
    assert!(params["client_id"] == CLIENT, "authorization client ID");
    assert!(
        params["redirect_uri"] == "https://loopback-fixture.invalid/api/auth/callback",
        "authorization callback target"
    );
    assert!(params["scope"] == "openid", "authorization scope");
    assert!(
        params["code_challenge_method"] == "S256",
        "authorization PKCE method"
    );
    (params["state"].to_string(), params["nonce"].to_string())
}

/// Extracts the value of a Set-Cookie header for the given cookie name.
fn parse_set_cookie(headers: &reqwest::header::HeaderMap, name: &str) -> String {
    for value in headers.get_all(header::SET_COOKIE) {
        let text = value.to_str().expect("set-cookie is ascii");
        if let Some((n, rest)) = text.split_once('=')
            && n == name
        {
            return rest
                .split(';')
                .next()
                .expect("cookie value present")
                .to_owned();
        }
    }
    panic!("missing set-cookie for {name}");
}

/// Assert one Set-Cookie and the complete attribute set, independent of order.
/// The session cookie has no Expires or Max-Age; only the login binding has TTL.
fn assert_host_cookie_shape(
    headers: &reqwest::header::HeaderMap,
    name: &str,
    max_age: Option<u64>,
) {
    let all_cookies = headers.get_all(header::SET_COOKIE);
    let mut cookies = all_cookies.iter();
    let text = cookies
        .next()
        .expect("one Set-Cookie required")
        .to_str()
        .expect("set-cookie is ascii");
    assert!(cookies.next().is_none(), "{name}: extra Set-Cookie");

    let mut parts = text.split(';');
    assert!(
        parts
            .next()
            .and_then(|pair| pair.split_once('='))
            .is_some_and(|(key, value)| key == name && !value.is_empty()),
        "{name}: expected a nonempty cookie value"
    );
    let attrs: Vec<_> = parts.map(str::trim).collect();
    let required = ["Secure", "HttpOnly", "SameSite=Lax", "Path=/"];
    assert!(
        attrs.len() == required.len() + usize::from(max_age.is_some())
            && required.iter().all(|attr| attrs.contains(attr))
            && max_age.is_none_or(|seconds| attrs.contains(&format!("Max-Age={seconds}").as_str())),
        "{name}: unexpected Set-Cookie attributes"
    );
}

/// Asserts zero `Set-Cookie` headers of any name — rejection paths must never
/// mutate browser cookies (decision A).
fn assert_no_set_cookie(headers: &reqwest::header::HeaderMap, context: &str) {
    assert!(
        headers.get(header::SET_COOKIE).is_none(),
        "{context}: rejection must carry zero Set-Cookie headers of any name"
    );
}

/// Asserts no `Set-Cookie` header targets the given cookie name.
fn assert_no_cookie_named(headers: &reqwest::header::HeaderMap, name: &str, context: &str) {
    for value in headers.get_all(header::SET_COOKIE) {
        let text = value.to_str().expect("set-cookie is ascii");
        assert!(
            !text.starts_with(&format!("{name}=")),
            "{context}: response must not carry any Set-Cookie for {name}"
        );
    }
}

fn assert_no_store(headers: &reqwest::header::HeaderMap, context: &str) {
    let cc = headers
        .get(header::CACHE_CONTROL)
        .unwrap_or_else(|| panic!("{context}: cache-control present"))
        .to_str()
        .expect("cache-control ascii");
    assert!(cc == "no-store", "{context}: cache-control is no-store");
}

/// Test-only model of a browser cookie jar, reduced to the binding cookie.
/// Applying a `Set-Cookie` for the binding name overwrites the stored value;
/// applying any other cookie leaves it intact. Never a claim of real browser
/// cookie semantics — the decision-A measurement depends on this model.
#[derive(Default)]
struct ModeledJar {
    binding: Option<String>,
}

impl ModeledJar {
    fn apply_set_cookies(&mut self, headers: &reqwest::header::HeaderMap) -> usize {
        let mut binding_writes = 0;
        for value in headers.get_all(header::SET_COOKIE) {
            let text = value.to_str().expect("set-cookie is ascii");
            if let Some((name, rest)) = text.split_once('=')
                && name == PRE_LOGIN_COOKIE
            {
                binding_writes += 1;
                let cookie_value = rest.split(';').next().expect("cookie value present");
                if cookie_value.is_empty() {
                    self.binding = None;
                } else {
                    self.binding = Some(cookie_value.to_owned());
                }
            }
        }
        binding_writes
    }

    fn binding(&self) -> Option<&str> {
        self.binding.as_deref()
    }
}

/// Percent-encodes a value for embedding in a URI query string; `+` is itself
/// percent-encoded so it round-trips as data, matching the strict production
/// extraction that rejects raw `+`.
fn percent_encode(value: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(value.len() * 2);
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(char::from(byte));
            }
            b => {
                out.push('%');
                out.push(char::from(HEX[usize::from(b >> 4)]));
                out.push(char::from(HEX[usize::from(b & 0x0f)]));
            }
        }
    }
    out
}

/// Counts durable browser session rows in the fixture's temporary store.
async fn count_session_rows(directory: &Path) -> i64 {
    let pool = sqlx::SqlitePool::connect_with(ontoforge_storage::store::sqlite_connect_options(
        &Utf8PathBuf::from_path_buf(directory.join("edit.sqlite")).expect("UTF-8 path"),
    ))
    .await
    .expect("open inspection pool");
    let row = sqlx::query("SELECT COUNT(*) AS n FROM of_browser_session")
        .fetch_one(&pool)
        .await
        .expect("count session rows");
    let n: i64 = row.get("n");
    pool.close().await;
    n
}

fn sqlite_settings(path: &Path) -> StoreSettings {
    StoreSettings {
        backend: BackendSettings::Sqlite {
            path: Utf8PathBuf::from_path_buf(path.to_path_buf()).expect("UTF-8 path"),
        },
        lock_timeout: Duration::from_secs(3),
        probe_timeout: Duration::from_secs(3),
        trino_catalog: None,
    }
}

const AVIATION: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/ontologies/aviation"
);

/// Seeds the fixture store with the aviation ontology so the host's startup
/// drift monitor sees a real active definition — an empty store fails
/// initialization. Seed runs to completion before the host binds, exactly the
/// ordering the startup tests use.
async fn seed_aviation(settings: StoreSettings) {
    let store = EditStore::open(settings)
        .await
        .expect("open fixture store for seeding");
    let ontology = ontoforge_schema::load_dir(camino::Utf8Path::new(AVIATION))
        .ontology
        .expect("aviation ontology loads");
    ontoforge_storage::reload::reload(
        &store,
        &ontology,
        &ontoforge_storage::reload::ReloadOptions::default(),
    )
    .await
    .expect("seed aviation ontology");
    store
        .read_audit()
        .shutdown()
        .await
        .expect("seed audit shutdown");
}

/// Seeds the already-disabled principal row the D-01 step relies on. The row
/// is written once, before the host binds, with a non-null `disabled_at`; the
/// `of_user` timestamps use the store's `YYYY-MM-DDTHH:MM:SS.fffZ` UTC shape.
/// `last_login_at`/`created_at` are fixed frozen values so the step can later
/// assert the denial performs zero bookkeeping mutation (byte-identical row).
/// The distinct `DISABLED_SUBJECT` keeps this row inert across every
/// active-principal assertion, so writing it at seed time is order-safe.
async fn seed_disabled_user(directory: &Path, issuer: &str) {
    let principal_id = format!("{issuer}|{DISABLED_SUBJECT}");
    let pool = sqlx::SqlitePool::connect_with(ontoforge_storage::store::sqlite_connect_options(
        &Utf8PathBuf::from_path_buf(directory.join("edit.sqlite")).expect("UTF-8 path"),
    ))
    .await
    .expect("open disabled-seed pool");
    sqlx::query(
        "INSERT INTO of_user (principal_id, issuer, subject, created_at, last_login_at, disabled_at) VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(&principal_id)
    .bind(issuer)
    .bind(DISABLED_SUBJECT)
    .bind("2024-01-01T00:00:00.000Z")
    .bind("2024-01-01T00:00:00.000Z")
    .bind("2024-06-01T00:00:00.000Z")
    .execute(&pool)
    .await
    .expect("insert disabled of_user row");
    pool.close().await;
}

/// Reads the `of_user` row for the disabled principal as raw TEXT cells, so the
/// denial step can assert byte-identical preservation (zero bookkeeping
/// mutation) rather than relying on column-level semantic comparison.
async fn disabled_user_row(directory: &Path, issuer: &str) -> Option<(String, String, String)> {
    let principal_id = format!("{issuer}|{DISABLED_SUBJECT}");
    let pool = sqlx::SqlitePool::connect_with(ontoforge_storage::store::sqlite_connect_options(
        &Utf8PathBuf::from_path_buf(directory.join("edit.sqlite")).expect("UTF-8 path"),
    ))
    .await
    .expect("open inspection pool");
    let row = sqlx::query(
        "SELECT created_at, last_login_at, disabled_at FROM of_user WHERE principal_id = ?",
    )
    .bind(&principal_id)
    .fetch_optional(&pool)
    .await
    .expect("read disabled of_user row");
    let out = row.map(|r| {
        (
            r.get::<String, _>(0),
            r.get::<String, _>(1),
            r.get::<String, _>(2),
        )
    });
    pool.close().await;
    out
}

/// Starts the real serve/ServerHost path against the fixture configuration
/// and waits for listener readiness. Mirrors the startup-test harness idiom.
/// When `config_text` is `None` the already-written `server.toml` is reused
/// verbatim — the rotation drill rewrites the file between restarts and must
/// not have the rewrite clobbered by a re-emission.
async fn start_production_host(
    config_text: &str,
    directory: &Path,
) -> (
    reqwest::Client,
    tokio::sync::oneshot::Sender<()>,
    tokio::task::JoinHandle<u8>,
    String,
) {
    let config_path = directory.join("server.toml");
    if config_text.is_empty() {
        assert!(
            config_path.exists(),
            "empty config text means reuse — server.toml must already exist"
        );
    } else {
        fs::write(&config_path, config_text).expect("write server config");
    }
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("reserve loopback");
    let bind = listener.local_addr().expect("reserved addr");
    drop(listener);
    let args = ServeArgs {
        server_config: Some(Utf8PathBuf::from_path_buf(config_path).expect("UTF-8 path")),
        bind,
        dev: false,
        export_openapi: None,
    };
    let (stop, rx) = tokio::sync::oneshot::channel::<()>();
    let task = tokio::spawn(async move {
        run_with_shutdown(&args, async move {
            let _ = rx.await;
        })
        .await
    });
    let ready = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if tokio::net::TcpStream::connect(bind).await.is_ok() {
                return true;
            }
            if task.is_finished() {
                return false;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap_or(false);
    assert!(ready, "production host must reach a listening state");
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("reqwest client");
    (client, stop, task, format!("http://{bind}"))
}

async fn stop_production_host(
    stop: tokio::sync::oneshot::Sender<()>,
    task: tokio::task::JoinHandle<u8>,
) {
    stop.send(()).expect("send shutdown");
    let exit = tokio::time::timeout(Duration::from_secs(15), task)
        .await
        .expect("bounded serve join")
        .expect("serve task join");
    assert_eq!(exit, 0, "clean shutdown exit");
}

// ---------------------------------------------------------------------------
// The activation matrix.
// ---------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "manual loopback TLS: run console_login_production.py"]
#[expect(
    clippy::too_many_lines,
    reason = "the single end-to-end activation keeps its linear HTTP step sequence in one scope, mirroring the composition fixture style"
)]
async fn production_activation_flow() {
    let discovery_port = port("ONTOFORGE_LOGIN_FIXTURE_DISCOVERY_PORT");
    let token_port = port("ONTOFORGE_LOGIN_FIXTURE_TOKEN_PORT");
    let jwks_port = port("ONTOFORGE_LOGIN_FIXTURE_JWKS_PORT");
    let authorize_port = port("ONTOFORGE_LOGIN_FIXTURE_AUTHORIZE_PORT");
    assert!(
        [discovery_port, jwks_port, authorize_port]
            .iter()
            .all(|&p| p != 0 && p != token_port),
        "fixture ports must be nonzero and distinct"
    );
    let directory = PathBuf::from(
        env::var_os("ONTOFORGE_LOGIN_FIXTURE_DIR")
            .expect("fixture must pass a temporary directory"),
    );
    let issuer = format!("https://127.0.0.1:{discovery_port}/tenant");
    let encoding = publish_signing_material(&directory);
    write_static_prerequisites(&directory);
    seed_aviation(sqlite_settings(&directory.join("edit.sqlite"))).await;
    // Seed the disabled principal once, before the host binds. Its distinct
    // subject never intersects the active flow, so insertion order is inert.
    // Capture the frozen bookkeeping row for the later byte-identical
    // no-mutation assertion.
    seed_disabled_user(&directory, &issuer).await;
    let disabled_row_before = disabled_user_row(&directory, &issuer)
        .await
        .expect("seeded disabled row present");

    // Step 0 — deferred-resolution precondition: the secret file must NOT
    // exist when the host starts. Startup succeeding with the file absent is
    // the hard proof of deferral (no resolution at startup).
    let secret_path = directory.join(SECRET_FILE);
    assert!(
        !secret_path.exists(),
        "the secret file must be absent before startup — deferred resolution"
    );

    let config_text = fixture_config(discovery_port, token_port, jwks_port, authorize_port);
    let (client, stop, task, base) = start_production_host(&config_text, &directory).await;
    assert!(
        !secret_path.exists(),
        "startup performed zero secret resolution — the file is still absent"
    );

    // Readiness on the real listener.
    let health = client
        .get(format!("{base}/health"))
        .send()
        .await
        .expect("health request");
    assert_eq!(health.status(), StatusCode::OK);

    let mut jar = ModeledJar::default();
    let encoded_code = percent_encode(CODE);

    // -- Step 1: login start on the production router (X-01 exact). ---------
    let login_resp = client
        .get(format!(
            "{base}/api/auth/login?return={}",
            percent_encode(RETURN_PATH)
        ))
        .send()
        .await
        .expect("login request");
    assert_eq!(login_resp.status(), StatusCode::FOUND);
    let location = login_resp
        .headers()
        .get(header::LOCATION)
        .expect("login redirect location")
        .to_str()
        .expect("location ascii")
        .to_owned();
    assert_no_store(login_resp.headers(), "login start");
    assert_host_cookie_shape(
        login_resp.headers(),
        PRE_LOGIN_COOKIE,
        Some(PENDING_TTL_SECONDS),
    );
    assert_eq!(
        jar.apply_set_cookies(login_resp.headers()),
        1,
        "login start writes the binding exactly once"
    );
    let binding = jar
        .binding()
        .expect("jar holds the login binding")
        .to_owned();
    let (state, nonce) = parse_authorization_location(&location, authorize_port);
    write_token_response(&directory, &encoding, &issuer, &nonce, SUBJECT);

    // -- Step 2: login negatives on the production extraction surface. ------
    // E-11 malformed extraction: duplicate return keys.
    let malformed_login = client
        .get(format!("{base}/api/auth/login?return=/a&return=/b"))
        .send()
        .await
        .expect("malformed login request");
    assert_eq!(malformed_login.status(), StatusCode::BAD_REQUEST);
    assert_no_store(malformed_login.headers(), "malformed login");
    assert_no_set_cookie(malformed_login.headers(), "malformed login");
    let body = malformed_login.text().await.expect("malformed login body");
    assert_eq!(body, r#"{"code":"INVALID_REQUEST"}"#);

    // E-06: out-of-allowlist return.
    let evil_return = client
        .get(format!(
            "{base}/api/auth/login?return={}",
            percent_encode("https://evil.example")
        ))
        .send()
        .await
        .expect("out-of-allowlist login request");
    assert_eq!(evil_return.status(), StatusCode::BAD_REQUEST);
    assert_no_store(evil_return.headers(), "out-of-allowlist login");
    assert_no_set_cookie(evil_return.headers(), "out-of-allowlist login");
    let body = evil_return.text().await.expect("out-of-allowlist body");
    assert_eq!(body, r#"{"code":"INVALID_RETURN_URL"}"#);

    // -- Step 3: wrong browser — correct state, wrong binding. --------------
    assert_eq!(binding.len(), 64);
    let different_digit = if binding.starts_with('0') { '1' } else { '0' };
    let wrong_binding = format!("{different_digit}{}", &binding[1..]);
    let wrong_browser = client
        .get(format!(
            "{base}/api/auth/callback?code={encoded_code}&state={state}"
        ))
        .header(
            header::COOKIE,
            format!("{PRE_LOGIN_COOKIE}={wrong_binding}"),
        )
        .send()
        .await
        .expect("wrong browser callback");
    assert_eq!(wrong_browser.status(), StatusCode::BAD_REQUEST);
    assert_no_store(wrong_browser.headers(), "wrong-browser rejection");
    assert_no_set_cookie(wrong_browser.headers(), "wrong-browser rejection");
    let wrong_body = wrong_browser.text().await.expect("wrong browser body");
    assert_eq!(wrong_body, r#"{"code":"LOGIN_FAILED"}"#);
    assert_eq!(
        count_session_rows(&directory).await,
        0,
        "rejected callback must not add a session row"
    );
    // Deferred-resolution hard proof: the wrong-binding rejection ran with the
    // secret file still absent — zero resolution on rejection.
    assert!(
        !secret_path.exists(),
        "wrong-browser rejection performs zero secret resolution"
    );

    // The file-backed deferred-resolution window opens here: write the secret
    // ONLY now, so the correct callback's consumption is the first moment any
    // resolution can succeed. Extraction-failure and wrong-binding callbacks
    // above already produced their cluster shapes with the file absent.
    fs::write(&secret_path, "synthetic-secret&=+").expect("write deferred secret");

    // -- Step 4: correct callback (X-02/X-06 exact). -------------------------
    let correct = client
        .get(format!(
            "{base}/api/auth/callback?code={encoded_code}&state={state}"
        ))
        .header(
            header::COOKIE,
            format!("{PRE_LOGIN_COOKIE}={}", jar.binding().expect("jar binding")),
        )
        .send()
        .await
        .expect("correct browser callback");
    assert_eq!(correct.status(), StatusCode::FOUND);
    let return_location = correct
        .headers()
        .get(header::LOCATION)
        .expect("callback redirect location")
        .to_str()
        .expect("location ascii");
    assert_eq!(return_location, RETURN_PATH);
    assert_no_store(correct.headers(), "correct callback");
    assert_eq!(
        count_session_rows(&directory).await,
        1,
        "successful callback must persist exactly one session row"
    );

    // -- Step 5 (decision A overlap): a newer login start installs B2. -------
    let login_resp2 = client
        .get(format!(
            "{base}/api/auth/login?return={}",
            percent_encode(RETURN_PATH)
        ))
        .send()
        .await
        .expect("second login request");
    assert_eq!(login_resp2.status(), StatusCode::FOUND);
    assert_host_cookie_shape(
        login_resp2.headers(),
        PRE_LOGIN_COOKIE,
        Some(PENDING_TTL_SECONDS),
    );
    assert_eq!(
        jar.apply_set_cookies(login_resp2.headers()),
        1,
        "second login start writes the binding exactly once"
    );
    let binding2 = jar
        .binding()
        .expect("jar holds the newer binding")
        .to_owned();
    assert_ne!(binding, binding2, "each login start issues a fresh binding");
    let location2 = login_resp2
        .headers()
        .get(header::LOCATION)
        .expect("second login redirect location")
        .to_str()
        .expect("location ascii")
        .to_owned();
    let (state2, nonce2) = parse_authorization_location(&location2, authorize_port);
    write_token_response(&directory, &encoding, &issuer, &nonce2, SUBJECT);

    // Now apply the retained first-callback response: the jar must still hold
    // B2 (the response carries zero binding writes), and exactly one
    // Set-Cookie of the session name with no Max-Age.
    assert_host_cookie_shape(correct.headers(), SESSION_COOKIE, None);
    let callback_cookies: Vec<_> = correct
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .collect();
    assert_eq!(
        callback_cookies.len(),
        1,
        "callback success must carry exactly one Set-Cookie"
    );
    assert_no_cookie_named(correct.headers(), PRE_LOGIN_COOKIE, "callback success");
    assert_eq!(
        jar.apply_set_cookies(correct.headers()),
        0,
        "the late callback response must not write the binding at all"
    );
    assert_eq!(
        jar.binding(),
        Some(binding2.as_str()),
        "the modeled jar still holds B2 after the late callback response is applied"
    );
    let session_cookie = parse_set_cookie(correct.headers(), SESSION_COOKIE);
    drop(correct);

    // -- Step 6: replay of the consumed attempt, both presentations, byte-identical.
    let mut replay_bodies = Vec::new();
    for presented in [&binding2, &binding] {
        let replay = client
            .get(format!(
                "{base}/api/auth/callback?code={encoded_code}&state={state}"
            ))
            .header(header::COOKIE, format!("{PRE_LOGIN_COOKIE}={presented}"))
            .send()
            .await
            .expect("replay callback");
        assert_eq!(replay.status(), StatusCode::BAD_REQUEST);
        assert_no_store(replay.headers(), "replay rejection");
        assert_no_set_cookie(replay.headers(), "replay rejection");
        replay_bodies.push(replay.text().await.expect("replay body"));
        assert_eq!(
            count_session_rows(&directory).await,
            1,
            "replayed callback must not add a session row"
        );
    }
    assert_eq!(
        replay_bodies[0], replay_bodies[1],
        "replays are byte-identical across binding presentations"
    );
    assert_eq!(replay_bodies[0], r#"{"code":"LOGIN_FAILED"}"#);

    // -- Step 7: byte-indistinguishable rejection cluster at production level.
    // Four distinct inputs, one wire shape (already offline-proven; one pass here).
    let mut cluster_bodies = Vec::new();
    // (a) malformed extraction: duplicate code keys.
    let malformed_cb = client
        .get(format!(
            "{base}/api/auth/callback?state={state}&code=a&code=b"
        ))
        .header(header::COOKIE, format!("{PRE_LOGIN_COOKIE}={binding2}"))
        .send()
        .await
        .expect("malformed callback");
    assert_eq!(malformed_cb.status(), StatusCode::BAD_REQUEST);
    cluster_bodies.push(malformed_cb.text().await.expect("malformed cb body"));
    // (b) unknown state.
    let unknown = client
        .get(format!(
            "{base}/api/auth/callback?code={encoded_code}&state={}",
            "f".repeat(64)
        ))
        .header(header::COOKIE, format!("{PRE_LOGIN_COOKIE}={binding2}"))
        .send()
        .await
        .expect("unknown-state callback");
    assert_eq!(unknown.status(), StatusCode::BAD_REQUEST);
    cluster_bodies.push(unknown.text().await.expect("unknown body"));
    // (c) correct state, wrong binding (state2 staged, wrong binding).
    let wrong_digit2 = if binding2.starts_with('0') { '1' } else { '0' };
    let wrong_binding2 = format!("{wrong_digit2}{}", &binding2[1..]);
    let wrong2 = client
        .get(format!(
            "{base}/api/auth/callback?code={encoded_code}&state={state2}"
        ))
        .header(
            header::COOKIE,
            format!("{PRE_LOGIN_COOKIE}={wrong_binding2}"),
        )
        .send()
        .await
        .expect("wrong-binding callback");
    assert_eq!(wrong2.status(), StatusCode::BAD_REQUEST);
    cluster_bodies.push(wrong2.text().await.expect("wrong2 body"));
    // (d) replay (reuse of a consumed state, from step 6).
    cluster_bodies.push(replay_bodies[0].clone());
    assert!(
        cluster_bodies.windows(2).all(|pair| pair[0] == pair[1]),
        "four distinct inputs produce byte-identical bodies at production level"
    );
    assert!(
        cluster_bodies
            .iter()
            .all(|body| body == r#"{"code":"LOGIN_FAILED"}"#),
        "the cluster body is the static LOGIN_FAILED envelope"
    );

    // -- Step 8: downstream verification failure (E-10 joins the cluster). ---
    let login_resp3 = client
        .get(format!(
            "{base}/api/auth/login?return={}",
            percent_encode(RETURN_PATH)
        ))
        .send()
        .await
        .expect("third login request");
    assert_eq!(login_resp3.status(), StatusCode::FOUND);
    assert_eq!(
        jar.apply_set_cookies(login_resp3.headers()),
        1,
        "third login start writes the binding exactly once"
    );
    let location3 = login_resp3
        .headers()
        .get(header::LOCATION)
        .expect("third login redirect location")
        .to_str()
        .expect("location ascii")
        .to_owned();
    let (state3, _nonce3) = parse_authorization_location(&location3, authorize_port);
    // Sign for a nonce that is not this attempt's: verification must fail
    // downstream of consumption and of the token exchange.
    write_token_response(
        &directory,
        &encoding,
        &issuer,
        "not-the-attempt-nonce",
        SUBJECT,
    );
    let downstream = client
        .get(format!(
            "{base}/api/auth/callback?code={encoded_code}&state={state3}"
        ))
        .header(
            header::COOKIE,
            format!("{PRE_LOGIN_COOKIE}={}", jar.binding().expect("jar binding")),
        )
        .send()
        .await
        .expect("downstream-failure callback");
    assert_eq!(
        downstream.status(),
        StatusCode::BAD_REQUEST,
        "E-10: verification failure joins the rejection cluster"
    );
    assert_no_store(downstream.headers(), "downstream failure");
    assert_no_set_cookie(downstream.headers(), "downstream failure");
    let downstream_body = downstream.text().await.expect("downstream body");
    assert_eq!(downstream_body, r#"{"code":"LOGIN_FAILED"}"#);
    assert_eq!(
        count_session_rows(&directory).await,
        1,
        "downstream verification failure must not add a session row"
    );

    // -- Step 9: file-backed deferred-resolution freshness proof. ------------
    // The second legitimate attempt (state2/binding2) is still live. Delete
    // the secret file: the consumption now fails resolution inside the
    // consumption window — E-08 — proving resolution is per-consumption and
    // fresh (no caching of the earlier file contents). The callback presents
    // binding2 explicitly — NOT the jar's current binding: step 8's login
    // start overwrote the jar with B3, but state2 remains bound to B2.
    fs::remove_file(&secret_path).expect("delete deferred secret");
    let unresolved = client
        .get(format!(
            "{base}/api/auth/callback?code={encoded_code}&state={state2}"
        ))
        .header(header::COOKIE, format!("{PRE_LOGIN_COOKIE}={binding2}"))
        .send()
        .await
        .expect("unresolved callback");
    assert_eq!(
        unresolved.status(),
        StatusCode::SERVICE_UNAVAILABLE,
        "E-08: credential resolution failure is the infrastructure bucket"
    );
    assert_no_store(unresolved.headers(), "unavailable callback");
    assert_no_set_cookie(unresolved.headers(), "unavailable callback");
    let unavailable_body = unresolved.text().await.expect("unavailable body");
    assert_eq!(unavailable_body, r#"{"code":"LOGIN_UNAVAILABLE"}"#);
    assert_eq!(
        count_session_rows(&directory).await,
        1,
        "unresolved callback consumes the attempt but issues no session row"
    );

    // Restore the file so step 10's second legitimate login completes — the
    // freshness proof in the positive direction: per-consumption resolution
    // picks the file back up without restart.
    fs::write(&secret_path, "synthetic-secret&=+").expect("restore deferred secret");

    // -- Step 10: second legitimate login completes; flow-issued cookie rows.
    // NOTE: state2 was consumed by the step-9 attempt (consumption precedes
    // resolution). A fresh login start installs binding4/state4 for the
    // positive completion and the protected-route evidence rows.
    let login_resp4 = client
        .get(format!(
            "{base}/api/auth/login?return={}",
            percent_encode(RETURN_PATH)
        ))
        .send()
        .await
        .expect("fourth login request");
    assert_eq!(login_resp4.status(), StatusCode::FOUND);
    assert_eq!(
        jar.apply_set_cookies(login_resp4.headers()),
        1,
        "fourth login start writes the binding exactly once"
    );
    let location4 = login_resp4
        .headers()
        .get(header::LOCATION)
        .expect("fourth login redirect location")
        .to_str()
        .expect("location ascii")
        .to_owned();
    let (state4, nonce4) = parse_authorization_location(&location4, authorize_port);
    write_token_response(&directory, &encoding, &issuer, &nonce4, SUBJECT);
    let correct2 = client
        .get(format!(
            "{base}/api/auth/callback?code={encoded_code}&state={state4}"
        ))
        .header(
            header::COOKIE,
            format!("{PRE_LOGIN_COOKIE}={}", jar.binding().expect("jar binding")),
        )
        .send()
        .await
        .expect("second correct browser callback");
    assert_eq!(correct2.status(), StatusCode::FOUND);
    let return_location2 = correct2
        .headers()
        .get(header::LOCATION)
        .expect("second callback redirect location")
        .to_str()
        .expect("location ascii");
    assert_eq!(return_location2, RETURN_PATH);
    assert_host_cookie_shape(correct2.headers(), SESSION_COOKIE, None);
    assert_no_cookie_named(
        correct2.headers(),
        PRE_LOGIN_COOKIE,
        "second callback success",
    );
    let session_cookie2 = parse_set_cookie(correct2.headers(), SESSION_COOKIE);
    assert_ne!(
        session_cookie, session_cookie2,
        "each successful login issues a distinct session"
    );
    assert_eq!(
        count_session_rows(&directory).await,
        2,
        "the second legitimate callback must persist exactly one more session row"
    );

    // -- Step 11 (M-16 on the real host): the FLOW-ISSUED session cookie
    // authenticates a protected route — the single most valuable row of the
    // slice: not a store-issued cookie planted beneath the host, but the
    // cookie this very flow just emitted through the production callback.
    // The seeded aviation ontology is absent here (no object rows), so the
    // authenticated business shape is the fail-closed not-found — what M-16
    // locks is the negative space: never 401, never the UNAUTHENTICATED
    // envelope.
    let protected = client
        .get(format!("{base}/api/objects/Airport/BER"))
        .header(
            header::COOKIE,
            format!("{SESSION_COOKIE}={session_cookie2}"),
        )
        .send()
        .await
        .expect("protected route with flow-issued cookie");
    assert_ne!(
        protected.status(),
        StatusCode::UNAUTHORIZED,
        "flow-issued cookie authenticates — never 401"
    );
    assert_ne!(
        protected.status(),
        StatusCode::FORBIDDEN,
        "flow-issued cookie is never the authorization rejection on this route"
    );
    let protected_body = protected.text().await.expect("protected body");
    assert!(
        !protected_body.contains("UNAUTHENTICATED"),
        "no unauthenticated envelope for the flow-issued cookie"
    );

    // -- Step 12 (MCP gate, owner-locked): the flow-issued session cookie on
    // /mcp fails closed as unauthenticated — the cookie leg is not an MCP
    // credential.
    let mcp = client
        .get(format!("{base}/mcp"))
        .header(
            header::COOKIE,
            format!("{SESSION_COOKIE}={session_cookie2}"),
        )
        .send()
        .await
        .expect("mcp with flow-issued cookie");
    assert_eq!(
        mcp.status(),
        StatusCode::UNAUTHORIZED,
        "MCP gate: the session cookie is not an MCP credential"
    );
    let mcp_body = mcp.text().await.expect("mcp body");
    assert!(
        mcp_body.contains("UNAUTHENTICATED"),
        "the MCP rejection is the unauthenticated envelope"
    );

    // -- Step 13: IdP denial on the real host (F-01/E-03). -------------------
    let login_resp5 = client
        .get(format!(
            "{base}/api/auth/login?return={}",
            percent_encode(RETURN_PATH)
        ))
        .send()
        .await
        .expect("fifth login request");
    assert_eq!(login_resp5.status(), StatusCode::FOUND);
    assert_eq!(
        jar.apply_set_cookies(login_resp5.headers()),
        1,
        "fifth login start writes the binding exactly once"
    );
    let location5 = login_resp5
        .headers()
        .get(header::LOCATION)
        .expect("fifth login redirect location")
        .to_str()
        .expect("location ascii")
        .to_owned();
    let (state5, _nonce5) = parse_authorization_location(&location5, authorize_port);
    let denied = client
        .get(format!(
            "{base}/api/auth/callback?error=access_denied&state={state5}"
        ))
        .header(
            header::COOKIE,
            format!("{PRE_LOGIN_COOKIE}={}", jar.binding().expect("jar binding")),
        )
        .send()
        .await
        .expect("denied callback");
    assert_eq!(
        denied.status(),
        StatusCode::FORBIDDEN,
        "E-03: post-validation IdP denial is 403 LOGIN_DENIED"
    );
    assert_no_store(denied.headers(), "denied callback");
    assert_no_set_cookie(denied.headers(), "denied callback");
    let denied_body = denied.text().await.expect("denied body");
    assert_eq!(denied_body, r#"{"code":"LOGIN_DENIED"}"#);
    assert_eq!(
        count_session_rows(&directory).await,
        2,
        "denial issues no session row"
    );
    // The denial consumed the attempt: replaying lands in the cluster.
    let denied_replay = client
        .get(format!(
            "{base}/api/auth/callback?error=access_denied&state={state5}"
        ))
        .header(
            header::COOKIE,
            format!("{PRE_LOGIN_COOKIE}={}", jar.binding().expect("jar binding")),
        )
        .send()
        .await
        .expect("denied replay callback");
    assert_eq!(
        denied_replay.status(),
        StatusCode::BAD_REQUEST,
        "replayed denial state joins the cluster — single-use hygiene holds"
    );

    // -- Step 14 (D-01 point 2): a disabled principal completing a legitimate
    // OIDC flow is refused at session issuance — 403 LOGIN_DENIED, zero
    // Set-Cookie of any kind, zero new session rows, zero bookkeeping mutation.
    // The identity is genuinely validated (discovery cached, token exchanged,
    // JWKS-verified): the denial happens ONLY at issuance, downstream of the
    // full valid validation — never an authentication failure. The distinct
    // DISABLED_SUBJECT carries a pre-committed non-null disabled_at row.
    let login_resp6 = client
        .get(format!(
            "{base}/api/auth/login?return={}",
            percent_encode(RETURN_PATH)
        ))
        .send()
        .await
        .expect("sixth login request");
    assert_eq!(login_resp6.status(), StatusCode::FOUND);
    assert_eq!(
        jar.apply_set_cookies(login_resp6.headers()),
        1,
        "sixth login start writes the binding exactly once"
    );
    let location6 = login_resp6
        .headers()
        .get(header::LOCATION)
        .expect("sixth login redirect location")
        .to_str()
        .expect("location ascii")
        .to_owned();
    let (state6, nonce6) = parse_authorization_location(&location6, authorize_port);
    write_token_response(&directory, &encoding, &issuer, &nonce6, DISABLED_SUBJECT);
    let disabled = client
        .get(format!(
            "{base}/api/auth/callback?code={encoded_code}&state={state6}"
        ))
        .header(
            header::COOKIE,
            format!("{PRE_LOGIN_COOKIE}={}", jar.binding().expect("jar binding")),
        )
        .send()
        .await
        .expect("disabled-principal callback");
    assert_eq!(
        disabled.status(),
        StatusCode::FORBIDDEN,
        "D-01 point 2: a disabled principal is refused at issuance with 403 LOGIN_DENIED"
    );
    assert_no_store(disabled.headers(), "disabled-principal denial");
    assert_no_set_cookie(disabled.headers(), "disabled-principal denial");
    let disabled_body = disabled.text().await.expect("disabled denial body");
    assert_eq!(disabled_body, r#"{"code":"LOGIN_DENIED"}"#);
    assert_eq!(
        count_session_rows(&directory).await,
        2,
        "the disabled denial issues no session row (still exactly the two active rows)"
    );
    // Zero bookkeeping mutation: the seeded disabled row must be byte-identical
    // to its frozen pre-login state — no last_login_at refresh, no created_at or
    // disabled_at drift. This is the owner's locked "no bookkeeping change for
    // the disabled principal" point, proven by cell comparison, not inference.
    let disabled_row_after = disabled_user_row(&directory, &issuer)
        .await
        .expect("disabled row still present");
    assert_eq!(
        disabled_row_after, disabled_row_before,
        "the disabled denial performs zero bookkeeping mutation — row byte-identical"
    );

    // Clean shutdown; provider connection counts are asserted by the driver.
    drop(client);
    stop_production_host(stop, task).await;
    // The fixture store is inspected read-only above; close its audit drain
    // through a final open to confirm the file is intact (the host owned the
    // live store throughout; counting used independent pools).
    let store = EditStore::open(sqlite_settings(&directory.join("edit.sqlite")))
        .await
        .expect("reopen fixture store");
    store.read_audit().shutdown().await.expect("audit shutdown");
    println!(
        "verification: login_302=6 wrong_browser_400=1 correct_302=2 replay_400=2 downstream_400=1 unavailable_503=1 denied_403=1 flow_cookie_auth=1 mcp_gate_401=1 disabled_403=1"
    );
}

// ---------------------------------------------------------------------------
// P-11 real-callback rotation drill.
// ---------------------------------------------------------------------------

/// The key ids of the drill rings. Key A is the pre-rotation active key
/// (`current`, provisioned in `snapshot.key`); key B is the replacement
/// (`rotated`, provisioned in `rotated.key` before the rotation restart).
const KEY_A_ID: &str = "current";
const KEY_B_ID: &str = "rotated";

/// The ring configurations used by the drill. A key id is retired by removing
/// ONLY its config reference — the provisioned key FILE is never deleted
/// (retirement is a config-shape operation, not file destruction).
fn keys_config_ring_a() -> String {
    "[browser_session_keys]\nactive_key_id = \"current\"\nfiles = [{ id = \"current\", file = \"snapshot.key\" }]\n".to_owned()
}
fn keys_config_ring_overlap() -> String {
    "[browser_session_keys]\nactive_key_id = \"rotated\"\nfiles = [{ id = \"rotated\", file = \"rotated.key\" }, { id = \"current\", file = \"snapshot.key\" }]\n".to_owned()
}
fn keys_config_ring_b_only() -> String {
    "[browser_session_keys]\nactive_key_id = \"rotated\"\nfiles = [{ id = \"rotated\", file = \"rotated.key\" }]\n".to_owned()
}

/// Replaces the `[browser_session_keys]` section of the written fixture config
/// with `replacement`, preserving any sections that follow it. The replacement
/// text must end with a newline so a following section header starts on its
/// own line.
fn rewrite_keys_section(directory: &Path, replacement: &str) {
    let config_path = directory.join("server.toml");
    let text = fs::read_to_string(&config_path).expect("read config");
    let start = text
        .find("[browser_session_keys]")
        .expect("config carries the session keys section");
    let after_header = &text[start..];
    let end = after_header
        .find("\n[")
        .map_or(text.len(), |offset| start + offset + 1);
    let mut rewritten = text[..start].to_owned();
    rewritten.push_str(replacement);
    rewritten.push_str(&text[end..]);
    fs::write(&config_path, rewritten).expect("rewrite session keys section");
}

/// Snapshot of the fixture directory for the zero-new-files control, exactly
/// the inspected-directory shape of `console_session_evidence`: names sorted,
/// SQLite shared-memory sidecars excluded.
fn drill_file_listing(directory: &Path) -> Vec<String> {
    let mut entries: Vec<String> = fs::read_dir(directory)
        .expect("list fixture directory")
        .map(|entry| {
            entry
                .expect("directory entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter(|name| name != "edit.sqlite-shm" && name != "edit.sqlite-wal")
        .collect();
    entries.sort();
    entries
}

/// The key id of the sealing key recorded inside ONE stored session envelope.
/// Parses only the public envelope framing (`OSIE` magic, version byte, the
/// length-prefixed key id) — never decrypts, never touches plaintext or key
/// material. Returns the key id string, which is a non-secret operational
/// identifier. Any deviation from the exact framing panics: this drill seals
/// through the production path only, so a malformed envelope is a defect.
fn stored_envelope_key_id(snapshot: &[u8]) -> String {
    assert!(snapshot.len() > 6, "envelope carries the framing head");
    assert!(&snapshot[..4] == b"OSIE", "envelope magic");
    assert!(snapshot[4] == 1, "envelope version");
    let kid_len = usize::from(snapshot[5]);
    assert!(kid_len > 0, "key id present");
    let head = 6 + kid_len;
    assert!(snapshot.len() >= head, "key id within the envelope");
    std::str::from_utf8(&snapshot[6..head])
        .expect("key id is utf-8")
        .to_owned()
}

/// Read-only inspection of the key-id multiset, independent of row order.
/// Only the key ids are returned, never envelope bytes.
async fn stored_session_key_ids(backend: BackendSettings) -> Vec<String> {
    const READ_SNAPSHOTS: &str = "SELECT snapshot FROM of_browser_session";
    let snapshots: Vec<Vec<u8>> = match backend {
        BackendSettings::Sqlite { path } => {
            let options = ontoforge_storage::store::sqlite_connect_options(&path);
            let pool = sqlx::SqlitePool::connect_with(options)
                .await
                .unwrap_or_else(|_| panic!("open SQLite rotation inspection pool"));
            let snapshots = sqlx::query_scalar(READ_SNAPSHOTS)
                .fetch_all(&pool)
                .await
                .unwrap_or_else(|_| panic!("inspect SQLite rotation envelopes"));
            pool.close().await;
            snapshots
        }
        BackendSettings::Postgres {
            url, schema_sys, ..
        } => {
            let options = ontoforge_storage::store::pg_connect_options(&url, &schema_sys)
                .unwrap_or_else(|_| panic!("configure PostgreSQL rotation inspection"));
            let pool = sqlx::PgPool::connect_with(options)
                .await
                .unwrap_or_else(|_| panic!("open PostgreSQL rotation inspection pool"));
            let snapshots = sqlx::query_scalar(READ_SNAPSHOTS)
                .fetch_all(&pool)
                .await
                .unwrap_or_else(|_| panic!("inspect PostgreSQL rotation envelopes"));
            pool.close().await;
            snapshots
        }
    };
    let mut ids: Vec<_> = snapshots
        .iter()
        .map(|snapshot| stored_envelope_key_id(snapshot))
        .collect();
    ids.sort_unstable();
    ids
}

/// Parses the response body as one JSON object and returns the exact static
/// `code` field — the closed-enum comparison shape of
/// `console_session_evidence`; body bytes are never interpolated into
/// diagnostics.
fn exact_error_code(body: &str) -> Option<String> {
    let json: serde_json::Value = serde_json::from_str(body).ok()?;
    json.as_object()?.get("code")?.as_str().map(str::to_owned)
}

/// Seeds exactly one Airport row (BER) through the public `import` API — the
/// visible business datum the authorized-row positive assertions key on.
async fn seed_airport_ber(directory: &Path, settings: StoreSettings) {
    let csv = directory.join("airports.csv");
    fs::write(
        &csv,
        "code,name,city,country,location\nBER,Berlin Brandenburg,Berlin,Germany,\"52.36,13.50\"\n",
    )
    .expect("write airports csv");
    let store = EditStore::open(settings)
        .await
        .expect("open fixture store for import");
    let report = import(
        &store,
        ImportTarget::Object(ObjectTypeName::try_from("Airport".to_owned()).expect("airport")),
        camino::Utf8Path::from_path(&csv).expect("UTF-8 csv path"),
        &ontoforge_storage::import::ImportOptions::default(),
    )
    .await
    .expect("airport import");
    assert_eq!(report.created, 1, "exactly one airport row created");
    store
        .read_audit()
        .shutdown()
        .await
        .expect("import audit shutdown");
}

/// Grants Airport read to the drill's login subject through the public
/// plan/apply scope pair — the same minimal self-contained role shape as
/// `console_session_evidence`, bound to the fixture issuer.
async fn apply_scope(settings: StoreSettings, issuer: &str) {
    let store = EditStore::open(settings)
        .await
        .expect("open fixture store for scope");
    let active = store
        .active_definition()
        .await
        .expect("active definition after seed");
    let role_name = RoleName::try_from("evidenceReader".to_owned()).expect("role name");
    let airport = ObjectTypeName::try_from("Airport".to_owned()).expect("airport type");
    let properties = ["code", "name", "city", "country"]
        .iter()
        .map(|p| ontoforge_schema::ir::PropertyName::try_from((*p).to_owned()).expect("property"))
        .collect();
    let mut object_types = std::collections::BTreeMap::new();
    object_types.insert(
        airport,
        TypeGrant {
            properties,
            row_filter: None,
        },
    );
    let role = Role {
        api_name: role_name.clone(),
        display_name: None,
        description: None,
        object_types,
        actions: Vec::new(),
        sql_levels: Vec::new(),
        l2: ontoforge_schema::ir::L2Grant::default(),
        toolsets: Vec::new(),
        management: Vec::new(),
    };
    let binding = RoleBinding {
        role: role_name.clone(),
        subjects: vec![Subject::User(format!("{issuer}|{SUBJECT}"))],
    };
    let mut roles = std::collections::BTreeMap::new();
    roles.insert(role_name.clone(), role);
    let mut bindings = std::collections::BTreeMap::new();
    bindings.insert(role_name, binding);
    let scope = ScopeSet { roles, bindings };
    let inputs = ScopeInputs {
        ontology: &active.ontology,
        profile: None,
        attrs: &attr_types(None),
        scope: &scope,
        sources: None,
    };
    let compiled = compile_scope(&inputs).expect("fixture scope compiles");
    let row_props = compiled.row_filter_properties();
    let plan = store
        .scope_plan(&scope, &row_props)
        .await
        .expect("scope plan");
    store
        .scope_apply(&scope, &row_props, &plan.hash, "rotation-drill-fixture")
        .await
        .expect("scope apply");
    store
        .read_audit()
        .shutdown()
        .await
        .expect("scope audit shutdown");
}

/// Runs one real login start through the production listener and returns the
/// jar-updated binding plus the parsed state/nonce of the attempt. The staged
/// token response is written by the caller (nonce binding).
async fn drill_login_start(
    client: &reqwest::Client,
    base: &str,
    authorize_port: u16,
    jar: &mut ModeledJar,
) -> (String, String) {
    let login_resp = client
        .get(format!(
            "{base}/api/auth/login?return={}",
            percent_encode(RETURN_PATH)
        ))
        .send()
        .await
        .unwrap_or_else(|_| panic!("login start request failed"));
    assert_eq!(login_resp.status(), StatusCode::FOUND);
    assert_host_cookie_shape(
        login_resp.headers(),
        PRE_LOGIN_COOKIE,
        Some(PENDING_TTL_SECONDS),
    );
    assert_eq!(
        jar.apply_set_cookies(login_resp.headers()),
        1,
        "login start writes the binding exactly once"
    );
    let location = login_resp
        .headers()
        .get(header::LOCATION)
        .expect("login redirect location present")
        .to_str()
        .expect("location ascii")
        .to_owned();
    parse_authorization_location(&location, authorize_port)
}

/// Runs one real valid callback through the production listener and returns
/// the issued session cookie value as text. Asserts the exact 302 + return
/// path + session-cookie shape. The cookie is captured as text because the
/// drill carries it across host restarts without re-issuance.
async fn drill_valid_callback(
    client: &reqwest::Client,
    base: &str,
    state: &str,
    binding: &str,
    encoded_code: &str,
) -> String {
    let response = valid_callback(client, base, state, binding, encoded_code).await;
    parse_set_cookie(response.headers(), SESSION_COOKIE)
}

async fn valid_callback(
    client: &reqwest::Client,
    base: &str,
    state: &str,
    binding: &str,
    encoded_code: &str,
) -> reqwest::Response {
    let correct = client
        .get(format!(
            "{base}/api/auth/callback?code={encoded_code}&state={state}"
        ))
        .header(header::COOKIE, format!("{PRE_LOGIN_COOKIE}={binding}"))
        .send()
        .await
        .unwrap_or_else(|_| panic!("correct browser callback request failed"));
    assert_eq!(correct.status(), StatusCode::FOUND);
    let return_location = correct
        .headers()
        .get(header::LOCATION)
        .expect("callback redirect location")
        .to_str()
        .expect("location ascii");
    assert!(
        return_location == RETURN_PATH,
        "callback must redirect to the configured return path"
    );
    assert_no_store(correct.headers(), "correct callback");
    assert_host_cookie_shape(correct.headers(), SESSION_COOKIE, None);
    correct
}

/// Probes the protected object route with a session cookie and asserts the
/// exact 200 carrying the seeded BER row identity — the positive authorized-row
/// control shape shared by every drill step.
async fn drill_assert_exact_row(client: &reqwest::Client, base: &str, cookie: &str, context: &str) {
    let protected = client
        .get(format!("{base}/api/objects/Airport/BER"))
        .header(header::COOKIE, format!("{SESSION_COOKIE}={cookie}"))
        .send()
        .await
        .unwrap_or_else(|_| panic!("{context}: protected-route request failed"));
    assert_eq!(
        protected.status(),
        StatusCode::OK,
        "{context}: positive control must be exact 200"
    );
    let body = protected
        .text()
        .await
        .unwrap_or_else(|_| panic!("{context}: protected body read failed"));
    let object: serde_json::Value = serde_json::from_str(&body)
        .unwrap_or_else(|_| panic!("{context}: protected body must be JSON"));
    assert!(
        object["objectType"].as_str() == Some("Airport")
            && object["pk"].as_str() == Some("BER")
            && object["properties"]["code"].as_str() == Some("BER"),
        "{context}: expected the seeded BER airport identity"
    );
}

/// P-11 real-callback rotation drill.
///
/// Rotation model: key A (`current`) is the pre-rotation active key. Ring A
/// issues session cookie C1 through the REAL login start + valid callback
/// path — never a store-planted row. The first restart enters the overlap
/// ring (active `rotated`/B, decryption-readable `[rotated, current]`): the
/// superseded key's C1 must still authenticate exact 200 (decryption selects
/// by the envelope key id), while a SECOND real callback issues cookie C2 —
/// proven IN-TEST to be sealed under the overlap active key id `rotated` by
/// parsing the stored envelope framing of the new session row (assertions
/// only; cookie, key, plaintext and envelope bytes are never printed).
///
/// The second restart retires key A by removing ONLY its config reference —
/// the provisioned `snapshot.key` file is left in place; retirement is a
/// config-shape operation. The SAME C1 text then fails closed to exact 401
/// with the static `UNAUTHENTICATED` code (unknown key id), while the SAME C2
/// text — sealed under the still-active `rotated` key, never re-issued —
/// still authenticates exact 200. The exact pre-retirement positives mean the
/// flip isolates the key-retirement effect, never a broken host, store, row
/// or session death.
///
/// Rollback control: restoring the original ring verbatim recovers the SAME
/// C1 to exact 200 (sessions are within generous idle/absolute budgets
/// throughout — 120s/900s), proving the retirement episode had no destructive
/// side effect on the session row.
///
/// Every restart uses a new host instance and a new store handle on the same
/// fixture store in one OS process. The `IdP` is the synthetic loopback fixture.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "manual loopback TLS: run console_login_production.py"]
#[expect(
    clippy::too_many_lines,
    reason = "the rotation drill keeps its linear host-restart sequence in one scope, mirroring the activation fixture style"
)]
async fn production_callback_rotation_drill() {
    let discovery_port = port("ONTOFORGE_LOGIN_FIXTURE_DISCOVERY_PORT");
    let token_port = port("ONTOFORGE_LOGIN_FIXTURE_TOKEN_PORT");
    let jwks_port = port("ONTOFORGE_LOGIN_FIXTURE_JWKS_PORT");
    let authorize_port = port("ONTOFORGE_LOGIN_FIXTURE_AUTHORIZE_PORT");
    let directory = PathBuf::from(
        env::var_os("ONTOFORGE_LOGIN_FIXTURE_DIR")
            .expect("fixture must pass a temporary directory"),
    );
    let issuer = format!("https://127.0.0.1:{discovery_port}/tenant");
    let encoding = publish_signing_material(&directory);
    write_static_prerequisites(&directory);
    let use_postgres = match env::var("ONTOFORGE_LOGIN_FIXTURE_BACKEND").as_deref() {
        Err(env::VarError::NotPresent) => false,
        Ok("postgres") => true,
        _ => panic!("run the console_login_production.py rotation fixture"),
    };
    let store_config = if use_postgres {
        postgres_fixture_store_config("p11_edit", "p11_sys")
    } else {
        SQLITE_STORE.to_owned()
    };
    let config_text = fixture_config_with_store(
        discovery_port,
        token_port,
        jwks_port,
        authorize_port,
        &store_config,
        (120, 900),
    );
    let settings = || {
        if use_postgres {
            fixture_store_settings(&config_text, &directory)
        } else {
            sqlite_settings(&directory.join("edit.sqlite"))
        }
    };
    seed_aviation(settings()).await;
    seed_airport_ber(&directory, settings()).await;
    apply_scope(settings(), &issuer).await;
    // Keep the existing SQLite fixture's disabled row; it is not used by the drill.
    if !use_postgres {
        seed_disabled_user(&directory, &issuer).await;
    }

    // Deferred resolution is not under drill here: provision the secret file
    // before the first host start so every legitimate callback completes.
    fs::write(directory.join(SECRET_FILE), "synthetic-secret&=+").expect("write client secret");
    let encoded_code = percent_encode(CODE);
    let mut jar = ModeledJar::default();

    // -- Ring A: real login start + valid callback issues C1. -----------------
    let (client, stop, task, base) = start_production_host(&config_text, &directory).await;
    let (state1, nonce1) = drill_login_start(&client, &base, authorize_port, &mut jar).await;
    write_token_response(&directory, &encoding, &issuer, &nonce1, SUBJECT);
    let binding1 = jar.binding().expect("jar binding").to_owned();
    let cookie_c1 = drill_valid_callback(&client, &base, &state1, &binding1, &encoded_code).await;
    assert!(
        stored_session_key_ids(settings().backend).await == [KEY_A_ID],
        "the first callback persists exactly one session sealed under the original active key"
    );
    // Positive control before rotation: C1 authenticates exact 200 with row.
    drill_assert_exact_row(&client, &base, &cookie_c1, "ring-A positive control").await;
    stop_production_host(stop, task).await;
    drop(client);

    // Provision replacement key B BEFORE the rotation restart; snapshot the
    // fixture directory after provisioning so the zero-new-files control below
    // is exact (key files themselves are provisioned test inputs, written
    // before the snapshot — no host start, issuance or restart creates files).
    fs::write(directory.join("rotated.key"), [0x33u8; 32]).expect("write rotated key material");
    rewrite_keys_section(&directory, &keys_config_ring_overlap());
    let listing_before = drill_file_listing(&directory);

    // -- Overlap ring: active B, decryption-readable [B, A]. ------------------
    // Empty config text = reuse the rewritten server.toml verbatim; passing the
    // original string would clobber the key-ring rewrite.
    let (client, stop, task, base) = start_production_host("", &directory).await;
    // The superseded key's C1 still authenticates exact 200 — decryption
    // selects by the envelope key id, never the active key.
    drill_assert_exact_row(&client, &base, &cookie_c1, "old-key cookie during overlap").await;

    // A SECOND real callback issues C2 during the overlap. The overlap ring's
    // active key is `rotated`, so the live callback must seal C2 under B.
    let (state2, nonce2) = drill_login_start(&client, &base, authorize_port, &mut jar).await;
    write_token_response(&directory, &encoding, &issuer, &nonce2, SUBJECT);
    let binding2 = jar.binding().expect("jar binding").to_owned();
    let cookie_c2 = drill_valid_callback(&client, &base, &state2, &binding2, &encoded_code).await;
    assert!(
        cookie_c1 != cookie_c2,
        "each successful login issues a distinct session"
    );
    // The second callback adds exactly one B envelope to the one A envelope
    // seen earlier. The sorted IDs compare as a multiset, not insertion order.
    assert!(
        stored_session_key_ids(settings().backend).await == [KEY_A_ID, KEY_B_ID],
        "the overlap callback adds exactly one session sealed under the replacement active key"
    );
    // C2 authenticates on the overlap host, exact 200 with row.
    drill_assert_exact_row(
        &client,
        &base,
        &cookie_c2,
        "overlap-issued cookie on overlap host",
    )
    .await;
    stop_production_host(stop, task).await;
    drop(client);

    // -- Retire A: remove ONLY its config reference; the provisioned key file
    // stays in place. Restart on the SAME durable store. -----------------------
    rewrite_keys_section(&directory, &keys_config_ring_b_only());
    let (client, stop, task, base) = start_production_host("", &directory).await;

    // Replay the SAME C1 text: exact 401 with the static UNAUTHENTICATED code —
    // forced reauthentication, never a silent accept. Diagnostics carry only
    // the numeric status and the closed static code enum.
    let retired = client
        .get(format!("{base}/api/objects/Airport/BER"))
        .header(header::COOKIE, format!("{SESSION_COOKIE}={cookie_c1}"))
        .send()
        .await
        .unwrap_or_else(|_| panic!("retired-key replay request failed"));
    assert_eq!(
        retired.status(),
        StatusCode::UNAUTHORIZED,
        "a cookie sealed under the retired key id must fail closed to exactly 401"
    );
    let retired_body = retired
        .text()
        .await
        .unwrap_or_else(|_| panic!("retired replay body read failed"));
    assert!(
        exact_error_code(&retired_body).as_deref() == Some("UNAUTHENTICATED"),
        "the retired-key rejection carries the exact static UNAUTHENTICATED code"
    );

    // Replay the SAME C2 text — sealed under the still-active `rotated` key and
    // never re-issued: exact 200 with row. No re-issuance after retirement.
    drill_assert_exact_row(
        &client,
        &base,
        &cookie_c2,
        "overlap-issued cookie after retirement",
    )
    .await;
    assert!(
        stored_session_key_ids(settings().backend).await == [KEY_A_ID, KEY_B_ID],
        "retirement replays preserve the two original envelopes and issue no session rows"
    );
    stop_production_host(stop, task).await;
    drop(client);

    // -- Positive rollback control: restore the original ring verbatim. -------
    // The SAME C1 — denied as retired/unknown on the B-only host — recovers
    // exact 200 (within the generous idle/absolute budgets throughout).
    rewrite_keys_section(&directory, &keys_config_ring_a());
    let (client, stop, task, base) = start_production_host("", &directory).await;
    drill_assert_exact_row(&client, &base, &cookie_c1, "original cookie after rollback").await;
    stop_production_host(stop, task).await;
    drop(client);

    // Exact inspected-file control: after the overlap, retired and rollback
    // hosts all ran, the fixture root gained exactly ZERO net new files.
    // `rotated.key` was provisioned before `listing_before`; `jwks.json`,
    // `token_response.json`, the SQLite file and the CA/key inputs all predate
    // it too (the token response is OVERWRITTEN in place per attempt, never
    // created anew), so no host start, callback issuance, restart or rollback
    // creates files.
    let listing_after = drill_file_listing(&directory);
    assert_eq!(
        listing_after, listing_before,
        "no file creation by rotation, retirement, issuance or rollback in the inspected fixture directory"
    );

    let store = EditStore::open(settings())
        .await
        .unwrap_or_else(|_| panic!("reopen rotation fixture store"));
    store.read_audit().shutdown().await.expect("audit shutdown");
    println!(
        "verification: rotation_callback_302=2 old_key_overlap_200=1 retired_replay_401=1 overlap_cookie_post_retirement_200=1 rollback_200=1"
    );
}

const PARITY_IDLE_SECONDS: i64 = 12;
const PARITY_ABSOLUTE_SECONDS: i64 = 120;

fn parity_now() -> i64 {
    i64::try_from(jsonwebtoken::get_current_timestamp()).expect("current Unix seconds fit in i64")
}

fn parity_store_config() -> String {
    match env::var("ONTOFORGE_LOGIN_FIXTURE_BACKEND").as_deref() {
        Ok("sqlite") => SQLITE_STORE.to_owned(),
        Ok("postgres") => postgres_fixture_store_config("s25_edit", "s25_sys"),
        _ => panic!("run the console_login_production.py --parity fixture"),
    }
}

fn postgres_fixture_store_config(schema_edit: &str, schema_sys: &str) -> String {
    let file = env::var("ONTOFORGE_LOGIN_FIXTURE_PG_URL_FILE")
        .expect("driver must supply the temporary PostgreSQL connection file");
    assert!(
        Path::new(&file).is_absolute() && Path::new(&file).is_file(),
        "PostgreSQL connection file must be absolute and present"
    );
    let path = serde_json::to_string(&file).expect("encode connection file path");
    format!(
        "kind = 'postgres'\nurl_file = {path}\nschema_edit = '{schema_edit}'\nschema_sys = '{schema_sys}'"
    )
}

async fn parity_issue_cookie(
    client: &reqwest::Client,
    base: &str,
    authorize_port: u16,
    directory: &Path,
    encoding: &EncodingKey,
    issuer: &str,
) -> (String, std::ops::RangeInclusive<i64>) {
    let mut jar = ModeledJar::default();
    let (state, nonce) = drill_login_start(client, base, authorize_port, &mut jar).await;
    write_token_response(directory, encoding, issuer, &nonce, SUBJECT);
    let before_issue = parity_now();
    let cookie = drill_valid_callback(
        client,
        base,
        &state,
        jar.binding().expect("jar binding"),
        &percent_encode(CODE),
    )
    .await;
    (cookie, before_issue..=parity_now())
}

async fn parity_introspection(
    client: &reqwest::Client,
    base: &str,
    cookie: &str,
) -> serde_json::Value {
    let response = client
        .get(format!("{base}/api/auth/session"))
        .header(header::COOKIE, format!("{SESSION_COOKIE}={cookie}"))
        .send()
        .await
        .unwrap_or_else(|_| panic!("introspection request failed"));
    assert_eq!(response.status(), StatusCode::OK);
    let body = response
        .text()
        .await
        .unwrap_or_else(|_| panic!("introspection body read failed"));
    serde_json::from_str(&body).unwrap_or_else(|_| panic!("introspection body must be JSON"))
}

fn parity_deadline(introspection: &serde_json::Value, field: &str) -> i64 {
    introspection[field]
        .as_str()
        .and_then(|value| value.parse().ok())
        .unwrap_or_else(|| panic!("introspection must carry numeric {field}"))
}

async fn parity_assert_unauthenticated(
    client: &reqwest::Client,
    base: &str,
    cookie: &str,
    context: &str,
) {
    let response = client
        .get(format!("{base}/api/objects/Airport/BER"))
        .header(header::COOKIE, format!("{SESSION_COOKIE}={cookie}"))
        .send()
        .await
        .unwrap_or_else(|_| panic!("{context}: protected-route request failed"));
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "{context}");
    let body = response
        .text()
        .await
        .unwrap_or_else(|_| panic!("{context}: body read failed"));
    assert!(
        exact_error_code(&body).as_deref() == Some("UNAUTHENTICATED"),
        "{context}: expected static UNAUTHENTICATED code"
    );
}

async fn parity_logout(client: &reqwest::Client, base: &str, cookie: &str, proof: &str) {
    let logout = client
        .post(format!("{base}/api/auth/logout"))
        .header(header::COOKIE, format!("{SESSION_COOKIE}={cookie}"))
        .header(header::ORIGIN, "https://loopback-fixture.invalid")
        .header("X-Of-Csrf", proof)
        .send()
        .await
        .unwrap_or_else(|_| panic!("logout request failed"));
    assert_eq!(logout.status(), StatusCode::NO_CONTENT);
    assert_no_store(logout.headers(), "logout");
    assert_no_set_cookie(logout.headers(), "logout");
    assert!(
        logout
            .bytes()
            .await
            .unwrap_or_else(|_| panic!("logout body read failed"))
            .is_empty()
    );
}

fn fixture_store_settings(config_text: &str, directory: &Path) -> StoreSettings {
    let config = ontoforge_engine::config::parse_server_config(config_text)
        .unwrap_or_else(|_| panic!("invalid fixture server configuration"));
    StoreSettings::from_config(
        config.store.as_ref().expect("fixture store section"),
        camino::Utf8Path::from_path(directory).expect("UTF-8 fixture path"),
        &|_| None,
    )
    .unwrap_or_else(|_| panic!("invalid fixture store settings"))
}

async fn seed_parity_store(config_text: &str, directory: &Path, issuer: &str) {
    let settings = || fixture_store_settings(config_text, directory);
    seed_aviation(settings()).await;
    seed_airport_ber(directory, settings()).await;
    apply_scope(settings(), issuer).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "manual loopback TLS: run console_login_production.py --parity"]
async fn production_backend_parity() {
    let discovery_port = port("ONTOFORGE_LOGIN_FIXTURE_DISCOVERY_PORT");
    let authorize_port = port("ONTOFORGE_LOGIN_FIXTURE_AUTHORIZE_PORT");
    let directory = PathBuf::from(
        env::var_os("ONTOFORGE_LOGIN_FIXTURE_DIR")
            .expect("fixture must pass a temporary directory"),
    );
    let issuer = format!("https://127.0.0.1:{discovery_port}/tenant");
    let encoding = publish_signing_material(&directory);
    write_static_prerequisites(&directory);
    fs::write(directory.join(SECRET_FILE), "synthetic-secret&=+").expect("write client secret");

    let config_text = fixture_config_with_store(
        discovery_port,
        port("ONTOFORGE_LOGIN_FIXTURE_TOKEN_PORT"),
        port("ONTOFORGE_LOGIN_FIXTURE_JWKS_PORT"),
        authorize_port,
        &parity_store_config(),
        (PARITY_IDLE_SECONDS, PARITY_ABSOLUTE_SECONDS),
    );
    seed_parity_store(&config_text, &directory, &issuer).await;

    let (client, stop, task, base) = start_production_host(&config_text, &directory).await;
    let (revoked, revoked_issued) = parity_issue_cookie(
        &client,
        &base,
        authorize_port,
        &directory,
        &encoding,
        &issuer,
    )
    .await;
    let (live, live_issued) = parity_issue_cookie(
        &client,
        &base,
        authorize_port,
        &directory,
        &encoding,
        &issuer,
    )
    .await;
    assert!(live != revoked, "callbacks must issue distinct credentials");
    drill_assert_exact_row(&client, &base, &live, "live cookie before reopen").await;
    drill_assert_exact_row(&client, &base, &revoked, "before logout").await;
    let introspection = parity_introspection(&client, &base, &revoked).await;
    let proof = introspection["csrfToken"]
        .as_str()
        .filter(|value| !value.is_empty())
        .expect("introspection must deliver a proof");
    parity_logout(&client, &base, &revoked, proof).await;
    parity_assert_unauthenticated(&client, &base, &revoked, "after logout").await;
    stop_production_host(stop, task).await;
    drop(client);

    // Reopen the same store and config without issuing either cookie again.
    let (client, stop, task, base) = start_production_host("", &directory).await;
    parity_assert_unauthenticated(&client, &base, &revoked, "after reopen").await;
    assert!(
        parity_now() < revoked_issued.start() + PARITY_IDLE_SECONDS,
        "reopen rejection must precede even the earliest configured idle deadline"
    );
    drill_assert_exact_row(&client, &base, &live, "live cookie after reopen").await;

    // Force a later Unix second than any previous live-cookie request, so
    // a stale deadline from an earlier touch cannot satisfy the bracket.
    let previous_touch_upper = parity_now();
    tokio::time::sleep(Duration::from_secs(1)).await;
    let before_touch = parity_now();
    assert!(
        before_touch > previous_touch_upper,
        "touch must cross a second"
    );
    let introspection = parity_introspection(&client, &base, &live).await;
    let now = parity_now();
    let idle = parity_deadline(&introspection, "idleExpiresAt");
    let absolute = parity_deadline(&introspection, "expiresAt");
    assert!(
        (before_touch + PARITY_IDLE_SECONDS..=now + PARITY_IDLE_SECONDS).contains(&idle)
            && now < idle,
        "committed idle deadline must match the configured interval after introspection"
    );
    assert!(
        (live_issued.start() + PARITY_ABSOLUTE_SECONDS
            ..=live_issued.end() + PARITY_ABSOLUTE_SECONDS)
            .contains(&absolute),
        "absolute expiry must match the configured interval from callback issuance"
    );
    assert!(
        idle + 1 < absolute,
        "idle deadline must precede absolute expiry"
    );
    // Introspection commits the last activity touch. Do not probe again until
    // after its disclosed idle deadline, but well before the absolute cap.
    let wait = u64::try_from(idle - now + 1).expect("positive bounded idle wait");
    tokio::time::sleep(Duration::from_secs(wait)).await;
    let before_rejection = parity_now();
    assert!(
        (idle..absolute).contains(&before_rejection),
        "expiry request must start inside the idle-only expiry window"
    );
    parity_assert_unauthenticated(&client, &base, &live, "after idle expiry").await;
    assert!(
        parity_now() < absolute,
        "absolute deadline must not have elapsed"
    );
    stop_production_host(stop, task).await;
    println!(
        "verification: callback_302=2 authorized_200=3 logout_204=1 revoked_401=1 reopened_401=1 idle_expired_401=1"
    );
}
