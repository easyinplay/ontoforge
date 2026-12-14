# B3n11 Lazy Provider Loopback TLS

The public provider path passed three new Windows loopback cases using
the production auth library, a literal IPv4 issuer, and ephemeral roots:

- The configured root and matching IP SAN admitted discovery metadata.
- Two metadata calls shared the cached success; the fixture observed one
  connection and one HTTP request.
- An unrelated configured root failed at TLS, before any HTTP request.

All ten existing loopback cases passed as well. Scoped locked/offline
regressions, format, Clippy and rustdoc passed. Parent verified all 436
source hashes; only the two test files changed. Temporary keys were cleaned
up. The scoped native delivery checkpoint returned `evidence: verified`.
Raw evidence: `.tmp-b3n11-provider-tls/worker/` and `task-complete.log`.

No live DNS, production code changes, system trust changes, startup or
Host integration. The provider's literal-IP loopback proof does not cover
its OS resolver path or enable browser login.
