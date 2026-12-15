//! P-10 stage-1 RED evidence for `POST /api/auth/logout` on the real
//! `serve`/`ServerHost` listener over loopback TCP (matrix M-03/M-08/M-14,
//! X-03/X-04, contract §6.4; quick 261206-u8p step 1).
//!
//! Provenance: this file is authored RED-first, before ANY production logout
//! mounting or handler exists. Every positive-shape assertion below is written
//! as the contract's final expectation, so the suite currently fails at
//! runtime — that failure IS the stage-1 RED observation, and each failing
//! row's assertion design makes the failure attribution exact:
//!
//! - THE RED PIN (`valid_cookie_logout_without_proof_is_csrf_rejected`):
//!   a fully authenticated synthetic session cookie POSTs `/api/auth/logout`
//!   without any proof fields. Matrix M-14: the logout route is active on the
//!   complete non-dev host, authentication and scope precede the proof check,
//!   and a missing proof is exactly `403 CSRF_MISMATCH`. Before implementation
//!   the path is unregistered and the request hits the fallback — the row
//!   fails on `404 vs 403`. Crucially the probe is non-mutating in BOTH
//!   worlds: the fallback is inert, and on the implemented host the proof
//!   rejection precedes any revocation work, so the session provably survives
//!   the probe either way — proven by the post-probe success control below.
//!   The strictness guard (the same cookie authenticates on the object route
//!   immediately BEFORE the logout probe) plus that control (the same cookie
//!   STILL authenticates immediately AFTER) together attribute the failure
//!   exactly: the 404 cannot be excused by a dead session, a dead host or a
//!   broken fixture, and the no-revocation pin cannot pass vacuously.
//! - The unmounted-host rows (`*_logout_not_mounted`): the same proof-less
//!   probe on the no-console host (M-03), the discovery-only host (M-08) and
//!   the proof-policy-absent host must be the fallback 404 — today AND after
//!   implementation. These rows PASS in the RED run; they are the guard pins
//!   proving the mount condition stays exact and the RED pin's 403-vs-404
//!   discrimination is the live route's doing, never a blanket auth-namespace
//!   behavior change. They fail after implementation only if mounting
//!   over-widens.
//! - Supporting matrix rows on the complete host: anonymous logout is exactly
//!   `401 UNAUTHENTICATED` (M-14: no valid session cookie is simply an
//!   unauthenticated request — X-04's repeated-logout note restates the same
//!   law for already-revoked or unknown cookies), and `GET` on the logout
//!   path is exactly 405 (the POST-mutation shape of X-04/M-14 — never a
//!   navigable read). Before implementation both hit the fallback 404 and
//!   fail alongside the pin; after implementation they discriminate the
//!   mounted route's carrier/method behavior.
//! - Every response row — fallback, rejection, or future success — pins the
//!   exact static envelope `code` where one exists, exactly one
//!   `Cache-Control: no-store` (the auth-namespace finalizer singleton of
//!   P-08), and zero `Set-Cookie` headers of any name (X-03: no error path
//!   mutates browser cookies, ever; X-04: logout never writes cookies on any
//!   path, success included — the session cookie is deliberately NOT cleared,
//!   revocation is server-side terminal).
//!
//! Defensive posture and limitations, honestly scoped:
//! - Composition mirrors `console_session_introspection.rs` and
//!   `console_cache_control.rs` exactly: synthetic `.invalid` fixtures, one
//!   loopback host per test, real route registration, raw HTTP/1.1 probes.
//!   No production file, dependency, provisioner or real service is touched;
//!   no externally directed request, no business write, no sensitive input.
//!   Session issuance writes rows into the fixture's own SQLite through the
//!   public storage API — fixture seeding, not a business write.
//! - The POST probe body is deliberately empty: logout takes no parameters,
//!   and the contract pins the proof gate BEFORE any body consumption, so no
//!   body shape can be load-bearing. `Content-Length: 0` keeps the exchange
//!   bounded and unambiguous.
//! - No credential or proof material appears in diagnostics: cookie values
//!   are interpolated into REQUEST text only (never into assert messages),
//!   and response bodies are never echoed except the static `UNAUTHENTICATED`
//!   absence check on controls.
//! - Step-1 scope honesty, superseded by the step-2/3 GREEN rows: the
//!   GREEN-contract positive rows (valid proof → empty 204 + revocation;
//!   sequential repeated logout with the revoked cookie → 401; revocation
//!   survival across a SQLite close/reopen) were deliberately NOT authored in
//!   the RED stage — they pinned behavior of an implementation seam that did
//!   not exist yet. They are authored below against the real GREEN
//!   composition now: `valid_proof_logout_exact_204_and_terminal_revocation`,
//!   `revoked_cookie_second_logout_is_unauthenticated`,
//!   `logout_revocation_survives_sqlite_reopen` and the negative carrier
//!   rows. The stage-1 RED pins themselves are unchanged — same assertions,
//!   same attribution chain — only their runtime outcome flips from failing
//!   (404 fallback) to passing (proof gate).
//! - `GET`-on-logout's exact expected status is the one judgment call in
//!   this file: a method rejection is only observable as 405 once the route
//!   is mounted (today's fallback is method-agnostic 404). The row asserts
//!   the mounted-shape expectation 405 with a documented fallback — exactly
//!   as the P-08 cache-control suite pinned method rejections on the
//!   already-mounted login/callback pair. If the GREEN step ever mounted
//!   logout for GET as well, this row — not a hidden assumption — is what
//!   fails.

mod console_host_support;

use std::io::{Read, Write};
use std::time::Duration;

use std::collections::BTreeMap;

use console_host_support::{
    CONSOLE_BASE, COOKIE_NAME, FIXED_POLICY_FINGERPRINT, ISSUER, JWKS_TRANSPORT, OIDC,
    PENDING_LOGIN, REQUEST_PROOF, SESSION_KEYS, SESSION_POLICY, TOKEN_TRANSPORT,
    assert_complete_login_runtime, assert_host_ready, body_text, full_console_config, host_args,
    issue_restored_session, parse_fixture_config, raw_get, reserve_loopback_addr, start_host,
    stop_host, write_prerequisites,
};
use ontoforge_auth::scope::{ScopeInputs, attr_types, compile_scope};
use ontoforge_auth::session_request_proof_file::load_request_proof_policy;
use ontoforge_engine::config::BrowserRequestProofConfig;
use ontoforge_schema::ir::{
    L2Grant, ObjectTypeName, PropertyName, Role, RoleBinding, ScopeSet, Subject, TypeGrant,
};
use ontoforge_storage::import::{ImportTarget, import};

/// The object route every liveness control in this file drives: `BER` is the
/// one Airport row the fixture seeds through the public import API, and the
/// fixture scope grants the synthetic principals read on exactly it — so a
/// live authenticated session's control is the exact authorized **200**, not
/// merely a non-401. Positive-by-construction controls are what make the
/// negative rows' attribution exact: a control that can pass vacuously (dead
/// host, dead session, broken fixture, missing grant) would let a 401 hide
/// behind fixture failure instead of proving revocation.
const OBJECT_PATH: &str = "/api/objects/Airport/BER";

/// Seeds exactly one Airport row (BER) through the public `import` API — the
/// visible business datum the 200 controls assert on. Mirrors the evidence
/// suite's helper verbatim, scoped into this target because the shared
/// support module deliberately stays minimal.
async fn seed_airport_ber(fixture: &console_host_support::Fixture) {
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

/// Builds the minimal evidence scope granting the listed principal ids read
/// on Airport's scalar properties — the exact shape `console_session_evidence`
/// pins for its own positive rows: one role, direct-user bindings, no
/// actions, no row filters.
fn evidence_scope(user_ids: &[String]) -> ScopeSet {
    let role_name =
        ontoforge_schema::ir::RoleName::try_from("logoutReader".to_owned()).expect("role name");
    let airport = ObjectTypeName::try_from("Airport".to_owned()).expect("airport type");
    let properties = ["code", "name", "city", "country"]
        .iter()
        .map(|p| PropertyName::try_from((*p).to_owned()).expect("property"))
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
        l2: L2Grant::default(),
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

/// Applies a scope through the public plan/apply chain against the fixture's
/// active definition — the same composition the evidence suite uses, so the
/// fixture's grants land in durable storage before any host starts.
async fn apply_scope(fixture: &console_host_support::Fixture, scope: &ScopeSet) {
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
        .scope_apply(scope, &row_props, &plan.hash, "logout-fixture")
        .await
        .expect("scope apply");
    store.read_audit().shutdown().await.unwrap();
}

/// The canonical principal id `<iss>|<sub>` of one synthetic subject.
fn principal_id_for(subject: &str) -> String {
    format!("{ISSUER}|{subject}")
}

/// Asserts the exact authorized positive control: the object route answers
/// byte-200 with the seeded row present — never a mere non-401. This is the
/// coordinator-reviewed control shape: a control that cannot distinguish
/// "session alive and authorized" from "fixture broken in a way that happens
/// not to be 401" is no control at all.
fn assert_exact_object_200(status: u16, response: &str, context: &str) {
    assert_eq!(
        status, 200,
        "{context}: the live authorized session must read BER as exactly 200, got {status}"
    );
    assert!(
        body_text(response).contains("BER"),
        "{context}: the 200 control carries the seeded row content"
    );
}

/// The logout route under test, chained onto `/api/auth` so the path is
/// inside the auth namespace by construction — the auth-namespace branch of
/// the sensitive-response finalizer therefore applies to the fallback 404,
/// every rejection and the future success alike.
const LOGOUT_PATH: &str = concat!("/api/auth", "/logout");

/// Raw HTTP/1.1 POST with an empty body against the running host — the exact
/// shape `console_cache_control.rs` uses for its method-rejection rows
/// (blocking stream, connect/read timeouts, `Connection: close`,
/// `Content-Length: 0`). Deliberately local to this file for the same reason
/// documented there: the shared support module ships GET only, and one more
/// one-caller abstraction would be premature generalization, not reuse.
async fn raw_post_empty(
    addr: std::net::SocketAddr,
    path: &str,
    extra_headers: &str,
) -> (u16, String) {
    let path = path.to_owned();
    let extra_headers = extra_headers.to_owned();
    tokio::task::spawn_blocking(move || {
        let mut stream = std::net::TcpStream::connect_timeout(&addr, Duration::from_secs(2))
            .expect("connect to running host");
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .expect("read timeout");
        write!(
            stream,
            "POST {path} HTTP/1.1\r\nHost: localhost\r\nContent-Length: 0\r\n{extra_headers}Connection: close\r\n\r\n"
        )
        .expect("write request");
        let mut response = String::new();
        stream.read_to_string(&mut response).expect("read response");
        let head = response.split("\r\n\r\n").next().unwrap_or("");
        let status = head
            .split_whitespace()
            .nth(1)
            .and_then(|code| code.parse::<u16>().ok())
            .expect("numeric status");
        (status, response)
    })
    .await
    .expect("join raw http")
}

/// Parses the response head into `(name, value)` pairs in wire order — the
/// same strict shape `console_cache_control`/`console_session_introspection`
/// pin: no folded lines tolerated, single optional whitespace after the colon
/// stripped, values otherwise byte-exact.
fn parse_head(response: &str) -> Vec<(String, String)> {
    let head = response.split("\r\n\r\n").next().unwrap_or("");
    let mut headers = Vec::new();
    for line in head.lines().skip(1) {
        if line.is_empty() {
            continue;
        }
        if let Some((name, value)) = line.split_once(':') {
            let value = value.strip_prefix(' ').unwrap_or(value);
            headers.push((name.to_string(), value.to_string()));
        }
    }
    headers
}

fn header_values(response: &str, wanted: &str) -> Vec<String> {
    parse_head(response)
        .into_iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case(wanted))
        .map(|(_, value)| value)
        .collect()
}

/// Parses the response body as one JSON object and returns the exact static
/// `code` field, or `None` when the body is not a JSON object carrying a
/// string code. Never interpolates the body into diagnostics.
fn exact_error_code(response: &str) -> Option<String> {
    let json: serde_json::Value = serde_json::from_str(body_text(response)).ok()?;
    json.as_object()?.get("code")?.as_str().map(str::to_owned)
}

/// The exact response-shape assertion every row in this file shares (X-03,
/// X-04, P-08): exactly one `Cache-Control: no-store` — the singleton
/// invariant of the auth-namespace finalizer, which is status-independent
/// inside `/api/auth` — and zero `Set-Cookie` headers of any name. On the
/// logout surface X-04 makes the second half stronger than anywhere else:
/// even the future SUCCESS writes no cookie of any kind (no clearing write,
/// no rotation), so the zero-cookie invariant is uniform across literally
/// every response this route can ever produce. The exact status and the
/// envelope code are asserted per-row at the probe site.
fn assert_wire_invariants(response: &str, context: &str) {
    let cache_values = header_values(response, "cache-control");
    assert_eq!(
        cache_values.as_slice(),
        ["no-store"],
        "{context}: exactly one Cache-Control: no-store; got {cache_values:?}"
    );
    let set_cookie = header_values(response, "set-cookie");
    assert!(
        set_cookie.is_empty(),
        "{context}: never any Set-Cookie on the logout surface; got {set_cookie:?}"
    );
}

/// Boots the standard complete console opt-in fixture this suite shares and
/// issues one synthetic session for `subject` through the public
/// evidence-store seam — the exact composition `console_session_introspection`
/// uses, so the host under observation is the genuine complete-login runtime
/// class (C4), never a discovery-only or absent host. The strictness guard
/// (`assert_complete_login_runtime`) runs before startup, so a vacuous pass
/// on a wrong-class host is impossible.
async fn complete_host_with_session(
    subject: &str,
) -> (
    console_host_support::Fixture,
    ontoforge_storage::browser_sessions::IssuedBrowserSession,
    std::net::SocketAddr,
    console_host_support::HostHandle,
) {
    complete_host_with_subjects(&[subject]).await
}

/// The generalized fixture boot: seeds BER, grants every listed subject read
/// on it through the evidence scope, issues a session for the FIRST subject,
/// and boots the complete host. Rows needing several independent sessions
/// (`logout_revokes_only_*`, `proof_for_other_*`) issue the rest through
/// `issue_restored_session` afterwards — all principals are covered by the
/// same grant because the binding subjects list carries every one.
async fn complete_host_with_subjects(
    subjects: &[&str],
) -> (
    console_host_support::Fixture,
    ontoforge_storage::browser_sessions::IssuedBrowserSession,
    std::net::SocketAddr,
    console_host_support::HostHandle,
) {
    let config = format!("{}{SESSION_KEYS}", full_console_config(PENDING_LOGIN));
    let f = console_host_support::Fixture::new(&config);
    write_prerequisites(&f);
    f.seed().await;
    seed_airport_ber(&f).await;
    let ids: Vec<String> = subjects.iter().map(|s| principal_id_for(s)).collect();
    apply_scope(&f, &evidence_scope(&ids)).await;
    let parsed = parse_fixture_config(&f);
    assert_complete_login_runtime(&f, &parsed);
    let session =
        issue_restored_session(&f, &parsed, ISSUER, subjects[0], FIXED_POLICY_FINGERPRINT).await;
    let bind = reserve_loopback_addr();
    let host = start_host(host_args(&f, bind)).await;
    assert_host_ready(bind).await;
    (f, session, bind, host)
}

// ---------------------------------------------------------------------------
// THE RED PIN — matrix M-14 positive space on the complete non-dev host.
// ---------------------------------------------------------------------------

/// A valid, fully authenticated synthetic session cookie POSTs
/// `/api/auth/logout` with NO proof fields (no Origin, no `X-Of-Csrf`).
///
/// Contract chain (M-14 + P-07 ordering, restated): on the complete non-dev
/// host the logout route is active; forged/carrier selection, the live
/// session decision and scope compilation all precede the proof check; the
/// existing Origin/proof gate then rejects the proof-less mutation `403
/// CSRF_MISMATCH` BEFORE any revocation work. Because authentication precedes
/// the proof check, a VALID session cookie is exactly what makes the 403
/// reachable — an invalid cookie would die at 401 long before the gate, and
/// an unmounted route would never reach authentication at all.
///
/// Ordering inside the test is the attribution chain:
///
/// 1. PRE-PROBE CONTROL: the same cookie on the object route must
///    authenticate (never 401, never the unauthenticated envelope). This
///    proves the session is live on this host at probe time, so the logout
///    response is attributable to the route/proof pipeline alone.
/// 2. THE PROBE: `POST /api/auth/logout` with the valid cookie and no proof
///    fields. RED expectation: exactly 403 with exact static code
///    `CSRF_MISMATCH`. Before implementation the unregistered path hits the
///    fallback and the row fails on `404 vs 403` — the runtime RED.
/// 3. POST-PROBE CONTROL (the no-revocation pin, `task_plan` step 1's second
///    half): the same cookie on the object route must STILL authenticate.
///    The probe is non-mutating in both worlds — the fallback is inert, and
///    on the implemented host the proof rejection precedes any revocation —
///    so the session must survive it either way. After implementation this
///    control is what proves the rejection really happens before revocation
///    work rather than after a half-performed one: a revoked session would
///    fail this control with 401 even though the probe itself answered 403.
#[tokio::test]
async fn valid_cookie_logout_without_proof_is_csrf_rejected() {
    let (_f, session, bind, host) = complete_host_with_session("logout-red-pin-user").await;
    let cookie = format!(
        "Cookie: {COOKIE_NAME}={}\r\n",
        session.expose_cookie_value()
    );

    // 1. Pre-probe control: the session is live on this host right now —
    //    the exact authorized 200, never a mere non-401, so the logout
    //    response is attributable to the route/proof pipeline alone and a
    //    dead fixture cannot masquerade as a passing control.
    let (pre_status, pre_response) = raw_get(bind, OBJECT_PATH, &cookie).await;
    assert_exact_object_200(pre_status, &pre_response, "pre-probe control");

    // 2. The probe: valid cookie, no Origin, no X-Of-Csrf, empty body.
    //    (Historical RED: before the production mounting existed this answered
    //    the fallback 404 and the assertions below failed — that observation
    //    is the stage-1 RED. The assertions pin the contract unchanged.)
    let (status, response) = raw_post_empty(bind, LOGOUT_PATH, &cookie).await;
    assert_eq!(
        status, 403,
        "valid session cookie POST /api/auth/logout without proof must be exactly 403 on the complete host (proof gate after authentication), got {status}"
    );
    assert_wire_invariants(&response, "proof-less logout rejection");
    assert_eq!(
        exact_error_code(&response).as_deref(),
        Some("CSRF_MISMATCH"),
        "proof-less logout rejection must carry the exact static CSRF_MISMATCH code"
    );

    // 3. Post-probe control: no revocation happened — the rejected attempt
    //    leaves the session fully usable (contract: "a proof rejection on an
    //    eligible session leaves it usable"). This is the step-1 no-revocation
    //    evidence; it is non-vacuous because the same control authenticated at
    //    step 1 and because revocation is the only mutation the probe could
    //    conceivably have caused. The exact authorized 200 again: a revoked
    //    session would fail this control with 401 even though the probe itself
    //    answered 403.
    let (post_status, post_response) = raw_get(bind, OBJECT_PATH, &cookie).await;
    assert_exact_object_200(post_status, &post_response, "no-revocation pin");

    stop_host(host).await;
}

// ---------------------------------------------------------------------------
// Unmounted-host matrix (M-03/M-08, contract §6.4 mounting rule): the same
// proof-less valid-cookie probe on hosts where the delivery/mutation surface
// is absent must answer the fallback 404 — today and after implementation
// alike. These rows PASS in the RED run; they are the guard pins keeping the
// RED pin's discrimination attributable to the mounted route rather than to
// any namespace-wide behavior change.
// ---------------------------------------------------------------------------

/// Matrix M-03 (C1 no `[console]`): nothing about the cookie surface exists
/// on this host, so the logout path falls through to the pre-existing
/// auth-namespace fallback exactly as login/callback/session do. The probe
/// still carries a valid-shaped cookie — but no session infrastructure exists
/// here to authenticate it, and the mounting rule fires before any of that
/// matters. (The cookie value is the never-issued garbage shape of the
/// existing regression floor: this host has no session store seeded, so no
/// genuine session can exist for it — the value is opaque test text, not a
/// credential.)
#[tokio::test]
async fn no_console_host_logout_not_mounted() {
    let config = OIDC.to_owned();
    let f = console_host_support::Fixture::new(&config);
    write_prerequisites(&f);
    f.seed().await;

    let bind = reserve_loopback_addr();
    let host = start_host(host_args(&f, bind)).await;
    assert_host_ready(bind).await;

    let cookie = format!(
        "Cookie: {COOKIE_NAME}=deadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeef\r\n"
    );
    let (status, response) = raw_post_empty(bind, LOGOUT_PATH, &cookie).await;
    assert_eq!(
        status, 404,
        "C1 no-console host: POST /api/auth/logout must hit the fallback as 404, got {status}"
    );
    assert_wire_invariants(&response, "C1 logout fallback 404");
    assert_eq!(
        exact_error_code(&response).as_deref(),
        Some("NOT_FOUND"),
        "C1 logout fallback must carry the exact static NOT_FOUND code"
    );

    stop_host(host).await;
}

/// Matrix M-08 (C2 incomplete login): `[console]` present with the pending
/// policy, the proof policy and the session policy all provisioned, but the
/// token transport dropped — the paired assembly cannot produce a runtime,
/// so the outcome is `DiscoveryOnly` and the logout route never mounts. The
/// inverted strictness guard proves the fixture is genuinely C2 (no runtime,
/// but the discovery provider exists), so the 404 cannot pass vacuously as
/// the no-console class.
#[tokio::test]
async fn incomplete_login_host_logout_not_mounted() {
    let config = format!(
        "{OIDC}{CONSOLE_BASE}{JWKS_TRANSPORT}{REQUEST_PROOF}{SESSION_POLICY}{PENDING_LOGIN}{SESSION_KEYS}"
    );
    let f = console_host_support::Fixture::new(&config);
    write_prerequisites(&f);
    f.seed().await;

    // Inverted strictness guard: genuinely discovery-only — no runtime, but
    // the discovery provider assembled.
    let parsed = parse_fixture_config(&f);
    let assembly = ontoforge_server::console_login::ConsoleLoginRuntime::assemble_with_discovery(
        &parsed,
        f.root.as_std_path(),
        std::time::Duration::from_secs(300),
        16,
        &["/console"],
    )
    .expect("fixture config assembles without error");
    assert!(
        assembly.runtime().is_none(),
        "incomplete-login fixture must assemble no login runtime"
    );
    assert!(
        assembly.discovery().is_some(),
        "incomplete-login fixture must still produce the discovery provider — genuinely C2, not C1"
    );

    let bind = reserve_loopback_addr();
    let host = start_host(host_args(&f, bind)).await;
    assert_host_ready(bind).await;

    let cookie = format!(
        "Cookie: {COOKIE_NAME}=deadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeef\r\n"
    );
    let (status, response) = raw_post_empty(bind, LOGOUT_PATH, &cookie).await;
    assert_eq!(
        status, 404,
        "C2 discovery-only host: POST /api/auth/logout must hit the fallback as 404, got {status}"
    );
    assert_wire_invariants(&response, "C2 logout fallback 404");
    assert_eq!(
        exact_error_code(&response).as_deref(),
        Some("NOT_FOUND"),
        "C2 logout fallback must carry the exact static NOT_FOUND code"
    );

    stop_host(host).await;
}

/// Proof-policy-absent host: every other console prerequisite provisioned
/// (pending policy, token/JWKS transports, discovery approval) but the
/// `[browser_request_proof]` section dropped. Honest scoping, mirroring the
/// introspection suite's row verbatim: `[browser_session_policy]` must be
/// dropped as well because the session-policy assembly reads the proof origin
/// as a structural input and fails closed at startup without it — so this
/// host is necessarily discovery-only and the 404 cannot be attributed to the
/// proof clause of the mount conjunction alone. What the row evidences is
/// exactly the matrix outcome: on a host without the provisioned proof
/// capability, the logout path is the fallback 404, end to end. This class
/// matters specifically for logout because logout IS the proof-gated
/// mutation: a host that cannot verify proofs must never mount it.
#[tokio::test]
async fn proof_absent_host_logout_not_mounted() {
    let config = format!(
        "{OIDC}{CONSOLE_BASE}{TOKEN_TRANSPORT}{JWKS_TRANSPORT}{PENDING_LOGIN}{SESSION_KEYS}"
    );
    let f = console_host_support::Fixture::new(&config);
    write_prerequisites(&f);
    f.seed().await;

    // Strictness guard: the parsed fixture genuinely carries no request-proof
    // configuration — the absence under test, never a mis-assembled fixture.
    let parsed = parse_fixture_config(&f);
    assert!(
        parsed.browser_request_proof.is_none(),
        "the proof-absent fixture must carry no browser request-proof section"
    );
    assert!(
        parsed.console.is_some(),
        "the proof-absent fixture still carries the console registration — the absence is proof-specific"
    );

    let bind = reserve_loopback_addr();
    let host = start_host(host_args(&f, bind)).await;
    assert_host_ready(bind).await;

    let cookie = format!(
        "Cookie: {COOKIE_NAME}=deadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeef\r\n"
    );
    let (status, response) = raw_post_empty(bind, LOGOUT_PATH, &cookie).await;
    assert_eq!(
        status, 404,
        "proof-absent host: POST /api/auth/logout must hit the fallback as 404, got {status}"
    );
    assert_wire_invariants(&response, "proof-absent logout fallback 404");
    assert_eq!(
        exact_error_code(&response).as_deref(),
        Some("NOT_FOUND"),
        "proof-absent logout fallback must carry the exact static NOT_FOUND code"
    );

    stop_host(host).await;
}

// ---------------------------------------------------------------------------
// Carrier and method classification rows on the complete host.
// ---------------------------------------------------------------------------

/// Matrix M-14 unauthenticated half: POST `/api/auth/logout` with no
/// credentials at all is exactly `401 UNAUTHENTICATED` — a logout request
/// without a currently valid session is simply an unauthenticated request
/// (X-04 restates the same law for unknown or already-revoked cookies: no
/// benign-success carve-out, which would leak valid-vs-invalid session state
/// to anyone submitting a found cookie value). Before implementation this
/// row hits the fallback 404 and fails alongside the RED pin; after
/// implementation it pins the mounted route's carrier ordering — the 401 is
/// composed before any proof logic because there is no live session to bind
/// a proof against.
#[tokio::test]
async fn anonymous_logout_exact_unauthenticated() {
    let (_f, session, bind, host) = complete_host_with_session("logout-anonymous-user").await;

    // Positive control first: the issued session authenticates on the object
    // route as the exact authorized 200, so the anonymous rejection below is
    // attributable to the missing credential, never to a dead host.
    let cookie = format!(
        "Cookie: {COOKIE_NAME}={}\r\n",
        session.expose_cookie_value()
    );
    let (control_status, control_response) = raw_get(bind, OBJECT_PATH, &cookie).await;
    assert_exact_object_200(control_status, &control_response, "positive control");

    let (status, response) = raw_post_empty(bind, LOGOUT_PATH, "").await;
    assert_eq!(
        status, 401,
        "anonymous POST /api/auth/logout must be exactly 401 on the complete host, got {status}"
    );
    assert_wire_invariants(&response, "anonymous logout 401");
    assert_eq!(
        exact_error_code(&response).as_deref(),
        Some("UNAUTHENTICATED"),
        "anonymous logout must carry the exact static UNAUTHENTICATED code"
    );

    stop_host(host).await;
}

/// Wrong-method control (matrix X-04 shape): `GET /api/auth/logout` on the
/// complete host. Logout is a CSRF-protected POST mutation consumed by the
/// SPA's own client code, not a browser navigation — the GET leg must never
/// exist. On the mounted route this is exactly 405 (the same
/// method-rejection shape P-08 pinned for the GET-only login/callback pair,
/// inverted). Before implementation the path is unregistered and the probe
/// hits the method-agnostic fallback 404 — the row fails alongside the RED
/// pin, and its GREEN passage proves the route mounted as POST-only rather
/// than as a navigable GET or a both-methods shape.
#[tokio::test]
async fn get_on_logout_is_method_rejected() {
    let (_f, _session, bind, host) = complete_host_with_session("logout-method-user").await;

    let (status, response) = raw_get(bind, LOGOUT_PATH, "").await;
    assert_eq!(
        status, 405,
        "GET /api/auth/logout must be method-rejected as 405 on the complete host (logout is POST-only), got {status}"
    );
    assert_wire_invariants(&response, "logout method-rejection 405");

    stop_host(host).await;
}

// ---------------------------------------------------------------------------
// GREEN rows (task_plan steps 2/3): the positive contract of the implemented
// route, authored against the real seam. These rows are all runtime-RED
// before implementation in exactly one way — the unmounted path answers 404
// instead of their pinned statuses — and they are the evidence the wiring,
// the proof-first ordering and the terminal revocation are real. None of
// them duplicates the storage layer's own revocation durability evidence
// (matrix M-14: the store tests own that; the HTTP layer proves the wiring).
// ---------------------------------------------------------------------------

/// Derives the session-bound proof exactly the way the production startup
/// assembly does: loads the SAME provisioned policy the host assembled (the
/// fixture's own `csrf.raw` through the public file loader — the production
/// startup derivation verbatim) and derives the proof for the issued
/// session's digest. This helper exists for rows that need a proof WITHOUT a
/// delivery round-trip — the digest-mismatch row derives for a session whose
/// cookie is never the request's session. It is an independent derivation
/// over fixture material — never a copy of any response value, and the token
/// text is interpolated into request headers only, never into diagnostics.
fn derived_proof(
    fixture: &console_host_support::Fixture,
    config: &ontoforge_engine::config::ServerConfig,
    digest: &[u8; 32],
) -> String {
    let proof_config: &BrowserRequestProofConfig = config
        .browser_request_proof
        .as_ref()
        .expect("fixture request-proof config");
    let policy = load_request_proof_policy(proof_config, &fixture.root)
        .expect("fixture request-proof policy loads");
    policy.derive(digest).expose_token_value().to_owned()
}

/// The production proof-delivery seam, driven end-to-end: GET
/// `/api/auth/session` on the running host with the session cookie and
/// extract the delivered `csrfToken`. The delivery response is asserted
/// exactly (200 + the body parses and carries the field) so a broken
/// delivery surface cannot silently feed a wrong proof into the logout probe
/// — if delivery fails, the test fails HERE, at the control, never inside
/// the logout assertion where attribution would blur. The token text is
/// never printed or echoed into assertion messages.
async fn delivered_proof_on(bind: std::net::SocketAddr, cookie_header_line: &str) -> String {
    let (status, response) = raw_get(bind, "/api/auth/session", cookie_header_line).await;
    assert_eq!(
        status, 200,
        "delivery control: GET /api/auth/session must be 200 for a live session, got {status}"
    );
    let json: serde_json::Value = serde_json::from_str(body_text(&response))
        .expect("delivery control: introspection body parses as JSON");
    json.as_object()
        .and_then(|object| object.get("csrfToken"))
        .and_then(|value| value.as_str())
        .map(str::to_owned)
        .expect("delivery control: csrfToken present as a string")
}

// ---------------------------------------------------------------------------
// THE 204 PIN — matrix M-14/X-04 positive space, end to end.
// ---------------------------------------------------------------------------

/// A valid session cookie POSTs `/api/auth/logout` carrying exactly one
/// matching Origin and exactly one valid session-bound proof — the
/// legitimate browser logout shape. Contract chain (M-14 + X-04, restated):
///
/// 1. DELIVERY CONTROL: the proof comes from the production delivery seam
///    itself — GET `/api/auth/session` — so the test drives the same wire a
///    real SPA drives, and a proof/digest mismatch fails at the control, not
///    inside the logout assertion.
/// 2. THE PROBE: `POST /api/auth/logout` with cookie + Origin + proof, empty
///    body. Expected: exactly **204**, an empty body, the singleton no-store
///    and zero `Set-Cookie` of any name — X-04: even the SUCCESS writes no
///    cookie, because the revocation is server-side terminal and the browser
///    cookie is deliberately not cleared.
/// 3. TERMINAL REVOCATION, FIRST READ SIGNAL: the same cookie on the object
///    route must immediately be exactly **401 UNAUTHENTICATED** — the
///    revocation is visible on the next request, and it is terminal rather
///    than a read-path shadow.
/// 4. TERMINAL REVOCATION, SECOND READ SIGNAL: the same cookie on the
///    introspection route is exactly **401** as well — the decision seam
///    itself rejects the revoked session, so the 401 is not an artifact of
///    any single route's handling. Two independent read surfaces pinning the
///    same terminal state is the preserved read-signal pair of `task_plan`
///    step 2.
/// 5. REPLAY: a second POST of the exact same request is exactly **401** —
///    sequential reuse of the revoked cookie never reaches revocation again
///    (X-04: repeated logout with an already-revoked cookie is simply an
///    unauthenticated request; no benign-success carve-out leaks the
///    valid-vs-invalid distinction).
#[tokio::test]
async fn valid_proof_logout_exact_204_and_terminal_revocation() {
    let (_f, session, bind, host) = complete_host_with_session("logout-green-user").await;
    let cookie = format!(
        "Cookie: {COOKIE_NAME}={}\r\n",
        session.expose_cookie_value()
    );

    // 1. Delivery control: the proof is minted by the production delivery
    //    seam. If this fails the delivery surface is broken, not logout.
    let proof = delivered_proof_on(bind, &cookie).await;

    // 2. The probe: valid cookie + exactly one matching Origin + exactly one
    //    valid proof, empty body.
    let probe_headers =
        format!("{cookie}Origin: https://console.example\r\nX-Of-Csrf: {proof}\r\n");
    let (status, response) = raw_post_empty(bind, LOGOUT_PATH, &probe_headers).await;
    assert_eq!(
        status, 204,
        "valid proof POST /api/auth/logout must be exactly 204 on the complete host, got {status}"
    );
    assert!(
        body_text(&response).is_empty(),
        "the 204 success carries an empty body — no content of any kind"
    );
    assert_wire_invariants(&response, "logout 204 success");
    assert!(
        !header_values(&response, "x-request-id").is_empty(),
        "the 204 success carries the request-id header every response of this host composes"
    );

    // 3. First read signal: the object route rejects the revoked cookie.
    let (obj_status, obj_response) = raw_get(bind, OBJECT_PATH, &cookie).await;
    assert_eq!(
        obj_status, 401,
        "the revoked cookie must be exactly 401 on the object route on its next use, got {obj_status}"
    );
    assert_eq!(
        exact_error_code(&obj_response).as_deref(),
        Some("UNAUTHENTICATED"),
        "the object-route rejection is the unauthenticated envelope"
    );

    // 4. Second read signal: the introspection route rejects it identically —
    //    the decision seam itself is terminal, not any single route's shape.
    let (intro_status, intro_response) = raw_get(bind, "/api/auth/session", &cookie).await;
    assert_eq!(
        intro_status, 401,
        "the revoked cookie must be exactly 401 on the introspection route as well, got {intro_status}"
    );
    assert_eq!(
        exact_error_code(&intro_response).as_deref(),
        Some("UNAUTHENTICATED"),
        "the introspection rejection is the unauthenticated envelope"
    );

    // 5. Replay: the identical request shape answered 204 a moment ago is now
    //    exactly 401 — sequential reuse is unauthenticated, never a second
    //    success and never a distinct revocation-oracle status.
    let (replay_status, replay_response) = raw_post_empty(bind, LOGOUT_PATH, &probe_headers).await;
    assert_eq!(
        replay_status, 401,
        "repeated logout with the already-revoked cookie must be exactly 401, got {replay_status}"
    );
    assert_wire_invariants(&replay_response, "repeated logout 401");
    assert_eq!(
        exact_error_code(&replay_response).as_deref(),
        Some("UNAUTHENTICATED"),
        "repeated logout carries the exact static UNAUTHENTICATED code"
    );

    stop_host(host).await;
}

// ---------------------------------------------------------------------------
// REOPEN PERSISTENCE — the revocation is durable, not a memory shadow.
// ---------------------------------------------------------------------------

/// The revocation committed by the HTTP logout must survive a store-handle
/// close/reopen and a full host restart against the SAME SQLite file and the
/// same provisioned keys: the revoked cookie stays exactly 401 on the fresh
/// host, proving the terminal state lives in durable storage — the HTTP
/// layer's wiring evidence complementing the storage layer's own durability
/// tests (which this file deliberately does not re-implement). Restart
/// honesty, verbatim from the session-evidence suite: every "restart" here
/// is WITHIN one OS process — a fresh `ServeArgs` host on a fresh port plus
/// a store-handle reopen, never a process or machine restart.
#[tokio::test]
async fn logout_revocation_survives_sqlite_reopen() {
    let (f, session, bind, host) = complete_host_with_session("logout-reopen-user").await;
    let cookie = format!(
        "Cookie: {COOKIE_NAME}={}\r\n",
        session.expose_cookie_value()
    );

    // Logout through the wire on the first host — same proven shape as the
    // 204 pin, asserted here only as the precondition of the reopen evidence.
    let proof = delivered_proof_on(bind, &cookie).await;
    let probe_headers =
        format!("{cookie}Origin: https://console.example\r\nX-Of-Csrf: {proof}\r\n");
    let (status, _) = raw_post_empty(bind, LOGOUT_PATH, &probe_headers).await;
    assert_eq!(
        status, 204,
        "precondition: the logout itself must succeed before the reopen evidence means anything, got {status}"
    );
    stop_host(host).await;

    // Close/reopen the store handle on the SAME SQLite file — the restart
    // below reads through a handle that did not exist when the revocation
    // committed — then restart the host on a fresh reserved port: new
    // listener, new `ServerHost`, new store handle inside it.
    let reopened = f.open_store().await;
    reopened.read_audit().shutdown().await.unwrap();
    drop(reopened);

    let bind2 = reserve_loopback_addr();
    let host2 = start_host(host_args(&f, bind2)).await;
    assert_host_ready(bind2).await;

    // The revoked cookie is exactly 401 on the fresh host — never
    // resurrected across the close/reopen.
    let (obj_status, obj_response) = raw_get(bind2, OBJECT_PATH, &cookie).await;
    assert_eq!(
        obj_status, 401,
        "the revoked cookie must stay exactly 401 after close/reopen on the fresh host, got {obj_status}"
    );
    assert_eq!(
        exact_error_code(&obj_response).as_deref(),
        Some("UNAUTHENTICATED"),
        "the post-reopen rejection is the unauthenticated envelope"
    );

    // And a repeated logout against the fresh host is the same terminal 401 —
    // durable across the restart exactly as it was within the first host.
    let (replay_status, _) = raw_post_empty(bind2, LOGOUT_PATH, &probe_headers).await;
    assert_eq!(
        replay_status, 401,
        "repeated logout on the fresh host must be exactly 401 — durable revocation, got {replay_status}"
    );

    stop_host(host2).await;
}

// ---------------------------------------------------------------------------
// Proof-rejection non-mutation, inverse binding and independent-session
// survival — the GREEN half of the ordering contract.
// ---------------------------------------------------------------------------

/// The step-1 RED pin's post-probe control is non-vacuous in GREEN exactly
/// because the proof rejection precedes revocation work. This row is its
/// sharpened form: after the proof-less rejection the SAME session not only
/// authenticates — it can log out FOR REAL with a valid proof and receive
/// the 204, proving the rejection left the session fully eligible rather
/// than half-revoked, shadow-revoked or otherwise degraded. The final 401 on
/// the object route closes the loop: the only revocation in the whole
/// scenario is the one the proven request itself performed.
#[tokio::test]
async fn proof_rejected_session_stays_fully_eligible_then_logs_out() {
    let (_f, session, bind, host) = complete_host_with_session("logout-eligible-user").await;
    let cookie = format!(
        "Cookie: {COOKIE_NAME}={}\r\n",
        session.expose_cookie_value()
    );

    // The proof-less probe: exactly 403 (the RED pin's GREEN shape).
    let (reject_status, _) = raw_post_empty(bind, LOGOUT_PATH, &cookie).await;
    assert_eq!(
        reject_status, 403,
        "precondition: the proof-less probe must be CSRF-rejected, got {reject_status}"
    );

    // The sharpened control: the same session logs out for real. Every leg
    // of the decision must still be live for this to succeed — a rejection
    // that touched anything (revocation, idle corruption, disabled flapping)
    // would surface here as a non-204.
    let proof = delivered_proof_on(bind, &cookie).await;
    let probe_headers =
        format!("{cookie}Origin: https://console.example\r\nX-Of-Csrf: {proof}\r\n");
    let (status, _) = raw_post_empty(bind, LOGOUT_PATH, &probe_headers).await;
    assert_eq!(
        status, 204,
        "the proof-rejected session must remain fully eligible and log out for real, got {status}"
    );

    // Terminal: the only revocation in the scenario is the proven one.
    let (obj_status, _) = raw_get(bind, OBJECT_PATH, &cookie).await;
    assert_eq!(
        obj_status, 401,
        "after the proven logout the cookie is terminally 401, got {obj_status}"
    );

    stop_host(host).await;
}

/// Session isolation: user B's proven logout must never touch user A's
/// session. This is the inverse-binding pin of "Revoke only the
/// authenticated session" — the digest the primitive revokes is derived
/// from exactly the cookie the request carried, so a revocation that hit
/// any other row (or all rows, or none) fails here. Both users' sessions are
/// issued before the probe; A's control runs on both sides of B's logout.
#[tokio::test]
async fn logout_revokes_only_the_authenticated_session() {
    let (f, session_a, bind, host) =
        complete_host_with_subjects(&["logout-user-a", "logout-user-b"]).await;
    let parsed = parse_fixture_config(&f);
    let session_b = issue_restored_session(
        &f,
        &parsed,
        ISSUER,
        "logout-user-b",
        FIXED_POLICY_FINGERPRINT,
    )
    .await;
    let cookie_a = format!(
        "Cookie: {COOKIE_NAME}={}\r\n",
        session_a.expose_cookie_value()
    );
    let cookie_b = format!(
        "Cookie: {COOKIE_NAME}={}\r\n",
        session_b.expose_cookie_value()
    );

    // A-control before B's logout: A authenticates as the exact authorized 200.
    let (pre_status, pre_response) = raw_get(bind, OBJECT_PATH, &cookie_a).await;
    assert_exact_object_200(pre_status, &pre_response, "A-control before B logout");

    // B logs out with B's own proof — the probe.
    let proof_b = delivered_proof_on(bind, &cookie_b).await;
    let probe_b = format!("{cookie_b}Origin: https://console.example\r\nX-Of-Csrf: {proof_b}\r\n");
    let (probe_status, _) = raw_post_empty(bind, LOGOUT_PATH, &probe_b).await;
    assert_eq!(
        probe_status, 204,
        "precondition: user B's proven logout succeeds, got {probe_status}"
    );

    // B is revoked; A is untouched — both halves asserted exactly.
    let (b_status, _) = raw_get(bind, OBJECT_PATH, &cookie_b).await;
    assert_eq!(
        b_status, 401,
        "user B's revoked cookie must be 401, got {b_status}"
    );
    let (a_status, a_response) = raw_get(bind, OBJECT_PATH, &cookie_a).await;
    assert_exact_object_200(
        a_status,
        &a_response,
        "inverse binding: user A survives user B logout",
    );

    stop_host(host).await;
}

/// Inverse digest binding: a proof minted for session A's digest must not
/// authorize session B's logout — the proof is bound to the trusted digest
/// of the session the decision authenticated, so A's proof presented with
/// B's cookie is exactly `403 CSRF_MISMATCH` and, critically, BOTH sessions
/// survive: B was never revoked (the rejection precedes revocation work)
/// and A was never the request's session at all. The proof material is
/// derived over fixture material for A — never printed, never echoed.
#[tokio::test]
async fn proof_for_other_session_digest_is_csrf_rejected() {
    let (f, session_a, bind, host) =
        complete_host_with_subjects(&["logout-proof-a", "logout-proof-b"]).await;
    let parsed = parse_fixture_config(&f);
    let session_b = issue_restored_session(
        &f,
        &parsed,
        ISSUER,
        "logout-proof-b",
        FIXED_POLICY_FINGERPRINT,
    )
    .await;
    let cookie_a = format!(
        "Cookie: {COOKIE_NAME}={}\r\n",
        session_a.expose_cookie_value()
    );
    let cookie_b = format!(
        "Cookie: {COOKIE_NAME}={}\r\n",
        session_b.expose_cookie_value()
    );

    // Derive A's proof independently (A's row may not even have a delivery
    // probe in this test — the derivation seam is the same production one).
    let proof_a = derived_proof(&f, &parsed, session_a.digest());
    let mismatched =
        format!("{cookie_b}Origin: https://console.example\r\nX-Of-Csrf: {proof_a}\r\n");
    let (status, response) = raw_post_empty(bind, LOGOUT_PATH, &mismatched).await;
    assert_eq!(
        status, 403,
        "a proof bound to another session's digest must be exactly 403, got {status}"
    );
    assert_wire_invariants(&response, "digest-mismatched proof rejection");
    assert_eq!(
        exact_error_code(&response).as_deref(),
        Some("CSRF_MISMATCH"),
        "the digest-mismatched rejection carries the exact static CSRF_MISMATCH code"
    );

    // Both sessions survive: B (the request's session, rejection before
    // revocation) and A (never the request's session at all) — each as the
    // exact authorized 200, so survival can never pass vacuously.
    for (label, cookie) in [("B", &cookie_b), ("A", &cookie_a)] {
        let (check_status, check_response) = raw_get(bind, OBJECT_PATH, cookie).await;
        assert_exact_object_200(
            check_status,
            &check_response,
            &format!("session {label} survives the digest-mismatched rejection"),
        );
    }

    stop_host(host).await;
}

// ---------------------------------------------------------------------------
// Carrier negatives on the mutation surface — the Cookie-only discipline of
// M-14/X-04 applied to the mounted route: bearer-only does not authenticate,
// mixed carriers keep the extraction-layer ambiguity rejection, malformed
// presentations keep their 400, and none of them revokes anything.
// ---------------------------------------------------------------------------

/// Bearer-only POST `/api/auth/logout` with a syntactically valid,
/// never-validating bearer (the shared static `.invalid` fixture shape):
/// exactly **401 UNAUTHENTICATED** — byte-identical to the absent-carrier
/// response, composed BEFORE any bearer verifier runs. This is the sharpest
/// edge of the Cookie-only mutation surface: the bearer leg must not
/// authenticate for logout at all, so no token is verified and no store
/// access happens on it. The pre-probe positive control proves the host is
/// live and the session infrastructure works (the fixture's own cookie
/// authenticates on the object route), so the 401 is attributable to the
/// carrier discipline alone.
#[tokio::test]
async fn bearer_only_logout_exact_unauthenticated() {
    let (_f, session, bind, host) = complete_host_with_session("logout-bearer-user").await;
    let cookie = format!(
        "Cookie: {COOKIE_NAME}={}\r\n",
        session.expose_cookie_value()
    );
    let (control_status, control_response) = raw_get(bind, OBJECT_PATH, &cookie).await;
    assert_exact_object_200(control_status, &control_response, "positive control");

    // The unvalidated syntactic bearer of the evidence suites: static test
    // text, not a credential — the ordering properties under test fire
    // before signature verification, which is exactly what makes the row
    // meaningful.
    let bearer_only = "Authorization: Bearer eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJpc3MiOiJodHRwczovL3VudXNlZC1pZHAuaW52YWxpZC90ZW5hbnQiLCJzdWIiOiJzeW50aGV0aWMtdXNlciIsImF1ZCI6InN5bnRoZXRpYy1hcGkifQ.c2lnbmF0dXJl\r\n";
    let (status, response) = raw_post_empty(bind, LOGOUT_PATH, bearer_only).await;
    assert_eq!(
        status, 401,
        "bearer-only POST /api/auth/logout must be exactly 401 — logout never authenticates a bearer, got {status}"
    );
    assert_wire_invariants(&response, "bearer-only logout 401");
    assert_eq!(
        exact_error_code(&response).as_deref(),
        Some("UNAUTHENTICATED"),
        "bearer-only logout carries the exact static UNAUTHENTICATED code"
    );

    // The bearer probe revoked nothing: the live session still authenticates.
    let (post_status, post_response) = raw_get(bind, OBJECT_PATH, &cookie).await;
    assert_exact_object_200(post_status, &post_response, "post-bearer control");

    stop_host(host).await;
}

/// Mixed bearer + valid cookie on the logout mutation: exactly **403
/// `AUTH_AMBIGUOUS`** — the extraction layer's own rejection, composed before
/// either leg runs. The row pins two things at once: the ambiguity rejection
/// survives on the mutation surface unchanged, and — because the rejection
/// precedes any decision — the valid session inside the ambiguous request is
/// provably NOT revoked by it.
#[tokio::test]
async fn mixed_carrier_logout_exact_ambiguous() {
    let (_f, session, bind, host) = complete_host_with_session("logout-mixed-user").await;
    let cookie = format!(
        "Cookie: {COOKIE_NAME}={}\r\n",
        session.expose_cookie_value()
    );
    let mixed = format!(
        "{cookie}Authorization: Bearer eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJpc3MiOiJodHRwczovL3VudXNlZC1pZHAuaW52YWxpZC90ZW5hbnQiLCJzdWIiOiJzeW50aGV0aWMtdXNlciIsImF1ZCI6InN5bnRoZXRpYy1hcGkifQ.c2lnbmF0dXJl\r\n"
    );
    let (status, response) = raw_post_empty(bind, LOGOUT_PATH, &mixed).await;
    assert_eq!(
        status, 403,
        "bearer+cookie co-presence on logout must be exactly 403, got {status}"
    );
    assert_wire_invariants(&response, "mixed-carrier logout 403");
    assert_eq!(
        exact_error_code(&response).as_deref(),
        Some("AUTH_AMBIGUOUS"),
        "mixed-carrier logout carries the exact static AUTH_AMBIGUOUS code"
    );

    // The ambiguous request revoked nothing: the session inside it still
    // authenticates afterwards.
    let (post_status, post_response) = raw_get(bind, OBJECT_PATH, &cookie).await;
    assert_exact_object_200(post_status, &post_response, "post-ambiguity control");

    stop_host(host).await;
}

/// Malformed cookie presentations on the logout mutation: empty value,
/// duplicated cookie name, trailing-OWS name — each exactly **400
/// `INVALID_REQUEST`** at the extraction layer, never falling through to any
/// decision. Inputs are benign by construction: garbage or absent values of
/// the exact cookie name, never credentials. The no-revocation half is
/// structural here: these requests die before any session exists, so the
/// post-control is the fixture's own live session still authenticating.
#[tokio::test]
async fn malformed_carrier_logout_exact_invalid_request() {
    let (_f, session, bind, host) = complete_host_with_session("logout-malformed-user").await;
    let cookie = format!(
        "Cookie: {COOKIE_NAME}={}\r\n",
        session.expose_cookie_value()
    );

    for (label, headers) in [
        ("empty value", format!("Cookie: {COOKIE_NAME}=\r\n")),
        (
            "duplicate value",
            format!(
                "Cookie: {COOKIE_NAME}=deadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeef; {COOKIE_NAME}=cafecafecafecafecafecafecafecafecafecafecafecafecafecafecafecafe\r\n"
            ),
        ),
        (
            "trailing-OWS name",
            format!(
                "Cookie: {COOKIE_NAME} =deadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeef\r\n"
            ),
        ),
    ] {
        let (status, response) = raw_post_empty(bind, LOGOUT_PATH, &headers).await;
        assert_eq!(
            status, 400,
            "malformed session presentation ({label}) on logout must be exactly 400, got {status}"
        );
        assert_wire_invariants(&response, "malformed logout 400");
        assert_eq!(
            exact_error_code(&response).as_deref(),
            Some("INVALID_REQUEST"),
            "malformed logout ({label}) carries the exact static INVALID_REQUEST code"
        );
    }

    // The malformed probes revoked nothing.
    let (post_status, post_response) = raw_get(bind, OBJECT_PATH, &cookie).await;
    assert_exact_object_200(post_status, &post_response, "post-malformed control");

    stop_host(host).await;
}
