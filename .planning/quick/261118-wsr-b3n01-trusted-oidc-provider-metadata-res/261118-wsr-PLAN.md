# B3n01: Pure Console Discovery Admission

Decision: Phase 13 `13-B3N-01-DISPOSITION.md`. No runtime wiring. The module
validates a document against operator policy; it never establishes transport
provenance. Later consumers must authenticate the fetch independently.

## Public seam

`ontoforge_auth::console_discovery`:

- `DiscoveryPolicy::new(issuer: &str, jwks_uri: &str, extra_endpoint_origins: &[&str], algorithms: &[Algorithm], client_auth: ClientAuthMethod, attest_unadvertised_s256: bool) -> Result<Self, DiscoveryConfigError>`.
- `DiscoveryPolicy::discovery_url(&self) -> &reqwest::Url` and
  `DiscoveryPolicy::admit(&self, body: &[u8]) -> Result<AdmittedMetadata, DiscoveryError>`.
- `ClientAuthMethod::{Basic, Post}` represents the registered method; no automatic selection.
- `AdmittedMetadata` is immutable with no public constructor or Deserialize. Expose
  authorization/token/JWKS URLs as borrowed `Url`, ordered effective algorithms as
  `&[Algorithm]`, selected client-auth method and `PkceSupport::{Advertised, OperatorAttested}`.
  The issuer identity remains the literal config string; expose via metadata `issuer()`.
- Public `MAX_DISCOVERY_DOC_BYTES = 65_536` caps input before parsing.
  Errors and Debug for both policy/output are static/redacted; no payload, addresses,
  algorithm list, raw errors or configuration values in diagnostic output.

## Behavior

1. Policy validates HTTPS absolute URLs with a nonempty authority, no userinfo
   including empty `@`, no fragment, no whitespace/control/backslash, and no
   repair of missing/extra authority slashes. Issuer also forbids query and `|`
   (compatibility with principal namespace). Store the original issuer string
   for exact post-unescape equality. Build discovery URL by removing one literal
   terminating slash and appending `/.well-known/openid-configuration`; do not use
   RFC 8414 insertion or erase tenant paths. Bound URL inputs to 4096 bytes.
2. Compare endpoint origins using parsed HTTPS origin tuples (scheme/host/effective
   port). Issuer origin is always admitted; up to 64 extra origin values, each
   authority only or with one terminal slash, no query/fragment. Only authorization
   and token endpoints use this check. Enforce full parsed URL equality for JWKS,
   including path/query, with normal URL parser equivalences only (e.g. case of
   DNS host/default port); do not reorder query or decode percent escapes for
   comparison. Return configured JWKS URL, not the discovered representation.
   Preserve existing queries on authorization/token URLs; reserved query parameter
   collision handling belongs to future request construction.
3. JSON must be exactly one object. Reject duplicates of recognized top-level
   fields (including equivalent JSON-escaped names), malformed/trailing data,
   null for recognized required or optional fields, and wrong member types.
   Ignore unknown members with normal bounded JSON parsing (keep recursion limits).
   Admitted strings/lists only; never retain the raw document.
4. Require issuer, authorization_endpoint, token_endpoint, jwks_uri,
   response_types_supported (must include exact `code`), subject_types_supported
   (must include `public` or `pairwise`), and id_token_signing_alg_values_supported
   (must include `RS256`). Recognized lists are nonempty arrays of nonempty strings;
   unknown values do not grant capability. Local algorithms are nonempty/asymmetric
   per shared SigningAlgorithms; collapse duplicates in local order. Return only
   configured algorithms also advertised, retaining local order; empty intersection
   rejects. Do not edit accepted SigningAlgorithms or JWKS behavior.
5. When present, grant_types_supported must include `authorization_code` and
   response_modes_supported must include `query`; omission uses spec defaults.
   Missing token_endpoint_auth_methods_supported means basic only. A present list
   must support the configured registration (`client_secret_basic` or
   `client_secret_post`), never negotiate a different method.
6. Present code_challenge_methods_supported must include `S256`; omission rejects
   unless explicitly attested, in which case return `OperatorAttested`. A present
   malformed or unsupported list cannot be overridden. Never accept plain alone.
   No actual verification of the provider's PKCE implementation in this slice.

## Work and evidence

Authorized source delta: one declaration in `crates/ontoforge-auth/src/lib.rs`,
new `src/console_discovery.rs` (at most two private helper files when justified),
and new `tests/console_discovery.rs`. No changes to dependencies, fixtures or
existing modules/tests. No TOML schema, secret resolution, request builder, I/O,
cache or login activation. No PR/commit, full-phase/A5/browser/Windows HTTP claims.

Public seam tests cover tenant/slash discovery URL and literal issuer variants,
required/optional JSON and duplicate handling, URL validation, explicit origin
trust and effective-port behavior, configured JWKS matching and mismatch, query
retention, capability defaults and rejection, auth mode and PKCE attestation,
operator algorithm bounds and ordered intersection, byte cap and redaction.
Use synthetic `.example` data. Test successful outputs and negative siblings.
Run small vertical RED/GREEN steps; distinguish compiler RED and inherited GREEN.
Record commands/exits/output and paired test-source hashes. Use locked/offline
Cargo, no listener/provider/DB tests. Run focused discovery plus prior non-network
auth regressions, fmt, auth all-target Clippy and strict auth rustdoc. Parent
reads full delta and reconciles source and test receipts before scoped acceptance.
