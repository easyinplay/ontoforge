//! Manual IPv4 TLS acceptance of the inert console login runtime:
//! `python crates/ontoforge-server/tests/data/console_login_loopback.py`.
//!
//! One synthetic provider fixture serves discovery, token and JWKS over
//! loopback TLS with temporary certificates. The existing `ConsoleLoginRuntime`
//! drives the legitimate code flow end to end: authorization material, one
//! token exchange, ID-token verification and typed session issuance into a
//! temporary SQLite store, then a restore of the same synthetic identity.
//! No real identity provider, credentials, routes or cookies are involved.

use std::{
    env, fs,
    path::{Path, PathBuf},
    time::Duration,
};

use jsonwebtoken::{Algorithm, EncodingKey, Header, encode, jwk::Jwk};
use ontoforge_auth::session_keys::{SnapshotKey, SnapshotKeyId, SnapshotKeyRing};
use ontoforge_engine::config::parse_server_config;
use ontoforge_expr::rowpred::{AttrValue, Scalar};
use ontoforge_server::console_login::{ConsoleLoginRuntime, ConsoleLoginStart};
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

fn port(variable: &str) -> u16 {
    env::var(variable)
        .expect("run the console_login_loopback.py fixture")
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
epoch = 'b3n27_fixture'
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
    let id = SnapshotKeyId::parse("b3n27-key").unwrap();
    SnapshotKeyRing::new(
        Some(id.clone()),
        vec![SnapshotKey::new(
            id,
            secrecy::SecretBox::new(Box::new([9; 32])),
        )],
    )
    .unwrap()
}

/// Reads the temporary RSA key and publishes its public half for the JWKS listener.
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

/// State, nonce and browser binding of the one legitimate authorization attempt.
fn assert_authorization_material(
    started: &ConsoleLoginStart,
    authorize_port: u16,
) -> (String, String, String) {
    let url = reqwest::Url::parse(started.authorization().expose_url()).unwrap();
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
    (
        params["state"].to_string(),
        params["nonce"].to_string(),
        started.expose_browser_binding().to_owned(),
    )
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

/// Exactly one durable row with the canonical clear principal id and a sealed
/// snapshot free of plaintext identity bytes.
async fn assert_persisted_row(directory: &Path, expected_id: &str) {
    let pool = sqlx::SqlitePool::connect_with(ontoforge_storage::store::sqlite_connect_options(
        &camino::Utf8PathBuf::from_path_buf(directory.join("edit.sqlite")).expect("UTF-8 path"),
    ))
    .await
    .expect("open inspection pool");
    let rows = sqlx::query("SELECT principal_id, snapshot FROM of_browser_session")
        .fetch_all(&pool)
        .await
        .expect("read session rows");
    assert_eq!(rows.len(), 1, "exactly one durable session row");
    let principal_id: Vec<u8> = rows[0].get("principal_id");
    assert_eq!(
        principal_id,
        expected_id.as_bytes().to_vec(),
        "canonical principal id is clear context metadata"
    );
    let snapshot: Vec<u8> = rows[0].get("snapshot");
    assert!(
        !snapshot
            .windows(SUBJECT.len())
            .any(|w| w == SUBJECT.as_bytes()),
        "sealed evidence must not leak plaintext identity"
    );
    pool.close().await;
}

/// The restored evidence carries the intended synthetic issuer, subject,
/// issuer-namespaced groups, typed attributes and token-derived times.
async fn assert_restored_identity(
    sessions: &BrowserSessionEvidenceStore<'_>,
    cookie: &str,
    issuer: &str,
    expected_id: &str,
    now: u64,
) {
    let restored = sessions
        .restore_and_touch(cookie)
        .await
        .expect("restore issued session");
    let principal = restored.principal();
    assert_eq!(principal.issuer, issuer);
    assert_eq!(principal.subject, SUBJECT);
    assert_eq!(principal.id.as_str(), expected_id);
    assert!(
        principal
            .groups
            .contains(&format!("{issuer}|synthetic-operators")),
        "issuer-namespaced group survives the round trip"
    );
    assert!(
        principal
            .groups
            .contains(&format!("{issuer}|synthetic-auditors")),
        "every synthetic group survives the round trip"
    );
    assert!(matches!(
        principal.attrs.get("dept"),
        AttrValue::Scalar(Scalar::String(value)) if value == "synthetic-dept"
    ));
    assert!(matches!(
        principal.attrs.get("level"),
        AttrValue::Scalar(Scalar::Int(7))
    ));
    let times = restored.times();
    assert_eq!(times.token_expires_at, i64::try_from(now + 600).unwrap());
    assert!(
        times.issued_at == i64::try_from(now).unwrap() && times.verified_at >= times.issued_at,
        "evidence times come from the verified synthetic token"
    );
}

#[tokio::test]
#[ignore = "manual loopback TLS: run console_login_loopback.py"]
async fn legitimate_login_persists_and_restores_synthetic_identity() {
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
    let secret_env = "ONTOFORGE_LOGIN_FIXTURE_CLIENT_SECRET";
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
    let runtime = ConsoleLoginRuntime::assemble(
        &config,
        &directory,
        Duration::from_secs(60),
        1,
        &[RETURN_PATH],
    )
    .expect("assemble runtime")
    .expect("fully configured runtime is present");

    // One legitimate authorization attempt over authenticated discovery metadata.
    let started = runtime.begin(RETURN_PATH).await.expect("begin login");
    let (state, nonce, binding) = assert_authorization_material(&started, authorize_port);
    let now = write_token_response(&directory, &encoding, &issuer, &nonce);

    // Temporary SQLite edit store, key ring, policy and clock per caller ownership.
    let edit = EditStore::open(sqlite_settings(&directory.join("edit.sqlite")))
        .await
        .expect("open temporary edit store");
    let keys = snapshot_ring();
    let policy = BrowserSessionPolicy::from_server_config(&config)
        .expect("session policy assembles")
        .expect("configured session policy");
    let sessions = BrowserSessionEvidenceStore::new(&edit, &keys, &policy, &SystemSessionClock);

    // P-01 R11: the production resolver carries the flow. The reference is
    // captured from the fixture's own parsed config and bound against the
    // process environment — behaviorally identical to the ad-hoc closure it
    // replaced (env read at consumption time), so every end-to-end assertion
    // holds unchanged, which is exactly the point of the adoption.
    let secret_reference = ontoforge_server::console_login_secret::ConsoleSecretReference::capture(
        config.console.as_ref().expect("fixture console config"),
    )
    .expect("fixture reference is exactly-one-valid");
    let config_dir = camino::Utf8PathBuf::from_path_buf(directory.clone()).expect("UTF-8 path");
    let completed = runtime
        .complete(
            &state,
            &binding,
            CODE,
            None,
            &sessions,
            secret_reference.resolver(config_dir, |name| env::var(name).ok()),
        )
        .await
        .expect("legitimate synthetic login completes");
    let (session, return_path) = completed.into_parts();
    assert_eq!(return_path, RETURN_PATH);
    let cookie = session.expose_cookie_value().to_owned();
    assert_eq!(
        cookie.len(),
        64,
        "session cookie is hex-encoded secret bytes"
    );

    let expected_id = format!("{issuer}|{SUBJECT}");
    assert_persisted_row(&directory, &expected_id).await;
    assert_restored_identity(&sessions, &cookie, &issuer, &expected_id, now).await;
    edit.read_audit().shutdown().await.expect("audit shutdown");
    println!(
        "verification: begin_ok=1 exchange_ok=1 validation_ok=1 issuance_ok=1 restore_ok=1 identity_match=1"
    );
}
