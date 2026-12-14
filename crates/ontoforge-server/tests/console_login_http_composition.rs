//! Manual IPv4 TLS acceptance of test-only HTTP composition around the inert
//! console login runtime:
//! `python crates/ontoforge-server/tests/data/console_login_http_composition.py`.
//!
//! One synthetic provider fixture serves discovery, token and JWKS over
//! loopback TLS with temporary certificates. A test-only Axum adapter exposes
//! GET /api/auth/login and GET /api/auth/callback wired to the real
//! `ConsoleLoginRuntime`. The fixture drives the legitimate code flow over
//! plain HTTP to the test listener, exercising redirect and cookie wire shapes,
//! wrong-browser and replay rejections, and durable session issuance into a
//! temporary SQLite store. No production route, extractor, credential or real
//! identity provider is involved. Fixture-specific response and cookie choices
//! are provisional; nothing here asserts that production emits these headers.

use std::{
    env, fs,
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use axum::{
    Router,
    extract::{Request, State},
    http::{HeaderMap, StatusCode, header},
    response::Response,
    routing::get,
};
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode, jwk::Jwk};
use ontoforge_auth::session_keys::{SnapshotKey, SnapshotKeyId, SnapshotKeyRing};
use ontoforge_engine::config::parse_server_config;
use ontoforge_server::console_login::{ConsoleLoginError, ConsoleLoginRuntime};
use ontoforge_server::console_login_response::{
    BINDING_COOKIE_NAME, SESSION_COOKIE_NAME, callback_success_response, login_start_response,
    rejection_response,
};
use ontoforge_storage::{
    browser_sessions::{BrowserSessionEvidenceStore, BrowserSessionPolicy, SystemSessionClock},
    store::{BackendSettings, EditStore, StoreSettings},
};
use serde_json::json;
use sqlx::Row;

const CLIENT: &str = "synthetic-console-client";
const CODE: &str = "synthetic-code+&";
const SUBJECT: &str = "synthetic-subject-42";
const RETURN_PATH: &str = "/console";
const KEY_ID: &str = "login-kid";
/// Cookie names come from the composer's fixed constants. The fixture asserts
/// their literal values inside the test — `__Host-of_login` is the production
/// binding name locked per matrix N-01 and `__Host-of_session` is the contract
/// §6.2 session name — so any naming change is a deliberate edit here, never
/// silent drift.
const PRE_LOGIN_COOKIE: &str = BINDING_COOKIE_NAME;
const SESSION_COOKIE: &str = SESSION_COOKIE_NAME;

fn port(variable: &str) -> u16 {
    env::var(variable)
        .expect("run the console_login_http_composition.py fixture")
        .parse::<u16>()
        .expect("fixture port must be numeric")
}

fn fixture_config(
    discovery_port: u16,
    token_port: u16,
    jwks_port: u16,
    authorize_port: u16,
    secret_env: &str,
) -> String {
    let issuer = format!("https://127.0.0.1:{discovery_port}/tenant");
    let jwks_uri = format!("https://127.0.0.1:{jwks_port}/tenant/keys?rev=1");
    let token_origin = format!("https://127.0.0.1:{token_port}");
    let authorize_origin = format!("https://127.0.0.1:{authorize_port}");
    format!(
        r"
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
client_secret_env = '{secret_env}'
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
csrf_key_file = 'intentionally-absent-csrf'

[browser_session_policy]
epoch = 'b3n_http_fixture'
idle_seconds = 120
absolute_seconds = 900
"
    )
}

fn sqlite_settings(path: &Path) -> StoreSettings {
    StoreSettings {
        backend: BackendSettings::Sqlite {
            path: camino::Utf8PathBuf::from_path_buf(path.to_path_buf()).expect("UTF-8 path"),
        },
        lock_timeout: Duration::from_secs(3),
        probe_timeout: Duration::from_secs(3),
        trino_catalog: None,
    }
}

fn snapshot_ring() -> SnapshotKeyRing {
    let id = SnapshotKeyId::parse("b3n-http-key").unwrap();
    SnapshotKeyRing::new(
        Some(id.clone()),
        vec![SnapshotKey::new(
            id,
            secrecy::SecretBox::new(Box::new([9; 32])),
        )],
    )
    .unwrap()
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
/// exact token response the fixture listener will return. Returns the issue time.
fn write_token_response(
    directory: &Path,
    encoding: &EncodingKey,
    issuer: &str,
    nonce: &str,
) -> u64 {
    let now = jsonwebtoken::get_current_timestamp();
    let claims = json!({
        "iss": issuer,
        "sub": SUBJECT,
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
    now
}

/// Shared state of the test-only adapter. Handlers clone it per request and
/// await the real runtime directly on the test's own multi-threaded runtime;
/// no worker thread or channel is involved.
#[derive(Clone)]
struct AdapterState {
    runtime: Arc<ConsoleLoginRuntime>,
    edit: Arc<EditStore>,
    keys: Arc<SnapshotKeyRing>,
    session_policy: Arc<BrowserSessionPolicy>,
    // P-01 R11: the production resolver carries the flow, constructed per
    // request exactly the way registration will — capture is pure, so the
    // adapter stores the console registration and captures inside the handler.
    console: ontoforge_engine::config::ConsoleConfig,
    config_dir: camino::Utf8PathBuf,
}

/// Reads one query parameter value from a URI query string, applying percent
/// decoding. Returns `None` when absent or malformed. The test adapter must
/// decode percent-encoded octets because the synthetic authorization code
/// carries characters that are structural inside a URI query (`&`, `+`).
fn query_param(query: &str, name: &str) -> Option<String> {
    for pair in query.split('&') {
        if let Some((n, v)) = pair.split_once('=')
            && n == name
        {
            return percent_decode(v);
        }
    }
    None
}

/// Decodes a percent-encoded form value. `+` is preserved literally — the
/// authorization request and token exchange both treat it as a real character;
/// inside a URI query it is data, not a form space.
fn percent_decode(value: &str) -> Option<String> {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'%' => {
                let hi = hex_digit(*bytes.get(index + 1)?)?;
                let lo = hex_digit(*bytes.get(index + 2)?)?;
                out.push((hi << 4) | lo);
                index += 3;
            }
            b => {
                out.push(b);
                index += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

fn hex_digit(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn extract_cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    let raw = headers.get(header::COOKIE)?.to_str().ok()?;
    for part in raw.split(';') {
        let part = part.trim();
        if let Some((n, v)) = part.split_once('=')
            && n == name
        {
            return Some(v.to_owned());
        }
    }
    None
}

/// Test-only login adapter. Awaits the real runtime directly and composes the
/// wire response through the typed response composer. Provisional shape — no
/// production header contract is implied.
async fn login_handler(State(state): State<AdapterState>, request: Request) -> Response {
    let Some(query) = request.uri().query() else {
        return rejection_response(StatusCode::BAD_REQUEST);
    };
    let Some(return_path) = query_param(query, "return") else {
        return rejection_response(StatusCode::BAD_REQUEST);
    };
    match state.runtime.begin(&return_path).await {
        Ok(begin) => login_start_response(&begin),
        Err(_) => rejection_response(StatusCode::BAD_REQUEST),
    }
}

/// Test-only callback adapter. Awaits the attempt consumption directly: the
/// runtime performs the token exchange and durable session issuance.
/// Provisional shape — no production header contract is implied.
async fn callback_handler(State(state): State<AdapterState>, request: Request) -> Response {
    let headers = request.headers().clone();
    let Some(query) = request.uri().query().map(str::to_owned) else {
        return rejection_response(StatusCode::FORBIDDEN);
    };
    let Some(code) = query_param(&query, "code") else {
        return rejection_response(StatusCode::FORBIDDEN);
    };
    let Some(attempt_state) = query_param(&query, "state") else {
        return rejection_response(StatusCode::FORBIDDEN);
    };
    let Some(binding) = extract_cookie_value(&headers, PRE_LOGIN_COOKIE) else {
        return rejection_response(StatusCode::FORBIDDEN);
    };
    let sessions = BrowserSessionEvidenceStore::new(
        &state.edit,
        &state.keys,
        &state.session_policy,
        &SystemSessionClock,
    );
    let resolver =
        ontoforge_server::console_login_secret::ConsoleSecretReference::capture(&state.console)
            .expect("fixture reference is exactly-one-valid")
            .resolver(state.config_dir.clone(), |name| env::var(name).ok());
    let result = state
        .runtime
        .complete(&attempt_state, &binding, &code, None, &sessions, resolver)
        .await;
    match result {
        Ok(completed) => callback_success_response(completed),
        Err(error) => {
            // Locked fixture mapping per matrix `261130-hmp` §3.1: the
            // rejection cluster (E-04 callback half, E-07, E-10) is
            // byte-indistinguishable at 400 so no state/binding oracle exists;
            // every infrastructure/operator failure (E-01/E-02/E-08/E-09/E-13)
            // lands in one 503 bucket, never masquerading as a rejection.
            // The three rejection-cluster arms intentionally stay separate —
            // each carries its own E-row citation so future drift is greppable;
            // merging them into one `|` arm would collapse exactly the
            // per-variant anchoring the literal-lock idiom exists to preserve.
            #[allow(clippy::match_same_arms)]
            let status = match error {
                // E-07: core rejection cluster member — wrong browser, replay,
                // mismatched binding, consumed attempt. Byte-indistinguishable
                // within the cluster per matrix §3.3.
                ConsoleLoginError::CallbackRejected => StatusCode::BAD_REQUEST,
                // E-04 callback half: missing/expired/unavailable pending record is
                // wire-identical in threat terms to a wrong or replayed one.
                ConsoleLoginError::PendingUnavailable => StatusCode::BAD_REQUEST,
                // E-10: verification failure joins the cluster — distinct 503 here
                // would be a state/binding oracle from the status bit alone.
                ConsoleLoginError::VerificationFailed => StatusCode::BAD_REQUEST,
                // E-01/E-02/E-08/E-09/E-13: every infrastructure/operator failure —
                // one 503 bucket, indistinguishable within it, never masquerading
                // as a rejection. The wildcard also collapses the two denial
                // classifications into it: this provisional fixture drives no
                // denial-producing path, so no arm ever observes the collapse —
                // the production tables in `console_login_handler` carry the
                // deliberate per-variant mapping.
                _ => StatusCode::SERVICE_UNAVAILABLE,
            };
            rejection_response(status)
        }
    }
}

/// Parses the Location header of a login redirect, extracting state and nonce.
/// Asserts the redirect targets the discovered synthetic authorization
/// endpoint exactly: host, port and path before any parameter check.
fn parse_authorization_location(location: &str, authorize_port: u16) -> (String, String) {
    let url = reqwest::Url::parse(location).expect("valid authorization URL");
    assert_eq!(url.scheme(), "https");
    assert_eq!(url.host_str(), Some("127.0.0.1"));
    assert_eq!(url.port(), Some(authorize_port));
    assert_eq!(url.path(), "/tenant/authorize");
    let params: std::collections::HashMap<_, _> = url.query_pairs().collect();
    assert_eq!(params["response_type"], "code");
    assert_eq!(params["client_id"], CLIENT);
    assert_eq!(
        params["redirect_uri"],
        "https://loopback-fixture.invalid/api/auth/callback"
    );
    assert_eq!(params["scope"], "openid");
    assert_eq!(params["code_challenge_method"], "S256");
    (params["state"].to_string(), params["nonce"].to_string())
}

/// Extracts the value of a Set-Cookie header for the given cookie name.
fn parse_set_cookie(headers: &HeaderMap, name: &str) -> String {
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

/// Asserts the cookie carries the `__Host-` rules by exact parsed attributes:
/// `Secure`, `HttpOnly`, `SameSite=Lax`, `Path=/` as whole attributes and no
/// `Domain` attribute under case-insensitive comparison. When `max_age` is
/// given, the cookie must carry exactly that whole `Max-Age` attribute; when
/// `None`, the cookie must not carry any `Max-Age` attribute.
fn assert_host_cookie_shape(headers: &HeaderMap, name: &str, max_age: Option<u64>) {
    let mut matched = false;
    for value in headers.get_all(header::SET_COOKIE) {
        let text = value.to_str().expect("set-cookie is ascii");
        if text.starts_with(&format!("{name}=")) {
            matched = true;
            let attrs: Vec<&str> = text.split(';').map(str::trim).collect();
            assert!(attrs.contains(&"Secure"), "{name} must carry Secure");
            assert!(attrs.contains(&"HttpOnly"), "{name} must carry HttpOnly");
            assert!(
                attrs.contains(&"SameSite=Lax"),
                "{name} must carry SameSite=Lax"
            );
            assert!(attrs.contains(&"Path=/"), "{name} must carry Path=/");
            let max_age_attrs: Vec<&str> = attrs
                .iter()
                .copied()
                .filter(|attr| attr.to_ascii_lowercase().starts_with("max-age="))
                .collect();
            match max_age {
                Some(seconds) => assert_eq!(
                    max_age_attrs.as_slice(),
                    [format!("Max-Age={seconds}").as_str()],
                    "{name} must carry exactly Max-Age={seconds}"
                ),
                None => assert!(max_age_attrs.is_empty(), "{name} must not carry Max-Age"),
            }
            assert!(
                !attrs
                    .iter()
                    .skip(1)
                    .filter_map(|attr| attr.split_once('='))
                    .any(|(key, _)| key.trim().eq_ignore_ascii_case("domain")),
                "{name} must not carry Domain"
            );
        }
    }
    assert!(matched, "set-cookie for {name} present");
}

/// Asserts zero `Set-Cookie` headers of any name — rejection paths must never
/// mutate browser cookies (decision A).
fn assert_no_set_cookie(headers: &HeaderMap, context: &str) {
    assert!(
        headers.get(header::SET_COOKIE).is_none(),
        "{context}: rejection must carry zero Set-Cookie headers of any name"
    );
}

/// Asserts no `Set-Cookie` header targets the given cookie name — neither a
/// refresh, a clear (`Max-Age=0` or empty value), nor an overwrite.
fn assert_no_cookie_named(headers: &HeaderMap, name: &str, context: &str) {
    for value in headers.get_all(header::SET_COOKIE) {
        let text = value.to_str().expect("set-cookie is ascii");
        assert!(
            !text.starts_with(&format!("{name}=")),
            "{context}: response must not carry any Set-Cookie for {name}, found: {text}"
        );
    }
}

/// Test-only model of a browser cookie jar, reduced to the one cookie this
/// fixture cares about. It is a deliberate model — never a claim of real
/// browser cookie semantics. Applying a `Set-Cookie` for the binding name
/// overwrites the stored value; applying any other cookie leaves it intact.
/// This is what makes the decision-A measurement real: if any callback
/// response ever carried a binding-name `Set-Cookie`, applying it would
/// mutate the modeled jar and the step-5 assertion would fail.
#[derive(Default)]
struct ModeledJar {
    binding: Option<String>,
}

impl ModeledJar {
    /// Applies every `Set-Cookie` header of a response in order, the way a
    /// browser jar would for the binding name specifically. Returns how many
    /// binding-name writes the response attempted — the decision-A invariant
    /// expects zero from every callback response.
    fn apply_set_cookies(&mut self, headers: &HeaderMap) -> usize {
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

/// Percent-encodes a value for embedding in a URI query string. The synthetic
/// authorization code carries `&` and `+` which are structural in a query
/// string and must be encoded; the encoding mirrors application/x-www-form-urlencoded
/// except `+` is itself percent-encoded so it round-trips as data.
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

/// Counts durable browser session rows in the fixture's temporary store. The
/// exact expected count per step is supplied and asserted by each caller.
async fn count_session_rows(directory: &Path) -> i64 {
    let pool = sqlx::SqlitePool::connect_with(ontoforge_storage::store::sqlite_connect_options(
        &camino::Utf8PathBuf::from_path_buf(directory.join("edit.sqlite")).expect("UTF-8 path"),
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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "manual loopback TLS: run console_login_http_composition.py"]
#[expect(
    clippy::too_many_lines,
    reason = "the single end-to-end fixture keeps its linear HTTP step sequence in one scope, mirroring the existing loopback fixture style"
)]
async fn test_only_http_composition_flow() {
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
    let secret_env: &'static str = "ONTOFORGE_LOGIN_FIXTURE_CLIENT_SECRET";
    let issuer = format!("https://127.0.0.1:{discovery_port}/tenant");
    let encoding = publish_signing_material(&directory);

    let config = parse_server_config(&fixture_config(
        discovery_port,
        token_port,
        jwks_port,
        authorize_port,
        secret_env,
    ))
    .expect("valid synthetic configuration");
    let runtime = Arc::new(
        ConsoleLoginRuntime::assemble(
            &config,
            &directory,
            Duration::from_secs(60),
            4,
            &[RETURN_PATH],
        )
        .expect("assemble runtime")
        .expect("fully configured runtime is present"),
    );

    // Test-only Axum adapter. Handlers await the real runtime directly on the
    // test's own multi-threaded runtime; no worker thread or channel sits
    // between the wire and the runtime.
    let session_policy = BrowserSessionPolicy::from_server_config(&config)
        .expect("session policy assembles")
        .expect("configured session policy");
    let edit = Arc::new(
        EditStore::open(sqlite_settings(&directory.join("edit.sqlite")))
            .await
            .expect("open temporary edit store"),
    );
    let adapter_state = AdapterState {
        runtime: Arc::clone(&runtime),
        edit: Arc::clone(&edit),
        keys: Arc::new(snapshot_ring()),
        session_policy: Arc::new(session_policy),
        console: config.console.clone().expect("fixture console config"),
        config_dir: camino::Utf8PathBuf::from_path_buf(directory.clone()).expect("UTF-8 path"),
    };

    let app = Router::new()
        .route("/api/auth/login", get(login_handler))
        .route("/api/auth/callback", get(callback_handler))
        .with_state(adapter_state);
    let listener = tokio::net::TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0)))
        .await
        .expect("bind test listener");
    let test_addr = listener.local_addr().expect("test listener addr");
    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.expect("test server");
    });
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("reqwest client");

    let base = format!("http://{test_addr}");

    // The modeled browser jar tracks exactly one cookie — the binding — and
    // is updated only by applying actual response Set-Cookie headers through
    // the jar model. No real-browser claim: this is a deliberate test model.
    let mut jar = ModeledJar::default();

    // Step 1: GET /api/auth/login → 302 + binding cookie. The response's
    // Set-Cookie is applied through the jar model; the test never hand-copies
    // the binding value into the jar.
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
    let cache_control = login_resp
        .headers()
        .get(header::CACHE_CONTROL)
        .expect("login cache-control")
        .to_str()
        .expect("cache-control ascii");
    assert_eq!(cache_control, "no-store");
    // Decision A: the binding cookie carries server-authoritative Max-Age
    // exactly equal to the configured pending TTL (60 — the policy floor).
    assert_host_cookie_shape(login_resp.headers(), PRE_LOGIN_COOKIE, Some(60));
    assert_eq!(
        jar.apply_set_cookies(login_resp.headers()),
        1,
        "login start writes the binding exactly once"
    );
    let binding = jar
        .binding()
        .expect("jar holds the login binding")
        .to_owned();
    // Literal-name lock on the wire itself.
    assert_eq!(
        PRE_LOGIN_COOKIE, "__Host-of_login",
        "production binding literal locked per matrix N-01"
    );
    assert_eq!(
        SESSION_COOKIE, "__Host-of_session",
        "contract session literal"
    );
    let (state, nonce) = parse_authorization_location(&location, authorize_port);
    let _now = write_token_response(&directory, &encoding, &issuer, &nonce);

    // Step 2: wrong browser → callback with a syntactically valid but different
    // binding → the runtime's binding comparison actually executes and rejects
    // (403), preserving the attempt for the correct browser. No session cookie,
    // no new session row.
    let encoded_code = percent_encode(CODE);
    assert_eq!(binding.len(), 64);
    assert!(
        binding
            .bytes()
            .all(|byte| b"0123456789abcdef".contains(&byte))
    );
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
    assert_no_set_cookie(wrong_browser.headers(), "wrong-browser rejection");
    let wrong_cc = wrong_browser
        .headers()
        .get(header::CACHE_CONTROL)
        .expect("wrong-browser cache-control")
        .to_str()
        .expect("cache-control ascii");
    assert_eq!(wrong_cc, "no-store");
    assert_eq!(
        count_session_rows(&directory).await,
        0,
        "rejected callback must not add a session row"
    );

    // Step 3: correct browser → callback presenting the jar's binding →
    // 302 + session cookie. The actual response is RETAINED unapplied while
    // a newer login start installs its own binding — the overlap this slice
    // measures. Status and row-count assertions run at arrival; the response
    // shape assertions run where the response is applied (step 5), because
    // decision A is about what applying it does to the jar.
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
    let cc = correct
        .headers()
        .get(header::CACHE_CONTROL)
        .expect("callback cache-control")
        .to_str()
        .expect("cache-control ascii");
    assert_eq!(cc, "no-store");
    assert_eq!(
        count_session_rows(&directory).await,
        1,
        "successful callback must persist exactly one session row"
    );

    // Step 4 (decision A overlap): while the retained first-callback response
    // is still unapplied, a newer login start completes. Its Set-Cookie is
    // applied through the jar model — the modeled jar's binding becomes B2,
    // replacing B1 exactly the way a browser jar overwrite would.
    let login_resp2 = client
        .get(format!(
            "{base}/api/auth/login?return={}",
            percent_encode(RETURN_PATH)
        ))
        .send()
        .await
        .expect("second login request");
    assert_eq!(login_resp2.status(), StatusCode::FOUND);
    let location2 = login_resp2
        .headers()
        .get(header::LOCATION)
        .expect("second login redirect location")
        .to_str()
        .expect("location ascii")
        .to_owned();
    assert_host_cookie_shape(login_resp2.headers(), PRE_LOGIN_COOKIE, Some(60));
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
    let (state2, nonce2) = parse_authorization_location(&location2, authorize_port);
    let _now2 = write_token_response(&directory, &encoding, &issuer, &nonce2);

    // Step 5: the retained late first-callback response is now applied to the
    // modeled jar. Decision A acceptance: applying it must not touch the
    // binding — the jar still equals B2 afterwards. This is the measurement:
    // if the response carried any binding-name Set-Cookie (refresh, clear, or
    // overwrite), the jar model would apply it and the assertion would fail.
    // The response shape assertions live here because the jar effect is what
    // decision A governs; nothing here claims a real browser or an in-flight
    // callback — the overlap is modeled by response-retention ordering only.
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

    // Step 6: replay rejection of the consumed attempt — first presenting the
    // jar's current binding B2, then the original binding B1 — proves the
    // attempt stays consumed regardless of the presented binding. Consumption
    // is proved by rejection of the ORIGINAL binding, not a mismatched one.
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
        assert_no_set_cookie(replay.headers(), "replay rejection");
        let replay_cc = replay
            .headers()
            .get(header::CACHE_CONTROL)
            .expect("replay cache-control")
            .to_str()
            .expect("cache-control ascii");
        assert_eq!(replay_cc, "no-store");
        assert_eq!(
            count_session_rows(&directory).await,
            1,
            "replayed callback must not add a session row"
        );
    }

    // Step 7: the newer binding B2 remains valid — wrong-browser and malformed
    // callbacks reject without canceling the legitimate attempt, which then
    // succeeds end-to-end and issues a second distinct session.
    let wrong_digit2 = if binding2.starts_with('0') { '1' } else { '0' };
    let wrong_binding2 = format!("{wrong_digit2}{}", &binding2[1..]);
    for bad in [wrong_binding2.as_str(), "not-a-binding"] {
        let rejected = client
            .get(format!(
                "{base}/api/auth/callback?code={encoded_code}&state={state2}"
            ))
            .header(header::COOKIE, format!("{PRE_LOGIN_COOKIE}={bad}"))
            .send()
            .await
            .expect("wrong browser callback for second attempt");
        assert_eq!(rejected.status(), StatusCode::BAD_REQUEST);
        assert_no_set_cookie(rejected.headers(), "second-attempt rejection");
        assert_eq!(
            count_session_rows(&directory).await,
            1,
            "rejected callback must not add a session row"
        );
    }
    // The valid newer callback presents the modeled jar's binding — the value
    // that survived the late-response application in step 5 — so the success
    // measurement covers exactly what decision A preserves.
    let correct2 = client
        .get(format!(
            "{base}/api/auth/callback?code={encoded_code}&state={state2}"
        ))
        .header(
            header::COOKIE,
            format!("{PRE_LOGIN_COOKIE}={}", jar.binding().expect("jar binding")),
        )
        .send()
        .await
        .expect("correct browser callback for second attempt");
    assert_eq!(correct2.status(), StatusCode::FOUND);
    let return_location2 = correct2
        .headers()
        .get(header::LOCATION)
        .expect("second callback redirect location")
        .to_str()
        .expect("location ascii");
    assert_eq!(return_location2, RETURN_PATH);
    let session_cookie2 = parse_set_cookie(correct2.headers(), SESSION_COOKIE);
    assert_host_cookie_shape(correct2.headers(), SESSION_COOKIE, None);
    assert_no_cookie_named(
        correct2.headers(),
        PRE_LOGIN_COOKIE,
        "second callback success",
    );
    assert_ne!(
        session_cookie, session_cookie2,
        "each successful login issues a distinct session"
    );
    assert_eq!(
        count_session_rows(&directory).await,
        2,
        "the second legitimate callback must persist exactly one more session row"
    );

    // Step 8: downstream failure after consumption emits no cookie and no
    // session row. A third login start is driven with its correct binding, but
    // the staged token response is signed for a different nonce — the identity
    // verification fails downstream of attempt consumption, deterministically
    // and without fake latency. The composed error must carry zero Set-Cookie
    // and Cache-Control: no-store (boundary requirement: downstream failure
    // never emits a session cookie or implies anything about row writes).
    let login_resp3 = client
        .get(format!(
            "{base}/api/auth/login?return={}",
            percent_encode(RETURN_PATH)
        ))
        .send()
        .await
        .expect("third login request");
    assert_eq!(login_resp3.status(), StatusCode::FOUND);
    let location3 = login_resp3
        .headers()
        .get(header::LOCATION)
        .expect("third login redirect location")
        .to_str()
        .expect("location ascii")
        .to_owned();
    assert_eq!(
        jar.apply_set_cookies(login_resp3.headers()),
        1,
        "third login start writes the binding exactly once"
    );
    let (state3, _nonce3) = parse_authorization_location(&location3, authorize_port);
    // Sign for a nonce that is not this attempt's: verification must fail.
    let _now3 = write_token_response(&directory, &encoding, &issuer, "not-the-attempt-nonce");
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
        "verification failure joins the rejection cluster per matrix E-10 — a distinct 503 here would be a state/binding oracle"
    );
    assert_no_set_cookie(downstream.headers(), "downstream failure");
    let downstream_cc = downstream
        .headers()
        .get(header::CACHE_CONTROL)
        .expect("downstream cache-control")
        .to_str()
        .expect("cache-control ascii");
    assert_eq!(downstream_cc, "no-store");
    assert_eq!(
        count_session_rows(&directory).await,
        2,
        "downstream verification failure must not add a session row"
    );

    // Step 9: the first issued session cookie restores the expected synthetic identity.
    let keys = snapshot_ring();
    let policy = BrowserSessionPolicy::from_server_config(&config)
        .expect("session policy assembles")
        .expect("configured session policy");
    let sessions = BrowserSessionEvidenceStore::new(&edit, &keys, &policy, &SystemSessionClock);
    let restored = sessions
        .restore_and_touch(&session_cookie)
        .await
        .expect("restore issued session");
    let principal = restored.principal();
    assert_eq!(principal.issuer, issuer);
    assert_eq!(principal.subject, SUBJECT);
    assert!(
        principal
            .groups
            .contains(&format!("{issuer}|synthetic-operators")),
        "issuer-namespaced group survives the round trip"
    );
    edit.read_audit().shutdown().await.expect("audit shutdown");

    // Bounded cleanup: stop accepting first so no new handler can start, then
    // drop the client. The aborted serve task unwinds the router's state.
    server.abort();
    let _ = server.await;
    drop(client);
    println!(
        "verification: login_302=1 wrong_browser_400=1 correct_browser_302=1 replay_400=1 downstream_400=1 restore_ok=1 identity_match=1"
    );
}
