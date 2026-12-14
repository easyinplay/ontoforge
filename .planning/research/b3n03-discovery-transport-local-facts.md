# B3n03: Discovery transport facts

Status: offline and public-source inspection; no transport implemented.
Baseline: all 429 paths in the B3n02 final manifest match the working tree.
Prior research: `b3n01-provider-metadata-research.md` sections 3-4 record
OAuth2 Proxy 7.8.1 eager discovery and Argo CD 2.14.11 lazy discovery.
Neither comparator's defaults establish the transport policy for this project.

- Phase 13 contract section 6.2 requires fetching discovery from the configured
  issuer. `DiscoveryPolicy::discovery_url()` supplies that URL;
  `DiscoveryPolicy::admit()` checks the body but proves nothing about its source.
- Section 7.3 describes concrete-address egress checks and pinning through
  connect and TLS, with redirects disabled. Its named checkpoints are managed
  sources and webhooks. The scope and private-network policy for an operator-owned
  self-hosted IdP still need to be resolved. No shared egress implementation was
  found in the Rust crates.
- Locked reqwest 0.13.5 defaults to redirects and system proxies. Its
  `ClientBuilder::redirect`, `no_proxy` and `retry` allow those behaviors to be
  limited. The built-in request timeout covers connect through body completion;
  any independent address resolution before the request needs its own budget.
  Source: `src/async_impl/client.rs`, `src/retry.rs`.
- Reqwest's DNS override replaces resolver results for the named host but falls
  back to a default resolver for names not in the override; this is not an
  allowlist. Hyper-util 0.1.21 bypasses DNS for IP literals, so any endpoint
  address check must also handle literals. Explicit URI ports override
  resolved socket ports. Hyper-rustls 0.27.10 selects the TLS server name from
  the URI, separately from TCP resolution. Sources: reqwest
  `src/dns/resolve.rs`, hyper-util `src/client/legacy/connect/http.rs`,
  hyper-rustls `src/connector.rs`.
- Reqwest 0.13.5 `Response::content_length()` reports an exact body size hint
  where known, not raw header text. `Response::chunk()` allows enforcing the
  existing 64 KiB cap on actual bytes even when length is unknown. A peer
  address, where provided, is useful as a cross-check, not a substitute for
  admission before connecting. Source: `src/async_impl/response.rs`.
- Existing bearer CA-file handling checks size before `std::fs::read`.
  `ontoforge_schema::loader::read_limited` instead bounds the read itself
  and checks for a regular file. No bearer changes are needed for the
  discovery slice. Root merging in reqwest's Rustls path can fail depending
  on platform verifier support, so a build error must not silently fall back.

Design work still to compare independently: the narrowest useful transport
slice versus the shared egress prerequisite; private issuer deployment policy;
TLS/CA and proxy treatment; and what offline testing can prove versus what
requires an actual local TLS exchange. No live IdP, credential, network
probe, production routing, or Windows gate change was used here.

## Additional public evidence

- [OIDC Discovery sections 4.1-4.3 and 7.1](https://openid.net/specs/openid-connect-discovery-1_0.html):
  fetch provider configuration by HTTPS GET, validate the server certificate,
  require a successful `200` with `application/json`, and validate the issuer
  in the JSON. Network provenance and document admission are separate.
- [OpenIddict HTTP integration](https://documentation.openiddict.com/integrations/system-net-http):
  a companion package owns backchannel HTTP client construction and lifetime;
  it has a separately configurable retry policy. This does not establish a
  requirement to retry or use a startup cache here.
- [GitLab outbound request filtering](https://docs.gitlab.com/security/webhooks/):
  managed webhooks/integrations deny local destinations by default and offer
  administrator-controlled exceptions and DNS rebinding protection. The policy
  is scoped by request family, not evidence of a universal IdP default.
- Context7 identified reqwest v0.13.5 but its versioned query returned only the
  tagged README. The locked crate sources cited above establish API details.
