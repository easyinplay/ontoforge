use std::{
    fmt,
    future::{self, Future},
    iter,
    net::{IpAddr, SocketAddr},
    path::Path,
    sync::Arc,
    time::Duration,
};

use ontoforge_schema::loader::read_limited;
use reqwest::{
    Certificate, Client, ClientBuilder, StatusCode, Url,
    dns::{Addrs, Name, Resolve, Resolving},
    header::{CONTENT_TYPE, HeaderMap},
};

use super::{AdmittedMetadata, DiscoveryPolicy, MAX_DISCOVERY_DOC_BYTES};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
pub(super) const DNS_WAIT_BUDGET: Duration = Duration::from_secs(2);
const MAX_CA_BYTES: u64 = 1024 * 1024;

/// Discovery pinning or retrieval failed, without exposing transport or provider data.
#[derive(Clone, Copy, Debug, thiserror::Error)]
#[error("console discovery transport rejected")]
pub struct DiscoveryTransportError;

/// A checked destination bound to one discovery policy. This is not proof
/// that a connection has been made.
pub struct PinnedDiscovery<'a> {
    policy: &'a DiscoveryPolicy,
    destination: SocketAddr,
    #[cfg(test)]
    fixture_root: Option<reqwest::Certificate>,
}

/// An assembled HTTPS client bound to one checked pin and discovery policy.
/// Assembly makes no request.
pub struct DiscoveryTransport<'a> {
    policy: &'a DiscoveryPolicy,
    client: Client,
}

impl fmt::Debug for DiscoveryTransport<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DiscoveryTransport").finish_non_exhaustive()
    }
}

impl fmt::Debug for PinnedDiscovery<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PinnedDiscovery").finish_non_exhaustive()
    }
}

impl DiscoveryPolicy {
    pub(super) fn load_configured_roots(
        &self,
        config_dir: &Path,
    ) -> Result<Option<Vec<Certificate>>, DiscoveryTransportError> {
        self.discovery_ca_file
            .as_deref()
            .map(|file| read_ca_roots(&config_dir.join(file)))
            .transpose()
    }

    /// Resolves only the configured discovery domain and effective port, then
    /// selects one checked pin using [`Self::select_configured_pin`].
    ///
    /// IP literals, missing approvals and unusable ports do not trigger a
    /// lookup. Domain lookups require a Tokio runtime with time enabled and
    /// are given two seconds to complete. Timing out does not cancel OS work
    /// that has already started. This neither assembles a client nor sends
    /// an HTTP request.
    pub async fn resolve_configured_pin(
        &self,
    ) -> Result<PinnedDiscovery<'_>, DiscoveryTransportError> {
        self.resolve_configured_pin_with(DNS_WAIT_BUDGET, async |host, port| {
            tokio::net::lookup_host((host, port)).await
        })
        .await
    }

    async fn resolve_configured_pin_with<'a, I, L, Fut>(
        &'a self,
        budget: Duration,
        lookup: L,
    ) -> Result<PinnedDiscovery<'a>, DiscoveryTransportError>
    where
        I: IntoIterator<Item = SocketAddr>,
        L: FnOnce(&'a str, u16) -> Fut + Send,
        Fut: Future<Output = std::io::Result<I>> + Send + 'a,
    {
        let destination = resolve_approved_destination(
            self.discovery_url(),
            &self.discovery_allowed_ips,
            budget,
            lookup,
        )
        .await?;
        Ok(self.pinned(destination))
    }

    /// Selects one checked pin from the registration's configured approvals.
    ///
    /// For a DNS name, the first eligible configured IP with an exact match
    /// among the supplied answers wins, regardless of answer order. Missing
    /// or empty answers and no eligible match are rejected. For an IP literal,
    /// answers are ignored and only the exactly approved literal is eligible.
    /// All candidates remain subject to [`Self::pin_configured`]. This method
    /// does not resolve a name, assemble a client or make a request.
    pub fn select_configured_pin(
        &self,
        candidates: Option<&[IpAddr]>,
    ) -> Result<PinnedDiscovery<'_>, DiscoveryTransportError> {
        select_approved_destination(
            self.discovery_url(),
            &self.discovery_allowed_ips,
            candidates.unwrap_or_default(),
        )
        .map(|destination| self.pinned(destination))
        .ok_or(DiscoveryTransportError)
    }

    /// Checks a caller-selected IP against the registration's configured
    /// approvals and the same safety checks as [`Self::pin`].
    /// Does not select, resolve or connect to an address.
    pub fn pin_configured(
        &self,
        address: IpAddr,
    ) -> Result<PinnedDiscovery<'_>, DiscoveryTransportError> {
        self.pin(address, &self.discovery_allowed_ips)
    }

    /// Checks one address against approvals supplied by a trusted deployer for
    /// this issuer. Do not populate `approved` from request, DNS or provider
    /// input. Selection, any resolution and approval provisioning are the
    /// caller's responsibility. There are no default approvals.
    ///
    /// Membership and IP-literal equality use exact IP matching. IPv4-mapped
    /// IPv6 addresses are treated as IPv4 only for safety classification.
    pub fn pin(
        &self,
        address: IpAddr,
        approved: &[IpAddr],
    ) -> Result<PinnedDiscovery<'_>, DiscoveryTransportError> {
        if !approved.contains(&address) {
            return Err(DiscoveryTransportError);
        }
        checked_destination(self.discovery_url(), address)
            .map(|destination| self.pinned(destination))
            .ok_or(DiscoveryTransportError)
    }

    fn pinned(&self, destination: SocketAddr) -> PinnedDiscovery<'_> {
        PinnedDiscovery {
            policy: self,
            destination,
            #[cfg(test)]
            fixture_root: None,
        }
    }
}

fn effective_port(url: &Url) -> Option<u16> {
    url.port_or_known_default().filter(|&port| port != 0)
}

fn checked_destination(url: &Url, address: IpAddr) -> Option<SocketAddr> {
    let classified = address.to_canonical();
    if classified.is_unspecified()
        || classified.is_multicast()
        || matches!(classified, IpAddr::V4(ip) if ip.is_broadcast())
    {
        return None;
    }
    if url.domain().is_none() {
        // The connector bypasses the resolver for literals. Use exact
        // equality here (not the canonicalized safety classification).
        let host = url.host_str()?;
        let host = host
            .strip_prefix('[')
            .and_then(|host| host.strip_suffix(']'))
            .unwrap_or(host);
        if host.parse::<IpAddr>().ok() != Some(address) {
            return None;
        }
    }
    Some(SocketAddr::new(address, effective_port(url)?))
}

fn select_approved_destination(
    url: &Url,
    approved: &[IpAddr],
    candidates: &[IpAddr],
) -> Option<SocketAddr> {
    let is_literal = url.domain().is_none();
    approved
        .iter()
        .copied()
        .filter(|address| is_literal || candidates.contains(address))
        .find_map(|address| checked_destination(url, address))
}

pub(super) async fn resolve_approved_destination<'a, I, L, Fut>(
    url: &'a Url,
    approved: &[IpAddr],
    budget: Duration,
    lookup: L,
) -> Result<SocketAddr, DiscoveryTransportError>
where
    I: IntoIterator<Item = SocketAddr>,
    L: FnOnce(&'a str, u16) -> Fut + Send,
    Fut: Future<Output = std::io::Result<I>> + Send + 'a,
{
    if approved.is_empty() {
        return Err(DiscoveryTransportError);
    }
    let port = effective_port(url).ok_or(DiscoveryTransportError)?;
    let candidates = if let Some(host) = url.domain() {
        let answers = tokio::time::timeout(budget, lookup(host, port))
            .await
            .map_err(|_| DiscoveryTransportError)?
            .map_err(|_| DiscoveryTransportError)?;
        answers.into_iter().map(|address| address.ip()).collect()
    } else {
        Vec::new()
    };
    select_approved_destination(url, approved, &candidates).ok_or(DiscoveryTransportError)
}

impl<'a> PinnedDiscovery<'a> {
    /// Assembles a pinned HTTPS client without making a request. Resolves
    /// a relative CA reference against `config_dir`, the server configuration's
    /// directory. A configured bundle is exclusive: unreadable or invalid files
    /// fail assembly and never fall back to platform trust.
    pub fn assemble(
        &self,
        config_dir: &Path,
    ) -> Result<DiscoveryTransport<'a>, DiscoveryTransportError> {
        let roots = self.policy.load_configured_roots(config_dir)?;
        self.build_transport(roots.as_deref())
    }

    /// Fetches and admits discovery metadata when using platform TLS roots.
    /// If a discovery CA file is configured, fails without making a request;
    /// use [`Self::assemble`] to supply the server configuration's directory.
    pub async fn fetch(&self) -> Result<AdmittedMetadata, DiscoveryTransportError> {
        if self.policy.discovery_ca_file.is_some() {
            return Err(DiscoveryTransportError);
        }
        self.build_transport(None)?.fetch().await
    }

    pub(super) fn build_transport(
        &self,
        roots: Option<&[Certificate]>,
    ) -> Result<DiscoveryTransport<'a>, DiscoveryTransportError> {
        let url = self.policy.discovery_url();
        let builder = pinned_https_builder(url, self.destination, roots);
        #[cfg(test)]
        let builder = match (roots, self.fixture_root.clone()) {
            (None, Some(root)) => builder.tls_certs_merge([root]),
            _ => builder,
        };
        let client = builder.build().map_err(|_| DiscoveryTransportError)?;
        Ok(DiscoveryTransport {
            policy: self.policy,
            client,
        })
    }
}

pub(super) fn pinned_https_builder(
    url: &Url,
    destination: SocketAddr,
    roots: Option<&[Certificate]>,
) -> ClientBuilder {
    https_client_builder(roots).dns_resolver(Arc::new(PinnedResolver {
        host: url.domain().map(str::to_owned),
        destination,
    }))
}

fn https_client_builder(roots: Option<&[Certificate]>) -> ClientBuilder {
    let builder = Client::builder()
        .https_only(true)
        .tls_backend_rustls()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .no_gzip()
        .no_brotli()
        .no_deflate()
        .no_zstd()
        .timeout(REQUEST_TIMEOUT);
    match roots {
        Some(roots) => builder.tls_certs_only(roots.iter().cloned()),
        None => builder,
    }
}

pub(super) fn validate_configured_roots(
    roots: &[Certificate],
) -> Result<(), DiscoveryTransportError> {
    // Building the same TLS configuration as the pinned client validates the
    // roots without a destination, DNS resolution or a request.
    https_client_builder(Some(roots))
        .build()
        .map(drop)
        .map_err(|_| DiscoveryTransportError)
}

pub(super) fn read_ca_roots(path: &Path) -> Result<Vec<Certificate>, DiscoveryTransportError> {
    let pem = read_limited(path, true, MAX_CA_BYTES).map_err(|_| DiscoveryTransportError)?;
    let roots = Certificate::from_pem_bundle(&pem).map_err(|_| DiscoveryTransportError)?;
    if roots.is_empty() {
        return Err(DiscoveryTransportError);
    }
    Ok(roots)
}

impl DiscoveryTransport<'_> {
    /// Fetches and admits metadata with the pin and trust set at assembly.
    /// The original URL host and port are preserved for HTTPS and name
    /// verification, with no independent DNS lookup. A single 10-second
    /// request budget covers connection through body EOF.
    pub async fn fetch(&self) -> Result<AdmittedMetadata, DiscoveryTransportError> {
        let mut response = self
            .client
            .get(self.policy.discovery_url().clone())
            .send()
            .await
            .map_err(|_| DiscoveryTransportError)?;
        let mut document = DiscoveryResponse::new(
            response.status(),
            response.headers(),
            response.content_length(),
        )?;
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|_| DiscoveryTransportError)?
        {
            document.push(&chunk)?;
        }
        document.admit(self.policy)
    }
}

struct PinnedResolver {
    host: Option<String>,
    destination: SocketAddr,
}

impl Resolve for PinnedResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let result = if self.host.as_deref() == Some(name.as_str()) {
            Ok(Box::new(iter::once(self.destination)) as Addrs)
        } else {
            Err(DiscoveryTransportError.into())
        };
        Box::pin(future::ready(result))
    }
}

struct DiscoveryResponse {
    body: Vec<u8>,
}

impl DiscoveryResponse {
    fn new(
        status: StatusCode,
        headers: &HeaderMap,
        length: Option<u64>,
    ) -> Result<Self, DiscoveryTransportError> {
        if !is_bounded_json_response(status, headers, length, MAX_DISCOVERY_DOC_BYTES as u64) {
            return Err(DiscoveryTransportError);
        }
        Ok(Self { body: Vec::new() })
    }

    fn push(&mut self, chunk: &[u8]) -> Result<(), DiscoveryTransportError> {
        if chunk.len() > MAX_DISCOVERY_DOC_BYTES - self.body.len() {
            return Err(DiscoveryTransportError);
        }
        self.body.extend_from_slice(chunk);
        Ok(())
    }

    fn admit(self, policy: &DiscoveryPolicy) -> Result<AdmittedMetadata, DiscoveryTransportError> {
        policy
            .admit(&self.body)
            .map_err(|_| DiscoveryTransportError)
    }
}

pub(super) fn is_bounded_json_response(
    status: StatusCode,
    headers: &HeaderMap,
    length: Option<u64>,
    max_bytes: u64,
) -> bool {
    let values = headers.get_all(CONTENT_TYPE);
    let mut values = values.iter();
    status == StatusCode::OK
        && length.is_none_or(|len| len <= max_bytes)
        && values
            .next()
            .is_some_and(|value| is_json_media_type(value.as_bytes()))
        && values.next().is_none()
}

fn is_json_media_type(value: &[u8]) -> bool {
    let semicolon = value.iter().position(|&b| b == b';').unwrap_or(value.len());
    let (media_type, mut rest) = value.split_at(semicolon);
    if !media_type
        .trim_ascii()
        .eq_ignore_ascii_case(b"application/json")
    {
        return false;
    }

    // Parse parameters to distinguish a single media type with a comma in a
    // quoted value from a coalesced list of multiple Content-Type values.
    while let Some(tail) = rest.strip_prefix(b";") {
        rest = tail.trim_ascii_start();
        if rest.is_empty() || rest.starts_with(b";") {
            continue;
        }
        let name_len = token_len(rest);
        let Some(value) = rest[name_len..]
            .strip_prefix(b"=")
            .filter(|_| name_len != 0)
        else {
            return false;
        };
        if let Some(quoted) = value.strip_prefix(b"\"") {
            let Some(tail) = after_quoted_value(quoted) else {
                return false;
            };
            rest = tail;
        } else {
            let len = token_len(value);
            if len == 0 {
                return false;
            }
            rest = &value[len..];
        }
        rest = rest.trim_ascii_start();
    }
    rest.is_empty()
}

fn token_len(input: &[u8]) -> usize {
    input
        .iter()
        .take_while(|&&b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
        .count()
}

fn after_quoted_value(input: &[u8]) -> Option<&[u8]> {
    // HeaderValue already rejects control bytes other than HTAB.
    let mut escaped = false;
    for (i, &b) in input.iter().enumerate() {
        if escaped {
            escaped = false;
        } else if b == b'"' {
            return Some(&input[i + 1..]);
        } else {
            escaped = b == b'\\';
        }
    }
    None
}

#[cfg(test)]
#[path = "../../tests/data/console_discovery_tls_cases.rs"]
mod local_tls;

#[cfg(test)]
mod tests {
    use jsonwebtoken::Algorithm;
    use reqwest::header::HeaderValue;

    use super::*;
    use crate::console_discovery::ClientAuthMethod;

    const ISSUER: &str = "https://idp.example/tenant";
    const BODY: &[u8] = br#"{
        "issuer": "https://idp.example/tenant",
        "authorization_endpoint": "https://idp.example/authorize",
        "token_endpoint": "https://idp.example/token",
        "jwks_uri": "https://idp.example/keys",
        "response_types_supported": ["code"],
        "subject_types_supported": ["public"],
        "id_token_signing_alg_values_supported": ["RS256"],
        "code_challenge_methods_supported": ["S256"]
    }"#;

    fn headers(values: &[&'static str]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        for value in values {
            headers.append(CONTENT_TYPE, HeaderValue::from_static(value));
        }
        headers
    }

    fn policy(issuer: &str) -> DiscoveryPolicy {
        DiscoveryPolicy::new(
            issuer,
            "https://idp.example/keys",
            &[],
            &[Algorithm::RS256],
            ClientAuthMethod::Basic,
            false,
        )
        .unwrap()
    }

    #[test]
    fn candidate_selection_pins_first_eligible_ip_in_config_order() {
        let config = ontoforge_engine::config::parse_server_config(
            r"
[[auth.oidc]]
issuer = 'https://idp.example:8443/tenant'
jwks_uri = 'https://idp.example/keys'
audience = 'test-api'

[console]
issuer = 'https://idp.example:8443/tenant'
client_id = 'test-client'
client_secret_file = 'absent-canary.raw'
discovery_allowed_ips = ['::', '2001:db8::11', '192.0.2.11']
",
        )
        .unwrap();
        let policy = crate::console_discovery::policy_from_server_config(&config)
            .unwrap()
            .unwrap();
        let first = "2001:db8::11".parse::<IpAddr>().unwrap();
        let second = "192.0.2.11".parse::<IpAddr>().unwrap();
        let unsafe_address = "::".parse::<IpAddr>().unwrap();

        // Inspect the opaque token here without adding a public destination accessor.
        for candidates in [
            [second, first, unsafe_address],
            [unsafe_address, first, second],
        ] {
            let pin = policy.select_configured_pin(Some(&candidates)).unwrap();
            assert_eq!(pin.destination, SocketAddr::new(first, 8443));
            assert_eq!(pin.policy.discovery_url().host_str(), Some("idp.example"));
        }
        let pin = policy
            .select_configured_pin(Some(&[unsafe_address, second]))
            .unwrap();
        assert_eq!(pin.destination, SocketAddr::new(second, 8443));
    }

    #[test]
    fn requires_200_and_one_json_content_type() {
        for status in [
            StatusCode::CREATED,
            StatusCode::NO_CONTENT,
            StatusCode::FOUND,
            StatusCode::UNAUTHORIZED,
        ] {
            assert!(DiscoveryResponse::new(status, &headers(&["application/json"]), None).is_err());
        }
        for values in [
            &[][..],
            &["application/json", "application/json"],
            &["text/json"],
            &["application/problem+json"],
            &["application/json, application/json"],
            &["application/json; charset=utf-8, text/html"],
            &["application/json; charset=\"utf-8\", text/html"],
            &["application/json; charset"],
            &["application/json; charset=\"utf-8"],
        ] {
            assert!(DiscoveryResponse::new(StatusCode::OK, &headers(values), None).is_err());
        }
        for value in [
            "application/json",
            "APPLICATION/JSON; charset=UTF-8",
            r#"application/json; note="a,\";b"; charset=utf-8"#,
        ] {
            assert!(DiscoveryResponse::new(StatusCode::OK, &headers(&[value]), None).is_ok());
        }
    }

    const TEST_LOOKUP_BUDGET: Duration = Duration::from_millis(50);

    #[tokio::test]
    async fn pinned_connector_resolver_yields_only_the_bound_address_and_never_falls_back() {
        let destination = "192.0.2.11:8443".parse().unwrap();
        let resolver = PinnedResolver {
            host: Some("idp.example".into()),
            destination,
        };
        assert_eq!(
            resolver
                .resolve("idp.example".parse().unwrap())
                .await
                .unwrap()
                .collect::<Vec<_>>(),
            [destination]
        );
        assert!(
            resolver
                .resolve("other.example".parse().unwrap())
                .await
                .is_err()
        );
        let literal_resolver = PinnedResolver {
            host: None,
            destination,
        };
        assert!(
            literal_resolver
                .resolve("idp.example".parse().unwrap())
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn configured_resolution_uses_only_the_discovery_domain_and_effective_port() {
        let first = "2001:db8::11".parse::<IpAddr>().unwrap();
        let second = "192.0.2.11".parse::<IpAddr>().unwrap();
        let unapproved = "192.0.2.12".parse::<IpAddr>().unwrap();
        for (issuer, port) in [(ISSUER, 443), ("https://idp.example:8443/tenant", 8443)] {
            let mut policy = policy(issuer);
            policy.discovery_allowed_ips = vec![first, second];
            let pin = policy
                .resolve_configured_pin_with(TEST_LOOKUP_BUDGET, async |host, effective_port| {
                    assert_eq!((host, effective_port), ("idp.example", port));
                    Ok([unapproved, second, first].map(|ip| SocketAddr::new(ip, 1234)))
                })
                .await
                .unwrap();
            assert_eq!(pin.destination, SocketAddr::new(first, port));
        }
    }

    #[tokio::test]
    async fn configured_resolution_rejects_empty_or_unapproved_answers() {
        let mut policy = policy(ISSUER);
        policy.discovery_allowed_ips = vec!["192.0.2.11".parse().unwrap()];
        for answers in [
            vec![],
            vec!["192.0.2.12:443".parse::<SocketAddr>().unwrap()],
        ] {
            assert!(
                policy
                    .resolve_configured_pin_with(TEST_LOOKUP_BUDGET, async |_, _| Ok(answers))
                    .await
                    .is_err()
            );
        }
    }

    #[tokio::test]
    async fn configured_resolution_skips_lookup_when_it_cannot_help() {
        async fn unexpected_lookup(_: &str, _: u16) -> std::io::Result<[SocketAddr; 0]> {
            panic!("resolver must not be called");
        }

        for (issuer, ip, port) in [
            ("https://192.0.2.11/tenant", "192.0.2.11", 443),
            ("https://[2001:db8::11]:8443/tenant", "2001:db8::11", 8443),
        ] {
            let ip = ip.parse().unwrap();
            let mut policy = policy(issuer);
            policy.discovery_allowed_ips = vec!["192.0.2.99".parse().unwrap()];
            assert!(
                policy
                    .resolve_configured_pin_with(TEST_LOOKUP_BUDGET, unexpected_lookup)
                    .await
                    .is_err()
            );
            policy.discovery_allowed_ips.push(ip);
            let pin = policy
                .resolve_configured_pin_with(TEST_LOOKUP_BUDGET, unexpected_lookup)
                .await
                .unwrap();
            assert_eq!(pin.destination, SocketAddr::new(ip, port));
            assert_eq!(
                policy.resolve_configured_pin().await.unwrap().destination,
                SocketAddr::new(ip, port)
            );
        }

        let mut unusable_port = policy("https://idp.example:0/tenant");
        unusable_port.discovery_allowed_ips = vec!["192.0.2.11".parse().unwrap()];
        for rejected in [policy(ISSUER), unusable_port] {
            assert!(
                rejected
                    .resolve_configured_pin_with(TEST_LOOKUP_BUDGET, unexpected_lookup)
                    .await
                    .is_err()
            );
        }
    }

    #[tokio::test]
    async fn configured_resolution_redacts_lookup_errors_and_times_out_pending_lookup() {
        let mut policy = policy(ISSUER);
        policy.discovery_allowed_ips = vec!["192.0.2.11".parse().unwrap()];
        let error = policy
            .resolve_configured_pin_with(TEST_LOOKUP_BUDGET, async |_, _| {
                Err::<[SocketAddr; 0], _>(std::io::Error::other("resolver-private-data"))
            })
            .await
            .unwrap_err();
        assert_eq!(error.to_string(), "console discovery transport rejected");
        assert_eq!(format!("{error:?}"), "DiscoveryTransportError");
        assert!(std::error::Error::source(&error).is_none());

        let polled = std::sync::atomic::AtomicBool::new(false);
        let lookup = policy.resolve_configured_pin_with(TEST_LOOKUP_BUDGET, async |_, _| {
            polled.store(true, std::sync::atomic::Ordering::Relaxed);
            future::pending::<std::io::Result<[SocketAddr; 0]>>().await
        });
        let error = tokio::time::timeout(Duration::from_secs(1), lookup)
            .await
            .expect("configured lookup should hit its own deadline")
            .unwrap_err();
        assert!(polled.load(std::sync::atomic::Ordering::Relaxed));
        assert_eq!(error.to_string(), "console discovery transport rejected");
    }

    #[test]
    fn checks_declared_length_and_accumulated_chunks() {
        let headers = headers(&["application/json"]);
        let cap = MAX_DISCOVERY_DOC_BYTES as u64;
        assert!(DiscoveryResponse::new(StatusCode::OK, &headers, Some(cap + 1)).is_err());
        let padding = vec![b' '; MAX_DISCOVERY_DOC_BYTES - BODY.len()];
        for length in [Some(cap), Some(1), None] {
            let mut response = DiscoveryResponse::new(StatusCode::OK, &headers, length).unwrap();
            response.push(BODY).unwrap();
            response.push(&padding).unwrap();
            assert!(response.push(b" ").is_err());
        }
        let mut response = DiscoveryResponse::new(StatusCode::OK, &headers, Some(cap)).unwrap();
        response.push(BODY).unwrap();
        response.push(&padding).unwrap();
        assert_eq!(response.admit(&policy(ISSUER)).unwrap().issuer(), ISSUER);
    }

    #[test]
    fn body_admission_still_checks_policy_and_redacts_rejections() {
        let headers = headers(&["application/json"]);
        let finish = |body, issuer| {
            let mut response = DiscoveryResponse::new(StatusCode::OK, &headers, None).unwrap();
            response.push(body)?;
            response.admit(&policy(issuer))
        };
        assert_eq!(finish(BODY, ISSUER).unwrap().issuer(), ISSUER);
        let invalid = finish(b"private body text", ISSUER).unwrap_err();
        let mismatch = finish(BODY, "https://idp.example/another").unwrap_err();
        assert_eq!(invalid.to_string(), mismatch.to_string());
        assert_eq!(format!("{invalid:?}"), format!("{mismatch:?}"));
        assert!(!invalid.to_string().contains("private body text"));
        assert!(!format!("{mismatch:?}").contains("idp.example"));
    }
}
