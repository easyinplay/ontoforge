# B3n07 Configured-root Loopback Verification

Passed on Windows. The manual integration test uses the production auth
library (not the test-only root injector) from TOML parsing through configured
IP pinning, assembly, TLS and metadata admission. All five configured-CA
cases and all five original B3n04 cases passed.

- Matching root and hostname: TLS 1.3; original SNI, Host and path; metadata
  admitted with expected issuer and JWKS URI.
- Valid independent root and incorrect hostname: separate TLS rejections
  without an HTTP request.
- Same-origin 302: one request and no follow-up connection. The direct
  destination positive control admitted metadata.

43 offline regression tests, workspace format and auth/engine all-target
Clippy passed. The manual tests are ignored by default. The parent checked
435 live source hashes. Only a test driver and integration test changed.
Temporary keys were removed, and no production code or system trust changed.
Evidence: `.tmp-b3n07-tls/loopback-tls.log` and `final-gate-exits.tsv`.
No native delivery checkpoint was run. This is not production wiring,
browser login, or a substitute for the original B3i02 HTTP gate.
