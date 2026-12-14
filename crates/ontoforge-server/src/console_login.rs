//! Explicit, inert assembly of the console OIDC code flow. No HTTP integration.

use std::{
    fmt,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use ontoforge_auth::{
    console_callback::callback_from_server_config,
    console_discovery::{
        AdmittedMetadata, AuthorizationRequest, ConsoleClientSecret, ConsoleJwks,
        ConsoleJwksKeySource, DiscoveryProvider, TokenTransportPolicy, build_authorization_request,
        build_token_request, policy_from_server_config as discovery_policy,
        token_transport_policy_from_server_config,
    },
    console_id_token::{ConsoleIdTokenRegistration, ConsoleIdTokenValidator},
    pending_login::{BeginLoginError, ConsumeLoginError, LoginAttempt, PendingLoginFlow},
};
use ontoforge_engine::config::ServerConfig;
use ontoforge_storage::browser_sessions::{
    BrowserSessionEvidenceStore, BrowserSessionPolicy, IssuedBrowserSession, SessionStoreError,
};
use tokio::sync::OnceCell;

#[cfg(test)]
mod tests;

/// Static error categories. Do not translate them into HTTP responses here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ConsoleLoginError {
    #[error("invalid console login configuration")]
    InvalidConfiguration,
    #[error("console discovery unavailable")]
    DiscoveryUnavailable,
    #[error("console authorization request rejected")]
    AuthorizationRejected,
    #[error("console login return rejected")]
    InvalidReturn,
    #[error("console login attempt unavailable")]
    PendingUnavailable,
    #[error("console callback rejected")]
    CallbackRejected,
    #[error("console client credential unavailable")]
    CredentialUnavailable,
    #[error("console token exchange failed")]
    TokenExchangeFailed,
    #[error("console identity verification failed")]
    VerificationFailed,
    #[error("console session issuance failed")]
    SessionIssuanceFailed,
    #[error("console login issuance denied")]
    IssuanceDenied,
}

/// Redirect and browser-binding material. No cookie is emitted.
pub struct ConsoleLoginStart {
    authorization: AuthorizationRequest,
    attempt: LoginAttempt,
    /// The pending-flow TTL in force when this attempt was begun — the single
    /// authoritative lifetime for the browser-binding cookie's `Max-Age`.
    binding_ttl: Duration,
}

impl ConsoleLoginStart {
    /// For trusted browser redirect delivery only. Do not log the URL.
    pub fn authorization(&self) -> &AuthorizationRequest {
        &self.authorization
    }

    /// For trusted browser delivery only. The caller owns any cookie policy.
    pub fn expose_browser_binding(&self) -> &str {
        self.attempt.expose_pre_login_cookie()
    }

    /// The server-authoritative lifetime of the browser binding, sourced from
    /// the same pending-login flow that enforces attempt expiry. Cookie
    /// composition must derive `Max-Age` from this value — never from an
    /// independently supplied TTL that could drift from the enforced policy.
    pub fn binding_max_age(&self) -> Duration {
        self.binding_ttl
    }
}

/// A durable session and the exact allowlisted local return destination.
pub struct ConsoleLoginCompletion {
    session: IssuedBrowserSession,
    return_path: String,
}

impl ConsoleLoginCompletion {
    /// Delivers the typed session and return destination to a trusted caller.
    pub fn into_parts(self) -> (IssuedBrowserSession, String) {
        (self.session, self.return_path)
    }
}

/// One immutable registration and its process-local login state.
pub struct ConsoleLoginRuntime {
    pending: PendingLoginFlow,
    callback: String,
    client_id: String,
    discovery: DiscoveryProvider,
    token: TokenTransportPolicy,
    jwks: ConsoleJwks,
    registration: ConsoleIdTokenRegistration,
    validator: OnceCell<ConsoleIdTokenValidator<ConsoleJwksKeySource>>,
    session_policy: BrowserSessionPolicy,
    config_dir: PathBuf,
}

/// Assembly outcome pairing the constructed discovery provider with the login
/// runtime when the opt-in is complete. Exactly one provider is built from the
/// same configuration; a complete runtime owns it, while a partial opt-in
/// preserves it here for the caller. No provider exists without a `[console]`
/// section. Variants are boxed once at assembly: the runtime embeds its CA
/// snapshots, and assembly outcomes move once into host ownership rather than
/// being copied per request.
pub enum ConsoleLoginAssembly {
    /// Complete opt-in: the runtime owns the single discovery instance.
    Complete(Box<ConsoleLoginRuntime>),
    /// Partial opt-in: no usable runtime, but the constructed provider survives.
    DiscoveryOnly(Box<DiscoveryProvider>),
    /// No console section: nothing was constructed.
    Absent,
}

impl fmt::Debug for ConsoleLoginAssembly {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ConsoleLoginAssembly([redacted])")
    }
}

impl ConsoleLoginAssembly {
    /// The runtime of a complete opt-in, when present.
    pub fn runtime(&self) -> Option<&ConsoleLoginRuntime> {
        match self {
            Self::Complete(runtime) => Some(runtime.as_ref()),
            Self::DiscoveryOnly(_) | Self::Absent => None,
        }
    }

    /// The single discovery instance, owned by the runtime for a complete
    /// opt-in and preserved here otherwise. Absent without console config.
    pub fn discovery(&self) -> Option<&DiscoveryProvider> {
        match self {
            Self::Complete(runtime) => Some(runtime.discovery()),
            Self::DiscoveryOnly(discovery) => Some(discovery.as_ref()),
            Self::Absent => None,
        }
    }
}

impl fmt::Debug for ConsoleLoginRuntime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ConsoleLoginRuntime([redacted])")
    }
}

impl fmt::Debug for ConsoleLoginStart {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ConsoleLoginStart([redacted])")
    }
}

impl fmt::Debug for ConsoleLoginCompletion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ConsoleLoginCompletion([redacted])")
    }
}

impl ConsoleLoginRuntime {
    /// The discovery instance this runtime was assembled with. Complete paired
    /// assembly shares exactly this provider with the assembly owner.
    pub fn discovery(&self) -> &DiscoveryProvider {
        &self.discovery
    }

    /// Assembles the runtime without credentials, DNS, or HTTP.
    ///
    /// No `[console]` means no login opt-in. With that section present,
    /// absence of browser callback configuration (`[browser_request_proof]`),
    /// `[browser_session_policy]`, token or JWKS transport, or a nonempty
    /// discovery approval list returns `Ok(None)`. A selected OIDC registration
    /// is mandatory for a present `[console]`; a missing or ambiguous match is
    /// misconfiguration. Malformed supplied login settings (including unreadable
    /// or invalid configured CA bundles) fail even if another prerequisite is
    /// absent. Endpoint compatibility with authenticated metadata and DNS pin
    /// resolution are checked when used.
    ///
    /// Configured transport CA bundles are independent snapshots. This does not
    /// load a CSRF key or session keys, or open a session store. The pending-flow
    /// policy is supplied explicitly, with no defaults.
    pub fn assemble(
        config: &ServerConfig,
        config_dir: &Path,
        pending_ttl: Duration,
        pending_capacity: usize,
        allowed_returns: &[&str],
    ) -> Result<Option<Self>, ConsoleLoginError> {
        Ok(
            match Self::assemble_with_discovery(
                config,
                config_dir,
                pending_ttl,
                pending_capacity,
                allowed_returns,
            )? {
                ConsoleLoginAssembly::Complete(runtime) => Some(*runtime),
                ConsoleLoginAssembly::DiscoveryOnly(_) | ConsoleLoginAssembly::Absent => None,
            },
        )
    }

    /// Assembles the runtime and its discovery provider from the same
    /// configuration input, without credentials, DNS, or HTTP. Exactly one
    /// provider is constructed; a complete opt-in owns it inside the runtime,
    /// a partial opt-in preserves it without a runtime, and no `[console]`
    /// section constructs nothing. Validation and error behavior match
    /// [`Self::assemble`]; the pending-flow policy is supplied explicitly,
    /// with no defaults.
    pub fn assemble_with_discovery(
        config: &ServerConfig,
        config_dir: &Path,
        pending_ttl: Duration,
        pending_capacity: usize,
        allowed_returns: &[&str],
    ) -> Result<ConsoleLoginAssembly, ConsoleLoginError> {
        use ConsoleLoginError::InvalidConfiguration;

        let Some(console) = &config.console else {
            return Ok(ConsoleLoginAssembly::Absent);
        };
        if !console.has_valid_client_secret_ref() {
            return Err(InvalidConfiguration);
        }
        let pending = PendingLoginFlow::new(pending_ttl, pending_capacity, allowed_returns)
            .map_err(|_| InvalidConfiguration)?;
        let callback = callback_from_server_config(config).map_err(|_| InvalidConfiguration)?;
        let session_policy = if callback.is_some() {
            BrowserSessionPolicy::from_server_config(config).map_err(|_| InvalidConfiguration)?
        } else {
            // Do not mask invalid explicit bounds/epoch when the callback is absent.
            if let Some(settings) = &config.browser_session_policy {
                BrowserSessionPolicy::new(
                    &settings.epoch,
                    [0; 32],
                    settings.idle_seconds,
                    settings.absolute_seconds,
                )
                .map_err(|_| InvalidConfiguration)?;
            }
            None
        };
        let discovery_policy = discovery_policy(config)
            .map_err(|_| InvalidConfiguration)?
            .ok_or(InvalidConfiguration)?;
        if discovery_policy.discovery_url().port() == Some(0) {
            return Err(InvalidConfiguration);
        }
        let discovery = DiscoveryProvider::new(discovery_policy, config_dir)
            .map_err(|_| InvalidConfiguration)?;
        let token = token_transport_policy_from_server_config(config)
            .map_err(|_| InvalidConfiguration)?
            .map(|policy| policy.snapshot_roots(config_dir))
            .transpose()
            .map_err(|_| InvalidConfiguration)?;
        let jwks = ConsoleJwks::assemble(config, config_dir).map_err(|_| InvalidConfiguration)?;
        let registration = ConsoleIdTokenRegistration::assemble(config)
            .map_err(|_| InvalidConfiguration)?
            .ok_or(InvalidConfiguration)?;

        let (Some(callback), Some(session_policy), Some(token), Some(jwks)) =
            (callback, session_policy, token, jwks)
        else {
            return Ok(ConsoleLoginAssembly::DiscoveryOnly(Box::new(discovery)));
        };
        if console.discovery_allowed_ips.is_empty() {
            return Ok(ConsoleLoginAssembly::DiscoveryOnly(Box::new(discovery)));
        }
        // The Console ID-token audience must not also be the API audience
        // for the same issuer. Inert discovery configurations remain valid.
        if config.auth.as_ref().is_some_and(|auth| {
            auth.oidc
                .iter()
                .any(|oidc| oidc.issuer == console.issuer && oidc.audience == console.client_id)
        }) {
            return Err(InvalidConfiguration);
        }
        Ok(ConsoleLoginAssembly::Complete(Box::new(Self {
            pending,
            callback,
            client_id: console.client_id.clone(),
            discovery,
            token,
            jwks,
            registration,
            validator: OnceCell::new(),
            session_policy,
            config_dir: config_dir.to_owned(),
        })))
    }

    /// Authenticate discovery metadata before creating browser redirect material.
    /// May resolve and fetch metadata; requires Tokio with I/O and time enabled.
    pub async fn begin(&self, return_path: &str) -> Result<ConsoleLoginStart, ConsoleLoginError> {
        let metadata = self
            .discovery
            .metadata()
            .await
            .map_err(|_| ConsoleLoginError::DiscoveryUnavailable)?;
        self.begin_with_metadata(return_path, metadata)
    }

    fn begin_with_metadata(
        &self,
        return_path: &str,
        metadata: &AdmittedMetadata,
    ) -> Result<ConsoleLoginStart, ConsoleLoginError> {
        self.token
            .bind(metadata)
            .map_err(|_| ConsoleLoginError::AuthorizationRejected)?;
        let now = Instant::now();
        let attempt = self
            .pending
            .begin_at(return_path, now)
            .map_err(|e| match e {
                BeginLoginError::InvalidReturn => ConsoleLoginError::InvalidReturn,
                _ => ConsoleLoginError::PendingUnavailable,
            })?;
        let Ok(authorization) =
            build_authorization_request(metadata, &attempt, &self.client_id, &self.callback)
        else {
            // No redirect will be delivered; don't retain an unusable attempt.
            let _ = self.pending.consume_at(
                attempt.expose_state(),
                attempt.expose_pre_login_cookie(),
                now,
            );
            return Err(ConsoleLoginError::AuthorizationRejected);
        };
        Ok(ConsoleLoginStart {
            authorization,
            attempt,
            binding_ttl: self.pending.ttl(),
        })
    }

    /// Consumes the state/browser binding before credential resolution or
    /// transport work. A wrong binding cannot cancel a still-valid attempt;
    /// once consumed, downstream failure or cancellation does not restore it.
    ///
    /// `idp_error` carries exactly one bit of semantics: presence. When the
    /// identity provider's redirect carried an `error` parameter, the caller
    /// passes `Some` of anything; the value is never inspected, stored, logged
    /// or reflected. The denial branch sits after consumption and before
    /// credential resolution: consumption-first keeps the single-use hygiene
    /// identical to the success path (replay afterwards rejects, and a wrong
    /// binding never reaches the branch, so it cannot cancel the attempt),
    /// and the denial path performs zero secret reads and no async work.
    /// `AuthorizationRejected` in callback position is therefore unambiguous —
    /// no other path past consumption produces it.
    ///
    /// The caller must supply the deployment's authoritative edit store, key
    /// ring and session clock. The borrowed store's session policy (including
    /// fingerprint, epoch, and bounds) must match this runtime's configuration;
    /// equality does not check the provenance of the other inputs. The caller
    /// also supplies the registered client credential via a one-shot resolver.
    /// The runtime retains no resolved credential.
    ///
    /// No HTTP input parsing, cookie emission or redirect delivery is performed.
    /// A session issuance error does not guarantee that no row was written.
    pub async fn complete(
        &self,
        state: &str,
        browser_binding: &str,
        code: &str,
        idp_error: Option<&str>,
        sessions: &BrowserSessionEvidenceStore<'_>,
        resolve_secret: impl FnOnce() -> Option<ConsoleClientSecret> + Send,
    ) -> Result<ConsoleLoginCompletion, ConsoleLoginError> {
        if !sessions.uses_policy(&self.session_policy) {
            return Err(ConsoleLoginError::InvalidConfiguration);
        }
        let login = self
            .pending
            .consume_at(state, browser_binding, Instant::now())
            .map_err(|e| match e {
                ConsumeLoginError::Rejected => ConsoleLoginError::CallbackRejected,
                ConsumeLoginError::Unavailable => ConsoleLoginError::PendingUnavailable,
            })?;
        if idp_error.is_some() {
            return Err(ConsoleLoginError::AuthorizationRejected);
        }
        let secret = resolve_secret().ok_or(ConsoleLoginError::CredentialUnavailable)?;
        let metadata = self
            .discovery
            .metadata()
            .await
            .map_err(|_| ConsoleLoginError::DiscoveryUnavailable)?;
        let request = build_token_request(
            metadata,
            &login,
            code,
            &self.client_id,
            &self.callback,
            &secret,
        )
        .map_err(|_| ConsoleLoginError::TokenExchangeFailed)?;
        drop(secret);
        let validator = self.validator(metadata).await?;
        let transport = self
            .token
            .prepare(&self.discovery, &self.config_dir)
            .await
            .map_err(|_| ConsoleLoginError::TokenExchangeFailed)?;
        let response = transport
            .send(request)
            .await
            .map_err(|_| ConsoleLoginError::TokenExchangeFailed)?;
        let token = validator
            .validate_response(response, &login)
            .await
            .map_err(|_| ConsoleLoginError::VerificationFailed)?;
        let session = sessions
            .create_from_validated_id_token(token)
            .await
            .map_err(|error| match error {
                // D-01 point 2: a committed disabled principal is a post-validation
                // access refusal, never the infrastructure bucket. Every other
                // issuance failure stays `SessionIssuanceFailed` unchanged — the
                // E-13 bucket never implies a write did or did not happen.
                SessionStoreError::PrincipalDisabled => ConsoleLoginError::IssuanceDenied,
                _ => ConsoleLoginError::SessionIssuanceFailed,
            })?;
        Ok(ConsoleLoginCompletion {
            session,
            return_path: login.return_path().to_owned(),
        })
    }

    async fn validator(
        &self,
        metadata: &AdmittedMetadata,
    ) -> Result<&ConsoleIdTokenValidator<ConsoleJwksKeySource>, ConsoleLoginError> {
        use ConsoleLoginError::VerificationFailed;
        self.validator
            .get_or_try_init(|| async {
                let policy = self
                    .registration
                    .bind(metadata)
                    .map_err(|_| VerificationFailed)?;
                let keys = self
                    .jwks
                    .prepare_ref(&self.discovery)
                    .await
                    .map_err(|_| VerificationFailed)?;
                ConsoleIdTokenValidator::new(policy, keys).map_err(|_| VerificationFailed)
            })
            .await
    }

    /// Test-only seam: admits caller-supplied metadata instead of fetching, so
    /// offline tests never touch DNS or a provider. Compiled out of every
    /// non-test build — production flow enters through `begin`.
    #[cfg(test)]
    pub(crate) fn begin_with_metadata_for_test(
        &self,
        return_path: &str,
        metadata: &AdmittedMetadata,
    ) -> Result<ConsoleLoginStart, ConsoleLoginError> {
        self.begin_with_metadata(return_path, metadata)
    }

    /// Test-only seam: offline composition tests drive the pending boundary
    /// directly (the same consumption `complete` performs first) because
    /// `complete` cannot run without a real session store. Compiled out of
    /// every non-test build — production paths reach the flow only through
    /// `begin`/`complete`.
    #[cfg(test)]
    pub(crate) fn pending_for_test(&self) -> &PendingLoginFlow {
        &self.pending
    }
}
