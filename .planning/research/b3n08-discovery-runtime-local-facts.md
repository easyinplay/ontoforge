# B3n08: Discovery address selection and runtime ownership

Local-only preflight. All 435 B3n07 baseline hashes match.

- Contract 6.2 requires trusted discovery before an authorization redirect;
  it does not require discovery at service startup. Console registration is
  separate from bearer verification. Contract 6.3 requires durable sessions
  across normal restart; a design that gates all startup on IdP reachability
  would also gate access to those sessions.
- The pinned transport currently accepts one already selected address through
  `pin_configured`, validates exact approval, then retains the issuer host in
  the TLS/HTTP layer. There is no production resolver or address picker. An
  approved list can be empty; there is no default approval.
- An early CLI assembly point exists before opening the edit store or binding
  HTTP. Existing browser request-proof policy is loaded there and then owned by
  `ServerHost`. No host currently owns a console provider. Local configuration
  validation and the first HTTPS request need not happen at the same time.
- Locked Tokio's hostname lookup delegates OS name resolution to a blocking
  task. A timeout on the awaiting future bounds caller latency, not necessarily
  OS work. DNS candidates must be treated as untrusted and never re-resolved by
  the connection after admission. IP literal issuers already require exact
  pin matching.
- Prior verified product source: OAuth2 Proxy 7.8.1 discovers eagerly; Argo CD
  2.14.11 lazily memoizes successful discovery. Neither result settles
  candidate ordering, fallback, or recovery in this service. See
  `b3n01-provider-metadata-research.md`.

Next research: compare DNS intersection versus directly configured fixed IP,
mixed result handling and ordering, and startup versus login-time retrieval.
Obtain independent SWE-2 High opinion before a production change. No DNS
queries, listeners, IdP requests, credentials, or source changes in this check.
