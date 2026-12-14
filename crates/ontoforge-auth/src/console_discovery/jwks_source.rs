use std::{
    fmt,
    future::Future,
    net::{IpAddr, SocketAddr},
    path::Path,
    sync::Arc,
    time::Duration,
};

use jsonwebtoken::{Algorithm, DecodingKey};
use ontoforge_engine::config::ServerConfig;
use reqwest::{Certificate, Url};

use super::{
    DiscoveryProvider, console_jwks_url,
    transport::{
        DNS_WAIT_BUDGET, pinned_https_builder, read_ca_roots, resolve_approved_destination,
        validate_configured_roots,
    },
    urls,
};
use crate::authn::jwks::{JwksCache, JwksPolicy};
use crate::authn::signing_keys::SigningAlgorithms;
use crate::console_id_token::{IdTokenError, VerificationKeySource};

#[cfg(test)]
mod tests;

/// Invalid Console JWKS configuration or preparation, without input values.
#[derive(Clone, Copy, Debug, thiserror::Error)]
#[error("console JWKS source rejected")]
pub struct ConsoleJwksError;

/// Offline trust snapshot for the selected console registration's JWKS.
pub struct ConsoleJwks {
    issuer: String,
    uri: Url,
    algorithms: SigningAlgorithms,
    allowed_ips: Vec<IpAddr>,
    roots: Option<Vec<Certificate>>,
}

/// A dedicated, reusable Console ID-token verification key source.
///
/// Key lookup lazily fetches and refreshes through the same cache, using its
/// pinned HTTPS client. Fetches require Tokio with I/O and time enabled.
pub struct ConsoleJwksKeySource {
    cache: JwksCache,
}

impl fmt::Debug for ConsoleJwks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConsoleJwks").finish_non_exhaustive()
    }
}

impl fmt::Debug for ConsoleJwksKeySource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConsoleJwksKeySource")
            .finish_non_exhaustive()
    }
}

impl ConsoleJwks {
    /// Assembles the opt-in trust snapshot without DNS or HTTP. The JWKS URL
    /// and algorithms come from the console's selected OIDC registration;
    /// IP approvals and TLS roots come only from `[console.jwks_transport]`.
    /// A configured CA file is exclusive and must be readable and valid.
    /// Relative paths are resolved against `config_dir`.
    pub fn assemble(
        config: &ServerConfig,
        config_dir: &Path,
    ) -> Result<Option<Self>, ConsoleJwksError> {
        let Some(console) = &config.console else {
            return Ok(None);
        };
        let Some(trust) = &console.jwks_transport else {
            return Ok(None);
        };
        if !trust.has_valid_shape() {
            return Err(ConsoleJwksError);
        }
        let mut registrations = config
            .auth
            .as_ref()
            .ok_or(ConsoleJwksError)?
            .oidc
            .iter()
            .filter(|oidc| oidc.issuer == console.issuer);
        let registration = registrations.next().ok_or(ConsoleJwksError)?;
        if registrations.next().is_some()
            || console.issuer.contains('|')
            || urls::https(&console.issuer).is_none_or(|url| url.query().is_some())
        {
            return Err(ConsoleJwksError);
        }
        let uri = console_jwks_url(&registration.jwks_uri).ok_or(ConsoleJwksError)?;
        let configured = registration
            .algorithms
            .iter()
            .map(|name| name.parse().map_err(|_| ConsoleJwksError))
            .collect::<Result<Vec<_>, _>>()?;
        let algorithms = SigningAlgorithms::new(&configured).map_err(|_| ConsoleJwksError)?;
        let roots = if let Some(file) = &trust.ca_file {
            let roots = read_ca_roots(&config_dir.join(file)).map_err(|_| ConsoleJwksError)?;
            validate_configured_roots(&roots).map_err(|_| ConsoleJwksError)?;
            Some(roots)
        } else {
            None
        };
        Ok(Some(Self {
            issuer: registration.issuer.clone(),
            uri,
            algorithms,
            allowed_ips: trust.allowed_ips.clone(),
            roots,
        }))
    }

    /// Consumes this snapshot and prepares one pinned key cache. Requires
    /// metadata already authenticated and cached by [`DiscoveryProvider::metadata`].
    /// Uncached or incompatible metadata fails before DNS; this never triggers
    /// discovery or rereads the CA file. No JWKS request is sent here.
    ///
    /// A domain lookup requires Tokio with time enabled and waits up to two
    /// seconds; timing out does not necessarily stop the underlying OS lookup.
    /// The chosen pin is reused for the lifetime of the resulting cache.
    pub async fn prepare(
        self,
        provider: &DiscoveryProvider,
    ) -> Result<ConsoleJwksKeySource, ConsoleJwksError> {
        self.prepare_ref(provider).await
    }

    /// Borrows the snapshot with the same metadata and pin checks as
    /// [`Self::prepare`]. A failed or cancelled preparation leaves the
    /// immutable snapshot available for another attempt.
    pub async fn prepare_ref(
        &self,
        provider: &DiscoveryProvider,
    ) -> Result<ConsoleJwksKeySource, ConsoleJwksError> {
        self.prepare_with(provider, DNS_WAIT_BUDGET, async |host, port| {
            tokio::net::lookup_host((host, port)).await
        })
        .await
    }

    async fn prepare_with<'a, I, L, Fut>(
        &'a self,
        provider: &DiscoveryProvider,
        budget: Duration,
        lookup: L,
    ) -> Result<ConsoleJwksKeySource, ConsoleJwksError>
    where
        I: IntoIterator<Item = SocketAddr>,
        L: FnOnce(&'a str, u16) -> Fut + Send,
        Fut: Future<Output = std::io::Result<I>> + Send + 'a,
    {
        let metadata = provider.cached_metadata().ok_or(ConsoleJwksError)?;
        if metadata.issuer() != self.issuer
            || metadata.jwks_uri() != &self.uri
            || metadata
                .algorithms()
                .iter()
                .any(|&alg| !self.algorithms.contains(alg))
        {
            return Err(ConsoleJwksError);
        }
        let algorithms =
            SigningAlgorithms::new(metadata.algorithms()).map_err(|_| ConsoleJwksError)?;
        let destination =
            resolve_approved_destination(&self.uri, &self.allowed_ips, budget, lookup)
                .await
                .map_err(|_| ConsoleJwksError)?;
        let client = pinned_https_builder(&self.uri, destination, self.roots.as_deref())
            .build()
            .map_err(|_| ConsoleJwksError)?;
        Ok(ConsoleJwksKeySource {
            cache: JwksCache::new(self.uri.clone(), client, JwksPolicy::default(), algorithms),
        })
    }
}

impl VerificationKeySource for ConsoleJwksKeySource {
    async fn key(&self, kid: &str, alg: Algorithm) -> Result<Arc<DecodingKey>, IdTokenError> {
        VerificationKeySource::key(&self.cache, kid, alg).await
    }
}
