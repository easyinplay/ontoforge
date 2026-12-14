//! Authenticated HTTP host sharing the ontology services and durable read audit.

use std::future::{Future, IntoFuture};
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use ontoforge_auth::authn::Authenticator;
use ontoforge_auth::session_keys::SnapshotKeyRing;
use ontoforge_auth::session_request_proof_file::RequestProofPolicy;
use ontoforge_engine::Engine;
use ontoforge_engine::config::AuthConfig;
use ontoforge_query::{QueryError, TokenCodec};
use ontoforge_storage::browser_sessions::BrowserSessionPolicy;
use ontoforge_storage::store::EditStore;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use tokio::net::TcpListener;
use tokio::sync::Semaphore;

pub(crate) mod cache_control;
pub mod console_login;
pub mod console_login_handler;
pub mod console_login_response;
pub mod console_login_secret;
pub mod context;
pub mod cookie_auth;
pub mod drift;
pub mod error;
pub mod health;
pub(crate) mod history_page;
pub mod lifecycle;
pub mod mcp;
pub mod mcp_actions;
pub mod mcp_catalog;
pub mod rest;
pub mod session_introspection;
pub mod session_logout;
pub(crate) mod session_retention;
pub mod state;
pub use ontoforge_api as api;

use console_login::ConsoleLoginAssembly;

pub struct ServerHost<E> {
    pub store: Arc<EditStore>,
    pub engine: Arc<E>,
    pub auth: Authenticator,
    pub auth_config: AuthConfig,
    pub tokens: TokenCodec,
    pub browser_session_keys: Option<SnapshotKeyRing>,
    /// Checked at startup when configured and owned by the host; no request path uses it.
    pub browser_session_policy: Option<BrowserSessionPolicy>,
    /// Owned startup policy, inert until explicitly consumed; does not activate
    /// authentication. No hot reload: file/config changes require reconstruction.
    pub browser_request_proof: Option<RequestProofPolicy>,
    /// Single host-owned assembly result. Legacy configurations without
    /// `[console.pending_login]` are wrapped as `DiscoveryOnly` or `Absent`;
    /// explicit pending policy uses the same-config paired assembly.
    /// The login/callback routes are registered exactly when this assembly
    /// carries a runtime.
    pub console_login_assembly: ConsoleLoginAssembly,
    /// Client-secret resolution inputs retained for per-request resolver
    /// construction. `Some` exactly when the host was wired for a complete
    /// console opt-in by serve startup; never populated in test hosts that
    /// do not need it. Not read at startup: capture is per-request and pure.
    pub console_login_client_secret: Option<console_login_secret::ConsoleSecretInputs>,
}

#[derive(Debug, Clone, Copy)]
pub struct ServerLimits {
    pub max_body_bytes: usize,
    pub max_concurrent_requests: usize,
    pub deadline: Duration,
    pub execution: ontoforge_query::ExecutionLimits,
}

impl Default for ServerLimits {
    fn default() -> Self {
        Self {
            max_body_bytes: 1024 * 1024,
            max_concurrent_requests: 32,
            deadline: Duration::from_millis(ontoforge_engine::DEFAULT_QUERY_TIMEOUT_MS),
            execution: ontoforge_query::ExecutionLimits::phase4_default(),
        }
    }
}

impl ServerLimits {
    fn validate(self) -> Result<Self, HostError> {
        let maximum = ontoforge_query::ExecutionLimits::phase4_default();
        if self.max_body_bytes == 0
            || self.max_body_bytes > 16 * 1024 * 1024
            || self.max_concurrent_requests == 0
            || self.max_concurrent_requests > 1024
            || self.deadline.is_zero()
            || self.deadline > Duration::from_secs(300)
            || self.execution.max_backend_calls == 0
            || self.execution.max_backend_calls > maximum.max_backend_calls
            || self.execution.max_raw_candidates == 0
            || self.execution.max_raw_candidates > maximum.max_raw_candidates
            || self.execution.max_backfill_keys == 0
            || self.execution.max_backfill_keys > maximum.max_backfill_keys
            || self.execution.max_decoded_bytes == 0
            || self.execution.max_decoded_bytes > maximum.max_decoded_bytes
        {
            return Err(HostError::Limits);
        }
        Ok(self)
    }
}

pub const REST_ROUTE_PATHS: &[&str] = &[
    "/api/ontology",
    "/api/query",
    "/api/aggregate",
    "/api/objects/{object_type}/{pk}",
];

pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

#[derive(Debug, thiserror::Error)]
pub enum HostError {
    #[error("invalid HTTP host limits")]
    Limits,
    #[error("HTTP listener failed")]
    Listener,
    #[error("read audit drain failed")]
    AuditDrain,
    #[error("server shutdown failed")]
    Shutdown,
    #[error("source drift monitor initialization failed")]
    SourceMonitor,
}

impl From<lifecycle::LifecycleError> for HostError {
    fn from(error: lifecycle::LifecycleError) -> Self {
        match error {
            lifecycle::LifecycleError::Audit => Self::AuditDrain,
            lifecycle::LifecycleError::Timeout
            | lifecycle::LifecycleError::Action
            | lifecycle::LifecycleError::Sessions
            | lifecycle::LifecycleError::Monitor(_)
            | lifecycle::LifecycleError::SourceMonitor
            | lifecycle::LifecycleError::Cancellation(_) => Self::Shutdown,
        }
    }
}

impl<E: Engine + Send + Sync + 'static> ServerHost<E> {
    pub fn new(
        store: Arc<EditStore>,
        engine: Arc<E>,
        auth: Authenticator,
        auth_config: AuthConfig,
        signing_key: Vec<u8>,
    ) -> Result<Self, QueryError> {
        Ok(Self {
            store,
            engine,
            auth,
            auth_config,
            tokens: TokenCodec::new(signing_key)?,
            browser_session_keys: None,
            browser_session_policy: None,
            browser_request_proof: None,
            console_login_assembly: ConsoleLoginAssembly::Absent,
            console_login_client_secret: None,
        })
    }

    pub async fn serve(
        self: Arc<Self>,
        listener: TcpListener,
        shutdown: impl Future<Output = ()> + Send + 'static,
    ) -> Result<(), HostError> {
        self.serve_with_limits(listener, shutdown, ServerLimits::default())
            .await
    }

    pub async fn serve_with_limits(
        self: Arc<Self>,
        listener: TcpListener,
        shutdown: impl Future<Output = ()> + Send + 'static,
        limits: ServerLimits,
    ) -> Result<(), HostError> {
        let mut shutdown = Box::pin(shutdown);
        let Some(limits) = self.initialize(limits, &mut shutdown).await? else {
            return Ok(());
        };
        let server_state = state::for_host(&self);
        self.serve_initialized(listener, shutdown, limits, server_state)
            .await
    }

    async fn initialize(
        &self,
        limits: ServerLimits,
        shutdown: &mut (impl Future<Output = ()> + Send + Unpin),
    ) -> Result<Option<ServerLimits>, HostError> {
        let limits = limits.validate()?;
        let server_state = state::for_host(self);
        let ready = server_state
            .start_drift(self)
            .map_err(|()| HostError::SourceMonitor)?;
        let initialized = tokio::select! {
            biased;
            () = shutdown => None,
            result = ready => Some(result),
        };
        match initialized {
            Some(Ok(Ok(()))) => Ok(Some(limits)),
            other => {
                lifecycle::ServerLifecycle::new(self).shutdown().await?;
                if other.is_none() {
                    Ok(None)
                } else {
                    Err(HostError::SourceMonitor)
                }
            }
        }
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the router chain is deliberately linear — splitting registration sequencing across helpers would scatter the exact ordering the matrix rows audit"
    )]
    async fn serve_initialized(
        self: Arc<Self>,
        listener: TcpListener,
        shutdown: impl Future<Output = ()> + Send + 'static,
        limits: ServerLimits,
        server_state: Arc<state::ServerState>,
    ) -> Result<(), HostError> {
        let admission = (
            Arc::new(Semaphore::new(limits.max_concurrent_requests)),
            limits,
            Arc::clone(&server_state),
        );
        let mcp_host = Arc::clone(&self);
        let mcp_state = Arc::clone(&server_state);
        server_state.mcp_sessions.start();
        let mcp_service = StreamableHttpService::new(
            move || {
                Ok(mcp::OntologyMcpHandler {
                    host: Arc::clone(&mcp_host),
                    limits,
                    state: Arc::clone(&mcp_state),
                })
            },
            Arc::clone(&server_state.mcp_sessions),
            StreamableHttpServerConfig::default()
                .with_cancellation_token(server_state.read_cancellation.clone())
                .with_max_request_body_bytes(limits.max_body_bytes),
        );
        let mcp_router = Router::new().nest_service("/mcp", mcp_service).layer(
            axum::middleware::from_fn_with_state(Arc::clone(&self), context::authenticate_mcp::<E>),
        );
        // Registration is keyed on the assembly outcome only — never on the
        // mere presence of `[console]` (matrix M-06) and never as a
        // register-always-plus-runtime-503 shape (M-01..M-10 require 404 for
        // the negative classes). C1/C2/C3 therefore fall through to the
        // pre-existing fallback untouched; C4 alone mounts the two routes.
        // The defensive 503 arms inside the handlers remain as depth for
        // test-constructed hosts but cannot fire through this registration.
        let console_login_active = self.console_login_assembly.runtime().is_some();
        // P-09 introspection mounting (matrix M-15/X-05, contract §6.4): the
        // delivery capability exists exactly when a complete login runtime AND
        // the provisioned request-proof policy are both present — the proof
        // cannot be derived without the policy, and a host without the complete
        // login flow never mounts the auth delivery surface at all. Without
        // either, the path keeps falling through to the pre-existing
        // auth-namespace fallback 404; inert and policy-absent hosts are
        // unchanged. Only the P-10 logout mutation keys on the same
        // conjunction today (its own flag below); no part of the bearer or
        // business read surface keys on either condition.
        let session_introspection_active =
            console_login_active && self.browser_request_proof.is_some();
        // P-10 logout mounting (matrix M-14/X-04, contract §6.4): the guarded
        // browser logout exists under exactly the same conjunction — a host
        // that cannot verify proofs must never mount the proof-gated mutation,
        // and a host without the complete login flow never mounts the auth
        // mutation surface at all. The conjunction is deliberately evaluated
        // as its own flag rather than shared with introspection: the two
        // routes are independent capabilities (delivery versus mutation) that
        // happen to share their mount condition today, and coupling one
        // route's registration to the other's flag would hide a future
        // divergence. Without either condition the path keeps falling through
        // to the pre-existing auth-namespace fallback 404 — C1/C2/C3 and
        // policy-absent hosts are byte-identical to their pre-P-10 behavior.
        let session_logout_active = console_login_active && self.browser_request_proof.is_some();
        let base_router = mcp_router
            .route("/health", axum::routing::get(health::endpoint::<E>))
            .route("/api/ontology", axum::routing::get(rest::ontology::<E>))
            .route(
                "/api/objects/{object_type}/{pk}",
                axum::routing::get(rest::object::<E>),
            )
            .route("/api/query", axum::routing::post(rest::query::<E>))
            .route("/api/aggregate", axum::routing::post(rest::aggregate::<E>))
            .route(
                "/api/actions/{action}",
                axum::routing::post(rest::action::<E>),
            )
            .route(
                "/api/commands/{command_id}",
                axum::routing::get(rest::command_result::<E>),
            )
            .route(
                "/api/objects/{object_type}/{pk}/history",
                axum::routing::get(rest::history::<E>),
            );
        let base_router = if console_login_active {
            base_router
                .route(
                    "/api/auth/login",
                    axum::routing::get(console_login_handler::login::<E>),
                )
                .route(
                    "/api/auth/callback",
                    axum::routing::get(console_login_handler::callback_adapter::<E>),
                )
        } else {
            base_router
        };
        let base_router = if session_introspection_active {
            base_router.route(
                "/api/auth/session",
                axum::routing::get(session_introspection::session::<E>),
            )
        } else {
            base_router
        };
        let base_router = if session_logout_active {
            base_router.route(
                "/api/auth/logout",
                axum::routing::post(session_logout::logout::<E>),
            )
        } else {
            base_router
        };
        let router = base_router
            .fallback(error::not_found)
            .method_not_allowed_fallback(error::method_not_allowed)
            .layer(axum::Extension(limits))
            .layer(axum::middleware::from_fn_with_state(
                admission,
                context::admit,
            ))
            // P-08 outer response finalizer: registered after (outside of)
            // admission and the application fallback, so the assembled
            // response — including fallback 404s, method-rejection 405s and
            // the cookie-leg error envelopes — passes exactly one
            // classification point before it leaves the application. Stateless
            // by construction: every input comes from the request/response
            // pair itself, so no host wiring or configuration enters here.
            .layer(axum::middleware::from_fn(
                cache_control::finalize_sensitive_response,
            ))
            .with_state(Arc::clone(&self));
        let stopping = tokio_util::sync::CancellationToken::new();
        let stopped = stopping.clone();
        let shutdown_host = Arc::clone(&self);
        let shutdown_state = Arc::clone(&server_state);
        // P-12b: the host-owned browser-session retention scheduler. The
        // driver future is built here but NOT spawned — it is pinned inside
        // this serve scope and polled next to the server under the same
        // cancellation and deadline, so no detached task can survive the
        // lifecycle. Started strictly before serving begins: its single
        // post-boot run is background work the serve scope drives in parallel
        // with request handling, so readiness never blocks on purge and the
        // run cannot miss any row already due at boot. Key/policy independent
        // — this host may carry no console assembly at all, and the scheduler
        // neither needs nor reads one.
        let (retention_stop, retention_driver) = self.retention_driver();
        // Owned pin: the driver future lives in a Box so it can be dropped
        // for real at a chosen point before the lifecycle runs — not merely
        // abandoned as a borrow when the serve scope ends. Fused so the
        // driving select may poll it to completion without a later
        // poll-after-completion panic; note a COMPLETED Fuse yields Pending
        // (never Ready) when polled again, which is exactly why the drain
        // below tracks whether the driver was already consumed and skips the
        // completion wait in that case instead of hanging on it.
        let mut retention_driver = Box::pin(futures_util::FutureExt::fuse(retention_driver));
        let serve = axum::serve(listener, router)
            .with_graceful_shutdown(async move {
                shutdown.await;
                context::stop_admission(&shutdown_host);
                stopped.cancel();
                shutdown_state.read_cancellation.cancelled().await;
            })
            .into_future();
        tokio::pin!(serve);
        // Drive the server and the retention scheduler together in one select:
        // the scheduler's batches and inter-run sleeps advance only because
        // this select keeps polling the driver for the whole serving period.
        // The driver finishing first is impossible in production (the loop is
        // unbounded until cancelled) and is treated exactly like the server
        // finishing first — either way the serving period is over and the
        // unified shutdown below applies. Whichever finish signal arrives
        // first ends the driving select, and the retention token is cancelled
        // unconditionally below so the loop cannot start new batches. Because
        // the retention future is polled in this scope rather than spawned,
        // it can never detach; the completion wait below drains it inside the
        // deadline and the owned pin is then dropped for real.
        let mut retention_driver_consumed = false;
        let early = tokio::select! {
            result = &mut serve => Some(result),
            () = stopping.cancelled() => None,
            () = &mut retention_driver => {
                retention_driver_consumed = true;
                None
            },
        };
        // Stop new retention batches IMMEDIATELY — before any drain — so no
        // new purge work starts once shutdown begins. The drain of the
        // in-flight batch is deliberately deferred until after the action and
        // serve drains below: those two drive request-scoped work that
        // matters to connected clients, while the retention batch is
        // background work whose completion deadline is independent.
        retention_stop.cancel();
        let deadline = tokio::time::Instant::now() + lifecycle::SHUTDOWN_TIMEOUT;
        context::stop_admission(&self);
        let actions = tokio::time::timeout_at(
            deadline - Duration::from_secs(5),
            context::wait_actions(&self),
        )
        .await
        .map_err(|_| HostError::Shutdown)
        .and_then(|result| result.map_err(|_| HostError::Shutdown));
        server_state.cancel_reads();
        let served = match early {
            Some(result) => result.map_err(|_| HostError::Listener),
            None => tokio::time::timeout_at(deadline - Duration::from_secs(5), &mut serve)
                .await
                .map_err(|_| HostError::Shutdown)
                .and_then(|result| result.map_err(|_| HostError::Listener)),
        };
        // Finish driving the retention future in this same scope, after the
        // client-facing drains. An in-flight batch is bounded by its own
        // monotonic deadline inside the driver. The completion wait carries
        // its own cap at the shared `deadline - 5s` stage budget — sequential
        // waits against the same absolute deadline share the remaining time,
        // so a slow batch cannot extend the overall shutdown beyond what the
        // action/serve drains already faced. Crucially there is no `?`
        // between here and the lifecycle call below: whatever the drain
        // observes, lifecycle cleanup always runs.
        let retention_finished = if retention_driver_consumed {
            // The driving select already drove the driver to completion.
            // Nothing remains to drain: a completed Fuse yields Pending when
            // polled again, so awaiting it here would hang until the stage
            // budget expired for no benefit. The batch outcome of that final
            // run is already settled inside the driver.
            true
        } else {
            tokio::time::timeout_at(deadline - Duration::from_secs(5), &mut retention_driver)
                .await
                .is_ok()
        };
        // The owned pin is dropped FOR REAL here — before the lifecycle runs.
        // If the drain above timed out, the batch future inside is dropped
        // unfinished at exactly this point; it is never detached, because it
        // was never spawned, and the batch's own in-flight transaction
        // remains bounded by the database, not by any task of this process.
        let retention_batch_in_flight_at_drop = !retention_finished;
        drop(retention_driver);
        if retention_batch_in_flight_at_drop {
            eprintln!(
                "browser session retention: shutdown stage budget expired before the driver finished; \
                 the driver future has now been dropped in scope — never detached — and the outcome \
                 of the batch it was driving is unknown"
            );
        }
        // The existing lifecycle always runs: no retention outcome, timeout
        // or error path above may skip it. Its result is combined after every
        // component has been given its own bounded chance.
        let lifecycle = lifecycle::ServerLifecycle::new(&self)
            .shutdown_before(deadline)
            .await;
        actions?;
        served?;
        lifecycle.map_err(HostError::from)
    }

    #[must_use]
    pub fn with_l2_status_provider<F>(self, provider: F) -> Self
    where
        F: Fn() -> Option<ontoforge_engine::trino::l2_health::L2HealthStatus>
            + Send
            + Sync
            + 'static,
    {
        state::for_host(&self).set_l2_status_provider(provider);
        self
    }

    pub fn install_l2_monitor(
        &self,
        monitor: ontoforge_engine::trino::l2_monitor::L2AclMonitor,
    ) -> Result<(), ontoforge_engine::trino::l2_monitor::L2AclMonitor> {
        state::for_host(self).install_monitor(monitor)
    }
}

#[cfg(test)]
mod tests {
    use super::CRATE_NAME;
    #[test]
    fn crate_name_has_ontoforge_prefix() {
        assert!(CRATE_NAME.starts_with("ontoforge-"));
    }
}

#[cfg(test)]
extern crate self as ontoforge_server;

#[cfg(test)]
#[path = "../tests/unit/rest.test.rs"]
mod rest_tests;

#[cfg(test)]
#[path = "../tests/unit/tracer.test.rs"]
mod tracer_tests;
