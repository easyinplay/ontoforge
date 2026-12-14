# B3n03 Discovery Transport Disposition

Status: owner selected concrete-address admission and pinning before connection.
Research: ../../research/b3n03-discovery-transport-local-facts.md.
Independent opinion: `.tmp-b3n03-discovery/opinion.md`. The parent judgment is
stored separately. Export confirmed `swe-2-high`, no tool calls; CLI exited
zero with empty stderr. All 429 baseline source hashes still match.

Both approaches separate retrieval from startup and login, preserve certificate
and hostname verification, disallow redirects, require 200 and JSON, enforce a
64 KiB streamed body cap, and compose existing metadata admission. Neither mock
transport tests nor source inspection proves a real TLS exchange. No production
provider request was made.

The material difference is whether every connection must pass concrete-address
admission from the first slice:

- Parent recommends checking and pinning the allowed address before connecting,
  while retaining the original issuer hostname for TLS. Private IdPs remain
  possible through narrowly scoped operator permission, not a blanket bypass.
  This requires an address policy prerequisite or an explicitly vetted input.
- SWE-2 recommends landing a standalone name-verified HTTPS fetcher first and
  deferring concrete-address policy. A configured issuer resolving to a private
  address proceeds to TLS without an additional address check. This supports
  internal deployments sooner, but does not enforce an IP-level restriction.

For example, if a configured issuer's DNS resolves to an unapproved private
address, the parent option refuses before connecting. The name-only option
attempts HTTPS and still requires a valid certificate for the issuer. This is
an egress-policy choice, not an OIDC requirement for address pinning. Contract
section 7.3 names managed source and webhook checkpoints; applying it to this
operator-only path is not already settled. A controlled pinning path cannot
use an uncontrolled system proxy as a substitute for its validated connection.

Startup timing, caching and CA ownership stay deferred. No implementation,
Windows HTTP acceptance or login activation is implied.

Owner decision: "先检查并固定 IP". No TLS-only fetcher will be implemented.
Use a narrow operator-owned address permission for the configured issuer and
retain the original TLS name. Do not infer policy for managed sources/webhooks.
