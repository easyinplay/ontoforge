use std::{
    fmt,
    future::Future,
    net::{IpAddr, SocketAddr},
    path::Path,
    time::Duration,
};

use ontoforge_engine::config::ServerConfig;
use reqwest::{Certificate, Client, Request, StatusCode, Url, header::HeaderMap};
use secrecy::{ExposeSecret as _, ExposeSecretMut as _, SecretBox};

use super::{
    AdmittedMetadata, DiscoveryProvider, TokenRequest,
    transport::{
        DNS_WAIT_BUDGET, is_bounded_json_response, pinned_https_builder, read_ca_roots,
        resolve_approved_destination, validate_configured_roots,
    },
    urls,
};

mod token_response;

pub use token_response::{TokenResponseError, UnverifiedIdToken};

const MAX_TOKEN_RESPONSE_BYTES: usize = 64 * 1024;

/// Invalid token transport settings or a nonmatching token endpoint, without
/// configuration or metadata values.
#[derive(Clone, Copy, Debug, thiserror::Error)]
#[error("console token transport policy rejected")]
pub struct TokenTransportPolicyError;

/// Token HTTPS preparation, delivery or response framing failed, without input data.
#[derive(Clone, Copy, Debug, thiserror::Error)]
#[error("console token transport rejected")]
pub struct TokenTransportError;

/// Independent offline trust settings for one console token origin.
pub struct TokenTransportPolicy {
    origin: Url,
    allowed_ips: Vec<IpAddr>,
    ca_file: Option<String>,
    roots: Option<Vec<Certificate>>,
}

/// An admitted token endpoint matched to the independent transport policy.
/// This does not resolve or pin IPs, validate roots, prove metadata provenance,
/// or authorize sending any credentials.
pub struct TokenTransportTarget<'a> {
    endpoint: &'a Url,
    policy: &'a TokenTransportPolicy,
}

/// One private HTTPS client pinned to the exact discovered token URL.
/// Preparation does not send a request.
pub struct TokenTransport {
    endpoint: Url,
    client: Client,
}

/// Opaque bytes from one successful HTTP response. This is not an admitted
/// token response and does not establish identity or authorize any action.
pub struct TokenResponse(SecretBox<Vec<u8>>);

impl fmt::Debug for TokenTransportPolicy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TokenTransportPolicy")
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for TokenTransportTarget<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TokenTransportTarget")
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for TokenTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TokenTransport").finish_non_exhaustive()
    }
}

impl fmt::Debug for TokenResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("TokenResponse([redacted])")
    }
}

/// Builds a passive policy exclusively from `[console.token_transport]`.
///
/// Absence returns `None`, not an inherited policy. This does not change
/// discovery or bearer trust, read a CA file, or verify any credentials.
pub fn token_transport_policy_from_server_config(
    config: &ServerConfig,
) -> Result<Option<TokenTransportPolicy>, TokenTransportPolicyError> {
    let Some(transport) = config
        .console
        .as_ref()
        .and_then(|console| console.token_transport.as_ref())
    else {
        return Ok(None);
    };
    if !transport.has_valid_shape() {
        return Err(TokenTransportPolicyError);
    }
    let origin = https_origin(&transport.origin).ok_or(TokenTransportPolicyError)?;
    Ok(Some(TokenTransportPolicy {
        origin,
        allowed_ips: transport.allowed_ips.clone(),
        ca_file: transport.ca_file.clone(),
        roots: None,
    }))
}

fn https_origin(input: &str) -> Option<Url> {
    let url = urls::https(input)?;
    let (_, rest) = input.split_once("://")?;
    // Reject a raw path or query even if URL parsing would erase it.
    let authority = rest.strip_suffix('/').unwrap_or(rest);
    if authority.contains(['/', '?'])
        || authority.ends_with(':')
        || url.port_or_known_default().is_none_or(|port| port == 0)
    {
        return None;
    }
    Some(url)
}

impl TokenTransportPolicy {
    /// Validates and snapshots only the configured token CA bundle, without
    /// discovery, DNS or HTTP. A snapshotted bundle is not reread by `prepare`.
    pub fn snapshot_roots(mut self, config_dir: &Path) -> Result<Self, TokenTransportError> {
        self.roots = self.load_roots(config_dir)?;
        Ok(self)
    }

    fn load_roots(
        &self,
        config_dir: &Path,
    ) -> Result<Option<Vec<Certificate>>, TokenTransportError> {
        let Some(file) = &self.ca_file else {
            return Ok(None);
        };
        let roots = read_ca_roots(&config_dir.join(file)).map_err(|_| TokenTransportError)?;
        validate_configured_roots(&roots).map_err(|_| TokenTransportError)?;
        Ok(Some(roots))
    }

    /// Matches the effective HTTPS host and port of the admitted token endpoint.
    /// Only the endpoint from already-admitted metadata can be bound.
    pub fn bind<'a>(
        &'a self,
        metadata: &'a AdmittedMetadata,
    ) -> Result<TokenTransportTarget<'a>, TokenTransportPolicyError> {
        let endpoint = metadata.token_endpoint();
        if self.origin.origin() != endpoint.origin() {
            return Err(TokenTransportPolicyError);
        }
        Ok(TokenTransportTarget {
            endpoint,
            policy: self,
        })
    }

    /// Uses snapshotted token roots or reads and validates the token CA
    /// configuration, then resolves and pins one approved destination. Requires
    /// metadata already fetched by [`DiscoveryProvider::metadata`]; this never
    /// triggers discovery. Use that same metadata to assemble the token request.
    ///
    /// `config_dir` resolves a relative CA reference. Domain resolution
    /// requires Tokio with time enabled and waits at most two seconds;
    /// timing out need not stop the underlying OS lookup.
    pub async fn prepare(
        &self,
        provider: &DiscoveryProvider,
        config_dir: &Path,
    ) -> Result<TokenTransport, TokenTransportError> {
        let metadata = provider.cached_metadata().ok_or(TokenTransportError)?;
        let target = self.bind(metadata).map_err(|_| TokenTransportError)?;
        let loaded;
        let roots = if let Some(roots) = &self.roots {
            Some(roots.as_slice())
        } else {
            loaded = self.load_roots(config_dir)?;
            loaded.as_deref()
        };
        let destination = target
            .resolve_with(DNS_WAIT_BUDGET, async |host, port| {
                tokio::net::lookup_host((host, port)).await
            })
            .await?;
        target.assemble(destination, roots)
    }
}

impl TokenTransportTarget<'_> {
    /// The matched token endpoint, with its admitted path and query unchanged.
    pub fn endpoint(&self) -> &Url {
        self.endpoint
    }

    /// Checks exact IP membership for this endpoint. No DNS or normalization.
    pub fn allows_ip(&self, ip: IpAddr) -> bool {
        self.policy.allowed_ips.contains(&ip)
    }

    /// The exclusive CA file reference, relative to the config directory if
    /// needed. `None` selects platform trust. No file is read here.
    pub fn ca_file(&self) -> Option<&str> {
        self.policy.ca_file.as_deref()
    }

    #[cfg(test)]
    fn load_roots(
        &self,
        config_dir: &Path,
    ) -> Result<Option<Vec<Certificate>>, TokenTransportError> {
        self.policy.load_roots(config_dir)
    }

    async fn resolve_with<'a, I, L, Fut>(
        &'a self,
        budget: Duration,
        lookup: L,
    ) -> Result<SocketAddr, TokenTransportError>
    where
        I: IntoIterator<Item = SocketAddr>,
        L: FnOnce(&'a str, u16) -> Fut + Send,
        Fut: Future<Output = std::io::Result<I>> + Send + 'a,
    {
        resolve_approved_destination(self.endpoint, &self.policy.allowed_ips, budget, lookup)
            .await
            .map_err(|_| TokenTransportError)
    }

    fn assemble(
        &self,
        destination: SocketAddr,
        roots: Option<&[Certificate]>,
    ) -> Result<TokenTransport, TokenTransportError> {
        let client = pinned_https_builder(self.endpoint, destination, roots)
            .referer(false)
            .build()
            .map_err(|_| TokenTransportError)?;
        Ok(TokenTransport {
            endpoint: self.endpoint.clone(),
            client,
        })
    }
}

impl TokenTransport {
    fn build_request(&self, request: &TokenRequest) -> Result<Request, TokenTransportError> {
        if request.expose_url() != &self.endpoint {
            return Err(TokenTransportError);
        }
        self.client
            .post(self.endpoint.clone())
            .headers(request.headers().clone())
            .body(request.expose_body().to_owned())
            .build()
            .map_err(|_| TokenTransportError)
    }

    /// Consumes this client and request for at most one POST, and only if
    /// the assembled request URL (including path and query) matches exactly.
    /// Requires Tokio with I/O and time enabled. One 10-second budget covers
    /// connection through body EOF. No token or identity admission occurs.
    pub async fn send(self, request: TokenRequest) -> Result<TokenResponse, TokenTransportError> {
        let wire_request = self.build_request(&request)?;
        drop(request);
        let mut response = self
            .client
            .execute(wire_request)
            .await
            .map_err(|_| TokenTransportError)?;
        let mut body = TokenResponse::new(
            response.status(),
            response.headers(),
            response.content_length(),
        )?;
        while let Some(chunk) = response.chunk().await.map_err(|_| TokenTransportError)? {
            body.push(&chunk)?;
        }
        Ok(body)
    }
}

impl TokenResponse {
    fn new(
        status: StatusCode,
        headers: &HeaderMap,
        length: Option<u64>,
    ) -> Result<Self, TokenTransportError> {
        if !is_bounded_json_response(status, headers, length, MAX_TOKEN_RESPONSE_BYTES as u64) {
            return Err(TokenTransportError);
        }
        Ok(Self(SecretBox::default()))
    }

    fn push(&mut self, chunk: &[u8]) -> Result<(), TokenTransportError> {
        if chunk.len() > MAX_TOKEN_RESPONSE_BYTES - self.0.expose_secret().len() {
            return Err(TokenTransportError);
        }
        self.0.expose_secret_mut().extend_from_slice(chunk);
        Ok(())
    }
}

#[cfg(test)]
mod response_tests;

#[cfg(test)]
mod tests;
