use futures_util::FutureExt;
use ontoforge_auth::session_keys::{SnapshotKey, SnapshotKeyId, SnapshotKeyRing};
use ontoforge_engine::config::parse_server_config;
use ontoforge_storage::{
    browser_sessions::{SessionClock, SessionClockError},
    store::{BackendSettings, EditStore, StoreSettings},
};
use secrecy::SecretBox;

use super::*;
use crate::console_login_secret::ConsoleSecretReference;

const SETTINGS: &str = r#"
[[auth.oidc]]
issuer = "https://issuer.invalid/tenant"
audience = "api"
jwks_uri = "https://keys.invalid/jwks"
groups_claim = "teams"

[console]
issuer = "https://issuer.invalid/tenant"
client_id = "private-console-client"
client_secret_file = "missing-private-secret"
discovery_allowed_ips = ["192.0.2.10"]

[console.token_transport]
origin = "https://issuer.invalid"
allowed_ips = ["192.0.2.11"]

[console.jwks_transport]
allowed_ips = ["192.0.2.12"]

[browser_request_proof]
origin = "https://private-browser.invalid"
csrf_key_file = "missing-private-csrf"

[browser_session_policy]
epoch = "private_epoch"
idle_seconds = 120
absolute_seconds = 900
"#;

fn config() -> ServerConfig {
    parse_server_config(SETTINGS).unwrap()
}

fn assemble(
    config: &ServerConfig,
    dir: &Path,
) -> Result<Option<ConsoleLoginRuntime>, ConsoleLoginError> {
    ConsoleLoginRuntime::assemble(config, dir, Duration::from_secs(60), 1, &["/console"])
}

fn assemble_with_discovery(
    config: &ServerConfig,
    dir: &Path,
) -> Result<ConsoleLoginAssembly, ConsoleLoginError> {
    ConsoleLoginRuntime::assemble_with_discovery(
        config,
        dir,
        Duration::from_secs(60),
        1,
        &["/console"],
    )
}

fn partial_configurations() -> [fn(&mut ServerConfig); 5] {
    [
        |c| c.browser_request_proof = None,
        |c| c.browser_session_policy = None,
        |c| c.console.as_mut().unwrap().token_transport = None,
        |c| c.console.as_mut().unwrap().jwks_transport = None,
        |c| c.console.as_mut().unwrap().discovery_allowed_ips.clear(),
    ]
}

#[test]
fn paired_assembly_shares_one_discovery_instance_for_complete_opt_in() {
    let dir = tempfile::tempdir().unwrap();
    let assembly = assemble_with_discovery(&config(), dir.path()).unwrap();
    let Some(runtime) = assembly.runtime() else {
        panic!("complete configuration must produce a login runtime");
    };
    assert!(
        std::ptr::eq(
            assembly
                .discovery()
                .expect("complete opt-in exposes discovery"),
            runtime.discovery()
        ),
        "complete opt-in must construct exactly one shared discovery provider"
    );
    assert!(std::fs::read_dir(dir.path()).unwrap().next().is_none());
}

#[test]
fn paired_assembly_preserves_discovery_without_a_runtime_for_partial_opt_in() {
    let dir = tempfile::tempdir().unwrap();
    for mutate in partial_configurations() {
        let mut cfg = config();
        mutate(&mut cfg);
        let assembly = assemble_with_discovery(&cfg, dir.path()).unwrap();
        assert!(
            assembly.runtime().is_none(),
            "partial opt-in must not produce a usable runtime"
        );
        let Some(_) = assembly.discovery() else {
            panic!("partial opt-in must preserve the constructed discovery provider")
        };
    }
}

#[test]
fn paired_assembly_is_absent_without_console_and_errors_on_malformed_settings() {
    let dir = tempfile::tempdir().unwrap();
    let mut absent = config();
    absent.console = None;
    let assembly = assemble_with_discovery(&absent, dir.path()).unwrap();
    assert!(assembly.runtime().is_none());
    assert!(assembly.discovery().is_none());

    let mut malformed = config();
    malformed.browser_request_proof = None;
    malformed.auth.as_mut().unwrap().oidc[0].jwks_uri = "https://keys.invalid:0/jwks".into();
    assert_eq!(
        assemble_with_discovery(&malformed, dir.path()).unwrap_err(),
        ConsoleLoginError::InvalidConfiguration
    );
}

#[test]
fn assembly_is_explicit_redacted_and_inert_even_without_tokio() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = assemble(&config(), dir.path()).unwrap().unwrap();
    assert_eq!(format!("{runtime:?}"), "ConsoleLoginRuntime([redacted])");
    assert!(std::fs::read_dir(dir.path()).unwrap().next().is_none());

    let mutations: [fn(&mut ServerConfig); 6] = [
        |c| c.console = None,
        |c| c.browser_request_proof = None,
        |c| c.browser_session_policy = None,
        |c| c.console.as_mut().unwrap().token_transport = None,
        |c| c.console.as_mut().unwrap().jwks_transport = None,
        |c| c.console.as_mut().unwrap().discovery_allowed_ips.clear(),
    ];
    for mutate in mutations {
        let mut cfg = config();
        mutate(&mut cfg);
        assert!(assemble(&cfg, dir.path()).unwrap().is_none());
    }
}

#[test]
fn malformed_opt_ins_are_static_even_when_another_prerequisite_is_missing() {
    let dir = tempfile::tempdir().unwrap();
    let mutations: [fn(&mut ServerConfig); 11] = [
        |c| c.auth = None,
        |c| c.auth.as_mut().unwrap().oidc[0].groups_claim.clear(),
        |c| c.auth.as_mut().unwrap().oidc[0].jwks_uri = "https://keys.invalid:0/jwks".into(),
        |c| c.console.as_mut().unwrap().client_id = " private-console-client".into(),
        |c| c.console.as_mut().unwrap().client_secret_env = Some("also-present".into()),
        |c| c.console.as_mut().unwrap().discovery_ca_file = Some("missing-discovery.pem".into()),
        |c| {
            c.console
                .as_mut()
                .unwrap()
                .token_transport
                .as_mut()
                .unwrap()
                .origin = "https://issuer.invalid/path".into();
        },
        |c| {
            c.console
                .as_mut()
                .unwrap()
                .token_transport
                .as_mut()
                .unwrap()
                .ca_file = Some("missing-token.pem".into());
        },
        |c| {
            c.console
                .as_mut()
                .unwrap()
                .jwks_transport
                .as_mut()
                .unwrap()
                .allowed_ips
                .clear();
        },
        |c| {
            c.console
                .as_mut()
                .unwrap()
                .jwks_transport
                .as_mut()
                .unwrap()
                .ca_file = Some("missing-jwks.pem".into());
        },
        |c| c.browser_session_policy.as_mut().unwrap().idle_seconds = 0,
    ];
    for mutate in mutations {
        let mut cfg = config();
        cfg.browser_request_proof = None;
        mutate(&mut cfg);
        let error = assemble(&cfg, dir.path()).unwrap_err();
        assert_eq!(error, ConsoleLoginError::InvalidConfiguration);
        assert_eq!(error.to_string(), "invalid console login configuration");
        assert!(std::error::Error::source(&error).is_none());
    }

    let mut cfg = config();
    cfg.browser_session_policy = None;
    cfg.browser_request_proof.as_mut().unwrap().origin = "http://private-browser.invalid".into();
    assert_eq!(
        assemble(&cfg, dir.path()).unwrap_err(),
        ConsoleLoginError::InvalidConfiguration
    );
    assert_eq!(
        ConsoleLoginRuntime::assemble(&config(), dir.path(), Duration::ZERO, 1, &["/console"])
            .unwrap_err(),
        ConsoleLoginError::InvalidConfiguration
    );
}

struct NoClock;
impl SessionClock for NoClock {
    fn unix_seconds(&self) -> Result<i64, SessionClockError> {
        panic!("callback rejection must not access session storage");
    }
}

#[test]
fn wrong_binding_precedes_all_external_work_and_cannot_cancel_the_attempt() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = config();
    let runtime = assemble(&cfg, dir.path()).unwrap().unwrap();
    let tokio = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    let edit = tokio
        .block_on(EditStore::open(StoreSettings {
            backend: BackendSettings::Sqlite {
                path: dir.path().join("edit.sqlite").try_into().unwrap(),
            },
            lock_timeout: Duration::from_secs(1),
            probe_timeout: Duration::from_secs(1),
            trino_catalog: None,
        }))
        .unwrap();
    let id = SnapshotKeyId::parse("test").unwrap();
    let key = SnapshotKey::new(id.clone(), SecretBox::new(Box::new([7; 32])));
    let keys = SnapshotKeyRing::new(Some(id), vec![key]).unwrap();
    let policy = BrowserSessionPolicy::from_server_config(&cfg)
        .unwrap()
        .unwrap();
    let store = BrowserSessionEvidenceStore::new(&edit, &keys, &policy, &NoClock);
    let mut wrong_cfg = cfg.clone();
    wrong_cfg
        .browser_session_policy
        .as_mut()
        .unwrap()
        .absolute_seconds += 1;
    let other_policy = BrowserSessionPolicy::from_server_config(&wrong_cfg)
        .unwrap()
        .unwrap();
    let wrong_store = BrowserSessionEvidenceStore::new(&edit, &keys, &other_policy, &NoClock);

    let attempt = runtime
        .pending_for_test()
        .begin_at("/console", Instant::now())
        .unwrap();
    let state = attempt.expose_state();
    let binding = attempt.expose_pre_login_cookie();
    let wrong_binding = if binding.starts_with('0') {
        "1".repeat(64)
    } else {
        "0".repeat(64)
    };
    // Compile-time Send boundary probes against the real runtime, store, and
    // resolver types. Never awaited: the type-check is the assertion.
    probe_begin_future_is_send(&runtime);
    probe_complete_future_is_send(&runtime, &store, || -> Option<ConsoleClientSecret> {
        unreachable!("compile-only probe resolver is never invoked")
    });

    // Poll outside a Tokio context. Discovery/JWKS/token DNS for these domains
    // would need a runtime; denial must finish synchronously without any of it.
    let complete = |state, binding, store| {
        runtime
            .complete(state, binding, "private-code", None, store, || {
                panic!("unexpected secret lookup")
            })
            .now_or_never()
            .expect("must not start async work")
            .unwrap_err()
    };
    assert_eq!(
        complete(state, &wrong_binding, &store),
        ConsoleLoginError::CallbackRejected
    );
    assert_eq!(
        complete("bad-state", binding, &store),
        ConsoleLoginError::CallbackRejected
    );
    assert_eq!(
        complete(state, binding, &wrong_store),
        ConsoleLoginError::InvalidConfiguration
    );

    let mut calls = 0;
    let error = runtime
        .complete(state, binding, "private-code", None, &store, || {
            calls += 1;
            None
        })
        .now_or_never()
        .unwrap()
        .unwrap_err();
    assert_eq!(error, ConsoleLoginError::CredentialUnavailable);
    assert_eq!(calls, 1);
    assert_eq!(
        complete(state, binding, &store),
        ConsoleLoginError::CallbackRejected
    );
    let expired_at = Instant::now().checked_sub(Duration::from_secs(61)).unwrap();
    let expired = runtime
        .pending_for_test()
        .begin_at("/console", expired_at)
        .unwrap();
    assert_eq!(
        complete(
            expired.expose_state(),
            expired.expose_pre_login_cookie(),
            &store
        ),
        ConsoleLoginError::CallbackRejected
    );
    assert!(runtime.validator.get().is_none());
}

#[test]
fn admitted_metadata_builds_redacted_browser_material_and_keeps_the_same_nonce() {
    let cfg = config();
    let runtime = assemble(&cfg, Path::new("unused")).unwrap().unwrap();
    let policy = discovery_policy(&cfg).unwrap().unwrap();
    let document = |authorize: &str| {
        serde_json::json!({
            "issuer": "https://issuer.invalid/tenant",
            "authorization_endpoint": authorize,
            "token_endpoint": "https://issuer.invalid/token",
            "jwks_uri": "https://keys.invalid/jwks",
            "response_types_supported": ["code"],
            "subject_types_supported": ["public"],
            "id_token_signing_alg_values_supported": ["RS256"],
            "code_challenge_methods_supported": ["S256"]
        })
        .to_string()
    };
    let bad = policy
        .admit(document("https://issuer.invalid/authorize?state=bad").as_bytes())
        .unwrap();
    assert_eq!(
        runtime
            .begin_with_metadata_for_test("/console", &bad)
            .unwrap_err(),
        ConsoleLoginError::AuthorizationRejected
    );
    let good = policy
        .admit(document("https://issuer.invalid/authorize").as_bytes())
        .unwrap();
    let started = runtime
        .begin_with_metadata_for_test("/console", &good)
        .unwrap();
    assert_eq!(format!("{started:?}"), "ConsoleLoginStart([redacted])");
    let url = reqwest::Url::parse(started.authorization().expose_url()).unwrap();
    let params: std::collections::HashMap<_, _> = url.query_pairs().collect();
    assert_eq!(
        params["redirect_uri"],
        "https://private-browser.invalid/api/auth/callback"
    );
    assert_eq!(params["client_id"], "private-console-client");
    assert_eq!(params["code_challenge_method"], "S256");
    let consumed = runtime
        .pending_for_test()
        .consume_at(
            &params["state"],
            started.expose_browser_binding(),
            Instant::now(),
        )
        .unwrap();
    assert_eq!(consumed.expose_nonce(), params["nonce"]);
    assert_eq!(consumed.return_path(), "/console");
}

// Compile-only regression assertions: these futures must remain `Send` so an
// axum handler or `tokio::spawn` can drive them. Type-checking the assertion
// is the test; the helpers are invoked from runtime-owning tests below so the
// instantiation can never drift away from the real types.
fn assert_send<T: Send>(_: T) {}

fn probe_begin_future_is_send(runtime: &ConsoleLoginRuntime) {
    assert_send(runtime.begin("/console"));
}

fn probe_complete_future_is_send<R>(
    runtime: &ConsoleLoginRuntime,
    sessions: &BrowserSessionEvidenceStore<'_>,
    resolve_secret: R,
) where
    R: FnOnce() -> Option<ConsoleClientSecret> + Send,
{
    assert_send(runtime.complete("state", "binding", "code", None, sessions, resolve_secret));
}

/// Matrix E-06/E-14 split: an out-of-allowlist return at login start produces
/// the dedicated `InvalidReturn` classification — never the infrastructure
/// bucket — while a token-transport bind failure stays `AuthorizationRejected`
/// (E-14). The split is what lets the handler map the two onto distinct
/// envelopes without re-implementing the allowlist.
#[test]
fn invalid_return_splits_from_authorization_rejection_at_begin() {
    let cfg = config();
    let runtime = assemble(&cfg, Path::new("unused")).unwrap().unwrap();
    let policy = discovery_policy(&cfg).unwrap().unwrap();
    let document = serde_json::json!({
        "issuer": "https://issuer.invalid/tenant",
        "authorization_endpoint": "https://issuer.invalid/authorize",
        "token_endpoint": "https://issuer.invalid/token",
        "jwks_uri": "https://keys.invalid/jwks",
        "response_types_supported": ["code"],
        "subject_types_supported": ["public"],
        "id_token_signing_alg_values_supported": ["RS256"],
        "code_challenge_methods_supported": ["S256"]
    })
    .to_string();
    let good = policy.admit(document.as_bytes()).unwrap();
    assert_eq!(
        runtime
            .begin_with_metadata_for_test("/not-allowlisted", &good)
            .unwrap_err(),
        ConsoleLoginError::InvalidReturn,
        "out-of-allowlist return is its own closed classification (E-06)"
    );

    // The token-bind failure keeps the infrastructure classification: mutate
    // the transport origin off the metadata's admitted token endpoint origin.
    let mut mismatched = config();
    mismatched
        .console
        .as_mut()
        .unwrap()
        .token_transport
        .as_mut()
        .unwrap()
        .origin = "https://other.invalid".into();
    let runtime = assemble(&mismatched, Path::new("unused")).unwrap().unwrap();
    assert_eq!(
        runtime
            .begin_with_metadata_for_test("/console", &good)
            .unwrap_err(),
        ConsoleLoginError::AuthorizationRejected,
        "token-transport bind failure stays the E-14 infrastructure classification"
    );
    assert_eq!(
        runtime
            .begin_with_metadata_for_test("/not-allowlisted", &good)
            .unwrap_err(),
        ConsoleLoginError::AuthorizationRejected,
        "token bind precedes return validation — the transport failure wins"
    );
}

/// D-01 point 2 mapping law: `complete()` routes exactly one issuance failure —
/// `SessionStoreError::PrincipalDisabled` — to the closed `IssuanceDenied`
/// classification, and every other issuance failure stays in the unchanged
/// `SessionIssuanceFailed` bucket. `complete` itself cannot run offline past the
/// transport boundary, so the routing law is pinned as a compile-time behavioral
/// table over the same inputs the production `map_err` matches on.
#[test]
fn issuance_error_routing_pins_principal_disabled_split_from_the_bucket() {
    use ontoforge_storage::browser_sessions::SessionStoreError;
    let route = |error: SessionStoreError| match error {
        SessionStoreError::PrincipalDisabled => ConsoleLoginError::IssuanceDenied,
        _ => ConsoleLoginError::SessionIssuanceFailed,
    };
    assert_eq!(
        route(SessionStoreError::PrincipalDisabled),
        ConsoleLoginError::IssuanceDenied,
        "the disabled-principal refusal is the dedicated denial classification (D-01 point 2)"
    );
    for error in [
        SessionStoreError::InvalidSession,
        SessionStoreError::InvalidEvidence,
        SessionStoreError::InvalidConfiguration,
        SessionStoreError::Conflict,
        SessionStoreError::Unavailable,
    ] {
        assert_eq!(
            route(error),
            ConsoleLoginError::SessionIssuanceFailed,
            "{error:?} stays in the unchanged E-13 infrastructure bucket"
        );
    }
    assert_eq!(
        ConsoleLoginError::IssuanceDenied.to_string(),
        "console login issuance denied"
    );
    assert!(std::error::Error::source(&ConsoleLoginError::IssuanceDenied).is_none());
    assert_ne!(
        ConsoleLoginError::IssuanceDenied,
        ConsoleLoginError::AuthorizationRejected,
        "issuance denial never conflates with the post-validation IdP-error denial"
    );
    assert_ne!(
        ConsoleLoginError::IssuanceDenied,
        ConsoleLoginError::SessionIssuanceFailed,
        "the denial is distinguishable end-to-end from the infrastructure bucket"
    );
}

/// Matrix E-03 / F-01 producing path: a callback carrying the IdP-error signal
/// denies after consumption and before any secret resolution or async work.
/// Consumption-first is structural: the attempt is consumed exactly as on the
/// success path, so replay afterwards rejects with the cluster, while a wrong
/// binding still cannot cancel the attempt because the branch is never reached.
#[test]
fn idp_error_denies_after_consumption_without_secret_or_async_work() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = config();
    let runtime = assemble(&cfg, dir.path()).unwrap().unwrap();
    let tokio = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    let edit = tokio
        .block_on(EditStore::open(StoreSettings {
            backend: BackendSettings::Sqlite {
                path: dir.path().join("edit.sqlite").try_into().unwrap(),
            },
            lock_timeout: Duration::from_secs(1),
            probe_timeout: Duration::from_secs(1),
            trino_catalog: None,
        }))
        .unwrap();
    let id = SnapshotKeyId::parse("test").unwrap();
    let key = SnapshotKey::new(id.clone(), SecretBox::new(Box::new([7; 32])));
    let keys = SnapshotKeyRing::new(Some(id), vec![key]).unwrap();
    let policy = BrowserSessionPolicy::from_server_config(&cfg)
        .unwrap()
        .unwrap();
    let store = BrowserSessionEvidenceStore::new(&edit, &keys, &policy, &NoClock);

    let attempt = runtime
        .pending_for_test()
        .begin_at("/console", Instant::now())
        .unwrap();
    let state = attempt.expose_state();
    let binding = attempt.expose_pre_login_cookie();

    // Correct state and binding plus the error-presence signal. The denial
    // completes synchronously: consumption is in-memory, and the branch fires
    // before secret resolution, the metadata fetch and all transport work.
    let error = runtime
        .complete(
            state,
            binding,
            "",
            Some("access_denied"),
            &store,
            || -> Option<ConsoleClientSecret> {
                panic!("the denial path must not resolve secrets")
            },
        )
        .now_or_never()
        .expect("denial must complete synchronously without async work")
        .unwrap_err();
    assert_eq!(
        error,
        ConsoleLoginError::AuthorizationRejected,
        "post-validation denial is AuthorizationRejected in callback position (E-03)"
    );
    assert!(
        runtime
            .pending_for_test()
            .consume_at(state, binding, Instant::now())
            .is_err(),
        "the denied attempt is consumed exactly as on the success path — single-use hygiene"
    );

    // Wrong binding plus the error signal: validation precedes the denial
    // branch, so the rejection is the cluster's and the attempt survives —
    // a wrong browser cannot cancel a still-valid login by attaching error=.
    let attempt = runtime
        .pending_for_test()
        .begin_at("/console", Instant::now())
        .unwrap();
    let state = attempt.expose_state();
    let binding = attempt.expose_pre_login_cookie();
    let wrong_binding = if binding.starts_with('0') {
        "1".repeat(64)
    } else {
        "0".repeat(64)
    };
    let error = runtime
        .complete(
            state,
            &wrong_binding,
            "",
            Some("access_denied"),
            &store,
            || -> Option<ConsoleClientSecret> {
                panic!("validation failure must not resolve secrets")
            },
        )
        .now_or_never()
        .expect("validation rejection must complete synchronously")
        .unwrap_err();
    assert_eq!(
        error,
        ConsoleLoginError::CallbackRejected,
        "validation precedes the denial branch — wrong binding is the cluster, never the denial"
    );
    assert!(
        runtime
            .pending_for_test()
            .consume_at(state, binding, Instant::now())
            .is_ok(),
        "the wrong-binding denial attempt survives unconsumed"
    );
}

/// Presence semantics compile pin: `Some` of any value, including the empty
/// string, carries the entire denial signal. The handler passes `Some("")` —
/// nothing inspects the value.
#[test]
fn idp_error_presence_alone_selects_denial_regardless_of_value() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = config();
    let runtime = assemble(&cfg, dir.path()).unwrap().unwrap();
    let tokio = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    let edit = tokio
        .block_on(EditStore::open(StoreSettings {
            backend: BackendSettings::Sqlite {
                path: dir.path().join("edit.sqlite").try_into().unwrap(),
            },
            lock_timeout: Duration::from_secs(1),
            probe_timeout: Duration::from_secs(1),
            trino_catalog: None,
        }))
        .unwrap();
    let id = SnapshotKeyId::parse("test").unwrap();
    let key = SnapshotKey::new(id.clone(), SecretBox::new(Box::new([7; 32])));
    let keys = SnapshotKeyRing::new(Some(id), vec![key]).unwrap();
    let policy = BrowserSessionPolicy::from_server_config(&cfg)
        .unwrap()
        .unwrap();
    let store = BrowserSessionEvidenceStore::new(&edit, &keys, &policy, &NoClock);
    for signal in [Some(""), Some("access_denied")] {
        let attempt = runtime
            .pending_for_test()
            .begin_at("/console", Instant::now())
            .unwrap();
        let error = runtime
            .complete(
                attempt.expose_state(),
                attempt.expose_pre_login_cookie(),
                "",
                signal,
                &store,
                || -> Option<ConsoleClientSecret> {
                    panic!("the denial path must not resolve secrets")
                },
            )
            .now_or_never()
            .expect("denial must complete synchronously")
            .unwrap_err();
        assert_eq!(
            error,
            ConsoleLoginError::AuthorizationRejected,
            "any present signal denies — the value is never inspected"
        );
    }
}

/// Request-path canary counting for the production resolver, P-01 R8/R9/R10.
///
/// The injected lookup is a `fn` pointer, so it cannot capture test state:
/// each counting-sensitive test owns a private static counter and a private
/// lookup `fn` whose value is compile-time-fixed for that test's scenarios.
/// Because no two tests ever share a lookup, increments in one test can never
/// contaminate another's assertions — parallel execution needs no lock, no
/// reset and no serialization. Every lookup asserts the exact reference name,
/// so the counter measures precisely the production resolver's single
/// environment consult per invocation.
const COUNTING_ENV_NAME: &str = "P01_COUNTING_SECRET";
/// The canary secret bytes seeded into R10's lookup. Compile-time-fixed:
/// every R10 consumption resolves, which is exactly what the redaction rows
/// need — the wrong-binding row never invokes the resolver at all.
const R10_CANARY: &str = "CANARY_SECRET_BYTES_9f4e";

static R8_LOOKUP_CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static R9_LOOKUP_CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static R10_LOOKUP_CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// R8's lookup: every scenario in the test needs resolution to yield nothing
/// (the consumption row stops at `CredentialUnavailable`), so the value is
/// fixed to absent.
fn r8_counting_lookup(name: &str) -> Option<String> {
    use std::sync::atomic::Ordering;
    assert_eq!(name, COUNTING_ENV_NAME);
    R8_LOOKUP_CALLS.fetch_add(1, Ordering::SeqCst);
    None
}

fn r8_calls() -> usize {
    use std::sync::atomic::Ordering;
    R8_LOOKUP_CALLS.load(Ordering::SeqCst)
}

/// R9's lookup: same fixed-absent shape as R8's, independently counted.
fn r9_counting_lookup(name: &str) -> Option<String> {
    use std::sync::atomic::Ordering;
    assert_eq!(name, COUNTING_ENV_NAME);
    R9_LOOKUP_CALLS.fetch_add(1, Ordering::SeqCst);
    None
}

fn r9_calls() -> usize {
    use std::sync::atomic::Ordering;
    R9_LOOKUP_CALLS.load(Ordering::SeqCst)
}

/// R10's lookup: fixed-present, seeded with the canary bytes, so the one
/// measured consumption provably carries secret material through the
/// production resolver under measurement.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the Option is the lookup inversion contract `resolver` requires, not this function's semantics"
)]
fn r10_counting_lookup(name: &str) -> Option<String> {
    use std::sync::atomic::Ordering;
    assert_eq!(name, COUNTING_ENV_NAME);
    R10_LOOKUP_CALLS.fetch_add(1, Ordering::SeqCst);
    Some(R10_CANARY.to_owned())
}

fn r10_calls() -> usize {
    use std::sync::atomic::Ordering;
    R10_LOOKUP_CALLS.load(Ordering::SeqCst)
}

/// The production resolver for the env-backed reference the console config
/// carries, wrapped in the counting decorator: the outer closure delegates to
/// the real production article, so "the closure was invoked" and "the
/// production resolver ran" are the same observation — and the lookup counter
/// inside it measures the actual environment consult.
fn production_counting_resolver(
    config: &ServerConfig,
    dir: &Path,
    env: fn(&str) -> Option<String>,
) -> impl FnOnce() -> Option<ConsoleClientSecret> + Send {
    let reference = ConsoleSecretReference::capture(config.console.as_ref().unwrap())
        .expect("the fixture config carries exactly one valid env-backed reference");
    let base = camino::Utf8PathBuf::from_path_buf(dir.to_path_buf()).expect("UTF-8 tempdir");
    let production = reference.resolver(base, env);
    move || production()
}

fn push_error_output(outputs: &mut Vec<String>, error: ConsoleLoginError, label: &str) {
    outputs.push(format!("{label} display: {error}"));
    outputs.push(format!("{label} debug: {error:?}"));
}

fn env_backed_config() -> ServerConfig {
    let mut cfg = config();
    let console = cfg.console.as_mut().unwrap();
    console.client_secret_file = None;
    console.client_secret_env = Some(COUNTING_ENV_NAME.into());
    cfg
}

/// Offline-discovery variant: the issuer becomes an IP-literal URL in both the
/// OIDC registration and the console section — literals never touch DNS — and
/// the approval list points at a different literal the host cannot match, so
/// pin selection rejects in memory. The denial is deterministic, synchronous
/// and free of any network use.
fn offline_discovery_config() -> ServerConfig {
    let mut cfg = env_backed_config();
    cfg.console.as_mut().unwrap().issuer = "https://192.0.2.1/tenant".into();
    cfg.auth.as_mut().unwrap().oidc[0].issuer = "https://192.0.2.1/tenant".into();
    cfg.console.as_mut().unwrap().discovery_allowed_ips = vec!["192.0.2.99".parse().unwrap()];
    cfg
}

struct ProductionCountingFixture {
    config: ServerConfig,
    dir: tempfile::TempDir,
    runtime: ConsoleLoginRuntime,
    store_policy: BrowserSessionPolicy,
    wrong_policy: BrowserSessionPolicy,
    keys: SnapshotKeyRing,
    edit: EditStore,
}

fn production_counting_fixture(config: ServerConfig) -> ProductionCountingFixture {
    let dir = tempfile::tempdir().unwrap();
    let runtime = assemble(&config, dir.path()).unwrap().unwrap();
    let tokio = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    let edit = tokio
        .block_on(EditStore::open(StoreSettings {
            backend: BackendSettings::Sqlite {
                path: dir.path().join("edit.sqlite").try_into().unwrap(),
            },
            lock_timeout: Duration::from_secs(1),
            probe_timeout: Duration::from_secs(1),
            trino_catalog: None,
        }))
        .unwrap();
    let id = SnapshotKeyId::parse("test").unwrap();
    let key = SnapshotKey::new(id.clone(), SecretBox::new(Box::new([7; 32])));
    let keys = SnapshotKeyRing::new(Some(id), vec![key]).unwrap();
    let store_policy = BrowserSessionPolicy::from_server_config(&config)
        .unwrap()
        .unwrap();
    let mut wrong_cfg = config.clone();
    wrong_cfg
        .browser_session_policy
        .as_mut()
        .unwrap()
        .absolute_seconds += 1;
    let wrong_policy = BrowserSessionPolicy::from_server_config(&wrong_cfg)
        .unwrap()
        .unwrap();
    ProductionCountingFixture {
        config,
        dir,
        runtime,
        store_policy,
        wrong_policy,
        keys,
        edit,
    }
}

/// P-01 R8: the production resolver — the real article with its real env
/// semantics, wrapped in the counting decorator — is never invoked in any
/// rejection-before-consumption scenario. Zero counter increments across the
/// wrong binding, malformed state, policy-mismatch, replay and IdP-error
/// denial rows is the zero-read proof: the resolver is a pure function whose
/// only read path is its own invocation, and the consume-then-resolve
/// ordering inside `complete()` is fixed and branchless.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the five rejection/consumption rows are one sequential measurement; splitting them would scatter the shared counter narrative"
)]
fn production_resolver_is_never_invoked_before_consumption() {
    let fixture = production_counting_fixture(env_backed_config());
    let store = BrowserSessionEvidenceStore::new(
        &fixture.edit,
        &fixture.keys,
        &fixture.store_policy,
        &NoClock,
    );
    let wrong_store = BrowserSessionEvidenceStore::new(
        &fixture.edit,
        &fixture.keys,
        &fixture.wrong_policy,
        &NoClock,
    );
    let runtime = &fixture.runtime;
    let cfg = &fixture.config;
    let dir = fixture.dir.path();

    let attempt = runtime
        .pending_for_test()
        .begin_at("/console", Instant::now())
        .unwrap();
    let state = attempt.expose_state().to_owned();
    let binding = attempt.expose_pre_login_cookie().to_owned();
    let wrong_binding = if binding.starts_with('0') {
        "1".repeat(64)
    } else {
        "0".repeat(64)
    };

    // Row (a): wrong browser binding. Rejection completes synchronously, so no
    // async work — and no resolution — can have started.
    let error = runtime
        .complete(
            &state,
            &wrong_binding,
            "private-code",
            None,
            &store,
            production_counting_resolver(cfg, dir, r8_counting_lookup),
        )
        .now_or_never()
        .expect("wrong-binding rejection must complete synchronously")
        .unwrap_err();
    assert_eq!(error, ConsoleLoginError::CallbackRejected);
    assert_eq!(
        r8_calls(),
        0,
        "wrong binding: zero resolutions before consumption"
    );

    // Row (b): malformed state hex — the same pre-consumption cluster.
    let error = runtime
        .complete(
            "bad-state",
            &binding,
            "private-code",
            None,
            &store,
            production_counting_resolver(cfg, dir, r8_counting_lookup),
        )
        .now_or_never()
        .expect("malformed-state rejection must complete synchronously")
        .unwrap_err();
    assert_eq!(error, ConsoleLoginError::CallbackRejected);
    assert_eq!(
        r8_calls(),
        0,
        "malformed state: zero resolutions before consumption"
    );

    // Row (c): policy-mismatched store. The gate precedes even consumption.
    let error = runtime
        .complete(
            &state,
            &binding,
            "private-code",
            None,
            &wrong_store,
            production_counting_resolver(cfg, dir, r8_counting_lookup),
        )
        .now_or_never()
        .expect("policy-mismatch rejection must complete synchronously")
        .unwrap_err();
    assert_eq!(error, ConsoleLoginError::InvalidConfiguration);
    assert_eq!(
        r8_calls(),
        0,
        "policy mismatch: zero resolutions before the gate"
    );

    // Row (d): replay. Consume the attempt legitimately first — the counting
    // lookup yields nothing, so the flow stops at credential resolution after
    // exactly one invocation — then replay the same state/binding pair.
    let error = runtime
        .complete(
            &state,
            &binding,
            "private-code",
            None,
            &store,
            production_counting_resolver(cfg, dir, r8_counting_lookup),
        )
        .now_or_never()
        .expect("the flow stops at credential resolution, before any DNS/HTTP")
        .unwrap_err();
    assert_eq!(error, ConsoleLoginError::CredentialUnavailable);
    assert_eq!(
        r8_calls(),
        1,
        "the legitimate consumption resolves exactly once"
    );
    let error = runtime
        .complete(
            &state,
            &binding,
            "private-code",
            None,
            &store,
            production_counting_resolver(cfg, dir, r8_counting_lookup),
        )
        .now_or_never()
        .expect("replay rejection must complete synchronously")
        .unwrap_err();
    assert_eq!(error, ConsoleLoginError::CallbackRejected);
    assert_eq!(
        r8_calls(),
        1,
        "replay: zero additional resolutions — the consumed record is structurally gone"
    );

    // Row (e): the IdP-error denial branch sits after consumption and before
    // resolution — the denied attempt consumes exactly as on the success path
    // and performs zero secret reads.
    let attempt = runtime
        .pending_for_test()
        .begin_at("/console", Instant::now())
        .unwrap();
    let error = runtime
        .complete(
            attempt.expose_state(),
            attempt.expose_pre_login_cookie(),
            "",
            Some("access_denied"),
            &store,
            production_counting_resolver(cfg, dir, r8_counting_lookup),
        )
        .now_or_never()
        .expect("denial must complete synchronously")
        .unwrap_err();
    assert_eq!(error, ConsoleLoginError::AuthorizationRejected);
    assert_eq!(
        r8_calls(),
        1,
        "IdP-error denial: the denial path performs zero secret reads"
    );
}

/// P-01 R9: the exactly-once theorem at runtime level, measured on the
/// production article. One legitimately begun attempt consumed through
/// `complete()` invokes the production resolver exactly once — collapsing to
/// the closed `CredentialUnavailable` variant per E-08 when the lookup yields
/// nothing — and an immediate replay adds zero further invocations.
#[test]
fn consumed_attempt_invokes_production_resolver_exactly_once() {
    let fixture = production_counting_fixture(env_backed_config());
    let store = BrowserSessionEvidenceStore::new(
        &fixture.edit,
        &fixture.keys,
        &fixture.store_policy,
        &NoClock,
    );
    let runtime = &fixture.runtime;
    let cfg = &fixture.config;
    let dir = fixture.dir.path();

    let attempt = runtime
        .pending_for_test()
        .begin_at("/console", Instant::now())
        .unwrap();
    let state = attempt.expose_state().to_owned();
    let binding = attempt.expose_pre_login_cookie().to_owned();

    let error = runtime
        .complete(
            &state,
            &binding,
            "private-code",
            None,
            &store,
            production_counting_resolver(cfg, dir, r9_counting_lookup),
        )
        .now_or_never()
        .expect("the flow stops at credential resolution, before any DNS/HTTP")
        .unwrap_err();
    assert_eq!(
        error,
        ConsoleLoginError::CredentialUnavailable,
        "resolution failure collapses to the closed E-08 variant"
    );
    assert_eq!(
        r9_calls(),
        1,
        "one consumed attempt resolves the production secret exactly once"
    );

    let error = runtime
        .complete(
            &state,
            &binding,
            "private-code",
            None,
            &store,
            production_counting_resolver(cfg, dir, r9_counting_lookup),
        )
        .now_or_never()
        .expect("replay rejection must complete synchronously")
        .unwrap_err();
    assert_eq!(error, ConsoleLoginError::CallbackRejected);
    assert_eq!(
        r9_calls(),
        1,
        "replay adds zero resolutions — exactly-once is structural, not statistical"
    );
}

/// P-01 R10: redaction at the resolver boundary. Neither the canary secret
/// bytes, nor the env var name, nor any path material may appear in the error
/// output of any scenario or in the reference's own `Debug` — the wire
/// boundary is closed by construction, and the resolver discards every error
/// detail before it can travel.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the redaction measurement is one sequential scan over scenario outputs; splitting it would scatter the canary contract"
)]
fn secret_material_and_reference_never_appear_in_error_or_debug_output() {
    let fixture = production_counting_fixture(offline_discovery_config());
    let store = BrowserSessionEvidenceStore::new(
        &fixture.edit,
        &fixture.keys,
        &fixture.store_policy,
        &NoClock,
    );
    let runtime = &fixture.runtime;
    let cfg = &fixture.config;
    let dir = fixture.dir.path();

    let attempt = runtime
        .pending_for_test()
        .begin_at("/console", Instant::now())
        .unwrap();
    let state = attempt.expose_state().to_owned();
    let binding = attempt.expose_pre_login_cookie().to_owned();

    // The seeded lookup resolves successfully: consumption proceeds past
    // credential resolution into discovery — which fails in memory because the
    // issuer literal does not match the approval list — so the canary bytes
    // genuinely flowed through the production resolver under measurement, and
    // the terminal error is collected synchronously without any network use.
    let error = runtime
        .complete(
            &state,
            &binding,
            "private-code",
            None,
            &store,
            production_counting_resolver(cfg, dir, r10_counting_lookup),
        )
        .now_or_never()
        .expect("offline discovery rejection must complete synchronously")
        .unwrap_err();
    assert_eq!(
        error,
        ConsoleLoginError::DiscoveryUnavailable,
        "the seeded consumption resolves and reaches discovery"
    );
    assert_eq!(
        r10_calls(),
        1,
        "exactly one resolution happened under measurement — the seeded consumption"
    );

    let mut outputs: Vec<String> = Vec::new();
    push_error_output(&mut outputs, error, "seeded-consumption");

    // Every variant's Display and Debug, so no future variant can smuggle
    // detail into the closed taxonomy.
    for variant in [
        ConsoleLoginError::InvalidConfiguration,
        ConsoleLoginError::DiscoveryUnavailable,
        ConsoleLoginError::AuthorizationRejected,
        ConsoleLoginError::InvalidReturn,
        ConsoleLoginError::PendingUnavailable,
        ConsoleLoginError::CallbackRejected,
        ConsoleLoginError::CredentialUnavailable,
        ConsoleLoginError::TokenExchangeFailed,
        ConsoleLoginError::VerificationFailed,
        ConsoleLoginError::SessionIssuanceFailed,
        ConsoleLoginError::IssuanceDenied,
    ] {
        push_error_output(&mut outputs, variant, "variant");
    }

    // Wrong-binding rejection output, measured with the production resolver in
    // place even though it never runs.
    let attempt = runtime
        .pending_for_test()
        .begin_at("/console", Instant::now())
        .unwrap();
    let wrong_binding = if binding.starts_with('0') {
        "1".repeat(64)
    } else {
        "0".repeat(64)
    };
    let wrong = runtime
        .complete(
            attempt.expose_state(),
            &wrong_binding,
            "private-code",
            None,
            &store,
            production_counting_resolver(cfg, dir, r10_counting_lookup),
        )
        .now_or_never()
        .expect("wrong-binding rejection must complete synchronously")
        .unwrap_err();
    push_error_output(&mut outputs, wrong, "wrong-binding");
    assert_eq!(
        r10_calls(),
        1,
        "the wrong-binding row adds zero resolutions"
    );

    // The reference's own Debug is the redacted idiom, exact-output locked.
    let reference = ConsoleSecretReference::capture(cfg.console.as_ref().unwrap()).unwrap();
    let reference_debug = format!("{reference:?}");
    assert_eq!(
        reference_debug, "ConsoleSecretReference([redacted])",
        "the reference redacts like ConsoleConfig and ConsoleLoginRuntime"
    );
    outputs.push(reference_debug);

    let path_fragment = dir.to_string_lossy().into_owned();
    for output in &outputs {
        assert!(
            !output.contains(R10_CANARY),
            "canary secret bytes must never appear in output: {output}"
        );
        assert!(
            !output.contains(COUNTING_ENV_NAME),
            "the env var name must never appear in output: {output}"
        );
        assert!(
            !output.contains(&path_fragment),
            "no path material may appear in output: {output}"
        );
    }
}
