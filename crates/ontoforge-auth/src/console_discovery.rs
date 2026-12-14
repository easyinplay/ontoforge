//! Console discovery, OIDC request assembly and independently pinned HTTPS transports.
//! Admission alone does not authenticate the document source. Fetching is not
//! wired to startup, routes or general egress; only local trust is loaded at
//! startup. Token request assembly performs no exchange, and the standalone
//! token transport and response admission are not wired to login.

use std::{fmt, net::IpAddr};

use jsonwebtoken::Algorithm;
use ontoforge_engine::config::{
    ConsoleClientAuthMethod, MAX_CONSOLE_DISCOVERY_ALLOWED_IPS, ServerConfig,
};
use reqwest::Url;

use crate::authn::signing_keys::SigningAlgorithms;

mod authorization_request;
mod document;
mod jwks_source;
mod provider;
mod token_request;
mod token_transport;
mod transport;
mod urls;

pub use authorization_request::{
    AuthorizationRequest, AuthorizationRequestError, build_authorization_request,
};
use document::Document;
pub use jwks_source::{ConsoleJwks, ConsoleJwksError, ConsoleJwksKeySource};
pub use provider::DiscoveryProvider;
pub use secrecy::SecretString as ConsoleClientSecret;
pub use token_request::{TokenRequest, TokenRequestError, build_token_request};
pub use token_transport::{
    TokenResponse, TokenResponseError, TokenTransport, TokenTransportError, TokenTransportPolicy,
    TokenTransportPolicyError, TokenTransportTarget, UnverifiedIdToken,
    token_transport_policy_from_server_config,
};
pub use transport::{DiscoveryTransport, DiscoveryTransportError, PinnedDiscovery};

/// Maximum accepted discovery document size, before parsing.
pub const MAX_DISCOVERY_DOC_BYTES: usize = 65_536;

pub(crate) fn console_jwks_url(configured: &str) -> Option<Url> {
    urls::https(configured).filter(|url| url.port_or_known_default().is_some_and(|port| port != 0))
}

/// The client authentication method selected at registration.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClientAuthMethod {
    /// `client_secret_basic`.
    Basic,
    /// `client_secret_post`.
    Post,
}

/// Why admission accepted S256; neither variant proves provider enforcement.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PkceSupport {
    /// Metadata includes `S256`.
    Advertised,
    /// The advertisement was absent and the operator attested support.
    OperatorAttested,
}

/// Invalid operator configuration, without configuration values.
#[derive(Clone, Copy, Debug, thiserror::Error)]
#[error("invalid console discovery policy")]
pub struct DiscoveryConfigError;

/// Discovery document rejection, without provider data.
#[derive(Clone, Copy, Debug, thiserror::Error)]
#[error("console discovery document rejected")]
pub struct DiscoveryError;

/// Builds only the offline discovery policy, without resolving a credential.
///
/// The registration selects exactly one configured OIDC issuer by literal
/// equality and inherits its configured JWKS URI and signing algorithms. IP
/// approvals and the discovery CA reference come only from the console
/// registration. No CA file is read here.
pub fn policy_from_server_config(
    config: &ServerConfig,
) -> Result<Option<DiscoveryPolicy>, DiscoveryConfigError> {
    let Some(console) = &config.console else {
        return Ok(None);
    };
    // Public DTOs can be constructed or mutated without going through TOML.
    if console.discovery_allowed_ips.len() > MAX_CONSOLE_DISCOVERY_ALLOWED_IPS
        || !console.has_valid_discovery_ca_file_ref()
    {
        return Err(DiscoveryConfigError);
    }
    // Match the client ID literal rules used by the console ID-token validator.
    let id = &console.client_id;
    if id.is_empty() || id.len() > 4096 || id.trim() != id || id.chars().any(char::is_control) {
        return Err(DiscoveryConfigError);
    }
    let mut issuers = config
        .auth
        .as_ref()
        .ok_or(DiscoveryConfigError)?
        .oidc
        .iter()
        .filter(|oidc| oidc.issuer == console.issuer);
    let issuer = issuers.next().ok_or(DiscoveryConfigError)?;
    if issuers.next().is_some() {
        return Err(DiscoveryConfigError);
    }
    let algorithms = issuer
        .algorithms
        .iter()
        .map(|name| name.parse().map_err(|_| DiscoveryConfigError))
        .collect::<Result<Vec<_>, _>>()?;
    let origins: Vec<_> = console
        .extra_endpoint_origins
        .iter()
        .map(String::as_str)
        .collect();
    let client_auth = match console.client_auth_method {
        ConsoleClientAuthMethod::Basic => ClientAuthMethod::Basic,
        ConsoleClientAuthMethod::Post => ClientAuthMethod::Post,
    };
    let mut policy = DiscoveryPolicy::new(
        &issuer.issuer,
        &issuer.jwks_uri,
        &origins,
        &algorithms,
        client_auth,
        console.attest_unadvertised_s256,
    )?;
    policy
        .discovery_allowed_ips
        .clone_from(&console.discovery_allowed_ips);
    policy
        .discovery_ca_file
        .clone_from(&console.discovery_ca_file);
    Ok(Some(policy))
}

/// Operator trust and compatibility policy for one console registration.
pub struct DiscoveryPolicy {
    issuer: String,
    discovery_url: Url,
    endpoint_origins: Vec<Url>,
    jwks_uri: Url,
    algorithms: Vec<Algorithm>,
    client_auth: ClientAuthMethod,
    attest_unadvertised_s256: bool,
    discovery_allowed_ips: Vec<IpAddr>,
    discovery_ca_file: Option<String>,
}

/// Immutable configuration-compatible metadata, not proof of fetch provenance.
pub struct AdmittedMetadata {
    issuer: String,
    authorization_endpoint: Url,
    token_endpoint: Url,
    jwks_uri: Url,
    algorithms: Vec<Algorithm>,
    client_auth: ClientAuthMethod,
    pkce_support: PkceSupport,
}

impl fmt::Debug for DiscoveryPolicy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DiscoveryPolicy").finish_non_exhaustive()
    }
}

impl fmt::Debug for AdmittedMetadata {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AdmittedMetadata").finish_non_exhaustive()
    }
}

impl DiscoveryPolicy {
    /// Builds a policy for a literal issuer, configured JWKS and client registration.
    ///
    /// The issuer origin is trusted for endpoints; additional origins are explicit.
    /// The S256 attestation covers only an omitted capability advertisement.
    /// Directly constructed policies have no configured IP approvals or CA bundle.
    pub fn new(
        issuer: &str,
        jwks_uri: &str,
        extra_endpoint_origins: &[&str],
        algorithms: &[Algorithm],
        client_auth: ClientAuthMethod,
        attest_unadvertised_s256: bool,
    ) -> Result<Self, DiscoveryConfigError> {
        let issuer_url = urls::https(issuer).ok_or(DiscoveryConfigError)?;
        if issuer_url.query().is_some() || issuer.contains('|') {
            return Err(DiscoveryConfigError);
        }
        let jwks_uri = urls::https(jwks_uri).ok_or(DiscoveryConfigError)?;
        let base = issuer.strip_suffix('/').unwrap_or(issuer);
        let discovery_url = Url::parse(&format!("{base}/.well-known/openid-configuration"))
            .map_err(|_| DiscoveryConfigError)?;
        let endpoint_origins = urls::endpoint_origins(issuer_url, extra_endpoint_origins)
            .ok_or(DiscoveryConfigError)?;
        SigningAlgorithms::new(algorithms).map_err(|_| DiscoveryConfigError)?;
        // The shared validator owns asymmetric eligibility; preserve local order here.
        let mut ordered = Vec::new();
        for &algorithm in algorithms {
            if !ordered.contains(&algorithm) {
                ordered.push(algorithm);
            }
        }
        Ok(Self {
            issuer: issuer.to_owned(),
            discovery_url,
            endpoint_origins,
            jwks_uri,
            algorithms: ordered,
            client_auth,
            attest_unadvertised_s256,
            discovery_allowed_ips: Vec::new(),
            discovery_ca_file: None,
        })
    }

    /// Where a future consumer can fetch the discovery document.
    pub fn discovery_url(&self) -> &Url {
        &self.discovery_url
    }

    /// Checks metadata compatibility without authenticating the document source.
    pub fn admit(&self, body: &[u8]) -> Result<AdmittedMetadata, DiscoveryError> {
        if body.len() > MAX_DISCOVERY_DOC_BYTES {
            return Err(DiscoveryError);
        }
        let doc = Document::parse(body)?;
        if doc.issuer != self.issuer
            || urls::https(&doc.jwks_uri).as_ref() != Some(&self.jwks_uri)
            || !doc.supports_code_flow()
            || !doc.supports_client_auth(self.client_auth)
        {
            return Err(DiscoveryError);
        }
        Ok(AdmittedMetadata {
            issuer: self.issuer.clone(),
            authorization_endpoint: self.endpoint(&doc.authorization_endpoint)?,
            token_endpoint: self.endpoint(&doc.token_endpoint)?,
            jwks_uri: self.jwks_uri.clone(),
            algorithms: doc.effective_algorithms(&self.algorithms)?,
            client_auth: self.client_auth,
            pkce_support: doc.pkce_support(self.attest_unadvertised_s256)?,
        })
    }

    fn endpoint(&self, input: &str) -> Result<Url, DiscoveryError> {
        let url = urls::https(input).ok_or(DiscoveryError)?;
        let origin = url.origin();
        if self
            .endpoint_origins
            .iter()
            .any(|allowed| allowed.origin() == origin)
        {
            Ok(url)
        } else {
            Err(DiscoveryError)
        }
    }
}

impl AdmittedMetadata {
    /// The literal operator-configured issuer identity.
    pub fn issuer(&self) -> &str {
        &self.issuer
    }

    /// Admitted authorization endpoint, including its advertised query if present.
    pub fn authorization_endpoint(&self) -> &Url {
        &self.authorization_endpoint
    }

    /// Admitted token endpoint, including its advertised query if present.
    pub fn token_endpoint(&self) -> &Url {
        &self.token_endpoint
    }

    /// The operator-configured key source, never replaced by discovery.
    pub fn jwks_uri(&self) -> &Url {
        &self.jwks_uri
    }

    /// The advertised subset of configured signing algorithms, in local order.
    pub fn algorithms(&self) -> &[Algorithm] {
        &self.algorithms
    }

    /// The registered client authentication method, not a negotiated choice.
    pub fn client_auth_method(&self) -> ClientAuthMethod {
        self.client_auth
    }

    /// Whether S256 was advertised or attested in the absence of advertisement.
    pub fn pkce_support(&self) -> PkceSupport {
        self.pkce_support
    }
}
