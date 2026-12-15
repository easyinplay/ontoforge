//! P-05 slice 2 HTTP session evidence (S-15, S-21..S-24) plus the P-11
//! SQLite rotation-overlap sub-slice against the real `serve`/`ServerHost`
//! listener over loopback TCP.
//!
//! These are defensive regression verifications of the EXISTING production
//! HTTP contract for console session cookies. No route, auth-policy or
//! production edits; no staging; no real credentials, `IdP` or external network.
//! Sessions are store-issued through the public `BrowserSessionEvidenceStore`
//! API (flow-issued evidence is separately owned by P-03). Seeding uses public
//! storage APIs only — `import` for the edit-only Airport row, `scope_apply`
//! for role bindings; verification is exclusively the wire response.
//!
//! Every scenario carries a meaningful positive control (exact success row or
//! exact fail-closed behavior) plus independent negative controls, per the
//! quick-plan corrections: a 401-only assertion is never accepted as proof of
//! the positive contract.
//!
//! Honest-scoping notes (review corrections, folded in):
//!
//! - RESTART HONESTY: every "restart" in this file is WITHIN one OS process —
//!   the host task is stopped and a NEW host instance is started against a NEW
//!   `EditStore` handle on the SAME SQLite file. Nothing here crosses a process
//!   boundary, and no claim is made beyond that seam.
//! - GUARD HONESTY: restore-time renewal clamps idle to `min(absolute,
//!   identity)`, so past the absolute deadline a 401 can never isolate WHICH
//!   guard fired. S-22B is therefore reported as terminal expiry, never as
//!   absolute-guard isolation; per-guard selection is already covered
//!   synthetically by the `ontoforge-auth` unit tests (`session_time.rs` —
//!   distinct `AbsoluteExpired`/`IdleExpired`/`IdentityExpired` boundaries).
//! - TIMING HONESTY: expiry fixtures issue the session AFTER host readiness
//!   through the fixture store seam, so startup cost is never inside the
//!   deadline budget being measured.
//!
//! The shared startup/session fixture helpers live in `console_host_support`
//! (one copy, deduplicated across the console test targets).

mod console_host_support;

use std::collections::BTreeMap;
use std::time::Duration;

use console_host_support::{
    CONSOLE_BASE, COOKIE_NAME, FIXED_POLICY_FINGERPRINT, Fixture, HostHandle, ISSUER,
    JWKS_TRANSPORT, OIDC, PENDING_LOGIN, REQUEST_PROOF, SESSION_KEYS, TOKEN_TRANSPORT,
    assert_complete_login_runtime, assert_host_ready, body_text, cookie_header, host_args,
    issue_restored_session, parse_fixture_config, raw_get, reserve_loopback_addr, start_host,
    stop_host, write_prerequisites,
};
use ontoforge_auth::scope::{ScopeInputs, attr_types, compile_scope};
use ontoforge_auth::session_keyring_file::load_snapshot_keyring;
use ontoforge_engine::config::ServerConfig;
use ontoforge_schema::ir::{
    ObjectTypeName, Role, RoleBinding, RoleName, ScopeSet, Subject, TypeGrant,
};
use ontoforge_storage::browser_sessions::{
    BrowserSessionEvidenceStore, BrowserSessionPolicy, IssuedBrowserSession, SessionClock,
    SystemSessionClock,
};
use ontoforge_storage::import::{ImportTarget, import};

/// The protected object route every scenario exercises.
const OBJECT_PATH: &str = "/api/objects/Airport/BER";

/// A session-policy config block with caller-chosen durations, used to build
/// the short-lived expiry fixtures. The fingerprint is duration-independent
/// (evidence note), so the same `FIXED_POLICY_FINGERPRINT` applies.
fn session_policy_with(idle_seconds: u64, absolute_seconds: u64) -> String {
    format!(
        r"
[browser_session_policy]
epoch = 'epoch_1'
idle_seconds = {idle_seconds}
absolute_seconds = {absolute_seconds}
"
    )
}

fn full_console_config_with_policy(policy: &str) -> String {
    format!(
        "{OIDC}{CONSOLE_BASE}{TOKEN_TRANSPORT}{JWKS_TRANSPORT}{REQUEST_PROOF}{policy}{PENDING_LOGIN}"
    )
}

/// Close/reopen proof at the store-handle seam: drop a fresh `EditStore` on the
/// SAME SQLite file so the restart below reads through a handle that did not
/// exist when the seeding writes happened. Both store handles live in the same
/// OS process as everything else in this file — this is durability across
/// store-handle reopen, not across a process restart.
async fn reopen_store_handle(fixture: &Fixture) {
    let reopened = fixture.open_store().await;
    reopened.read_audit().shutdown().await.unwrap();
    drop(reopened);
}

// ---------------------------------------------------------------------------
// Seeding helpers: public storage APIs only, no production hooks.
// ---------------------------------------------------------------------------

/// The role name every granted binding uses. Kept distinct from the aviation
/// example roles so the fixture scope is self-contained and minimal.
fn evidence_role_name() -> RoleName {
    RoleName::try_from("evidenceReader".to_owned()).expect("role name")
}

/// Builds a minimal self-contained scope: one role granting the Airport
/// object type's `[code, name, city, country]` properties with NO row filter
/// (mirroring the aviation `dispatcher` Airport grant), bound to the supplied
/// user subject ids. The Airport grant carries no row filter, so every seeded
/// Airport row is visible to a holder — exactly the positive control surface.
fn evidence_scope(user_ids: &[String]) -> ScopeSet {
    let role_name = evidence_role_name();
    let airport = ObjectTypeName::try_from("Airport".to_owned()).expect("airport type");
    let properties = ["code", "name", "city", "country"]
        .iter()
        .map(|p| ontoforge_schema::ir::PropertyName::try_from((*p).to_owned()).expect("property"))
        .collect();
    let mut object_types = BTreeMap::new();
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
        subjects: user_ids.iter().cloned().map(Subject::User).collect(),
    };
    let mut roles = BTreeMap::new();
    roles.insert(role_name.clone(), role);
    let mut bindings = BTreeMap::new();
    bindings.insert(role_name, binding);
    ScopeSet { roles, bindings }
}

/// Applies `scope` to the fixture store through the public plan/apply pair.
/// The apply actor is a fixed test literal; no real user or host is involved.
async fn apply_scope(fixture: &Fixture, scope: &ScopeSet) {
    let store = fixture.open_store().await;
    let active = store
        .active_definition()
        .await
        .expect("active definition after seed");
    let inputs = ScopeInputs {
        ontology: &active.ontology,
        profile: None,
        attrs: &attr_types(None),
        scope,
        sources: None,
    };
    let compiled = compile_scope(&inputs).expect("fixture scope compiles");
    let row_props = compiled.row_filter_properties();
    let plan = store
        .scope_plan(scope, &row_props)
        .await
        .expect("scope plan");
    store
        .scope_apply(scope, &row_props, &plan.hash, "evidence-fixture")
        .await
        .expect("scope apply");
    store.read_audit().shutdown().await.unwrap();
}

/// Seeds exactly one Airport row (BER) through the public `import` API. The
/// row is the visible business datum the positive control asserts on.
async fn seed_airport_ber(fixture: &Fixture) {
    let csv = fixture.root.join("airports.csv");
    assert!(
        std::fs::write(
            &csv,
            "code,name,city,country,location\nBER,Berlin Brandenburg,Berlin,Germany,\"52.36,13.50\"\n"
        )
        .is_ok()
    );
    let store = fixture.open_store().await;
    let report = import(
        &store,
        ImportTarget::Object(ObjectTypeName::try_from("Airport".to_owned()).expect("airport")),
        &csv,
        &ontoforge_storage::import::ImportOptions::default(),
    )
    .await
    .expect("airport import");
    assert_eq!(report.created, 1, "exactly one airport row created");
    store.read_audit().shutdown().await.unwrap();
}

/// The canonical principal id `<iss>|<sub>` for a synthetic subject.
fn principal_id_for(subject: &str) -> String {
    format!("{ISSUER}|{subject}")
}

/// Loads the snapshot keyring the fixture config currently names, re-reading
/// the config file as written — the same derivation the serve startup performs.
fn fixture_keyring(
    fixture: &Fixture,
    config: &ServerConfig,
) -> ontoforge_auth::session_keys::SnapshotKeyRing {
    load_snapshot_keyring(
        config
            .browser_session_keys
            .as_ref()
            .expect("fixture session key config"),
        &fixture.root,
    )
    .expect("fixture snapshot keyring")
}

/// Parses the response body as one JSON object and returns the exact static
/// `code` field, or `None` when the body is not a JSON object carrying a
/// string code. The body is never interpolated into diagnostics: the parsed
/// code is a closed static enum value compared by equality, so no
/// response-controlled bytes can leak through test output.
fn exact_error_code(response: &str) -> Option<String> {
    let json: serde_json::Value = serde_json::from_str(body_text(response)).ok()?;
    json.as_object()?.get("code")?.as_str().map(str::to_owned)
}

// ---------------------------------------------------------------------------
// S-21 — close/reopen with same key: cookie still authenticates; exact 200
// positive with row identity, plus independent negative controls.
// ---------------------------------------------------------------------------

#[tokio::test]
async fn s21_reopen_same_key_cookie_authenticates_exact_row() {
    let config = format!(
        "{}{SESSION_KEYS}",
        console_host_support::full_console_config(PENDING_LOGIN)
    );
    let f = Fixture::new(&config);
    write_prerequisites(&f);
    f.seed().await;
    seed_airport_ber(&f).await;

    // Grant the synthetic subject Airport read through the minimal scope.
    let granted_subject = "synthetic-user";
    apply_scope(&f, &evidence_scope(&[principal_id_for(granted_subject)])).await;

    let parsed = parse_fixture_config(&f);
    assert_complete_login_runtime(&f, &parsed);
    let session = issue_restored_session(
        &f,
        &parsed,
        ISSUER,
        granted_subject,
        FIXED_POLICY_FINGERPRINT,
    )
    .await;
    // Capture the cookie value up front: the close/reopen flow below drops the
    // session handle but must NOT re-issue, so the value is carried as text.
    let cookie_value = session.expose_cookie_value().to_owned();
    let header = format!("Cookie: {COOKIE_NAME}={cookie_value}\r\n");

    let bind = reserve_loopback_addr();
    let host = start_host(host_args(&f, bind)).await;
    assert_host_ready(bind).await;

    // Positive control: exact 200 AND the row identity is the seeded BER row.
    let (status, response) = raw_get(bind, OBJECT_PATH, &header).await;
    let body = body_text(&response).to_owned();
    assert_eq!(
        status, 200,
        "valid session cookie on a granted principal must return exact 200, got {status}: {body}"
    );
    assert!(
        body.contains("\"BER\""),
        "the visible row identity is the seeded BER airport: {body}"
    );

    // Negative control 1: anonymous (no cookie, no bearer) is exactly 401.
    let (anon_status, anon_response) = raw_get(bind, OBJECT_PATH, "").await;
    assert_eq!(anon_status, 401, "anonymous request must be exactly 401");
    assert!(
        body_text(&anon_response).contains("UNAUTHENTICATED"),
        "anonymous rejection is the unauthenticated envelope"
    );

    // Negative control 2: valid-but-not-granted — a genuine synthetic session
    // for a subject with NO Airport binding, issued through the same fixture
    // seam while the host is already running (the store is read fresh per
    // request, so the new row is visible to the host immediately). OBSERVED
    // exact shape on this route: 404 — the type leaves the principal's scope,
    // so no rows, so not-found. It is never 401 (the session is genuinely
    // authenticated) and never the unauthenticated envelope.
    let other_subject = "other-user-no-grant";
    let other_session =
        issue_restored_session(&f, &parsed, ISSUER, other_subject, FIXED_POLICY_FINGERPRINT).await;
    let other_header = cookie_header(&other_session);
    let (ng_status, ng_response) = raw_get(bind, OBJECT_PATH, &other_header).await;
    assert_eq!(
        ng_status,
        404,
        "OBSERVED: an authenticated principal with no Airport grant gets the exact per-type visibility denial 404, got {ng_status}: {}",
        body_text(&ng_response)
    );
    assert_ne!(
        ng_status, 200,
        "a principal with no Airport grant must not see the row"
    );
    assert_ne!(
        ng_status, 401,
        "a valid authenticated session is never the unauthenticated rejection"
    );
    assert!(
        !body_text(&ng_response).contains("UNAUTHENTICATED"),
        "no unauthenticated envelope for an authenticated-but-not-granted principal"
    );

    // First positive pass complete; stop the host and reopen against the SAME
    // SQLite file WITHOUT re-issuing the session.
    stop_host(host).await;
    drop(session);
    drop(other_session);

    // Re-open a fresh EditStore on the same file to prove durability across
    // store-handle reopen, then restart the host on a fresh reserved port.
    // RESTART HONESTY: this is one OS process throughout — a new host instance
    // and a new store handle, not a process or machine restart.
    reopen_store_handle(&f).await;
    let bind2 = reserve_loopback_addr();
    let host2 = start_host(host_args(&f, bind2)).await;
    assert_host_ready(bind2).await;

    // The SAME cookie value (captured before the drop, never re-issued) still
    // authenticates after close/reopen.
    let (status2, response2) = raw_get(bind2, OBJECT_PATH, &header).await;
    let body2 = body_text(&response2).to_owned();
    assert_eq!(
        status2, 200,
        "same cookie after close/reopen must return the same exact 200, got {status2}: {body2}"
    );
    assert!(
        body2.contains("\"BER\""),
        "the same row identity survives close/reopen: {body2}"
    );

    // Anonymous on the restarted host stays exactly 401.
    let (anon2, _) = raw_get(bind2, OBJECT_PATH, "").await;
    assert_eq!(
        anon2, 401,
        "anonymous on restarted host must be exactly 401"
    );

    stop_host(host2).await;
}

// ---------------------------------------------------------------------------
// S-15 — bearer+cookie co-presence yields exact 403 AUTH_AMBIGUOUS.
// ---------------------------------------------------------------------------

#[tokio::test]
async fn s15_bearer_plus_cookie_is_exact_auth_ambiguous() {
    let config = format!(
        "{}{SESSION_KEYS}",
        console_host_support::full_console_config(PENDING_LOGIN)
    );
    let f = Fixture::new(&config);
    write_prerequisites(&f);
    f.seed().await;
    seed_airport_ber(&f).await;
    let granted_subject = "synthetic-user";
    apply_scope(&f, &evidence_scope(&[principal_id_for(granted_subject)])).await;

    let parsed = parse_fixture_config(&f);
    assert_complete_login_runtime(&f, &parsed);
    let session = issue_restored_session(
        &f,
        &parsed,
        ISSUER,
        granted_subject,
        FIXED_POLICY_FINGERPRINT,
    )
    .await;

    let bind = reserve_loopback_addr();
    let host = start_host(host_args(&f, bind)).await;
    assert_host_ready(bind).await;

    // Co-present an UNVALIDATED SYNTACTIC bearer carrier AND the valid session
    // cookie in one request. The bearer is syntactic only: a base64url-shaped
    // `Bearer <token>` header field whose signature is never and can never be
    // validated by this host — dev tokens require --dev (mutually exclusive
    // with console login, which fails closed under dev), and the OIDC issuer
    // is an unused `.invalid` authority with no reachable JWKS, so no
    // genuinely-validating bearer exists for this host. That is sufficient for
    // the contract property under test: AUTH_AMBIGUOUS is a selector-level
    // rejection that fires BEFORE either carrier is authenticated, so the
    // ambiguity decision never reaches signature verification. This row proves
    // exactly that ordering property and nothing about how a validating bearer
    // would interact with cookie auth — no such interaction can exist here.
    //
    // Header/payload/signature segments are base64url of a plausible but
    // non-authoritative claims set; nothing here is a real credential.
    let bearer = "Bearer eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJpc3MiOiJodHRwczovL3VudXNlZC1pZHAuaW52YWxpZC90ZW5hbnQiLCJzdWIiOiJzeW50aGV0aWMtdXNlciIsImF1ZCI6InN5bnRoZXRpYy1hcGkifQ.c2lnbmF0dXJl";
    let combined = format!(
        "Cookie: {COOKIE_NAME}={}\r\nAuthorization: {bearer}\r\n",
        session.expose_cookie_value()
    );
    let (status, response) = raw_get(bind, OBJECT_PATH, &combined).await;
    let body = body_text(&response);
    assert_eq!(
        status, 403,
        "bearer+cookie co-presence must be exact 403, got {status}: {body}"
    );
    assert!(
        body.contains("AUTH_AMBIGUOUS"),
        "the rejection must be the exact AUTH_AMBIGUOUS wire string: {body}"
    );
    assert!(
        !body.contains("UNAUTHENTICATED"),
        "the ambiguity rejection must not collapse into the unauthenticated envelope: {body}"
    );

    // Independent control: cookie-only on the same host still authenticates
    // (the valid positive), proving the 403 above is the ambiguity path and
    // not a broken host or a broken session.
    let header = cookie_header(&session);
    let (control_status, control_response) = raw_get(bind, OBJECT_PATH, &header).await;
    assert_eq!(
        control_status, 200,
        "cookie-only control must remain the exact 200 positive"
    );
    assert!(body_text(&control_response).contains("\"BER\""));

    // Independent control: the same unvalidated syntactic bearer alone (no
    // cookie) is the unauthenticated rejection — the bearer cannot validate
    // against this host, so cookie absence yields 401. This isolates the 403
    // above as ambiguity-specific rather than a bearer-generic rejection.
    let bearer_only = format!("Authorization: {bearer}\r\n");
    let (bo_status, bo_response) = raw_get(bind, OBJECT_PATH, &bearer_only).await;
    assert_eq!(
        bo_status, 401,
        "unvalidated syntactic bearer alone must be exactly 401"
    );
    assert!(body_text(&bo_response).contains("UNAUTHENTICATED"));

    stop_host(host).await;
}

// ---------------------------------------------------------------------------
// S-22 — revoke then reopen: revoked never resurrects; expiry across downtime.
// ---------------------------------------------------------------------------

/// Revokes `session`'s underlying digest directly through the public storage
/// API on the fixture store. This is fixture seeding of the revoked state, not
/// a production path; verification remains the wire response.
async fn revoke_session(fixture: &Fixture, config: &ServerConfig, session: &IssuedBrowserSession) {
    let keys = fixture_keyring(fixture, config);
    let policy = BrowserSessionPolicy::from_server_config(config)
        .expect("fixture policy assembles")
        .expect("fixture policy present");
    let store = fixture.open_store().await;
    let clock = SystemSessionClock;
    let sessions = BrowserSessionEvidenceStore::new(&store, &keys, &policy, &clock);
    sessions
        .revoke_digest(session.digest())
        .await
        .expect("revoke session digest");
    store.read_audit().shutdown().await.unwrap();
}

/// S-22 part A: a revoked session never resurrects across close/reopen.
#[tokio::test]
async fn s22a_revoked_session_never_resurrects_across_reopen() {
    let config = format!(
        "{}{SESSION_KEYS}",
        console_host_support::full_console_config(PENDING_LOGIN)
    );
    let f = Fixture::new(&config);
    write_prerequisites(&f);
    f.seed().await;
    seed_airport_ber(&f).await;
    let granted_subject = "synthetic-user";
    apply_scope(&f, &evidence_scope(&[principal_id_for(granted_subject)])).await;

    let parsed = parse_fixture_config(&f);
    assert_complete_login_runtime(&f, &parsed);
    let session = issue_restored_session(
        &f,
        &parsed,
        ISSUER,
        granted_subject,
        FIXED_POLICY_FINGERPRINT,
    )
    .await;
    let header = cookie_header(&session);

    // Sanity positive control before revocation: the cookie authenticates.
    let bind = reserve_loopback_addr();
    let host = start_host(host_args(&f, bind)).await;
    assert_host_ready(bind).await;
    let (pre_status, _) = raw_get(bind, OBJECT_PATH, &header).await;
    assert_eq!(
        pre_status, 200,
        "pre-revocation positive control must be 200"
    );
    stop_host(host).await;

    // Revoke through the public storage API, then close/reopen the SQLite file
    // and restart the host on a fresh port (same OS process throughout — a new
    // host instance and a new store handle, never a process restart).
    revoke_session(&f, &parsed, &session).await;
    reopen_store_handle(&f).await;
    let bind2 = reserve_loopback_addr();
    let host2 = start_host(host_args(&f, bind2)).await;
    assert_host_ready(bind2).await;

    // The revoked cookie is exactly 401 after close/reopen — never resurrected.
    let (status, response) = raw_get(bind2, OBJECT_PATH, &header).await;
    assert_eq!(
        status, 401,
        "a revoked session must never resurrect across close/reopen, got {status}"
    );
    assert!(
        body_text(&response).contains("UNAUTHENTICATED"),
        "the revoked-session rejection is the unauthenticated envelope"
    );

    stop_host(host2).await;
}

/// S-22 part B: TERMINAL EXPIRY at/after the absolute deadline across
/// downtime — honestly named, never absolute-guard isolation.
///
/// Why this cannot isolate the absolute guard: restore-time renewal clamps
/// the idle deadline to `min(absolute, identity)` (`validate_and_touch`), so
/// at any wall-clock moment past the absolute deadline the idle deadline has
/// passed as well, and the 401 is consistent with EITHER guard firing. This
/// test therefore asserts exactly what the wire can prove and no more: the
/// denial is a terminal post-deadline denial (genuinely reached by real
/// wall-clock elapse past the absolute deadline, durable across close/reopen,
/// not malformed evidence, not row tampering, never silent renewal). Specific
/// per-guard selection IS already covered synthetically — the `ontoforge-auth`
/// unit tests in `session_time.rs` pin distinct `AbsoluteExpired` /
/// `IdleExpired` / `IdentityExpired` boundaries against literal timelines;
/// duplicating that isolation at the wire is impossible by construction here.
///
/// Timing construction: the session is issued AFTER host readiness through
/// the fixture store seam (the host reads the store fresh per request), so
/// the positive control is never squeezed by startup cost inside the absolute
/// window. The deadline arithmetic is bracketed against the system clock so
/// the final check is PROVABLY past the latest possible absolute deadline:
/// creation happened inside `[pre_issue, post_issue]`, so the absolute
/// deadline `creation + 12` lies inside `[pre_issue + 12, post_issue + 12]`;
/// the timed check starts strictly after `post_issue + 12`. The token/identity
/// age caps (~900s) are nowhere near: the check finishes long before
/// `pre_issue + 898` — the denial cannot be identity-age expiry either.
#[tokio::test]
async fn s22b_terminal_expiry_beyond_absolute_deadline_exact_401() {
    // idle=10, absolute=12: idle <= absolute holds; the positive control runs
    // within the first 1-2s of the window, comfortably inside both deadlines.
    let policy = session_policy_with(10, 12);
    let config = format!("{}{SESSION_KEYS}", full_console_config_with_policy(&policy));
    let f = Fixture::new(&config);
    write_prerequisites(&f);
    f.seed().await;
    seed_airport_ber(&f).await;
    let granted_subject = "synthetic-user";
    apply_scope(&f, &evidence_scope(&[principal_id_for(granted_subject)])).await;

    let parsed = parse_fixture_config(&f);
    // The fingerprint must be duration-independent for this fixture to share
    // FIXED_POLICY_FINGERPRINT; issue_restored_session asserts exactly that via
    // the independent-policy equality check.
    assert_complete_login_runtime(&f, &parsed);

    // Start the host FIRST: the absolute window must not be consumed by host
    // startup — issuance happens after readiness through the fixture seam.
    let bind = reserve_loopback_addr();
    let host = start_host(host_args(&f, bind)).await;
    assert_host_ready(bind).await;

    // Issue AFTER readiness: the absolute clock (creation + 12s) starts now.
    // Bracket the issuance so the deadline arithmetic below is provable.
    let clock = SystemSessionClock;
    let pre_issue = clock.unix_seconds().expect("clock before issue");
    let session = issue_restored_session(
        &f,
        &parsed,
        ISSUER,
        granted_subject,
        FIXED_POLICY_FINGERPRINT,
    )
    .await;
    let post_issue = clock.unix_seconds().expect("clock after issue");
    let header = cookie_header(&session);

    // Positive control while the session is inside every deadline: exact 200.
    // (The touch renews idle — never absolute, which is fixed at creation.)
    let (pre_status, pre_response) = raw_get(bind, OBJECT_PATH, &header).await;
    assert_eq!(
        pre_status,
        200,
        "pre-expiry positive control must be exact 200, got {pre_status}: {}",
        body_text(&pre_response)
    );
    stop_host(host).await;

    // The absolute deadline lies inside [pre_issue + 12, post_issue + 12].
    // Wait until strictly past the latest possible value, so the final check
    // is provably at/after the real absolute boundary no matter which second
    // creation landed in. Total wait is bounded at ~13s from issuance.
    let latest_absolute_deadline = post_issue + 12;
    loop {
        let now = clock.unix_seconds().expect("clock during expiry wait");
        if now > latest_absolute_deadline {
            break;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }

    // Close/reopen and restart (same OS process: new host instance + new store
    // handle). The expired-across-downtime cookie must be exactly 401.
    reopen_store_handle(&f).await;
    let bind2 = reserve_loopback_addr();
    let host2 = start_host(host_args(&f, bind2)).await;
    assert_host_ready(bind2).await;

    // Bracket the timed check itself so the positioning claim holds at the
    // moment the server evaluates the request, not merely at some earlier read.
    let check_started = clock.unix_seconds().expect("clock at check start");
    let (status, response) = raw_get(bind2, OBJECT_PATH, &header).await;
    let check_finished = clock.unix_seconds().expect("clock at check end");

    assert_eq!(
        status, 401,
        "a session past its absolute deadline must be exactly 401 across downtime, got {status}"
    );
    assert!(
        body_text(&response).contains("UNAUTHENTICATED"),
        "the terminal-expiry rejection is the unauthenticated envelope"
    );

    // TIMED POSITIONING, asserted not assumed: the server-side evaluation
    // happened inside [check_started, check_finished]. It is strictly past the
    // latest possible absolute deadline — the absolute deadline genuinely
    // elapsed by wall-clock, which is what this row evidences. It is NOT past
    // the identity-age/token deadlines (~creation + 898s at the earliest), so
    // the denial is never identity-age expiry. Per the header comment, which
    // of the time guards fired is NOT claimed: restore clamps idle to
    // min(absolute, identity), so past-absolute is past-idle as well and the
    // 401 cannot isolate the guard — the claim here is terminal expiry only.
    assert!(
        check_started > latest_absolute_deadline,
        "the timed check must start past the latest possible absolute deadline: check_started {check_started}, deadline bound {latest_absolute_deadline}"
    );
    assert!(
        check_finished < pre_issue + 898,
        "the timed check must finish before the earliest possible identity-age deadline: check_finished {check_finished}, identity bound {}",
        pre_issue + 898
    );

    stop_host(host2).await;
}

/// S-22 part C: idle expiry across downtime, valid construction — and the one
/// expiry row where guard isolation IS honest, because the timed check is
/// PROVABLY past the idle deadline yet still before the absolute deadline and
/// before every identity-age/token deadline. absolute=30 keeps the session
/// within its absolute window; idle=8 means the idle deadline passes ~9s after
/// the positive control's touch while everything else is unexpired. Because
/// `validate_and_touch` validates the OLD timeline before any renewal
/// arithmetic, the request that arrives after the idle deadline is denied
/// rather than silently renewed.
///
/// Timing construction mirrors part B: issuance after host readiness through
/// the fixture seam; the idle deadline is bracketed from the positive
/// control's own clock bracket (the touch's `now2` lies inside
/// `[pre_control, post_control]`, so the idle deadline `now2 + 8` lies inside
/// `[pre_control + 8, post_control + 8]`); the final check is bracketed so the
/// server-side evaluation provably lands in the window
/// `(post_control + 8, creation + 30)` — past idle, before absolute, before
/// identity age.
#[tokio::test]
async fn s22c_idle_expiry_across_downtime_exact_401() {
    let policy = session_policy_with(8, 30);
    let config = format!("{}{SESSION_KEYS}", full_console_config_with_policy(&policy));
    let f = Fixture::new(&config);
    write_prerequisites(&f);
    f.seed().await;
    seed_airport_ber(&f).await;
    let granted_subject = "synthetic-user";
    apply_scope(&f, &evidence_scope(&[principal_id_for(granted_subject)])).await;

    let parsed = parse_fixture_config(&f);
    assert_complete_login_runtime(&f, &parsed);

    // Host first; the idle/absolute budget must not be consumed by startup.
    let bind = reserve_loopback_addr();
    let host = start_host(host_args(&f, bind)).await;
    assert_host_ready(bind).await;

    // Issue AFTER readiness through the fixture seam; bracket the issuance.
    let clock = SystemSessionClock;
    let pre_issue = clock.unix_seconds().expect("clock before issue");
    let session = issue_restored_session(
        &f,
        &parsed,
        ISSUER,
        granted_subject,
        FIXED_POLICY_FINGERPRINT,
    )
    .await;
    let post_issue = clock.unix_seconds().expect("clock after issue");
    let header = cookie_header(&session);

    // Positive control, bracketed: the touch's activity sample `now2` lies
    // inside [pre_control, post_control], so the resulting idle deadline
    // `now2 + 8` lies inside [pre_control + 8, post_control + 8] (the absolute
    // and identity bounds are far wider, never the clamping bound here).
    // NOTE: this request itself touches activity, so the idle clock restarts
    // here — the idle wait below is measured from this control.
    let pre_control = clock.unix_seconds().expect("clock before positive control");
    let (pre_status, pre_response) = raw_get(bind, OBJECT_PATH, &header).await;
    let post_control = clock.unix_seconds().expect("clock after positive control");
    assert_eq!(
        pre_status,
        200,
        "pre-expiry positive control must be exact 200, got {pre_status}: {}",
        body_text(&pre_response)
    );
    stop_host(host).await;

    // No activity until strictly past the LATEST possible idle deadline —
    // within the absolute window (creation + 30, no earlier than
    // pre_issue + 30) by a wide margin.
    let latest_idle_deadline = post_control + 8;
    loop {
        let now = clock.unix_seconds().expect("clock during idle wait");
        if now > latest_idle_deadline {
            break;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }

    reopen_store_handle(&f).await;
    let bind2 = reserve_loopback_addr();
    let host2 = start_host(host_args(&f, bind2)).await;
    assert_host_ready(bind2).await;

    // Bracket the timed check so the positioning claim holds at the moment the
    // server evaluates the request.
    let check_started = clock.unix_seconds().expect("clock at check start");
    let (status, response) = raw_get(bind2, OBJECT_PATH, &header).await;
    let check_finished = clock.unix_seconds().expect("clock at check end");

    assert_eq!(
        status, 401,
        "an idle-expired session must be exactly 401 across downtime, got {status}"
    );
    assert!(
        body_text(&response).contains("UNAUTHENTICATED"),
        "the idle-expiry rejection is the unauthenticated envelope"
    );

    // TIMED POSITIONING, asserted not assumed — the honest guard isolation:
    // the server-side evaluation inside [check_started, check_finished] is
    // strictly past the latest possible idle deadline, yet strictly before the
    // earliest possible absolute deadline (creation + 30 >= pre_issue + 30)
    // and before the earliest possible identity-age deadline
    // (~creation + 898 >= pre_issue + 898). With revocation never seeded, the
    // idle guard is the ONLY guard that can deny — the 401 is genuinely the
    // idle-expiry surface, not some other deadline in disguise.
    assert!(
        check_started > latest_idle_deadline,
        "the timed check must start past the latest possible idle deadline: check_started {check_started}, idle bound {latest_idle_deadline}"
    );
    assert!(
        check_finished < pre_issue + 30,
        "the timed check must finish before the earliest possible absolute deadline: check_finished {check_finished}, absolute bound {}",
        pre_issue + 30
    );
    assert!(
        check_finished < pre_issue + 898,
        "the timed check must finish before the earliest possible identity-age deadline: check_finished {check_finished}, identity bound {}",
        pre_issue + 898
    );
    // Sanity on the fixture arithmetic itself: issuance completed before the
    // positive control, so the brackets are consistent by construction.
    assert!(
        post_issue <= pre_control,
        "issuance precedes the positive control — bracket ordering is consistent"
    );

    stop_host(host2).await;
}

// ---------------------------------------------------------------------------
// S-23 — binding freshness across restart: removing the grant flips the exact
// authorization outcome on the same still-valid cookie; an independent
// still-granted control proves the flip is binding-specific.
// ---------------------------------------------------------------------------

/// S-23: two synthetic principals are both granted Airport read initially.
/// The first principal's binding is then removed through the public scope
/// apply (full-sync semantics) while the second principal's binding remains.
/// After close/reopen + restart (same OS process: new host instance + new
/// store handle), the SAME still-valid cookie of the first principal returns
/// the exact authorization denial — OBSERVED on this route as 404 `NOT_FOUND`
/// (the type leaves the principal's scope, so no rows, so not-found), never
/// 401, never the unauthenticated envelope. The second principal's cookie
/// still returns exact 200 on the same row, proving the flip is a
/// binding-freshness effect and not session death.
#[tokio::test]
async fn s23_binding_removal_flips_exact_authorization_across_restart() {
    let config = format!(
        "{}{SESSION_KEYS}",
        console_host_support::full_console_config(PENDING_LOGIN)
    );
    let f = Fixture::new(&config);
    write_prerequisites(&f);
    f.seed().await;
    seed_airport_ber(&f).await;

    let subject_a = "synthetic-user";
    let subject_b = "control-user";
    // Initially BOTH principals are granted.
    apply_scope(
        &f,
        &evidence_scope(&[principal_id_for(subject_a), principal_id_for(subject_b)]),
    )
    .await;

    let parsed = parse_fixture_config(&f);
    assert_complete_login_runtime(&f, &parsed);
    let session_a =
        issue_restored_session(&f, &parsed, ISSUER, subject_a, FIXED_POLICY_FINGERPRINT).await;
    let session_b =
        issue_restored_session(&f, &parsed, ISSUER, subject_b, FIXED_POLICY_FINGERPRINT).await;
    let header_a = cookie_header(&session_a);
    let header_b = cookie_header(&session_b);

    // Positive control: both principals see the row before the removal.
    let bind = reserve_loopback_addr();
    let host = start_host(host_args(&f, bind)).await;
    assert_host_ready(bind).await;
    let (pre_a, pre_a_response) = raw_get(bind, OBJECT_PATH, &header_a).await;
    assert_eq!(
        pre_a,
        200,
        "subject A positive control must be exact 200, got {pre_a}: {}",
        body_text(&pre_a_response)
    );
    let (pre_b, _) = raw_get(bind, OBJECT_PATH, &header_b).await;
    assert_eq!(pre_b, 200, "subject B positive control must be exact 200");
    stop_host(host).await;

    // Remove ONLY subject A's binding: re-apply the scope with subject B alone
    // (scope_apply is full-sync, so the store now holds exactly the new set).
    apply_scope(&f, &evidence_scope(&[principal_id_for(subject_b)])).await;

    // Close/reopen the SQLite file and restart the host on a fresh port.
    reopen_store_handle(&f).await;
    let bind2 = reserve_loopback_addr();
    let host2 = start_host(host_args(&f, bind2)).await;
    assert_host_ready(bind2).await;

    // The SAME still-valid cookie of subject A must NOT carry the old
    // privilege. The exact observed shape on this route is 404 (per-type
    // visibility flip), NOT 401 — a 401 here would mean the session itself
    // died, which is precisely the confusion the plan forbids. Assert exact
    // 404, assert never 401, assert no unauthenticated envelope, and assert
    // never 200.
    let (denied_status, denied_response) = raw_get(bind2, OBJECT_PATH, &header_a).await;
    assert_eq!(
        denied_status,
        404,
        "the exact authorization denial on this route is the per-type visibility flip 404 (observed), got {denied_status}: {}",
        body_text(&denied_response)
    );
    assert_ne!(
        denied_status, 200,
        "subject A must not carry the old privilege after binding removal"
    );
    assert_ne!(
        denied_status, 401,
        "subject A's session is still valid — a 401 would conflate authorization freshness with session death"
    );
    assert!(
        !body_text(&denied_response).contains("UNAUTHENTICATED"),
        "no unauthenticated envelope — the session authenticates; only the grant is gone"
    );

    // Independent still-granted control: subject B's cookie still returns exact
    // 200 on the same row — proving the flip above is binding-specific, not a
    // host, store or session failure.
    let (granted_status, granted_response) = raw_get(bind2, OBJECT_PATH, &header_b).await;
    assert_eq!(
        granted_status,
        200,
        "independent still-granted control must remain exact 200, got {granted_status}: {}",
        body_text(&granted_response)
    );
    assert!(
        body_text(&granted_response).contains("\"BER\""),
        "the still-granted control still sees the same seeded row"
    );

    stop_host(host2).await;
}

// ---------------------------------------------------------------------------
// S-24 — unknown/missing snapshot key fails closed to reauthentication.
// ---------------------------------------------------------------------------

/// Replaces the `[browser_session_keys]` block of the fixture's server.toml
/// with `replacement`. This is fixture reconfiguration between restarts — the
/// serve path re-reads the config file fresh on each start; nothing here is a
/// production change. Everything before `[browser_session_keys]` is preserved
/// verbatim so the rest of the assembly (and the duration-independent
/// fingerprint inputs) is byte-identical.
fn rewrite_session_keys(fixture: &Fixture, replacement: &str) {
    let config_path = fixture.args.server_config.as_ref().unwrap();
    let text = std::fs::read_to_string(config_path.as_str()).expect("read config");
    let start = text
        .find("[browser_session_keys]")
        .expect("config carries the session keys section");
    let mut rewritten = text[..start].to_owned();
    rewritten.push_str(replacement);
    assert!(std::fs::write(config_path.as_str(), rewritten).is_ok());
}

/// Sorted file-name listing of the fixture root, for exact before/after
/// directory diffing — the key-generation claim is precisely "the inspected
/// fixture directory gained no new files", never anything broader.
///
/// The SQLite WAL companions `edit.db-shm`/`edit.db-wal` are excluded: their
/// presence depends on checkpoint timing of the live store, not on any host
/// key behavior, so they are noise for the key-generation question. The store
/// database file itself (`edit.db`) is never re-created and stays listed.
fn fixture_file_listing(fixture: &Fixture) -> Vec<String> {
    let mut entries: Vec<String> = std::fs::read_dir(fixture.root.as_std_path())
        .expect("list fixture root")
        .map(|entry| {
            entry
                .expect("fixture entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter(|name| name != "edit.db-shm" && name != "edit.db-wal")
        .collect();
    entries.sort();
    entries
}

/// S-24 distinct-key-id variant: the session is sealed under key id `current`,
/// then the restart keyring is rebuilt around a DIFFERENT key id (`rotated`)
/// that does not include `current` at all. The envelope's key id is therefore
/// UNKNOWN to the new ring — `for_decryption("current")` misses — which is the
/// genuine fail-closed unknown-key path. This is deliberately distinct from
/// decryption-mismatch (same key id, different bytes): the key id itself is
/// absent here, so no decryption is even attempted.
///
/// Positive proof on the rotated host: a fresh session sealed under the
/// rotated keyring (issued through the fixture seam with the re-read config —
/// the same keyring derivation the restarted host assembled) authenticates
/// exactly 200. The old cookie's 401 is therefore isolated as key-id-specific
/// fail-closed behavior, never a broken host/store/row.
///
/// Recovery proof: after the original keyring configuration is restored
/// verbatim (the rotation-rollback path), the SAME original cookie
/// authenticates exactly 200 again — the fail-closed episode is purely
/// configuration-shape, with no destructive side effect on the session row.
#[tokio::test]
async fn s24_unknown_key_id_fails_closed_exact_401() {
    let config = format!(
        "{}{SESSION_KEYS}",
        console_host_support::full_console_config(PENDING_LOGIN)
    );
    let f = Fixture::new(&config);
    write_prerequisites(&f);
    f.seed().await;
    seed_airport_ber(&f).await;
    let granted_subject = "synthetic-user";
    apply_scope(&f, &evidence_scope(&[principal_id_for(granted_subject)])).await;

    let parsed = parse_fixture_config(&f);
    assert_complete_login_runtime(&f, &parsed);
    // Sealed under the `current` key id from SESSION_KEYS.
    let session = issue_restored_session(
        &f,
        &parsed,
        ISSUER,
        granted_subject,
        FIXED_POLICY_FINGERPRINT,
    )
    .await;
    let header = cookie_header(&session);

    // Positive control: cookie authenticates under the original keyring.
    let bind = reserve_loopback_addr();
    let host = start_host(host_args(&f, bind)).await;
    assert_host_ready(bind).await;
    let (pre_status, _) = raw_get(bind, OBJECT_PATH, &header).await;
    assert_eq!(
        pre_status, 200,
        "pre-rotation positive control must be exact 200"
    );
    stop_host(host).await;

    // Rebuild the keyring around a DISTINCT key id. `rotated` uses different
    // bytes AND a different id; crucially the ring no longer contains
    // `current`, so the envelope's key id is unknown to it. Snapshot the exact
    // fixture directory before the restart so the key-generation claim below
    // is a precise diff of the inspected fixture, nothing broader.
    assert!(
        std::fs::write(f.root.join("rotated.key"), [0x33; 32]).is_ok(),
        "write rotated key material"
    );
    rewrite_session_keys(
        &f,
        "[browser_session_keys]\nactive_key_id = \"rotated\"\nfiles = [{ id = \"rotated\", file = \"rotated.key\" }]\n",
    );
    let listing_before = fixture_file_listing(&f);

    let bind2 = reserve_loopback_addr();
    let host2 = start_host(host_args(&f, bind2)).await;
    assert_host_ready(bind2).await;

    // Fail closed: the cookie sealed under the now-unknown key id is exactly
    // 401 — forced reauthentication, never a silent accept. The rejection is
    // the standard unauthenticated envelope. No broader claim is made from
    // this static body: a body inspection cannot prove the absence of leakage
    // in general, and none is asserted here.
    let (status, response) = raw_get(bind2, OBJECT_PATH, &header).await;
    assert_eq!(
        status, 401,
        "a cookie sealed under an unknown key id must fail closed to exactly 401, got {status}"
    );
    assert!(
        body_text(&response).contains("UNAUTHENTICATED"),
        "the fail-closed rejection is the unauthenticated envelope"
    );

    // POSITIVE PROOF ON THE ROTATED HOST: issue a fresh session sealed under
    // the rotated ring. The re-read config carries the rotated keyring, so the
    // fixture issuance uses exactly the key material and key id the restarted
    // host assembled. The fingerprint inputs (issuer/client/origin/groups
    // claim/principal attrs) are unchanged by the rewrite — the same
    // FIXED_POLICY_FINGERPRINT applies, which the issuance equality check
    // re-proves.
    let reparsed = parse_fixture_config(&f);
    assert_complete_login_runtime(&f, &reparsed);
    let rotated_session = issue_restored_session(
        &f,
        &reparsed,
        ISSUER,
        granted_subject,
        FIXED_POLICY_FINGERPRINT,
    )
    .await;
    let rotated_header = cookie_header(&rotated_session);
    let (rotated_status, rotated_response) = raw_get(bind2, OBJECT_PATH, &rotated_header).await;
    assert_eq!(
        rotated_status,
        200,
        "a fresh cookie sealed under the rotated keyring must authenticate exactly 200 on the rotated host, got {rotated_status}: {}",
        body_text(&rotated_response)
    );
    assert!(
        body_text(&rotated_response).contains("\"BER\""),
        "the rotated host still serves the same seeded row — the old cookie's 401 is key-id-specific, not a broken host"
    );

    stop_host(host2).await;

    // RECOVERY WITH THE ORIGINAL RING: restore the original keyring
    // configuration verbatim (the operational rotation-rollback path) and
    // restart. The SAME original cookie — denied as unknown-key on the rotated
    // host — must authenticate exactly 200 again. This proves the fail-closed
    // episode had no destructive side effect on the session row: the denial was
    // purely configuration-shape, never state corruption. (The session is
    // within its 60s idle / 300s absolute budget throughout this test.)
    rewrite_session_keys(&f, SESSION_KEYS);
    let bind3 = reserve_loopback_addr();
    let host3 = start_host(host_args(&f, bind3)).await;
    assert_host_ready(bind3).await;
    let (recovered_status, recovered_response) = raw_get(bind3, OBJECT_PATH, &header).await;
    assert_eq!(
        recovered_status,
        200,
        "the original cookie must recover exactly 200 once the original ring is restored, got {recovered_status}: {}",
        body_text(&recovered_response)
    );
    assert!(
        body_text(&recovered_response).contains("\"BER\""),
        "the recovered host serves the same seeded row"
    );
    stop_host(host3).await;

    // Exact key-generation claim, bounded to the inspected fixture directory:
    // after the rotated AND recovered hosts ran (including the rotated-key
    // issuance above, which writes no files), the fixture root gained NO new
    // files beyond `rotated.key` — the one file this test itself wrote before
    // the restart sequence.
    let listing_after = fixture_file_listing(&f);
    let new_files: Vec<&String> = listing_after
        .iter()
        .filter(|name| !listing_before.contains(name) && name.as_str() != "rotated.key")
        .collect();
    assert!(
        new_files.is_empty(),
        "no silent key generation in the inspected fixture directory; unexpected new files: {new_files:?}"
    );
}

/// Probes `OBJECT_PATH` on `bind` with `header` and asserts the exact 200
/// positive with the seeded BER row identity. Shared by every positive
/// control of the rotation-overlap row so the assertion shape is byte-fixed.
/// `context` is a static site label; it never carries response bytes.
async fn assert_exact_ber_row(bind: std::net::SocketAddr, header: &str, context: &str) {
    let (status, response) = raw_get(bind, OBJECT_PATH, header).await;
    assert_eq!(status, 200, "{context}: positive control must be exact 200");
    assert!(
        body_text(&response).contains("\"BER\""),
        "{context}: the visible row identity is the seeded BER airport"
    );
}

/// Starts the host on a fresh reserved loopback port against the SAME SQLite
/// file (new host instance + new store handle, one OS process throughout).
async fn restart_host(fixture: &Fixture) -> (std::net::SocketAddr, HostHandle) {
    reopen_store_handle(fixture).await;
    let bind = reserve_loopback_addr();
    let host = start_host(host_args(fixture, bind)).await;
    assert_host_ready(bind).await;
    (bind, host)
}

/// P-11 SQLite rotation-overlap evidence (test-only sub-slice): a replacement
/// active key with the superseded key retained decrypt-readable.
///
/// Rotation model: the original cookie is sealed under key id `current` (the
/// `SESSION_KEYS` ring). The first restart keeps BOTH key files in the ring —
/// active `rotated`, decryption-readable `[rotated, current]` — the overlap
/// window an operator runs while the new active key rolls out. During the
/// overlap the superseded key's cookies must still authenticate (decryption
/// selects by the envelope's key id, never the active key), while NEW
/// issuance seals under the replacement active key. A second session for a
/// distinct subject is issued through the existing storage fixture seam (the
/// public `BrowserSessionEvidenceStore` against the re-read overlap config),
/// NOT through the callback — the callback is a separate seam this sub-slice
/// does not exercise.
///
/// The second restart retires the old key id entirely (ring = `rotated`
/// alone, the configured `snapshot.key` FILE left in place — retirement
/// removes the key's config reference, never its provisioned file). The
/// retired-key cookie must then fail closed to exact 401 `UNAUTHENTICATED`
/// (unknown key id), while the overlap-issued cookie — sealed under the
/// still-active `rotated` key — must still authenticate exact 200. The
/// overlap-issued cookie is never re-issued after retirement: it is carried
/// as text, so the post-retirement 200 proves the SAME overlap-era envelope
/// still decrypts.
///
/// Both subjects are bound to the grant throughout so authentication alone is
/// under test; scope never confounds the key-rotation signal. The exact
/// pre-retirement positive controls (old cookie 200 + overlap cookie 200 on
/// the same row) mean the post-retirement flip isolates the key-retirement
/// effect — never a broken host, store, row or session death.
///
/// Rollback control: after the original `SESSION_KEYS` ring is restored
/// verbatim, the SAME original cookie authenticates exact 200 again — the
/// retirement episode had no destructive side effect on the session row. The
/// inspected-file control pins zero net new files in the fixture directory:
/// every key file this test writes is written before the snapshot, and no
/// host start, issuance or restart creates files.
///
/// Honest scoping: every restart is within one OS process (new host instance
/// + new store handle on the same SQLite file); issuance is the fixture store
/// seam, not the live Host callback path; no PG HTTP evidence. This is a
/// verification of existing behavior — no production change, no artificial
/// RED. A contract failure is reported, never repaired here.
#[tokio::test]
async fn p11_rotation_overlap_old_key_decrypt_readable_then_retired() {
    // Ring A: active `current`, files [current]. Both subjects granted.
    let config = format!(
        "{}{SESSION_KEYS}",
        console_host_support::full_console_config(PENDING_LOGIN)
    );
    let f = Fixture::new(&config);
    write_prerequisites(&f);
    f.seed().await;
    seed_airport_ber(&f).await;
    let old_subject = "synthetic-user";
    let overlap_subject = "overlap-user";
    apply_scope(
        &f,
        &evidence_scope(&[
            principal_id_for(old_subject),
            principal_id_for(overlap_subject),
        ]),
    )
    .await;

    let parsed = parse_fixture_config(&f);
    assert_complete_login_runtime(&f, &parsed);
    // Sealed under the original active key id `current`; captured as text so
    // it is carried across the restarts without re-issuance.
    let old_session =
        issue_restored_session(&f, &parsed, ISSUER, old_subject, FIXED_POLICY_FINGERPRINT).await;
    let old_header = format!(
        "Cookie: {COOKIE_NAME}={}\r\n",
        old_session.expose_cookie_value()
    );
    drop(old_session);

    // Ring A positive control, then provision the replacement key file BEFORE
    // the directory snapshot so the inspected-file control below is an exact
    // zero-net-new-files claim.
    let bind = reserve_loopback_addr();
    let host = start_host(host_args(&f, bind)).await;
    assert_host_ready(bind).await;
    assert_exact_ber_row(bind, &old_header, "original-ring positive control").await;
    stop_host(host).await;
    assert!(
        std::fs::write(f.root.join("rotated.key"), [0x33; 32]).is_ok(),
        "write rotated key material"
    );

    // Rotate into the OVERLAP ring: active `rotated`, decryption-readable
    // `[rotated, current]` — both key ids readable, replacement active.
    // Snapshot once: every key file this test writes already exists, so the
    // final diff must be exactly empty.
    rewrite_session_keys(
        &f,
        "[browser_session_keys]\nactive_key_id = \"rotated\"\nfiles = [{ id = \"rotated\", file = \"rotated.key\" }, { id = \"current\", file = \"snapshot.key\" }]\n",
    );
    let listing_before = fixture_file_listing(&f);
    let (bind2, host2) = restart_host(&f).await;

    // OVERLAP: the superseded `current` key is still decrypt-readable, so the
    // original cookie still authenticates exact 200 with BER.
    assert_exact_ber_row(bind2, &old_header, "old-key cookie during overlap").await;

    // Issue a SECOND session during the overlap through the existing storage
    // fixture seam (the re-read config carries the overlap ring), for a
    // distinct granted subject — NOT through the callback. The overlap ring's
    // active key is `rotated`, so this envelope is sealed under `rotated`.
    // The fingerprint inputs are unchanged by the key rewrite, so the same
    // FIXED_POLICY_FINGERPRINT applies (re-proven by the issuance check).
    let overlap_parsed = parse_fixture_config(&f);
    assert_complete_login_runtime(&f, &overlap_parsed);
    let overlap_session = issue_restored_session(
        &f,
        &overlap_parsed,
        ISSUER,
        overlap_subject,
        FIXED_POLICY_FINGERPRINT,
    )
    .await;
    // Capture as text and never re-issue: the post-retirement 200 must be the
    // SAME overlap-era envelope.
    let overlap_header = format!(
        "Cookie: {COOKIE_NAME}={}\r\n",
        overlap_session.expose_cookie_value()
    );
    drop(overlap_session);
    assert_exact_ber_row(
        bind2,
        &overlap_header,
        "overlap-issued cookie on overlap host",
    )
    .await;
    stop_host(host2).await;

    // RETIRE the old key id: ring = `rotated` alone. The configured
    // `snapshot.key` FILE is left in place — retirement removes the key's
    // config reference, never its provisioned file.
    rewrite_session_keys(
        &f,
        "[browser_session_keys]\nactive_key_id = \"rotated\"\nfiles = [{ id = \"rotated\", file = \"rotated.key\" }]\n",
    );
    let (bind3, host3) = restart_host(&f).await;

    // The retired-key cookie fails closed: exact 401, and the parsed static
    // error code is exactly `UNAUTHENTICATED` — forced reauthentication,
    // never a silent accept. Diagnostics carry only the numeric status and
    // the closed static code enum — never body text.
    let (retired_status, retired_response) = raw_get(bind3, OBJECT_PATH, &old_header).await;
    assert_eq!(
        retired_status, 401,
        "a cookie sealed under the retired key id must fail closed to exactly 401 after retirement, got {retired_status}"
    );
    assert_eq!(
        exact_error_code(&retired_response).as_deref(),
        Some("UNAUTHENTICATED"),
        "the retired-key rejection carries the exact static UNAUTHENTICATED code"
    );

    // The overlap-issued cookie — sealed under the still-active `rotated` key
    // and never re-issued — still authenticates exact 200. This is the
    // precision control: the 401 above is the key-retirement effect, not a
    // broken host, store, row or session death.
    assert_exact_ber_row(
        bind3,
        &overlap_header,
        "overlap-issued cookie after retirement",
    )
    .await;
    stop_host(host3).await;

    // ROLLBACK CONTROL: restore the original `SESSION_KEYS` ring verbatim. The
    // SAME original cookie — denied as retired/unknown on the `rotated`-only
    // host — must authenticate exact 200 again, proving the retirement episode
    // had no destructive side effect on the session row. (Both sessions are
    // within their 60s idle / 300s absolute budget throughout this test.)
    rewrite_session_keys(&f, SESSION_KEYS);
    let (bind4, host4) = restart_host(&f).await;
    assert_exact_ber_row(bind4, &old_header, "original cookie after rollback").await;
    stop_host(host4).await;

    // Exact inspected-file control: after the overlap, retired and rollback
    // hosts all ran (including the overlap issuance, which writes no files),
    // the fixture root gained exactly ZERO net new files — every key file this
    // test uses was written before `listing_before`, and no host start,
    // issuance, restart or rollback created files.
    let listing_after = fixture_file_listing(&f);
    assert_eq!(
        listing_after, listing_before,
        "no file creation by rotation, retirement, issuance or rollback in the inspected fixture directory"
    );
}

/// S-24 missing-key variant: the configured snapshot key file is deleted
/// before restart. The existing fail-closed startup posture
/// (`complete_optin_without_snapshot_keys_fails_closed`) is pinned: startup
/// must refuse. If startup were observed to succeed in some degrade mode, every
/// cookie request would have to be exactly 401 — but the expected and observed
/// behavior is startup refusal, asserted here.
#[tokio::test]
async fn s24_missing_snapshot_key_startup_fails_closed() {
    let config = format!(
        "{}{SESSION_KEYS}",
        console_host_support::full_console_config(PENDING_LOGIN)
    );
    let f = Fixture::new(&config);
    write_prerequisites(&f);
    f.seed().await;
    seed_airport_ber(&f).await;
    let granted_subject = "synthetic-user";
    apply_scope(&f, &evidence_scope(&[principal_id_for(granted_subject)])).await;

    let parsed = parse_fixture_config(&f);
    assert_complete_login_runtime(&f, &parsed);
    let session = issue_restored_session(
        &f,
        &parsed,
        ISSUER,
        granted_subject,
        FIXED_POLICY_FINGERPRINT,
    )
    .await;
    let header = cookie_header(&session);

    // Positive control first.
    let bind = reserve_loopback_addr();
    let host = start_host(host_args(&f, bind)).await;
    assert_host_ready(bind).await;
    let (pre_status, _) = raw_get(bind, OBJECT_PATH, &header).await;
    assert_eq!(
        pre_status, 200,
        "pre-deletion positive control must be exact 200"
    );
    stop_host(host).await;

    // Delete the configured snapshot key file. Startup must fail closed: the
    // host never reaches a listening state, so there is no wire surface to
    // probe — the fail-closed posture is proven at startup, exactly matching
    // the existing no-keys posture. Snapshot the exact fixture directory so
    // the regeneration claim is a precise diff of the inspected fixture.
    assert!(
        std::fs::remove_file(f.root.join("snapshot.key")).is_ok(),
        "delete the configured snapshot key"
    );
    let listing_before = fixture_file_listing(&f);
    let bind2 = reserve_loopback_addr();
    let (stop, rx) = tokio::sync::oneshot::channel::<()>();
    let args = host_args(&f, bind2);
    let task = tokio::spawn(async move {
        ontoforge::serve::run_with_shutdown(&args, async move {
            let _ = rx.await;
        })
        .await
    });
    // The host must NOT reach readiness: startup fails closed before listening.
    let ready = console_host_support::wait_host_ready(bind2, &task).await;
    assert!(
        !ready,
        "startup must fail closed when the configured snapshot key is missing"
    );
    // Join the (already-finished) serve task; it must report the failure exit.
    let exit = tokio::time::timeout(Duration::from_secs(15), task)
        .await
        .expect("bounded serve join")
        .expect("serve task join");
    assert_ne!(
        exit, 0,
        "startup with a missing snapshot key must not be a clean run"
    );
    let _ = stop.send(());

    // Exact regeneration claim, bounded to the inspected fixture directory:
    // the failed startup created no new files at all — above all, no silently
    // regenerated snapshot key.
    let listing_after = fixture_file_listing(&f);
    assert_eq!(
        listing_after, listing_before,
        "no silent file generation by the failed startup in the inspected fixture directory"
    );
    assert!(
        !f.root.join("snapshot.key").exists(),
        "no silent regeneration of the deleted snapshot key"
    );
}

// ---------------------------------------------------------------------------
// Fail-closed browser sessions: a host whose console login is incomplete is
// bearer-only, even for a session an earlier complete host issued.
// ---------------------------------------------------------------------------

/// Rewrites the fixture's `server.toml` in place to the same configuration
/// minus the `[console.token_transport]` section. The SQLite file and the key
/// files are untouched: only the login completeness changes.
fn drop_token_transport(fixture: &Fixture) {
    let config_path = fixture
        .args
        .server_config
        .as_ref()
        .expect("fixture config path");
    let text = std::fs::read_to_string(config_path.as_str()).expect("read fixture config");
    let start = text
        .find("[console.token_transport]")
        .expect("fixture config carries the token transport section");
    let end = start
        + text[start..]
            .find("\n[")
            .expect("a section follows the token transport")
        + 1;
    let rewritten = format!("{}{}", &text[..start], &text[end..]);
    assert!(
        std::fs::write(config_path.as_str(), rewritten).is_ok(),
        "rewrite the fixture config without the token transport"
    );
}

#[tokio::test]
async fn incomplete_login_host_rejects_previously_issued_cookie() {
    // (a) A complete host: the session is issued and its cookie reads the row.
    let config = format!(
        "{}{SESSION_KEYS}",
        console_host_support::full_console_config(PENDING_LOGIN)
    );
    let f = Fixture::new(&config);
    write_prerequisites(&f);
    f.seed().await;
    seed_airport_ber(&f).await;
    let granted_subject = "synthetic-user";
    apply_scope(&f, &evidence_scope(&[principal_id_for(granted_subject)])).await;
    let parsed = parse_fixture_config(&f);
    assert_complete_login_runtime(&f, &parsed);

    let bind = reserve_loopback_addr();
    let host = start_host(host_args(&f, bind)).await;
    assert_host_ready(bind).await;
    let session = issue_restored_session(
        &f,
        &parsed,
        ISSUER,
        granted_subject,
        FIXED_POLICY_FINGERPRINT,
    )
    .await;
    let header = cookie_header(&session);
    assert_exact_ber_row(bind, &header, "complete-login positive control").await;
    stop_host(host).await;

    // (b) The same configuration minus the token transport. The login is no
    // longer complete, while the session keys, the session policy and the
    // proof policy all stay configured and loadable.
    drop_token_transport(&f);
    let incomplete = parse_fixture_config(&f);
    let assembly = ontoforge_server::console_login::ConsoleLoginRuntime::assemble_with_discovery(
        &incomplete,
        f.root.as_std_path(),
        Duration::from_secs(300),
        16,
        &["/console"],
    )
    .expect("the rewritten fixture config assembles without error");
    assert!(
        assembly.runtime().is_none(),
        "the rewritten fixture config must not assemble a complete login runtime"
    );
    assert!(
        incomplete.browser_session_keys.is_some(),
        "the session keys stay configured"
    );
    assert!(
        incomplete.browser_request_proof.is_some(),
        "the proof policy stays configured"
    );
    assert!(
        BrowserSessionPolicy::from_server_config(&incomplete)
            .expect("the session policy stays loadable")
            .is_some(),
        "the session policy stays configured"
    );

    let (bind, host) = restart_host(&f).await;
    let (health_status, _) = raw_get(bind, "/health", "").await;
    assert_eq!(
        health_status, 200,
        "the bearer-only host still serves /health"
    );
    let (login_status, _) = raw_get(bind, "/api/auth/login", "").await;
    assert_eq!(
        login_status, 404,
        "a host with an incomplete login mounts no login route"
    );
    let (status, response) = raw_get(bind, OBJECT_PATH, &header).await;
    assert_eq!(
        status, 401,
        "a host with an incomplete login must ignore a previously issued session cookie, got {status}"
    );
    assert_eq!(
        exact_error_code(&response).as_deref(),
        Some("UNAUTHENTICATED"),
        "the rejected cookie must carry exactly the unauthenticated error shape"
    );
    stop_host(host).await;
}
