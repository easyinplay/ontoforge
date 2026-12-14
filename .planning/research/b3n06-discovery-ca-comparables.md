# B3n06: Comparable TLS trust behavior

- OAuth2 Proxy v7.8.1 uses the default Go trust sources without provider CA
  files. With files configured its pool starts empty unless system trust is
  expressly enabled. A file loading error is reported by options validation.
  Sources: [provider fields][proxy-options], [pool construction][proxy-pool],
  [validation][proxy-validation]. Its validation mutates a shared transport;
  that scope is not a pattern for the dedicated discovery client.
- Argo CD v2.14.11 uses a fresh certificate pool when an external OIDC
  `rootCA` parses. Unparseable PEM warns and proceeds without the custom
  roots, a fallback not appropriate here. Source: [OIDCTLSConfig][argo].
- Reqwest 0.13.5 implements additive `tls_certs_merge` with the platform
  verifier and exclusive `tls_certs_only` with a rustls root store under
  this project's feature set. The exclusive path is not a proxy for
  platform-specific certificate or revocation behavior. Both retain
  certificate and hostname validation with normal settings.
  Source: [locked client source][reqwest], also inspected in the local cache.

[proxy-options]: https://github.com/oauth2-proxy/oauth2-proxy/blob/v7.8.1/pkg/apis/options/providers.go#L61-L66
[proxy-pool]: https://github.com/oauth2-proxy/oauth2-proxy/blob/v7.8.1/pkg/util/util.go#L17-L35
[proxy-validation]: https://github.com/oauth2-proxy/oauth2-proxy/blob/v7.8.1/pkg/validation/options.go#L36-L46
[argo]: https://github.com/argoproj/argo-cd/blob/v2.14.11/util/settings/settings.go#L2027-L2051
[reqwest]: https://github.com/seanmonstar/reqwest/blob/v0.13.5/src/async_impl/client.rs
