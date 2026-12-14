//! Offline unit coverage of the unrouted production login handlers: typed
//! extraction, error mapping, denial semantics, ordering guarantees and the
//! unwired tripwire. No listener, no DNS beyond closed-loopback connection
//! refusal, no provider traffic, no fixture.

use super::*;

use std::{
    net::Ipv4Addr,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use axum::{
    body::Body,
    extract::Request,
    http::{StatusCode, header},
};
use camino::{Utf8Path, Utf8PathBuf};
use ontoforge_auth::{
    authn::Authenticator,
    console_discovery::ConsoleClientSecret,
    session_keys::{SnapshotKey, SnapshotKeyId, SnapshotKeyRing},
};
use ontoforge_engine::{
    config::{AuthConfig, parse_server_config},
    sqlite::SqliteEngine,
};
use ontoforge_storage::{
    browser_sessions::BrowserSessionPolicy,
    store::{BackendSettings, EditStore, StoreSettings},
};
use secrecy::SecretBox;
use sqlx::Row as _;

use crate::{
    ServerHost,
    console_login::{ConsoleLoginAssembly, ConsoleLoginError, ConsoleLoginRuntime},
};

// ---------------------------------------------------------------------------
// Extraction: query parsing rules (matrix §3.1), pure functions, no host.
// ---------------------------------------------------------------------------

#[test]
fn query_byte_cap_rejects_over_4096_and_accepts_exactly_4096() {
    // Exactly 4096 bytes: `return=` is 7 bytes, padding fills the rest.
    let padding = "a".repeat(4096 - 7);
    let exact = format!("return={padding}");
    assert_eq!(exact.len(), 4096);
    assert!(
        parse_query_pairs(&exact).is_ok(),
        "exactly 4096 bytes is within the cap"
    );
    let mut over = exact;
    over.push('a');
    assert_eq!(over.len(), 4097);
    assert_eq!(
        parse_query_pairs(&over).err(),
        Some(ExtractionMalformed),
        "4097 bytes exceeds the aggregate query cap"
    );
}

#[test]
fn query_segment_count_cap_rejects_over_64_and_accepts_exactly_64() {
    let exact: Vec<&str> = (0..64).map(|_| "u=v").collect();
    let exact = exact.join("&");
    assert!(
        parse_query_pairs(&exact).is_ok(),
        "exactly 64 segments is within the cap"
    );
    let over = format!("{exact}&u=v");
    assert_eq!(
        parse_query_pairs(&over).err(),
        Some(ExtractionMalformed),
        "65 segments exceeds the count cap"
    );
}

#[test]
fn empty_and_keyless_segments_are_malformed() {
    for query in [
        "return=/console&&x=1",
        "return=/console&",
        "&return=/console",
        "return=/console&keyless",
        "",
    ] {
        assert_eq!(
            parse_query_pairs(query).err(),
            Some(ExtractionMalformed),
            "empty or keyless segment must be malformed: {query:?}"
        );
    }
}

#[test]
fn value_decoding_decodes_percent_exactly_once() {
    let pairs = parse_query_pairs("return=%2520").expect("valid encoding");
    assert_eq!(
        pairs[0].1, "%20",
        "decoding happens exactly once, never recursively"
    );
    let pairs = parse_query_pairs("return=%2B").expect("encoded plus decodes");
    assert_eq!(
        pairs[0].1, "+",
        "%2B is the compliant encoding of data plus"
    );
}

#[test]
fn malformed_percent_sequences_are_rejected() {
    for query in ["return=%2", "return=%zz", "return=%", "return=a%"] {
        assert_eq!(
            parse_query_pairs(query).err(),
            Some(ExtractionMalformed),
            "malformed percent sequence must reject: {query:?}"
        );
    }
}

#[test]
fn decoded_values_must_be_valid_utf8() {
    assert_eq!(
        parse_query_pairs("return=%ff").err(),
        Some(ExtractionMalformed),
        "%ff is not valid UTF-8"
    );
    assert!(
        parse_query_pairs("return=%c3%a9").is_ok(),
        "%c3%a9 is valid UTF-8 (é)"
    );
}

#[test]
fn raw_plus_in_values_is_rejected_per_divergence_9_1() {
    assert_eq!(
        parse_query_pairs("code=synthetic-code+&state=x").err(),
        Some(ExtractionMalformed),
        "raw + is extraction-malformed — divergence §9.1, never silent form-vs-literal decoding"
    );
    assert!(
        parse_query_pairs("code=synthetic-code%2B%26&state=x").is_ok(),
        "compliant percent-encoded plus/ampersand parses"
    );
}

#[test]
fn keys_are_never_percent_decoded() {
    // ret%75rn decodes to "return" if keys were decoded — it must stay unknown.
    let pairs = parse_query_pairs("ret%75rn=/console").expect("valid syntax");
    assert_eq!(pairs[0].0, "ret%75rn", "the key remains raw bytes");
    assert_eq!(
        extract_login(Some("ret%75rn=/console")).err(),
        Some(ExtractionMalformed),
        "a percent-encoded key is an unknown parameter, so no return is found"
    );
}

// ---------------------------------------------------------------------------
// Extraction: login position (E-11).
// ---------------------------------------------------------------------------

#[test]
fn login_extraction_requires_exactly_one_return() {
    assert_eq!(
        extract_login(None).err(),
        Some(ExtractionMalformed),
        "absent query string is malformed"
    );
    assert_eq!(
        extract_login(Some("other=1")).err(),
        Some(ExtractionMalformed),
        "missing return is malformed"
    );
    assert_eq!(
        extract_login(Some("return=/a&return=/b")).err(),
        Some(ExtractionMalformed),
        "duplicate return is malformed even when distinct"
    );
    assert_eq!(
        extract_login(Some("return=/console&return=/console")).err(),
        Some(ExtractionMalformed),
        "byte-identical duplicates are malformed — never first-match-wins"
    );
    assert_eq!(
        extract_login(Some("return=/console")).as_deref(),
        Ok("/console"),
        "exactly one return extracts verbatim"
    );
}

#[test]
fn login_extraction_passes_the_value_verbatim_without_allowlist_validation() {
    // Extraction never validates against the allowlist — that is the runtime's
    // exact-match classification through the InvalidReturn variant (E-06).
    assert_eq!(
        extract_login(Some("return=")).as_deref(),
        Ok(""),
        "an empty value is present and decodable — passed verbatim, not malformed"
    );
    assert_eq!(
        extract_login(Some("return=https%3A%2F%2Fevil.example")).as_deref(),
        Ok("https://evil.example"),
        "out-of-allowlist values extract fine — the runtime owns the allowlist class"
    );
}

#[test]
fn login_extraction_ignores_unknown_keys_including_duplicates() {
    assert_eq!(
        extract_login(Some("return=/console&foo=1&foo=1&foo=2")).as_deref(),
        Ok("/console"),
        "unknown keys and their duplicates are ignored"
    );
}

// ---------------------------------------------------------------------------
// Extraction: callback position query rules (E-12).
// ---------------------------------------------------------------------------

fn binding_cookie() -> Vec<Vec<u8>> {
    vec![format!("{}=abc", crate::console_login_response::BINDING_COOKIE_NAME).into_bytes()]
}

fn binding_cookie_refs(values: &[Vec<u8>]) -> Vec<&[u8]> {
    values.iter().map(Vec::as_slice).collect()
}

#[test]
fn callback_requires_state_in_all_cases() {
    let cookies = binding_cookie();
    let refs = binding_cookie_refs(&cookies);
    assert_eq!(
        extract_callback(Some("code=c"), &refs).err(),
        Some(ExtractionMalformed),
        "absent state is malformed even with a valid code"
    );
    assert_eq!(
        extract_callback(Some("error=access_denied"), &refs).err(),
        Some(ExtractionMalformed),
        "absent state is malformed even with error present"
    );
    assert_eq!(
        extract_callback(None, &refs).err(),
        Some(ExtractionMalformed),
        "absent query string is malformed"
    );
    assert_eq!(
        extract_callback(Some("state=a&state=b&code=c"), &refs).err(),
        Some(ExtractionMalformed),
        "duplicate state is malformed"
    );
}

#[test]
fn callback_error_presence_selects_denied_with_code_optional() {
    let cookies = binding_cookie();
    let refs = binding_cookie_refs(&cookies);
    let input = extract_callback(Some("state=s&error=access_denied"), &refs).expect("denied shape");
    assert!(
        matches!(input.outcome, CallbackOutcome::Denied),
        "error presence alone selects Denied"
    );
    let input =
        extract_callback(Some("state=s&error=access_denied&code=c"), &refs).expect("denied shape");
    assert!(
        matches!(input.outcome, CallbackOutcome::Denied),
        "error precedence: code present alongside is ignored"
    );
    let input = extract_callback(Some("state=s&error="), &refs).expect("empty error value");
    assert!(
        matches!(input.outcome, CallbackOutcome::Denied),
        "empty error value is still presence"
    );
}

#[test]
fn callback_without_error_requires_exactly_one_code() {
    let cookies = binding_cookie();
    let refs = binding_cookie_refs(&cookies);
    assert_eq!(
        extract_callback(Some("state=s"), &refs).err(),
        Some(ExtractionMalformed),
        "absent code without error is malformed"
    );
    assert_eq!(
        extract_callback(Some("state=s&code=a&code=b"), &refs).err(),
        Some(ExtractionMalformed),
        "duplicate code is malformed"
    );
    assert_eq!(
        extract_callback(Some("state=s&error=e&code=a&code=a"), &refs).err(),
        Some(ExtractionMalformed),
        "duplicate code is malformed even when error presence would ignore it"
    );
    assert_eq!(
        extract_callback(Some("state=s&error=a&error=b"), &refs).err(),
        Some(ExtractionMalformed),
        "duplicate error is malformed"
    );
    let input = extract_callback(Some("state=s&code=c"), &refs).expect("code shape");
    match &input.outcome {
        CallbackOutcome::Code(code) => assert_eq!(code, "c"),
        CallbackOutcome::Denied => panic!("code shape expected"),
    }
    assert_eq!(input.state, "s");
}

#[test]
fn callback_ignores_real_provider_unknown_keys() {
    let cookies = binding_cookie();
    let refs = binding_cookie_refs(&cookies);
    // Keycloak appends session_state and iss to callback redirects.
    let input = extract_callback(
        Some("state=s&code=c&session_state=abc-def&iss=https%3A%2F%2Fidp.example%2Ftenant"),
        &refs,
    )
    .expect("provider-appended unknown keys are ignored");
    assert_eq!(input.state, "s");
    let input = extract_callback(
        Some("state=s&error=access_denied&session_state=x&session_state=y"),
        &refs,
    )
    .expect("unknown duplicates ignored in denied shape too");
    assert!(matches!(input.outcome, CallbackOutcome::Denied));
}

// ---------------------------------------------------------------------------
// Extraction: binding cookie rules (§3.2).
// ---------------------------------------------------------------------------

fn callback_query() -> &'static str {
    "state=s&code=c"
}

fn extract_with_cookies(values: &[&[u8]]) -> Result<CallbackInput, ExtractionMalformed> {
    extract_callback(Some(callback_query()), values)
}

#[test]
fn cookie_header_count_cap_rejects_over_four_values() {
    let binding =
        format!("{}=abc", crate::console_login_response::BINDING_COOKIE_NAME).into_bytes();
    let pad: Vec<u8> = b"a=b".to_vec();
    let values: Vec<&[u8]> = vec![
        pad.as_slice(),
        pad.as_slice(),
        pad.as_slice(),
        pad.as_slice(),
        binding.as_slice(),
    ];
    assert_eq!(
        extract_with_cookies(&values).err(),
        Some(ExtractionMalformed),
        "five cookie header values exceeds the count cap"
    );
    let within: Vec<&[u8]> = vec![
        pad.as_slice(),
        pad.as_slice(),
        pad.as_slice(),
        binding.as_slice(),
    ];
    assert!(
        extract_with_cookies(&within).is_ok(),
        "four header values is within the cap"
    );
}

#[test]
fn cookie_aggregate_byte_cap_rejects_over_16384() {
    let filler = format!("pad={}", "x".repeat(16384));
    let binding =
        format!("{}=abc", crate::console_login_response::BINDING_COOKIE_NAME).into_bytes();
    let values: Vec<&[u8]> = vec![filler.as_bytes(), binding.as_slice()];
    assert_eq!(
        extract_with_cookies(&values).err(),
        Some(ExtractionMalformed),
        "aggregate beyond 16384 bytes is malformed"
    );
}

#[test]
fn cookie_byte_class_rejects_control_and_high_bytes() {
    for byte in [0x00u8, 0x0a, 0x0d, 0x7f, 0x80] {
        let mut raw =
            format!("{}=abc", crate::console_login_response::BINDING_COOKIE_NAME).into_bytes();
        raw.push(byte);
        let values: Vec<&[u8]> = vec![raw.as_slice()];
        assert_eq!(
            extract_with_cookies(&values).err(),
            Some(ExtractionMalformed),
            "byte {byte:#x} is outside the carrier byte class"
        );
    }
    let mut tabbed =
        format!("{}=abc", crate::console_login_response::BINDING_COOKIE_NAME).into_bytes();
    tabbed.insert(0, b'\t');
    let values: Vec<&[u8]> = vec![tabbed.as_slice()];
    assert!(
        extract_with_cookies(&values).is_ok(),
        "horizontal tab is inside the carrier byte class (trimmed as OWS)"
    );
}

#[test]
fn bare_binding_name_segment_is_malformed_other_bare_segments_skipped() {
    let bare = format!(
        "a=1; {}; b=2",
        crate::console_login_response::BINDING_COOKIE_NAME
    )
    .into_bytes();
    let values: Vec<&[u8]> = vec![bare.as_slice()];
    assert_eq!(
        extract_with_cookies(&values).err(),
        Some(ExtractionMalformed),
        "a bare segment byte-equal to the binding name is malformed"
    );
    let with_bare_unknown = format!(
        "a=1; bareunknown; {}=abc; c",
        crate::console_login_response::BINDING_COOKIE_NAME
    )
    .into_bytes();
    let values: Vec<&[u8]> = vec![with_bare_unknown.as_slice()];
    assert!(
        extract_with_cookies(&values).is_ok(),
        "bare segments of other names are skipped"
    );
}

#[test]
fn binding_name_matching_is_exact_bytes_after_single_segment_trim() {
    let exact = format!(
        "other=1;  {}=abc  ",
        crate::console_login_response::BINDING_COOKIE_NAME
    )
    .into_bytes();
    let values: Vec<&[u8]> = vec![exact.as_slice()];
    let input = extract_with_cookies(&values).expect("OWS-padded segment trims once and matches");
    assert_eq!(input.binding, "abc");

    let padded_name = format!(
        "{} =abc",
        crate::console_login_response::BINDING_COOKIE_NAME
    )
    .into_bytes();
    let values: Vec<&[u8]> = vec![padded_name.as_slice()];
    assert_eq!(
        extract_with_cookies(&values).err(),
        Some(ExtractionMalformed),
        "interior padding before = makes the name not match — the segment is ignored as unknown, so no binding is found"
    );

    let lowercase = format!(
        "{}=abc",
        crate::console_login_response::BINDING_COOKIE_NAME.to_lowercase()
    )
    .into_bytes();
    let values: Vec<&[u8]> = vec![lowercase.as_slice()];
    assert_eq!(
        extract_with_cookies(&values).err(),
        Some(ExtractionMalformed),
        "name matching is case-sensitive exact bytes"
    );

    let prefixed = format!(
        "x{}=abc",
        crate::console_login_response::BINDING_COOKIE_NAME
    )
    .into_bytes();
    let values: Vec<&[u8]> = vec![prefixed.as_slice()];
    assert_eq!(
        extract_with_cookies(&values).err(),
        Some(ExtractionMalformed),
        "a merely-containing name does not match"
    );
}

#[test]
fn duplicate_binding_across_or_within_headers_is_malformed() {
    let one = format!("{}=abc", crate::console_login_response::BINDING_COOKIE_NAME).into_bytes();
    let two = format!("{}=abc", crate::console_login_response::BINDING_COOKIE_NAME).into_bytes();
    let across: Vec<&[u8]> = vec![one.as_slice(), two.as_slice()];
    assert_eq!(
        extract_with_cookies(&across).err(),
        Some(ExtractionMalformed),
        "duplicate binding across header values is malformed even byte-identical — never first-match-wins"
    );
    let within = format!(
        "{}=abc; {}=def",
        crate::console_login_response::BINDING_COOKIE_NAME,
        crate::console_login_response::BINDING_COOKIE_NAME
    )
    .into_bytes();
    let values: Vec<&[u8]> = vec![within.as_slice()];
    assert_eq!(
        extract_with_cookies(&values).err(),
        Some(ExtractionMalformed),
        "duplicate binding within one header value is malformed"
    );
}

#[test]
fn multiple_cookie_headers_merge_and_other_cookies_are_ignored() {
    let first = b"other=1; __Host-of_session=sessionvalue".to_vec();
    let second = format!(
        "{}=abc; another=2",
        crate::console_login_response::BINDING_COOKIE_NAME
    )
    .into_bytes();
    let values: Vec<&[u8]> = vec![first.as_slice(), second.as_slice()];
    let input = extract_with_cookies(&values)
        .expect("intermediaries may split cookie headers; all values are scanned");
    assert_eq!(
        input.binding, "abc",
        "the binding is found across header lines"
    );
}

#[test]
fn binding_value_is_opaque_verbatim_ascii() {
    // Extraction performs no semantic validation: not hex, not 64 chars, even
    // empty — the runtime's tokens::parse owns semantics and rejects into the
    // same wire cluster.
    for value in ["not-a-binding", "", "abc=def"] {
        let raw = format!(
            "{}={value}",
            crate::console_login_response::BINDING_COOKIE_NAME
        )
        .into_bytes();
        let values: Vec<&[u8]> = vec![raw.as_slice()];
        let input = extract_with_cookies(values.as_slice())
            .expect("value passes verbatim without semantic validation");
        assert_eq!(input.binding, value);
    }
}

#[test]
fn absent_binding_cookie_is_malformed_in_all_outcome_shapes() {
    let empty: Vec<&[u8]> = vec![];
    assert_eq!(
        extract_callback(Some("state=s&code=c"), &empty).err(),
        Some(ExtractionMalformed),
        "missing binding is malformed in the code shape"
    );
    assert_eq!(
        extract_callback(Some("state=s&error=access_denied"), &empty).err(),
        Some(ExtractionMalformed),
        "missing binding is malformed in the denied shape — extraction failure can never reach the runtime, so a request without the binding never produces 403"
    );
}

// ---------------------------------------------------------------------------
// Handler-level coverage. Hosts are constructed per the session_key_bootstrap
// idiom; runtimes point discovery at a closed loopback port — connection
// refusal is fast and deterministic offline, and any refusal mode lands in
// the same DiscoveryUnavailable classification these tests assert.
// ---------------------------------------------------------------------------

const LOGIN_ERROR_BODY: &str = r#"{"code":"LOGIN_FAILED"}"#;
const DENIED_BODY: &str = r#"{"code":"LOGIN_DENIED"}"#;
const UNAVAILABLE_BODY: &str = r#"{"code":"LOGIN_UNAVAILABLE"}"#;
const INVALID_REQUEST_BODY: &str = r#"{"code":"INVALID_REQUEST"}"#;
const INVALID_RETURN_BODY: &str = r#"{"code":"INVALID_RETURN_URL"}"#;

fn closed_port() -> u16 {
    let listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("bind probe");
    let port = listener.local_addr().expect("probe addr").port();
    drop(listener);
    port
}

fn settings(port: u16) -> String {
    format!(
        r#"
[[auth.oidc]]
issuer = "https://127.0.0.1:{port}/tenant"
audience = "api"
jwks_uri = "https://127.0.0.1:{port}/jwks"
groups_claim = "teams"

[console]
issuer = "https://127.0.0.1:{port}/tenant"
client_id = "handler-test-client"
client_secret_file = "missing-private-secret"
discovery_allowed_ips = ["127.0.0.1"]

[console.token_transport]
origin = "https://127.0.0.1:{port}"
allowed_ips = ["127.0.0.1"]

[console.jwks_transport]
allowed_ips = ["127.0.0.1"]

[browser_request_proof]
origin = "https://private-browser.invalid"
csrf_key_file = "missing-private-csrf"

[browser_session_policy]
epoch = "handler_test_epoch"
idle_seconds = 120
absolute_seconds = 900
"#
    )
}

fn runtime(port: u16) -> ConsoleLoginRuntime {
    let cfg = parse_server_config(&settings(port)).expect("handler test config parses");
    ConsoleLoginRuntime::assemble(
        &cfg,
        std::path::Path::new("unused"),
        Duration::from_secs(60),
        8,
        &["/console"],
    )
    .expect("assembly validates")
    .expect("complete opt-in produces a runtime")
}

fn ring() -> SnapshotKeyRing {
    let id = SnapshotKeyId::parse("test").expect("static key id");
    SnapshotKeyRing::new(
        Some(id.clone()),
        vec![SnapshotKey::new(id, SecretBox::new(Box::new([7; 32])))],
    )
    .expect("static ring")
}

async fn bare_host(root: &Utf8Path) -> ServerHost<SqliteEngine> {
    let store = EditStore::open(StoreSettings {
        backend: BackendSettings::Sqlite {
            path: root.join("edit.sqlite"),
        },
        lock_timeout: Duration::from_secs(3),
        probe_timeout: Duration::from_secs(3),
        trino_catalog: None,
    })
    .await
    .expect("fixture store");
    let config: AuthConfig = serde_json::from_str("{}").expect("empty auth config");
    let auth = Authenticator::from_config(&config, root).expect("fixture auth");
    ServerHost::new(
        Arc::new(store),
        Arc::new(SqliteEngine::in_memory().await.expect("in-memory engine")),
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

/// A Complete-assembly host whose runtime discovery points at a closed port,
/// carrying keys and the matching session policy. Returns the host, the
/// tempdir guard and the store path for row counting.
async fn complete_host() -> (
    Arc<ServerHost<SqliteEngine>>,
    tempfile::TempDir,
    Utf8PathBuf,
) {
    let (dir, root) = directory();
    let cfg = parse_server_config(&settings(closed_port())).expect("config parses");
    let runtime = ConsoleLoginRuntime::assemble(
        &cfg,
        std::path::Path::new("unused"),
        Duration::from_secs(60),
        8,
        &["/console"],
    )
    .expect("assembly validates")
    .expect("complete runtime");
    let policy = BrowserSessionPolicy::from_server_config(&cfg)
        .expect("policy assembles")
        .expect("configured policy");
    let mut host = bare_host(&root).await;
    host.browser_session_keys = Some(ring());
    host.browser_session_policy = Some(policy);
    host.console_login_assembly = ConsoleLoginAssembly::Complete(Box::new(runtime));
    (Arc::new(host), dir, root)
}

fn get(uri: &str) -> Request {
    Request::builder()
        .uri(uri)
        .body(Body::empty())
        .expect("request builds")
}

fn get_with_cookie(uri: &str, cookie: &str) -> Request {
    Request::builder()
        .uri(uri)
        .header(header::COOKIE, cookie)
        .body(Body::empty())
        .expect("request builds")
}

async fn body_bytes(response: axum::response::Response) -> Vec<u8> {
    axum::body::to_bytes(response.into_body(), 4096)
        .await
        .expect("static body reads")
        .to_vec()
}

/// The decision-A sweep shared by every handler test: any response these
/// handlers produce through error paths carries zero `Set-Cookie` of any name
/// and `Cache-Control: no-store`.
fn assert_error_wire_shape(response: &axum::response::Response) {
    assert!(
        response.headers().get(header::SET_COOKIE).is_none(),
        "zero Set-Cookie headers of any name"
    );
    assert_eq!(
        response
            .headers()
            .get(header::CACHE_CONTROL)
            .expect("cache-control present")
            .to_str()
            .expect("cache-control ascii"),
        "no-store"
    );
}

fn panicking_resolver() -> impl FnOnce() -> Option<ConsoleClientSecret> + Send {
    || -> Option<ConsoleClientSecret> { panic!("secret resolution must not run on this path") }
}

async fn count_session_rows(root: &Utf8Path) -> i64 {
    let pool = sqlx::SqlitePool::connect_with(ontoforge_storage::store::sqlite_connect_options(
        &root.join("edit.sqlite"),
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

/// Stages one valid pending attempt through the runtime's in-crate test seam —
/// the same boundary `begin` writes and `complete` consumes first.
fn stage_attempt(host: &ServerHost<SqliteEngine>) -> (String, String) {
    let runtime = host
        .console_login_assembly
        .runtime()
        .expect("complete host carries a runtime");
    let attempt = runtime
        .pending_for_test()
        .begin_at("/console", Instant::now())
        .expect("staging an allowlisted attempt");
    (
        attempt.expose_state().to_owned(),
        attempt.expose_pre_login_cookie().to_owned(),
    )
}

fn wrong_binding_of(binding: &str) -> String {
    let digit = if binding.starts_with('0') { '1' } else { '0' };
    format!("{digit}{}", &binding[1..])
}

fn callback_uri(state: &str, outcome: &str) -> String {
    format!("/api/auth/callback?state={state}&{outcome}")
}

fn binding_cookie_header(binding: &str) -> String {
    format!(
        "{}={binding}",
        crate::console_login_response::BINDING_COOKIE_NAME
    )
}

// ---------------------------------------------------------------------------
// Pure mapping tables: the complete E-table pinned offline variant-by-variant,
// including arms whose live triggering paths require listeners P-03 owns.
// ---------------------------------------------------------------------------

#[tokio::test]
async fn map_login_error_pins_every_variant() {
    for (variant, status, body) in [
        (
            ConsoleLoginError::InvalidReturn,
            StatusCode::BAD_REQUEST,
            INVALID_RETURN_BODY,
        ),
        (
            ConsoleLoginError::AuthorizationRejected,
            StatusCode::SERVICE_UNAVAILABLE,
            UNAVAILABLE_BODY,
        ),
        (
            ConsoleLoginError::DiscoveryUnavailable,
            StatusCode::SERVICE_UNAVAILABLE,
            UNAVAILABLE_BODY,
        ),
        (
            ConsoleLoginError::PendingUnavailable,
            StatusCode::SERVICE_UNAVAILABLE,
            UNAVAILABLE_BODY,
        ),
        (
            ConsoleLoginError::InvalidConfiguration,
            StatusCode::SERVICE_UNAVAILABLE,
            UNAVAILABLE_BODY,
        ),
        (
            ConsoleLoginError::CallbackRejected,
            StatusCode::SERVICE_UNAVAILABLE,
            UNAVAILABLE_BODY,
        ),
        (
            ConsoleLoginError::CredentialUnavailable,
            StatusCode::SERVICE_UNAVAILABLE,
            UNAVAILABLE_BODY,
        ),
        (
            ConsoleLoginError::TokenExchangeFailed,
            StatusCode::SERVICE_UNAVAILABLE,
            UNAVAILABLE_BODY,
        ),
        (
            ConsoleLoginError::VerificationFailed,
            StatusCode::SERVICE_UNAVAILABLE,
            UNAVAILABLE_BODY,
        ),
        (
            ConsoleLoginError::SessionIssuanceFailed,
            StatusCode::SERVICE_UNAVAILABLE,
            UNAVAILABLE_BODY,
        ),
        (
            ConsoleLoginError::IssuanceDenied,
            StatusCode::SERVICE_UNAVAILABLE,
            UNAVAILABLE_BODY,
        ),
    ] {
        let response = map_login_error(variant);
        assert_eq!(response.status(), status, "{variant:?}");
        assert_error_wire_shape(&response);
        assert_eq!(body_bytes(response).await, body.as_bytes(), "{variant:?}");
    }
}

#[tokio::test]
async fn map_callback_error_pins_every_variant() {
    for (variant, status, body) in [
        (
            ConsoleLoginError::CallbackRejected,
            StatusCode::BAD_REQUEST,
            LOGIN_ERROR_BODY,
        ),
        (
            ConsoleLoginError::PendingUnavailable,
            StatusCode::BAD_REQUEST,
            LOGIN_ERROR_BODY,
        ),
        (
            ConsoleLoginError::VerificationFailed,
            StatusCode::BAD_REQUEST,
            LOGIN_ERROR_BODY,
        ),
        (
            ConsoleLoginError::AuthorizationRejected,
            StatusCode::FORBIDDEN,
            DENIED_BODY,
        ),
        (
            ConsoleLoginError::DiscoveryUnavailable,
            StatusCode::SERVICE_UNAVAILABLE,
            UNAVAILABLE_BODY,
        ),
        (
            ConsoleLoginError::CredentialUnavailable,
            StatusCode::SERVICE_UNAVAILABLE,
            UNAVAILABLE_BODY,
        ),
        (
            ConsoleLoginError::TokenExchangeFailed,
            StatusCode::SERVICE_UNAVAILABLE,
            UNAVAILABLE_BODY,
        ),
        (
            ConsoleLoginError::SessionIssuanceFailed,
            StatusCode::SERVICE_UNAVAILABLE,
            UNAVAILABLE_BODY,
        ),
        // D-01 point 2: the issuance-position disabled-principal refusal shares
        // the 403 LOGIN_DENIED wire shape with the E-03 IdP denial — both are
        // post-validation access refusals, unprobable by construction.
        (
            ConsoleLoginError::IssuanceDenied,
            StatusCode::FORBIDDEN,
            DENIED_BODY,
        ),
        (
            ConsoleLoginError::InvalidConfiguration,
            StatusCode::SERVICE_UNAVAILABLE,
            UNAVAILABLE_BODY,
        ),
        (
            ConsoleLoginError::InvalidReturn,
            StatusCode::SERVICE_UNAVAILABLE,
            UNAVAILABLE_BODY,
        ),
    ] {
        let response = map_callback_error(variant);
        assert_eq!(response.status(), status, "{variant:?}");
        assert_error_wire_shape(&response);
        assert_eq!(body_bytes(response).await, body.as_bytes(), "{variant:?}");
    }
}

// ---------------------------------------------------------------------------
// Login handler.
// ---------------------------------------------------------------------------

#[tokio::test]
async fn login_extraction_failures_compose_invalid_request_never_invalid_return_url() {
    let (host, _dir, _root) = complete_host().await;
    for uri in [
        "/api/auth/login",
        "/api/auth/login?other=1",
        "/api/auth/login?return=/a&return=/b",
        "/api/auth/login?return=%zz",
        "/api/auth/login?return=/console&",
    ] {
        let response = login(axum::extract::State(Arc::clone(&host)), get(uri)).await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{uri}");
        assert_error_wire_shape(&response);
        assert_eq!(
            body_bytes(response).await,
            INVALID_REQUEST_BODY.as_bytes(),
            "E-11: malformed login extraction carries the generic code, never INVALID_RETURN_URL — {uri}"
        );
    }
}

#[tokio::test]
async fn login_oversized_query_is_invalid_request() {
    let (host, _dir, _root) = complete_host().await;
    let padding = "a".repeat(4096);
    let uri = format!("/api/auth/login?return={padding}");
    let response = login(axum::extract::State(Arc::clone(&host)), get(&uri)).await;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert_error_wire_shape(&response);
    assert_eq!(body_bytes(response).await, INVALID_REQUEST_BODY.as_bytes());
}

#[tokio::test]
async fn login_discovery_unavailable_is_login_unavailable() {
    let (host, _dir, _root) = complete_host().await;
    let response = login(
        axum::extract::State(Arc::clone(&host)),
        get("/api/auth/login?return=/console"),
    )
    .await;
    assert_eq!(
        response.status(),
        StatusCode::SERVICE_UNAVAILABLE,
        "E-02: closed-port discovery refusal is the infrastructure bucket"
    );
    assert_error_wire_shape(&response);
    assert_eq!(body_bytes(response).await, UNAVAILABLE_BODY.as_bytes());
}

#[tokio::test]
async fn login_assembly_absent_is_defensive_unavailable() {
    let (dir, root) = directory();
    let host = Arc::new(bare_host(&root).await);
    let response = login(
        axum::extract::State(host),
        get("/api/auth/login?return=/console"),
    )
    .await;
    assert_eq!(
        response.status(),
        StatusCode::SERVICE_UNAVAILABLE,
        "the handler never assumes Complete — defensive 503"
    );
    assert_error_wire_shape(&response);
    assert_eq!(body_bytes(response).await, UNAVAILABLE_BODY.as_bytes());
    drop(dir);
}

#[tokio::test]
async fn login_assembly_discovery_only_is_defensive_unavailable() {
    let (dir, root) = directory();
    let port = closed_port();
    let mut cfg = parse_server_config(&settings(port)).expect("config parses");
    // A partial opt-in: dropping the request-proof section leaves discovery
    // configured but the login prerequisites incomplete, so assembly preserves
    // the provider without a runtime.
    cfg.browser_request_proof = None;
    let assembly = ConsoleLoginRuntime::assemble_with_discovery(
        &cfg,
        std::path::Path::new("unused"),
        Duration::from_secs(60),
        8,
        &["/console"],
    )
    .expect("assembly validates");
    let discovery = match assembly {
        ConsoleLoginAssembly::Complete(_) => panic!("mutated config must be a partial opt-in"),
        ConsoleLoginAssembly::DiscoveryOnly(provider) => provider,
        ConsoleLoginAssembly::Absent => panic!("console section present"),
    };
    let mut host = bare_host(&root).await;
    host.console_login_assembly = ConsoleLoginAssembly::DiscoveryOnly(discovery);
    let host = Arc::new(host);
    let response = login(
        axum::extract::State(host),
        get("/api/auth/login?return=/console"),
    )
    .await;
    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_error_wire_shape(&response);
    assert_eq!(body_bytes(response).await, UNAVAILABLE_BODY.as_bytes());
    drop(dir);
}

// ---------------------------------------------------------------------------
// Callback handler: extraction failures never reach the runtime.
// ---------------------------------------------------------------------------

#[tokio::test]
async fn callback_extraction_failures_are_cluster_and_never_touch_the_runtime() {
    let (host, _dir, _root) = complete_host().await;
    // No attempt is staged for any of these: the never-staged state plus the
    // panicking resolver together prove the runtime was never reached — no
    // consumption attempt, no secret read.
    let binding = "0".repeat(64);
    let cookie = binding_cookie_header(&binding);
    for (uri, with_cookie) in [
        ("/api/auth/callback", true),
        ("/api/auth/callback?code=c", true),
        ("/api/auth/callback?state=s", true),
        ("/api/auth/callback?state=s&code=a&code=b", true),
        ("/api/auth/callback?state=a&state=b&code=c", true),
        ("/api/auth/callback?state=s&code=c", false),
        ("/api/auth/callback?state=s&code=c&error=%zz", true),
    ] {
        let request = if with_cookie {
            get_with_cookie(uri, &cookie)
        } else {
            get(uri)
        };
        let response = callback(
            axum::extract::State(Arc::clone(&host)),
            request,
            panicking_resolver(),
        )
        .await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{uri}");
        assert_error_wire_shape(&response);
        assert_eq!(
            body_bytes(response).await,
            LOGIN_ERROR_BODY.as_bytes(),
            "E-12: malformed callback input joins the rejection cluster — {uri}"
        );
    }
}

// ---------------------------------------------------------------------------
// Callback handler: the byte-indistinguishability cluster invariant.
// ---------------------------------------------------------------------------

#[tokio::test]
async fn rejection_cluster_is_byte_indistinguishable_across_distinct_inputs() {
    let (host, _dir, _root) = complete_host().await;
    let (state, binding) = stage_attempt(&host);

    // Input 1 — malformed extraction: duplicate code keys.
    let malformed = callback(
        axum::extract::State(Arc::clone(&host)),
        get_with_cookie(
            &format!("/api/auth/callback?state={state}&code=a&code=b"),
            &binding_cookie_header(&binding),
        ),
        panicking_resolver(),
    )
    .await;

    // Input 2 — well-formed but unknown state (validation rejection).
    let unknown_state = callback(
        axum::extract::State(Arc::clone(&host)),
        get_with_cookie(
            &format!("/api/auth/callback?state={}&code=c", "f".repeat(64)),
            &binding_cookie_header(&binding),
        ),
        panicking_resolver(),
    )
    .await;

    // Input 3 — correct state, wrong binding (validation rejection).
    let wrong_binding = callback(
        axum::extract::State(Arc::clone(&host)),
        get_with_cookie(
            &format!("/api/auth/callback?state={state}&code=c"),
            &binding_cookie_header(&wrong_binding_of(&binding)),
        ),
        panicking_resolver(),
    )
    .await;

    // Consume the staged attempt through the seam, then input 4 — replay.
    host.console_login_assembly
        .runtime()
        .expect("runtime")
        .pending_for_test()
        .consume_at(&state, &binding, Instant::now())
        .expect("staged attempt consumes once");
    let replay = callback(
        axum::extract::State(Arc::clone(&host)),
        get_with_cookie(
            &format!("/api/auth/callback?state={state}&code=c"),
            &binding_cookie_header(&binding),
        ),
        panicking_resolver(),
    )
    .await;

    let mut wires = Vec::new();
    for (label, response) in [
        ("malformed", malformed),
        ("unknown-state", unknown_state),
        ("wrong-binding", wrong_binding),
        ("replay", replay),
    ] {
        assert_eq!(
            response.status(),
            StatusCode::BAD_REQUEST,
            "{label} joins the cluster at 400"
        );
        assert_error_wire_shape(&response);
        wires.push((label, body_bytes(response).await));
    }
    for (label, body) in &wires {
        assert_eq!(
            body,
            LOGIN_ERROR_BODY.as_bytes(),
            "{label}: cluster bodies are byte-identical — no state/binding oracle (matrix §3.3)"
        );
    }
    assert!(
        wires.windows(2).all(|pair| pair[0].1 == pair[1].1),
        "four distinct triggering inputs produce byte-identical response bodies"
    );
}

// ---------------------------------------------------------------------------
// Callback handler: wrong-binding survival and replay.
// ---------------------------------------------------------------------------

#[tokio::test]
async fn wrong_binding_rejects_without_session_row_and_the_attempt_survives() {
    let (host, _dir, root) = complete_host().await;
    let (state, binding) = stage_attempt(&host);
    let response = callback(
        axum::extract::State(Arc::clone(&host)),
        get_with_cookie(
            &format!("/api/auth/callback?state={state}&code=c"),
            &binding_cookie_header(&wrong_binding_of(&binding)),
        ),
        panicking_resolver(),
    )
    .await;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert_error_wire_shape(&response);
    assert_eq!(body_bytes(response).await, LOGIN_ERROR_BODY.as_bytes());
    assert_eq!(
        count_session_rows(&root).await,
        0,
        "rejection issues no session row"
    );
    assert!(
        host.console_login_assembly
            .runtime()
            .expect("runtime")
            .pending_for_test()
            .consume_at(&state, &binding, Instant::now())
            .is_ok(),
        "the legitimate attempt survives the wrong-binding rejection"
    );
}

#[tokio::test]
async fn replayed_callback_rejects_with_the_cluster_and_no_row() {
    let (host, _dir, root) = complete_host().await;
    let (state, binding) = stage_attempt(&host);
    host.console_login_assembly
        .runtime()
        .expect("runtime")
        .pending_for_test()
        .consume_at(&state, &binding, Instant::now())
        .expect("first consumption succeeds");
    let response = callback(
        axum::extract::State(Arc::clone(&host)),
        get_with_cookie(
            &format!("/api/auth/callback?state={state}&code=c"),
            &binding_cookie_header(&binding),
        ),
        panicking_resolver(),
    )
    .await;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert_error_wire_shape(&response);
    assert_eq!(body_bytes(response).await, LOGIN_ERROR_BODY.as_bytes());
    assert_eq!(count_session_rows(&root).await, 0);
}

// ---------------------------------------------------------------------------
// Callback handler: the error= matrix — the F-01 evidence core.
// ---------------------------------------------------------------------------

#[tokio::test]
async fn idp_error_with_valid_attempt_denies_consumes_and_never_reads_secret() {
    let (host, _dir, root) = complete_host().await;
    let (state, binding) = stage_attempt(&host);
    let response = callback(
        axum::extract::State(Arc::clone(&host)),
        get_with_cookie(
            &callback_uri(&state, "error=access_denied"),
            &binding_cookie_header(&binding),
        ),
        panicking_resolver(),
    )
    .await;
    assert_eq!(
        response.status(),
        StatusCode::FORBIDDEN,
        "E-03: post-validation IdP denial is 403 LOGIN_DENIED"
    );
    assert_error_wire_shape(&response);
    assert_eq!(body_bytes(response).await, DENIED_BODY.as_bytes());
    assert_eq!(
        count_session_rows(&root).await,
        0,
        "denial issues no session row"
    );
    // The denied attempt is consumed exactly as on the success path: driving
    // the same state again lands in the rejection cluster, never a second 403.
    let replay = callback(
        axum::extract::State(Arc::clone(&host)),
        get_with_cookie(
            &callback_uri(&state, "error=access_denied"),
            &binding_cookie_header(&binding),
        ),
        panicking_resolver(),
    )
    .await;
    assert_eq!(
        replay.status(),
        StatusCode::BAD_REQUEST,
        "replayed denial state joins the cluster — single-use hygiene holds"
    );
}

#[tokio::test]
async fn idp_error_precedes_code_and_empty_error_value_is_presence() {
    let (host, _dir, _root) = complete_host().await;

    // error= and code= both present: identical 403 — error precedence.
    let (state, binding) = stage_attempt(&host);
    let response = callback(
        axum::extract::State(Arc::clone(&host)),
        get_with_cookie(
            &callback_uri(&state, "error=access_denied&code=c"),
            &binding_cookie_header(&binding),
        ),
        panicking_resolver(),
    )
    .await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert_error_wire_shape(&response);
    assert_eq!(body_bytes(response).await, DENIED_BODY.as_bytes());

    // error= with empty value: presence is the entire semantics.
    let (state, binding) = stage_attempt(&host);
    let response = callback(
        axum::extract::State(Arc::clone(&host)),
        get_with_cookie(
            &callback_uri(&state, "error="),
            &binding_cookie_header(&binding),
        ),
        panicking_resolver(),
    )
    .await;
    assert_eq!(
        response.status(),
        StatusCode::FORBIDDEN,
        "empty error value is still presence"
    );
    assert_eq!(body_bytes(response).await, DENIED_BODY.as_bytes());
}

#[tokio::test]
async fn idp_error_with_wrong_binding_or_unknown_state_is_never_denied() {
    let (host, _dir, _root) = complete_host().await;
    let (state, binding) = stage_attempt(&host);

    // error= with a wrong binding: validation precedes the denial branch, so
    // the wire is the 400 cluster — the unprobable property as wire evidence.
    let response = callback(
        axum::extract::State(Arc::clone(&host)),
        get_with_cookie(
            &callback_uri(&state, "error=access_denied"),
            &binding_cookie_header(&wrong_binding_of(&binding)),
        ),
        panicking_resolver(),
    )
    .await;
    assert_eq!(
        response.status(),
        StatusCode::BAD_REQUEST,
        "wrong binding plus error= is the cluster, never 403"
    );
    assert_eq!(body_bytes(response).await, LOGIN_ERROR_BODY.as_bytes());

    // error= with an unknown state: same cluster, never 403.
    let response = callback(
        axum::extract::State(Arc::clone(&host)),
        get_with_cookie(
            &callback_uri(&"e".repeat(64), "error=access_denied"),
            &binding_cookie_header(&binding),
        ),
        panicking_resolver(),
    )
    .await;
    assert_eq!(
        response.status(),
        StatusCode::BAD_REQUEST,
        "unknown state plus error= is the cluster, never 403"
    );
    assert_eq!(body_bytes(response).await, LOGIN_ERROR_BODY.as_bytes());

    // And the staged attempt survived both probes.
    assert!(
        host.console_login_assembly
            .runtime()
            .expect("runtime")
            .pending_for_test()
            .consume_at(&state, &binding, Instant::now())
            .is_ok(),
        "neither probe cancels the legitimate attempt"
    );
}

// ---------------------------------------------------------------------------
// Callback handler: credential resolution ordering evidence.
// ---------------------------------------------------------------------------

#[tokio::test]
async fn credential_unavailable_is_unavailable_after_exactly_one_resolution() {
    let (host, _dir, _root) = complete_host().await;
    let (state, binding) = stage_attempt(&host);
    let count = Arc::new(AtomicUsize::new(0));
    let counting = {
        let count = Arc::clone(&count);
        move || -> Option<ConsoleClientSecret> {
            count.fetch_add(1, Ordering::SeqCst);
            None
        }
    };
    let response = callback(
        axum::extract::State(Arc::clone(&host)),
        get_with_cookie(
            &callback_uri(&state, "code=c"),
            &binding_cookie_header(&binding),
        ),
        counting,
    )
    .await;
    assert_eq!(
        response.status(),
        StatusCode::SERVICE_UNAVAILABLE,
        "E-08: credential resolution failure is the infrastructure bucket"
    );
    assert_error_wire_shape(&response);
    assert_eq!(body_bytes(response).await, UNAVAILABLE_BODY.as_bytes());
    assert_eq!(
        count.load(Ordering::SeqCst),
        1,
        "the resolver ran exactly once — after consumption, before the metadata fetch"
    );
}

#[tokio::test]
async fn secret_resolution_runs_once_post_consumption_and_never_on_rejection() {
    let (host, _dir, _root) = complete_host().await;

    // Valid staged attempt, resolver yields a synthetic secret, closed-port
    // discovery: resolution fires exactly once and the 503 arrives through
    // discovery failure — offline-deterministic because resolution precedes
    // the metadata fetch.
    let (state, binding) = stage_attempt(&host);
    let count = Arc::new(AtomicUsize::new(0));
    let counting = {
        let count = Arc::clone(&count);
        move || -> Option<ConsoleClientSecret> {
            count.fetch_add(1, Ordering::SeqCst);
            Some(ConsoleClientSecret::from("synthetic-test-secret"))
        }
    };
    let response = callback(
        axum::extract::State(Arc::clone(&host)),
        get_with_cookie(
            &callback_uri(&state, "code=c"),
            &binding_cookie_header(&binding),
        ),
        counting,
    )
    .await;
    assert_eq!(
        response.status(),
        StatusCode::SERVICE_UNAVAILABLE,
        "closed-port discovery failure after resolution"
    );
    assert_error_wire_shape(&response);
    assert_eq!(
        count.load(Ordering::SeqCst),
        1,
        "resolution ran exactly once before the metadata fetch"
    );

    // Wrong-binding rejection: the resolver never runs.
    let (state, binding) = stage_attempt(&host);
    let count = Arc::new(AtomicUsize::new(0));
    let counting = {
        let count = Arc::clone(&count);
        move || -> Option<ConsoleClientSecret> {
            count.fetch_add(1, Ordering::SeqCst);
            Some(ConsoleClientSecret::from("synthetic-test-secret"))
        }
    };
    let response = callback(
        axum::extract::State(Arc::clone(&host)),
        get_with_cookie(
            &callback_uri(&state, "code=c"),
            &binding_cookie_header(&wrong_binding_of(&binding)),
        ),
        counting,
    )
    .await;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert_eq!(
        count.load(Ordering::SeqCst),
        0,
        "consumption rejection performs zero secret reads"
    );
}

// ---------------------------------------------------------------------------
// Callback handler: defensive 503s — assembly, keys, policy, policy mismatch.
// ---------------------------------------------------------------------------

#[tokio::test]
async fn callback_assembly_absent_is_defensive_unavailable() {
    let (dir, root) = directory();
    let host = Arc::new(bare_host(&root).await);
    let response = callback(
        axum::extract::State(host),
        get_with_cookie(
            "/api/auth/callback?state=s&code=c",
            &binding_cookie_header("abc"),
        ),
        panicking_resolver(),
    )
    .await;
    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_error_wire_shape(&response);
    assert_eq!(body_bytes(response).await, UNAVAILABLE_BODY.as_bytes());
    drop(dir);
}

#[tokio::test]
async fn callback_keys_or_policy_absent_with_complete_runtime_is_defensive_unavailable() {
    for drop_keys in [true, false] {
        let (dir, root) = directory();
        let cfg = parse_server_config(&settings(closed_port())).expect("config parses");
        let policy = BrowserSessionPolicy::from_server_config(&cfg)
            .expect("policy assembles")
            .expect("configured policy");
        let mut host = bare_host(&root).await;
        if !drop_keys {
            host.browser_session_keys = Some(ring());
        }
        if drop_keys {
            host.browser_session_policy = Some(policy);
        }
        host.console_login_assembly =
            ConsoleLoginAssembly::Complete(Box::new(runtime(closed_port())));
        let host = Arc::new(host);
        let response = callback(
            axum::extract::State(host),
            get_with_cookie(
                "/api/auth/callback?state=s&code=c",
                &binding_cookie_header("abc"),
            ),
            panicking_resolver(),
        )
        .await;
        assert_eq!(
            response.status(),
            StatusCode::SERVICE_UNAVAILABLE,
            "drop_keys={drop_keys}: missing session inputs are defensive 503 even with a Complete runtime"
        );
        assert_error_wire_shape(&response);
        assert_eq!(body_bytes(response).await, UNAVAILABLE_BODY.as_bytes());
        drop(dir);
    }
}

#[tokio::test]
async fn callback_policy_mismatch_is_defensive_unavailable() {
    let (dir, root) = directory();
    let cfg = parse_server_config(&settings(closed_port())).expect("config parses");
    let mut wrong_cfg = cfg.clone();
    wrong_cfg
        .browser_session_policy
        .as_mut()
        .expect("policy")
        .absolute_seconds += 1;
    let mismatched = BrowserSessionPolicy::from_server_config(&wrong_cfg)
        .expect("policy assembles")
        .expect("configured policy");
    let port = closed_port();
    let mut host = bare_host(&root).await;
    host.browser_session_keys = Some(ring());
    host.browser_session_policy = Some(mismatched);
    host.console_login_assembly = ConsoleLoginAssembly::Complete(Box::new(runtime(port)));
    let host = Arc::new(host);
    let (state, binding) = stage_attempt(&host);
    let response = callback(
        axum::extract::State(Arc::clone(&host)),
        get_with_cookie(
            &callback_uri(&state, "code=c"),
            &binding_cookie_header(&binding),
        ),
        panicking_resolver(),
    )
    .await;
    assert_eq!(
        response.status(),
        StatusCode::SERVICE_UNAVAILABLE,
        "E-01 defensive: host policy mismatched against the runtime surfaces InvalidConfiguration"
    );
    assert_error_wire_shape(&response);
    assert_eq!(body_bytes(response).await, UNAVAILABLE_BODY.as_bytes());
    drop(dir);
}

// ---------------------------------------------------------------------------
// The registration adapter: defensive arms. The adapter constructs the
// production resolver per request — but only after the inputs exist. Missing
// inputs are impossible in production (registration only mounts the route
// when startup wired them) yet the handler never assumes, so the arms are
// pinned here. Because the adapter resolves through the process environment,
// no indirection exists to count resolution directly; the behavioral proof is
// equivalence: extraction failure composes the identical wire whether the
// inputs are present or absent, so the resolver closure can never have run.
// ---------------------------------------------------------------------------

/// Builds a host carrying inputs wired exactly as serve startup wires them —
/// a file-backed reference resolving against the fixture directory — on top
/// of the standard complete-runtime host.
async fn complete_host_with_inputs() -> (
    Arc<ServerHost<SqliteEngine>>,
    tempfile::TempDir,
    Utf8PathBuf,
) {
    let (host, dir, root) = complete_host().await;
    // Rebuild: `complete_host` returns Arc; the inputs assignment needs a
    // mutable host, so construct the same shape with the inputs added.
    drop(host);
    let mut host = bare_host(&root).await;
    let cfg = parse_server_config(&settings(closed_port())).expect("config parses");
    let runtime = ConsoleLoginRuntime::assemble(
        &cfg,
        std::path::Path::new("unused"),
        Duration::from_secs(60),
        8,
        &["/console"],
    )
    .expect("assembly validates")
    .expect("complete runtime");
    let policy = BrowserSessionPolicy::from_server_config(&cfg)
        .expect("policy assembles")
        .expect("configured policy");
    host.browser_session_keys = Some(ring());
    host.browser_session_policy = Some(policy);
    host.console_login_assembly = ConsoleLoginAssembly::Complete(Box::new(runtime));
    host.console_login_client_secret = Some(crate::console_login_secret::ConsoleSecretInputs::new(
        cfg.console.clone().expect("fixture console registration"),
        root.clone(),
    ));
    (Arc::new(host), dir, root)
}

#[tokio::test]
async fn callback_adapter_missing_inputs_is_defensive_unavailable() {
    let (host, _dir, _root) = complete_host().await;
    let (state, binding) = stage_attempt(&host);
    let response = callback_adapter(
        axum::extract::State(Arc::clone(&host)),
        get_with_cookie(
            &callback_uri(&state, "code=c"),
            &binding_cookie_header(&binding),
        ),
    )
    .await;
    assert_eq!(
        response.status(),
        StatusCode::SERVICE_UNAVAILABLE,
        "missing inputs are the defensive 503 — unreachable through production registration"
    );
    assert_error_wire_shape(&response);
    assert_eq!(body_bytes(response).await, UNAVAILABLE_BODY.as_bytes());
    // The attempt is untouched: the adapter returned before any consumption.
    assert!(
        host.console_login_assembly
            .runtime()
            .expect("runtime")
            .pending_for_test()
            .consume_at(&state, &binding, Instant::now())
            .is_ok(),
        "missing-inputs rejection performs no consumption"
    );
}

#[tokio::test]
async fn callback_adapter_extraction_failure_is_cluster_with_inputs_present() {
    let malformed_with_cookie = || {
        Request::builder()
            .uri("/api/auth/callback?state=s&code=a&code=b")
            .header(header::COOKIE, binding_cookie_header("abc"))
            .body(Body::empty())
            .expect("request builds")
    };

    // Inputs present: extraction failure composes inside `callback` — the
    // adapter's resolver closure is dropped uninvoked by construction, so the
    // wire is the plain extraction cluster, byte-identical to what `callback`
    // produces when driven directly with a panicking resolver. That identity
    // is the behavioral proof the closure never ran: had resolution executed
    // conditionally on inputs before extraction, the responses could diverge.
    let (host_with, _dir1, _root1) = complete_host_with_inputs().await;
    let response_with =
        callback_adapter(axum::extract::State(host_with), malformed_with_cookie()).await;
    assert_eq!(
        response_with.status(),
        StatusCode::BAD_REQUEST,
        "extraction failure precedes the defensive inputs check's resolution path"
    );
    assert_error_wire_shape(&response_with);
    let body_with = body_bytes(response_with).await;

    let (host_direct, _dir2, _root2) = complete_host().await;
    let response_direct = callback(
        axum::extract::State(host_direct),
        malformed_with_cookie(),
        panicking_resolver(),
    )
    .await;
    assert_eq!(response_direct.status(), StatusCode::BAD_REQUEST);
    let body_direct = body_bytes(response_direct).await;

    assert_eq!(
        body_with,
        LOGIN_ERROR_BODY.as_bytes(),
        "extraction failure is the cluster body with inputs present"
    );
    assert_eq!(
        body_with, body_direct,
        "adapter extraction failure is byte-identical to the direct-handler panicking-resolver path — resolution never ran"
    );
}

#[tokio::test]
async fn callback_adapter_consumption_rejection_is_cluster_not_unavailable() {
    // With inputs present, a well-formed but wrong-binding callback is
    // rejected by consumption before any secret resolution — and the wire
    // must be the 400 rejection cluster, never the 503 bucket. This pins the
    // ordering law through the adapter itself: consumption precedes
    // resolution, so a rejected consumption performs zero resolution work.
    // Offline-deterministic: rejection happens before the resolver closure
    // or any network access could be consulted.
    let (host, _dir, _root) = complete_host_with_inputs().await;
    let (state, binding) = stage_attempt(&host);
    let response = callback_adapter(
        axum::extract::State(Arc::clone(&host)),
        get_with_cookie(
            &callback_uri(&state, "code=c"),
            &binding_cookie_header(&wrong_binding_of(&binding)),
        ),
    )
    .await;
    assert_eq!(
        response.status(),
        StatusCode::BAD_REQUEST,
        "wrong binding through the adapter is the cluster — resolution never entered"
    );
    assert_error_wire_shape(&response);
    assert_eq!(body_bytes(response).await, LOGIN_ERROR_BODY.as_bytes());
    assert!(
        host.console_login_assembly
            .runtime()
            .expect("runtime")
            .pending_for_test()
            .consume_at(&state, &binding, Instant::now())
            .is_ok(),
        "the legitimate attempt survives the adapter's wrong-binding rejection"
    );
}

#[tokio::test]
async fn callback_adapter_with_inputs_reaches_the_runtime_path() {
    // The wiring proof beyond the defensive arms: with inputs present, a
    // well-formed callback passes extraction and reaches consumption — the
    // wire diverges from the inputs-absent defensive 503 and lands in the
    // consumption/rejection cluster instead. Offline-deterministic because
    // the unknown state is rejected before any resolution or network work.
    let (host, _dir, _root) = complete_host_with_inputs().await;
    let unknown_state = "f".repeat(64);
    let response = callback_adapter(
        axum::extract::State(Arc::clone(&host)),
        get_with_cookie(
            &callback_uri(&unknown_state, "code=c"),
            &binding_cookie_header("abc"),
        ),
    )
    .await;
    assert_eq!(
        response.status(),
        StatusCode::BAD_REQUEST,
        "unknown state through the adapter is the cluster — the runtime path was reached"
    );
    assert_error_wire_shape(&response);
    assert_eq!(body_bytes(response).await, LOGIN_ERROR_BODY.as_bytes());
}
