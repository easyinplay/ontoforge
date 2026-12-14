# B3n05 Offline IP Approval Provisioning

Implement the existing B3n03 owner decision through operator TOML, without
selecting a DNS address, opening a connection or changing CA trust. Exact IP
permission belongs to the one console registration, not all bearer issuers.

- Add default-empty `discovery_allowed_ips` to `[console]`, parsed as an array
  of literal IP addresses. No hosts, CIDRs or socket addresses. Bound at 64.
  Keep console debug and malformed-input errors redacted.
- Assemble this list into the `DiscoveryPolicy` returned by the existing
  `policy_from_server_config`. Add `pin_configured(address)` to that policy;
  it delegates to existing pinning with the policy-owned approvals. The
  existing explicit caller-provided `pin` remains available and unchanged.
  Directly constructed policies have no configured approvals.
- The caller still supplies one candidate address; no DNS, CA, secret I/O,
  startup, route or production fetch invocation. No dependencies.
- Public seams: parse_server_config and policy_from_server_config followed by
  pin_configured. Cover omission, invalid forms and bounds, authorized private
  IPv4 and IPv6, unapproved/mapped address, prohibited addresses and IP-literal
  mismatch. A configured list must not bypass the existing pin safety check.
- Baseline: 433 paths from B3n04. Run locked/offline scoped regression,
  format and lint. Do not run the manual TLS listener in this slice.

No new trust choice in this slice; use prior comparable-product research and
B3n03 owner disposition. System vs private CA scope remains a separate
research/second-opinion task.
