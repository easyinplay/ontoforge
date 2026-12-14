# B3n06: Private CA local facts

Research only. All 433 paths in the B3n05 manifest matched before this step.

- `OidcConfig::ca_file` is documented as extra roots for the bearer JWKS
  fetch. `authn/oidc.rs` merges these roots into that HTTP client. The option
  does not currently govern console discovery or token exchange.
- The production pinned discovery client uses platform TLS trust. B3n04
  merged an ephemeral CA only in `cfg(test)`; it did not settle the production
  policy or exercise configured-root-only trust.
- Locked reqwest 0.13.5 (`src/async_impl/client.rs`) distinguishes
  `tls_certs_merge` (adds roots to the platform verifier) from
  `tls_certs_only` (uses only configured roots). Both can preserve hostname
  validation; differences extend to which verifier handles verification.
  Configuration and client-builder failures must not silently fall back.
- The existing `ontoforge_schema::loader::read_limited` supports a bounded
  regular-file read. The bearer CA reader uses a metadata precheck followed
  by a read; no bearer change is implied by this discovery slice.
- Earlier research documents custom CA knobs in OAuth2 Proxy v7.8.1 and
  Argo CD v2.14.11. It does not settle additive versus exclusive trust or
  inheritance of a bundle configured for the key endpoint.

Next: verify comparable implementations and ask a fresh independent model
using only requirements and facts. Compare ownership of the CA reference,
trust when configured, and failure behavior. Keep the existing IP pin,
hostname validation and redirect restrictions. No production code or trust
settings changed; no CA file contents or credentials were accessed.
