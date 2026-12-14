//! The HTTP host command and its injectable shutdown boundary.

use std::collections::BTreeMap;
use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use camino::Utf8Path;
use ontoforge_auth::authn::Authenticator;
use ontoforge_auth::authn::dev::{DevKey, DevMode, DevVerifier};
use ontoforge_auth::console_discovery::{DiscoveryProvider, policy_from_server_config};
use ontoforge_auth::session_keyring_file::load_snapshot_keyring;
use ontoforge_auth::session_request_proof_file::load_request_proof_policy;
use ontoforge_engine::config::{AuthConfig, build_trino_engines};
use ontoforge_engine::printer::l2::McpDefaults;
use ontoforge_engine::sqlite::SqliteEngine;
use ontoforge_engine::{AnyEngine, Engine};
use ontoforge_server::ServerHost;
use ontoforge_server::console_login::{ConsoleLoginAssembly, ConsoleLoginRuntime};
use ontoforge_server::console_login_secret::ConsoleSecretInputs;
use ontoforge_storage::browser_sessions::BrowserSessionPolicy;
use ontoforge_storage::store::EditStore;

use crate::cli::ServeArgs;
use crate::reload::load_server;

/// Printed once, before serving, when a host carries browser-session
/// configuration but its console login is incomplete.
const INCOMPLETE_LOGIN_SESSION_WARNING: &str = "browser session configuration is present but console login is incomplete; session cookies are ignored (bearer credentials only)";

/// Decides which browser-session inputs a host installs. They are installed
/// only under a complete console login — the condition that mounts login,
/// logout and session introspection — so a host with an incomplete login is
/// bearer-only. The warning is returned exactly when an incomplete login was
/// handed something to install.
fn browser_session_installation<Keys, Policy, Proof>(
    login_complete: bool,
    keys: Option<Keys>,
    policy: Option<Policy>,
    proof: Option<Proof>,
) -> (
    Option<Keys>,
    Option<Policy>,
    Option<Proof>,
    Option<&'static str>,
) {
    if login_complete {
        (keys, policy, proof, None)
    } else {
        let configured = keys.is_some() || policy.is_some() || proof.is_some();
        (
            None,
            None,
            None,
            configured.then_some(INCOMPLETE_LOGIN_SESSION_WARNING),
        )
    }
}

pub fn run(args: &ServeArgs) -> u8 {
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        eprintln!("cannot start HTTP server runtime");
        return 3;
    };
    let signal_failed = Arc::new(AtomicBool::new(false));
    let failed = Arc::clone(&signal_failed);
    let exit = runtime.block_on(async {
        run_with_shutdown(args, async move {
            if tokio::signal::ctrl_c().await.is_err() {
                failed.store(true, Ordering::Relaxed);
                eprintln!("cannot listen for HTTP server shutdown signal");
            }
        })
        .await
    });
    if signal_failed.load(Ordering::Relaxed) {
        3
    } else {
        exit
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "preserves linear startup validation and failure cleanup ordering"
)]
pub async fn run_with_shutdown(
    args: &ServeArgs,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> u8 {
    if let Some(path) = &args.export_openapi {
        return match std::fs::write(path, ontoforge_server::api::openapi::render()) {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("cannot write OpenAPI document: {error}");
                1
            }
        };
    }
    let options = crate::cli::dev_options();
    let mut dev_state = None;
    let server_config = if let Some(path) = &args.server_config {
        if options.reset {
            eprintln!("--reset is only valid when --dev creates the default dev service");
            return 1;
        }
        path.clone()
    } else if args.dev {
        match crate::dev::prepare(&options) {
            Ok(state) => {
                let path = state.config.clone();
                dev_state = Some(state);
                path
            }
            Err(error) => {
                eprintln!("cannot prepare dev service: {error}");
                return 1;
            }
        }
    } else {
        eprintln!("HTTP server needs --server-config unless --dev or --export-openapi is used");
        return 1;
    };
    let Ok(server) = load_server(&server_config) else {
        eprintln!("invalid server configuration for HTTP server");
        return 1;
    };
    let dir = server_config
        .parent()
        .filter(|dir| !dir.as_str().is_empty())
        .unwrap_or(Utf8Path::new("."));
    let Ok(browser_session_policy) = BrowserSessionPolicy::from_server_config(&server.config)
    else {
        eprintln!("invalid browser session policy");
        return 1;
    };
    let Ok(browser_session_keys) = server
        .config
        .browser_session_keys
        .as_ref()
        .map(|config| load_snapshot_keyring(config, dir))
        .transpose()
    else {
        eprintln!("cannot load browser session snapshot keys");
        return 1;
    };
    let browser_request_proof = match server
        .config
        .browser_request_proof
        .as_ref()
        .map(|config| load_request_proof_policy(config, dir))
        .transpose()
    {
        Ok(policy) => policy,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    let pending_login = server
        .config
        .console
        .as_ref()
        .and_then(|console| console.pending_login.as_ref());
    let console_login_assembly = if let Some(pending) = pending_login {
        // Same-config paired assembly: exactly one discovery provider is built.
        // Malformed supplied login settings (including the pending policy itself,
        // which is validated by the pending-login component) fail before any
        // startup side effect.
        let return_paths: Vec<&str> = pending.return_paths.iter().map(String::as_str).collect();
        let assembly = ConsoleLoginRuntime::assemble_with_discovery(
            &server.config,
            dir.as_std_path(),
            std::time::Duration::from_secs(pending.ttl_seconds),
            pending.capacity,
            &return_paths,
        );
        let Ok(assembly) = assembly else {
            eprintln!("invalid console login configuration");
            return 1;
        };
        // A fully configured opt-in fails closed without provisioned snapshot keys
        // or under `--dev`. DiscoveryOnly outcomes remain discovery-only.
        if matches!(assembly, ConsoleLoginAssembly::Complete(_)) {
            if args.dev {
                eprintln!("console login is not available in dev mode");
                return 1;
            }
            let keys_provisioned = browser_session_keys
                .as_ref()
                .is_some_and(|ring| ring.for_encryption().is_ok());
            if !keys_provisioned {
                eprintln!("console login requires provisioned snapshot keys");
                return 1;
            }
        }
        assembly
    } else {
        // Legacy compatibility: configurations without `[console.pending_login]`
        // keep the original independent discovery construction and diagnostics.
        // Even a complete set of other prerequisites does not produce a runtime.
        let Ok(console_policy) = policy_from_server_config(&server.config) else {
            eprintln!("invalid console discovery policy");
            return 1;
        };
        let Ok(console_discovery) = console_policy
            .map(|policy| DiscoveryProvider::new(policy, dir.as_std_path()))
            .transpose()
        else {
            eprintln!("cannot load console discovery trust");
            return 1;
        };
        match console_discovery {
            Some(discovery) => ConsoleLoginAssembly::DiscoveryOnly(Box::new(discovery)),
            None => ConsoleLoginAssembly::Absent,
        }
    };
    let Some(query) = &server.config.query else {
        eprintln!("HTTP server needs signing_key_file in [query]");
        return 1;
    };
    let Ok(signing_key) = query.load_signing_key(dir) else {
        eprintln!("cannot load HTTP server query signing key");
        return 1;
    };
    let auth_config = server.config.auth.unwrap_or_else(|| AuthConfig {
        oidc: Vec::new(),
        principal_attrs: BTreeMap::new(),
        dev: None,
    });
    let Ok(mut auth) = Authenticator::from_config(&auth_config, dir) else {
        eprintln!("invalid authentication configuration");
        return 1;
    };
    if args.dev {
        let Some(file) = auth_config
            .dev
            .as_ref()
            .and_then(|dev| dev.key_file.as_deref())
        else {
            eprintln!("--dev needs key_file in [auth.dev]");
            return 1;
        };
        let Ok(key) = DevKey::load_or_create(&dir.join(file)) else {
            eprintln!("cannot open development signing key");
            return 1;
        };
        auth = auth.with_dev(DevVerifier::new(
            DevMode::enable_insecure(),
            key,
            &auth_config.principal_attrs,
        ));
    }
    let Ok(store) = EditStore::open(server.settings).await else {
        eprintln!("cannot open HTTP server edit store");
        return 3;
    };
    let store = Arc::new(store);
    if let Some(state) = &dev_state
        && let Err(error) = crate::dev::seed_store(state, &store).await
    {
        let _ = store.read_audit().shutdown().await;
        eprintln!("cannot initialize dev store: {error}");
        return 3;
    }
    let Ok(listener) = tokio::net::TcpListener::bind(args.bind).await else {
        eprintln!("cannot bind HTTP listener");
        let _ = store.read_audit().shutdown().await;
        return 3;
    };
    let mut l2_runtime = None;
    let engine = if let Some(state) = &dev_state {
        match crate::dev::build_engine(state).await {
            Ok(engine) => engine,
            Err(error) => {
                let _ = store.read_audit().shutdown().await;
                eprintln!("{error}");
                return 3;
            }
        }
    } else if let Some(config) = server.config.trino.clone() {
        let Ok(mut engines) = build_trino_engines(&config, dir, &|name| std::env::var(name).ok())
        else {
            let _ = store.read_audit().shutdown().await;
            eprintln!("cannot initialize configured query engine");
            return 1;
        };
        if let Some(l2) = engines.l2.take() {
            let l2 = Arc::new(l2);
            let Ok(monitor_ontology) =
                build_trino_engines(&config, dir, &|name| std::env::var(name).ok())
            else {
                let _ = store.read_audit().shutdown().await;
                eprintln!("cannot initialize L2 monitor query engine");
                return 1;
            };
            let Ok(monitor) = l2
                .clone()
                .start_l2_acl_monitor(Arc::new(monitor_ontology.ontology))
                .await
            else {
                let _ = store.read_audit().shutdown().await;
                let _ = l2.drain_cancellations().await;
                eprintln!("cannot initialize L2 ACL monitor");
                return 3;
            };
            l2_runtime = Some((l2, monitor));
        }
        AnyEngine::Trino(engines.ontology)
    } else {
        let Ok(engine) = SqliteEngine::in_memory().await else {
            let _ = store.read_audit().shutdown().await;
            eprintln!("cannot initialize query engine");
            return 3;
        };
        AnyEngine::Sqlite(engine)
    };
    let engine = Arc::new(engine);
    let host = ServerHost::new(
        Arc::clone(&store),
        Arc::clone(&engine),
        auth,
        auth_config,
        signing_key,
    );
    let Ok(mut host) = host else {
        cleanup_startup(&store, &engine, l2_runtime).await;
        eprintln!("cannot initialize HTTP server signing key");
        return 3;
    };
    // Browser-session state is installed under exactly the same `Complete`
    // condition the route registration keys on — one truth, two consumers, no
    // drift surface. Key, policy and proof loading above is unchanged: an
    // invalid input still fails startup at its own loading step.
    let login_complete = matches!(console_login_assembly, ConsoleLoginAssembly::Complete(_));
    let (browser_session_keys, browser_session_policy, browser_request_proof, warning) =
        browser_session_installation(
            login_complete,
            browser_session_keys,
            browser_session_policy,
            browser_request_proof,
        );
    host.browser_session_keys = browser_session_keys;
    host.browser_session_policy = browser_session_policy;
    host.browser_request_proof = browser_request_proof;
    // Per-request resolver inputs follow the same condition. Evaluated before
    // the assembly moves into the host. Capture stays per-request and pure;
    // nothing is resolved here.
    host.console_login_client_secret = match &server.config.console {
        Some(console) if login_complete => {
            Some(ConsoleSecretInputs::new(console.clone(), dir.to_owned()))
        }
        _ => None,
    };
    host.console_login_assembly = console_login_assembly;
    ontoforge_server::state::set_mcp_defaults(&store, deployment_mcp_defaults(args));
    if let Some((l2, monitor)) = l2_runtime {
        if ontoforge_server::state::set_l2_engine(&store, l2).is_err() {
            cleanup_failed_install(&host, monitor).await;
            eprintln!("cannot install L2 query engine");
            return 3;
        }
        if let Err(monitor) = host.install_l2_monitor(monitor) {
            cleanup_failed_install(&host, monitor).await;
            eprintln!("cannot install L2 ACL monitor");
            return 3;
        }
    }
    if let Some(warning) = warning {
        eprintln!("{warning}");
    }
    match Arc::new(host).serve(listener, shutdown).await {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("{error}");
            3
        }
    }
}

async fn cleanup_failed_install(
    host: &ServerHost<AnyEngine>,
    monitor: ontoforge_engine::trino::l2_monitor::L2AclMonitor,
) {
    let cleanup = monitor.cleanup_handle();
    let _ = tokio::time::timeout(ontoforge_server::lifecycle::SHUTDOWN_TIMEOUT, async {
        let _ = tokio::join!(
            monitor.shutdown(),
            ontoforge_server::lifecycle::ServerLifecycle::new(host).shutdown()
        );
        let _ = cleanup.drain().await;
    })
    .await;
}

async fn cleanup_startup(
    store: &EditStore,
    engine: &AnyEngine,
    l2: Option<(
        Arc<ontoforge_engine::trino::TrinoEngine>,
        ontoforge_engine::trino::l2_monitor::L2AclMonitor,
    )>,
) {
    let deadline = tokio::time::Instant::now() + ontoforge_server::lifecycle::SHUTDOWN_TIMEOUT;
    let _ = tokio::time::timeout_at(
        deadline - std::time::Duration::from_secs(4),
        store.read_audit().shutdown(),
    )
    .await;
    let mut l2_engine = None;
    let mut cleanup = None;
    if let Some((l2, monitor)) = l2 {
        cleanup = Some(monitor.cleanup_handle());
        l2_engine = Some(l2);
        let _ = tokio::time::timeout_at(
            deadline - std::time::Duration::from_secs(2),
            monitor.shutdown(),
        )
        .await;
    }
    let _ = tokio::time::timeout_at(deadline, async {
        let (core, l2, monitor) = tokio::join!(
            engine.drain_cancellations(),
            async {
                if let Some(l2) = l2_engine {
                    l2.drain_cancellations().await
                } else {
                    Ok(())
                }
            },
            async {
                if let Some(cleanup) = cleanup {
                    cleanup.drain().await
                } else {
                    Ok(())
                }
            }
        );
        core.and(l2).and(monitor)
    })
    .await;
}

fn deployment_mcp_defaults(args: &ServeArgs) -> McpDefaults {
    let _ = args;
    crate::cli::mcp_defaults()
}

#[cfg(test)]
#[path = "../tests/unit/serve.test.rs"]
mod tests;

/// Inline rather than beside the other `serve` unit tests because
/// `tests/unit/serve.test.rs` is also included textually by the `cli_shutdown`
/// and `cli_l2_identity` integration targets, where the private items of this
/// module are out of reach.
#[cfg(test)]
mod browser_session_installation_tests {
    use super::{INCOMPLETE_LOGIN_SESSION_WARNING, browser_session_installation};

    /// All sixteen combinations of login completeness and the three optional
    /// browser-session inputs: everything is installed exactly under a
    /// complete login, and the warning appears exactly when an incomplete
    /// login was handed something to install.
    #[test]
    fn browser_session_state_installs_only_under_a_complete_login() {
        let mut combinations = 0;
        for login_complete in [false, true] {
            for keys in [None, Some("keys")] {
                for policy in [None, Some("policy")] {
                    for proof in [None, Some("proof")] {
                        combinations += 1;
                        let configured = keys.is_some() || policy.is_some() || proof.is_some();
                        let (installed_keys, installed_policy, installed_proof, warning) =
                            browser_session_installation(login_complete, keys, policy, proof);
                        if login_complete {
                            assert_eq!(
                                (installed_keys, installed_policy, installed_proof),
                                (keys, policy, proof),
                                "a complete login installs everything it was given"
                            );
                            assert_eq!(warning, None, "a complete login never warns");
                        } else {
                            assert_eq!(
                                (installed_keys, installed_policy, installed_proof),
                                (None, None, None),
                                "an incomplete login installs no browser-session state"
                            );
                            assert_eq!(
                                warning,
                                configured.then_some(INCOMPLETE_LOGIN_SESSION_WARNING),
                                "an incomplete login warns exactly when something was configured"
                            );
                        }
                    }
                }
            }
        }
        assert_eq!(combinations, 16, "every combination is exercised");
    }
}
