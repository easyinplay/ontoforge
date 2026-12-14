# B3n23 Console ID-token Policy Assembly

Compose the existing validator policy from trusted server configuration
and already admitted discovery metadata. Match exactly one configured
issuer and require metadata issuer and configured JWKS URL to match.
Use the console client ID, not the bearer audience; no implicit extra
audience. Use only the admitted signing algorithms and ensure each is
allowed by the selected registration. Reuse trusted groups claim and
typed principal mappings with issuer namespacing. Validate using the
existing policy checker. Absent console returns no policy.

Pure auth helper only; no key-source construction or fetch, startup,
route, credential, or config schema changes. Public test-first coverage
uses synthetic metadata and independent seeds. Scoped locked/offline
regression, quality checks and B3n22 hash baseline.
