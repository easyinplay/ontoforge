//! Route-inventory CSRF guard for the production router.
//!
//! One explicit table lists every non-GET operation the router serves, each
//! with the intent its caller declares through `context::MutationIntent` —
//! declared in the table, never derived from the HTTP method. A complete host
//! is started through the shared fixture, a session is issued, and every row
//! is driven over the loopback listener with raw HTTP; no handler is called
//! directly.
//!
//! What the guard pins:
//!
//! - Mutation rows (`POST /api/actions/{action}`, `POST /api/auth/logout`):
//!   the valid session cookie with no proof, or with a wrong proof, is
//!   exactly 403 `CSRF_MISMATCH`; with the valid session-bound proof it is
//!   neither `CSRF_MISMATCH` nor 401.
//! - Read rows (`POST /api/query`, `POST /api/aggregate`): the valid session
//!   cookie without any proof never produces `CSRF_MISMATCH`.
//! - `POST /mcp`: a request carrying only the session cookie is not
//!   authenticated — exactly the 401 `UNAUTHENTICATED` the MCP cookie gate
//!   pins (`context::context_from_headers_intent`;
//!   `ontoforge-server/tests/cookie_auth.rs::m1_mcp_cookie_leg_rejected`).
//! - Reverse constraint: every operation of the `OpenAPI` document whose
//!   method is not GET, HEAD or OPTIONS is registered in the table, so a new
//!   mutating route fails this target until it is classified here.
//!
//! Known limit: routes outside the `OpenAPI` document (the auth routes and
//! `/mcp`) are pinned only by their explicit rows — nothing but review puts a
//! new one of those into the table.
//!
//! No raw credential or proof material appears in diagnostics: cookie values
//! and proofs are interpolated into request headers only, never asserted on,
//! and failure messages carry only the numeric status and the closed static
//! error code.

mod console_host_support;

use console_host_support::{
    FIXED_POLICY_FINGERPRINT, Fixture, HostHandle, ISSUER, PENDING_LOGIN, SESSION_KEYS,
    assert_complete_login_runtime, assert_host_ready, body_text, cookie_header, expected_proof,
    full_console_config, host_args, issue_restored_session, parse_fixture_config, raw_get,
    raw_request, reserve_loopback_addr, start_host, stop_host, write_prerequisites,
};
use ontoforge_engine::config::ServerConfig;
use ontoforge_storage::browser_sessions::IssuedBrowserSession;

/// Fields a path item carries beside its operations.
const PATH_ITEM_FIELDS: [&str; 4] = ["summary", "description", "servers", "parameters"];

/// A protected read used only as the liveness control of an armed session.
const OBJECT_PATH: &str = "/api/objects/Airport/BER";

/// The `initialize` request a Streamable HTTP MCP client sends first.
const MCP_INITIALIZE: &str = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"route-inventory","version":"0"}}}"#;

/// An origin that never matches the fixture's provisioned proof origin.
const MISMATCHED_ORIGIN: &str = "https://attacker.invalid";

/// The intent a route's caller declares. Written per row; the HTTP method
/// never decides it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Intent {
    /// A cookie-authenticated caller must present a valid session-bound
    /// proof: without one the proof gate answers 403 `CSRF_MISMATCH`.
    Mutation,
    /// A cookie-authenticated caller needs no proof.
    Read,
    /// The session cookie is not an accepted carrier for this route.
    CookieNotAccepted,
}

/// One non-GET operation of the production router. `probe_path` and
/// `probe_body` are the concrete request the guard sends for the route.
struct Operation {
    method: &'static str,
    path: &'static str,
    intent: Intent,
    probe_path: &'static str,
    probe_body: &'static str,
}

/// Every non-GET operation the production router serves. A route added here
/// must also appear in the `OpenAPI` document or, like the auth routes and
/// `/mcp`, be reviewed into this table by hand.
const INVENTORY: &[Operation] = &[
    Operation {
        method: "POST",
        path: "/api/actions/{action}",
        intent: Intent::Mutation,
        probe_path: "/api/actions/assignPilot",
        probe_body: "",
    },
    Operation {
        method: "POST",
        path: "/api/auth/logout",
        intent: Intent::Mutation,
        probe_path: "/api/auth/logout",
        probe_body: "",
    },
    Operation {
        method: "POST",
        path: "/api/query",
        intent: Intent::Read,
        probe_path: "/api/query",
        probe_body: "",
    },
    Operation {
        method: "POST",
        path: "/api/aggregate",
        intent: Intent::Read,
        probe_path: "/api/aggregate",
        probe_body: "",
    },
    Operation {
        method: "POST",
        path: "/mcp",
        intent: Intent::CookieNotAccepted,
        probe_path: "/mcp",
        probe_body: MCP_INITIALIZE,
    },
];

/// The inventory row of one route.
fn row(path: &str) -> &'static Operation {
    INVENTORY
        .iter()
        .find(|row| row.path == path)
        .unwrap_or_else(|| panic!("route {path} is not in the inventory"))
}

/// Parses the response body as one JSON object and returns the exact static
/// `code` field, or `None` when the body is not a JSON object carrying a
/// string code. Only this closed static code ever reaches diagnostics.
fn exact_error_code(response: &str) -> Option<String> {
    let json: serde_json::Value = serde_json::from_str(body_text(response)).ok()?;
    json.as_object()?.get("code")?.as_str().map(str::to_owned)
}

/// A complete host on a reserved loopback port with one issued synthetic
/// session. Nothing is seeded and no scope is bound: the principal is
/// authenticated but holds no grant, which is all the guard rows need.
struct ArmedHost {
    fixture: Fixture,
    config: ServerConfig,
    session: IssuedBrowserSession,
    bind: std::net::SocketAddr,
    host: HostHandle,
}

async fn arm_complete_host(subject: &str) -> ArmedHost {
    let config = format!("{}{SESSION_KEYS}", full_console_config(PENDING_LOGIN));
    let fixture = Fixture::new(&config);
    write_prerequisites(&fixture);
    fixture.seed().await;
    let parsed = parse_fixture_config(&fixture);
    assert_complete_login_runtime(&fixture, &parsed);
    let session =
        issue_restored_session(&fixture, &parsed, ISSUER, subject, FIXED_POLICY_FINGERPRINT).await;
    let bind = reserve_loopback_addr();
    let host = start_host(host_args(&fixture, bind)).await;
    assert_host_ready(bind).await;
    ArmedHost {
        fixture,
        config: parsed,
        session,
        bind,
        host,
    }
}

impl ArmedHost {
    /// The proof for the armed session: an independent derivation over the
    /// fixture's provisioned policy, never a copy of any response value.
    fn session_proof(&self) -> String {
        expected_proof(&self.fixture, &self.config, self.session.digest())
    }

    /// A well-formed proof bound to a different session digest.
    fn foreign_proof(&self) -> String {
        expected_proof(&self.fixture, &self.config, &[0xff; 32])
    }

    /// The origin the fixture's proof policy accepts.
    fn origin(&self) -> &str {
        &self
            .config
            .browser_request_proof
            .as_ref()
            .expect("fixture request-proof config")
            .origin
    }

    /// Control: the armed session must authenticate on this host right now,
    /// so a row's outcome is attributable to the route alone. Observed: 404
    /// `NOT_FOUND`, the per-type visibility of an authenticated principal
    /// that holds no grant.
    async fn assert_session_live(&self) {
        let (status, response) =
            raw_get(self.bind, OBJECT_PATH, &cookie_header(&self.session)).await;
        assert_ne!(
            status, 401,
            "liveness control: the session cookie must authenticate, got {status}"
        );
        assert!(
            !body_text(&response).contains("UNAUTHENTICATED"),
            "liveness control: no unauthenticated envelope for a live session"
        );
    }
}

/// Drives one Mutation row over the production router.
async fn assert_mutation_row(path: &str) {
    let row = row(path);
    assert_eq!(
        row.intent,
        Intent::Mutation,
        "{path} must be registered as a mutation"
    );

    let armed = arm_complete_host("route-inventory-mutator").await;
    armed.assert_session_live().await;
    let cookie = cookie_header(&armed.session);
    let origin = armed.origin();
    let proof = armed.session_proof();
    let foreign_proof = armed.foreign_proof();

    // Every rejected presentation: a valid session cookie whose proof is
    // absent, wrong, or presented under the wrong Origin.
    let rejected = [
        ("no proof fields", cookie.clone()),
        (
            "matching Origin only",
            format!("{cookie}Origin: {origin}\r\n"),
        ),
        (
            "wrong proof under the matching Origin",
            format!("{cookie}Origin: {origin}\r\nX-Of-Csrf: {foreign_proof}\r\n"),
        ),
        (
            "valid proof without an Origin",
            format!("{cookie}X-Of-Csrf: {proof}\r\n"),
        ),
        (
            "valid proof under a mismatched Origin",
            format!("{cookie}Origin: {MISMATCHED_ORIGIN}\r\nX-Of-Csrf: {proof}\r\n"),
        ),
    ];
    for (presentation, headers) in &rejected {
        let (status, response) = raw_request(
            armed.bind,
            row.method,
            row.probe_path,
            headers,
            row.probe_body,
        )
        .await;
        assert_eq!(
            status, 403,
            "{path} ({presentation}): must be exactly 403, got {status}"
        );
        assert_eq!(
            exact_error_code(&response).as_deref(),
            Some("CSRF_MISMATCH"),
            "{path} ({presentation}): the rejection code must be exactly CSRF_MISMATCH"
        );
    }

    // The accepted presentation. Observed on the complete host: the proof
    // gate passes and the later stage answers 400 `INVALID_REQUEST` for
    // `/api/actions/{action}` (the empty body is rejected only after the
    // gate) and 204 for `/api/auth/logout` (which revokes the session, so it
    // runs last).
    let headers = format!("{cookie}Origin: {origin}\r\nX-Of-Csrf: {proof}\r\n");
    let (status, response) = raw_request(
        armed.bind,
        row.method,
        row.probe_path,
        &headers,
        row.probe_body,
    )
    .await;
    assert_ne!(
        exact_error_code(&response).as_deref(),
        Some("CSRF_MISMATCH"),
        "{path}: a valid proof must never be the proof mismatch"
    );
    assert_ne!(
        status, 401,
        "{path}: a valid proof over a valid session must never be the unauthenticated rejection, got {status}"
    );

    stop_host(armed.host).await;
}

#[tokio::test]
async fn mutation_route_actions_requires_a_session_bound_proof() {
    assert_mutation_row("/api/actions/{action}").await;
}

#[tokio::test]
async fn mutation_route_logout_requires_a_session_bound_proof() {
    assert_mutation_row("/api/auth/logout").await;
}

#[tokio::test]
async fn read_routes_accept_the_cookie_without_any_proof() {
    let armed = arm_complete_host("route-inventory-reader").await;
    armed.assert_session_live().await;
    // Each probe carries the cookie and no proof field at all. Observed: 400
    // `INVALID_REQUEST` — the empty body is rejected only after the cookie
    // leg, which asks for no proof on a read intent.
    for path in ["/api/query", "/api/aggregate"] {
        let row = row(path);
        assert_eq!(
            row.intent,
            Intent::Read,
            "{path} must be registered as a read"
        );
        let (status, response) = raw_request(
            armed.bind,
            row.method,
            row.probe_path,
            &cookie_header(&armed.session),
            row.probe_body,
        )
        .await;
        assert_ne!(
            exact_error_code(&response).as_deref(),
            Some("CSRF_MISMATCH"),
            "{path}: a read intent never demands a proof"
        );
        assert_ne!(
            status, 401,
            "{path}: the valid session cookie must authenticate without a proof, got {status}"
        );
    }
    stop_host(armed.host).await;
}

#[tokio::test]
async fn mcp_route_does_not_accept_the_session_cookie() {
    let row = row("/mcp");
    assert_eq!(row.intent, Intent::CookieNotAccepted);

    let armed = arm_complete_host("route-inventory-mcp-user").await;
    armed.assert_session_live().await;

    // The session cookie is the only credential the request presents.
    let headers = format!(
        "{}Content-Type: application/json\r\nAccept: application/json, text/event-stream\r\n",
        cookie_header(&armed.session)
    );
    let (status, response) = raw_request(
        armed.bind,
        row.method,
        row.probe_path,
        &headers,
        row.probe_body,
    )
    .await;
    assert_eq!(
        status, 401,
        "POST /mcp with only the session cookie must be exactly 401, got {status}"
    );
    assert_eq!(
        exact_error_code(&response).as_deref(),
        Some("UNAUTHENTICATED"),
        "POST /mcp with only the session cookie must carry exactly the UNAUTHENTICATED code"
    );

    // The refused carrier left the session itself untouched.
    armed.assert_session_live().await;
    stop_host(armed.host).await;
}

#[test]
fn every_non_get_openapi_operation_is_registered() {
    let document: serde_json::Value =
        serde_json::from_str(&ontoforge_server::api::openapi::render())
            .expect("OpenAPI document parses as JSON");
    let paths = document["paths"]
        .as_object()
        .expect("OpenAPI document carries a paths object");
    assert!(!paths.is_empty(), "OpenAPI document must expose its paths");

    let mut unregistered = Vec::new();
    for (path, item) in paths {
        let Some(operations) = item.as_object() else {
            continue;
        };
        for method in operations.keys() {
            let read_only = matches!(
                method.to_ascii_lowercase().as_str(),
                "get" | "head" | "options"
            );
            if PATH_ITEM_FIELDS.contains(&method.as_str()) || read_only {
                continue;
            }
            let registered = INVENTORY
                .iter()
                .any(|row| row.path == path && row.method.eq_ignore_ascii_case(method));
            if !registered {
                unregistered.push(format!("{method} {path}"));
            }
        }
    }
    assert!(
        unregistered.is_empty(),
        "operations missing from the route inventory: {unregistered:?}"
    );
}
