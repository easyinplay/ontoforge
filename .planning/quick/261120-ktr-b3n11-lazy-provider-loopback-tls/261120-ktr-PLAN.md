# B3n11 Lazy Provider Loopback TLS

Verify the public `DiscoveryProvider::new` and `metadata` path using the
production auth library and the previously authorized loopback fixture.
Use a literal `127.0.0.1` issuer and a certificate with an IP SAN so no DNS
or hosts-file changes are needed. Test admitted metadata with a matching
configured CA, reuse of successful metadata without a further connection,
and rejection of a valid unrelated CA before HTTP. Keep the existing ten
fixture cases intact to retain DNS-name SNI and redirect coverage.

Tests only; no changes to production code, trust store, DNS, dependencies,
real credentials, startup, Host, or login. Scope the fixture to an ephemeral
IPv4 loopback listener and ephemeral CAs. Verify the 436-path B3n10 baseline,
bounded test delta, scoped offline regression and quality gates.
The provider domain-name OS lookup and Host CA ownership remain separate.
