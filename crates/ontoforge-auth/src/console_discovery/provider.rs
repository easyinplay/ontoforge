use std::{fmt, path::Path};

use reqwest::Certificate;
use tokio::sync::OnceCell;

use super::transport::validate_configured_roots;
use super::{AdmittedMetadata, DiscoveryPolicy, DiscoveryTransportError};

/// Lazy discovery for one immutable policy and an owned CA snapshot, if configured.
///
/// Admitted metadata is cached for this provider's lifetime, without refresh.
pub struct DiscoveryProvider {
    policy: DiscoveryPolicy,
    roots: Option<Vec<Certificate>>,
    metadata: OnceCell<AdmittedMetadata>,
}

impl fmt::Debug for DiscoveryProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DiscoveryProvider").finish_non_exhaustive()
    }
}

impl DiscoveryProvider {
    /// Loads and validates the optional exclusive CA bundle, relative to
    /// `config_dir` if needed. With no configured bundle, retrieval uses
    /// platform trust. Construction does not resolve DNS or connect.
    pub fn new(
        policy: DiscoveryPolicy,
        config_dir: &Path,
    ) -> Result<Self, DiscoveryTransportError> {
        let roots = policy.load_configured_roots(config_dir)?;
        if let Some(roots) = &roots {
            validate_configured_roots(roots)?;
        }
        Ok(Self {
            policy,
            roots,
            metadata: OnceCell::new(),
        })
    }

    /// Resolves one checked pin, assembles its HTTPS client and admits metadata.
    ///
    /// Requires a Tokio runtime with I/O and time enabled for retrieval. Only
    /// one initialization future runs at a time. Callers share a cached success;
    /// a failed or dropped initialization leaves the cell empty for a waiting
    /// or later caller. The failing call does not retry.
    ///
    /// Attempts reuse the CA snapshot taken at construction, with no file I/O.
    /// Dropping the future does not necessarily stop system DNS work.
    pub async fn metadata(&self) -> Result<&AdmittedMetadata, DiscoveryTransportError> {
        self.metadata_with(async || {
            let pin = self.policy.resolve_configured_pin().await?;
            pin.build_transport(self.roots.as_deref())?.fetch().await
        })
        .await
    }

    // The production cell is populated only by the checked HTTPS discovery fetch.
    pub(super) fn cached_metadata(&self) -> Option<&AdmittedMetadata> {
        self.metadata.get()
    }

    #[cfg(test)]
    pub(super) fn cache_metadata_for_test(&self, metadata: AdmittedMetadata) {
        self.metadata.set(metadata).unwrap();
    }

    async fn metadata_with(
        &self,
        loader: impl AsyncFnOnce() -> Result<AdmittedMetadata, DiscoveryTransportError>,
    ) -> Result<&AdmittedMetadata, DiscoveryTransportError> {
        self.metadata.get_or_try_init(|| loader()).await
    }
}

#[cfg(test)]
mod tests {
    use std::{
        cell::Cell,
        future,
        path::Path,
        pin::{Pin, pin},
        task::{Context, Poll, Waker},
    };

    use jsonwebtoken::Algorithm;

    use super::super::ClientAuthMethod;
    use super::{AdmittedMetadata, DiscoveryPolicy, DiscoveryProvider, DiscoveryTransportError};

    fn policy() -> DiscoveryPolicy {
        DiscoveryPolicy::new(
            "https://private-idp.example/tenant",
            "https://private-idp.example/keys",
            &[],
            &[Algorithm::RS256],
            ClientAuthMethod::Basic,
            false,
        )
        .unwrap()
    }

    fn provider() -> DiscoveryProvider {
        DiscoveryProvider::new(policy(), Path::new("private-config-dir")).unwrap()
    }

    fn fixture(policy: &DiscoveryPolicy) -> Result<AdmittedMetadata, DiscoveryTransportError> {
        policy
            .admit(
                br#"{
                    "issuer": "https://private-idp.example/tenant",
                    "authorization_endpoint": "https://private-idp.example/authorize",
                    "token_endpoint": "https://private-idp.example/token",
                    "jwks_uri": "https://private-idp.example/keys",
                    "response_types_supported": ["code"],
                    "subject_types_supported": ["public"],
                    "id_token_signing_alg_values_supported": ["RS256"],
                    "code_challenge_methods_supported": ["S256"]
                }"#,
            )
            .map_err(|_| DiscoveryTransportError)
    }

    fn poll_once<F: Future>(future: Pin<&mut F>) -> Poll<F::Output> {
        future.poll(&mut Context::from_waker(Waker::noop()))
    }

    #[test]
    fn provider_is_inert_and_public_empty_approvals_reject_without_a_runtime() {
        let mut approved_policy = policy();
        approved_policy
            .discovery_allowed_ips
            .push("192.0.2.11".parse().unwrap());
        approved_policy.discovery_ca_file = Some("console_discovery_test_ca.pem".into());
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
        let inert = DiscoveryProvider::new(approved_policy, &dir).unwrap();
        assert_eq!(format!("{inert:?}"), "DiscoveryProvider { .. }");

        let provider = provider();
        let mut load = pin!(provider.metadata());
        let Poll::Ready(Err(error)) = poll_once(load.as_mut()) else {
            panic!("an empty approval set must reject before DNS or assembly");
        };
        assert_eq!(format!("{error:?}"), "DiscoveryTransportError");
        assert_eq!(error.to_string(), "console discovery transport rejected");
        assert!(std::error::Error::source(&error).is_none());
    }

    #[tokio::test]
    async fn provider_coalesces_success_and_returns_the_same_cached_value() {
        let provider = provider();
        let release = Cell::new(false);
        let attempts = Cell::new(0);
        let mut first = pin!(provider.metadata_with(async || {
            attempts.set(attempts.get() + 1);
            future::poll_fn(|_| {
                if release.get() {
                    Poll::Ready(fixture(&provider.policy))
                } else {
                    Poll::Pending
                }
            })
            .await
        }));
        let unexpected_loader = async || panic!("successful initialization must be shared");
        let mut second = pin!(provider.metadata_with(unexpected_loader));
        assert!(poll_once(first.as_mut()).is_pending());
        assert!(poll_once(second.as_mut()).is_pending());
        assert_eq!(attempts.get(), 1);
        release.set(true);
        let first = first.await.unwrap();
        let second = second.await.unwrap();
        assert_eq!(first.issuer(), "https://private-idp.example/tenant");
        assert!(std::ptr::eq(first, second));
        let cached = provider.metadata_with(unexpected_loader).await.unwrap();
        assert!(std::ptr::eq(first, cached));
        assert_eq!(format!("{provider:?}"), "DiscoveryProvider { .. }");
    }

    #[tokio::test]
    async fn provider_returns_failure_without_retry_and_later_attempt_can_succeed() {
        let provider = provider();
        let attempts = Cell::new(0);
        let error = provider
            .metadata_with(async || {
                attempts.set(attempts.get() + 1);
                Err(DiscoveryTransportError)
            })
            .await
            .unwrap_err();
        assert_eq!(error.to_string(), "console discovery transport rejected");
        assert_eq!(attempts.get(), 1);
        let value = provider
            .metadata_with(async || fixture(&provider.policy))
            .await
            .unwrap();
        assert_eq!(value.issuer(), "https://private-idp.example/tenant");
    }

    #[tokio::test]
    async fn provider_allows_a_waiter_to_initialize_after_the_active_future_is_dropped() {
        let provider = provider();
        let started = Cell::new(false);
        let mut waiter = pin!(provider.metadata_with(async || fixture(&provider.policy)));
        {
            let mut cancelled = pin!(provider.metadata_with(async || {
                started.set(true);
                future::pending().await
            }));
            assert!(poll_once(cancelled.as_mut()).is_pending());
            assert!(started.get());
            assert!(poll_once(waiter.as_mut()).is_pending());
        }
        let result = waiter.await.unwrap();
        assert_eq!(result.issuer(), "https://private-idp.example/tenant");
    }
}
